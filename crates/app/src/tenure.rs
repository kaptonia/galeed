use crate::publish::Line;
use crate::roster::{self, Judge, Sent};
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_cli::v4;
use galeed_roster as ro;
use std::path::{Path, PathBuf};

pub const WATCH_FILE: &str = galeed_store::places::fixed::ROSTER_WATCH;
pub const R_UNCONFIRMED: &str = "succeed-unconfirmed";
pub const R_TO: &str = "succeed-to";
pub const R_EXISTING: &str = "already-succeeded";
pub const R_CYCLE: &str = "succeed-cycle";
pub const R_NOT_OWN: &str = "succeed-not-own";
pub const REFUSALS: [&str; 4] = [R_UNCONFIRMED, R_TO, R_EXISTING, R_CYCLE];

pub mod key {
    pub const LISTED: &str = "listed";
    pub const FINAL: &str = "final";
    pub const TRAIL: &str = "trail";
    pub const PENDING: &str = "pending";
    pub const MARK: &str = "mark";
    pub const STATE: &str = "state";
    pub const ROWS: &str = "rows";
    pub const TO: &str = "to";
    pub const BLOCK: &str = "blockNumber";
}
pub const STATE_OPEN: &str = "open";
pub const STATE_KEPT: &str = "kept";
pub const STATE_REMOVED: &str = "removed";

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn canon(a: &str) -> String {
    crate::amanah::canon_addr(a)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SucceedForm {
    pub to: Option<crate::moves::NewKey>,
    pub understood: bool,
    pub out: Option<std::path::PathBuf>,
}

pub fn handed_over(logs: &ro::Logs, guild: &str) -> Option<Value> {
    let guild = canon(guild);
    let current = ro::current(logs, &guild);
    (current != guild).then(|| Value::Obj(vec![(key::TO.to_string(), s(&current))]))
}


pub fn existing_record(logs: &ro::Logs, guild: &str) -> Option<Value> {
    let guild = canon(guild);
    let d = ro::Book::of(logs).pending(&guild).cloned()?;
    let mut m = vec![(key::BLOCK.to_string(), Value::Int(d.block_number)), (key::TO.to_string(), s(&d.to))];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Some(Value::Obj(m))
}

fn confirmed(form: &SucceedForm) -> bool {
    form.understood
}


pub fn guard(existing: Option<&Value>, form: &SucceedForm, from: &str) -> Result<crate::moves::NewKey, (&'static str, Value)> {
    if let Some(r) = existing {
        return Err((R_EXISTING, r.clone()));
    }
    let Some(new) = form.to.clone() else { return Err((R_TO, Value::Null)) };
    if new.address().is_some_and(|a| galeed_cli::succession::to_itself(from, &a)) {
        return Err((R_CYCLE, Value::Null));
    }
    if !confirmed(form) {
        return Err((R_UNCONFIRMED, Value::Null));
    }
    Ok(new)
}

pub fn republish_after(data: &Path, guild: &str, from: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, now: u64, ask: crate::company::Ask, step: &dyn Fn(u8)) -> Result<(), Value> {
    let old = roster::fetch(w, from).map_err(|e| roster::refused(&e))?;
    let at = roster::on_chain(data, guild, Some(key)).map_err(|e| roster::refused(&e))?;
    step(2);
    match roster::latest_roster(&old, from) {
        Ok(latest) => {
            let logs = roster::fetch(w, &at).map_err(|e| roster::refused(&e))?;
            let mut chain = roster::Draft::default();
            chain.adopt(&latest);
            let built = roster::build(&chain, &at, w.chain_id, now);
            let shown = roster::diff(&built, &logs, &at);
            let sent = roster::publish(data, guild, key, w, &built, &shown, &logs, now, ask)?;
            roster::Book::record_on_disk(data, guild, &built, &sent).map_err(|e| roster::refused(&e))?;
        }
        Err(roster::ADOPT_NONE) => {}
        Err(e) => return Err(roster::refused(e)),
    }
    step(3);
    if let Some(card) = roster::card_cells(&crate::namecard::standing_card(&old, from)) {
        roster::card_publish(data, guild, key, w, &card, now, ask)?;
    }
    step(4);
    if let Some(c) = roster::covenant_standing(&old, w.chain_id, from) {
        let mut chain = roster::Draft::default();
        chain.adopt_covenant(&c);
        roster::covenant_publish(data, guild, key, w, &chain, now, ask)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn succeed(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &Line, chain: u64, registry: &str, logs: &ro::Logs, form: &SucceedForm, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let account = canon(guild);
    let cm = crate::company::mode_read(data, &account).map_err(|e| roster::refused(&e))?;
    let guild = cm.as_ref().map_or_else(|| roster::signed_from(key), |c| c.company.clone());
    let refused_as = |why: &str, rec: Value| Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false)), (n::K_REASON.to_string(), s(why)), (key::TO.to_string(), rec)]);
    let new = guard(handed_over(logs, &guild).as_ref(), form, &guild).map_err(|(why, rec)| refused_as(why, rec))?;
    crate::moves::own(&new, galeed::literals::SEAT_GUILD)?;
    let ready = crate::moves::ready(data, &new, chain).map_err(|why| roster::refused(&why))?;
    let to = ready.to();
    if galeed_cli::succession::to_itself(&guild, &to) {
        return Err(refused_as(R_CYCLE, Value::Null));
    }
    if let Err(why) = crate::moves::nothing_of_its_own(data, &account, line, chain, &to) {
        return Err(refused_as(&why, s(&to)));
    }
    let a = v4::SucceedIn { from: guild.clone(), to: to.clone(), chain };
    let failed: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let own = |why: String| {
        *failed.borrow_mut() = Some(why);
        galeed_cli::cmd::Misuse::new(galeed_cli::codes::Reason::Args, galeed_cli::out::Subject::Program, galeed_cli::out::Said::NotShape)
    };
    let said = |m: galeed_cli::cmd::Misuse| roster::refused(&failed.borrow_mut().take().unwrap_or_else(|| m.text()));
    if let Some(cm) = cm {
        let (net, eps) = line.open(chain).map_err(|e| roster::refused(&e))?;
        let c = v4::Collect::new(Some(key));
        let face = v4::succeed_run(&v4::Signer::Company(&c), &mut v4::Conn::Held(&net, &eps), &a, &ready.taker(), &mut |_| Ok(())).map_err(said)?;
        if face.get(n::K_OK) != Some(&Value::Bool(true)) {
            return Err(face);
        }
        let part = v4::company::part_declare(v4::company::gathered(&c.take())?, &a.from, &a.to);
        galeed::marks::mark(galeed::marks::Feature::G5);
        return roster::company_sent(crate::company::export(data, &account, &cm, Some(key), &net, &eps, chain, part, ask, now));
    }
    let household = crate::account::root_of(data, &account);
    let mut calls: Vec<Value> = Vec::new();
    let mut make = || line.open(chain).map_err(own);
    let mut face = v4::succeed_run(&v4::Signer::Key(Some(key)), &mut v4::Conn::Make(&mut make), &a, &ready.taker(), &mut |c: &[Value]| {
        calls.extend_from_slice(c);
        Ok(())
    })
    .map_err(said)?;
    if face.get(n::K_OK) != Some(&Value::Bool(true)) {
        return Err(face);
    }
    if crate::moves::landed(&face) {
        let carried = crate::moves::carry_on(data, &account, chain, &guild, key, &ready.taker());
        if let Err(why) = crate::moves::keep_carry(data, &account, &guild, &to, &carried) {
            face = galeed_cli::cmd::with(face, galeed::answer::REFUSED, Value::Str(why));
        }
        face = crate::moves::carried_face(face, &carried);
        let retired = crate::moves::settle_landed(data, &household, &guild, &to).map_err(|e| galeed_cli::cmd::with(face.clone(), galeed::answer::REFUSED, Value::Str(e)))?;
        let swept = matches!(ready, crate::moves::Ready::Key(_)).then(|| crate::moves::swept_said(crate::moves::sweep_on_move(data, &household, line, chain, key, &to)));
        let paused = !logs.active(&guild);
        let status = match (&ready, paused) {
            (crate::moves::Ready::Key(k), true) => {
                let sent = line.open(chain).and_then(|(net, eps)| {
                    let reg = crate::panel::hex20(registry).ok_or_else(|| crate::publish::SHAPE.to_string())?;
                    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
                    net.send_call(&eps, chain, k, &v4::status_call(false, reg), &mut weakest).map(|(sg, r)| galeed_cli::net::receipt_face(&sg, &r)).map_err(|f| crate::publish::says_of(&f))
                });
                sent.unwrap_or_else(|why| roster::refused(&why))
            }
            (_, true) => s(crate::publish::R_NEW_KEY_ELSEWHERE),
            _ => Value::Null,
        };
        let mut after = vec![(K_REPUBLISH.to_string(), Value::Arr(vec![s(ro::KIND_ROSTER), s(ro::KIND_GUILDCARD), s(ro::KIND_GUILDAMANAH)])), ("retired".to_string(), retired), (n::K_STATUS.to_string(), status)];
        after.extend(swept.map(|w| (crate::moves::K_SWEPT.to_string(), w)));
        after.sort_by(|x, y| x.0.cmp(&y.0));
        let after = Value::Obj(after);
        face = galeed_cli::cmd::with(face, crate::publish::K_AFTER, after);
    }
    galeed::marks::mark(galeed::marks::Feature::G5);
    let calls = if calls.is_empty() { None } else { Some(roster::write_calls(data, &account, &calls_stem(&face), &calls)?) };
    Ok(Sent { face, calls })
}

