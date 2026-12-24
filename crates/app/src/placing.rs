use galeed::json::Value;
use galeed::tokens::EntryType;

pub const DISPATCH_TYPE: &str = galeed_papers::literals::DISPATCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    First,
    Every,
    FirstAndCase,
    CaseAndFirst,
}

pub fn where_of(kind: EntryType, entry_type: &str) -> Where {
    match kind {
        EntryType::Amanah | EntryType::Succession | EntryType::Migration => Where::Every,
        EntryType::Resignation => Where::FirstAndCase,
        EntryType::Judgment => Where::CaseAndFirst,
        EntryType::Other if entry_type == DISPATCH_TYPE => Where::FirstAndCase,
        EntryType::Genesis | EntryType::Annotation | EntryType::Keybinding | EntryType::Other => Where::First,
    }
}


pub fn chains(placed: Where, case: Option<u64>, set: &[u64]) -> Vec<u64> {
    lanes(placed, case, set, &[])
}


fn lanes(placed: Where, case: Option<u64>, set: &[u64], alone: &[u64]) -> Vec<u64> {
    if let (Where::CaseAndFirst, Some(c)) = (placed, case.filter(|c| alone.contains(c))) {
        return set.iter().copied().filter(|x| *x == c).collect();
    }
    let Some(first) = set.first().copied() else { return Vec::new() };
    let case = case.filter(|c| *c != first && set.contains(c));
    match (placed, case) {
        (Where::First, _) => vec![first],
        (Where::Every, _) => set.to_vec(),
        (Where::FirstAndCase, Some(c)) => vec![first, c],
        (Where::CaseAndFirst, Some(c)) => vec![c, first],
        (Where::FirstAndCase | Where::CaseAndFirst, None) => vec![first],
    }
}

pub fn case_of(e: &galeed::entry::Entry) -> Option<u64> {
    let at = |v: &Value| match v.get("chainId") {
        Some(Value::Int(c)) => Some(*c),
        _ => None,
    };
    e.body.get("subjectRef").and_then(at).or_else(|| e.body.get("case").and_then(at))
}

pub const RULINGS_ON_HOME: &str = "rulingsOnHome";

pub fn rulings_on_home(settings: &crate::settings::Settings) -> bool {
    !settings.extra.iter().any(|(k, v)| k == RULINGS_ON_HOME && *v == Value::Bool(false))
}

pub fn set_rulings_on_home(settings: &mut crate::settings::Settings, on: bool) {
    settings.extra.retain(|(k, _)| k != RULINGS_ON_HOME);
    if !on {
        settings.extra.push((RULINGS_ON_HOME.to_string(), Value::Bool(false)));
    }
}

pub fn alone_of(settings: &crate::settings::Settings) -> Vec<u64> {
    if rulings_on_home(settings) { Vec::new() } else { set_of(settings).into_iter().skip(1).collect() }
}

fn case_off_home(bytes: &[u8], others: &[u64]) -> Option<u64> {
    let e = galeed::entry::check(bytes).ok()?;
    (where_of(e.kind, &e.entry_type) == Where::CaseAndFirst).then(|| case_of(&e))?.filter(|c| others.contains(c))
}

pub fn rulings_off_home(pile: &[Vec<u8>], set: &[u64]) -> Vec<String> {
    pile.iter().filter(|b| case_off_home(b, set.get(1..).unwrap_or_default()).is_some()).map(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b)).to_ascii_lowercase()).collect()
}

fn withdraw(q: &mut crate::queue::Queue, pile: &[Vec<u8>], first: u64, alone: &[u64]) -> usize {
    let home = q.chain;
    let before = q.items.len();
    q.items.retain(|i| i.step.in_flight() || (if i.chain == 0 { home } else { i.chain }) != first || bytes_of(pile, &i.id).and_then(|b| case_off_home(b, alone)).is_none());
    before - q.items.len()
}

pub fn turn_rulings_on_home(home: &crate::home::Home, on: bool) -> Result<(crate::settings::Settings, crate::queue::Queue), crate::fault::Fault> {
    let s = crate::settings::Settings::amend(home, |s| set_rulings_on_home(s, on))?;
    let (alone, first) = (alone_of(&s), set_of(&s).first().copied());
    let pile = home.ledger()?.pile()?;
    let (_, q) = crate::queue::amend(home, |q| match first {
        Some(first) if !alone.is_empty() => withdraw(q, &pile.items, first, &alone),
        _ => 0,
    })?;
    Ok((s, q))
}

fn named_chain(e: &galeed::entry::Entry, pile: &[Vec<u8>]) -> Option<u64> {
    use galeed_payout::doc::{read_body, Body};
    let of = |e: &galeed::entry::Entry| (e.entry_type == galeed_payout::KIND).then(|| read_body(&e.body).ok()).flatten();
    match of(e)? {
        Body::Referral(r) => Some(r.chain_id),
        Body::Client(c) => match of(&galeed::entry::check(bytes_of(pile, &c.declaration)?).ok()?)? {
            Body::Referral(r) => Some(r.chain_id),
            _ => None,
        },
        _ => None,
    }
}


