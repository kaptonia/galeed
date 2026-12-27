use crate::report::{address, basis, basis_face, note, publishing, Failures, Papers, Publishing, Table, Who};
use crate::reader::Reader;
use crate::wire::{canon, list, obj, opt, s, Failed, Stop, Wire};
use galeed::hexform;
use galeed::json::Value;
use galeed_payout::law::{self, Answer, Cover, Reason, Seat, Split, Verdict};
use galeed_payout::reads::{Docs, Item, Seated};
use galeed_roster as ro;
use std::collections::BTreeMap;

const NOWHERE: &str = "0x000000000000000000000000000000000000dead";

pub struct Precheck {
    table: Table,
    who: Who,
    broker: String,
    note: String,
    covenant: Option<String>,
    contract: Option<String>,
    standard: Option<String>,
    judges: Option<Vec<String>>,
    parties: Vec<String>,
}

pub fn word32(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_ascii_lowercase).filter(|x| hexform::is_hex32(x))
}

impl Precheck {
    pub fn of(v: &Value) -> Option<Precheck> {
        let left_out = |k: &str| v.get(k).is_none_or(|x| *x == Value::Null);
        let many = |k: &str| v.get(k)?.as_arr()?.iter().map(|x| address(Some(x))).collect::<Option<Vec<_>>>().filter(|x| !x.is_empty());
        let venue = v.get("venue")?;
        let (contract, standard) = (address(venue.get("contract")), word32(venue.get("standard")));
        if contract.is_some() == standard.is_some() {
            return None;
        }
        let covenant = if left_out("covenant") { None } else { Some(word32(v.get("covenant"))?) };
        let judges = if left_out("judges") { None } else { Some(many("judges")?) };
        Some(Precheck { table: Table::of(v)?, who: Who::of(v.get("publisher")?)?, broker: address(v.get("broker"))?, note: word32(v.get("note"))?, covenant, contract, standard, judges, parties: many("parties")? })
    }

    fn found(&self) -> bool {
        self.covenant.is_none() || self.judges.is_none()
    }

    fn seat(&self, covenant: &str, judge: &str, code: &str, block: u64, time: u64, others: Vec<u64>) -> Seat {
        Seat {
            contract: self.contract.clone().unwrap_or_default(),
            code_hash: code.to_string(),
            judge: judge.to_string(),
            amanah_hash: covenant.to_string(),
            parties: self.parties.clone(),
            standby_credited: "0".into(),
            ruling_credited: "0".into(),
            block_number: block + 1,
            block_timestamp: time + 1,
            accepted: 1,
            payout: Some(NOWHERE.into()),
            others,
        }
    }
}

