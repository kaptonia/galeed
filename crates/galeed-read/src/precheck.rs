use crate::report::{address, basis, basis_face, note, publishing, Failures, Papers, Publishing, Table, Who};
use crate::reader::Reader;
use crate::wire::{canon, list, obj, s, Stop, Wire};
use galeed::hexform;
use galeed::json::Value;
use galeed_payout::law::{self, Answer, Cover, Reason, Seat, Split, Verdict};
use galeed_payout::reads::{Docs, Item, Seated};
use std::collections::BTreeMap;

const NOWHERE: &str = "0x000000000000000000000000000000000000dead";

pub struct Precheck {
    table: Table,
    who: Who,
    broker: String,
    note: String,
    covenant: String,
    contract: Option<String>,
    standard: Option<String>,
    judges: Vec<String>,
    parties: Vec<String>,
}

pub fn word32(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_ascii_lowercase).filter(|x| hexform::is_hex32(x))
}

impl Precheck {
    pub fn of(v: &Value) -> Option<Precheck> {
        let many = |k: &str| v.get(k)?.as_arr()?.iter().map(|x| address(Some(x))).collect::<Option<Vec<_>>>().filter(|x| !x.is_empty());
        let venue = v.get("venue")?;
        let (contract, standard) = (address(venue.get("contract")), word32(venue.get("standard")));
        if contract.is_some() == standard.is_some() {
            return None;
        }
        Some(Precheck { table: Table::of(v)?, who: Who::of(v.get("publisher")?)?, broker: address(v.get("broker"))?, note: word32(v.get("note"))?, covenant: word32(v.get("covenant"))?, contract, standard, judges: many("judges")?, parties: many("parties")? })
    }

    fn seat(&self, judge: &str, code: &str, block: u64, time: u64, others: Vec<u64>) -> Seat {
        Seat {
            contract: self.contract.clone().unwrap_or_default(),
            code_hash: code.to_string(),
            judge: judge.to_string(),
            amanah_hash: self.covenant.clone(),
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

struct Read {
    named: bool,
    judges: Vec<PerJudge>,
    earlier: Vec<(String, String)>,
}

fn read(q: &Precheck, r: &Reader, time: u64) -> Result<Read, Stop> {
    let sent = if q.who.guild { Vec::new() } else { r.everyone()? };
    let p = publishing(r, &q.who, &sent)?;
    let code = match (&q.contract, &q.standard) {
        (Some(c), _) => r.wire.code_hash(Item::Venue, c, r.place.block)?.unwrap_or_default(),
        (None, h) => h.clone().unwrap_or_default(),
    };
    let split = Split { code_hash: Some(r.standard()?), fixed: Some(Vec::new()) };
    let seats: Vec<Seated> = match &q.contract {
        Some(c) => r.seated_by(&q.judges, Some(c))?.into_iter().map(|x| x.1).collect(),
        None => Vec::new(),
    };
    let judges = q
        .judges
        .iter()
        .map(|j| {
            let others = seats.iter().filter(|x| x.judge == *j).map(|x| x.block).collect();
            let (a, whole) = answers(&p, &q.seat(j, &code, r.place.block, time, others), &split);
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
        })
        .collect();
    let view = &p.view;
    let own = view.publisher.notes.iter().find(|n| n.id == q.note).map(|n| n.position.clone());
    let running = law::running_now(&view.publisher, &view.lines, time);
    let earlier = running.into_iter().filter(|x| x.note != q.note && q.parties.contains(&x.client)).filter(|x| own.as_ref().is_none_or(|at| view.publisher.notes.iter().any(|n| n.id == x.note && n.position < *at))).map(|x| (x.note, x.client)).collect();
    let named = view.publisher.covenant_names(&q.covenant, q.contract.as_deref().unwrap_or_default(), &code);
    Ok(Read { named, judges, earlier })
}

fn items(x: &Read, settled: bool) -> Vec<Item6> {
    let first = |f: &dyn Fn(&PerJudge) -> bool| x.judges.iter().find(|j| f(j));
    let mine = x.judges.iter().any(|j| j.mine);
    let other = x.judges.iter().find_map(|j| j.other.clone());
    let unseen = x.judges.iter().find_map(|j| j.unseen);
    let failing = first(&|j| !j.mine || j.unseen.is_some());
    let whole = x.judges.iter().all(|j| j.whole || !j.mine);
    let row = |item, pass, why, args| Item6 { item, pass: Some(pass), why, args };
    vec![
        row("venue-named", x.named, None, vec![]),
        row("my-note", mine, None, if mine { vec![] } else { other.map(|id| ("id", id)).into_iter().collect() }),
        row("breach-visible", unseen.is_none(), unseen, vec![]),
        row("no-earlier-note", x.earlier.is_empty(), None, x.earlier.first().map(|(_, a)| ("address", a.clone())).into_iter().collect()),
        row("stable", settled && whole, if !settled { Some("not-settled") } else if !whole { Some("one-key-only") } else { None }, vec![]),
        row("every-judge", failing.is_none(), None, failing.map(|j| ("judge", j.judge.clone())).into_iter().collect()),
    ]
}

pub fn run(q: &Precheck, wire: &Wire) -> Value {
    let mut failures: Failures = Vec::new();
    let none = BTreeMap::new();
    let at = basis(wire, None);
    let got = at.as_ref().map_err(Clone::clone).and_then(|b| read(q, &q.table.reader(wire, b.block, &none), b.time));
    let (rows, earlier) = match &got {
        Ok(x) => (items(x, at.as_ref().is_ok_and(|b| b.settled)), x.earlier.clone()),
        Err(e) => {
            note(&mut failures, e, None);
            (["venue-named", "my-note", "breach-visible", "no-earlier-note", "stable", "every-judge"].into_iter().map(|item| Item6 { item, pass: None, why: None, args: vec![] }).collect(), Vec::new())
        }
    };
    let passes = |item: &str| rows.iter().find(|x| x.item == item).and_then(|x| x.pass);
    let say = if rows.iter().any(|x| x.pass.is_none()) {
        "unread"
    } else if passes("my-note") == Some(false) {
        "no"
    } else if rows.iter().any(|x| x.pass == Some(false)) {
        "not-yet"
    } else if q.standard.is_some() {
        "after-deploy"
    } else {
        "yes"
    };
    let at = at.map_or_else(|_| Value::Null, |b| basis_face(&q.table, &b, wire));
    let rows = list(&rows, Item6::face);
    let export = obj(vec![("basis", at.clone()), ("items", rows.clone()), ("kind", s("galeed.payout-precheck")), ("lib", s(&crate::version())), ("say", s(say))]);
    obj(vec![
        ("basis", at),
        ("earlierNotes", list(&earlier, |(id, c)| obj(vec![("client", s(c)), ("note", s(id))]))),
        ("export", Value::Str(String::from_utf8(canon(&export)).unwrap_or_default())),
        ("failures", list(&failures, |(f, c)| f.face(c))),
        ("items", rows),
        ("say", s(say)),
    ])
}