pub const K_REPUBLISH: &str = "republish";

pub fn left_after(sent: Sent, why: &Value) -> Sent {
    let after = sent.face.get(crate::publish::K_AFTER).cloned().unwrap_or(Value::Obj(Vec::new()));
    let said = Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false)), ("says".to_string(), s(&roster::reason_of(why)))]);
    let after = galeed_cli::cmd::with(after, crate::publish::K_REPUBLISHED, said);
    Sent { face: galeed_cli::cmd::with(sent.face, crate::publish::K_AFTER, after), ..sent }
}

pub fn calls_stem(face: &Value) -> String {
    face.get(n::RD_TO).and_then(Value::as_str).map(|t| format!("declare-{t}")).unwrap_or_default()
}

pub const NOT_LISTED: &str = "tenure-not-listed";

fn watch_path(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &canon(guild)).map(|p| p.join(WATCH_FILE))
}

pub fn watch_book(data: &Path, guild: &str) -> Result<Vec<(String, String, String)>, String> {
    let Some(v) = crate::kept::load(watch_path(data, guild).as_deref())? else { return Ok(Vec::new()) };
    Ok(match v.get(key::ROWS) {
        Some(Value::Arr(a)) => a
            .iter()
            .filter_map(|r| Some((r.get(key::LISTED)?.as_str()?.to_string(), r.get(key::STATE)?.as_str()?.to_string(), r.get(key::MARK).and_then(Value::as_str).unwrap_or_default().to_string())))
            .collect(),
        _ => Vec::new(),
    })
}

