use crate::consensus::{self, Reading, SOURCING_AGREED, SOURCING_SINGLE};
use crate::rpc::{Broke, Endpoint, Trouble};
use crate::scan::{Asked, LogFilter, Shape, Topic};
use crate::endpoints::{Endpoints, Nodes};
use crate::errors::ChainError;
use crate::wire::{Body, W};
use crate::json::Value as Core;
use galeed::json::Value;

pub const LOGS_METHOD: &str = "eth_getLogs";

pub const UNDEPLOYED: &str = "registry-undeployed";
pub const FROM_BLOCK: &str = "fromBlock";
pub const TO_BLOCK: &str = "toBlock";
pub const ADDRESS: &str = "address";
pub const TOPICS: &str = "topics";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    At(usize),
    Named(Wide),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wide {
    WholeCase,
    OwnProposal,
    OneEvent,
}

pub const WIDE: [Wide; 3] = [Wide::WholeCase, Wide::OwnProposal, Wide::OneEvent];

impl Wide {
    pub fn name(self) -> &'static str {
        match self {
            Wide::WholeCase => "whole-case",
            Wide::OwnProposal => "own-proposal",
            Wide::OneEvent => "one-event",
        }
    }

    pub fn by_name(name: &str) -> Option<Wide> {
        WIDE.into_iter().find(|w| w.name() == name)
    }

    pub fn subject(self) -> Subject {
        Subject::Named(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Got {
    pub logs: Vec<Value>,
    pub sourcing: &'static str,
    pub unread: Vec<ChainError>,
    pub logs_only: bool,
    pub indexed: bool,
}

pub const SOURCING_INDEXED: &str = "log-index";

impl Got {
    pub fn said(&self) -> &'static str {
        if self.sourcing == SOURCING_SINGLE && self.indexed {
            SOURCING_INDEXED
        } else {
            self.sourcing
        }
    }
}

pub fn weaker(a: &'static str, b: &'static str) -> &'static str {
    let rank = |s: &str| match s {
        SOURCING_SINGLE => 2,
        SOURCING_INDEXED => 1,
        _ => 0,
    };
    if rank(a) >= rank(b) {
        if rank(a) == 0 { SOURCING_AGREED } else { a }
    } else {
        b
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogsError {
    Unread { from: u64, to: u64, reading: Reading },
    Head(consensus::NoHead),
    Unnarrowed,
    Undeployed { chain_id: u64 },
    Unnamed,
    Unwritten,
}

pub fn quantity(n: u64) -> String {
    format!("0x{n:x}")
}

fn open_end(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> Result<(u64, bool), LogsError> {
    match consensus::head_block(nodes, eps, chain_id) {
        Ok((h, r)) => Ok((h, !r.green())),
        Err(e) => Err(LogsError::Head(e)),
    }
}


#[allow(clippy::too_many_arguments)]
pub fn logs(nodes: &Nodes, eps: &Endpoints, chain_id: u64, filter: &[(String, Value)], subject: Subject, from: u64, to: Option<u64>, on_ask: &mut dyn FnMut(u64, Option<u64>)) -> Result<Got, LogsError> {
    if !named(filter, subject)? {
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new(), logs_only: false, indexed: false });
    }
    if !narrowed(filter) {
        return Err(LogsError::Unnarrowed);
    }
    let filter = &filter_of(filter).ok_or(LogsError::Unwritten)?;
    if filter.addresses.iter().any(|a| crate::nodes::undeployed(chain_id, &galeed::hexform::encode(a))) {
        return Err(LogsError::Undeployed { chain_id });
    }
    let from = from_start(eps, chain_id, from, &filter.addresses);
    if to.is_some_and(|t| from > t) {
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new(), logs_only: false, indexed: false });
    }
    let (to, head_single) = match to {
        Some(t) => (t, false),
        None => open_end(nodes, eps, chain_id)?,
    };
    if from > to {
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new(), logs_only: false, indexed: false });
    }
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: vec![ChainError::no_endpoint(chain_id)] } });
    }
    let (asked_through, kept_out) = serving_fronts(nodes, urls, chain_id);
    if asked_through.is_empty() {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: kept_out.into_iter().map(|(n, t)| ChainError::of(&n, crate::judge::Missing::Trouble(t))).collect() } });
    }
    let _table = crate::settled::nodes_of(asked_through.iter().map(|(_, ep)| ep.place()).collect::<Vec<String>>().iter().map(String::as_str));
    index_taken();
    let told = Told::record();
    let fronts: Vec<Box<dyn Endpoint + Send>> = asked_through.into_iter().map(|(name, ep)| Box::new(Told { ep, name, said: told.clone() }) as Box<dyn Endpoint + Send>).collect();
    let got = crate::scan::logs_agreed(fronts, chain_id, filter, from, to);
    told.tell(urls, on_ask);
    let named = |place: &str| urls.iter().find(|u| nodes.place(u) == place).cloned().unwrap_or_else(|| place.to_string());
    let mut gave_way: Vec<ChainError> = Vec::new();
    let mut stood_aside: Vec<String> = Vec::new();
    let refused_raw: Vec<crate::scan::Refusal> = got.refused.iter().map(|(_, r)| r.clone()).collect();
    let refused: Vec<(String, Trouble)> = got
        .refused
        .into_iter()
        .filter_map(|(place, r)| match r.over_asks() {
            Some(cap) => {
                gave_way.push(ChainError::over_asks(&named(&place), cap, r.detail()));
                None
            }
            None => {
                if matches!(r, Refusal::Unanswered { asked: Asked::NoAddress | Asked::NoReceipt(_), .. }) {
                    stood_aside.push(named(&place));
                }
                Some((named(&place), trouble_of(r)))
            }
        })
        .collect();
    if got.answered > 0 {
        for (n, t) in refused.iter().filter(|(n, _)| !stood_aside.contains(n)) {
            nodes.heard(n, LOGS_METHOD, &Err(t.clone()));
        }
    }
    let missed: Vec<ChainError> = index_missed(chain_id);
    let indexed = !head_single && got.by_index;
    let unread = |refused: Vec<(String, Trouble)>, kept_out: Vec<(String, Trouble)>| -> Vec<ChainError> { refused.into_iter().chain(kept_out).map(|(n, t)| ChainError::of(&n, crate::judge::Missing::Trouble(t))).chain(gave_way.iter().cloned()).chain(missed.iter().cloned()).collect() };
    let logs_of = |logs: Vec<W>| logs.iter().map(|l| crate::wire::value_of(l).ok_or(())).collect::<Result<Vec<Value>, ()>>();
    let unshaped = || LogsError::Unread { from, to, reading: Reading::Unavailable { errors: Vec::new() } };
    if got.answered == 0 {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: unread(refused, kept_out) } });
    }
    if got.agreed {
        let logs = logs_of(got.logs).map_err(|_| unshaped())?;
        let silent: Vec<(String, Trouble)> = told.refusals(urls).into_iter().filter(|(n, _)| !refused.iter().any(|(r, _)| r == n) && !gave_way.iter().any(|g| g.endpoint == *n)).collect();
        let mut all = refused;
        all.extend(silent);
        let sourcing = if head_single || indexed { SOURCING_SINGLE } else { SOURCING_AGREED };
        return Ok(Got { logs, sourcing, unread: crate::fates::with_unread(nodes, urls, unread(all, kept_out)), logs_only: indexed, indexed });
    }
    if got.answered == 1 {
        let logs = logs_of(got.logs).map_err(|_| unshaped())?;
        let logs_only = indexed || logs_alone(&kept_out, &refused_raw);
        return Ok(Got { logs, sourcing: SOURCING_SINGLE, unread: crate::fates::with_unread(nodes, urls, unread(refused, kept_out)), logs_only, indexed });
    }
    let answered: Vec<(String, Vec<Value>)> = told.answers(urls).into_iter().filter(|(n, _)| !refused.iter().any(|(r, _)| r == n) && !kept_out.iter().any(|(k, _)| k == n) && !gave_way.iter().any(|g| g.endpoint == *n)).collect();
    let behind: Vec<String> = answered.iter().filter(|(n, l)| crate::rest::of_lane(n).is_some() && answered.iter().any(|(m, o)| m != n && only_behind(l, o))).map(|(n, _)| n.clone()).collect();
    let rest: Vec<&(String, Vec<Value>)> = answered.iter().filter(|(n, _)| !behind.contains(n)).collect();
    if !behind.is_empty() && rest.len() == 1 {
        let mut more = unread(refused, kept_out);
        more.extend(behind.iter().map(|n| ChainError::of(n, crate::judge::Missing::Trouble(Trouble::Transport(Broke::LogsBehind { node: galeed_net::sayable(n) })))));
        return Ok(Got { logs: rest[0].1.clone(), sourcing: SOURCING_SINGLE, unread: crate::fates::with_unread(nodes, urls, more), logs_only: false, indexed: false });
    }
    Err(LogsError::Unread { from, to, reading: Reading::Disagreed { answers: answered.into_iter().map(|(n, _)| (n, None)).collect() } })
}

