use crate::state::Shell;

pub fn is_state(why: &str) -> bool {
    crate::desk_fault::is_state(why)
}

pub(crate) fn clear_chain(s: &mut Shell) {
    s.chains_unread.clear();
    s.desk.referral.cases = None;
    s.desk.referral.cases_unread.clear();
    s.cases_read = false;
    s.cases_unqueried = 0;
    s.seats_unread.clear();
    s.cases_unqueried_off = 0;
    s.wallet_landed = false;
    s.watch_rows.clear();
    s.seats.clear();
    s.resolved.clear();
    s.seat_items.clear();
    s.amount_cap.clear();
    s.case_rows.clear();
    s.seats_kept.clear();
    crate::venue_data::stale(s);
}

pub fn read_chain_then(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool, then: Option<fn(&mut Shell, Option<&dyn crate::work::Window>, bool)>) {
    read_chain_on(s, ctx, pressed, then, None, None);
}

pub fn read_chain(s: &mut Shell) {
    read_chain_then(s, None, false, None);
}

pub fn read_chain_over(s: &mut Shell, line: crate::publish::Wire) {
    read_chain_on(s, None, false, None, Some(line), None);
}

pub fn read_chain_at(s: &mut Shell, at: &str) {
    read_chain_on(s, None, false, None, None, Some(at.to_ascii_lowercase()));
}

pub(crate) fn read_chain_on(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool, then: Option<fn(&mut Shell, Option<&dyn crate::work::Window>, bool)>, over: Option<crate::publish::Wire>, only: Option<String>) {
    let only_n = only.clone();
    let narrow = move |subs: &mut Vec<crate::watch::Item>| {
        if let Some(at) = &only_n {
            subs.retain(|i| i.standard || i.contract.eq_ignore_ascii_case(at));
        }
    };
    s.chain_by_person = pressed;
    s.chain_status_said = None;
    if s.draft.is_none() {
        s.read_studio();
    }
    let (Some(key), Some(addr)) = (s.key().map(str::to_string), s.account()) else {
        clear_chain(s);
        s.chain_says = Some(crate::endpoints::NO_SECTION.to_string());
        return;
    };
    let versions = match s.my_versions() {
        Ok(v) => v,
        Err(_) => {
            clear_chain(s);
            s.chain_says = Some(crate::ledger::REFUSED_KEY.to_string());
            return;
        }
    };
    let rows_here = s.ledger.as_ref().map(|l| l.rows().map(<[_]>::len).unwrap_or(0)).unwrap_or_else(|| crate::ledger::read(&s.data, &addr).rows().map(<[_]>::len).unwrap_or(0));
    if versions.is_empty() && rows_here > 0 && s.left_watch().is_empty() {
        clear_chain(s);
        s.cases_read = true;
        s.chain_says = Some(NOT_PUBLISHED.to_string());
        return;
    }
    if over.is_none() {
        if let Err(why) = crate::endpoints::load(&s.data, &addr) {
            clear_chain(s);
            s.chain_says = Some(why.to_string());
            return;
        }
    }
    if versions.is_empty() && rows_here == 0 {
        let (data, who) = (s.data.clone(), crate::account::Signer::of(&s.data, &key));
        let draft = s.draft.clone().unwrap_or_default();
        let body = draft.body();
        let ctx2 = ctx.map(|c| c.handle());
        let only_k = only.clone();
        crate::desk_action::read(s, ctx, pressed, READ_CHAIN, move || {
            let got = crate::watch::from_registry(&data, &who, over.as_ref()).and_then(|crate::watch::Rebuilt { versions, docs, keys }| {
                let mut subs = crate::watch::subscriptions(&versions);
                narrow(&mut subs);
                if subs.is_empty() {
                    return Err(NO_VENUES.to_string());
                }
                let offered = docs.iter().map(|(id, _)| id.to_ascii_lowercase()).collect();
                let index = crate::resolve::index(&versions, &offered, &|_: &str| None);
                let addr = who.account().to_string();
                Ok(found_each(Ask { lines: lines_of(&data, &addr, &subs, over.as_ref()), data, addr, keys, subs, index, body, quotes: draft.quotes, only: only_k }))
            });
            Box::new(move |s: &mut Shell| {
                land_each(s, got);
                if let Some(next) = then {
                    next(s, crate::work::of(&ctx2), pressed);
                }
            })
        });
        return;
    }
    if s.ledger.is_none() {
        s.read_ledger();
    }
    let mut subs = match s.my_subscriptions() {
        Ok(subs) => subs,
        Err(why) => {
            clear_chain(s);
            s.cases_read = true;
            s.chain_says = Some(why);
            return;
        }
    };
    subs.extend(s.left_watch().into_iter().flat_map(|(_, items)| items));
    narrow(&mut subs);
    if subs.is_empty() {
        clear_chain(s);
        s.cases_read = true;
        s.chain_says = Some(NO_VENUES.to_string());
        return;
    }
    let offered = match crate::resolve::offered_here(&s.data, &addr) {
        Ok(o) => o,
        Err(why) => {
            clear_chain(s);
            s.cases_read = true;
            s.chain_says = Some(why);
            return;
        }
    };
    let versions = s.all_versions();
    let anchored: Vec<(String, Option<u64>)> = versions.iter().map(|v| (v.entry_id.clone(), crate::ledger::anchored_on(&s.data, &addr, &v.entry_id))).collect();
    let set = crate::endpoints::home_chains(&s.data, &addr).unwrap_or_default();
    let on_chains: Vec<(String, Vec<u64>)> = match s.audit.report.as_ref() {
        Some(r) if set.len() > 1 => {
            let per: Vec<(u64, std::collections::BTreeSet<String>)> = set.iter().map(|c| (*c, crate::auditx::anchored_on(r, *c))).collect();
            versions.iter().map(|v| (v.entry_id.clone(), per.iter().filter(|(_, ids)| ids.contains(&v.entry_id.to_ascii_lowercase())).map(|(c, _)| *c).collect())).collect()
        }
        _ => Vec::new(),
    };
    let keys = match crate::ledger::seat_lineage(&s.data, &addr, &key) {
        Ok(k) => k,
        Err(why) => {
            clear_chain(s);
            s.cases_read = true;
            s.chain_says = Some(why);
            return;
        }
    };
    let draft = s.draft.clone().unwrap_or_default();
    let body = draft.body();
    let first = over.clone().unwrap_or_else(|| s.line_first());
    let ctx2 = ctx.map(|c| c.handle());
    let data = s.data.clone();
    crate::desk_action::read(s, ctx, pressed, READ_CHAIN, move || {
        let got = crate::resolve::offered_read(&data, &addr, &first, &versions, offered).map(|offered| {
            let index = crate::resolve::index_on(&versions, &offered, &|id: &str| anchored.iter().find(|(e, _)| e == id).and_then(|(_, a)| *a), &|id: &str| on_chains.iter().find(|(e, _)| e == id).map(|(_, c)| c.clone()).unwrap_or_default());
            found_each(Ask { lines: lines_of(&data, &addr, &subs, over.as_ref()), data: data.clone(), addr: addr.clone(), keys, subs, index, body, quotes: draft.quotes, only })
        });
        Box::new(move |s: &mut Shell| {
            land_each(s, got);
            if let Some(next) = then {
                next(s, crate::work::of(&ctx2), pressed);
            }
        })
    });
}