fn write_watch(data: &Path, guild: &str, rows: &[(String, String, String)]) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = watch_path(data, guild).ok_or_else(|| guild.to_string())?;
    let rows: Vec<Value> = rows.iter().map(|(l, st, m)| Value::Obj(vec![(key::LISTED.to_string(), s(l)), (key::MARK.to_string(), s(m)), (key::STATE.to_string(), s(st))])).collect();
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))]))
}

pub fn mark_of(logs: &ro::Logs, listed: &str) -> String {
    let keys = ro::record_keys(logs, &canon(listed));
    let at = logs.declarations.iter().filter(|d| keys.contains(&d.emitter)).map(|d| (d.block_number, d.log_index)).chain(logs.accessions.iter().filter(|x| keys.contains(&x.emitter) || keys.contains(&x.holder)).map(|x| (x.block_number, x.log_index))).max();
    at.map(|(b, i)| format!("{b}:{i}")).unwrap_or_default()
}

pub fn watch_rows(judges: &[Judge], logs: &ro::Logs, book: &[(String, String, String)]) -> Vec<Value> {
    rows_of(judges, logs, book, true)
}


fn handled_at(state: &str, at: &str, mark: &str) -> bool {
    state != STATE_REMOVED && at == mark
}


fn rows_of(judges: &[Judge], logs: &ro::Logs, book: &[(String, String, String)], pending_rows: bool) -> Vec<Value> {
    let replay = ro::Book::of(logs);
    let mut out = Vec::new();
    for j in judges {
        let listed = canon(&j.addr);
        let id = replay.identity(&listed);
        let pending = replay.pending(&id.final_addr).map(|d| d.to.clone());
        if id.trail.is_empty() && (pending.is_none() || !pending_rows) {
            continue;
        }
        let mark = mark_of(logs, &listed);
        let state = book.iter().find(|(l, st, m)| *l == listed && handled_at(st, m, &mark)).map_or(STATE_OPEN.to_string(), |(_, st, _)| st.clone());
        out.push(Value::Obj(vec![
            (key::FINAL.to_string(), s(&id.final_addr)),
            (key::LISTED.to_string(), s(&listed)),
            (key::MARK.to_string(), s(&mark)),
            (key::PENDING.to_string(), pending.map_or(Value::Null, Value::Str)),
            (key::STATE.to_string(), s(&state)),
            (key::TRAIL.to_string(), Value::Arr(id.trail.into_iter().map(Value::Str).collect())),
        ]));
    }
    galeed::marks::mark(galeed::marks::Feature::G6);
    out
}

