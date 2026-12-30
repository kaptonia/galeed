use crate::align::{Have, Shown, Thing};
use crate::lang::{t, Key};
use crate::moves::Carried;
use galeed::json::Value;
use std::path::{Path, PathBuf};

pub const FILE: &str = "owed-on.json";
pub const ENGAGE: &str = "engage";

const K_ROWS: &str = "rows";
const K_CHAIN: &str = "chain";
const K_THING: &str = "thing";
const K_OF: &str = "of";
const K_WHY: &str = "why";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub thing: String,
    pub of: String,
    pub chain: u64,
    pub why: String,
}

impl Row {
    fn new(thing: &str, of: &str, chain: u64, why: &str) -> Row {
        Row { thing: thing.to_string(), of: of.to_ascii_lowercase(), chain, why: why.to_string() }
    }

    pub fn label(&self) -> &'static str {
        t(if self.thing == ENGAGE { Key::OwedEngagement } else { Thing::of_word(&self.thing).map_or(Key::KindOther, Thing::label) })
    }
}

fn path(data: &Path, account: &str) -> Option<PathBuf> {
    crate::ledger::dirs(data, account).map(|(_, _, papers)| papers.join(FILE))
}

#[derive(Clone, Debug)]
pub struct Held {
    account: String,
    writes: u64,
    rows: Vec<Row>,
    engaged: Vec<Value>,
}

impl Held {
    fn read(data: &Path, account: &str, writes: u64) -> Held {
        let rows = list(data, account);
        let engaged = if rows.iter().any(|r| r.thing == ENGAGE) { crate::panel::engagements(data, account).unwrap_or_default() } else { Vec::new() };
        Held { account: account.to_string(), writes, rows, engaged }
    }

    pub fn now(held: &mut Option<Held>, data: &Path, account: &str, now: u64) -> Vec<Row> {
        let engaged = crate::panel::papers(data, account).map(|p| p.join(crate::panel::ENGAGEMENTS_FILE));
        let writes = [path(data, account), crate::moves::carry_path(data, account), engaged].iter().flatten().map(|p| crate::kept::writes_of(p)).sum();
        if held.as_ref().is_none_or(|h| h.account != account || h.writes != writes) {
            *held = Some(Held::read(data, account, writes));
        }
        held.iter().flat_map(|h| h.rows.iter().filter(|r| r.thing != ENGAGE || crate::panel::Target::named(&h.engaged, &r.of).is_some_and(|t| crate::panel::in_force(&h.engaged, &t, now)))).cloned().collect()
    }
}

pub fn list(data: &Path, account: &str) -> Vec<Row> {
    let mut out: Vec<Row> = crate::moves::carry_of(data, account).map(|c| c.owed.iter().map(|x| Row::new(Thing::Moves.word(), &c.to, *x, "")).collect()).unwrap_or_default();
    for r in kept(data, account) {
        if r.thing != Thing::Moves.word() || !out.iter().any(|x| x.chain == r.chain) {
            out.push(r);
        }
    }
    out
}

fn kept(data: &Path, account: &str) -> Vec<Row> {
    let Ok(Some(v)) = crate::kept::load(path(data, account).as_deref()) else { return Vec::new() };
    let text = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_string);
    let mut out: Vec<Row> = v.get(K_ROWS).and_then(Value::as_arr).map(|rows| rows.iter().filter_map(|r| Some(Row { thing: text(r, K_THING)?, of: text(r, K_OF).unwrap_or_default(), chain: r.get(K_CHAIN).and_then(Value::as_int)?, why: text(r, K_WHY).unwrap_or_default() })).collect()).unwrap_or_default();
    if out.iter().any(|r| r.thing == ENGAGE) {
        let engaged = crate::panel::engagements(data, account).unwrap_or_default();
        for r in out.iter_mut().filter(|r| r.thing == ENGAGE) {
            if let Some(t) = crate::panel::Target::named(&engaged, &r.of) {
                r.of = t.key();
            }
        }
    }
    out
}

