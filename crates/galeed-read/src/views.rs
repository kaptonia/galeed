use crate::reader::Reader;
use crate::wire::{list, obj, opt, s, Failed, Stop};
use galeed::json::Value;
use galeed_payout::check::{GuildRead, JudgeRead, Judged};
use galeed_payout::doc::{m, Client, Dues, DuesTo, Referral, ReferralTo, Share};
use galeed_payout::law::{self, Cover, Dead, Destination, Held, Lines, Loose, State};
use galeed_payout::publisher::{Kind, Placed, Position, Publisher};
use galeed_payout::reads::Item;
use std::collections::BTreeMap;

pub type Spots = BTreeMap<String, String>;

pub struct View {
    pub kind: Kind,
    pub address: String,
    pub publisher: Publisher,
    pub lines: Lines,
    pub txs: Spots,
}

impl View {
    fn of(address: &str, publisher: Publisher, tx: impl Fn(&str, &Position) -> Option<String>) -> View {
        let p = &publisher;
        let placed = p.declarations.iter().map(|d| (&d.id, &d.position)).chain(p.notes.iter().map(|d| (&d.id, &d.position))).chain(p.dues.iter().map(|d| (&d.id, &d.position)));
        let txs = placed.filter_map(|(id, at)| Some((id.clone(), tx(id, at)?))).collect();
        View { kind: publisher.kind, address: address.to_string(), lines: Lines::of(&publisher), txs, publisher }
    }

    pub fn guild(address: &str, g: &GuildRead) -> View {
        View::of(address, g.guild.first().publisher.clone(), |_, at| g.txs.get(&(at.0, at.1)).cloned())
    }

    pub fn judge(address: &str, j: &JudgeRead) -> View {
        View::of(address, j.publisher.clone(), |id, at| j.input.anchors.iter().filter(|a| a.hash == id && a.block_number == at.0).map(|a| a.tx.clone()).min())
    }

    pub fn nothing(address: &str, kind: Kind, chain: u64) -> View {
        View::of(address, Publisher::nothing(kind, chain), |_, _| None)
    }

    pub fn role(&self) -> &'static str {
        if self.kind == Kind::Guild { "guild" } else { "judge" }
    }

    pub fn placed(&self, id: &str, at: &Position, time: u64) -> Value {
        obj(vec![("block", Value::Int(at.0)), ("time", Value::Int(time)), ("tx", opt(self.txs.get(id).map(String::as_str), s))])
    }

    pub fn declaration(&self, id: &str) -> Option<&Placed<Referral>> {
        self.publisher.declarations.iter().find(|d| d.id == id)
    }

    pub fn state(&self, d: &Placed<Referral>, now: u64) -> State {
        law::state(&self.publisher, &self.lines, d, now)
    }

    pub fn held(&self, n: &Placed<Client>, now: u64) -> Held {
        law::held(&self.publisher, &self.lines, n, now)
    }

    pub fn under<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Placed<Client>> {
        self.publisher.notes.iter().filter(move |x| law::version_of(&self.publisher, &self.lines, x).map_or(x.doc.declaration.as_str(), |v| v.id.as_str()) == id)
    }

    fn ends(&self, n: &Placed<Client>) -> Option<u64> {
        law::version_of(&self.publisher, &self.lines, n).map_or(n.doc.until, |v| law::runs_until(&v.doc.schedule, n.time, n.doc.until))
    }
}

pub fn shares(rows: &[Share]) -> Value {
    list(rows, |r| obj(vec![(m::BPS, Value::Int(r.bps)), (m::PAYEE, s(&r.payee))]))
}

pub fn dead_word(d: Dead) -> &'static str {
    match d {
        Dead::OriginalNotStanding => "original-not-standing",
        Dead::AnotherFirst => "another-first",
        Dead::NoConsent => "no-consent",
    }
}

pub fn loose_word(l: Loose) -> &'static str {
    match l {
        Loose::NotStanding => "declaration-not-standing",
        Loose::Replaced => "declaration-replaced",
        Loose::OutsideTerm => "outside-term",
    }
}

fn state_word(x: State) -> &'static str {
    match x {
        State::Standing => "standing",
        State::NotStarted => "not-started",
        State::TermOver => "term-over",
        State::Awaiting => "awaiting-consent",
        State::Replaced => "replaced",
        State::OtherChain => "other-chain",
        State::Dead(_) => "dead",
    }
}

fn has_code(r: &Reader, at: &str) -> Value {
    match r.wire.code(Item::Venue, at, r.place.block) {
        Ok(c) => Value::Bool(!c.is_empty()),
        Err(_) => Value::Null,
    }
}

fn address_target(r: &Reader, a: &str) -> Value {
    obj(vec![("address", s(a)), ("hasCode", has_code(r, a)), ("kind", s("address"))])
}

fn split_target(fixed: &[Share]) -> Value {
    let mut out = vec![("kind", s("split"))];
    if !fixed.is_empty() {
        out.push(("fixed", shares(fixed)));
    }
    obj(out)
}