pub fn chain_named(bytes: &[u8], pile: &[Vec<u8>]) -> Option<u64> {
    named_chain(&galeed::entry::check(bytes).ok()?, pile)
}

pub fn of_entry(bytes: &[u8], pile: &[Vec<u8>], set: &[u64], alone: &[u64]) -> Vec<u64> {
    match galeed::entry::check(bytes) {
        Ok(e) => match named_chain(&e, pile) {
            Some(c) => set.iter().copied().filter(|x| *x == c).collect(),
            None => lanes(where_of(e.kind, &e.entry_type), case_of(&e), set, alone),
        },
        Err(_) => set.first().copied().into_iter().collect(),
    }
}

pub fn set_of(settings: &crate::settings::Settings) -> Vec<u64> {
    settings.ground().chains()
}

fn bytes_of<'a>(pile: &'a [Vec<u8>], id: &str) -> Option<&'a [u8]> {
    let want = id.trim().trim_start_matches("0x").to_ascii_lowercase();
    pile.iter().find(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b)).trim_start_matches("0x").eq_ignore_ascii_case(&want)).map(Vec::as_slice)
}

pub fn push(q: &mut crate::queue::Queue, id: &str, pile: &[Vec<u8>], set: &[u64], alone: &[u64], at: u64) -> crate::queue::Pushed {
    use crate::queue::Pushed;
    let on = match bytes_of(pile, id) {
        Some(b) if case_off_home(b, alone).is_some_and(|c| !set.contains(&c)) => return Pushed::Anchored,
        Some(b) if chain_named(b, pile).is_some_and(|c| !set.contains(&c)) => return Pushed::Anchored,
        Some(b) => of_entry(b, pile, set, alone),
        None => set.first().copied().into_iter().collect(),
    };
    if on.is_empty() {
        return q.push(id, at);
    }
    let mut first = None;
    let mut landed = false;
    for c in on {
        let got = q.push_on(id, c, at);
        landed |= got.landed();
        first.get_or_insert(got);
    }
    match first {
        Some(_) if landed => Pushed::Queued,
        Some(p) => p,
        None => q.push(id, at),
    }
}

pub fn pass(q: &mut crate::queue::Queue, pile: &[Vec<u8>], set: &[u64], alone: &[u64], at: u64) -> usize {
    let mut ids: Vec<String> = q.items.iter().map(|i| i.id.clone()).collect();
    ids.sort();
    ids.dedup();
    let mut added = 0;
    for id in ids {
        let Some(b) = bytes_of(pile, &id) else { continue };
        for c in of_entry(b, pile, set, alone) {
            if q.push_on(&id, c, at).landed() {
                added += 1;
            }
        }
    }
    added
}

fn home_of(data: &std::path::Path, addr: &str) -> Option<crate::home::Home> {
    let dir = galeed_store::local::seat_dir(data, addr)??;
    crate::home::Home::open(dir).ok()
}

pub fn passed(home: &crate::home::Home, q: crate::queue::Queue, read: Option<&[u64]>) -> crate::queue::Queue {
    let Ok(s) = crate::settings::Settings::read(home) else { return q };
    let all = set_of(&s);
    if all.len() < 2 {
        return q;
    }
    let set: Vec<u64> = all.into_iter().filter(|c| read.is_none_or(|r| r.contains(c))).collect();
    let Ok(pile) = home.ledger().and_then(|l| l.pile()) else { return q };
    match crate::queue::amend(home, |q| pass(q, &pile.items, &set, &alone_of(&s), now())) {
        Ok((_, q)) => q,
        Err(_) => q,
    }
}

pub fn caught_up(home: &crate::home::Home, read: &[u64], at: u64, published: &[String], owed: &crate::queue::Owed, report: &Value) -> Result<crate::queue::Queue, crate::fault::Fault> {
    let pile = home.ledger()?.pile()?.items;
    let places = galeed_seal::queue::places_of(&pile);
    let alone = alone_of(&crate::settings::Settings::read(home)?);
    let counted: Vec<(u64, std::collections::BTreeSet<String>)> = read.iter().map(|c| (*c, crate::auditx::anchored_on(report, *c))).collect();
    crate::queue::amend(home, |q| {
        for id in crate::queue::uncovered(q, &pile, published) {
            if !owed.entries.contains(&id) {
                if owed.complete {
                    q.passed.push(id);
                }
                continue;
            }
            for (c, _) in counted.iter().filter(|(c, on)| on.contains(&id) && !q.anchored.contains(&(id.clone(), *c))).collect::<Vec<_>>() {
                q.anchored.push((id.clone(), *c));
            }
            let lanes = match (places.get(&id).and_then(|p| p.carried_on), bytes_of(&pile, &id)) {
                (Some(c), _) => vec![c],
                (None, Some(b)) => of_entry(b, &pile, read, &alone),
                (None, None) => Vec::new(),
            };
            for c in lanes {
                let _ = q.push_on(&id, c, at);
            }
        }
    })
    .map(|(_, q)| q)
}

