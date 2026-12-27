use crate::rpc::{Broke, Endpoint, Trouble};
use crate::tx;
use galeed::hexform;
use crate::wire::W;
use galeed::json::Value;

pub const OVER_ASKS: &str = "OVER_ASKS";

pub fn topic0() -> [u8; 32] {
    galeed::cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes())
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    ChainIdMismatch { declared: u64, served: String },
    NoEndpoint(u64),
    Unanswered { chain: u64, asked: Asked },
    TxNotItself(String),
    Malformed(Shape),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Asked {
    Declined { method: String, said: String, width: Option<(u64, u64)> },
    Broke { method: String, broke: Broke },
    NotServed(String),
    NotLogs,
    NoReceipt(String),
    Short,
    OverAsks { cap: u64, said: Option<String> },
    NoAddress,
}

impl Asked {
    pub fn evidence(&self) -> String {
        match self {
            Asked::Declined { method, said, .. } => format!("{method} {said}"),
            Asked::Broke { method, broke } => format!("{method} {}", broke.evidence()),
            Asked::NotServed(k) => format!("NOT_SERVED {k}"),
            Asked::NotLogs => "eth_getLogs NOT_LOGS".to_string(),
            Asked::NoReceipt(tx) => format!("eth_getTransactionReceipt NO_RECEIPT {tx}"),
            Asked::Short => "SHORT".to_string(),
            Asked::OverAsks { cap, said: None } => format!("eth_getLogs {OVER_ASKS} {cap}"),
            Asked::OverAsks { cap, said: Some(said) } => format!("eth_getLogs {OVER_ASKS} {cap} {said}"),
            Asked::NoAddress => "eth_getLogs NO_ADDRESS".to_string(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Shape {
    TxLacks { part: String, tx: String },
    NoTimestamp(u64),
    CodeNotBytes,
    Basis,
    Contradiction(String),
}

impl Shape {
    pub fn evidence(&self) -> String {
        match self {
            Shape::TxLacks { part, tx } => format!("TX_LACKS {part} {tx}"),
            Shape::NoTimestamp(n) => format!("eth_getBlockByNumber NO_TIMESTAMP {n}"),
            Shape::CodeNotBytes => "eth_getCode NOT_BYTES".to_string(),
            Shape::Basis => "BASIS_UNREAD".to_string(),
            Shape::Contradiction(k) => format!("CONTRADICTION {k}"),
        }
    }
}

impl Refusal {
    pub fn stands_aside(&self) -> bool {
        match self {
            Refusal::Unanswered { asked: Asked::Declined { said, .. }, .. } => crate::patience::stands_aside(&Trouble::Node(said.clone())),
            Refusal::Unanswered { asked: Asked::Broke { broke, .. }, .. } => crate::patience::stands_aside(&Trouble::Transport(broke.clone())),
            _ => false,
        }
    }

    pub fn logs_unread(&self) -> bool {
        match self {
            Refusal::Unanswered { asked: Asked::Declined { method, .. }, .. } => method == crate::rpc::GET_LOGS,
            Refusal::Unanswered { asked: Asked::Broke { method, .. }, .. } => method == crate::rpc::GET_LOGS && self.stands_aside(),
            Refusal::Unanswered { asked: Asked::OverAsks { .. }, .. } => true,
            _ => false,
        }
    }

    pub fn cut(&self) -> bool {
        matches!(self, Refusal::Unanswered { asked: Asked::Declined { width: Some(_), .. }, .. })
    }

    pub fn over_asks(&self) -> Option<u64> {
        match self {
            Refusal::Unanswered { asked: Asked::OverAsks { cap, .. }, .. } => Some(*cap),
            _ => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Refusal::ChainIdMismatch { .. } => "E_CHAIN_ID",
            Refusal::NoEndpoint(_) => "E_NO_ENDPOINT",
            Refusal::Unanswered { .. } => "E_UNANSWERED",
            Refusal::TxNotItself(_) => "E_TX_NOT_ITSELF",
            Refusal::Malformed(_) => "E_MALFORMED",
        }
    }

    pub fn chain(&self) -> Option<u64> {
        match self {
            Refusal::ChainIdMismatch { declared, .. } => Some(*declared),
            Refusal::NoEndpoint(c) | Refusal::Unanswered { chain: c, .. } => Some(*c),
            Refusal::TxNotItself(_) | Refusal::Malformed(_) => None,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Refusal::ChainIdMismatch { declared, served } => format!("chain {declared} eth_chainId {served}"),
            Refusal::NoEndpoint(c) => format!("chain {c}"),
            Refusal::Unanswered { chain, asked } => format!("chain {chain} {}", asked.evidence()),
            Refusal::TxNotItself(h) => format!("tx {h}"),
            Refusal::Malformed(w) => w.evidence(),
        }
    }
}

pub fn endpoint_serves(served: &W, declared: u64) -> bool {
    chain_served(served) == Some(declared)
}

pub fn chain_served(served: &W) -> Option<u64> {
    tx::hex_qty(served)
}

pub fn serves_another(served: Option<u64>, given: u64) -> Option<u64> {
    served.filter(|s| *s != given)
}

#[derive(Clone, Debug)]
pub struct Window {
    pub chain_id: u64,
    pub from_block: u64,
    pub to_block: u64,
    pub registries: Vec<[u8; 20]>,
    pub senders: Vec<[u8; 20]>,
}

pub fn hex_quantity(x: u64) -> String {
    format!("0x{x:x}")
}

fn hex20(a: &[u8; 20]) -> String {
    hexform::encode(a)
}

pub fn calldata_carries(calldata: &[u8], word: &[u8; 32]) -> bool {
    let mut base = 0usize;
    while base <= 4 {
        let mut off = base;
        while off + 32 <= calldata.len() {
            if &calldata[off..off + 32] == word {
                return true;
            }
            off += 32;
        }
        base += 4;
    }
    false
}

struct Chain<'a> {
    id: u64,
    ep: &'a mut dyn Endpoint,
}

impl<'a> Chain<'a> {
    fn ask(&mut self, method: &str, params: Vec<Value>) -> Result<W, Refusal> {
        crate::patience::ask(self.ep, method, &Value::Arr(params)).map_err(|t| self.refused(method, t))
    }

    fn refused(&self, method: &str, t: Trouble) -> Refusal {
        match t {
            Trouble::Node(e) => Refusal::Unanswered { chain: self.id, asked: Asked::Declined { method: method.to_string(), width: None, said: e } },
            Trouble::NotServed(k) => Refusal::Unanswered { chain: self.id, asked: Asked::NotServed(k) },
            Trouble::Transport(b) => Refusal::Unanswered { chain: self.id, asked: Asked::Broke { method: method.to_string(), broke: b } },
            Trouble::Contradiction(k) => Refusal::Malformed(Shape::Contradiction(k)),
        }
    }

    fn refused_log(&self, params: &Value, t: Trouble, cuttable: bool) -> Refusal {
        let width = (cuttable && matches!(&t, Trouble::Node(_)) && crate::patience::class_of(&t) == crate::patience::Class::Other).then(|| crate::patience::log_blocks("eth_getLogs", params)).flatten();
        if let (Some(_), Trouble::Node(words)) = (width, &t) {
            crate::action::heard(&self.ep.place(), words);
        }
        match self.refused("eth_getLogs", t) {
            Refusal::Unanswered { chain, asked: Asked::Declined { method, said, .. } } => Refusal::Unanswered { chain, asked: Asked::Declined { method, said, width } },
            other => other,
        }
    }
}

fn padded(a: &[u8; 20]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[12..].copy_from_slice(a);
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogFilter {
    pub addresses: Vec<[u8; 20]>,
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Topic {
    Any,
    One([u8; 32]),
    AnyOf(Vec<[u8; 32]>),
}

impl LogFilter {
    pub fn at(&self, from: u64, to: u64) -> Value {
        let topic = |t: &Topic| match t {
            Topic::Any => Value::Null,
            Topic::One(x) => Value::Str(hexform::encode(x)),
            Topic::AnyOf(xs) => Value::Arr(xs.iter().map(|x| Value::Str(hexform::encode(x))).collect()),
        };
        Value::Obj(vec![
            ("address".into(), Value::Arr(self.addresses.iter().map(|r| Value::Str(hex20(r))).collect())),
            ("fromBlock".into(), Value::Str(hex_quantity(from))),
            ("toBlock".into(), Value::Str(hex_quantity(to))),
            ("topics".into(), Value::Arr(self.topics.iter().map(topic).collect())),
        ])
    }
}

pub const SUBJECT_GROUP: usize = 32;

pub fn subject_groups(filter: &LogFilter) -> Vec<LogFilter> {
    let Some(at) = filter.topics.iter().position(|t| matches!(t, Topic::AnyOf(xs) if xs.len() > SUBJECT_GROUP)) else { return vec![filter.clone()] };
    let Topic::AnyOf(xs) = &filter.topics[at] else { return vec![filter.clone()] };
    let mut once: Vec<[u8; 32]> = Vec::new();
    for x in xs {
        if !once.contains(x) {
            once.push(*x);
        }
    }
    if once.len() <= SUBJECT_GROUP {
        return vec![filter.clone()];
    }
    once.chunks(SUBJECT_GROUP)
        .map(|g| {
            let mut f = filter.clone();
            f.topics[at] = Topic::AnyOf(g.to_vec());
            f
        })
        .collect()
}

fn merged(parts: Vec<Vec<W>>) -> Vec<W> {
    let mut all: Vec<W> = parts.into_iter().flatten().collect();
    let index = |l: &W| l.member("logIndex").and_then(crate::tx::hex_qty).unwrap_or(0);
    all.sort_by_key(|l| (crate::settled::block_of(l).unwrap_or(0), index(l)));
    all
}

pub fn lineage_filter(registries: &[[u8; 20]], senders: &[[u8; 20]]) -> LogFilter {
    LogFilter { addresses: registries.to_vec(), topics: vec![Topic::One(topic0()), Topic::AnyOf(senders.iter().map(padded).collect())] }
}

pub fn logs_over_window(ep: &mut dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64) -> Result<Vec<W>, Refusal> {
    crate::seam();
    let place = ep.place();
    let mut got = [paged(&mut Chain { id: chain, ep: &mut *ep }, filter, from, to, Over::Alone)];
    crate::action::cut_and_ask(&mut got, |_, _| vec![place.clone()], |_| false, |g| g.as_ref().err().is_some_and(Refusal::cut), |_, _| vec![paged(&mut Chain { id: chain, ep }, filter, from, to, Over::Alone)]);
    let [got] = got;
    got
}

pub fn logs_judged_over(ep: &mut dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: &str) -> Result<Vec<W>, Refusal> {
    crate::seam();
    paged(&mut Chain { id: chain, ep }, filter, from, to, Over::Judged { nodes })
}

pub fn log_asks(ep: &dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Vec<crate::rpc::Ask<'static>> {
    if to < from {
        return Vec::new();
    }
    let groups = subject_groups(filter);
    if groups.len() > 1 {
        return groups.iter().flat_map(|g| log_asks(ep, chain, g, from, to, nodes)).collect();
    }
    let place = ep.place();
    match reading_on(&place, chain, filter, from, nodes).and_then(|r| r.kept) {
        Some(e) => kept_asks(&place, chain, &e, filter, from, to, nodes),
        None => whole_ask(&place, chain, filter, from, to, nodes),
    }
}

pub fn logs_ahead<'e>(nodes: &mut [&mut (dyn Endpoint + Send + 'e)], chain: u64, reads: &[(&LogFilter, u64, u64)], nodes_list: Option<&str>) {
    crate::seam();
    if reads.len() < 2 || crate::action::current().is_none() {
        return;
    }
    let mut items: Vec<(String, Box<dyn Endpoint + Send>, Vec<crate::rpc::Ask<'static>>)> = Vec::new();
    let mut here: Vec<usize> = Vec::new();
    for (i, ep) in nodes.iter_mut().enumerate() {
        let asks = logs_ahead_asks(&**ep, chain, reads, nodes_list);
        match ep.another() {
            Some(other) => items.push((ep.place(), other, asks)),
            None => here.push(i),
        }
    }
    let done = crate::endpoints::until_enough(
        items,
        |(place, mut ep, asks)| {
            crate::ahead::ask_ahead(ep.as_mut(), &asks);
            place
        },
        String::new,
        |slots: &[Option<String>]| crate::endpoints::distinct_places(slots.iter().flatten().filter(|p| !p.is_empty()).map(String::as_str)) >= 2,
        |p: &String| !p.is_empty(),
    );
    if crate::endpoints::distinct_places(done.iter().flatten().filter(|p| !p.is_empty()).map(String::as_str)) >= 2 {
        return;
    }
    for i in here {
        let asks = logs_ahead_asks(&*nodes[i], chain, reads, nodes_list);
        crate::ahead::ask_ahead(&mut *nodes[i], &asks);
    }
}

fn logs_ahead_asks(ep: &dyn Endpoint, chain: u64, reads: &[(&LogFilter, u64, u64)], nodes: Option<&str>) -> Vec<crate::rpc::Ask<'static>> {
    let mut asks: Vec<crate::rpc::Ask<'static>> = Vec::new();
    for (filter, from, to) in reads {
        for a in log_asks(ep, chain, filter, *from, *to, nodes) {
            if !asks.contains(&a) {
                asks.push(a);
            }
        }
    }
    asks
}

fn logs_question(filter: &LogFilter, from: u64, to: u64) -> Value {
    Value::Arr(vec![filter.at(from, to)])
}

fn block_params(n: u64) -> Vec<Value> {
    vec![Value::Str(hex_quantity(n)), Value::Bool(false)]
}

fn table_of(place: &str, nodes: Option<&str>) -> String {
    nodes.map(str::to_string).unwrap_or_else(|| crate::settled::nodes_of([place]))
}

fn floor(chain: u64, filter: &LogFilter, from: u64) -> u64 {
    crate::deploy::logs_from(chain, &filter.addresses, from)
}


fn asks_nodes(place: &str, chain: u64, filter: &LogFilter, nodes: Option<&str>) -> bool {
    !filter.addresses.is_empty() || place.starts_with(crate::rest::PLACE_SCHEME) || crate::action::log_indexes_of(chain, &table_of(place, nodes)).is_empty()
}

fn whole_ask(place: &str, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Vec<crate::rpc::Ask<'static>> {
    if !asks_nodes(place, chain, filter, nodes) {
        return Vec::new();
    }
    let from = floor(chain, filter, from);
    if to < from {
        return Vec::new();
    }
    if crate::action::log_index_serves_for(chain, &table_of(place, nodes), &filter_key(filter), place) {
        return Vec::new();
    }
    if crate::patience::answered_width(place).is_some_and(|w| w < span_of(from, to)) {
        return Vec::new();
    }
    vec![("eth_getLogs", logs_question(filter, from, to))]
}

fn span_of(from: u64, to: u64) -> u64 {
    to.saturating_sub(from).saturating_add(1)
}

struct ReadingOn {
    key: crate::settled::Key,
    own: Option<crate::settled::Entry>,
    kept: Option<crate::settled::Entry>,
}

fn reading_on(place: &str, chain: u64, filter: &LogFilter, from: u64, nodes: Option<&str>) -> Option<ReadingOn> {
    use crate::settled::{self, Key};
    if !settled::keeps() {
        return None;
    }
    let list = match nodes {
        Some(n) => n.to_string(),
        None => settled::nodes_of([place]),
    };
    let key = Key { chain, nodes: settled::spell_nodes(&list), filter: filter_key(filter) };
    let own = settled::entry(&key).filter(|e| e.from <= from);
    let lent = if own.is_none() && nodes.is_none() { settled::lent(&key, from) } else { None };
    let kept = own.clone().or(lent);
    Some(ReadingOn { key, own, kept })
}

pub fn logs_agreed(nodes: Vec<Box<dyn Endpoint + Send>>, chain: u64, filter: &LogFilter, from: u64, to: u64) -> AgreedLogs {
    crate::seam();
    let places: Vec<String> = nodes.iter().map(|ep| ep.place()).collect();
    let list = crate::settled::nodes_of(places.iter().map(String::as_str));
    type Got = (Box<dyn Endpoint + Send>, Result<(Vec<W>, Vec<crate::settled::Settling>), Refusal>);
    let ask = |nodes: Vec<Box<dyn Endpoint + Send>>, places: Vec<String>| -> Vec<Option<Got>> {
        let (filter, list) = (filter.clone(), list.clone());
        crate::endpoints::until_enough(
            nodes,
            move |mut ep| {
                let mut out = Vec::new();
                let got = paged(&mut Chain { id: chain, ep: ep.as_mut() }, &filter, from, to, Over::Agreed { nodes: &list, out: &mut out }).map(|l| (l, out));
                Some((ep, got))
            },
            || None,
            move |slots: &[Option<Option<Got>>]| {
                let read: Vec<(&str, Vec<u8>)> = places.iter().zip(slots).filter_map(|(p, g)| match g {
                    Some(Some((_, Ok((logs, _))))) => Some((p.as_str(), logs_bytes(logs))),
                    _ => None,
                }).collect();
                crate::judge::two_places_alike(&read) || crate::action::read_while_cut(read.iter().map(|(p, _)| *p))
            },
            |g: &Option<Got>| crate::nodes::only_shown() && matches!(g, Some((_, Ok(_)))),
        )
        .into_iter()
        .map(Option::flatten)
        .collect()
    };
    let mut got: Vec<Option<Got>> = ask(nodes, places.clone());
    crate::action::cut_and_ask(
        &mut got,
        |i, _| vec![places[i].clone()],
        |g| matches!(g, Some((_, Ok(_)))),
        |g| matches!(g, Some((_, Err(r))) if r.cut()),
        |idx, got| {
            let again: Vec<Box<dyn Endpoint + Send>> = idx.iter().filter_map(|i| got[*i].take().map(|(ep, _)| ep)).collect();
            let again_places: Vec<String> = idx.iter().map(|i| places[*i].clone()).collect();
            ask(again, again_places)
        },
    );
    let mut read: Vec<(String, Vec<W>, Vec<crate::settled::Settling>)> = Vec::new();
    let mut refused: Vec<(String, Refusal)> = Vec::new();
    for (g, place) in got.into_iter().zip(places) {
        match g {
            Some((_, Ok((logs, out)))) => read.push((place, logs, out)),
            Some((_, Err(r))) => refused.push((place, r)),
            None => {}
        }
    }
    let bytes: Vec<(&str, Vec<u8>)> = read.iter().map(|(p, l, _)| (p.as_str(), logs_bytes(l))).collect();
    let alike = bytes.iter().find(|(_, b)| crate::endpoints::distinct_places(bytes.iter().filter(|(_, x)| x == b).map(|(p, _)| *p)) >= 2).map(|(_, b)| b.clone());
    if let Some(b) = alike {
        let kept: Vec<(String, Vec<W>, Vec<crate::settled::Settling>)> = read.into_iter().filter(|(_, l, _)| logs_bytes(l) == b).collect();
        let runs: Vec<Vec<crate::settled::Settling>> = kept.iter().map(|(_, _, o)| o.clone()).collect();
        crate::settled::settle(&runs, &[]);
        let answered = kept.len();
        let by_index = kept.iter().any(|(_, _, o)| o.iter().any(|s| s.indexed));
        return AgreedLogs { answered, agreed: true, logs: kept.into_iter().next().map(|(_, l, _)| l).unwrap_or_default(), refused: Vec::new(), by_index };
    }
    let alike = read.iter().all(|(_, l, _)| crate::settled::same_logs(l, &read[0].1));
    let agreed = crate::endpoints::distinct_places(read.iter().map(|(p, _, _)| p.as_str())) >= 2 && alike;
    if !read.is_empty() && alike {
        let runs: Vec<Vec<crate::settled::Settling>> = read.iter().map(|(_, _, o)| o.clone()).collect();
        crate::settled::settle(&runs, &[]);
    }
    let by_index = read.first().is_some_and(|(_, _, o)| o.iter().any(|s| s.indexed));
    AgreedLogs { answered: read.len(), agreed, logs: read.into_iter().next().map(|(_, l, _)| l).unwrap_or_default(), refused, by_index }
}

fn logs_bytes(logs: &[W]) -> Vec<u8> {
    logs.iter().flat_map(|l| crate::wire::write(&crate::wire::project(l, &crate::settled::LOG_FACTS)).into_bytes().into_iter().chain(std::iter::once(b'\n'))).collect()
}

#[derive(Debug)]
pub struct AgreedLogs {
    pub logs: Vec<W>,
    pub answered: usize,
    pub agreed: bool,
    pub refused: Vec<(String, Refusal)>,
    pub by_index: bool,
}

enum Over<'a> {
    Alone,
    Judged { nodes: &'a str },
    Agreed { nodes: &'a str, out: &'a mut Vec<crate::settled::Settling> },
}

impl Over<'_> {
    fn list(&self) -> Option<&str> {
        match self {
            Over::Alone => None,
            Over::Judged { nodes } | Over::Agreed { nodes, .. } => Some(nodes),
        }
    }
}

fn filter_key(filter: &LogFilter) -> String {
    let at = filter.at(0, 0);
    let kept = match at {
        Value::Obj(ms) => Value::Obj(ms.into_iter().filter(|(k, _)| k == "address" || k == "topics").collect()),
        other => other,
    };
    String::from_utf8(galeed::json::canon_bytes(&kept)).unwrap_or_default()
}

fn paged(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, over: Over) -> Result<Vec<W>, Refusal> {
    use crate::settled::{self, Entry};
    if to < from {
        return Ok(Vec::new());
    }
    let groups = subject_groups(filter);
    if groups.len() > 1 {
        let mut over = over;
        let mut parts = Vec::new();
        for g in &groups {
            let each = match &mut over {
                Over::Alone => Over::Alone,
                Over::Judged { nodes } => Over::Judged { nodes },
                Over::Agreed { nodes, out } => Over::Agreed { nodes, out: &mut **out },
            };
            parts.push(paged(chain, g, from, to, each)?);
        }
        return Ok(merged(parts));
    }
    let mut over = over;
    if let Some(read) = by_index(chain, filter, from, to, &mut over) {
        return read;
    }
    let place = chain.ep.place();
    let Some(ReadingOn { key, own, kept }) = reading_on(&place, chain.id, filter, from, over.list()) else {
        return asked(chain, filter, from, to, over.list());
    };
    if let Some(e) = &kept {
        let asks = kept_asks(&place, chain.id, e, filter, from, to, over.list());
        crate::ahead::ask_ahead(chain.ep, &asks);
    }
    let held = kept.and_then(|e| rechecked(chain, e));
    let in_range = |l: &W| settled::block_of(l).is_some_and(|b| (from..=to).contains(&b));
    let (mut logs, ask_from) = match &held {
        Some(e) => (e.logs.iter().filter(|l| in_range(l)).cloned().collect::<Vec<W>>(), from.max(e.settled.saturating_add(1))),
        None => (Vec::new(), from),
    };
    let fetched = if ask_from <= to { asked(chain, filter, ask_from, to, over.list())? } else { Vec::new() };
    logs.extend(fetched.iter().cloned());
    let settle_to = to.saturating_sub(settled::margin_of(chain.id));
    let (base_from, base_logs, base_settled) = match &held {
        Some(e) => (e.from, e.logs.clone(), Some(e.settled)),
        None => (from, Vec::new(), None),
    };
    let carried = base_settled.is_none_or(|s| ask_from == s.saturating_add(1) && settle_to > s);
    let proposed = if carried && settle_to >= base_from {
        let mut kept = base_logs;
        let mut readable = true;
        for l in &fetched {
            match settled::block_of(l) {
                Some(b) if b <= settle_to => kept.push(l.clone()),
                Some(_) => {}
                None => readable = false,
            }
        }
        readable.then_some(Entry { from: base_from, settled: settle_to, logs: kept, single_source: true, vouched: Vec::new() })
    } else {
        None
    };
    let base = held.as_ref().filter(|_| own.is_some()).map(|e| (e.from, e.settled));
    match over {
        Over::Alone => {
            if let Some(e) = proposed {
                settled::keep_on(&key, e, base);
            }
        }
        Over::Agreed { out, .. } => out.push(settled::Settling { key, entry: proposed, served_single: held.is_some_and(|e| e.single_source), base, indexed: false }),
        Over::Judged { .. } => {}
    }
    Ok(logs)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexMiss {
    pub chain: u64,
    pub node: String,
    pub method: &'static str,
    pub said: IndexSaid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexSaid {
    Trouble(Trouble),
    OtherChain(String),
    NotNumber,
    NotLogs,
    Unopened,
    NotHeld { at: String, lacks: Lacks },
    Behind { head: u64 },
}

pub const LOG_INDEX: &str = "LOG_INDEX";

impl IndexMiss {
    pub fn evidence(&self) -> String {
        let said = match &self.said {
            IndexSaid::Trouble(Trouble::Node(s)) => s.clone(),
            IndexSaid::Trouble(Trouble::Transport(b)) => b.evidence(),
            IndexSaid::Trouble(Trouble::NotServed(k)) => format!("NOT_SERVED {k}"),
            IndexSaid::Trouble(Trouble::Contradiction(k)) => format!("CONTRADICTION {k}"),
            IndexSaid::OtherChain(served) => format!("chain {} served {served}", self.chain),
            IndexSaid::NotNumber => "NOT_NUMBER".to_string(),
            IndexSaid::NotLogs => "NOT_LOGS".to_string(),
            IndexSaid::Unopened => "NOT_ADDRESS".to_string(),
            IndexSaid::NotHeld { at, lacks } => format!("{at} {}", lacks.evidence()),
            IndexSaid::Behind { head } => format!("BEHIND {head}"),
        };
        format!("{} {LOG_INDEX} {} {said}", galeed_net::sayable(&self.node), self.method)
    }
}

#[derive(Debug)]
pub struct FromIndex {
    pub logs: Vec<W>,
    pub through: u64,
}

pub fn index_place(url: &str) -> String {
    galeed_net::sayable(url)
}

fn from_index(chain: u64, filter: &LogFilter, from: u64, to: u64, table: &str, waits: bool) -> Option<std::sync::Arc<FromIndex>> {
    let from = floor(chain, filter, from);
    if to < from {
        return None;
    }
    let nodes = crate::action::log_indexes_of(chain, table);
    if nodes.is_empty() {
        return None;
    }
    let open = crate::action::log_index_opener()?;
    crate::action::indexed_once(chain, &filter_key(filter), from, || {
        let mut behind = false;
        for url in &nodes {
            match crate::rpc::on_index(|| index_read(&*open, url, chain, filter, from, to, Some(if waits { to } else { from }))) {
                Ok(r) => return Some(r),
                Err(Unindexed::Missed("eth_blockNumber", IndexSaid::Behind { .. })) if waits => behind = true,
                Err(Unindexed::Missed(method, said)) => crate::action::index_missed(IndexMiss { chain, node: url.clone(), method, said }),
            }
        }
        behind.then(|| FromIndex { logs: Vec::new(), through: from - 1 })
    })
}

enum Unindexed {
    Missed(&'static str, IndexSaid),
}

fn index_read(open: &dyn Fn(&str) -> Option<Box<dyn Endpoint + Send>>, url: &str, chain: u64, filter: &LogFilter, from: u64, to: u64, kept_from: Option<u64>) -> Result<FromIndex, Unindexed> {
    let mut ep = open(url).ok_or(Unindexed::Missed("", IndexSaid::Unopened))?;
    let said = |method: &'static str| move |t: Trouble| Unindexed::Missed(method, IndexSaid::Trouble(t));
    let none = Value::Arr(Vec::new());
    if !crate::action::answered(url, "eth_chainId", &none).is_some_and(|w| endpoint_serves(&w, chain)) {
        let served = ep.call("eth_chainId", &none).map_err(said("eth_chainId"))?;
        if !endpoint_serves(&served, chain) {
            return Err(Unindexed::Missed("eth_chainId", IndexSaid::OtherChain(crate::wire::write(&served))));
        }
        crate::action::note(url, "eth_chainId", &none, &served);
    }
    let kept = kept_from.and_then(|least| crate::action::answered(url, "eth_blockNumber", &none).and_then(|h| tx::hex_qty(&h)).filter(|h| *h >= least));
    let head = match kept {
        Some(h) => h,
        None => {
            let told = ep.call("eth_blockNumber", &none).map_err(said("eth_blockNumber"))?;
            let h = tx::hex_qty(&told).ok_or(Unindexed::Missed("eth_blockNumber", IndexSaid::NotNumber))?;
            crate::action::note(url, "eth_blockNumber", &none, &told);
            h
        }
    };
    if head < from {
        return Err(Unindexed::Missed("eth_blockNumber", IndexSaid::Behind { head }));
    }
    let end = to.min(head);
    let got = ep.call("eth_getLogs", &logs_question(filter, from, end)).map_err(said("eth_getLogs"))?;
    let logs = got.as_arr().ok_or(Unindexed::Missed("eth_getLogs", IndexSaid::NotLogs))?.to_vec();
    if logs.iter().any(|l| !crate::settled::block_of(l).is_some_and(|b| (from..=end).contains(&b))) {
        return Err(Unindexed::Missed("eth_getLogs", IndexSaid::NotLogs));
    }
    Ok(FromIndex { logs, through: end })
}

fn tail_of(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Result<Vec<W>, Refusal> {
    if asks_nodes(&chain.ep.place(), chain.id, filter, nodes) {
        return asked(chain, filter, from, to, nodes);
    }
    index_tail(chain, filter, from, to, &table_of(&chain.ep.place(), nodes))
}

pub const INDEX_TAIL_FLOOR_MS: u64 = 13_000;

pub const INDEX_TAIL_CEILING_MS: u64 = 60_000;

pub fn index_tail_pauses(chain: u64, behind: u64) -> Vec<std::time::Duration> {
    let budget = behind.saturating_mul(crate::deploy::block_ms(chain)).saturating_mul(2).clamp(INDEX_TAIL_FLOOR_MS, INDEX_TAIL_CEILING_MS);
    let mut out: Vec<std::time::Duration> = Vec::new();
    let mut spent = 0u64;
    let base = crate::judge::NOT_YET_PAUSES;
    let mut next = base.iter().copied().chain(std::iter::repeat(base[base.len() - 1]));
    while spent < budget {
        let Some(p) = next.next() else { break };
        spent = spent.saturating_add(p.as_millis() as u64);
        out.push(p);
    }
    out
}

fn index_tail(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, table: &str) -> Result<Vec<W>, Refusal> {
    let unanswered = |chain: u64| Refusal::Unanswered { chain, asked: Asked::NoAddress };
    let urls = crate::action::log_indexes_of(chain.id, table);
    let Some(open) = crate::action::log_index_opener() else { return Err(unanswered(chain.id)) };
    let (mut at, mut logs) = (from, Vec::new());
    let mut pauses: Option<std::vec::IntoIter<std::time::Duration>> = None;
    let mut late = false;
    loop {
        let mut behind: Option<(String, u64)> = None;
        let mut read = false;
        for url in &urls {
            match crate::rpc::on_index(|| index_read(&*open, url, chain.id, filter, at, to, None)) {
                Ok(mut r) => {
                    late = false;
                    match vouched_below(chain, &mut r.logs) {
                        Ok(None) => {}
                        Ok(Some(b)) => (r.through, late) = (b.saturating_sub(1), true),
                        Err(Unvouched::Behind(_)) => return Err(unanswered(chain.id)),
                        Err(Unvouched::Node(refused)) => return Err(refused),
                        Err(Unvouched::Index(lacks)) => {
                            doubted(chain, filter, table, lacks);
                            return Err(unanswered(chain.id));
                        }
                    }
                    logs.extend(r.logs.iter().cloned());
                    if r.through >= to {
                        return Ok(logs);
                    }
                    at = at.max(r.through + 1);
                    behind = Some((url.clone(), r.through));
                    read = true;
                    break;
                }
                Err(Unindexed::Missed("eth_blockNumber", IndexSaid::Behind { head })) => {
                    behind = Some((url.clone(), head));
                    read = true;
                    break;
                }
                Err(Unindexed::Missed(method, said)) => crate::action::index_missed(IndexMiss { chain: chain.id, node: url.clone(), method, said }),
            }
        }
        let Some((node, head)) = behind.filter(|_| read) else { return Err(unanswered(chain.id)) };
        match pauses.get_or_insert_with(|| index_tail_pauses(chain.id, to.saturating_sub(head)).into_iter()).next() {
            Some(p) => crate::action::after_a_beat(crate::patience::waited(p), || ()),
            None if late => return Err(unanswered(chain.id)),
            None => {
                crate::action::index_missed(IndexMiss { chain: chain.id, node, method: "eth_blockNumber", said: IndexSaid::Behind { head } });
                return Err(unanswered(chain.id));
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lacks {
    Receipt(String),
    Log(String),
    TxHash,
}

impl Lacks {
    pub fn evidence(&self) -> String {
        match self {
            Lacks::Receipt(tx) => format!("NO_RECEIPT {tx}"),
            Lacks::Log(tx) => format!("LOG_NOT_IN_RECEIPT {tx}"),
            Lacks::TxHash => "NO_TX_HASH".to_string(),
        }
    }
}

enum Unvouched {
    Behind(u64),
    Node(Refusal),
    Index(Lacks),
}

fn doubted(chain: &Chain, filter: &LogFilter, table: &str, lacks: Lacks) {
    crate::action::index_unvouched(chain.id, &filter_key(filter), &chain.ep.place());
    let node = crate::action::log_indexes_of(chain.id, table).into_iter().next().unwrap_or_default();
    let method = if lacks == Lacks::TxHash { crate::rpc::GET_LOGS } else { "eth_getTransactionReceipt" };
    crate::action::index_missed(IndexMiss { chain: chain.id, node, method, said: IndexSaid::NotHeld { at: galeed_net::sayable(&chain.ep.place()), lacks } });
}

fn vouched(chain: &mut Chain, logs: &[W]) -> Result<(), Unvouched> {
    let tx_of = |l: &W| l.member("transactionHash").and_then(h32);
    let mut txs: Vec<[u8; 32]> = Vec::new();
    for l in logs {
        let Some(t) = tx_of(l) else { return Err(Unvouched::Index(Lacks::TxHash)) };
        if !txs.contains(&t) {
            txs.push(t);
        }
    }
    if txs.is_empty() {
        return Ok(());
    }
    let asks: Vec<crate::rpc::Ask<'_>> = txs.iter().map(|t| ("eth_getTransactionReceipt", by_hash(t))).collect();
    crate::ahead::ask_ahead(chain.ep, &asks);
    for t in txs {
        let (tx, mine): (String, Vec<&W>) = (hexform::encode(&t), logs.iter().filter(|l| tx_of(l) == Some(t)).collect());
        let receipt = chain.ask("eth_getTransactionReceipt", vec![Value::Str(tx.clone())]).map_err(Unvouched::Node)?;
        if !receipt.is_null() && holds_all(&receipt, &mine) {
            continue;
        }
        let receipt = crate::action::anew(|| chain.ask("eth_getTransactionReceipt", vec![Value::Str(tx.clone())])).map_err(Unvouched::Node)?;
        if !receipt.is_null() && holds_all(&receipt, &mine) {
            continue;
        }
        let said = match receipt.is_null() {
            true => mine.first().and_then(|l| Some((crate::settled::block_of(l)?, l.member("blockHash").and_then(h32)?))),
            false => tx::qty_u64(&receipt, "blockNumber").zip(receipt.member("blockHash").and_then(h32)),
        };
        let Some((at, hash)) = said else { return Err(Unvouched::Node(Refusal::Unanswered { chain: chain.id, asked: Asked::NoReceipt(tx) })) };
        return Err(match (own_block(chain, at), receipt.is_null()) {
            (Own::NotYet, _) => Unvouched::Behind(mine.iter().filter_map(|l| crate::settled::block_of(l)).min().unwrap_or(at).min(at)),
            (Own::Block { hash: own, .. }, false) if own == hash => Unvouched::Index(Lacks::Log(tx)),
            (Own::Block { hash: own, txs: Some(all) }, true) if own == hash && !all.contains(&t) => Unvouched::Index(Lacks::Receipt(tx)),
            _ => Unvouched::Node(Refusal::Unanswered { chain: chain.id, asked: Asked::NoReceipt(tx) }),
        });
    }
    Ok(())
}

fn holds_all(receipt: &W, logs: &[&W]) -> bool {
    let fact = |l: &W| crate::wire::write(&crate::wire::project(l, &crate::settled::LOG_FACTS));
    let held: Vec<String> = receipt.member("logs").and_then(W::as_arr).map(|ls| ls.iter().map(fact).collect()).unwrap_or_default();
    logs.iter().all(|l| held.contains(&fact(l)))
}

enum Own {
    NotYet,
    Block { hash: [u8; 32], txs: Option<Vec<[u8; 32]>> },
    Unsaid,
}

fn own_block(chain: &mut Chain, at: u64) -> Own {
    let b = match crate::action::anew(|| chain.ask("eth_getBlockByNumber", block_params(at))) {
        Ok(b) if b.is_null() => return Own::NotYet,
        Err(Refusal::Unanswered { asked: Asked::Declined { said, .. }, .. }) if crate::said::block_not_there(&Trouble::Node(said.clone())) => return Own::NotYet,
        Ok(b) => b,
        Err(_) => return Own::Unsaid,
    };
    let Some(hash) = b.member("hash").and_then(h32) else { return Own::Unsaid };
    let txs = b.member("transactions").and_then(W::as_arr).and_then(|all| all.iter().map(|t| h32(t).or_else(|| t.member("hash").and_then(h32))).collect());
    Own::Block { hash, txs }
}

fn vouched_below(chain: &mut Chain, logs: &mut Vec<W>) -> Result<Option<u64>, Unvouched> {
    let mut below = None;
    loop {
        match vouched(chain, logs) {
            Ok(()) => return Ok(below),
            Err(Unvouched::Behind(b)) => {
                logs.retain(|l| crate::settled::block_of(l).is_some_and(|x| x < b));
                below = Some(b);
            }
            Err(e) => return Err(e),
        }
    }
}

fn index_key(chain: u64, filter: &LogFilter, table: &str) -> Option<crate::settled::Key> {
    let first = crate::action::log_indexes_of(chain, table).into_iter().next()?;
    Some(crate::settled::Key { chain, nodes: crate::settled::spell(&index_place(&first)), filter: filter_key(filter) })
}

fn by_index(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, over: &mut Over) -> Option<Result<Vec<W>, Refusal>> {
    use crate::settled::{self, block_of, Entry, Settling};
    let table = table_of(&chain.ep.place(), over.list());
    if crate::action::index_doubted(chain.id, &filter_key(filter), &chain.ep.place()) {
        return None;
    }
    let key = index_key(chain.id, filter, &table)?;
    let me = settled::spell(&chain.ep.place());
    let kept = if settled::keeps() { settled::entry(&key).filter(|e| e.from <= from).and_then(|e| rechecked(chain, e)) } else { None };
    let since = kept.as_ref().map_or(from, |e| from.max(e.settled.saturating_add(1)));
    let mut logs: Vec<W> = kept.iter().flat_map(|e| e.logs.iter()).filter(|l| block_of(l).is_some_and(|b| (from..=to).contains(&b))).cloned().collect();
    let (mut fresh, mut through) = if since <= to {
        let waits = !asks_nodes(&chain.ep.place(), chain.id, filter, over.list());
        let got = from_index(chain.id, filter, since, to, &table, waits)?;
        let through = got.through.min(to);
        (Some(got.logs.iter().filter(|l| block_of(l).is_some_and(|b| b <= through)).cloned().collect::<Vec<W>>()), through)
    } else {
        (None, to)
    };
    logs.extend(fresh.iter().flatten().cloned());
    let checked = kept.as_ref().and_then(|e| e.vouched_to(&me));
    let mut next = through.saturating_add(1);
    let mut unchecked: Vec<W> = kept.iter().flat_map(|e| e.logs.iter()).filter(|l| checked.is_none_or(|c| block_of(l).is_none_or(|b| b > c))).chain(fresh.iter().flatten()).cloned().collect();
    match vouched_below(chain, &mut unchecked) {
        Ok(None) => {}
        Ok(Some(b)) if kept.as_ref().is_none_or(|e| b > e.settled) => {
            (through, next) = (b.saturating_sub(1), b);
            for held in fresh.iter_mut().chain(std::iter::once(&mut logs)) {
                held.retain(|l| block_of(l).is_some_and(|x| x < b));
            }
        }
        Ok(Some(_)) | Err(Unvouched::Behind(_)) => return None,
        Err(Unvouched::Node(r)) => return Some(Err(r)),
        Err(Unvouched::Index(lacks)) => {
            doubted(chain, filter, &table, lacks);
            return None;
        }
    }
    if next <= to {
        match tail_of(chain, filter, next.max(from), to, over.list()) {
            Ok(tail) => logs.extend(tail),
            Err(r) => return Some(Err(r)),
        }
    }
    let settle_to = through.saturating_sub(settled::margin_of(chain.id));
    let base = kept.as_ref().map(|e| (e.from, e.settled));
    let entry = match (&fresh, settled::keeps()) {
        (Some(fresh), true) => {
            let (base_from, mut held) = kept.as_ref().map_or((from, Vec::new()), |e| (e.from, e.logs.clone()));
            let goes_on = kept.as_ref().is_none_or(|e| since == e.settled.saturating_add(1) && settle_to > e.settled);
            let mut readable = true;
            for l in fresh {
                match block_of(l) {
                    Some(b) if b <= settle_to => held.push(l.clone()),
                    Some(_) => {}
                    None => readable = false,
                }
            }
            (readable && goes_on && settle_to >= base_from).then_some(Entry { from: base_from, settled: settle_to, logs: held, single_source: true, vouched: Vec::new() })
        }
        _ => None,
    };
    let before = kept.as_ref().map(|e| e.vouched.clone()).unwrap_or_default();
    let entry = match entry {
        Some(e) => Some(Entry { vouched: before, ..e }.vouched_by(&me, settle_to)),
        None => kept.as_ref().filter(|e| settled::keeps() && checked.is_none_or(|c| c < e.settled)).map(|e| e.clone().vouched_by(&me, e.settled)),
    };
    match over {
        Over::Alone => {
            if let Some(e) = entry {
                settled::keep_on(&key, e, base);
            }
        }
        Over::Agreed { out, .. } => out.push(Settling { key, entry, served_single: kept.is_some(), base, indexed: true }),
        Over::Judged { .. } => {}
    }
    Some(Ok(logs))
}

fn kept_asks(place: &str, chain: u64, e: &crate::settled::Entry, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Vec<crate::rpc::Ask<'static>> {
    let mut asks = Vec::new();
    if let Some(last) = e.logs.iter().filter(|l| l.member("blockHash").and_then(W::as_str).is_some()).filter_map(crate::settled::block_of).max() {
        asks.push(("eth_getBlockByNumber", Value::Arr(block_params(last))));
    }
    let ask_from = from.max(e.settled.saturating_add(1));
    if ask_from <= to {
        asks.extend(whole_ask(place, chain, filter, ask_from, to, nodes));
    }
    asks
}

fn rechecked(chain: &mut Chain, e: crate::settled::Entry) -> Option<crate::settled::Entry> {
    let mut blocks: Vec<(u64, String)> = e.logs.iter().filter_map(|l| Some((crate::settled::block_of(l)?, l.member("blockHash")?.as_str()?.to_ascii_lowercase()))).collect();
    blocks.sort();
    blocks.dedup();
    let Some(last) = blocks.last().map(|(n, _)| *n) else { return Some(e) };
    for (n, hash) in blocks.iter().rev() {
        let said = chain.ask("eth_getBlockByNumber", block_params(*n)).ok()?;
        if said.member("hash").and_then(W::as_str).is_some_and(|h| h.eq_ignore_ascii_case(hash)) {
            if *n == last {
                return Some(e);
            }
            let logs = e.logs.iter().filter(|l| crate::settled::block_of(l).is_some_and(|b| b <= *n)).cloned().collect();
            return Some(crate::settled::Entry { settled: *n, logs, ..e });
        }
    }
    None
}

fn asked(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Result<Vec<W>, Refusal> {
    if !asks_nodes(&chain.ep.place(), chain.id, filter, nodes) {
        return Err(Refusal::Unanswered { chain: chain.id, asked: Asked::NoAddress });
    }
    let from = floor(chain.id, filter, from);
    if to < from {
        return Ok(Vec::new());
    }
    if let Some(lent) = borrowed(chain, filter, from, to, nodes) {
        return lent;
    }
    let place = chain.ep.place();
    let span = span_of(from, to);
    let known = crate::patience::answered_width(&place).filter(|w| *w < span);
    if known.is_none() && !crate::action::splits(&place) {
        return lent_on(&place, chain.id, filter, from, to, match crate::patience::ask_again_once(chain.ep, "eth_getLogs", &logs_question(filter, from, to)) {
            Ok(answered) => answered.as_arr().map(<[W]>::to_vec).ok_or(Refusal::Unanswered { chain: chain.id, asked: Asked::NotLogs }),
            Err(t) => Err(chain.refused_log(&logs_question(filter, from, to), t, true)),
        });
    }
    lent_on(&place, chain.id, filter, from, to, match known {
        Some(w) => pieces(chain, filter, from, to, w, 0),
        None => pieces(chain, filter, from, to, span.div_ceil(2), 1),
    })
}

fn lent_on(place: &str, chain: u64, filter: &LogFilter, from: u64, to: u64, got: Result<Vec<W>, Refusal>) -> Result<Vec<W>, Refusal> {
    if let (Ok(logs), false) = (&got, place.starts_with(crate::rest::PLACE_SCHEME)) {
        crate::action::lend_logs(chain, &filter_key(filter), from, to, logs);
    }
    got
}

fn borrowed(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Option<Result<Vec<W>, Refusal>> {
    let (through, logs) = crate::action::lent_logs(chain.id, &filter_key(filter), from)?;
    let through = through.min(to);
    let mut out: Vec<W> = logs.iter().filter(|l| crate::settled::block_of(l).is_some_and(|b| (from..=through).contains(&b))).cloned().collect();
    if through < to {
        match asked(chain, filter, through + 1, to, nodes) {
            Ok(tail) => out.extend(tail),
            Err(r) => return Some(Err(r)),
        }
    }
    Some(Ok(out))
}

fn pieces(chain: &mut Chain, filter: &LogFilter, from: u64, to: u64, width: u64, asked_before: u64) -> Result<Vec<W>, Refusal> {
    let id = chain.id;
    cut_logs(chain.ep, filter, from, to, width, asked_before).map_err(|c| match c {
        Cut::Over { cap, said } => Refusal::Unanswered { chain: id, asked: Asked::OverAsks { cap, said } },
        Cut::Short => Refusal::Unanswered { chain: id, asked: Asked::Short },
        Cut::NotLogs => Refusal::Unanswered { chain: id, asked: Asked::NotLogs },
        Cut::Refused(q, t) => chain.refused_log(&q, t, false),
    })
}

enum Cut {
    Over { cap: u64, said: Option<String> },
    Short,
    NotLogs,
    Refused(Value, Trouble),
}

fn cut_logs(ep: &mut dyn Endpoint, filter: &LogFilter, from: u64, to: u64, width: u64, asked_before: u64) -> Result<Vec<W>, Cut> {
    let place = ep.place();
    let cap = crate::action::asks_cap();
    let (mut width, mut used, mut at) = (width.max(1), asked_before, from);
    let mut said = crate::action::heard_from(&place);
    let mut out = Vec::new();
    while at <= to {
        if crate::endpoints::stopped() {
            return Err(Cut::Short);
        }
        let left = span_of(at, to);
        if used.saturating_add(left.div_ceil(width)) > cap {
            return Err(Cut::Over { cap, said });
        }
        let end = at.saturating_add(width.min(left) - 1);
        let q = logs_question(filter, at, end);
        used += 1;
        match crate::patience::ask(ep, "eth_getLogs", &q) {
            Ok(answered) => {
                out.extend(answered.as_arr().map(<[W]>::to_vec).ok_or(Cut::NotLogs)?);
                if end < to {
                    crate::patience::keep_answered(&place, width);
                }
                if end == u64::MAX {
                    break;
                }
                at = end + 1;
            }
            Err(Trouble::Node(words)) if end > at && crate::patience::class_of(&Trouble::Node(words.clone())) == crate::patience::Class::Other => {
                crate::action::heard(&place, &words);
                width = span_of(at, end).div_ceil(2);
                said = Some(words);
            }
            Err(t) => return Err(Cut::Refused(q, t)),
        }
    }
    Ok(out)
}

mod anchored;
use anchored::{by_hash, h32};
pub use anchored::{anchored_log, ANCHORED_SIGNATURE, ask_core_about_basis, basis_of_chains, candidates_in, dedupe, fragment, joined, no_label, read_basis, record_key, run_picked, served_single_chains, window_admits, AnchorRec, Basis, Claim, Emitters, Fact, FactKey, Known, LogFacts, Pick, RecordKey, Scanned, Sightings};

#[cfg(test)]
mod ahead_logs_tests;

#[cfg(test)]
mod width_tests;

#[cfg(test)]
mod deploy_floor_tests;

#[cfg(test)]
mod vouch_tests;

#[cfg(test)]
mod window_tests {
    const TOPIC: [u8; 32] = [0x33; 32];
    use super::*;
    struct Logs<F: FnMut(u64, u64, usize) -> Result<W, Trouble>> {
        rule: F,
        asked: Vec<(u64, u64)>,
        methods: Vec<String>,
        name: String,
    }

    struct Shared<E>(std::sync::Arc<std::sync::Mutex<E>>);

    impl<E> Clone for Shared<E> {
        fn clone(&self) -> Self {
            Shared(self.0.clone())
        }
    }

    impl<E: Endpoint> Endpoint for Shared<E> {
        fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
            self.0.lock().unwrap().call(method, params)
        }
        fn name(&self) -> String {
            self.0.lock().unwrap().name()
        }
        fn place(&self) -> String {
            self.0.lock().unwrap().place()
        }
    }

    impl<F: FnMut(u64, u64, usize) -> Result<W, Trouble>> Endpoint for Logs<F> {
        fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
            self.methods.push(method.to_string());
            let at = |k: &str| -> u64 {
                match params {
                    Value::Arr(ps) => match ps.first() {
                        Some(Value::Obj(f)) => f.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_str()).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0),
                        _ => 0,
                    },
                    _ => 0,
                }
            };
            let (from, to) = (at("fromBlock"), at("toBlock"));
            let n = self.asked.len();
            self.asked.push((from, to));
            (self.rule)(from, to, n)
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    fn logs<F: FnMut(u64, u64, usize) -> Result<W, Trouble>>(rule: F) -> Logs<F> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let name = format!("logs-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        Logs { rule, asked: Vec::new(), methods: Vec::new(), name }
    }

    fn window(from: u64, to: u64) -> Window {
        Window { chain_id: 1, from_block: from, to_block: to, registries: vec![[0x11; 20]], senders: vec![[0x22; 20]] }
    }

    fn empty() -> Result<W, Trouble> {
        Ok(W::of(crate::wire::Body::Arr(Vec::new())))
    }

    fn node_says(code: i64, message: &str) -> Trouble {
        Trouble::Node(format!("{{\"code\":{code},\"message\":\"{message}\"}}"))
    }

    fn scan_window<F: FnMut(u64, u64, usize) -> Result<W, Trouble>>(node: &mut Logs<F>, w: &Window) -> Result<Vec<W>, Refusal> {
        logs_over_window(node, w.chain_id, &LogFilter { addresses: w.registries.clone(), topics: vec![Topic::One(TOPIC)] }, w.from_block, w.to_block)
    }

    fn no_pauses() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
    }

    #[test]
    fn a_log_filter_is_written_position_by_position() {
        let f = LogFilter { addresses: Vec::new(), topics: vec![Topic::Any, Topic::One([0x33; 32]), Topic::AnyOf(vec![[0x44; 32], [0x55; 32]])] };
        let got = String::from_utf8(galeed::json::canon_bytes(&f.at(0, u64::MAX))).expect("text");
        let word = |b: u8| format!("\"0x{}\"", format!("{b:02x}").repeat(32));
        assert_eq!(
            got,
            format!("{{\"address\":[],\"fromBlock\":\"0x0\",\"toBlock\":\"0xffffffffffffffff\",\"topics\":[null,{},[{},{}]]}}", word(0x33), word(0x44), word(0x55))
        );
        assert_eq!(String::from_utf8(galeed::json::canon_bytes(&LogFilter { addresses: Vec::new(), topics: Vec::new() }.at(5, 5))).expect("text"), "{\"address\":[],\"fromBlock\":\"0x5\",\"toBlock\":\"0x5\",\"topics\":[]}");
    }

    #[test]
    fn a_log_read_is_one_question_for_the_whole_range_and_a_width_refusal_is_read_in_pieces() {
        no_pauses();
        let mut node = logs(|_, _, _| empty());
        assert!(scan_window(&mut node, &window(0, 1_208_000)).is_ok());
        assert_eq!(node.asked, vec![(0, 1_208_000)]);
        let sepolia = "{\"data\":{\"code\":\"ErrGetLogsExceededMaxAllowedRange\",\"message\":\"getLogs request exceeded max allowed range\",\"details\":{\"requestRange\":1208001,\"maxAllowedRange\":30000}},\"code\":-32012,\"message\":\"getLogs request exceeded max allowed range\"}";
        let arbitrum = |f: u64, t: u64| format!("{{\"code\":-32602,\"message\":\"query spans {} blocks ({f} to {t}), but only 30000 are allowed for this request; narrow the block range\"}}", t - f + 1);
        let words: [std::sync::Arc<dyn Fn(u64, u64) -> String + Send + Sync>; 2] = [std::sync::Arc::new(move |_: u64, _: u64| sepolia.to_string()), std::sync::Arc::new(arbitrum)];
        for said in words {
            let mut node = logs(move |f, t, _| if t - f + 1 > 30_000 { Err(Trouble::Node(said(f, t))) } else { empty() });
            assert!(scan_window(&mut node, &window(0, 1_208_000)).is_ok(), "read in pieces");
            assert_eq!(node.asked[..2], [(0, 1_208_000), (0, 1_208_000)], "{:?}", &node.asked[..2]);
            assert!(lays(&node.asked, 30_000, 0, 1_208_000), "the pieces lay the window end to end: {:?}", node.asked);
        }
    }

    fn lays(asked: &[(u64, u64)], cap: u64, from: u64, to: u64) -> bool {
        let mut next = from;
        for (a, b) in asked.iter().filter(|(a, b)| b - a < cap) {
            if *a != next {
                return false;
            }
            next = b + 1;
        }
        next == to + 1
    }

    #[test]
    fn a_refusal_naming_no_range_is_passed_on_and_the_range_kept() {
        no_pauses();
        let busy = "service temporarily unavailable";
        let mut node = logs(move |_, _, _| Err(node_says(-32603, busy)));
        let refused = scan_window(&mut node, &window(1, 10_000));
        match &refused {
            Err(Refusal::Unanswered { asked: Asked::OverAsks { cap, said: Some(said) }, .. }) => assert!(*cap == crate::action::asks_cap() && said.contains(busy), "{said}"),
            other => panic!("{other:?}"),
        }
        assert!(refused.as_ref().err().map(Refusal::detail).is_some_and(|d| d.contains(OVER_ASKS) && d.contains(busy)), "{refused:?}");
        assert_eq!(node.asked[..2], [(1, 10_000); 2]);
        assert!(node.asked[2..].iter().all(|(f, t)| t - f + 1 < 10_000), "halved after the whole range: {:?}", node.asked);
        node.asked.clear();
        assert!(scan_window(&mut node, &window(1, 10_000)).is_err());
        assert_eq!(node.asked[..2], [(1, 10_000); 2], "the next read asks it whole");
        let mut node = logs(|_, _, n| if n == 0 { Err(node_says(-32603, busy)) } else { empty() });
        assert!(scan_window(&mut node, &window(1, 10_000)).is_ok(), "answered when asked once more");
        assert_eq!(node.asked, vec![(1, 10_000); 2]);
    }

    #[test]
    fn an_answer_that_is_not_a_log_list_is_refused_never_empty() {
        let mut node = logs(|_, _, _| Ok(W::of(crate::wire::Body::Null)));
        assert!(matches!(scan_window(&mut node, &window(1, 10)), Err(Refusal::Unanswered { asked: Asked::NotLogs, .. })));
    }

    #[test]
    fn a_window_to_the_last_block_is_one_question() {
        let mut node = logs(|_, _, _| empty());
        assert!(scan_window(&mut node, &window(0, u64::MAX)).is_ok());
        assert_eq!(node.asked, vec![(0, u64::MAX)]);
        let mut node = logs(|_, _, _| empty());
        assert!(scan_window(&mut node, &window(u64::MAX, u64::MAX)).is_ok());
        assert_eq!(node.asked.len(), 1);
    }

    #[test]
    fn a_rate_limited_node_is_waited_out_and_its_range_kept() {
        no_pauses();
        let pauses = crate::said::RATE_BACKOFF.len();
        let mut node = logs(|_, _, _| Err(node_says(-32005, "rate limit: max 25 requests per second")));
        assert!(scan_window(&mut node, &window(1, 1000)).is_err());
        assert_eq!(node.asked, vec![(1, 1000); 1 + pauses], "the same range, once and once after each pause");
        let mut node = logs(|_, _, n| if n == 0 { Err(node_says(-32005, "daily request limit exceeded")) } else { empty() });
        assert!(scan_window(&mut node, &window(1, 1000)).is_ok());
        assert_eq!(node.asked, vec![(1, 1000); 2]);
        let mut node = logs(|_, _, _| Err(crate::rpc::status("https://n.example", 429)));
        assert!(scan_window(&mut node, &window(1, 1000)).is_err());
        assert_eq!(node.asked, vec![(1, 1000); 1 + pauses]);
        let mut node = logs(|f, t, _| if t - f + 1 > 500 { Err(node_says(-32005, "query returned more than 10000 results")) } else { empty() });
        assert!(scan_window(&mut node, &window(1, 1000)).is_ok(), "read in pieces");
        assert_eq!(node.asked[..2], [(1, 1000), (1, 1000)], "a refusal naming results is no rate limit: {:?}", &node.asked[..2]);
        assert!(lays(&node.asked[2..], 500, 1, 1000), "the pieces lay the window end to end: {:?}", node.asked);
    }

    #[test]
    fn a_refusals_evidence_is_machine_form_in_no_language() {
        let cjk = |x: &str| x.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        let declined = Refusal::Unanswered { chain: 1, asked: Asked::Declined { method: "eth_getLogs".into(), said: "{\"code\":-32000,\"message\":\"busy\"}".into(), width: None } };
        assert_eq!(declined.detail(), "chain 1 eth_getLogs {\"code\":-32000,\"message\":\"busy\"}");
        let late = Refusal::Unanswered {
            chain: 11155111,
            asked: Asked::Broke { method: "eth_getCode".into(), broke: Broke::Late { node: "http://n:1".into(), deadline: std::time::Duration::from_secs(5) } },
        };
        assert_eq!(late.detail(), "chain 11155111 eth_getCode TIMEOUT http://n:1 5000ms");
        let all = [
            declined,
            late,
            Refusal::ChainIdMismatch { declared: 1, served: "\"0x5\"".into() },
            Refusal::NoEndpoint(7),
            Refusal::Unanswered { chain: 1, asked: Asked::NotServed("eth_getLogs [..]".into()) },
            Refusal::Unanswered { chain: 1, asked: Asked::NotLogs },
            Refusal::Unanswered { chain: 1, asked: Asked::NoReceipt("0xab".into()) },
            Refusal::Unanswered { chain: 1, asked: Asked::Short },
            Refusal::TxNotItself("0xab".into()),
            Refusal::Malformed(Shape::TxLacks { part: "input".into(), tx: "0xab".into() }),
            Refusal::Malformed(Shape::NoTimestamp(9)),
            Refusal::Malformed(Shape::CodeNotBytes),
            Refusal::Malformed(Shape::Basis),
            Refusal::Malformed(Shape::Contradiction("k".into())),
        ];
        for r in &all {
            assert!(!r.detail().is_empty() && !cjk(&r.detail()), "{r:?}: {}", r.detail());
        }
    }

    struct Kept(std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>);

    impl crate::settled::Keep for Kept {
        fn load(&self, part: &str) -> Option<Vec<u8>> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).get(part).cloned()
        }
        fn save(&self, part: &str, plain: &[u8]) -> Result<(), crate::settled::Unkept> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(part.to_string(), plain.to_vec());
            Ok(())
        }
    }

    struct Laid {
        hashes: std::collections::BTreeMap<u64, String>,
        logs: Vec<u64>,
        posts: std::sync::Arc<std::sync::Mutex<usize>>,
        asked: std::sync::Arc<std::sync::Mutex<Vec<(String, Option<(u64, u64)>)>>>,
    }

    impl Laid {
        fn answer(&self, method: &str, params: &Value) -> Result<W, Trouble> {
            let first = params.as_arr().and_then(|p| p.first());
            let n = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok());
            let range = (method == "eth_getLogs").then(|| (n(first.and_then(|f| f.member("fromBlock"))).unwrap_or(0), n(first.and_then(|f| f.member("toBlock"))).unwrap_or(0)));
            self.asked.lock().unwrap().push((method.to_string(), range));
            let text = match method {
                "eth_getBlockByNumber" => {
                    let b = n(first).unwrap_or(0);
                    format!(r#"{{"hash":"{}","number":"0x{b:x}","timestamp":"0x1"}}"#, self.hashes.get(&b).cloned().unwrap_or_default())
                }
                "eth_getLogs" => {
                    let (from, to) = range.unwrap_or((0, 0));
                    let logs: Vec<String> = self
                        .logs
                        .iter()
                        .filter(|b| (from..=to).contains(*b))
                        .map(|b| format!(r#"{{"address":"0x{}","blockHash":"{}","blockNumber":"0x{b:x}","data":"0x","logIndex":"0x0","topics":[],"transactionHash":"0x{b:064x}","transactionIndex":"0x0"}}"#, "11".repeat(20), self.hashes.get(b).cloned().unwrap_or_default()))
                        .collect();
                    format!("[{}]", logs.join(","))
                }
                _ => "null".into(),
            };
            Ok(crate::wire::parse(text.as_bytes()).expect("json"))
        }
    }

    impl Endpoint for Laid {
        fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
            *self.posts.lock().unwrap() += 1;
            self.answer(method, params)
        }
        fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
            *self.posts.lock().unwrap() += 1;
            Some(Ok(asks.iter().map(|(m, p)| Some(self.answer(m, p))).collect()))
        }
        fn name(&self) -> String {
            "laid".into()
        }
        fn place(&self) -> String {
            "laid".into()
        }
    }

    #[test]
    fn a_kept_reads_check_and_tail_go_together_and_a_replaced_block_reads_as_a_whole_read() {
        no_pauses();
        let keep: std::sync::Arc<dyn crate::settled::Keep> = std::sync::Arc::new(Kept(std::sync::Mutex::new(Default::default())));
        let filter = LogFilter { addresses: vec![[0x11; 20]], topics: Vec::new() };
        let hashes = |replaced_from: u64| (0..=300u64).map(|b| (b, format!("0x{}{b:062x}", if b >= replaced_from { "bb" } else { "aa" }))).collect::<std::collections::BTreeMap<u64, String>>();
        let laid = |hashes, logs: Vec<u64>| Laid { hashes, logs, posts: Default::default(), asked: Default::default() };
        let read = |node: Laid, keeper: Option<std::sync::Arc<dyn crate::settled::Keep>>| {
            let (posts, asked) = (node.posts.clone(), node.asked.clone());
            let got = {
                let _action = crate::action::open(keeper);
                let mut ep = crate::endpoints::remembering("laid", Box::new(node));
                paged(&mut Chain { id: 1, ep: ep.as_mut() }, &filter, 0, 200, Over::Alone).expect("read")
            };
            let mut seen: Vec<(u64, String)> = got.iter().map(|l| (crate::settled::block_of(l).unwrap_or(0), l.member("blockHash").and_then(W::as_str).unwrap_or_default().to_string())).collect();
            seen.sort();
            let asked = asked.lock().unwrap().clone();
            (seen, *posts.lock().unwrap(), asked)
        };
        let _ = read(laid(hashes(u64::MAX), vec![5, 7]), Some(keep.clone()));
        let (seen, posts, asked) = read(laid(hashes(u64::MAX), vec![5, 7, 150]), Some(keep.clone()));
        assert_eq!(seen.iter().map(|(b, _)| *b).collect::<Vec<_>>(), [5, 7, 150]);
        assert_eq!(posts, 1, "the check and the tail in one post: {asked:?}");
        assert_eq!(asked.iter().filter_map(|(_, r)| *r).collect::<Vec<_>>(), [(137, 200)], "the logs after the kept part, once");
        let after = vec![5, 7, 50, 160];
        let (kept_read, _, asked) = read(laid(hashes(7), after.clone()), Some(keep.clone()));
        let (whole, _, _) = read(laid(hashes(7), after), None);
        assert_eq!(kept_read, whole, "log for log, a read with nothing kept: {asked:?}");
        assert!(asked.iter().any(|(_, r)| *r == Some((6, 200))), "read again from the block after the last that matched: {asked:?}");
    }

    fn at_seven(from: u64, to: u64) -> Result<W, Trouble> {
        let log = "{\"address\":\"0x1111111111111111111111111111111111111111\",\"blockNumber\":\"0x7\",\"data\":\"0x\",\"logIndex\":\"0x0\",\"topics\":[]}";
        Ok(crate::wire::parse(if (from..=to).contains(&7) { format!("[{log}]") } else { "[]".to_string() }.as_bytes()).expect("logs"))
    }

    #[test]
    fn a_stretch_two_endpoints_bore_alike_is_served_to_a_table_of_three() {
        no_pauses();
        let keep: std::sync::Arc<dyn crate::settled::Keep> = std::sync::Arc::new(Kept(std::sync::Mutex::new(Default::default())));
        let nodes = crate::settled::nodes_of(["http://a.test", "http://b.test", "rest://row.test"]);
        let w = window(0, 1000);
        let filter = LogFilter { addresses: w.registries.clone(), topics: vec![Topic::One(TOPIC)] };
        let bounded = |f: u64, t: u64, _: usize| if t - f + 1 > 100 { Err(node_says(-32012, "getLogs request exceeded max allowed range")) } else { at_seven(f, t) };
        {
            let _action = crate::action::open(Some(keep.clone()));
            let (mut a, mut row, mut b) = (logs(|f, t, _| at_seven(f, t)), logs(|f, t, _| at_seven(f, t)), logs(bounded));
            let (mut by_a, mut by_row, mut by_b) = (Vec::new(), Vec::new(), Vec::new());
            paged(&mut Chain { id: 1, ep: &mut a }, &filter, 0, 1000, Over::Agreed { nodes: &nodes, out: &mut by_a }).expect("the whole range");
            paged(&mut Chain { id: 1, ep: &mut row }, &filter, 0, 1000, Over::Agreed { nodes: &nodes, out: &mut by_row }).expect("the whole range, in two parts");
            assert!(paged(&mut Chain { id: 1, ep: &mut b }, &filter, 0, 1000, Over::Agreed { nodes: &nodes, out: &mut by_b }).is_err(), "the bounded node refuses it");
            assert!(by_b.is_empty(), "a round that refused settles nothing");
            crate::settled::settle(&[by_a, by_row], &[]);
        }
        let _next = crate::action::open(Some(keep));
        let mut b = logs(bounded);
        let mut out = Vec::new();
        let got = paged(&mut Chain { id: 1, ep: &mut b }, &filter, 0, 1000, Over::Agreed { nodes: &nodes, out: &mut out }).expect("served, and the blocks after answered");
        assert_eq!(b.asked, vec![(1000 - crate::settled::MARGIN + 1, 1000)], "only the blocks after what the table settled");
        assert_eq!(got.len(), 1, "the settled log served");
        assert!(out.iter().all(|s| !s.served_single), "served an agreed entry: not single-source");
    }

    #[test]
    fn any_logs_are_read_in_one_agreed_round_and_kept_once_alike() {
        no_pauses();
        let keep: std::sync::Arc<dyn crate::settled::Keep> = std::sync::Arc::new(Kept(std::sync::Mutex::new(Default::default())));
        let filter = LogFilter { addresses: vec![[0x22; 20]], topics: vec![Topic::One([0x33; 32])] };
        let named = |mut n: Logs<fn(u64, u64, usize) -> Result<W, Trouble>>, place: &str| {
            n.name = place.to_string();
            n
        };
        let seven: fn(u64, u64, usize) -> Result<W, Trouble> = |f, t, _| at_seven(f, t);
        {
            let _action = crate::action::open(Some(keep.clone()));
            let (a, b) = (named(logs(seven), "http://a.test"), named(logs(seven), "http://b.test"));
            let got = logs_agreed(vec![Box::new(a), Box::new(b)], 1, &filter, 0, 1000);
            assert!(got.agreed && got.answered == 2 && got.refused.is_empty() && got.logs.len() == 1, "{got:?}");
        }
        {
            let _next = crate::action::open(Some(keep.clone()));
            let a = Shared(std::sync::Arc::new(std::sync::Mutex::new(named(logs(seven), "http://a.test"))));
            let b = named(logs(seven), "http://b.test");
            let got = logs_agreed(vec![Box::new(a.clone()), Box::new(b)], 1, &filter, 0, 1000);
            assert!(got.agreed && got.logs.len() == 1);
            assert_eq!(a.0.lock().unwrap().asked, vec![(1000 - crate::settled::MARGIN + 1, 1000)], "served what was kept, asked only after");
        }
        let _other = crate::action::open(Some(keep));
        let (a, odd, down) = (logs(|f, t, _| at_seven(f, t)), logs(|_, _, _| Ok(crate::wire::parse(b"[]").expect("none"))), logs(|_, _, _| Err(node_says(-32000, "down"))));
        let filter2 = LogFilter { addresses: vec![[0x44; 20]], topics: Vec::new() };
        let got = logs_agreed(vec![Box::new(a), Box::new(odd), Box::new(down)], 1, &filter2, 0, 1000);
        assert!(!got.agreed && got.answered == 2 && got.refused.len() == 1 && got.logs.len() == 1, "{got:?}");
    }

    #[test]
    fn what_is_kept_as_settled_stops_the_same_time_below_the_head_on_a_fast_chain_as_on_mainnet() {
        no_pauses();
        let filter = LogFilter { addresses: vec![[0x22; 20]], topics: vec![Topic::One([0x33; 32])] };
        for (chain, after) in [(1u64, 937u64), (11_155_111, 937), (10, 617), (31_337, 937)] {
            let keep: std::sync::Arc<dyn crate::settled::Keep> = std::sync::Arc::new(Kept(std::sync::Mutex::new(Default::default())));
            let named = |mut n: Logs<fn(u64, u64, usize) -> Result<W, Trouble>>, place: &str| {
                n.name = place.to_string();
                n
            };
            let none: fn(u64, u64, usize) -> Result<W, Trouble> = |_, _, _| Ok(crate::wire::parse(b"[]").expect("none"));
            {
                let _action = crate::action::open(Some(keep.clone()));
                let got = logs_agreed(vec![Box::new(named(logs(none), "http://a.test")), Box::new(named(logs(none), "http://b.test"))], chain, &filter, 0, 1000);
                assert!(got.agreed, "chain {chain}: {got:?}");
            }
            let _next = crate::action::open(Some(keep));
            let a = Shared(std::sync::Arc::new(std::sync::Mutex::new(named(logs(none), "http://a.test"))));
            let got = logs_agreed(vec![Box::new(a.clone()), Box::new(named(logs(none), "http://b.test"))], chain, &filter, 0, 1000);
            assert!(got.agreed, "chain {chain}");
            assert_eq!(a.0.lock().unwrap().asked, vec![(after, 1000)], "chain {chain}: kept up to the same time below the head; victim: one on a chain of short blocks whose records lie in logs kept as settled before a reorganisation");
        }
    }
}

