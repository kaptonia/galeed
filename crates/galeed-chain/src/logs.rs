use crate::consensus::{self, Reading, SOURCING_AGREED, SOURCING_SINGLE};
use crate::rpc::{Broke, Endpoint, Trouble};
use crate::scan::{Asked, LogFilter, Shape, Topic};
use crate::endpoints::{Endpoints, Nodes};
use crate::errors::ChainError;
use crate::wire::{Body, W};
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
}

pub const WIDE: [Wide; 2] = [Wide::WholeCase, Wide::OwnProposal];

impl Wide {
    pub fn name(self) -> &'static str {
        match self {
            Wide::WholeCase => "whole-case",
            Wide::OwnProposal => "own-proposal",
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
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new() });
    }
    if !narrowed(filter) {
        return Err(LogsError::Unnarrowed);
    }
    let filter = &filter_of(filter).ok_or(LogsError::Unwritten)?;
    if filter.addresses.iter().any(|a| crate::nodes::undeployed(chain_id, &galeed::hexform::encode(a))) {
        return Err(LogsError::Undeployed { chain_id });
    }
    let from = from_start(eps, chain_id, from);
    if to.is_some_and(|t| from > t) {
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new() });
    }
    let (to, head_single) = match to {
        Some(t) => (t, false),
        None => open_end(nodes, eps, chain_id)?,
    };
    if from > to {
        return Ok(Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new() });
    }
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: vec![ChainError::no_endpoint(chain_id)] } });
    }
    let (asked_through, kept_out) = serving_fronts(nodes, urls, chain_id);
    if asked_through.is_empty() {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: kept_out.into_iter().map(|(n, t)| ChainError::of(&n, crate::judge::Missing::Trouble(t))).collect() } });
    }
    let told = Told::record();
    let fronts: Vec<Box<dyn Endpoint + Send>> = asked_through.into_iter().map(|(name, ep)| Box::new(Told { ep, name, said: told.clone() }) as Box<dyn Endpoint + Send>).collect();
    let got = crate::scan::logs_agreed(fronts, chain_id, filter, from, to);
    told.tell(urls, on_ask);
    let named = |place: &str| urls.iter().find(|u| nodes.place(u) == place).cloned().unwrap_or_else(|| place.to_string());
    let mut gave_way: Vec<ChainError> = Vec::new();
    let refused: Vec<(String, Trouble)> = got
        .refused
        .into_iter()
        .filter_map(|(place, r)| match r.over_asks() {
            Some(cap) => {
                gave_way.push(ChainError::over_asks(&named(&place), cap, r.detail()));
                None
            }
            None => Some((named(&place), trouble_of(r))),
        })
        .collect();
    if got.answered > 0 {
        for (n, t) in &refused {
            nodes.heard(n, LOGS_METHOD, &Err(t.clone()));
        }
    }
    let unread = |refused: Vec<(String, Trouble)>, kept_out: Vec<(String, Trouble)>| -> Vec<ChainError> { refused.into_iter().chain(kept_out).map(|(n, t)| ChainError::of(&n, crate::judge::Missing::Trouble(t))).chain(gave_way.iter().cloned()).collect() };
    let logs_of = |logs: Vec<W>| logs.iter().map(|l| crate::wire::to_core(l).ok_or(())).collect::<Result<Vec<Value>, ()>>();
    let unshaped = || LogsError::Unread { from, to, reading: Reading::Unavailable { errors: Vec::new() } };
    if got.answered == 0 {
        return Err(LogsError::Unread { from, to, reading: Reading::Unavailable { errors: unread(refused, kept_out) } });
    }
    if got.agreed {
        let logs = logs_of(got.logs).map_err(|_| unshaped())?;
        return Ok(Got { logs, sourcing: if head_single { SOURCING_SINGLE } else { SOURCING_AGREED }, unread: Vec::new() });
    }
    if got.answered == 1 {
        let logs = logs_of(got.logs).map_err(|_| unshaped())?;
        return Ok(Got { logs, sourcing: SOURCING_SINGLE, unread: unread(refused, kept_out) });
    }
    let answered: Vec<(String, Vec<Value>)> = told.answers(urls).into_iter().filter(|(n, _)| !refused.iter().any(|(r, _)| r == n) && !kept_out.iter().any(|(k, _)| k == n) && !gave_way.iter().any(|g| g.endpoint == *n)).collect();
    let behind: Vec<String> = answered.iter().filter(|(n, l)| crate::rest::of_lane(n).is_some() && answered.iter().any(|(m, o)| m != n && crate::endpoints::only_behind(l, o, block_number))).map(|(n, _)| n.clone()).collect();
    let rest: Vec<&(String, Vec<Value>)> = answered.iter().filter(|(n, _)| !behind.contains(n)).collect();
    if !behind.is_empty() && rest.len() == 1 {
        let mut more = unread(refused, kept_out);
        more.extend(behind.iter().map(|n| ChainError::of(n, crate::judge::Missing::Trouble(Trouble::Transport(Broke::LogsBehind { node: galeed_net::sayable(n) })))));
        return Ok(Got { logs: rest[0].1.clone(), sourcing: SOURCING_SINGLE, unread: more });
    }
    Err(LogsError::Unread { from, to, reading: Reading::Disagreed { answers: answered.into_iter().map(|(n, _)| (n, None)).collect() } })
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
struct Heard(std::sync::Arc<std::sync::Mutex<Vec<(String, (u64, u64), Option<Vec<Value>>)>>>);