pub fn queue_on(home: &crate::home::Home, id: &str, at: u64) -> Result<(crate::queue::Pushed, crate::queue::Queue), crate::fault::Fault> {
    let s = crate::settings::Settings::read(home)?;
    let (set, alone) = (set_of(&s), alone_of(&s));
    if set.len() < 2 {
        return crate::queue::amend(home, |q| q.push(id, at));
    }
    let pile = home.ledger()?.pile()?;
    crate::queue::amend(home, |q| push(q, id, &pile.items, &set, &alone, at))
}

pub(crate) fn owe(shell: &mut crate::shell::Shell, id: &str) -> Result<crate::queue::Pushed, crate::fault::Fault> {
    use crate::queue::Pushed;
    let read = shell.audit.as_ref().is_some_and(|a| crate::ledgerx::anchored_of(&a.report).iter().any(|(h, _)| h == id));
    if read || shell.queue.anchored_here(id) {
        return Ok(Pushed::Anchored);
    }
    let home = shell.home.as_ref().ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoHome, String::new()))?;
    let pile = home.ledger()?.pile()?;
    if crate::retire::signed_after_hand_off(&pile.items).iter().any(|x| x.eq_ignore_ascii_case(id)) {
        return Err(crate::fault::Fault::unknown(format!("{} {id}", crate::retire::NOT_OWED)));
    }
    let (said, q) = queue_on(home, id, now())?;
    shell.queue = q;
    Ok(said)
}

pub(crate) fn keep_owed(shell: &mut crate::shell::Shell, id: String) {
    let act = crate::action::Action::QueueEntry { id: id.clone() };
    crate::trace::mark(act.feature());
    let got = match crate::action::held_back(shell, &act) {
        Some(k) => Err(crate::fault::Fault::known(k, String::new())),
        None => shell.may_write_entries().and_then(|()| owe(shell, &id)),
    };
    if let Err(f) = got {
        shell.trouble(f);
    }
}

pub fn after_anchored(data: &std::path::Path, addr: &str, ids: &[String], chain: u64) {
    after_on(data, addr, ids, Some(chain), Some(chain));
}

pub fn after_venue(data: &std::path::Path, addr: &str, id: &str, case_chain: u64, immediate: bool) {
    let ids = [id.to_string()];
    if immediate {
        after_on(data, addr, &ids, Some(case_chain), Some(case_chain));
    } else {
        after_on(data, addr, &ids, None, None);
    }
}

fn after_on(data: &std::path::Path, addr: &str, ids: &[String], anchored: Option<u64>, covered: Option<u64>) {
    let Some(home) = home_of(data, addr) else { return };
    let Ok(s) = crate::settings::Settings::read(&home) else { return };
    let set = set_of(&s);
    if set.len() < 2 {
        return;
    }
    let Ok(pile) = home.ledger().and_then(|l| l.pile()) else { return };
    let covered = covered.unwrap_or(set[0]);
    let at = now();
    let _ = crate::queue::amend(&home, |q| landed_on(q, &pile.items, &set, &alone_of(&s), ids, anchored, covered, at));
}

#[allow(clippy::too_many_arguments)]
fn landed_on(q: &mut crate::queue::Queue, pile: &[Vec<u8>], set: &[u64], alone: &[u64], ids: &[String], anchored: Option<u64>, covered: u64, at: u64) -> usize {
    let mut out = 0;
    for id in ids {
        let id = format!("0x{}", id.trim().trim_start_matches("0x").to_ascii_lowercase());
        let Some(b) = bytes_of(pile, &id) else { continue };
        if let Some(c) = anchored {
            out += q.anchored_out_on(std::slice::from_ref(&id), c);
        }
        for c in of_entry(b, pile, set, alone).into_iter().filter(|c| *c != covered) {
            let _ = q.push_on(&id, c, at);
        }
    }
    if let (Some(first), false) = (set.first(), alone.is_empty()) {
        withdraw(q, pile, *first, alone);
    }
    out
}

pub fn owed_on(q: &crate::queue::Queue) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = q.items.iter().filter(|i| !i.step.in_flight()).map(|i| (i.id.to_ascii_lowercase(), if i.chain == 0 { q.chain } else { i.chain })).collect();
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owed {
    Waiting,
    NoNode,
    Refused(String),
}

pub fn owed_why(q: &crate::queue::Queue, id: &str, reached: impl Fn(u64) -> bool) -> Vec<(u64, Owed)> {
    let mut out: Vec<(u64, Owed)> = q
        .items
        .iter()
        .filter(|i| i.id.eq_ignore_ascii_case(id) && !i.step.in_flight())
        .map(|i| {
            let c = if i.chain == 0 { q.chain } else { i.chain };
            let why = match &i.step {
                _ if !reached(c) => Owed::NoNode,
                crate::queue::Step::Refused { said } => Owed::Refused(said.clone()),
                _ => Owed::Waiting,
            };
            (c, why)
        })
        .collect();
    out.sort_by_key(|(c, _)| *c);
    out.dedup_by_key(|(c, _)| *c);
    out
}