#[derive(Clone)]
struct Item6 {
    item: &'static str,
    pass: Option<bool>,
    why: Option<&'static str>,
    args: Vec<(&'static str, String)>,
}

impl Item6 {
    fn face(&self) -> Value {
        let mut out = vec![("item", s(self.item)), ("pass", self.pass.map_or(Value::Null, Value::Bool))];
        out.extend(self.why.map(|w| ("why", s(w))));
        if !self.args.is_empty() {
            out.push(("args", Value::Obj(self.args.iter().map(|(k, v)| (k.to_string(), s(v))).collect())));
        }
        obj(out)
    }
}

fn answers(p: &Publishing, seat: &Seat, split: &Split) -> (Option<Answer>, bool) {
    match &p.papers {
        Papers::Guild(g) => (g.read.guild.worst(seat, split).map(|u| u.answer), g.read.guild.covers(seat).len() == g.read.guild.keys.len()),
        Papers::Judge { .. } => (Some(law::verdict(&p.view.publisher, seat, split)), true),
    }
}

struct PerJudge {
    judge: String,
    mine: bool,
    other: Option<String>,
    unseen: Option<&'static str>,
    whole: bool,
}

struct PerCovenant {
    covenant: String,
    named: bool,
    judges: Vec<PerJudge>,
}

struct Read {
    covenants: Vec<PerCovenant>,
    none_names: bool,
    judges: Vec<String>,
    earlier: Vec<(String, String)>,
}

fn in_office(r: &Reader, listed: &[String]) -> Result<Vec<String>, Stop> {
    let records = r.records(listed)?;
    let mut out: Vec<String> = Vec::new();
    for now in listed.iter().map(|a| ro::current(&records, a)) {
        if !out.contains(&now) {
            out.push(now);
        }
    }
    Ok(out)
}

fn sitting(q: &Precheck, r: &Reader, p: &Publishing) -> Result<Vec<String>, Stop> {
    let Papers::Guild(g) = &p.papers else { return in_office(r, std::slice::from_ref(&q.who.address)) };
    let mut logs = g.read.dated.logs.clone();
    logs.statuses = r.standing(&ro::current(&logs, &q.who.address))?;
    match ro::guild_of(&logs, r.place.chain, &q.who.address) {
        Ok(now) => in_office(r, &now.judges.iter().map(|x| x.listed.clone()).collect::<Vec<_>>()),
        Err(ro::Refusal::Retired | ro::Refusal::NoDocument) => Ok(Vec::new()),
        Err(e) => Err(Stop::Unread(Failed::error(Item::Documents, e.name()))),
    }
}

fn read(q: &Precheck, r: &Reader, time: u64) -> Result<Read, Stop> {
    let sent = if q.who.guild { Vec::new() } else { r.everyone()? };
    let p = publishing(r, &q.who, &sent)?;
    let code = match (&q.contract, &q.standard) {
        (Some(c), _) => r.wire.code_hash(Item::Venue, c, r.place.block)?.unwrap_or_default(),
        (None, h) => h.clone().unwrap_or_default(),
    };
    let split = Split { code_hash: Some(r.standard()?), fixed: Some(Vec::new()) };
    let sitting = match &q.judges {
        Some(j) => j.clone(),
        None => sitting(q, r, &p)?,
    };
    let seats: Vec<Seated> = match &q.contract {
        Some(c) if !sitting.is_empty() => r.seated_by(&sitting, Some(c))?.into_iter().map(|x| x.1).collect(),
        _ => Vec::new(),
    };
    let publisher = &p.view.publisher;
    let contract = q.contract.as_deref().unwrap_or_default();
    let naming = match &q.covenant {
        Some(c) => vec![c.clone()],
        None => publisher.covenants_naming(contract, &code),
    };
    let none_names = naming.is_empty();
    let per_judge = |covenant: &str| -> Vec<PerJudge> {
        let one = |j: &String| {
            let others = seats.iter().filter(|x| x.judge == *j).map(|x| x.block).collect();
            let (a, whole) = answers(&p, &q.seat(covenant, j, &code, r.place.block, time, others), &split);
            let (id, broker) = match a.as_ref().and_then(|a| a.cover.as_ref()) {
                Some(Cover::Referral { note, in_force, .. }) => (Some(note.id.clone()), Some(in_force.doc.broker.clone())),
                _ => (None, None),
            };
            let mine = id.as_deref() == Some(q.note.as_str()) && broker.as_deref() == Some(q.broker.as_str());
            let unseen = match a.as_ref().map(|a| (a.verdict, a.reason)) {
                Some((Verdict::Broken, _)) => None,
                Some((_, Some(Reason::SplitAbsent))) => Some("split-absent"),
                Some((_, Some(Reason::EarlierSeat))) => Some("earlier-seat"),
                _ => Some("not-covered"),
            };
            PerJudge { judge: j.clone(), mine, other: id.filter(|_| !mine), unseen, whole }
        };
        sitting.iter().map(one).collect()
    };
    let asked = if none_names { vec![String::new()] } else { naming };
    let covenants = asked.into_iter().map(|c| PerCovenant { named: publisher.covenant_names(&c, contract, &code), judges: per_judge(&c), covenant: c }).collect();
    let view = &p.view;
    let own = view.publisher.notes.iter().find(|n| n.id == q.note).map(|n| n.position.clone());
    let running = law::running_now(&view.publisher, &view.lines, time);
    let earlier = running.into_iter().filter(|x| x.note != q.note && q.parties.contains(&x.client)).filter(|x| own.as_ref().is_none_or(|at| view.publisher.notes.iter().any(|n| n.id == x.note && n.position < *at))).map(|x| (x.note, x.client)).collect();
    Ok(Read { covenants, none_names, judges: sitting, earlier })
}

fn items(x: &PerCovenant, earlier: &[(String, String)], settled: bool) -> Vec<Item6> {
    let first = |f: &dyn Fn(&PerJudge) -> bool| x.judges.iter().find(|j| f(j));
    let mine = x.judges.iter().any(|j| j.mine);
    let other = x.judges.iter().find_map(|j| j.other.clone());
    let nobody = x.judges.is_empty();
    let unseen = x.judges.iter().find_map(|j| j.unseen).or(nobody.then_some("not-covered"));
    let failing = first(&|j| !j.mine || j.unseen.is_some());
    let whole = x.judges.iter().all(|j| j.whole || !j.mine);
    let row = |item, pass, why, args| Item6 { item, pass: Some(pass), why, args };
    vec![
        row("venue-named", x.named, None, vec![]),
        row("my-note", mine, None, if mine { vec![] } else { other.map(|id| ("id", id)).into_iter().collect() }),
        row("breach-visible", unseen.is_none(), unseen, vec![]),
        row("no-earlier-note", earlier.is_empty(), None, earlier.first().map(|(_, a)| ("address", a.clone())).into_iter().collect()),
        row("stable", settled && whole, if !settled { Some("not-settled") } else if !whole { Some("one-key-only") } else { None }, vec![]),
        row("every-judge", failing.is_none() && !nobody, None, failing.map(|j| ("judge", j.judge.clone())).into_iter().collect()),
    ]
}

fn worst(each: &[Vec<Item6>]) -> Vec<Item6> {
    let mut out: Vec<Item6> = each.first().cloned().unwrap_or_default();
    for (n, x) in out.iter_mut().enumerate() {
        if let Some(failed) = each.iter().map(|rows| &rows[n]).find(|r| r.pass != Some(true)) {
            *x = failed.clone();
        }
    }
    out
}

fn say(rows: &[Item6], standard: bool) -> &'static str {
    let passes = |item: &str| rows.iter().find(|x| x.item == item).and_then(|x| x.pass);
    if rows.iter().any(|x| x.pass.is_none()) {
        "unread"
    } else if passes("my-note") == Some(false) {
        "no"
    } else if rows.iter().any(|x| x.pass == Some(false)) {
        "not-yet"
    } else if standard {
        "after-deploy"
    } else {
        "yes"
    }
}

