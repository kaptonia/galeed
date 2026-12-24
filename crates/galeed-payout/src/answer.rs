use crate::doc::{m, Body, Document, Unread};
use crate::law::{Answer, Cover, Verdict};
use galeed::json::Value;

pub mod k {
    pub const OK: &str = "ok";
    pub const TOKEN: &str = "token";
    pub const DOC: &str = "doc";
    pub const VERDICT: &str = "verdict";
    pub const REASON: &str = "reason";
    pub const COVER: &str = "cover";
    pub const NOTE: &str = "note";
    pub const DECLARATION: &str = "declaration";
    pub const IN_FORCE: &str = "inForce";
    pub const SEGMENT: &str = "segment";
    pub const CREDITED: &str = "credited";
    pub const DUE: &str = "due";
    pub const OVERALL: &str = "overall";
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    let mut m: Vec<(String, Value)> = members.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn doc_face(body: &Body, more: Vec<(&str, Value)>) -> Value {
    let mut members = body.members();
    members.extend(more.iter().map(|(k, v)| match *k {
        m::GUILD => (m::GUILD, v.clone()),
        _ => (m::ISSUED, v.clone()),
    }));
    obj(vec![(m::ACT, s(body.act().word())), (k::DOC, obj(members)), (k::OK, Value::Bool(true))])
}

fn refused(token: &str) -> Value {
    obj(vec![(k::OK, Value::Bool(false)), (k::TOKEN, s(token))])
}

pub fn document(r: &Result<Document, Unread>) -> Value {
    match r {
        Ok(d) => doc_face(&d.body, d.issue.as_ref().map(|i| vec![(m::GUILD, s(&i.guild)), (m::ISSUED, Value::Int(i.issued))]).unwrap_or_default()),
        Err(u) => refused(u.fault.name()),
    }
}

pub fn body(r: &Result<Body, crate::doc::Fault>) -> Value {
    match r {
        Ok(b) => doc_face(b, Vec::new()),
        Err(f) => refused(f.name()),
    }
}

pub fn cover(c: &Cover) -> Value {
    match c {
        Cover::Referral { note, named, in_force, segment, bps, .. } => obj(vec![
            (m::ACT, s("referral")),
            (k::NOTE, s(&note.id)),
            (k::DECLARATION, s(&named.id)),
            (k::IN_FORCE, s(&in_force.id)),
            (k::SEGMENT, Value::Int(*segment as u64)),
            (m::BPS, Value::Int(*bps)),
        ]),
        Cover::Dues { declaration, .. } => obj(vec![(m::ACT, s("dues")), (k::DECLARATION, s(&declaration.id)), (m::BPS, Value::Int(declaration.doc.bps))]),
    }
}

pub fn verdict(a: &Answer) -> Value {
    let mut out = vec![(k::OK, Value::Bool(true)), (k::VERDICT, s(a.verdict.word()))];
    out.extend(a.reason.map(|r| (k::REASON, s(r.word()))));
    if let (Some(c), Some(due)) = (&a.cover, a.due()) {
        out.extend([(k::COVER, cover(c)), (k::CREDITED, s(&a.credited)), (k::DUE, s(&due))]);
    }
    obj(out)
}

pub fn overall(v: Verdict) -> Value {
    obj(vec![(k::OVERALL, s(v.word()))])
}