pub const NO_VENUES: &str = "cases.no-venues";

pub const NOT_PUBLISHED: &str = "cases.not-published";

pub const READ_CHAIN: crate::desk_task::Read = crate::desk_task::Read::CaseChain;

pub const NO_LEDGER_HERE: &str = "cases.no-ledger";

pub const NO_LEDGER_HERE_BODY: &str = "cases.no-ledger.body";

pub const LINEAGE_UNREAD: &str = crate::ledger::LINEAGE_UNREAD;

pub fn lines_of(data: &std::path::Path, addr: &str, subs: &[crate::watch::Item], over: Option<&crate::publish::Wire>) -> Vec<(u64, Result<crate::publish::Wire, String>)> {
    if let Some(w) = over {
        return vec![(w.chain_id, Ok(w.clone()))];
    }
    let set = crate::endpoints::home_chains(data, addr).unwrap_or_default();
    let mut chains: Vec<u64> = set.iter().copied().filter(|c| subs.iter().any(|i| i.chain_id == *c)).collect();
    for i in subs {
        if !chains.contains(&i.chain_id) {
            chains.push(i.chain_id);
        }
    }
    chains
        .into_iter()
        .map(|c| {
            let line = if set.is_empty() || set.contains(&c) { crate::endpoints::press_line(data, addr, c, "") } else { Err(crate::align::R_NOT_ADDED.to_string()) };
            (c, line)
        })
        .collect()
}