pub fn owed_face(q: &crate::queue::Queue, id: &str, reached: impl Fn(u64) -> bool) -> galeed::json::Value {
    use galeed::json::Value;
    use galeed_cli::names as n;
    Value::Arr(
        owed_why(q, id, reached)
            .into_iter()
            .map(|(c, why)| {
                let why = match why {
                    Owed::Waiting => n::R_QUEUED.to_string(),
                    Owed::NoNode => crate::fault::Known::NoEndpoint.as_str().to_string(),
                    Owed::Refused(code) => code,
                };
                galeed_cli::cmd::obj(vec![(n::K_CHAIN, Value::Int(c)), (n::K_WHY, galeed_cli::cmd::s(&why))])
            })
            .collect(),
    )
}

pub fn reached(shell: &crate::shell::Shell) -> impl Fn(u64) -> bool + '_ {
    let first = shell.settings.chain_id().unwrap_or(0);
    move |c: u64| c == 0 || c == first || shell.endpoints.iter().any(|e| e.chain == c)
}

pub fn lanes_open(shell: &crate::shell::Shell) -> std::borrow::Cow<'_, crate::queue::Queue> {
    match open_lanes(&shell.queue, shell.settings.chain_id().unwrap_or(0), reached(shell)) {
        Some(q) => std::borrow::Cow::Owned(q),
        None => std::borrow::Cow::Borrowed(&shell.queue),
    }
}

fn open_lanes(queue: &crate::queue::Queue, first: u64, reached: impl Fn(u64) -> bool) -> Option<crate::queue::Queue> {
    let lane = |c: u64| if c == 0 { first } else { c };
    let waits = |c: u64| queue.items.iter().any(|i| lane(i.chain) == c && !i.step.in_flight());
    let mut fresh: Vec<u64> = queue.items.iter().filter(|i| !i.step.in_flight() && !matches!(i.step, crate::queue::Step::Refused { .. }) && reached(lane(i.chain))).map(|i| lane(i.chain)).collect();
    fresh.sort_unstable();
    fresh.dedup();
    let open = |c: u64| {
        reached(c)
            && match () {
                _ if fresh.contains(&first) => c == first,
                _ if !fresh.is_empty() => fresh.contains(&c),
                _ if waits(first) => c == first,
                _ => true,
            }
    };
    if queue.items.iter().all(|i| open(lane(i.chain))) {
        return None;
    }
    let mut q = queue.clone();
    q.items.retain(|i| open(lane(i.chain)));
    Some(q)
}

pub fn other_lanes(shell: &crate::shell::Shell, top: u64, pile: &[Vec<u8>]) -> Vec<(u64, Vec<String>)> {
    lanes_after(&shell.queue, shell.settings.chain_id().unwrap_or(0), top, reached(shell), pile)
}

fn lanes_after(queue: &crate::queue::Queue, first: u64, top: u64, reached: impl Fn(u64) -> bool, pile: &[Vec<u8>]) -> Vec<(u64, Vec<String>)> {
    let lane = |c: u64| if c == 0 { first } else { c };
    let refused = |c: u64| !queue.items.iter().any(|i| lane(i.chain) == c && !i.step.in_flight() && !matches!(i.step, crate::queue::Step::Refused { .. }));
    let mut chains: Vec<u64> = queue.items.iter().filter(|i| !i.step.in_flight()).map(|i| lane(i.chain)).filter(|c| *c != top && reached(*c)).collect();
    chains.sort_by_key(|c| (refused(*c), *c != first, *c));
    chains.dedup();
    let places = galeed_seal::queue::places_of(pile);
    let sizes: std::collections::BTreeMap<String, usize> = pile.iter().map(|b| (galeed::hexform::encode(&galeed::cryptox::sha256(b)), b.len())).collect();
    chains
        .into_iter()
        .filter_map(|c| {
            let mut one = queue.clone();
            one.items.retain(|i| lane(i.chain) == c);
            let (_, mut ids) = one.next_batch(usize::MAX, |id| places.get(&id.to_ascii_lowercase()).copied())?;
            let held: Vec<usize> = ids.iter().map_while(|id| sizes.get(&id.to_ascii_lowercase()).copied()).collect();
            ids.truncate(galeed_chain::send::batch_len(&held));
            (!ids.is_empty()).then_some((c, ids))
        })
        .collect()
}

fn many_chains(root: Option<&std::path::Path>) -> Option<crate::home::Home> {
    let home = root.and_then(|r| crate::home::Home::open(r).ok())?;
    crate::settings::Settings::read(&home).is_ok_and(|s| set_of(&s).len() > 1).then_some(home)
}