pub fn unread_of(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> Vec<ChainError> {
    crate::fates::with_unread(nodes, eps.of(chain_id), index_missed(chain_id))
}

fn index_taken() {}


fn index_missed(chain_id: u64) -> Vec<ChainError> {
    crate::action::index_misses(chain_id).iter().map(|m| ChainError::of(&m.node, crate::judge::Missing::Unreadable(m.evidence()))).collect()
}


fn logs_alone(kept_out: &[(String, Trouble)], refused: &[crate::scan::Refusal]) -> bool {
    kept_out.is_empty() && !refused.is_empty() && refused.iter().all(crate::scan::Refusal::logs_unread)
}


fn only_behind(row: &[Value], more: &[Value]) -> bool {
    let cores = |logs: &[Value]| logs.iter().map(crate::form::core).collect::<Vec<Core>>();
    crate::endpoints::only_behind(&cores(row), &cores(more), |l| l.member("blockNumber").and_then(Core::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()))
}

fn block_number(log: &Value) -> Option<u64> {
    log.get("blockNumber").and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
}

#[allow(clippy::type_complexity)]
fn serving_fronts(nodes: &Nodes, urls: &[String], chain_id: u64) -> (Vec<(String, Box<dyn Endpoint + Send>)>, Vec<(String, Trouble)>) {
    let served = consensus::chain_ids_for(nodes, urls, Some(chain_id));
    let mut through = Vec::new();
    let mut out = Vec::new();
    for (name, ep) in nodes.channels(urls) {
        match served.iter().find(|(n, _)| *n == name).map(|(_, s)| s.clone()).unwrap_or(consensus::Served::Pending) {
            consensus::Served::Pending => through.push((name, ep)),
            consensus::Served::Silent(t) if nodes.left(&name).is_none() && crate::oneread::passes_over(consensus::CHAIN_ID_METHOD, &t) => out.push((name, t)),
            s => match other_chain_said(chain_id, s.chain()) {
                Some(c) => out.push((name, consensus::wrong_chain(chain_id, c))),
                None => through.push((name, ep)),
            },
        }
    }
    (through, out)
}

#[derive(Clone, Default)]
struct Heard(std::sync::Arc<std::sync::Mutex<Vec<(String, (u64, u64), Result<Vec<Value>, Option<Trouble>>)>>>);

impl Told {
    fn record() -> Heard {
        Heard::default()
    }
}

impl Heard {
    fn note(&self, name: &str, range: (u64, u64), logs: Result<Vec<Value>, Option<Trouble>>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push((name.to_string(), range, logs));
    }

    fn tell(&self, urls: &[String], on_ask: &mut dyn FnMut(u64, Option<u64>)) {
        let heard = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut told: Vec<(u64, u64)> = Vec::new();
        for u in urls {
            for (_, r, _) in heard.iter().filter(|(n, _, _)| n == u) {
                if !told.contains(r) {
                    told.push(*r);
                    on_ask(r.0, Some(r.1));
                }
            }
        }
    }

    fn refusals(&self, urls: &[String]) -> Vec<(String, Trouble)> {
        let heard = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        urls.iter()
            .filter_map(|u| {
                let mine: Vec<&Result<Vec<Value>, Option<Trouble>>> = heard.iter().filter(|(n, _, _)| n == u).map(|(_, _, l)| l).collect();
                if mine.is_empty() || mine.iter().any(|l| l.is_ok()) {
                    return None;
                }
                mine.iter().rev().find_map(|l| l.as_ref().err().cloned().flatten()).map(|t| (u.clone(), t))
            })
            .collect()
    }

    fn answers(&self, urls: &[String]) -> Vec<(String, Vec<Value>)> {
        let heard = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        urls.iter()
            .filter_map(|u| {
                let mine: Vec<&Vec<Value>> = heard.iter().filter(|(n, _, _)| n == u).filter_map(|(_, _, l)| l.as_ref().ok()).collect();
                if mine.is_empty() {
                    return None;
                }
                let mut all: Vec<Value> = Vec::new();
                for l in mine.into_iter().flatten() {
                    if !all.contains(l) {
                        all.push(l.clone());
                    }
                }
                all.sort_by_key(|l| (block_number(l).unwrap_or(0), l.get("logIndex").and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0)));
                Some((u.clone(), all))
            })
            .collect()
    }
}

struct Told {
    ep: Box<dyn Endpoint + Send>,
    name: String,
    said: Heard,
}

impl crate::nodes::Fronts for Told {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Endpoint) -> R) -> R {
        f(self.ep.as_mut())
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Endpoint) -> R) -> R {
        f(self.ep.as_ref())
    }
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        let got = self.ep.call(method, params);
        self.heard(method, params, got)
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        let got = self.ep.call_within(method, params, within);
        self.heard(method, params, got)
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        Some(Box::new(Told { ep: self.ep.another()?, name: self.name.clone(), said: self.said.clone() }))
    }
}

impl Told {
    fn heard(&self, method: &str, params: &Core, got: Result<W, Trouble>) -> Result<W, Trouble> {
        if method != LOGS_METHOD {
            return got;
        }
        let at = |k: &str| params.as_arr().and_then(|a| a.first()).and_then(|f| f.member(k)).and_then(Core::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok());
        let got = declined_as_none(got);
        if let (Some(f), Some(t)) = (at(FROM_BLOCK), at(TO_BLOCK)) {
            let logs = match &got {
                Ok(w) => crate::wire::value_of(w).and_then(|v| match v {
                    Value::Arr(a) => Some(a),
                    _ => None,
                }).ok_or(None),
                Err(t) => Err(Some(t.clone())),
            };
            self.said.note(&self.name, (f, t), logs);
        }
        got
    }
}

crate::nodes::fronted!(Told);

fn declined_as_none(got: Result<W, Trouble>) -> Result<W, Trouble> {
    got
}


#[derive(Clone, Copy, Debug)]
pub struct Ahead<'a> {
    pub filter: &'a [(String, Value)],
    pub subject: Subject,
    pub from: u64,
    pub to: Option<u64>,
}

pub fn logs_ahead(nodes: &Nodes, eps: &Endpoints, chain_id: u64, reads: &[Ahead]) {
    if crate::action::current().is_none() {
        return;
    }
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return;
    }
    let mut head: Option<u64> = None;
    let mut windows: Vec<(LogFilter, u64, u64)> = Vec::new();
    for r in reads {
        if !matches!(named(r.filter, r.subject), Ok(true)) || !narrowed(r.filter) {
            continue;
        }
        let Some(filter) = filter_of(r.filter) else { continue };
        if filter.addresses.iter().any(|a| crate::nodes::undeployed(chain_id, &galeed::hexform::encode(a))) {
            continue;
        }
        let from = from_start(eps, chain_id, r.from, &filter.addresses);
        if r.to.is_some_and(|t| from > t) {
            continue;
        }
        let to = match (r.to, head) {
            (Some(t), _) => t,
            (None, Some(h)) => h,
            (None, None) => match open_end(nodes, eps, chain_id) {
                Ok((h, _)) => *head.insert(h),
                Err(_) => return,
            },
        };
        if from <= to && !windows.iter().any(|(f, a, b)| f.at(*a, *b) == filter.at(from, to)) {
            windows.push((filter, from, to));
        }
    }
    if windows.is_empty() {
        return;
    }
    let (through, _) = serving_fronts(nodes, urls, chain_id);
    let mut eps_of: Vec<Box<dyn Endpoint + Send>> = through.into_iter().map(|(_, ep)| ep).collect();
    let list = crate::settled::nodes_of(eps_of.iter().map(|e| e.place()).collect::<Vec<_>>().iter().map(String::as_str));
    let mut refs: Vec<&mut (dyn Endpoint + Send)> = eps_of.iter_mut().map(|e| e.as_mut()).collect();
    let reads: Vec<(&LogFilter, u64, u64)> = windows.iter().map(|(f, a, b)| (f, *a, *b)).collect();
    crate::scan::logs_ahead(&mut refs, chain_id, &reads, Some(&list));
}

fn other_chain_said(chain_id: u64, said: Option<u64>) -> Option<u64> {
    said.filter(|s| !endpoint_serves(&W::of(Body::Str(quantity(*s))), chain_id))
}


fn trouble_of(r: Refusal) -> Trouble {
    match r {
        Refusal::Unanswered { asked: Asked::Declined { said, .. }, .. } => Trouble::Node(said),
        Refusal::Unanswered { asked: Asked::Broke { broke, .. }, .. } => Trouble::Transport(broke),
        Refusal::Unanswered { asked: Asked::NotServed(k), .. } => Trouble::NotServed(k),
        Refusal::Malformed(Shape::Contradiction(k)) => Trouble::Contradiction(k),
        other => Trouble::Transport(Broke::Said(other.detail())),
    }
}

pub fn filter_of(filter: &[(String, Value)]) -> Option<LogFilter> {
    let bytes = |v: &Value| v.as_str().and_then(galeed::hexform::decode);
    let address = |v: &Value| -> Option<[u8; 20]> { bytes(v)?.try_into().ok() };
    let word = |v: &Value| -> Option<[u8; 32]> { bytes(v)?.try_into().ok() };
    let mut out = LogFilter { addresses: Vec::new(), topics: Vec::new() };
    for (k, v) in filter {
        match (k.as_str(), v) {
            (ADDRESS, Value::Arr(a)) => out.addresses = a.iter().map(address).collect::<Option<_>>()?,
            (ADDRESS, one) => out.addresses = vec![address(one)?],
            (TOPICS, Value::Arr(t)) => {
                out.topics = t
                    .iter()
                    .map(|x| match x {
                        Value::Null => Some(Topic::Any),
                        Value::Arr(any) => any.iter().map(word).collect::<Option<_>>().map(Topic::AnyOf),
                        one => word(one).map(Topic::One),
                    })
                    .collect::<Option<_>>()?
            }
            _ => return None,
        }
    }
    Some(out)
}

fn from_start(eps: &Endpoints, chain_id: u64, from: u64, addresses: &[[u8; 20]]) -> u64 {
    from.max(read_floor(eps, chain_id, addresses))
}


pub fn read_floor(eps: &Endpoints, chain_id: u64, addresses: &[[u8; 20]]) -> u64 {
    crate::deploy::deployed_floor(chain_id, addresses).unwrap_or_else(|| eps.start(chain_id))
}