pub(crate) fn land_each(s: &mut Shell, got: Result<Each, String>) {
    let each = match got {
        Ok(each) => each,
        Err(why) => return land(s, Err(why), Vec::new(), &[]),
    };
    let failed: Vec<(u64, String)> = each.iter().filter_map(|(c, r)| r.as_ref().err().map(|(e, _)| (*c, e.clone()))).collect();
    let missed: usize = each.iter().filter_map(|(_, r)| r.as_ref().err().map(|(_, n)| *n)).sum();
    let mut read: Vec<Landed> = each.into_iter().filter_map(|(_, r)| r.ok()).collect();
    if read.is_empty() {
        let why = failed.first().map(|(_, w)| w.clone()).unwrap_or_else(|| NO_VENUES.to_string());
        return land(s, Err(why), failed, &[]);
    }
    let first = s.first_chain();
    let at = read.iter().position(|(_, c, _)| *c == first).unwrap_or(0);
    let partly: Vec<u64> = read.iter().filter(|(f, _, _)| f.unqueried > 0).map(|(_, c, _)| *c).collect();
    let (mut found, chain, mut known) = read.remove(at);
    found.unqueried += missed;
    let mut times = vec![(chain, found.now)];
    for (f, c, k) in read {
        times.push((c, f.now));
        known.merge(k);
        found.seats.extend(f.seats);
        found.caps.extend(f.caps);
        found.rows.extend(f.rows);
        found.unqueried += f.unqueried;
        found.unread.extend(f.unread);
        found.not_ours += f.not_ours;
    }
    land(s, Ok((found, chain, known)), failed, &partly);
    s.cases_unqueried_off = missed;
    for (c, t) in times {
        s.keep_time(c, t, None);
    }
}

pub fn found_each(ask: Ask) -> Each {
    let ask = std::sync::Arc::new(ask);
    let asked = |c: u64| ask.subs.iter().filter(|i| i.chain_id == c).count();
    let mut out: Each = ask.lines.iter().filter_map(|(c, l)| l.as_ref().err().map(|e| (*c, Err((e.clone(), asked(*c)))))).collect();
    let lines: Vec<(u64, crate::publish::Wire)> = ask.lines.iter().filter_map(|(c, l)| l.as_ref().ok().map(|w| (*c, w.clone()))).collect();
    let a = ask.clone();
    let got = crate::endpoints::together(lines, move |_, wire: crate::publish::Wire| found_on(&a, &wire));
    for (c, g) in got {
        out.push((c, match g {
            crate::endpoints::Got::Read(x) => Ok(x),
            other => Err((crate::endpoints::said_of(&other).unwrap_or_default(), asked(c))),
        }));
    }
    let order: Vec<u64> = ask.lines.iter().map(|(c, _)| *c).collect();
    out.sort_by_key(|(c, _)| order.iter().position(|x| x == c));
    out
}

pub struct Ask {
    pub lines: Vec<(u64, Result<crate::publish::Wire, String>)>,
    pub data: std::path::PathBuf,
    pub addr: String,
    pub keys: Vec<String>,
    pub subs: Vec<crate::watch::Item>,
    pub index: Vec<crate::resolve::Indexed>,
    pub body: galeed::json::Value,
    pub quotes: Vec<crate::amanah::Quote>,
    pub only: Option<String>,
}

pub type Each = Vec<(u64, Result<Landed, (String, usize)>)>;

pub(crate) type Landed = (crate::publish::Found, u64, crate::blocktime::Known);

pub(crate) fn land(s: &mut Shell, got: Result<(crate::publish::Found, u64, crate::blocktime::Known), String>, failed: Vec<(u64, String)>, partly: &[u64]) {
    let before = last_read(s);
    let unread: Vec<u64> = failed.iter().map(|(c, _)| *c).chain(partly.iter().copied()).collect();
    clear_chain(s);
    let acct = s.account().unwrap_or_default();
    s.chain_words = crate::endpoints::home_chains(&s.data, &acct).unwrap_or_default().into_iter().map(|c| (c, crate::own::chain_word(&s.data, &acct, c))).collect();
    s.chains_unread = failed.into_iter().map(|(c, why)| (c, crate::own::chain_word(&s.data, &acct, c), why)).collect();
    match got {
        Ok((found, chain, known)) => {
            s.chain_says = None;
            s.moments.merge(known);
            s.cases_read = true;
            s.cases_unqueried = found.unqueried;
            crate::gstats::drop_short(s);
            s.seats_unread = found.unread;

            s.chain_now = found.now;
            s.chain_id = chain;
            let mut caps = found.caps.into_iter();
            for (item, seat, r) in found.seats {
                let pick = crate::verdict::Pick::of(&seat, Some(&item));
                s.case_rows.push((pick.key(), seat.parties.join(PARTIES_JOIN), pick.at));
                s.seat_items.push(item);
                s.resolved.push(r);
                s.seats.push(seat);
                s.amount_cap.push(caps.next().flatten());
            }
            s.watch_rows = found.rows;
            keep_last(s, before, &|chain| unread.contains(&chain));
            let seats = s.seats.clone();
            s.accept_sent.retain(|(c, n, _)| seats.iter().any(|x| x.case_id == *c && x.seat == *n && x.accepted == 0));
            crate::desk_trace::mark(galeed::marks::Feature::J5);
        }
        Err(why) => {
            s.cases_read = is_state(&why);
            if !s.cases_read {
                keep_last(s, before, &|_| true);
            }
            s.chain_says = Some(why);
        }
    }
}