pub const NO_OPEN_ROW: &str = "tenure-no-open-row";

pub fn open_row(data: &Path, guild: &str, line: &Line, chain: u64, registry: &str, judges: &[Judge], listed: &str) -> Result<(String, String), String> {
    let logs = crate::moves::successions_kept(data, guild, line, chain, registry, judges)?;
    let book = watch_book(data, guild)?;
    open_in(&watch_rows(judges, &logs, &book), listed)
}

fn open_in(rows: &[Value], listed: &str) -> Result<(String, String), String> {
    let text = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    rows.iter()
        .find(|r| text(r, key::LISTED) == canon(listed) && text(r, key::STATE) == STATE_OPEN)
        .map(|r| (text(r, key::FINAL), text(r, key::MARK)))
        .ok_or_else(|| NO_OPEN_ROW.to_string())
}

pub fn keep_listed(data: &Path, guild: &str, listed: &str, mark: &str) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut book = watch_book(data, guild)?;
    book.retain(|(l, ..)| *l != canon(listed));
    book.push((canon(listed), STATE_KEPT.to_string(), mark.to_string()));
    write_watch(data, guild, &book)?;
    galeed::marks::mark(galeed::marks::Feature::G6);
    Ok(())
}

pub fn update_listed(data: &Path, guild: &str, draft: &mut roster::Draft, listed: &str, fin: &str, mark: &str) -> Result<bool, String> {
    if crate::key::Address::parse(fin.trim()).is_none() {
        return Err(crate::publish::SHAPE.to_string());
    }
    let _turn = crate::kept::changing();
    let mut book = watch_book(data, guild)?;
    let moved = draft.move_listed(listed, fin);
    if moved {
        draft.write(data, &canon(guild))?;
        book.retain(|(l, ..)| *l != canon(listed));
        book.push((canon(listed), STATE_KEPT.to_string(), mark.to_string()));
        write_watch(data, guild, &book)?;
        galeed::marks::mark(galeed::marks::Feature::G6);
    }
    Ok(moved)
}

pub fn remove_listed(data: &Path, guild: &str, draft: &mut roster::Draft, listed: &str, keys_of: &dyn Fn(&str) -> Result<Vec<String>, String>, published: &dyn Fn() -> Result<Vec<(String, String)>, String>) -> Result<bool, String> {
    removable(data, guild, listed, keys_of, published)?;
    drop_listed(data, guild, draft, listed)
}

pub fn removable(data: &Path, guild: &str, listed: &str, keys_of: &dyn Fn(&str) -> Result<Vec<String>, String>, published: &dyn Fn() -> Result<Vec<(String, String)>, String>) -> Result<(), String> {
    match crate::complaints::removal_for(data, guild, listed, keys_of, published)? {
        Some(c) => Err(crate::lang::with_detail(crate::complaints::R_REMOVE_BY_COMPLAINT, &c.id)),
        None => Ok(()),
    }
}

pub fn drop_listed(data: &Path, guild: &str, draft: &mut roster::Draft, listed: &str) -> Result<bool, String> {
    let _turn = crate::kept::changing();
    let mut book = watch_book(data, guild)?;
    let before = draft.judges.len();
    draft.judges.retain(|j| canon(&j.addr) != canon(listed));
    let gone = draft.judges.len() != before;
    if gone {
        draft.write(data, &canon(guild))?;
        book.retain(|(l, ..)| *l != canon(listed));
        book.push((canon(listed), STATE_REMOVED.to_string(), String::new()));
        write_watch(data, guild, &book)?;
        galeed::marks::mark(galeed::marks::Feature::G6);
    }
    Ok(gone)
}