pub fn named(filter: &[(String, Value)], subject: Subject) -> Result<bool, LogsError> {
    let Subject::At(position) = subject else {
        return if subject == Subject::Named(Wide::OneEvent) && !one_event_of_one(filter) { Err(LogsError::Unnamed) } else { Ok(true) };
    };
    let at = match filter.iter().find(|(m, _)| m == TOPICS).map(|(_, v)| v) {
        Some(Value::Arr(t)) => t.get(position),
        _ => None,
    };
    match at {
        Some(Value::Str(s)) if !s.is_empty() => Ok(true),
        Some(Value::Arr(a)) if a.is_empty() => Ok(false),
        Some(Value::Arr(a)) if a.iter().all(|x| x.as_str().is_some_and(|s| !s.is_empty())) => Ok(true),
        _ => Err(LogsError::Unnamed),
    }
}

fn one_event_of_one(filter: &[(String, Value)]) -> bool {
    let member = |k: &str| filter.iter().find(|(m, _)| m == k).map(|(_, v)| v);
    let one = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    member(ADDRESS).is_some_and(one) && matches!(member(TOPICS), Some(Value::Arr(t)) if t.len() == 1 && one(&t[0]))
}


pub fn narrowed(filter: &[(String, Value)]) -> bool {
    let present = |v: &Value| match v {
        Value::Str(s) => !s.is_empty(),
        Value::Arr(a) => !a.is_empty() && a.iter().all(|x| x.as_str().is_some_and(|s| !s.is_empty())),
        _ => false,
    };
    let member = |k: &str| filter.iter().find(|(m, _)| m == k).map(|(_, v)| v);
    member(ADDRESS).is_some_and(present) || matches!(member(TOPICS), Some(Value::Arr(t)) if t.get(1).is_some_and(present))
}