fn keep(data: &Path, account: &str, change: impl FnOnce(&mut Vec<Row>)) -> Result<(), String> {
    let turn = crate::kept::changing();
    let was = kept(data, account);
    let mut rows = was.clone();
    change(&mut rows);
    if rows == was {
        return Ok(());
    }
    let at = path(data, account).ok_or_else(|| crate::audit::NO_KEY.to_string())?;
    let faces = rows.iter().map(|r| Value::Obj(vec![(K_CHAIN.to_string(), Value::Int(r.chain)), (K_OF.to_string(), Value::Str(r.of.clone())), (K_THING.to_string(), Value::Str(r.thing.clone())), (K_WHY.to_string(), Value::Str(r.why.clone()))])).collect();
    crate::kept::rewrite(&turn, &at, &Value::Obj(vec![(K_ROWS.to_string(), Value::Arr(faces))]))
}

pub fn settle(data: &Path, account: &str, thing: &str, of: &str, got: &[(u64, Option<String>)]) -> Result<(), String> {
    let of = of.to_ascii_lowercase();
    let alone = thing == ENGAGE;
    keep(data, account, |rows| {
        for (chain, why) in got {
            rows.retain(|r| !(r.thing == thing && r.chain == *chain && (r.of == of || (!alone && why.is_none()))));
            if let Some(why) = why {
                rows.push(Row::new(thing, &of, *chain, why));
            }
        }
    })
}

pub fn doc_sent(data: &Path, account: &str, sent: &crate::publish::Step, first: u64, rest: &[(u64, Carried)]) {
    let mut got: Vec<(u64, Option<String>)> = vec![(first, (!sent.ok).then(|| sent.says.clone()))];
    got.extend(rest.iter().map(|(c, x)| (*c, if let Carried::Owed(why) = x { Some(why.clone()) } else { None })));
    if !sent.ok {
        let set = crate::endpoints::home_chains(data, account).unwrap_or_default();
        got.extend(set.into_iter().filter(|c| *c != first).map(|c| (c, Some(sent.says.clone()))));
    }
    let _ = settle(data, account, Thing::Doc.word(), "", &got);
}

pub fn followed(data: &Path, account: &str, thing: Thing, of: &str, got: &[(u64, Carried)]) {
    let got: Vec<(u64, Option<String>)> = got.iter().map(|(c, x)| (*c, if let Carried::Owed(why) = x { Some(why.clone()) } else { None })).collect();
    let _ = settle(data, account, thing.word(), of, &got);
}

pub fn checked(data: &Path, account: &str, shown: &Shown) {
    let tracked = |t: Thing| !matches!(t, Thing::Rulings | Thing::Members);
    for r in shown.rows.iter().filter(|r| r.thing == Thing::Moves && r.have == Have::In) {
        let _ = crate::moves::keep_reached(data, account, r.chain);
    }
    let _ = keep(data, account, |rows| {
        for r in shown.rows.iter().filter(|r| tracked(r.thing) && !matches!(r.have, Have::Unread(_))) {
            let word = r.thing.word();
            let was: Vec<Row> = rows.iter().filter(|x| x.thing == word && x.chain == r.chain).cloned().collect();
            let failed = shown.sent.iter().find(|(c, t, s)| *c == r.chain && *t == r.thing && !s.ok).map(|(_, _, s)| s.says.clone());
            let why = |of: &str| failed.clone().or_else(|| was.iter().find(|x| x.of.eq_ignore_ascii_case(of)).map(|x| x.why.clone())).unwrap_or_default();
            rows.retain(|x| !(x.thing == word && x.chain == r.chain));
            match &r.have {
                Have::Lack(ids) if !ids.is_empty() => rows.extend(ids.iter().map(|id| Row::new(word, id, r.chain, &why(id)))),
                Have::Absent | Have::Lack(_) => rows.push(Row::new(word, "", r.chain, &why(""))),
                Have::In | Have::Unread(_) => {}
            }
        }
    });
}

pub fn chains(rows: &[Row]) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    for r in rows {
        if !out.contains(&r.chain) {
            out.push(r.chain);
        }
    }
    out
}

pub fn of_guild(rows: &[Row], entry_id: &str) -> Vec<u64> {
    let own: Vec<Row> = rows.iter().filter(|r| (r.thing == Thing::Amanah.word() && (r.of.is_empty() || r.of.eq_ignore_ascii_case(entry_id))) || r.thing == Thing::Doc.word()).cloned().collect();
    chains(&own)
}

pub fn of_venue(rows: &[Row], target: &str) -> Vec<u64> {
    let own: Vec<Row> = rows.iter().filter(|r| r.thing == ENGAGE && r.of.eq_ignore_ascii_case(target)).cloned().collect();
    chains(&own)
}