pub fn successions_on(line: &Line, chain: u64, registry: &str, judges: &[Judge]) -> Result<ro::Logs, String> {
    let (net, eps) = line.open(chain)?;
    let logs = successions_with(&net, &eps, chain, registry, judges)?;
    galeed::marks::mark(galeed::marks::Feature::G6);
    Ok(logs)
}

pub fn successions_with(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, judges: &[Judge]) -> Result<ro::Logs, String> {
    let who: Vec<String> = judges.iter().map(|j| canon(&j.addr)).collect();
    v4::identity_logs(net, eps, chain, &canon(registry), 0, &who).map(|(l, _)| l).map_err(|face| roster::reason_of(&face))
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub form: SucceedForm,
    pub logs: Option<ro::Logs>,
    pub own: Option<ro::Logs>,
    pub rows: Vec<Value>,
    pub seen: Vec<crate::roster::Seen>,
    pub confirming: bool,
    pub says: Option<String>,
}

impl Desk {
    pub fn land(&mut self, data: &Path, guild: &str, judges: &[Judge], got: Result<ro::Logs, String>) -> Result<(), String> {
        match got.and_then(|logs| watch_book(data, guild).map(|book| (logs, book))) {
            Ok((logs, book)) => {
                self.rows = watch_rows(judges, &logs, &book);
                self.logs = Some(logs);
                self.says = None;
                Ok(())
            }
            Err(e) => {
                self.forget(e.clone());
                Err(e)
            }
        }
    }
}

impl Desk {
    pub fn forget(&mut self, why: String) {
        self.rows.clear();
        self.seen.clear();
        self.logs = None;
        self.says = Some(why);
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_open_row_is_handled_by_hand() {
        let row = |l: &str, st: &str| Value::Obj(vec![(key::LISTED.into(), Value::Str(l.into())), (key::STATE.into(), Value::Str(st.into())), (key::FINAL.into(), Value::Str("0x00000000000000000000000000000000000000f1".into())), (key::MARK.into(), Value::Str("7:1".into()))]);
        let a = "0x00000000000000000000000000000000000000a1";
        let b = "0x00000000000000000000000000000000000000b2";
        let rows = vec![row(a, STATE_OPEN), row(b, STATE_KEPT)];
        assert_eq!(super::open_in(&rows, a), Ok(("0x00000000000000000000000000000000000000f1".to_string(), "7:1".to_string())));
        assert_eq!(super::open_in(&rows, b), Err(NO_OPEN_ROW.to_string()));
        assert_eq!(super::open_in(&rows, "0x00000000000000000000000000000000000000c3"), Err(NO_OPEN_ROW.to_string()));
    }

    #[test]
    fn a_member_added_back_is_watched_again() {
        let (g, a, to) = ("0x1111111111111111111111111111111111111111", "0x00000000000000000000000000000000000000a1", "0x2222222222222222222222222222222222222222");
        let _ = g;
        let mut logs = ro::Logs::default();
        logs.declarations.push(ro::Declaration { emitter: a.into(), block_number: 5, log_index: 0, to: to.into() });
        let j = vec![roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() }];
        let state = |book: &[(String, String, String)]| rows_of(&j, &logs, book, true).first().and_then(|r| r.get(key::STATE)).and_then(Value::as_str).map(str::to_string);
        assert_eq!(state(&[(a.into(), STATE_REMOVED.into(), String::new())]).as_deref(), Some(STATE_OPEN), "删了又加回即作废");
        let mark = mark_of(&logs, a);
        assert_eq!(state(&[(a.into(), STATE_KEPT.into(), mark)]).as_deref(), Some(STATE_KEPT), "认可照在其 mark 上成立");
        assert_eq!(state(&[(a.into(), STATE_KEPT.into(), "1:0".into())]).as_deref(), Some(STATE_OPEN), "旧 mark 不立");
    }