fn looked_at(x: &Read, each: &[Vec<Item6>], standard: bool) -> (Value, Value) {
    let of = |(c, rows): (&PerCovenant, &Vec<Item6>)| obj(vec![("covenant", s(&c.covenant)), ("items", list(rows, Item6::face)), ("say", s(say(rows, standard)))]);
    let covenants = if x.none_names { Value::Arr(Vec::new()) } else { list(x.covenants.iter().zip(each), of) };
    (covenants, list(&x.judges, |j| s(j)))
}

pub fn run(q: &Precheck, wire: &Wire) -> Value {
    let mut failures: Failures = Vec::new();
    let none = BTreeMap::new();
    let at = basis(wire, None);
    let got = at.as_ref().map_err(Clone::clone).and_then(|b| read(q, &q.table.reader(wire, b.block, &none), b.time));
    let settled = at.as_ref().is_ok_and(|b| b.settled);
    let each: Vec<Vec<Item6>> = got.iter().flat_map(|x| x.covenants.iter().map(|c| items(c, &x.earlier, settled))).collect();
    let (rows, earlier) = match &got {
        Ok(x) => (worst(&each), x.earlier.clone()),
        Err(e) => {
            note(&mut failures, e, None);
            (["venue-named", "my-note", "breach-visible", "no-earlier-note", "stable", "every-judge"].into_iter().map(|item| Item6 { item, pass: None, why: None, args: vec![] }).collect(), Vec::new())
        }
    };
    let say = say(&rows, q.standard.is_some());
    let looked = q.found().then(|| got.as_ref().map(|x| looked_at(x, &each, q.standard.is_some())).ok());
    let shown = || -> Vec<(&str, Value)> {
        let part = |of: fn(&(Value, Value)) -> Value| looked.as_ref().map(|x| opt(x.as_ref(), of));
        [("covenants", part(|x| x.0.clone())), ("judges", part(|x| x.1.clone()))].into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
    };
    let at = at.map_or_else(|_| Value::Null, |b| basis_face(&q.table, &b, wire));
    let rows = list(&rows, Item6::face);
    let mut export = vec![("basis", at.clone()), ("items", rows.clone()), ("kind", s("galeed.payout-precheck")), ("lib", s(&crate::version())), ("say", s(say))];
    export.extend(shown());
    let export = obj(export);
    let mut out = vec![
        ("basis", at),
        ("earlierNotes", list(&earlier, |(id, c)| obj(vec![("client", s(c)), ("note", s(id))]))),
        ("export", Value::Str(String::from_utf8(canon(&export)).unwrap_or_default())),
        ("failures", list(&failures, |(f, c)| f.face(c))),
        ("items", rows),
        ("say", s(say)),
    ];
    out.extend(shown());
    obj(out)
}
