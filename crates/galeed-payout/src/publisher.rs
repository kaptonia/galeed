use crate::doc::{self, Act, Body, Client, Dues, Referral};
use crate::law::Seat;
use crate::KIND;
use galeed::audit::{self, Input, Record};
use galeed::body;
use galeed::envelope;
use galeed::hexform;
use galeed::json::Value;
use galeed_roster as ro;
use std::collections::{BTreeMap, BTreeSet};

pub type Position = (u64, u64, String);

#[derive(Clone, Debug, Default)]
pub struct Dated {
    pub logs: ro::Logs,
    pub times: BTreeMap<(u64, u64), u64>,
}

impl Dated {
    pub fn of<E>(logs: ro::Logs, time: impl Fn(&ro::Publication) -> Result<u64, E>) -> Result<Dated, E> {
        let times = logs.publications.iter().filter(|p| doc::of_kind(&p.document)).map(|p| Ok(((p.block_number, p.log_index), time(p)?))).collect::<Result<_, E>>()?;
        Ok(Dated { logs, times })
    }

    fn time(&self, p: &ro::Publication) -> u64 {
        self.times.get(&(p.block_number, p.log_index)).copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed<T> {
    pub id: String,
    pub position: Position,
    pub time: u64,
    pub doc: T,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consented {
    pub broker: String,
    pub replaces: String,
    pub by: String,
    pub at: (u64, u64),
    pub time: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Guild,
    Judge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Covenant {
    word: String,
    before: Option<u64>,
    venues: Vec<(u64, String)>,
    quotes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publisher {
    pub kind: Kind,
    pub chain: u64,
    pub declarations: Vec<Placed<Referral>>,
    pub notes: Vec<Placed<Client>>,
    pub dues: Vec<Placed<Option<Dues>>>,
    pub consents: Vec<Consented>,
    pub unread: Vec<(String, doc::Fault)>,
    keys: BTreeSet<String>,
    covenants: Vec<Covenant>,
}

pub fn consents(d: &Dated) -> Vec<Consented> {
    d.logs
        .publications
        .iter()
        .filter_map(|p| match doc::read_document(p).ok()?.body {
            Body::Consent(c) => Some(Consented { broker: p.emitter.clone(), replaces: c.replaces, by: c.by, at: (p.block_number, p.log_index), time: d.time(p) }),
            _ => None,
        })
        .collect()
}

pub fn office(logs: &ro::Logs, guild: &str) -> Vec<ro::Publication> {
    let keys = ro::record_keys(logs, guild);
    let mut out: Vec<ro::Publication> = logs.publications.iter().filter(|p| keys.contains(&p.emitter) && ro::current_at(logs, guild, (p.block_number, p.log_index)) == p.emitter).cloned().collect();
    out.sort_by_key(|p| (p.block_number, p.log_index));
    out
}

fn quotes_of(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_obj).map(|m| m.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default()
}

fn venues_of(v: Option<&Value>) -> Vec<(u64, String)> {
    let row = |e: &Value| Some((e.get(ro::key::CHAIN_ID)?.as_int()?, e.get(ro::key::CODE_HASH)?.as_str()?.to_string()));
    v.and_then(Value::as_arr).map(|a| a.iter().filter_map(row).collect()).unwrap_or_default()
}

impl Covenant {
    fn names(&self, chain: u64, contract: &str, code_hash: &str) -> bool {
        self.venues.iter().any(|(c, h)| *c == chain && h == code_hash)
            || self.quotes.iter().any(|k| {
                [contract, code_hash].into_iter().any(|item| {
                    let rest = k.strip_prefix(&format!("{chain}:{item}"));
                    rest.is_some_and(|r| r.is_empty() || r.strip_prefix(':').is_some_and(hexform::is_hex20))
                })
            })
    }
}

impl Covenant {
    fn of_body(body: &Value) -> Covenant {
        Covenant { word: String::new(), before: None, venues: venues_of(body.get(ro::key::VENUES)), quotes: quotes_of(body.get(ro::key::QUOTES)) }
    }

    fn reaches(&self, chain: u64) -> bool {
        let named = |k: &String| k.strip_prefix(&format!("{chain}:")).map(|r| r.split(':').next().unwrap_or_default().to_string());
        self.venues.iter().any(|(c, _)| *c == chain) || self.quotes.iter().filter_map(named).any(|a| hexform::is_hex20(&a) || hexform::is_hex32(&a))
    }
}

pub fn covenant_names(body: &Value, chain: u64, contract: &str, code_hash: &str) -> bool {
    Covenant::of_body(body).names(chain, contract, code_hash)
}

pub fn covenant_reaches(body: &Value, chain: u64) -> bool {
    Covenant::of_body(body).reaches(chain)
}

impl Publisher {
    pub fn nothing(kind: Kind, chain: u64) -> Publisher {
        Publisher::empty(kind, chain, &Dated::default())
    }

    fn empty(kind: Kind, chain: u64, d: &Dated) -> Publisher {
        Publisher { kind, chain, declarations: Vec::new(), notes: Vec::new(), dues: Vec::new(), consents: consents(d), unread: Vec::new(), keys: BTreeSet::new(), covenants: Vec::new() }
    }

    fn take(&mut self, id: String, position: Position, time: u64, body: Body) {
        match body {
            Body::Referral(doc) => self.declarations.push(Placed { id, position, time, doc }),
            Body::Client(doc) => self.notes.push(Placed { id, position, time, doc }),
            Body::Dues(doc) => self.dues.push(Placed { id, position, time, doc: Some(doc) }),
            Body::Consent(_) => {}
        }
    }

    pub fn guild(d: &Dated, guild: &str, chain: u64) -> Publisher {
        let mut out = Publisher::empty(Kind::Guild, chain, d);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for p in office(&d.logs, guild) {
            let position = (p.block_number, p.log_index, String::new());
            match doc::read_document(&p) {
                Ok(doc::Document { body: Body::Consent(_), .. }) | Err(doc::Unread { act: Some(Act::Consent), .. }) => {}
                Ok(read) => {
                    if seen.insert(p.word.clone()) {
                        out.take(p.word.clone(), position, d.time(&p), read.body);
                    }
                }
                Err(doc::Unread { act: Some(act), fault }) => {
                    if seen.insert(p.word.clone()) {
                        out.unread.push((p.word.clone(), fault));
                        if act == Act::Dues {
                            out.dues.push(Placed { id: p.word.clone(), position, time: d.time(&p), doc: None });
                        }
                    }
                }
                Err(doc::Unread { act: None, .. }) => {
                    let Ok(ro::Doc::Covenant(c)) = ro::decode(&p) else { continue };
                    if c.guild == p.emitter && c.chain_id == chain {
                        out.covenants.push(Covenant { word: c.sha256, before: Some(p.block_number), venues: c.venues.unwrap_or_default().into_iter().map(|v| (v.chain_id, v.code_hash)).collect(), quotes: quotes_of(c.quotes.as_ref()) });
                    }
                }
            }
        }
        out
    }

    pub fn judge(d: &Dated, input: &Input, chain: u64) -> Publisher {
        let mut out = Publisher::empty(Kind::Judge, chain, d);
        let on = cut(input, |r| r.chain_id == chain);
        let view = View::of(&on);
        out.keys = view.lineage;
        let mut kinds: BTreeMap<String, (u64, Value)> = BTreeMap::new();
        for bytes in audit::carried(&on) {
            let Ok(e) = envelope::accept(bytes) else { continue };
            let id = hexform::encode(&e.entry_id);
            if let Some(b) = e.body_of_type(body::AMANAH).filter(|_| view.anchored.contains_key(&id)) {
                out.covenants.push(Covenant { word: id, before: None, venues: venues_of(b.get(ro::key::VENUES)), quotes: quotes_of(b.get(ro::key::QUOTES)) });
            } else if let Some(b) = e.body_of_type(KIND) {
                let seq = e.value.get(envelope::KEY_SEQ).and_then(Value::as_int).unwrap_or(0);
                kinds.insert(id, (seq, b.clone()));
            }
        }
        for (id, r) in placed(&on, &kinds) {
            let (seq, b) = &kinds[&id];
            match doc::read_body(b) {
                Ok(read) => out.take(id.clone(), (r.block_number, *seq, id), r.block_timestamp, read),
                Err(fault) => out.unread.push((id, fault)),
            }
        }
        out
    }

    pub fn on_track(&self, seat: &Seat) -> bool {
        (self.kind == Kind::Guild || self.keys.contains(&seat.judge)) && self.covenants.iter().any(|c| c.word == seat.amanah_hash && c.before.is_none_or(|b| b < seat.block_number) && c.names(self.chain, &seat.contract, &seat.code_hash))
    }


    pub fn reaches(&self) -> Option<bool> {
        self.covenants.iter().max_by_key(|c| c.before).map(|c| c.reaches(self.chain))
    }

    pub fn covenant_names(&self, word: &str, contract: &str, code_hash: &str) -> bool {
        self.covenants.iter().any(|c| c.word == word && c.names(self.chain, contract, code_hash))
    }

    pub fn covenants_naming(&self, contract: &str, code_hash: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in self.covenants.iter().filter(|c| c.names(self.chain, contract, code_hash)) {
            if !out.contains(&c.word) {
                out.push(c.word.clone());
            }
        }
        out
    }

    pub fn names_deployment(&self, contract: &str, code_hash: &str) -> bool {
        self.covenants.iter().any(|c| c.names(self.chain, contract, code_hash))
    }
}

struct View {
    lineage: BTreeSet<String>,
    anchored: BTreeMap<String, Vec<(u64, String)>>,
}

impl View {
    fn of(input: &Input) -> View {
        let report = audit::audit(input);
        let row = |a: &Value| Some((a.get("blockNumber")?.as_int()?, a.get("tx")?.as_str()?.to_string()));
        let anchored = report
            .get("anchored")
            .and_then(Value::as_arr)
            .map(|rows| rows.iter().filter_map(|r| Some((r.get("entry_id")?.as_str()?.to_string(), r.get("anchors")?.as_arr()?.iter().filter_map(row).collect()))).collect())
            .unwrap_or_default();
        View { lineage: audit::lineage_of(input), anchored }
    }
}

fn cut(input: &Input, keep: impl Fn(&Record) -> bool) -> Input {
    Input { root: input.root.clone(), anchors: input.anchors.iter().filter(|r| keep(r)).cloned().collect(), basis: input.basis.clone() }
}

fn at_block(on: &Input, block: u64) -> View {
    View::of(&cut(on, |a| a.block_number <= block))
}


fn placed<'a>(on: &'a Input, kinds: &BTreeMap<String, (u64, Value)>) -> Vec<(String, &'a Record)> {
    let mut rows: Vec<&Record> = on.anchors.iter().filter(|r| kinds.contains_key(&r.hash)).collect();
    rows.sort_by(|a, b| (a.block_number, a.tx.as_bytes()).cmp(&(b.block_number, b.tx.as_bytes())));
    let mut views: BTreeMap<u64, View> = BTreeMap::new();
    let mut out: Vec<(String, &Record)> = Vec::new();
    for r in rows {
        if out.iter().any(|(id, _)| *id == r.hash) {
            continue;
        }
        let view = views.entry(r.block_number).or_insert_with(|| at_block(on, r.block_number));
        if view.anchored.get(&r.hash).is_some_and(|rows| rows.iter().any(|(b, tx)| *b == r.block_number && *tx == r.tx)) {
            out.push((r.hash.clone(), r));
        }
    }
    out
}