impl Told {
    fn record() -> Heard {
        Heard::default()
    }
}

impl Heard {
    fn note(&self, name: &str, range: (u64, u64), logs: Option<Vec<Value>>) {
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

    fn answers(&self, urls: &[String]) -> Vec<(String, Vec<Value>)> {
        let heard = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        urls.iter()
            .filter_map(|u| {
                let mine: Vec<&Vec<Value>> = heard.iter().filter(|(n, _, _)| n == u).filter_map(|(_, _, l)| l.as_ref()).collect();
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
    fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
        let got = self.ep.call(method, params);
        self.heard(method, params, got)
    }
    fn call_within(&mut self, method: &str, params: &Value, within: std::time::Duration) -> Result<W, Trouble> {
        let got = self.ep.call_within(method, params, within);
        self.heard(method, params, got)
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        Some(Box::new(Told { ep: self.ep.another()?, name: self.name.clone(), said: self.said.clone() }))
    }
}

impl Told {
    fn heard(&self, method: &str, params: &Value, got: Result<W, Trouble>) -> Result<W, Trouble> {
        if method != LOGS_METHOD {
            return got;
        }
        let at = |k: &str| params.as_arr().and_then(|a| a.first()).and_then(|f| f.get(k)).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok());
        let got = declined_as_none(got);
        if let (Some(f), Some(t)) = (at(FROM_BLOCK), at(TO_BLOCK)) {
            let logs = got.as_ref().ok().and_then(crate::wire::to_core).and_then(|v| match v {
                Value::Arr(a) => Some(a),
                _ => None,
            });
            self.said.note(&self.name, (f, t), logs);
        }
        got
    }
}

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
        let from = from_start(eps, chain_id, r.from);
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

fn from_start(eps: &Endpoints, chain_id: u64, from: u64) -> u64 {
    from.max(eps.start(chain_id))
}


pub fn named(filter: &[(String, Value)], subject: Subject) -> Result<bool, LogsError> {
    let Subject::At(position) = subject else { return Ok(true) };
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
                fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
                    if method == consensus::CHAIN_ID_METHOD {
                        return Ok(w("\"0x1\""));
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

    fn logs_in(f: u64, t: u64) -> Result<W, Trouble> {
        let all: Vec<String> = (f..=t).filter(|b| b % 3 == 0).map(|b| format!(r#"{{"address":"0xab","blockNumber":"{}"}}"#, quantity(b))).collect();
        Ok(w(&format!("[{}]", all.join(","))))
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
        assert_eq!(got, Got { logs: Vec::new(), sourcing: SOURCING_AGREED, unread: Vec::new() });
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
                    let named: Vec<&str> = ["Wide::WholeCase", "Wide::OwnProposal"].into_iter().filter(|w| text.contains(w)).collect();
                    if !named.is_empty() || text.contains("Subject::Named(") {
                        hits.push(format!("{}:{}", p.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/"), named.join("+")));
                    }
                }
            }
        }
        hits.sort();
        assert_eq!(hits, vec!["app/src/publish.rs:Wide::WholeCase".to_string(), "galeed-anchor/src/company.rs:Wide::OwnProposal".to_string()], "不点名主体的问只在具名的两处");
    }
}

#[cfg(test)]
mod t82_tests {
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
        fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
            if counted(method) {
                self.posts.fetch_add(1, Ordering::SeqCst);
            }
            self.answer(method, params)
        }
        fn call_batch(&mut self, asks: &[Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            if asks.iter().any(|(m, _)| counted(m)) {
                self.posts.fetch_add(1, Ordering::SeqCst);
            }
            Some(Ok(asks.iter().map(|(m, p)| Some(self.answer(m, p))).collect()))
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
            let place = format!("t66-{run}-{name}");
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
