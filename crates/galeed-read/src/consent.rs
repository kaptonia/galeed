use crate::precheck::word32;
use crate::report::{address, basis, basis_face, cases_of, note, publishing, Failures, Publishing, Query, Table, Who};
use crate::reader::{twenty, Reader};
use crate::views;
use crate::wire::{list, obj, opt, s, Stop, Wire};
use galeed::hexform;
use galeed::json::Value;
use galeed_payout::doc::{document_bytes, Body, Consent as Paper, Referral, DAY};
use galeed_payout::law::{self, Cover, Moved, Next, Running, Verdict};
use galeed_payout::publisher::Placed;
use galeed_payout::reads::Docs;
use std::collections::BTreeMap;

pub struct Consent {
    table: Table,
    who: Who,
    replaces: String,
    by: String,
    from: Option<String>,
}

impl Consent {
    pub fn of(v: &Value) -> Option<Consent> {
        let from = match v.get("from").filter(|x| **x != Value::Null) {
            Some(x) => Some(address(Some(x))?),
            None => None,
        };
        Some(Consent { table: Table::of(v)?, who: Who::of(v.get("publisher")?)?, replaces: word32(v.get("replaces"))?, by: word32(v.get("by"))?, from })
    }

    fn paper(&self) -> Vec<u8> {
        document_bytes(None, &Body::Consent(Paper { replaces: self.replaces.clone(), by: self.by.clone() })).unwrap_or_default()
    }

    fn query(&self) -> Query {
        Query { table: self.table.clone(), publishers: vec![self.who.clone()], broker: None, cases: Vec::new(), only_these: false, entries: BTreeMap::new(), last: None, block: None, all_cases: false }
    }
}

fn refusal(q: &Consent, p: &Publishing) -> Option<&'static str> {
    let v = &p.view;
    let Some((old, (stood, _))) = v.declaration(&q.replaces).and_then(|d| Some((d, v.lines.stands(&d.id)?))) else { return Some("original-not-standing") };
    match v.lines.replaced_by(&old.id) {
        Some(by) if by == q.by => return Some("already-consented"),
        Some(_) => return Some("already-replaced"),
        None => {}
    }
    let Some(new) = v.declaration(&q.by) else { return Some("by-not-placed") };
    if new.doc.replaces.as_deref() != Some(q.replaces.as_str()) || new.doc.chain_id != v.publisher.chain || new.position <= *stood {
        return Some("by-cannot-replace");
    }
    if v.publisher.consents.iter().any(|c| c.broker == old.doc.broker && c.replaces == q.replaces && c.by == q.by) {
        return Some("already-consented");
    }
    q.from.as_ref().is_some_and(|f| *f != old.doc.broker).then_some("not-the-broker")
}

fn now_face(x: &Running) -> Value {
    obj(vec![("bps", Value::Int(x.bps)), ("ends", opt(x.ends, Value::Int)), ("segment", Value::Int(x.segment as u64))])
}

fn open_cases(q: &Consent, r: &Reader, p: &Publishing, after: Option<&Placed<Referral>>, failures: &mut Failures) -> Result<Vec<Value>, Stop> {
    let sent = if q.who.guild { Vec::new() } else { r.everyone()? };
    let cases = cases_of(r, &q.query(), 0, p, &sent, failures);
    let row = |x: &crate::report::Shown| {
        let j = x.judged().filter(|j| j.answer.verdict == Verdict::Pending)?;
        let Some(Cover::Referral { note, in_force, bps, .. }) = &j.answer.cover else { return None };
        let then = after.and_then(|d| law::segment(&d.doc.schedule, note.time, note.doc.until, j.facts.seat.block_timestamp).map(|i| d.doc.schedule[i].bps));
        (in_force.id == q.replaces).then(|| obj(vec![("afterBps", opt(then, Value::Int)), ("beforeBps", Value::Int(*bps)), ("key", s(&x.key))]))
    };
    Ok(cases.iter().filter_map(row).collect())
}

pub fn run(q: &Consent, wire: &Wire) -> Value {
    let mut failures: Failures = Vec::new();
    let none = BTreeMap::new();
    let mut out: Vec<(&str, Value)> = Vec::new();
    let mut read = || -> Result<(), Stop> {
        let b = basis(wire, None)?;
        out.push(("basis", basis_face(&q.table, &b, wire)));
        let r = q.table.reader(wire, b.block, &none);
        let sent = if q.who.guild { Vec::new() } else { r.everyone()? };
        let p = publishing(&r, &q.who, &sent)?;
        let (before, after) = (p.view.declaration(&q.replaces), p.view.declaration(&q.by));
        let count = |_: &str| 0;
        let face = |d: Option<&Placed<Referral>>| opt(d, |d| views::declaration(&r, &p.view, d, b.time, &count));
        let moved: Vec<Moved> = law::once_replaced(&p.view.publisher, &q.replaces, Next::Placed(&q.by), b.time);
        let soon = |x: &Running| [x.segment_ends, x.ends].into_iter().flatten().any(|e| e.saturating_sub(b.time) < DAY);
        let client = |x: &Moved| obj(vec![("after", opt(x.after.as_ref(), now_face)), ("before", now_face(&x.before)), ("client", s(&x.client)), ("soon", Value::Bool(soon(&x.before) || x.after.as_ref().is_some_and(soon)))]);
        let open = open_cases(q, &r, &p, after, &mut failures)?;
        let lowers = moved.iter().filter(|x| x.after.as_ref().is_some_and(|a| a.bps < x.before.bps)).count() as u64;
        let loses = moved.iter().filter(|x| x.after.is_none()).count() as u64;
        let other = before.zip(after).filter(|(a, b)| a.doc.broker != b.doc.broker).map(|(_, b)| b.doc.broker.as_str());
        let (bytes, to) = (q.paper(), q.table.registry.as_str());
        let why = refusal(q, &p);
        out.extend([("after", face(after)), ("before", face(before)), ("clients", list(&moved, client)), ("loses", Value::Int(loses)), ("lowers", Value::Int(lowers)), ("openCases", Value::Arr(open)), ("otherBroker", opt(other, s))]);
        out.push(("allowed", Value::Bool(why.is_none())));
        out.extend(why.map(|w| ("why", s(w))));
        if why.is_none() && twenty(to).is_some() {
            out.push(("document", obj(vec![("text", Value::Str(String::from_utf8(bytes.clone()).unwrap_or_default())), ("word", s(&hexform::encode(&galeed::cryptox::keccak256(&bytes))))])));
            out.push(("tx", obj(vec![("chainId", Value::Int(q.table.chain)), ("data", s(&hexform::encode(&galeed_anchor::abi::call_bytes(galeed_anchor::abi::PUBLISH, &bytes)))), ("to", s(to)), ("value", s("0"))])));
        }
        Ok(())
    };
    let got = read();
    if let Err(e) = &got {
        note(&mut failures, e, None);
    }
    if got.is_err() || !failures.is_empty() {
        out.retain(|(k, _)| !["allowed", "why", "tx", "document"].contains(k));
        out.push(("allowed", Value::Bool(false)));
        for (k, v) in [("after", Value::Null), ("before", Value::Null), ("clients", Value::Arr(Vec::new())), ("loses", Value::Int(0)), ("lowers", Value::Int(0)), ("openCases", Value::Arr(Vec::new())), ("otherBroker", Value::Null), ("basis", Value::Null)] {
            if !out.iter().any(|(x, _)| *x == k) {
                out.push((k, v));
            }
        }
    }
    out.push(("failures", list(&failures, |(f, c)| f.face(c))));
    obj(out)
}