pub fn client(v: &View, n: &Placed<Client>, now: u64, cases: u64) -> Value {
    let (word, why, run) = match v.held(n, now) {
        Held::Live(x) => ("live", None, Some(x)),
        Held::Behind(x, _) => ("behind-earlier-note", None, Some(x)),
        Held::Ended => ("ended", None, None),
        Held::Loose(l) => ("no-effect", Some(loose_word(l)), None),
    };
    let mut out = vec![
        (m::BPS, opt(run.as_ref().map(|x| x.bps), Value::Int)),
        ("cases", Value::Int(cases)),
        ("client", s(&n.doc.client)),
        ("ends", opt(v.ends(n), Value::Int)),
        ("note", s(&n.id)),
        ("placed", v.placed(&n.id, &n.position, n.time)),
        ("segment", opt(run.as_ref().map(|x| x.segment as u64), Value::Int)),
        ("segmentEnds", opt(run.as_ref().and_then(|x| x.segment_ends), Value::Int)),
        ("state", s(word)),
    ];
    out.extend(why.map(|w| ("why", s(w))));
    obj(out)
}

pub fn declaration(r: &Reader, v: &View, d: &Placed<Referral>, now: u64, cases: &dyn Fn(&str) -> u64) -> Value {
    let at = v.state(d, now);
    let target = match &d.doc.to {
        ReferralTo::Address(a) => address_target(r, a),
        ReferralTo::Split { guild } => split_target(&guild.iter().cloned().collect::<Vec<_>>()),
    };
    let row = |x: &galeed_payout::doc::Segment| {
        let mut out = vec![(m::BPS, Value::Int(x.bps))];
        out.extend(x.days.map(|n| (m::DAYS, Value::Int(n))));
        obj(out)
    };
    let mut out = vec![
        (m::ACT, s("referral")),
        (m::BROKER, s(&d.doc.broker)),
        ("clients", list(v.under(&d.id), |n| client(v, n, now, cases(&n.id)))),
        (m::FROM, Value::Int(d.doc.from)),
        ("id", s(&d.id)),
        ("note", opt(d.doc.note_md.as_deref(), s)),
        ("placed", v.placed(&d.id, &d.position, d.time)),
        (m::SCHEDULE, list(&d.doc.schedule, row)),
        ("state", s(state_word(at))),
        ("target", target),
        (m::UNTIL, Value::Int(d.doc.until)),
    ];
    if let State::Dead(why) = at {
        out.push(("why", s(dead_word(why))));
    }
    out.extend(d.doc.replaces.as_deref().map(|x| (m::REPLACES, s(x))));
    out.extend(v.lines.replaced_by(&d.id).map(|x| ("replacedBy", s(x))));
    obj(out)
}

pub fn dues(r: &Reader, v: &View, d: &Placed<Option<Dues>>, now: u64) -> Option<Value> {
    let x = d.doc.as_ref()?;
    let last = law::dues_current(&v.publisher, None).is_some_and(|c| c.id == d.id);
    let state = match now {
        _ if x.chain_id != v.publisher.chain => "other-chain",
        _ if !last => "replaced",
        t if t < x.from => "not-started",
        t if t > x.until => "term-over",
        _ => "standing",
    };
    let target = match &x.to {
        DuesTo::Address(a) => address_target(r, a),
        DuesTo::Split { payee } => split_target(&[Share { payee: payee.clone(), bps: x.bps }]),
    };
    Some(obj(vec![(m::ACT, s("dues")), (m::BPS, Value::Int(x.bps)), ("clients", Value::Arr(Vec::new())), (m::FROM, Value::Int(x.from)), ("id", s(&d.id)), ("note", opt(x.note_md.as_deref(), s)), ("placed", v.placed(&d.id, &d.position, d.time)), ("state", s(state)), ("target", target), (m::UNTIL, Value::Int(x.until))]))
}

pub fn versions(c: &Cover, v: &View, seated: u64) -> Vec<(String, Destination)> {
    match c {
        Cover::Dues { declaration, destination } => vec![(declaration.id.clone(), destination.clone())],
        Cover::Referral { in_force, note, .. } => {
            let line = v.lines.line(&in_force.id);
            let later = line.iter().skip_while(|id| **id != in_force.id).filter_map(|id| v.declaration(id));
            later.filter_map(|d| Some((d.id.clone(), law::destination(&d.doc, law::segment(&d.doc.schedule, note.time, note.doc.until, seated)?)))).collect()
        }
    }
}

pub fn registered_version(j: &Judged, all: &[(String, Destination)]) -> Option<String> {
    let to = j.facts.seat.payout.as_deref()?;
    let fits = |d: &Destination| match d {
        Destination::Address(a) => a == to,
        Destination::Table(rows) => j.split.fixed.as_ref() == Some(rows),
    };
    all.iter().find(|(_, d)| fits(d)).map(|(id, _)| id.clone())
}

pub fn unread_answer(e: &Failed, key: &str) -> Value {
    if e.detail.iter().any(|(_, said)| said == galeed::audit::NO_LABEL) {
        return obj(vec![("ok", Value::Bool(false)), ("reason", s(galeed::audit::NO_LABEL))]);
    }
    obj(vec![("notRead", e.face(&[key.to_string()]))])
}

pub fn failed(e: &Stop) -> Option<&Failed> {
    match e {
        Stop::Unread(f) => Some(f),
        Stop::Wait => None,
    }
}