pub use crate::scan::{endpoint_serves, Refusal};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    fn addr() -> Value {
        Value::Str(format!("0x{}", "ab".repeat(20)))
    }
    fn topic(b: &str) -> Value {
        Value::Str(format!("0x{}", b.repeat(32)))
    }

    fn filter() -> Vec<(String, Value)> {
        vec![("address".to_string(), addr()), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))]
    }

    const SUBJECT: Subject = Subject::At(1);

    fn w(s: &str) -> W {
        wire::parse(s.as_bytes()).unwrap()
    }

    fn range_of(params: &Value) -> (u64, u64) {
        let at = |k: &str| match params {
            Value::Arr(ps) => ps.first().and_then(|f| f.get(k)).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0),
            _ => 0,
        };
        (at(FROM_BLOCK), at(TO_BLOCK))
    }

    type Rule = dyn Fn(&str, &str, u64, u64, usize) -> Result<W, Trouble> + Send + Sync;

    fn nodes(rule: Arc<Rule>) -> (Nodes, Arc<Mutex<Vec<(String, u64, u64)>>>) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::SeqCst);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let n = Nodes::new(move |name| {
            struct Node(String, Arc<Rule>, Arc<Mutex<Vec<(String, u64, u64)>>>);
            impl Endpoint for Node {
                fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
                    let params = &crate::form::own(params.clone());
                    if method == consensus::CHAIN_ID_METHOD {
                        return Ok(w("\"0x1\""));
                    }
                    if method == crate::chaintime::RECEIPT_METHOD {
                        return receipt_of(params);
                    }
                    let (f, t) = range_of(params);
                    let mut a = self.2.lock().unwrap();
                    let n = a.iter().filter(|(e, _, _)| *e == self.0).count();
                    if method == LOGS_METHOD {
                        a.push((self.0.clone(), f, t));
                    }
                    drop(a);
                    (self.1)(&self.0, method, f, t, n)
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.name()
                }
            }
            (format!("run{run}#{name}"), Ok(Box::new(Node(name.to_string(), rule.clone(), seen.clone())) as Box<dyn Endpoint + Send>))
        });
        (n, asked)
    }

    fn asked_of(asked: &Arc<Mutex<Vec<(String, u64, u64)>>>, ep: &str) -> Vec<(u64, u64)> {
        asked.lock().unwrap().iter().filter(|(e, _, _)| e == ep).map(|(_, f, t)| (*f, *t)).collect()
    }

    fn log_at(b: u64) -> String {
        format!(r#"{{"address":"0xab","blockNumber":"{}","transactionHash":"0x{b:064x}"}}"#, quantity(b))
    }

    fn sealed_log_at(b: u64) -> String {
        log_at(b).replacen('{', &format!("{{\"blockHash\":\"0x{b:064x}\","), 1)
    }

    fn sealed_logs_in(f: u64, t: u64) -> Result<W, Trouble> {
        let all: Vec<String> = (f..=t).filter(|b| b % 3 == 0).map(sealed_log_at).collect();
        Ok(w(&format!("[{}]", all.join(","))))
    }

    fn logs_in(f: u64, t: u64) -> Result<W, Trouble> {
        let all: Vec<String> = (f..=t).filter(|b| b % 3 == 0).map(log_at).collect();
        Ok(w(&format!("[{}]", all.join(","))))
    }

    fn receipt_of(params: &Value) -> Result<W, Trouble> {
        let b = params.as_arr().and_then(|p| p.first()).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        Ok(w(&format!(r#"{{"blockHash":"0x{b:064x}","blockNumber":"{}","logs":[{}],"status":"0x1","transactionHash":"0x{b:064x}"}}"#, quantity(b), sealed_log_at(b))))
    }

    fn node_says(code: i64, message: &str) -> Trouble {
        Trouble::Node(format!("{{\"code\":{code},\"message\":\"{message}\"}}"))
    }

    fn zero_waits() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
    }

    #[derive(Default)]
    struct MemKeep(Mutex<std::collections::BTreeMap<String, Vec<u8>>>);
    impl crate::settled::Keep for MemKeep {
        fn load(&self, part: &str) -> Option<Vec<u8>> {
            self.0.lock().unwrap().get(part).cloned()
        }
        fn save(&self, part: &str, plain: &[u8]) -> Result<(), crate::settled::Unkept> {
            self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
            Ok(())
        }
    }

    const NARROW: u64 = 200;
    const TOO_WIDE: &str = "getLogs request exceeded max allowed range of 200";

    #[test]
    fn a_narrow_node_is_asked_the_tail_the_other_was_asked_and_the_kept_part_stands() {
        zero_waits();
        let run = |differ: bool, second_to: u64| {
            let keep: Arc<MemKeep> = Arc::new(MemKeep::default());
            let rule: Arc<Rule> = Arc::new(move |node: &str, method: &str, f: u64, t: u64, _| match method {
                LOGS_METHOD if node == "b" && t - f + 1 > NARROW => Err(node_says(-32012, TOO_WIDE)),
                LOGS_METHOD if node == "b" && differ => {
                    let mut l = logs_in(f, t)?.as_arr().map(<[W]>::to_vec).unwrap_or_default();
                    l.push(w(&format!(r#"{{"address":"0xab","blockNumber":"{}"}}"#, quantity(t))));
                    Ok(W::of(Body::Arr(l)))
                }
                LOGS_METHOD => logs_in(f, t),
                _ => Ok(w("\"0x10000\"")),
            });
            let (n, asked) = nodes(rule);
            let first = {
                let _a = crate::action::open(Some(keep.clone()));
                logs(&n, &eps(), 1, &filter(), SUBJECT, 0, Some(10_000), &mut |_, _| {})
            };
            let b_first = asked_of(&asked, "b");
            let second = {
                let _a = crate::action::open(Some(keep.clone()));
                logs(&n, &eps(), 1, &filter(), SUBJECT, 0, Some(second_to), &mut |_, _| {})
            };
            (first, b_first, second, asked_of(&asked, "a"), asked_of(&asked, "b"))
        };
        let (first, b_first, second, a, b) = run(false, 10_050);
        assert_eq!(first.as_ref().map(|g| g.sourcing), Ok(SOURCING_SINGLE), "头一趟单源");
        assert!(!b_first.is_empty() && b_first.len() <= 2 && b_first.iter().all(|r| *r == (0, 10_000)), "头一趟限宽那一家只被问整段(拒后照耐心表再问一次),不切、不问尾巴:{b_first:?}");
        let tail = *a.last().unwrap();
        assert!(tail.0 > 0 && tail.1 == 10_050, "第二趟那一家只问留份之后的尾巴:{a:?}");
        assert_eq!(b.last(), Some(&tail), "限宽那一家只被问同一段尾巴:{b:?}");
        assert_eq!(second.as_ref().map(|g| g.sourcing), Ok(SOURCING_AGREED), "尾巴一致即 agreed");
        let (_, _, second, _, _) = run(true, 10_050);
        assert!(matches!(second, Err(LogsError::Unread { reading: Reading::Disagreed { .. }, .. })), "尾巴不同照旧不一致:{second:?}");
        let (_, _, second, _, _) = run(false, 20_000);
        assert_eq!(second.as_ref().map(|g| g.sourcing), Ok(SOURCING_SINGLE), "尾巴宽过上限照旧单源");
    }

    #[test]
    fn the_whole_range_is_asked_first_and_cut_only_where_no_node_answered_it_whole() {
        zero_waits();
        const CAP: u64 = 30_000;
        const WHOLE: (u64, u64) = (0, 99_999);
        let bounded = |both: bool| -> Arc<Rule> {
            Arc::new(move |node: &str, method: &str, f: u64, t: u64, _| match method {
                LOGS_METHOD if (both || node == "b") && t - f + 1 > CAP => Err(node_says(-32012, "exceed maximum block range: 30000")),
                LOGS_METHOD => logs_in(f, t),
                _ => Ok(w("\"0x20000\"")),
            })
        };
        let all: usize = (0..100_000u64).filter(|b| b % 3 == 0).count();
        let covers = |r: &[(u64, u64)]| {
            let mut at = 0u64;
            for (f, t) in r.iter().filter(|(f, t)| t - f + 1 <= CAP) {
                if *f == at {
                    at = t + 1;
                }
            }
            at == WHOLE.1 + 1
        };
        let within_cap = |r: &[(u64, u64)]| r.len() as u64 <= crate::action::asks_cap() + 2;
        let read_in_order = |got: &Got| {
            let blocks: Vec<u64> = got.logs.iter().filter_map(|l| l.get("blockNumber").and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())).collect();
            got.logs.len() == all && blocks.windows(2).all(|p| p[0] < p[1])
        };
        let _action = crate::action::open(None);
        let (n, asked) = nodes(bounded(true));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 0, Some(WHOLE.1), &mut |_, _| {}).expect("read in pieces");
        assert!(read_in_order(&got), "每条一次、按序:{}", got.logs.len());
        let (a, b) = (asked_of(&asked, "a"), asked_of(&asked, "b"));
        assert!(covers(&a) || covers(&b), "有一家以不过上限的段首尾相接读完整段:{a:?} {b:?}");
        assert!(a.first() == Some(&WHOLE) && b.first() == Some(&WHOLE), "两家都先问整段:{a:?} {b:?}");
        assert!(within_cap(&a) && within_cap(&b), "各家问数不过上限:{} {}", a.len(), b.len());
        let (n, asked) = nodes(bounded(false));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 0, Some(WHOLE.1), &mut |_, _| {}).expect("read whole");
        assert_eq!(got.logs.len(), all);
        for node in ["a", "b"] {
            assert!(asked_of(&asked, node).iter().all(|r| *r == WHOLE), "有一家答了整段,谁也不切:{node} {:?}", asked_of(&asked, node));
        }
        let three = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["w","a","b"]}]}"#).unwrap();
        for (form, says) in [("限流", Err(node_says(-32005, "rate limit exceeded"))), ("连不上", Err(Trouble::Transport(Broke::Short)))] {
            let says: Result<W, Trouble> = says;
            let rule: Arc<Rule> = Arc::new(move |node: &str, method: &str, f: u64, t: u64, _| match (method, node) {
                (LOGS_METHOD, "w") => says.clone(),
                (LOGS_METHOD, _) if t - f + 1 > CAP => Err(node_says(-32012, "exceed maximum block range: 30000")),
                (LOGS_METHOD, _) => logs_in(f, t),
                _ => Ok(w("\"0x20000\"")),
            });
            let (n, asked) = nodes(rule);
            let got = logs(&n, &three, 1, &filter(), SUBJECT, 0, Some(WHOLE.1), &mut |_, _| {}).unwrap_or_else(|e| panic!("{form}:另两家切段读成:{e:?}"));
            assert!(read_in_order(&got), "{form}:每条一次、按序");
            assert!(covers(&asked_of(&asked, "a")) || covers(&asked_of(&asked, "b")), "{form}:有一家切段读完");
            assert!(asked_of(&asked, "w").iter().all(|r| *r == WHOLE), "{form}:限流、断线那一家不切段:{:?}", asked_of(&asked, "w"));
        }
    }

    #[test]
    fn every_node_giving_way_by_the_cap_is_named_so_with_its_last_words_never_as_a_broken_line() {
        zero_waits();
        const SAID: &str = "exceed maximum block range: 100";
        let rule: Arc<Rule> = Arc::new(|_, method: &str, f: u64, t: u64, _| match method {
            LOGS_METHOD if t - f + 1 > 100 => Err(node_says(-32012, SAID)),
            LOGS_METHOD => logs_in(f, t),
            _ => Ok(w("\"0x20000\"")),
        });
        let _action = crate::action::open(None);
        crate::action::ask_at_most(3);
        let (n, asked) = nodes(rule);
        match logs(&n, &eps(), 1, &filter(), SUBJECT, 0, Some(99_999), &mut |_, _| {}) {
            Err(LogsError::Unread { reading: Reading::Unavailable { errors }, .. }) => {
                assert_eq!(errors.len(), 2, "each node named: {errors:?}");
                for e in &errors {
                    assert!(matches!(e.why, crate::errors::Why::OverAsks { cap: 3, .. }), "gave way by the cap: {e:?}");
                    let face = e.face();
                    assert_eq!(face.get(crate::errors::K_KIND).and_then(Value::as_str), Some(crate::errors::KIND_OVER_ASKS));
                    let words = face.get(crate::errors::K_WORDS).and_then(Value::as_str).unwrap_or_default();
                    assert!(words.contains("OVER_ASKS 3") && words.contains(SAID), "the cap and the node's last words: {words}");
                }
            }
            other => panic!("no node read it within the cap: {other:?}"),
        }
        for node in ["a", "b"] {
            assert!(asked_of(&asked, node).len() <= 3, "{node} asked within the cap: {:?}", asked_of(&asked, node));
        }
    }

    #[test]
    fn a_range_several_nodes_were_asked_is_told_once() {
        zero_waits();
        let (n, asked) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        let mut told = Vec::new();
        logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(100), &mut |a, b| told.push((a, b))).expect("read");
        assert_eq!(asked_of(&asked, "a").len() + asked_of(&asked, "b").len(), 2, "each node asked it once");
        assert_eq!(told, vec![(1, Some(100))], "told once");
    }

    #[test]
    fn no_block_before_the_start_block_is_asked() {
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"],"startBlock":5}]}"#).unwrap();
        let (n, _) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        let mut asked = Vec::new();
        let got = logs(&n, &eps, 1, &filter(), SUBJECT, 0, Some(9), &mut |a, b| asked.push((a, b))).unwrap();
        assert_eq!((got.logs.len(), asked), (2, vec![(5, Some(9))]), "从 0 块起的范围从起点块问");
        let mut none = Vec::new();
        assert_eq!(logs(&n, &eps, 1, &filter(), SUBJECT, 0, Some(4), &mut |a, b| none.push((a, b))).unwrap().logs.len(), 0);
        assert!(none.is_empty(), "整段在起点块之前即一问不发");
    }

    #[test]
    fn every_node_runs_the_whole_range_on_its_own_and_the_whole_answers_are_compared() {
        zero_waits();
        let (n, asked) = nodes(Arc::new(|ep, _, f, t, _| {
            let all: Vec<String> = (f..=t).filter(|b| b % 30 == 0).map(|b| {
                let extra = if ep == "b" { r#","blockTimestamp":"0x1""# } else { "" };
                format!(r#"{{"address":"0xab","blockNumber":"{}"{extra}}}"#, quantity(b))
            }).collect();
            Ok(w(&format!("[{}]", all.join(","))))
        }));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(100), &mut |_, _| {}).unwrap();
        assert_eq!((got.logs.len(), got.sourcing), (3, SOURCING_AGREED), "一家多出的成员不算不同");
        assert_eq!(asked_of(&asked, "a"), vec![(1, 100)], "一家整窗问成");
        assert_eq!(asked_of(&asked, "b"), vec![(1, 100)], "另一家也整窗问成");
        let (n, asked) = nodes(Arc::new(|ep, _, f, t, _| if ep == "b" && t - f + 1 > 50 { Err(node_says(-32000, "maximum block range: 50")) } else { logs_in(f, t) }));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(100), &mut |_, _| {}).unwrap();
        assert_eq!(got.sourcing, SOURCING_SINGLE, "拒整段的一家站开,余者为单源");
        assert!(asked_of(&asked, "b").len() <= 2 && asked_of(&asked, "b").iter().all(|r| *r == (1, 100)), "另一家答了整段,拒的那一家不切段: {:?}", asked_of(&asked, "b"));
        let (n, _) = nodes(Arc::new(|ep, _, f, t, _| if ep == "b" { Ok(w("[]")) } else { logs_in(f, t) }));
        match logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(10), &mut |_, _| {}) {
            Err(LogsError::Unread { reading, .. }) => assert_eq!(reading.who().len(), 2),
            other => panic!("{other:?}"),
        }
        let (n, _) = nodes(Arc::new(|ep, _, f, t, _| if ep == "b" { Err(node_says(-32601, "the method does not exist")) } else { logs_in(f, t) }));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(1), &mut |_, _| {}).unwrap();
        assert_eq!(got.sourcing, SOURCING_SINGLE);
    }

    #[test]
    fn a_node_reading_no_logs_beside_one_that_does_is_named_and_the_single_source_is_the_logs_alone_unless_it_broke() {
        zero_waits();
        let (n, _) = nodes(Arc::new(|ep, _, f, t, _| if ep == "b" { Err(node_says(-32000, "logs not served")) } else { logs_in(f, t) }));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!((got.sourcing, got.logs_only), (SOURCING_SINGLE, true), "one node read the logs, the other refused them: single only by the logs; victim: an auditor whose facts both nodes still answer");
        assert!(got.unread.iter().any(|e| e.endpoint.ends_with('b')), "the refusing node is named: {:?}", got.unread);
        let (n, _) = nodes(Arc::new(|ep, _, f, t, _| if ep == "b" { Err(Trouble::Transport(Broke::Closed { node: ep.to_string() })) } else { logs_in(f, t) }));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!((got.sourcing, got.logs_only), (SOURCING_SINGLE, false), "a node cut off is single source as before");
    }

    #[test]
    fn readings_that_agree_still_name_the_node_known_to_have_given_none() {
        zero_waits();
        let three = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b","c"]}]}"#).unwrap();
        let (n, _) = nodes(Arc::new(|ep, _, f, t, _| {
            if ep == "c" {
                return Err(node_says(-32000, "logs not served"));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            logs_in(f, t)
        }));
        let got = logs(&n, &three, 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!(got.sourcing, SOURCING_AGREED);
        assert!(got.unread.iter().any(|e| e.endpoint.ends_with('c') && e.said().1.contains("logs not served")), "two nodes agree, the one that refused is named with its words; victim: one checking a node table with a broken node in it: {:?}", got.unread);
    }

    struct IndexNode {
        chain: &'static str,
        asked: Arc<Mutex<Vec<(u64, u64)>>>,
    }

    impl Endpoint for IndexNode {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            match method {
                consensus::CHAIN_ID_METHOD => Ok(w(self.chain)),
                consensus::HEAD_METHOD => Ok(w("\"0x64\"")),
                LOGS_METHOD => {
                    let (f, t) = range_of(params);
                    self.asked.lock().unwrap().push((f, t));
                    sealed_logs_in(f, t)
                }
                _ => Err(node_says(-32601, "not served")),
            }
        }
        fn name(&self) -> String {
            "http://index.test/logs".into()
        }
        fn place(&self) -> String {
            self.name()
        }
    }

    fn with_index(chain: &'static str) -> (crate::action::Opened, Arc<Mutex<Vec<(u64, u64)>>>) {
        let opened = crate::action::open(None);
        let asked: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = asked.clone();
        let open: crate::action::OpenNode = Arc::new(move |_| Some(Box::new(IndexNode { chain, asked: seen.clone() }) as Box<dyn Endpoint + Send>));
        crate::action::read_logs_at(crate::action::LogIndexes { nodes: vec![(1, "http://index.test/logs".into())], seeded: Vec::new(), open });
        (opened, asked)
    }

    #[test]
    fn the_log_index_node_serves_the_logs_through_the_one_gate_and_one_that_misses_is_named() {
        zero_waits();
        let (opened, index) = with_index("\"0x1\"");
        let (n, asked) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!(index.lock().unwrap().clone(), vec![(1, 30)], "the log index node is asked the whole range once");
        assert!(asked_of(&asked, "a").is_empty() && asked_of(&asked, "b").is_empty(), "no public node is asked for logs");
        assert_eq!((got.logs.len(), got.sourcing, got.logs_only), (10, SOURCING_SINGLE, true), "logs from the one index node: single by the logs alone; victim: one reading a company's events, told they came from one source");
        drop(opened);
        let (opened, _) = with_index("\"0x2\"");
        let (n, asked) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!((got.sourcing, got.logs.len()), (SOURCING_AGREED, 10), "an index node of another chain leaves the public nodes to read as today");
        assert!(!asked_of(&asked, "a").is_empty());
        assert!(got.unread.iter().any(|e| e.said().1.contains(crate::scan::LOG_INDEX)), "the index node not used is named LOG_INDEX; victim: one who set a wrong log index node and never learns it is not used: {:?}", got.unread);
        drop(opened);
    }

    #[test]
    fn the_log_index_word_is_said_only_for_a_read_the_index_served_with_a_head_not_single() {
        zero_waits();
        let head_of = |single: bool| -> Arc<Rule> {
            Arc::new(move |ep, m, f, t, _| match m {
                consensus::HEAD_METHOD if single && ep == "b" => Err(Trouble::Transport(Broke::Closed { node: ep.to_string() })),
                consensus::HEAD_METHOD => Ok(w("\"0x1e\"")),
                _ => logs_in(f, t),
            })
        };
        let said = |index: bool, to: Option<u64>, single: bool| {
            let opened = index.then(|| with_index("\"0x1\"").0);
            let (n, _) = nodes(head_of(single));
            let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, to, &mut |_, _| {}).unwrap();
            drop(opened);
            got.said()
        };
        let rows = [
            (true, Some(30), false, SOURCING_INDEXED),
            (true, None, false, SOURCING_INDEXED),
            (true, None, true, SOURCING_SINGLE),
            (false, Some(30), false, SOURCING_AGREED),
            (false, None, false, SOURCING_AGREED),
            (false, None, true, SOURCING_SINGLE),
        ];
        for (index, to, single, want) in rows {
            assert_eq!(said(index, to, single), want, "index {index} · to {to:?} · head single {single}; victim: an auditor told the logs came from an index node while only one node answered the head");
        }
        let opened = crate::action::open(None);
        let open: crate::action::OpenNode = Arc::new(|_| Some(Box::new(IndexNode { chain: "\"0x2\"", asked: Arc::default() }) as Box<dyn Endpoint + Send>));
        crate::action::read_logs_at(crate::action::LogIndexes { nodes: vec![(1, "http://index.test/logs".into())], seeded: Vec::new(), open });
        let (n, _) = nodes(head_of(false));
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!(got.said(), SOURCING_AGREED, "an index node that missed this read leaves the word to the nodes that answered");
        drop(opened);
    }

    #[test]
    fn an_open_range_is_closed_at_the_least_head() {
        let (n, asked) = nodes(Arc::new(|ep, m, f, t, _| if m == consensus::HEAD_METHOD { Ok(w(if ep == "a" { "\"0xc\"" } else { "\"0xb\"" })) } else { logs_in(f, t) }));
        let mut told = Vec::new();
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 7, None, &mut |a, b| told.push((a, b))).unwrap();
        assert_eq!(got.logs.len(), 1, "7 至 11 块里只第 9 块有一条");
        assert_eq!(told, vec![(7, Some(11))], "收口在两家链头里小的那个");
        assert_eq!(asked_of(&asked, "a"), vec![(7, 11)]);
    }

    #[test]
    fn a_node_of_another_chain_is_left_out_by_name() {
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":2,"endpoints":["a","b"]}]}"#).unwrap();
        let (n, asked) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        match logs(&n, &eps, 2, &filter(), SUBJECT, 1, Some(9), &mut |_, _| {}) {
            Err(LogsError::Unread { reading: Reading::Unavailable { errors }, .. }) => {
                assert!(errors.iter().all(|e| e.trouble().and_then(consensus::wrong_chain_of) == Some((2, 1))), "{errors:?}");
            }
            other => panic!("{other:?}"),
        }
        assert!(asked.lock().unwrap().is_empty(), "别链的节点不问日志");
    }

    #[test]
    fn a_filter_narrowed_by_no_address_is_refused_before_anything_is_asked() {
        let bare = vec![(TOPICS.to_string(), Value::Arr(vec![topic("aa")]))];
        assert_eq!(logs(&nodes(Arc::new(|_, _, _, _, _| panic!("一问也不发"))).0, &eps(), 1, &bare, Subject::Named(Wide::WholeCase), 0, Some(9), &mut |_, _| panic!("一问也不发")), Err(LogsError::Unnarrowed));
        let null_topic = vec![(TOPICS.to_string(), Value::Arr(vec![Value::Str("0xaa".into()), Value::Null]))];
        assert!(!narrowed(&null_topic), "topics[1] 为 null 即任意,不算收窄");
        let empty = vec![(ADDRESS.to_string(), Value::Arr(vec![]))];
        assert!(!narrowed(&empty), "空的地址表不算收窄");
        assert!(narrowed(&[(ADDRESS.to_string(), Value::Str("0xab".into()))]));
        assert!(narrowed(&[(TOPICS.to_string(), Value::Arr(vec![Value::Str("0xaa".into()), Value::Arr(vec![Value::Str("0x01".into())])]))]));
    }

    #[test]
    fn an_empty_subject_list_asks_nothing_and_a_missing_subject_is_refused() {
        let with = |t1: Value| vec![(ADDRESS.to_string(), addr()), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), t1]))];
        let got = logs(&nodes(Arc::new(|_, _, _, _, _| panic!("一问也不发"))).0, &eps(), 1, &with(Value::Arr(vec![])), SUBJECT, 0, Some(9), &mut |_, _| panic!("空名单一问不发")).unwrap();
        assert_eq!(got, Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new(), logs_only: false, indexed: false });
        assert_eq!(logs(&nodes(Arc::new(|_, _, _, _, _| panic!("一问也不发"))).0, &eps(), 1, &with(Value::Null), SUBJECT, 0, Some(9), &mut |_, _| panic!("未点名主体不问")), Err(LogsError::Unnamed));
        assert_eq!(logs(&nodes(Arc::new(|_, _, _, _, _| panic!("一问也不发"))).0, &eps(), 1, &with(topic("bb")), Subject::At(2), 0, Some(9), &mut |_, _| panic!()), Err(LogsError::Unnamed));
    }

    #[test]
    fn a_filter_member_that_is_no_question_is_refused_unasked() {
        let none = || nodes(Arc::new(|_, _, _, _, _| panic!("一问也不发"))).0;
        let short = vec![(ADDRESS.to_string(), Value::Str("0xab".into())), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        assert_eq!(logs(&none(), &eps(), 1, &short, SUBJECT, 0, Some(9), &mut |_, _| panic!()), Err(LogsError::Unwritten), "不足二十字节的地址");
        let other = vec![(ADDRESS.to_string(), addr()), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")])), ("blockHash".to_string(), topic("cc"))];
        assert_eq!(logs(&none(), &eps(), 1, &other, SUBJECT, 0, Some(9), &mut |_, _| panic!()), Err(LogsError::Unwritten), "问里不该有的成员");
        let short_topic = vec![(ADDRESS.to_string(), addr()), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), Value::Str("0xbb".into())]))];
        assert_eq!(filter_of(&short_topic), None, "不足三十二字节的 topic");
        let one_bad = vec![(ADDRESS.to_string(), Value::Arr(vec![addr(), Value::Str("0xab".into())])), (TOPICS.to_string(), Value::Arr(vec![topic("aa")]))];
        assert_eq!(filter_of(&one_bad), None, "地址表里夹一枚坏址");
        let f = filter_of(&[(ADDRESS.to_string(), Value::Arr(vec![addr()])), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), Value::Null, Value::Arr(vec![topic("bb"), topic("cc")])]))]).expect("reads");
        assert_eq!(f, LogFilter { addresses: vec![[0xab; 20]], topics: vec![Topic::One([0xaa; 32]), Topic::Any, Topic::AnyOf(vec![[0xbb; 32], [0xcc; 32]])] });
    }

    #[test]
    fn a_recording_answers_its_question_in_any_spelling() {
        let one = || galeed::json::read_open(format!(r#"{{"address":"0x{}","blockNumber":"0x1"}}"#, "ab".repeat(20)).as_bytes()).unwrap();
        let answer = |params: &str| {
            let n = Nodes::answering("spelling", &[("a", vec![(LOGS_METHOD, galeed::json::read_open(params.as_bytes()).unwrap(), Ok(Value::Arr(vec![one()])))])]);
            let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a"]}]}"#).unwrap();
            (n, eps)
        };
        let (aa, bb) = ("ab".repeat(20), "bb".repeat(32));
        let t0 = "aa".repeat(32);
        for written in [
            format!(r#"[{{"address":"0x{aa}","fromBlock":"0x1","toBlock":"0x2","topics":["0x{t0}","0x{bb}"]}}]"#),
            format!(r#"[{{"address":["0x{aa}"],"fromBlock":"0x1","toBlock":"0x2","topics":["0x{t0}","0x{bb}"]}}]"#),
            format!(r#"[{{"address":"0x{}","fromBlock":"0x1","toBlock":"0x2","topics":["0x{}","0x{bb}"]}}]"#, aa.to_uppercase(), t0.to_uppercase()),
        ] {
            let (n, eps) = answer(&written);
            let got = logs(&n, &eps, 1, &filter(), SUBJECT, 1, Some(2), &mut |_, _| {});
            assert_eq!(got.map(|g| g.logs), Ok(vec![one()]), "{written}");
        }
        let bare = vec![(TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        let (n, eps) = answer(&format!(r#"[{{"fromBlock":"0x1","toBlock":"0x2","topics":["0x{t0}","0x{bb}"]}}]"#));
        assert_eq!(logs(&n, &eps, 1, &bare, SUBJECT, 1, Some(2), &mut |_, _| {}).map(|g| g.logs), Ok(vec![one()]));
    }

    #[test]
    fn one_event_is_asked_of_one_contract_and_names_nobody() {
        let ask = |f: Vec<(&str, Value)>| named(&f.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Vec<_>>(), Subject::Named(Wide::OneEvent));
        let (a, t) = (Value::Str(format!("0x{}", "5f".repeat(20))), topic("aa"));
        assert_eq!(ask(vec![(ADDRESS, a.clone()), (TOPICS, Value::Arr(vec![t.clone()]))]), Ok(true));
        for bad in [vec![(TOPICS, Value::Arr(vec![t.clone()]))], vec![(ADDRESS, a.clone()), (TOPICS, Value::Arr(vec![]))], vec![(ADDRESS, a.clone())], vec![(ADDRESS, Value::Arr(vec![a.clone(), a.clone()])), (TOPICS, Value::Arr(vec![t.clone()]))], vec![(ADDRESS, a), (TOPICS, Value::Arr(vec![Value::Arr(vec![t.clone(), t])]))]] {
            assert_eq!(ask(bad), Err(LogsError::Unnamed), "a whole chain's logs are never asked for under this name");
        }
    }

    #[test]
    fn a_question_asked_for_no_subject_is_written_only_where_the_table_names_it() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut hits: Vec<String> = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    if name != "target" && !name.starts_with('.') {
                        stack.push(p);
                    }
                } else if name.ends_with(".rs") && !p.ends_with("galeed-chain/src/logs.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    let named: Vec<&str> = ["Wide::WholeCase", "Wide::OwnProposal", "Wide::OneEvent"].into_iter().filter(|w| text.contains(w)).collect();
                    if !named.is_empty() || text.contains("Subject::Named(") {
                        hits.push(format!("{}:{}", p.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/"), named.join("+")));
                    }
                }
            }
        }
        hits.sort();
        assert_eq!(hits, vec!["app/src/publish.rs:Wide::WholeCase".to_string(), "galeed-anchor/src/company.rs:Wide::OwnProposal".to_string(), "galeed-cli/src/v4/payout.rs:Wide::OneEvent".to_string(), "galeed-venue/src/read.rs:Wide::WholeCase".to_string()], "不点名主体的问只在具名的四处");
    }

    struct StartingIndex {
        start: u64,
        asked: Arc<Mutex<Vec<(u64, u64)>>>,
    }

    impl Endpoint for StartingIndex {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            match method {
                consensus::CHAIN_ID_METHOD => Ok(w("\"0x238d\"")),
                consensus::HEAD_METHOD => Ok(w("\"0x2000\"")),
                LOGS_METHOD => {
                    let (f, t) = range_of(params);
                    let by_event = params.as_arr().and_then(|a| a.first()).is_some_and(|q| q.get(ADDRESS).is_none());
                    if by_event && f < self.start {
                        return Err(node_says(-32005, "logs outside the galeed-logs index are served at most 200000 blocks per request"));
                    }
                    self.asked.lock().unwrap().push((f, t));
                    sealed_logs_in(f, t)
                }
                _ => Err(node_says(-32601, "not served")),
            }
        }
        fn name(&self) -> String {
            "http://index.test/c9101".into()
        }
        fn place(&self) -> String {
            self.name()
        }
    }

    #[test]
    fn every_read_starts_at_its_contracts_first_block_on_the_chain_and_never_at_block_zero() {
        zero_waits();
        const C: u64 = 9_101;
        let registry = format!("0x{}", "ab".repeat(20));
        let book = format!("0x{}", "cd".repeat(20));
        crate::nodes::build_starts(C, 0x1000);
        crate::nodes::build_floor(C, &registry, 0x1000);
        crate::nodes::build_floor(C, &book, 0x0c00);
        let opened = crate::action::open(None);
        let asked: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = asked.clone();
        let open: crate::action::OpenNode = Arc::new(move |_| Some(Box::new(StartingIndex { start: 0x0800, asked: seen.clone() }) as Box<dyn Endpoint + Send>));
        crate::action::read_logs_at(crate::action::LogIndexes { nodes: vec![(C, "http://index.test/c9101".into())], seeded: Vec::new(), open });
        let n = Nodes::new(|name| {
            struct Public(String);
            impl Endpoint for Public {
                fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
                    let params = &crate::form::own(params.clone());
                    match method {
                        consensus::CHAIN_ID_METHOD => Ok(w("\"0x238d\"")),
                        consensus::HEAD_METHOD => Ok(w("\"0x2000\"")),
                        crate::chaintime::RECEIPT_METHOD => receipt_of(params),
                        _ => {
                            let (f, t) = range_of(params);
                            sealed_logs_in(f, t)
                        }
                    }
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.0.clone()
                }
            }
            (format!("c9101#{name}"), Ok(Box::new(Public(name.to_string())) as Box<dyn Endpoint + Send>))
        });
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":9101,"endpoints":["a","b"]}]}"#).unwrap();
        let by_event = vec![(TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        let got = logs(&n, &eps, C, &by_event, SUBJECT, 0, Some(0x1100), &mut |_, _| {}).expect("victim: one with a log index node on mainnet whose read by event alone was refused whole");
        assert!(got.indexed, "the index node served it");
        let at_book = vec![(ADDRESS.to_string(), Value::Str(book.clone())), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        logs(&n, &eps, C, &at_book, SUBJECT, 0, Some(0x1100), &mut |_, _| {}).unwrap();
        let at_registry = vec![(ADDRESS.to_string(), Value::Str(registry.clone())), (TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        logs(&n, &eps, C, &at_registry, SUBJECT, 0, Some(0x1100), &mut |_, _| {}).unwrap();
        let froms: Vec<u64> = asked.lock().unwrap().iter().map(|(f, _)| *f).collect();
        assert_eq!(froms, vec![0x1000, 0x0c00, 0x1000], "by event from the chain's start, the book from its own first block (victim: a key retired in the book before the registry was deployed, still taken as current), never block 0");
        assert_eq!(read_floor(&eps, C, &[[0xcd; 20], [0xab; 20]]), 0x0c00);
        assert_eq!(read_floor(&eps, C, &[[0xcd; 20], [0x11; 20]]), 0x1000, "a contract not in the table reads from the chain's start");
        drop(opened);
    }

    #[test]
    fn reads_after_the_first_in_one_action_whose_index_missed_each_time_are_not_said_index_served() {
        zero_waits();
        let (opened, _) = with_index("\"0x2\"");
        let (n, _) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        for (f, t) in [(1, 30), (31, 60), (61, 90)] {
            let got = logs(&n, &eps(), 1, &filter(), SUBJECT, f, Some(t), &mut |_, _| {}).unwrap();
            assert!(!got.indexed && got.said() != SOURCING_INDEXED, "victim: a judge told {f}..{t} came from a log index node that missed every read: {:?}", (got.indexed, got.said()));
        }
        drop(opened);
    }

    #[test]
    fn nodes_that_fail_the_chain_check_after_two_said_right_are_named_unread_while_an_index_serves() {
        zero_waits();
        let opened = crate::action::open(None);
        let index_asked: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let seen = index_asked.clone();
        let open: crate::action::OpenNode = Arc::new(move |_| {
            std::thread::sleep(std::time::Duration::from_millis(600));
            Some(Box::new(IndexNode { chain: "\"0x1\"", asked: seen.clone() }) as Box<dyn Endpoint + Send>)
        });
        crate::action::read_logs_at(crate::action::LogIndexes { nodes: vec![(1, "http://index.test/logs".into())], seeded: Vec::new(), open });
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::SeqCst);
        let n = Nodes::new(move |name| {
            struct Node(String);
            impl Endpoint for Node {
                fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
                    let params = &crate::form::own(params.clone());
                    let bad = self.0.starts_with("bad");
                    match method {
                        consensus::CHAIN_ID_METHOD if bad => {
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            Err(Trouble::Transport(Broke::Closed { node: self.0.clone() }))
                        }
                        consensus::CHAIN_ID_METHOD => {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            Ok(w("\"0x1\""))
                        }
                        LOGS_METHOD => {
                            let (f, t) = range_of(params);
                            logs_in(f, t)
                        }
                        crate::chaintime::RECEIPT_METHOD => receipt_of(params),
                        _ => Ok(w("\"0x40\"")),
                    }
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.0.clone()
                }
            }
            (format!("t161-{run}#{name}"), Ok(Box::new(Node(name.to_string())) as Box<dyn Endpoint + Send>))
        });
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["good-a","good-b","bad-c","bad-d"]}]}"#).unwrap();
        let got = logs(&n, &eps, 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!(index_asked.lock().unwrap().clone(), vec![(1, 30)], "the index node served the logs");
        let named: Vec<String> = got.unread.iter().map(|e| e.endpoint.clone()).collect();
        assert!(named.contains(&"bad-c".to_string()) && named.contains(&"bad-d".to_string()), "victim: one auditing with two broken nodes and a log index, told every node answered: {named:?}");
        assert!(!named.contains(&"good-a".to_string()) && !named.contains(&"good-b".to_string()), "{named:?}");
        drop(opened);
    }

    fn vouching(lacking: &'static [&'static str], every: u64) -> (Nodes, Arc<Mutex<Vec<String>>>) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::SeqCst);
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = asked.clone();
        let n = Nodes::new(move |name| {
            struct Node(String, bool, u64, Arc<Mutex<Vec<String>>>);
            impl Endpoint for Node {
                fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
                    let params = &crate::form::own(params.clone());
                    match method {
                        consensus::CHAIN_ID_METHOD => Ok(w("\"0x1\"")),
                        LOGS_METHOD => {
                            self.3.lock().unwrap().push(self.0.clone());
                            let (f, t) = range_of(params);
                            let held: Vec<String> = (f..=t).filter(|b| b % self.2 == 0).map(sealed_log_at).collect();
                            Ok(w(&format!("[{}]", held.join(","))))
                        }
                        crate::chaintime::RECEIPT_METHOD if self.1 => {
                            if self.0.contains("late") {
                                std::thread::sleep(std::time::Duration::from_millis(300));
                            }
                            Ok(w("null"))
                        }
                        crate::chaintime::RECEIPT_METHOD => {
                            let b = params.as_arr().and_then(|p| p.first()).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                            if b % self.2 == 0 { receipt_of(params) } else { Ok(w("null")) }
                        }
                        "eth_getBlockByNumber" => {
                            let b = params.as_arr().and_then(|p| p.first()).and_then(Value::as_str).and_then(crate::chaintime::hex_quantity).unwrap_or(0);
                            let lists = b % self.2 == 0 && (!self.1 || self.0.contains("prunes"));
                            Ok(w(&format!(r#"{{"hash":"0x{b:064x}","number":"{}","transactions":[{}]}}"#, quantity(b), if lists { format!("\"0x{b:064x}\"") } else { String::new() })))
                        }
                        _ => Ok(w("\"0x40\"")),
                    }
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.0.clone()
                }
            }
            (format!("v{run}#{name}"), Ok(Box::new(Node(name.to_string(), lacking.contains(&name), every, seen.clone())) as Box<dyn Endpoint + Send>))
        });
        (n, asked)
    }

    #[test]
    fn one_node_that_keeps_no_receipt_does_not_send_the_whole_range_back_to_the_nodes() {
        zero_waits();
        for run in 0..6 {
            let (opened, index) = with_index("\"0x1\"");
            let (n, asked) = vouching(&["b-prunes"], 3);
            let three = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b-prunes","c"]}]}"#).unwrap();
            let first = logs(&n, &three, 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
            let one = asked.lock().unwrap().clone();
            let again = logs(&n, &three, 1, &filter(), SUBJECT, 31, Some(60), &mut |_, _| {}).unwrap();
            assert_eq!(first.logs.len(), 10, "run {run}: read through the index");
            assert!(one.is_empty() && asked.lock().unwrap().is_empty(), "run {run}; victim: a judge whose key change makes the window read again, the public nodes asked the whole range for one that keeps no old receipt: {one:?} then {:?}", asked.lock().unwrap());
            assert!(first.unread.iter().all(|e| !e.said().1.contains(crate::scan::LOG_INDEX)), "run {run}: the index is not doubted: {:?}", first.unread.iter().map(|e| e.said().1).collect::<Vec<_>>());
            assert_eq!(index.lock().unwrap().clone(), vec![(1, 30), (31, 60)], "run {run}: the next range is the index's too");
            assert_eq!(again.logs.len(), 10);
            drop(opened);
        }
    }

    #[test]
    fn a_receipt_answered_before_its_block_is_sealed_does_not_send_the_range_back_to_the_nodes() {
        zero_waits();
        for sealed_first in [true, false] {
            let (opened, index) = with_index("\"0x1\"");
            let logs_asked: Arc<Mutex<Vec<(String, u64, u64)>>> = Arc::default();
            let l2 = logs_asked.clone();
            let n = Nodes::new(move |name| {
                struct Node(String, usize, bool, Arc<Mutex<Vec<(String, u64, u64)>>>);
                impl Endpoint for Node {
                    fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
                        let params = &crate::form::own(params.clone());
                        match method {
                            consensus::CHAIN_ID_METHOD => Ok(w("\"0x1\"")),
                            LOGS_METHOD => {
                                let (f, t) = range_of(params);
                                self.3.lock().unwrap().push((self.0.clone(), f, t));
                                sealed_logs_in(f, t)
                            }
                            crate::chaintime::RECEIPT_METHOD => {
                                self.1 += 1;
                                let b = params.as_arr().and_then(|p| p.first()).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                                let sealed = self.2 || b != 27 || self.1 > 1;
                                let hash = if sealed { format!("0x{b:064x}") } else { format!("0x{}", "fe".repeat(32)) };
                                let log = sealed_log_at(b).replacen(&format!("\"blockHash\":\"0x{b:064x}\""), &format!("\"blockHash\":\"{hash}\""), 1);
                                Ok(w(&format!(r#"{{"blockHash":"{}","blockNumber":"{}","logs":[{log}],"status":"0x1","transactionHash":"0x{b:064x}"}}"#, hash, quantity(b))))
                            }
                            _ => Ok(w("\"0x40\"")),
                        }
                    }
                    fn name(&self) -> String { self.0.clone() }
                    fn place(&self) -> String { format!("pre-{}-{}", self.0, self.2) }
                }
                (format!("pre-{name}-{sealed_first}"), Ok(crate::endpoints::remembering(&format!("pre-{name}-{sealed_first}"), Box::new(Node(name.to_string(), 0, sealed_first, l2.clone())))))
            });
            let q = Value::Arr(vec![Value::Str(format!("0x{:064x}", 27))]);
            let just_sent: Vec<String> = eps().of(1).iter().map(|u| crate::rpc::Endpoint::call(&mut n.node(u), crate::chaintime::RECEIPT_METHOD, &crate::form::core(&q)).map(|x| crate::wire::write(&x).chars().take(90).collect()).unwrap_or_default()).collect();
            let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
            assert_eq!(index.lock().unwrap().clone(), vec![(1, 30)]);
            assert_eq!(got.logs.len(), 10, "{just_sent:?}");
            assert!(logs_asked.lock().unwrap().is_empty(), "sealed first {sealed_first}; victim: one who just sent on OP and whose next reading asks the public nodes the whole range: {:?}", logs_asked.lock().unwrap());
            assert!(got.unread.is_empty(), "{:?}", got.unread.iter().map(|e| e.said().1).collect::<Vec<_>>());
            drop(opened);
        }
    }

    fn not_held(got: &Got) -> Vec<String> {
        got.unread.iter().map(|e| e.said().1).filter(|w| w.contains(crate::scan::LOG_INDEX) && (w.contains("NO_RECEIPT") || w.contains("LOG_NOT_IN_RECEIPT"))).collect()
    }

    #[test]
    fn a_read_by_event_alone_whose_window_passes_the_index_head_waits_for_the_index_and_asks_no_node() {
        zero_waits();
        let (opened, index) = with_index("\"0x1\"");
        let (n, asked) = nodes(Arc::new(|_, _, f, t, _| logs_in(f, t)));
        let by_event = vec![(TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
        let e = logs(&n, &eps(), 1, &by_event, SUBJECT, 1, Some(200), &mut |_, _| {}).err().expect("the index never reached the window's end: unread");
        assert_eq!(index.lock().unwrap().first().copied(), Some((1, 100)), "the index gave the part up to its head");
        assert!(asked_of(&asked, "a").is_empty() && asked_of(&asked, "b").is_empty(), "no node is asked the tail; victim: an auditor whose events past the index head come from public nodes that never answer a question with no address");
        assert!(matches!(e, LogsError::Unread { .. }) && format!("{e:?}").contains("BEHIND"), "unread, the index named behind: {e:?}");
        drop(opened);
    }

    #[test]
    fn a_node_that_stands_aside_from_one_read_of_logs_is_still_asked_everything_else_that_round() {
        zero_waits();
        for (aside, by_event) in [("b-late", true), ("b-late-prunes", true), ("b-late-prunes", false)] {
            let (opened, _) = with_index("\"0x1\"");
            let (n, _) = vouching(&["b-late", "b-late-prunes"], 3);
            let two = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":["a","{aside}"]}}]}}"#).as_bytes()).unwrap();
            let _round = crate::phase::open();
            let asks = if by_event { vec![(TOPICS.to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))] } else { filter() };
            let got = logs(&n, &two, 1, &asks, SUBJECT, 1, Some(30), &mut |_, _| {}).expect("one node vouched");
            assert!(got.unread.iter().any(|e| e.endpoint == aside), "named in this read: {:?}", got.unread);
            assert!(crate::phase::passed_over(&n.place(aside)).is_none(), "{aside}: never asked for logs, or without one old receipt, is no fault of the node; victim: a judge whose evidence kit is not kept because the node that has the rest is asked nothing more that round");
            drop(opened);
        }
    }

    #[test]
    fn a_read_whose_index_logs_both_nodes_hold_stays_served_by_the_index() {
        zero_waits();
        let (opened, index) = with_index("\"0x1\"");
        let (n, asked) = vouching(&[], 3);
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert_eq!(index.lock().unwrap().clone(), vec![(1, 30)]);
        assert!(asked.lock().unwrap().is_empty(), "no node reads the logs itself");
        assert_eq!((got.logs.len(), got.indexed, got.said()), (10, true, SOURCING_INDEXED), "victim: one reading logs both nodes vouched for, told they came from a public read");
        assert!(not_held(&got).is_empty(), "{:?}", got.unread);
        drop(opened);
    }

    #[test]
    fn a_read_whose_index_logs_one_node_does_not_hold_is_read_by_that_node_itself_and_the_index_is_named() {
        zero_waits();
        let (opened, _) = with_index("\"0x1\"");
        let (n, asked) = vouching(&["b"], 3);
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        assert!(asked.lock().unwrap().iter().any(|e| e == "b"), "the node that does not hold them reads the logs itself");
        assert_eq!(got.logs.len(), 10, "the same logs from the node that vouched and the node that read itself");
        assert_eq!(got.indexed, got.said() == SOURCING_INDEXED, "the word follows the piece's by_index alone");
        assert!([SOURCING_AGREED, SOURCING_INDEXED].contains(&got.said()), "two nodes alike: agreed, or from the log index when the first answer was the vouched index's: {}", got.said());
        let named = not_held(&got);
        assert!(named.len() == 1 && named[0].contains(" NO_RECEIPT 0x"), "victim: one never told the log index gave a log a node does not hold: {:?}", got.unread);
        drop(opened);
    }

    #[test]
    fn a_read_whose_index_logs_neither_node_holds_is_read_by_both_themselves_and_those_logs_do_not_count() {
        zero_waits();
        let (opened, _) = with_index("\"0x1\"");
        let (n, asked) = vouching(&[], 6);
        let got = logs(&n, &eps(), 1, &filter(), SUBJECT, 1, Some(30), &mut |_, _| {}).unwrap();
        let read: Vec<String> = asked.lock().unwrap().clone();
        assert!(read.iter().any(|e| e == "a") && read.iter().any(|e| e == "b"), "both read the logs themselves: {read:?}");
        assert_eq!((got.logs.len(), got.indexed, got.said()), (5, false, SOURCING_AGREED), "the five logs the index gave that neither node holds are not in the answer; two nodes reading alike: agreed; victim: one auditing on a log index that made up logs");
        assert!(!not_held(&got).is_empty(), "the log index is named: {:?}", got.unread);
        drop(opened);
    }
}

#[cfg(test)]
mod t179_tests {
    use super::*;
    use crate::rpc::{Ask, Batched};
    use crate::wire;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Copy, PartialEq)]
    enum B {
        Alike,
        Down,
        Differ,
        Narrow,
    }

    fn w(s: &str) -> W {
        wire::parse(s.as_bytes()).unwrap()
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    fn filter(i: usize) -> Vec<(String, Value)> {
        let t = |s: String| Value::Str(format!("0x{}", s.repeat(32)));
        vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (TOPICS.to_string(), Value::Arr(vec![t("aa".into()), t(format!("{:02x}", i + 1))]))]
    }

    fn range_of(params: &Value) -> (u64, u64) {
        let at = |k: &str| params.as_arr().and_then(|a| a.first()).and_then(|f| f.get(k)).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        (at(FROM_BLOCK), at(TO_BLOCK))
    }

    struct Node {
        name: String,
        place: String,
        b: B,
        replaced: Arc<std::sync::atomic::AtomicBool>,
        posts: Arc<AtomicUsize>,
    }

    impl Node {
        fn answer(&self, method: &str, params: &Value) -> Result<W, Trouble> {
            let b = self.name == "b";
            match method {
                consensus::CHAIN_ID_METHOD => Ok(w("\"0x1\"")),
                LOGS_METHOD => {
                    let (f, t) = range_of(params);
                    if b && self.b == B::Down {
                        return Err(Trouble::Node(r#"{"code":-32603,"message":"internal error"}"#.into()));
                    }
                    if b && self.b == B::Narrow && t - f + 1 > 200 {
                        return Err(Trouble::Node(r#"{"code":-32012,"message":"getLogs request exceeded max allowed range of 200"}"#.into()));
                    }
                    let mut all: Vec<String> = (f..=t).filter(|x| x % 3 == 0).map(|x| format!(r#"{{"address":"0xab","blockHash":"0x{x:064x}","blockNumber":"{}"}}"#, quantity(x))).collect();
                    if b && self.b == B::Differ {
                        all.push(format!(r#"{{"address":"0xab","blockHash":"0x{t:064x}","blockNumber":"{}"}}"#, quantity(t)));
                    }
                    Ok(w(&format!("[{}]", all.join(","))))
                }
                "eth_getBlockByNumber" => {
                    let n = params.as_arr().and_then(|a| a.first()).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                    let hash = if self.replaced.load(Ordering::SeqCst) { format!("0x{:064x}", n + 1) } else { format!("0x{n:064x}") };
                    Ok(w(&format!(r#"{{"hash":"{hash}","number":"{}"}}"#, quantity(n))))
                }
                _ => Ok(w("\"0x2710\"")),
            }
        }
    }

    impl Endpoint for Node {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            if counted(method) {
                self.posts.fetch_add(1, Ordering::SeqCst);
            }
            self.answer(method, params)
        }
        fn call_batch(&mut self, asks: &[Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            if asks.iter().any(|(m, _)| counted(m)) {
                self.posts.fetch_add(1, Ordering::SeqCst);
            }
            Some(Ok(asks.iter().map(|(m, p)| Some(self.answer(m, &crate::form::own(p.clone())))).collect()))
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.place.clone()
        }
    }

    #[derive(Default)]
    struct MemKeep(Mutex<std::collections::BTreeMap<String, Vec<u8>>>);
    impl crate::settled::Keep for MemKeep {
        fn load(&self, part: &str) -> Option<Vec<u8>> {
            self.0.lock().unwrap().get(part).cloned()
        }
        fn save(&self, part: &str, plain: &[u8]) -> Result<(), crate::settled::Unkept> {
            self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
            Ok(())
        }
    }

    fn counted(method: &str) -> bool {
        method == LOGS_METHOD || method == "eth_getBlockByNumber"
    }

    fn run(k: usize, b: B, kept: bool, replaced: bool, ahead: bool) -> (Vec<String>, usize, usize) {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::SeqCst);
        let keep: Arc<MemKeep> = Arc::new(MemKeep::default());
        let flip = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (pa, pb) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (fl, a2, b2) = (flip.clone(), pa.clone(), pb.clone());
        let n = Nodes::new(move |name| {
            let place = format!("t163-{run}-{name}");
            let posts = if name == "a" { a2.clone() } else { b2.clone() };
            let node = Box::new(Node { name: name.to_string(), place: place.clone(), b, replaced: fl.clone(), posts }) as Box<dyn Endpoint + Send>;
            (place.clone(), Ok(crate::endpoints::remembering(&place, node)))
        });
        let filters: Vec<Vec<(String, Value)>> = (0..k).map(filter).collect();
        let read_all = || filters.iter().map(|f| format!("{:?}", logs(&n, &eps(), 1, f, Subject::At(1), 0, Some(10_000), &mut |_, _| {}).map(|g| (g.logs, g.sourcing)))).collect::<Vec<_>>();
        if kept {
            let _a = crate::action::open(Some(keep.clone()));
            let _ = read_all();
        }
        flip.store(replaced, Ordering::SeqCst);
        let (a0, b0) = (pa.load(Ordering::SeqCst), pb.load(Ordering::SeqCst));
        let _a = crate::action::open(Some(keep.clone()));
        if ahead {
            let reads: Vec<Ahead> = filters.iter().map(|f| Ahead { filter: f, subject: Subject::At(1), from: 0, to: Some(10_000) }).collect();
            logs_ahead(&n, &eps(), 1, &reads);
        }
        let got = read_all();
        (got, pa.load(Ordering::SeqCst) - a0, pb.load(Ordering::SeqCst) - b0)
    }

    #[test]
    fn several_log_reads_asked_ahead_read_alike_in_a_post_a_batch() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (with, a, b) = run(5, B::Alike, false, false, true);
        let (without, _, _) = run(5, B::Alike, false, false, false);
        assert_eq!(with, without, "成组前后读数逐字相同");
        assert_eq!((a, b), (1, 1), "五问一批,各读不再上网");
        let (with, a, b) = run(5, B::Alike, true, false, true);
        assert_eq!(with, run(5, B::Alike, true, false, false).0);
        assert_eq!((a, b), (1, 1), "核末块与尾段同批");
        let (with, a, b) = run(25, B::Alike, false, false, true);
        assert_eq!(with, run(25, B::Alike, false, false, false).0);
        assert_eq!((a, b), (2, 2), "每家帖数 = ⌈问数/20⌉");
        for (shape, kept, replaced) in [(B::Down, false, false), (B::Differ, false, false), (B::Narrow, true, false), (B::Alike, true, true)] {
            let (with, _, _) = run(5, shape, kept, replaced, true);
            let (without, _, _) = run(5, shape, kept, replaced, false);
            assert_eq!(with, without, "一家不答、两家不同、限宽只问尾巴、核末块对不上:读数不变");
        }
    }
}