pub fn named_on(root: Option<&std::path::Path>, chain: u64, f: crate::fault::Fault) -> crate::fault::Fault {
    use crate::lang::{both_of, fill1, t, Key};
    let Some(home) = many_chains(root) else { return f };
    let kept = crate::settings::Settings::read(&home).ok();
    let at = crate::own::chain_in(kept.as_ref(), chain);
    if f.which() == Some(crate::fault::Known::InsufficientFunds) {
        let tail = format!("{} chain={chain}", f.tail());
        return f.retold(tail).said_as(Some(both_of(|| fill1(Key::FundsShortOn, &at))));
    }
    match f.what_key() {
        Some(k) => f.said_as(Some(both_of(|| format!("{at} \u{b7} {}", t(k))))),
        None => f,
    }
}

pub fn stalled(root: Option<&std::path::Path>, lane: &(u64, Vec<String>), f: crate::fault::Fault) -> crate::fault::Fault {
    let Some(home) = many_chains(root) else { return f };
    let f = named_on(root, lane.0, f);
    let said = f.which().map(|k| k.as_str().to_string()).unwrap_or_default();
    let _ = crate::queue::amend(&home, |q| q.mark_on(&lane.1, lane.0, crate::queue::Step::Refused { said }));
    f
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: u64 = 1;
    const ADDED: u64 = 10;
    const OTHER: u64 = 424_246;

    #[test]
    fn each_kind_of_entry_lands_on_the_chains_the_rule_names() {
        let set = [FIRST, ADDED];
        let on = |k: EntryType, t: &str, case: Option<u64>| chains(where_of(k, t), case, &set);
        for k in [EntryType::Genesis, EntryType::Annotation, EntryType::Keybinding] {
            assert_eq!(on(k, k.as_str(), Some(ADDED)), vec![FIRST], "{k:?}:只首链,带案的注记在内");
        }
        assert_eq!(on(EntryType::Other, "example.other/1", None), vec![FIRST], "不认得的种类:首链");
        for k in [EntryType::Amanah, EntryType::Succession, EntryType::Migration] {
            assert_eq!(on(k, k.as_str(), None), vec![FIRST, ADDED], "{k:?}:链集合每条链");
        }
        assert_eq!(on(EntryType::Other, DISPATCH_TYPE, Some(ADDED)), vec![FIRST, ADDED], "派遣:首链加案件链");
        assert_eq!(on(EntryType::Resignation, "resignation", Some(ADDED)), vec![FIRST, ADDED], "辞任:首链加案件链");
        assert_eq!(on(EntryType::Resignation, "resignation", Some(FIRST)), vec![FIRST], "案件在首链:只首链一笔");
        assert_eq!(on(EntryType::Judgment, "judgment", Some(ADDED)), vec![ADDED, FIRST], "裁决:场所在案件链自锚,首链补锚");
        assert_eq!(on(EntryType::Judgment, "judgment", Some(FIRST)), vec![FIRST], "案件在首链:场所那一笔即首链");
        assert_eq!(on(EntryType::Judgment, "judgment", None), vec![FIRST], "没有案件链:首链");
        assert_eq!(on(EntryType::Resignation, "resignation", Some(OTHER)), vec![FIRST], "案件链不在链集合:不另锚");
        assert_eq!(chains(Where::Every, None, &[FIRST]), vec![FIRST], "只有首链的家:每类都只首链");
        assert_eq!(chains(Where::FirstAndCase, Some(ADDED), &[FIRST]), vec![FIRST]);
        assert!(chains(Where::Every, None, &[]).is_empty(), "没定链即无处可锚");
    }

    fn entry(typ: &str, seq: u64, prev: Option<&[u8]>, body: &str) -> Vec<u8> {
        let key = galeed::cryptox::Privkey::from_bytes(&[0x5d; 32]).expect("a key");
        let author = galeed::hexform::encode(&key.address());
        let prev = prev.map(|p| galeed::hexform::encode(&galeed::cryptox::sha256(p)));
        let body = galeed::json::read(body.as_bytes()).expect("body");
        galeed::envelope::assemble(&author, typ, seq, prev.as_deref(), body, |unsigned| galeed::sign::sign_as(&key, unsigned, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| galeed::hexform::encode(&s.sig))).expect("signed").expect("canonical")
    }

    fn id(b: &[u8]) -> String {
        galeed::hexform::encode(&galeed::cryptox::sha256(b)).to_ascii_lowercase()
    }

    #[test]
    fn the_queue_holds_each_chain_apart_and_a_pass_adds_what_the_family_queued_on_the_first_alone() {
        let h32 = "0x".to_string() + &"ab".repeat(32);
        let c20 = "0x".to_string() + &"cd".repeat(20);
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let a = entry(galeed::body::AMANAH, 1, Some(&g), r#"{"text_md":"t","version":1}"#);
        let r = entry(galeed::body::RESIGNATION, 2, Some(&a), &format!(r#"{{"amanah":"{h32}","category":"unlawful-subject","clause":"c","statement_md":"","subjectRef":{{"chainId":{ADDED},"codeHash":"{h32}","contract":"{c20}","id":"{h32}","kind":"evm"}}}}"#));
        let n = entry(galeed::body::ANNOTATION, 3, Some(&r), r#"{"note_md":"n"}"#);
        let pile = vec![g.clone(), a.clone(), r.clone(), n.clone()];
        let set = [FIRST, ADDED];
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        for b in &pile[1..] {
            assert!(push(&mut q, &id(b), &pile, &set, &[], 1).landed());
        }
        assert_eq!(owed_on(&q).into_iter().filter(|(i, _)| *i == id(&a)).map(|(_, c)| c).collect::<Vec<_>>(), vec![FIRST, ADDED], "约法:两条链各一行");
        assert_eq!(owed_on(&q).into_iter().filter(|(i, _)| *i == id(&r)).map(|(_, c)| c).collect::<Vec<_>>(), vec![FIRST, ADDED], "辞任:首链与案件链");
        assert_eq!(owed_on(&q).into_iter().filter(|(i, _)| *i == id(&n)).map(|(_, c)| c).collect::<Vec<_>>(), vec![FIRST], "注记:只首链");
        assert_eq!(push(&mut q, &id(&a), &pile, &set, &[], 2), crate::queue::Pushed::InQueue, "再入一次不另立");
        q.anchored_out_on(&[id(&a)], FIRST);
        assert_eq!(owed_on(&q).into_iter().filter(|(i, _)| *i == id(&a)).map(|(_, c)| c).collect::<Vec<_>>(), vec![ADDED], "首链锚了,添的链那一笔仍欠着,看得见欠在哪条链");
        let mut family = crate::queue::Queue { chain: FIRST, ..Default::default() };
        for b in &pile[1..] {
            let _ = family.push(&id(b), 1);
        }
        assert_eq!(pass(&mut family, &pile, &set, &[], 2), 2, "件只入了首链:补约法与辞任各一条添的链");
        assert_eq!(pass(&mut family, &pile, &set, &[], 3), 0, "再过一遍无可补");
        let mut alone = crate::queue::Queue { chain: FIRST, ..Default::default() };
        let _ = alone.push(&id(&a), 1);
        assert_eq!(pass(&mut alone, &pile, &[FIRST], &[], 2), 0, "只有首链的家:同件");
    }

    #[test]
    fn a_send_that_lands_on_a_chain_takes_that_chains_row_out_of_the_queue_and_records_it() {
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let a = entry(galeed::body::AMANAH, 1, Some(&g), r#"{"text_md":"t","version":2}"#);
        let pile = vec![g.clone(), a.clone()];
        let set = [FIRST, ADDED];
        let v = id(&a);
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        assert!(push(&mut q, &v, &pile, &set, &[], 1).landed());
        assert_eq!(owed_on(&q).into_iter().map(|(_, c)| c).collect::<Vec<_>>(), vec![FIRST, ADDED], "the version is owed on both chains");
        assert_eq!(landed_on(&mut q, &pile, &set, &[], std::slice::from_ref(&v), Some(FIRST), FIRST, 2), 1, "the press lands on the first chain: its row leaves");
        assert_eq!(owed_on(&q), vec![(v.clone(), ADDED)], "the added chain's row stays until that chain has it");
        assert_eq!(landed_on(&mut q, &pile, &set, &[], std::slice::from_ref(&v), Some(ADDED), ADDED, 3), 1, "the follow lands on the added chain: that row leaves by the same exit");
        assert!(owed_on(&q).is_empty() && !q.has(&v), "nothing owed, nothing left for a frame to settle");
        assert!(q.anchored_on(&v, FIRST) && q.anchored_on(&v, ADDED), "each landing is recorded on its own chain");
        assert_eq!(landed_on(&mut q, &pile, &set, &[], std::slice::from_ref(&v), Some(ADDED), ADDED, 4), 0, "landing again takes nothing out");
        assert_eq!(q.anchored.iter().filter(|(x, c)| *x == v && *c == ADDED).count(), 1, "and records nothing twice");
        let h32 = "0x".to_string() + &"ab".repeat(32);
        let c20 = "0x".to_string() + &"cd".repeat(20);
        let j = entry(galeed::body::JUDGMENT, 2, Some(&a), &format!(r#"{{"amanah":"{h32}","decision":{{}},"subjectRef":{{"chainId":{ADDED},"codeHash":"{h32}","contract":"{c20}","id":"{h32}","kind":"evm"}},"verdict_md":"v"}}"#));
        let pile = vec![g, a, j.clone()];
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        assert!(push(&mut q, &id(&j), &pile, &set, &[], 1).landed());
        assert_eq!(landed_on(&mut q, &pile, &set, &[], &[id(&j)], Some(ADDED), ADDED, 2), 1, "the venue anchored the judgment on its case chain: that row leaves");
        assert_eq!(owed_on(&q), vec![(id(&j), FIRST)], "the first chain's anchor is still owed");
    }

    #[test]
    fn a_judgment_on_a_case_off_the_first_chain_gets_its_first_chain_anchor_after_the_venue_anchored_it() {
        let h32 = "0x".to_string() + &"ab".repeat(32);
        let c20 = "0x".to_string() + &"cd".repeat(20);
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let j = entry(galeed::body::JUDGMENT, 1, Some(&g), &format!(r#"{{"amanah":"{h32}","decision":{{}},"subjectRef":{{"chainId":{ADDED},"codeHash":"{h32}","contract":"{c20}","id":"{h32}","kind":"evm"}},"verdict_md":"v"}}"#));
        assert_eq!(of_entry(&j, &[], &[FIRST, ADDED], &[]), vec![ADDED, FIRST]);
        let set = [FIRST, ADDED];
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        let venue_anchored = ADDED;
        for c in of_entry(&j, &[], &set, &[]).into_iter().filter(|c| *c != venue_anchored) {
            let _ = q.push_on(&id(&j), c, 1);
        }
        assert_eq!(owed_on(&q), vec![(id(&j), FIRST)], "场所那一笔落地即算案件链有锚,首链另入队一次");
    }

    #[test]
    fn each_chain_is_its_own_lane_and_one_that_cannot_send_holds_back_only_itself() {
        const THIRD: u64 = 11;
        let item = |id: &str, chain: u64, step: crate::queue::Step| crate::queue::Queued { id: id.to_string(), at: 1, step, chain };
        let refused = || crate::queue::Step::Refused { said: "LOW_BALANCE".to_string() };
        let lanes = |q: &crate::queue::Queue, reached: &dyn Fn(u64) -> bool| {
            let mut l: Vec<u64> = open_lanes(q, FIRST, reached).as_ref().unwrap_or(q).items.iter().map(|i| i.chain).collect();
            l.sort_unstable();
            l.dedup();
            l
        };
        let all = |_: u64| true;
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, crate::queue::Step::Queued), item("a", ADDED, crate::queue::Step::Queued), item("a", THIRD, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![FIRST], "首链有可发的即首链先行");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", ADDED, crate::queue::Step::Queued), item("a", THIRD, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![ADDED, THIRD], "首链无欠:添的各链各成一道");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", ADDED, refused()), item("a", THIRD, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![THIRD], "发不成的那条链(有节点而读不成、没气费)不挡另一条添的链");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, refused()), item("b", FIRST, crate::queue::Step::Queued), item("a", ADDED, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![FIRST], "首链里还有可发的:首链整道先行,发不成的那一条跟着一同再试");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, refused()), item("a", ADDED, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![ADDED], "首链发不成也不挡添的链");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", ADDED, refused()), item("a", THIRD, refused())], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![ADDED, THIRD], "都发不成:各道照旧可再试");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", ADDED, crate::queue::Step::Queued), item("a", THIRD, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &|c| c != ADDED), vec![THIRD], "没节点的链放在一边");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", 0, crate::queue::Step::Queued), item("a", ADDED, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(lanes(&q, &all), vec![0], "旧形无链号的一行即首链");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, crate::queue::Step::Queued)], ..Default::default() };
        assert!(open_lanes(&q, FIRST, all).is_none(), "只有首链的家:队列原样");
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, crate::queue::Step::Submitted { tx: "0x1".into(), chain: FIRST, nonce: None }), item("a", ADDED, refused()), item("a", THIRD, crate::queue::Step::Queued)], ..Default::default() };
        assert_eq!(owed_why(&q, "A", |c| c != THIRD), vec![(ADDED, Owed::Refused("LOW_BALANCE".to_string())), (THIRD, Owed::NoNode)], "每条欠在哪条链、因为什么;在途的不算欠");
    }

    #[test]
    fn the_command_lines_owed_face_is_the_entry_pages_owed_rows_chain_by_chain() {
        const THIRD: u64 = 11;
        let item = |id: &str, chain: u64, step: crate::queue::Step| crate::queue::Queued { id: id.to_string(), at: 1, step, chain };
        let refused = || crate::queue::Step::Refused { said: "LOW_BALANCE".to_string() };
        let q = crate::queue::Queue { chain: FIRST, items: vec![item("a", FIRST, crate::queue::Step::Queued), item("a", ADDED, refused()), item("a", THIRD, crate::queue::Step::Queued), item("b", ADDED, crate::queue::Step::Queued)], ..Default::default() };
        let face = galeed::json::canonical_text(&owed_face(&q, "A", |c| c != THIRD));
        let want = format!(r#"[{{"chain":{FIRST},"why":"queued"}},{{"chain":{ADDED},"why":"LOW_BALANCE"}},{{"chain":{THIRD},"why":"{}"}}]"#, crate::fault::Known::NoEndpoint.as_str());
        assert_eq!(face, want, "逐链欠着与因,与条目页同取 owed_why:等着、发不成的拒因、没节点");
        assert_eq!(galeed::json::canonical_text(&owed_face(&q, "c", |_| true)), "[]", "不欠的条目答空");
    }

    fn ruled(prev: &[u8], chain: Option<u64>) -> Vec<u8> {
        let h32 = "0x".to_string() + &"ab".repeat(32);
        let c20 = "0x".to_string() + &"cd".repeat(20);
        let at = chain.map_or(String::new(), |c| format!(r#","subjectRef":{{"chainId":{c},"codeHash":"{h32}","contract":"{c20}","id":"{h32}","kind":"evm"}}"#));
        entry(galeed::body::JUDGMENT, 1, Some(prev), &format!(r#"{{"amanah":"{h32}","decision":{{}}{at},"verdict_md":"v"}}"#))
    }

    #[test]
    fn a_payout_document_goes_to_the_chain_it_names_and_a_client_note_to_its_declarations() {
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let decl = |chain: u64| entry(galeed_payout::KIND, 1, Some(&g), &format!(r#"{{"act":"referral","broker":"0x{}","chainId":{chain},"from":1,"payout":"0x{}","schedule":[{{"bps":1000}}],"until":2}}"#, "b1".repeat(20), "c1".repeat(20)));
        let note = |d: &[u8]| entry(galeed_payout::KIND, 2, Some(d), &format!(r#"{{"act":"client","client":"0x{}","declaration":"{}"}}"#, "e1".repeat(20), id(d)));
        let set = [FIRST, ADDED];
        for c in set {
            let d = decl(c);
            let x = note(&d);
            let pile = vec![g.clone(), d.clone(), x.clone()];
            assert_eq!((of_entry(&d, &pile, &set, &[]), of_entry(&x, &pile, &set, &[])), (vec![c], vec![c]), "victim: a broker whose declaration for the added chain waited in the Home chain's queue, where it counts for nothing");
        }
        let away = decl(OTHER);
        let pile = vec![g.clone(), away.clone()];
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        assert!(!push(&mut q, &id(&away), &pile, &set, &[], 1).landed() && !q.has(&id(&away)), "a chain this home no longer has: not sent to another in its stead");
    }

    #[test]
    fn with_the_switch_off_a_verdict_is_owed_on_its_cases_chain_alone_and_nothing_else_moves() {
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let (far, near) = (ruled(&g, Some(ADDED)), ruled(&g, Some(FIRST)));
        let set = [FIRST, ADDED];
        let mut s = crate::settings::Settings::default();
        assert!(rulings_on_home(&s), "a home written before the switch: on");
        set_rulings_on_home(&mut s, false);
        assert!(!rulings_on_home(&s));
        set_rulings_on_home(&mut s, true);
        assert!(rulings_on_home(&s) && s.extra.is_empty(), "on is not written: an older build reads the same settings");
        assert_eq!((of_entry(&far, &[], &set, &[]), of_entry(&far, &[], &set, &[ADDED])), (vec![ADDED, FIRST], vec![ADDED]), "victim: a judge on several chains who pays twice for each verdict");
        assert_eq!(of_entry(&near, &[], &set, &[ADDED]), vec![FIRST], "a case on the Home chain");
        assert_eq!(lanes(Where::CaseAndFirst, None, &set, &[ADDED]), vec![FIRST], "no case chain: the Home chain as before");
        assert_eq!(of_entry(&far, &[], &[FIRST], &[ADDED]), Vec::<u64>::new(), "the case's chain not read this time: not put on the Home chain in its stead");
        for (t, w) in [(EntryType::Resignation, "resignation"), (EntryType::Other, DISPATCH_TYPE)] {
            assert_eq!(lanes(where_of(t, w), Some(ADDED), &set, &[ADDED]), vec![FIRST, ADDED], "{w}: not this switch's");
        }
        assert_eq!(rulings_off_home(&[g.clone(), far.clone(), near.clone()], &set), vec![id(&far)]);
    }

    #[test]
    fn turned_off_takes_out_what_waits_for_the_home_chain_and_leaves_what_was_sent() {
        let g = entry(galeed::body::GENESIS, 0, None, r#"{"statement_md":"s"}"#);
        let j = ruled(&g, Some(ADDED));
        let pile = vec![g.clone(), j.clone()];
        let set = [FIRST, ADDED];
        let queued = || {
            let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
            landed_on(&mut q, &pile, &set, &[], &[id(&j)], Some(ADDED), ADDED, 1);
            let _ = q.push(&id(&g), 1);
            q
        };
        let mut q = queued();
        assert_eq!(owed_on(&q).len(), 2, "on: the verdict waits for the Home chain");
        assert_eq!(withdraw(&mut q, &pile, FIRST, &[ADDED]), 1);
        assert_eq!(owed_on(&q), vec![(id(&g), FIRST)], "only the verdict leaves");
        let mut q = queued();
        q.mark(&[id(&j)], crate::queue::Step::Submitted { tx: "0x1".into(), chain: FIRST, nonce: None });
        assert_eq!(withdraw(&mut q, &pile, FIRST, &[ADDED]), 0, "victim: one whose sent transaction is forgotten and never followed to its end");
        let mut q = crate::queue::Queue { chain: FIRST, ..Default::default() };
        let _ = q.push(&id(&j), 1);
        landed_on(&mut q, &pile, &set, &[ADDED], &[id(&j)], None, FIRST, 2);
        assert_eq!(owed_on(&q), vec![(id(&j), ADDED)], "off, and the venue did not anchor it itself: its case's chain alone is owed");
        assert_eq!(pass(&mut q, &pile, &set, &[ADDED], 3), 0, "a pass does not bring the Home chain back");
    }
}