pub fn whys_of_guild(rows: &[Row], entry_id: &str) -> Vec<(u64, String)> {
    rows.iter().filter(|r| r.thing == Thing::Amanah.word() && (r.of.is_empty() || r.of.eq_ignore_ascii_case(entry_id))).map(|r| (r.chain, r.why.clone())).collect()
}

pub fn whys_of(rows: &[Row], target: &str) -> Vec<(u64, String)> {
    rows.iter().filter(|r| r.thing == ENGAGE && r.of.eq_ignore_ascii_case(target)).map(|r| (r.chain, r.why.clone())).collect()
}

pub fn said(rows: &[Row], name: impl Fn(u64) -> String) -> Vec<String> {
    chains(rows)
        .into_iter()
        .map(|c| {
            let mut things: Vec<&str> = Vec::new();
            for r in rows.iter().filter(|r| r.chain == c) {
                if !things.contains(&r.label()) {
                    things.push(r.label());
                }
            }
            crate::lang::fill2(Key::OwedOnChain, &name(c), &things.join(t(Key::ListJoin)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "0x00000000000000000000000000000000000000a1";

    fn home(n: u8) -> (impl Sized, PathBuf, String) {
        let (turn, d, me) = crate::desk_port::bench::vault(&[n; 16], "judge");
        crate::lang::set(crate::lang::Lang::Zh);
        (turn, d, me)
    }

    fn row(chain: u64, thing: Thing, have: Have) -> crate::align::Row {
        crate::align::Row { chain, thing, have }
    }

    #[test]
    fn a_network_missed_is_kept_until_it_is_made_up_and_says_what_and_why() {
        let (_turn, d, me) = home(0x75);
        assert!(list(&d, &me).is_empty());
        followed(&d, &me, Thing::Amanah, "0xE1", &[(10, Carried::Owed("nodes.none".into())), (42161, Carried::Landed)]);
        settle(&d, &me, Thing::Doc.word(), "", &[(10, Some("nodes.none".into()))]).unwrap();
        assert_eq!(list(&d, &me).iter().map(|r| (r.thing.as_str(), r.of.as_str(), r.chain, r.why.as_str())).collect::<Vec<_>>(), [("amanah", "0xe1", 10, "nodes.none"), ("doc", "", 10, "nodes.none")], "victim: a judge whose joining a guild never reached the second network, told once for a few seconds");
        assert_eq!((of_guild(&list(&d, &me), "0xe1"), said(&list(&d, &me), |c| c.to_string())), (vec![10], vec![crate::lang::fill2(Key::OwedOnChain, "10", &[t(Key::AlignAmanah), t(Key::AlignDoc)].join(t(Key::ListJoin)))]));
        followed(&d, &me, Thing::Amanah, "0xe2", &[(10, Carried::Landed)]);
        assert_eq!(list(&d, &me).iter().map(|r| r.thing.as_str()).collect::<Vec<_>>(), ["doc"], "everything of that kind is on that network now");
        settle(&d, &me, Thing::Doc.word(), "", &[(10, None)]).unwrap();
        assert!(list(&d, &me).is_empty() && !of_guild(&list(&d, &me), "0xe2").contains(&10));
    }

    #[test]
    fn a_document_the_new_key_has_not_sent_marks_the_publish_step_until_it_is_there() {
        let (_turn, d, me) = home(0x7a);
        let sent = |ok: bool| crate::publish::Step { ok, says: if ok { "0xab".into() } else { "E_UNREACHABLE".into() }, entry_id: String::new() };
        let marked = || crate::amanah::step_owed(3, "0xe1", &list(&d, &me));
        doc_sent(&d, &me, &sent(false), 1, &[]);
        assert_eq!(marked(), vec![1], "victim: a judge whose document did not go out with a key change, and whose publish page shows every step ticked");
        doc_sent(&d, &me, &sent(true), 1, &[(10, Carried::Owed("nodes.none".into())), (8453, Carried::Landed)]);
        assert_eq!(marked(), vec![10], "the first network has it, the second does not");
        followed(&d, &me, Thing::Doc, "", &[(10, Carried::Landed)]);
        assert!(marked().is_empty() && crate::amanah::step_owed(1, "0xe1", &list(&d, &me)).is_empty());
    }

    #[test]
    fn each_venue_engaged_is_owed_and_made_up_on_its_own() {
        let (_turn, d, me) = home(0x76);
        settle(&d, &me, ENGAGE, "0xAA", &[(10, Some("x".into()))]).unwrap();
        settle(&d, &me, ENGAGE, "0xbb", &[(10, Some("x".into()))]).unwrap();
        settle(&d, &me, ENGAGE, "0xaa", &[(1, None), (10, None)]).unwrap();
        assert_eq!((of_venue(&list(&d, &me), "0xAA"), of_venue(&list(&d, &me), "0xBB")), (vec![], vec![10]), "victim: a guild whose second venue is taken for made up because the first one was");
    }

    #[test]
    fn an_engagement_owed_under_the_book_alone_is_the_one_first_engaged_on_that_book() {
        let (_turn, d, me) = home(0x79);
        let (book, earlier, new) = (format!("0x{}", "b0".repeat(20)), format!("0x{}", "9f".repeat(32)), format!("0x{}", "23".repeat(32)));
        settle(&d, &me, ENGAGE, &book, &[(10, Some("x".into()))]).unwrap();
        let on = |h: &str| Value::Obj(vec![("book".into(), Value::Str(book.clone())), ("expires".into(), Value::Int(1_900_000_000)), ("kind".into(), Value::Str("engage".into())), ("termsHash".into(), Value::Str(h.into()))]);
        let file = crate::panel::papers(&d, &me).unwrap().join(crate::panel::ENGAGEMENTS_FILE);
        galeed_store::local::create_dir_all(file.parent().unwrap()).unwrap();
        galeed_store::local::write(&file, &galeed::json::canonical(&Value::Obj(vec![("engagements".into(), Value::Arr(vec![on(&earlier), on(&new)]))])).unwrap()).unwrap();
        crate::kept::forget();
        let [was, now] = [&earlier, &new].map(|h| crate::panel::Target::on_book(&book, h).key());
        let owed = |k: &str| of_venue(&Held::now(&mut None, &d, &me, 1_800_000_000), k);
        assert_eq!((owed(&was), owed(&now)), (vec![10], vec![]), "victim: a guild whose earlier engagement is no longer said to be missing on a network");
        settle(&d, &me, ENGAGE, &now, &[(10, Some("y".into()))]).unwrap();
        settle(&d, &me, ENGAGE, &was, &[(10, None)]).unwrap();
        assert_eq!((owed(&was), owed(&now)), (vec![], vec![10]), "made up for one, still owed for the other");
    }

    #[test]
    fn the_check_writes_the_list_over_and_a_key_change_kept_by_an_earlier_version_is_still_read() {
        let (_turn, d, me) = home(0x77);
        crate::moves::keep_carry(&d, &me, G, &me, &[(10, Carried::Owed("x".into())), (42161, Carried::Owed("x".into()))]).unwrap();
        followed(&d, &me, Thing::Amanah, "0xe1", &[(10, Carried::Owed("late".into()))]);
        settle(&d, &me, Thing::Status.word(), "", &[(10, Some("x".into()))]).unwrap();
        assert_eq!(list(&d, &me).iter().map(|r| (r.thing.as_str(), r.chain)).collect::<Vec<_>>(), [("moves", 10), ("moves", 42161), ("amanah", 10), ("status", 10)]);
        let shown = Shown { rows: vec![row(10, Thing::Moves, Have::In), row(10, Thing::Amanah, Have::Lack(vec!["0xe1".into(), "0xe2".into()])), row(10, Thing::Status, Have::Unread("x".into())), row(42161, Thing::Card, Have::Absent), row(1, Thing::Rulings, Have::Lack(vec!["0x9".into()]))], ..Shown::default() };
        checked(&d, &me, &shown);
        assert_eq!(list(&d, &me).iter().map(|r| (r.thing.as_str(), r.of.as_str(), r.chain, r.why.as_str())).collect::<Vec<_>>(), [("moves", me.as_str(), 42161, ""), ("status", "", 10, "x"), ("amanah", "0xe1", 10, "late"), ("amanah", "0xe2", 10, ""), ("card", "", 42161, "")], "made up on another machine: gone here too; what did not read stays");
        assert_eq!(crate::moves::carry_of(&d, &me).map(|c| c.owed), Some(vec![42161]), "the note of the key change keeps its own form");
    }
}