struct LastRead {
    item: crate::watch::Item,
    seat: crate::watch::Seat,
    resolved: crate::resolve::Resolved,
    cap: Option<String>,
}

fn last_read(s: &mut Shell) -> Vec<LastRead> {
    let mut caps = std::mem::take(&mut s.amount_cap).into_iter();
    let seats = std::mem::take(&mut s.seats).into_iter().zip(std::mem::take(&mut s.seat_items)).zip(std::mem::take(&mut s.resolved));
    seats.map(|((seat, item), resolved)| LastRead { item, seat, resolved, cap: caps.next().flatten() }).collect()
}

fn keep_last(s: &mut Shell, before: Vec<LastRead>, unread: &dyn Fn(u64) -> bool) {
    if s.desk.reading_only {
        return;
    }
    for x in before.into_iter().filter(|x| unread(x.item.chain_id)) {
        let pick = crate::verdict::Pick::of(&x.seat, Some(&x.item));
        let key = pick.key();
        if s.case_rows.iter().any(|(k, _, _)| *k == key) {
            continue;
        }
        s.case_rows.push((key.clone(), x.seat.parties.join(PARTIES_JOIN), pick.at));
        s.seat_items.push(x.item);
        s.resolved.push(x.resolved);
        s.seats.push(x.seat);
        s.amount_cap.push(x.cap);
        s.seats_kept.push(key);
    }
}

pub fn kept_at(s: &Shell, i: usize) -> bool {
    !s.seats_kept.is_empty() && s.case_rows.get(i).is_some_and(|(k, _, _)| s.seats_kept.contains(k))
}

pub fn seats_read(s: &Shell) -> (Vec<crate::watch::Seat>, Vec<crate::watch::Item>) {
    s.seats.iter().cloned().zip(s.seat_items.iter().cloned()).enumerate().filter(|(i, _)| !kept_at(s, *i)).map(|(_, x)| x).unzip()
}

pub fn case_kept(s: &Shell, at: &str, case_id: &str) -> bool {
    (0..s.seats.len()).any(|i| kept_at(s, i) && s.seats[i].case_id.eq_ignore_ascii_case(case_id) && s.seat_items.get(i).is_some_and(|it| s.seats[i].venue_at(it).eq_ignore_ascii_case(at)))
}

pub fn not_all_read(s: &Shell) -> bool {
    !s.chains_unread.is_empty() || s.cases_unqueried > 0 || s.chain_says.as_deref().is_some_and(|w| !is_state(w))
}

pub fn short_said(s: &Shell) -> &'static str {
    if not_all_read(s) { crate::lang::t(crate::lang::Key::ReadShort) } else { "" }
}

pub fn whole(s: &Shell) -> bool {
    s.cases_read && s.chains_unread.is_empty() && s.cases_unqueried == 0
}

pub fn none_said(s: &Shell, none: crate::lang::Key) -> crate::lang::Key {
    match (s.cases_read, whole(s)) {
        (false, _) => crate::lang::Key::U4ChainUnread,
        (true, false) => crate::lang::Key::ReadShort,
        (true, true) => none,
    }
}

pub(crate) fn found_on(a: &Ask, wire: &crate::publish::Wire) -> Result<Landed, String> {
    let record = crate::checked::Checked::open(&a.data, &a.addr);
    let found = crate::publish::discover(wire, &a.keys, &a.subs, &crate::publish::Binding { index: &a.index, body: &a.body, quotes: &a.quotes, registry: (!wire.registry.is_empty()).then_some(wire.registry.as_str()) }, Some(&record));
    record.save_said();
    let mut f = found?;
    f.seats.retain(|(item, seat, _)| a.only.as_deref().is_none_or(|at| seat.venue_at(item).eq_ignore_ascii_case(at)));
    for (item, seat, _) in &f.seats {
        crate::money::learn(&a.data, &a.addr, item.chain_id, &seat.token);
    }
    let blocks: Vec<u64> = f.seats.iter().filter(|(item, _, _)| item.chain_id == wire.chain_id).filter_map(|(_, seat, _)| seat.block).collect();
    let known = crate::blocktime::settle_wire(&a.data, &a.addr, wire, &blocks);
    Ok((f, wire.chain_id, known))
}

pub(crate) const PARTIES_JOIN: &str = " ";