    #[test]
    fn an_unread_final_address_never_replaces_the_listed_one() {
        let data = std::env::temp_dir().join(format!("galeed-tenure-update-{}", std::process::id()));
        let j = |a: &str| roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() };
        let mut d = roster::Draft { judges: vec![j("0x00000000000000000000000000000000000000a1")], ..roster::Draft::default() };
        let before = d.clone();
        for fin in ["", "0xnot-an-address"] {
            assert_eq!(update_listed(&data, "0x1111111111111111111111111111111111111111", &mut d, "0x00000000000000000000000000000000000000a1", fin, "1:0"), Err(crate::publish::SHAPE.to_string()));
            assert_eq!(d, before, "草稿一字不动");
        }
    }

    #[test]
    fn a_guild_has_handed_over_by_its_current_key() {
        let (g, to) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let mut logs = ro::Logs::default();
        assert_eq!(handed_over(&logs, g), None);
        logs.declarations.push(ro::Declaration { emitter: g.into(), block_number: 1, log_index: 0, to: to.into() });
        assert_eq!(handed_over(&logs, g), None, "a declaration nobody acceded to binds nothing");
        assert_eq!(existing_record(&logs, g).and_then(|r| r.get(key::TO).cloned()), Some(Value::Str(to.into())), "the pending declaration is shown");
        logs.accessions.push(ro::Accession { emitter: to.into(), block_number: 1, log_index: 1, holder: g.into(), root: g.into() });
        assert_eq!(handed_over(&logs, g).and_then(|r| r.get(key::TO).cloned()), Some(Value::Str(to.into())));
    }

    #[test]
    fn the_watch_lists_pending_and_moved_members_at_their_marks() {
        let (a, b, x) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let j = |a: &str| roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() };
        let mut logs = ro::Logs::default();
        logs.declarations.push(ro::Declaration { emitter: a.into(), block_number: 2, log_index: 0, to: b.into() });
        let rows = watch_rows(&[j(a), j(x)], &logs, &[]);
        assert_eq!(rows.len(), 1, "只列有移动的那一位");
        assert_eq!(rows[0].get(key::PENDING), Some(&Value::Str(b.into())));
        assert_eq!(rows[0].get(key::MARK), Some(&Value::Str("2:0".into())));
        logs.accessions.push(ro::Accession { emitter: b.into(), block_number: 3, log_index: 0, holder: a.into(), root: a.into() });
        let kept = vec![(a.to_string(), STATE_KEPT.to_string(), "2:0".to_string())];
        let rows = watch_rows(&[j(a)], &logs, &kept);
        assert_eq!(rows[0].get(key::FINAL), Some(&Value::Str(b.into())));
        assert_eq!(rows[0].get(key::STATE), Some(&Value::Str(STATE_OPEN.into())), "承接是后来的一条,前一次的处置不覆盖它");
    }

    #[test]
    fn a_failed_watch_read_leaves_nothing_of_the_last_run() {
        let mut d = Desk { rows: vec![Value::Str("row".into())], logs: Some(ro::Logs::default()), ..Desk::default() };
        d.seen.push(crate::roster::Seen { listed: "0x1".into(), final_addr: "0x1".into(), trail: Vec::new(), pending: None, attempts: 0, keys: Vec::new(), code: galeed_cli::v4::CodeState::NotRead });
        d.forget("chain-read".into());
        assert!(d.rows.is_empty() && d.seen.is_empty() && d.logs.is_none(), "nothing of the last run");
        assert_eq!(d.says.as_deref(), Some("chain-read"));
    }

    #[test]
    fn the_form_refuses_handing_over_to_the_address_itself() {
        let guild = "0x2222222222222222222222222222222222222222";
        let form = |to: &str| SucceedForm { to: Some(crate::moves::NewKey::Held(crate::account::Signer::of(std::path::Path::new("/nonexistent"), to))), understood: true, out: None };
        assert_eq!(guard(None, &form(guild), guild).map_err(|e| e.0), Err(R_CYCLE));
        assert_eq!(guard(None, &form(&guild.to_ascii_uppercase().replacen("0X", "0x", 1)), guild).map_err(|e| e.0), Err(R_CYCLE));
        let key = "0x3333333333333333333333333333333333333333";
        assert!(guard(None, &form(key), guild).is_ok(), "a company's signing key is not the company");
        assert_eq!(guard(Some(&Value::Null), &form(key), guild).map_err(|e| e.0), Err(R_EXISTING));
        assert_eq!(guard(None, &SucceedForm { to: None, understood: true, out: None }, guild).map_err(|e| e.0), Err(R_TO));
    }
}
