use crate::abi;
use crate::deployment::{self, Recognised};
use crate::seat::{self, Outcome, Seat};
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::{Nodes, Record};

pub const CALL_METHOD: &str = "eth_call";

pub use galeed_chain::consensus::{SOURCING_AGREED, SOURCING_SINGLE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sourced<T> {
    pub value: T,
    pub sourcing: &'static str,
}

impl<T> Sourced<T> {
    pub fn agreed(value: T) -> Self {
        Sourced { value, sourcing: SOURCING_AGREED }
    }
    pub fn green(&self) -> bool {
        self.sourcing == SOURCING_AGREED
    }
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Sourced<U> {
        Sourced { value: f(self.value), sourcing: self.sourcing }
    }
    pub fn with(mut self, other: &'static str) -> Self {
        self.sourcing = weaker(self.sourcing, other);
        self
    }
}

pub fn weaker(a: &'static str, b: &'static str) -> &'static str {
    galeed_chain::logs::weaker(a, b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    Unread { what: &'static str, reading: String, who: Vec<(String, String)> },
    Shape { what: &'static str },
    Refused { what: &'static str, said: &'static str },
    Undeployed { what: &'static str, chain_id: u64 },
}

pub const NOT_A_VENUE: &str = "not-a-venue";
pub const NO_SUCH_SEAT: &str = "no-such-seat";
pub const REVERTED: &str = "call-reverted";

impl ReadError {
    pub fn face(&self) -> Value {
        match self {
            ReadError::Unread { what, reading, who } => {
                let mut m = vec![
                    ("error".to_string(), Value::Str("unread".to_string())),
                    ("reading".to_string(), Value::Str(reading.clone())),
                    ("what".to_string(), Value::Str((*what).to_string())),
                ];
                if !who.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(who)));
                }
                Value::Obj(m)
            }
            ReadError::Shape { what } => Value::Obj(vec![
                ("error".to_string(), Value::Str("shape".to_string())),
                ("what".to_string(), Value::Str((*what).to_string())),
            ]),
            ReadError::Refused { what, said } => Value::Obj(vec![
                ("error".to_string(), Value::Str((*said).to_string())),
                ("what".to_string(), Value::Str((*what).to_string())),
            ]),
            ReadError::Undeployed { what, chain_id } => Value::Obj(vec![
                ("chainId".to_string(), Value::Int(*chain_id)),
                ("error".to_string(), Value::Str(galeed_chain::logs::UNDEPLOYED.to_string())),
                ("what".to_string(), Value::Str((*what).to_string())),
            ]),
        }
    }
}

pub fn is_topic0(topic: &Value, signature: &str) -> bool {
    topic.as_str().is_some_and(|t| t.eq_ignore_ascii_case(&hexform::encode(&abi::topic0(signature))))
}

fn seated_topic0() -> String {
    hexform::encode(&abi::topic0(abi::SEATED))
}

fn topic_of_address(address: &str) -> String {
    let mut t = String::from("0x000000000000000000000000");
    t.push_str(&address.trim_start_matches("0x").to_ascii_lowercase());
    t
}

pub fn address_topic(address: &str) -> Option<String> {
    let a = address.trim().to_ascii_lowercase();
    hexform::is_hex20(&a).then(|| topic_of_address(&a))
}

fn sourced(reading: galeed_chain::consensus::Reading, what: &'static str) -> Result<Sourced<Value>, ReadError> {
    match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => Ok(Sourced::agreed(v.clone())),
        (None, Some(v)) => Ok(Sourced { value: v.clone(), sourcing: SOURCING_SINGLE }),
        _ => Err(ReadError::Unread { what, reading: reading.kind().to_string(), who: reading.who() }),
    }
}

pub fn anchored_row(log: &Value) -> Option<(String, Option<Vec<u8>>)> {
    let Some(Value::Arr(topics)) = log.get("topics") else { return None };
    if topics.len() != 3 || !anchor_topic(topics.first()?) {
        return None;
    }
    let hash = topics.get(2)?.as_str()?.to_lowercase();
    let digits = hexform::decode_digits(hash.strip_prefix("0x")?.as_bytes()).filter(|b| b.len() == 32)?;
    let mut h = [0u8; 32];
    h.copy_from_slice(&digits);
    let data = log.get("data").and_then(Value::as_str).unwrap_or("0x");
    let bytes = hexform::decode_digits(data.strip_prefix("0x").unwrap_or(data).as_bytes()).unwrap_or_default();
    Some((hash, abi::carried_bytes(&bytes, &h)))
}

fn anchor_topic(t0: &Value) -> bool {
    is_topic0(t0, abi::ANCHORED)
}


pub fn committed_row(log: &Value) -> Option<(String, String, String, u64)> {
    let Some(Value::Arr(topics)) = log.get("topics") else { return None };
    if topics.len() != 3 || !is_topic0(&topics[0], abi::COMMITTED) {
        return None;
    }
    let case_id = topics[1].as_str()?.to_lowercase();
    if !galeed::hexform::is_hex32(&case_id) {
        return None;
    }
    let by_word = committed_word(&topics[2])?;
    if by_word[..12].iter().any(|b| *b != 0) {
        return None;
    }
    let by = hexform::encode(&by_word[12..32]);
    let data = log.get("data").and_then(Value::as_str).unwrap_or("0x");
    let bytes = hexform::decode_digits(data.strip_prefix("0x").unwrap_or(data).as_bytes())?;
    if bytes.len() != 32 {
        return None;
    }
    let manifest = hexform::encode(&bytes);
    let block = log.get("blockNumber").and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)?;
    Some((case_id, by, manifest, block))
}

fn committed_word(v: &Value) -> Option<Vec<u8>> {
    let x = v.as_str()?;
    hexform::decode_digits(x.strip_prefix("0x").unwrap_or(x).as_bytes()).filter(|b| b.len() == 32)
}


#[derive(Clone, Copy, Debug, Default)]
pub struct LogQuery<'a> {
    pub contract: &'a str,
    pub signature: &'a str,
    pub others: &'a [&'a str],
    pub first: Option<&'a str>,
    pub firsts: &'a [String],
    pub second: &'a [String],
    pub subject: Position,
    pub from_block: u64,
    pub to_block: Option<u64>,
    pub page_blocks: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    First,
    Second,
    Wide(galeed_chain::logs::Wide),
}

impl Position {
    fn subject(self) -> galeed_chain::logs::Subject {
        match self {
            Position::First => galeed_chain::logs::Subject::At(1),
            Position::Second => galeed_chain::logs::Subject::At(2),
            Position::Wide(w) => w.subject(),
        }
    }
}

impl<'a> LogQuery<'a> {
    pub fn of(contract: &'a str, signature: &'a str, first: Option<&'a str>, from_block: u64) -> LogQuery<'a> {
        LogQuery { contract, signature, first, from_block, ..LogQuery::default() }
    }
}

pub const LOGS_RANGE: &str = "logs-range";
pub const HEAD: &str = "head";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Logs {
    pub ours: Vec<Value>,
    pub not_ours: usize,
    pub strays: usize,
}

pub fn holds(log: &Value, q: &LogQuery) -> bool {
    if !q.contract.is_empty() && !log.get("address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(q.contract)) {
        return false;
    }
    std::iter::once(q.signature).chain(q.others.iter().copied()).any(|sig| topic_at(log, 0, &hexform::encode(&abi::topic0(sig)))) && first_holds(log, q)
}

fn first_holds(log: &Value, q: &LogQuery) -> bool {
    match q.first {
        Some(want) => topic_at(log, 1, want),
        None => q.firsts.is_empty() || q.firsts.iter().any(|want| topic_at(log, 1, want)),
    }
}


pub fn stray(log: &Value, q: &LogQuery) -> bool {
    !q.second.is_empty() && !q.second.iter().any(|want| topic_at(log, 2, want))
}


fn topic_at(log: &Value, i: usize, want: &str) -> bool {
    match log.get("topics") {
        Some(Value::Arr(a)) => a.get(i).and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case(want)),
        _ => false,
    }
}

pub fn events(rpc: &Nodes, eps: &Endpoints, chain_id: u64, q: &LogQuery) -> Result<Sourced<Logs>, ReadError> {
    events_observed(rpc, eps, chain_id, q, &mut |_, _| {})
}

pub fn events_observed(rpc: &Nodes, eps: &Endpoints, chain_id: u64, q: &LogQuery, on_ask: &mut dyn FnMut(u64, Option<u64>)) -> Result<Sourced<Logs>, ReadError> {
    let Some(page) = q.page_blocks else { return logs_between(rpc, eps, chain_id, q, q.from_block, q.to_block, on_ask) };
    let (Some(to), true) = (q.to_block, page > 0) else { return Err(ReadError::Shape { what: LOGS_RANGE }) };
    if q.from_block > to {
        return Err(ReadError::Shape { what: LOGS_RANGE });
    }
    let mut all = Logs::default();
    let mut weakest = SOURCING_AGREED;
    for (a, b) in page_spans(q.from_block, to, page) {
        let got = logs_between(rpc, eps, chain_id, q, a, Some(b), on_ask)?;
        weakest = weaker(weakest, got.sourcing);
        all.ours.extend(got.value.ours);
        all.not_ours += got.value.not_ours;
        all.strays += got.value.strays;
    }
    Ok(Sourced { value: all, sourcing: weakest })
}

fn logs_between(rpc: &Nodes, eps: &Endpoints, chain_id: u64, q: &LogQuery, from: u64, to: Option<u64>, on_ask: &mut dyn FnMut(u64, Option<u64>)) -> Result<Sourced<Logs>, ReadError> {
    let filter = events_filter(q);
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, q.subject.subject(), from, to, on_ask).map_err(|e| logs_error("logs", e))?;
    let v = Sourced { sourcing: got.said(), value: Value::Arr(got.logs) };
    match v.value {
        Value::Arr(logs) => {
            let n = logs.len();
            let ours: Vec<Value> = logs.into_iter().filter(|l| holds(l, q)).collect();
            let (not_ours, strays) = (n - ours.len(), ours.iter().filter(|l| stray(l, q)).count());
            Ok(Sourced { value: Logs { ours, not_ours, strays }, sourcing: v.sourcing })
        }
        _ => Err(ReadError::Shape { what: "logs" }),
    }
}

fn events_filter(q: &LogQuery) -> Vec<(String, Value)> {
    if q.contract.is_empty() {
        return vec![("topics".to_string(), Value::Arr(log_topics(q)))];
    }
    vec![("address".to_string(), Value::Str(q.contract.to_string())), ("topics".to_string(), Value::Arr(log_topics(q)))]
}

fn events_spans(q: &LogQuery) -> Vec<(u64, Option<u64>)> {
    match (q.page_blocks, q.to_block) {
        (None, to) => vec![(q.from_block, to)],
        (Some(page), Some(to)) if page > 0 && q.from_block <= to => page_spans(q.from_block, to, page).into_iter().map(|(a, b)| (a, Some(b))).collect(),
        _ => Vec::new(),
    }
}

pub fn events_ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, qs: &[&LogQuery]) {
    let filters: Vec<(Vec<(String, Value)>, &LogQuery)> = qs.iter().map(|q| (events_filter(q), *q)).collect();
    let reads: Vec<galeed_chain::logs::Ahead> = filters
        .iter()
        .flat_map(|(f, q)| events_spans(q).into_iter().map(move |(from, to)| galeed_chain::logs::Ahead { filter: f, subject: q.subject.subject(), from, to }))
        .collect();
    galeed_chain::logs::logs_ahead(rpc, eps, chain_id, &reads);
}

fn log_topics(q: &LogQuery) -> Vec<Value> {
    let mut topics = vec![topic0_of(q)];
    if !q.firsts.is_empty() || q.subject == Position::First {
        if q.first.is_none() {
            topics.push(Value::Arr(q.firsts.iter().map(|t| Value::Str(t.clone())).collect()));
        } else {
            topics.push(q.first.map_or(Value::Null, |t| Value::Str(t.to_string())));
        }
    } else if q.first.is_some() || !q.second.is_empty() {
        topics.push(q.first.map_or(Value::Null, |t| Value::Str(t.to_string())));
    }
    if !q.second.is_empty() {
        topics.push(Value::Arr(q.second.iter().map(|t| Value::Str(t.clone())).collect()));
    }
    topics
}


fn topic0_of(q: &LogQuery) -> Value {
    let t = |sig: &str| Value::Str(hexform::encode(&abi::topic0(sig)));
    if q.others.is_empty() {
        t(q.signature)
    } else {
        Value::Arr(std::iter::once(q.signature).chain(q.others.iter().copied()).map(t).collect())
    }
}

pub fn page_spans(from: u64, to: u64, page: u64) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut a = from;
    while page > 0 && a <= to {
        let b = a.saturating_add(page - 1).min(to);
        out.push((a, b));
        let Some(next) = b.checked_add(1) else { break };
        a = next;
    }
    out
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovered {
    pub instances: Vec<Instance>,
    pub malformed: usize,
    pub not_ours: usize,
    pub unread: Vec<UnreadSeat>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadSeat {
    pub address: String,
    pub case_id: String,
    pub seat: u64,
    pub why: ReadError,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub address: String,
    pub case_id: String,
    pub seat: u64,
    pub block: Option<u64>,
    pub recognised: Recognised,
    pub log: Value,
    pub face: Sourced<Seat>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    Seat(Sourced<Seat>),
    Refused,
    Unread(ReadError),
}

pub fn held(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, case_id: &[u8; 32], seat: u64) -> Held {
    match seat_of(rpc, eps, chain_id, contract, case_id, seat) {
        Ok(face) => Held::Seat(face),
        Err(ReadError::Refused { .. }) => Held::Refused,
        Err(why) => Held::Unread(why),
    }
}


pub fn discover(rpc: &Nodes, eps: &Endpoints, chain_id: u64, judge: &str, at: Option<&str>, code_hash: &str, from_block: u64) -> Result<Sourced<Discovered>, ReadError> {
    discover_in(rpc, eps, chain_id, judge, at, code_hash, from_block, None)
}

fn class_key(chain_id: u64, address: &str, want: &str, block_hash: &str) -> String {
    format!("{CLASS_KEY}{chain_id}:{}:{}@{}", address.to_ascii_lowercase(), want.to_ascii_lowercase(), block_hash.to_ascii_lowercase())
}

const CLASS_KEY: &str = "class:";

fn emitter_class(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, want: &str, log: &Value, record: Option<&dyn Record>) -> Recognised {
    let key = log.get("blockHash").and_then(Value::as_str).map(|h| class_key(chain_id, address, want, h));
    if let (Some(rec), Some(k)) = (record, &key) {
        if let Some(got) = rec.fact(k).and_then(|v| v.as_str().map(str::to_string)) {
            return if got.eq_ignore_ascii_case(want) { Recognised::Yes { code_hash: got, sourcing: SOURCING_AGREED } } else { Recognised::RedLine { want: want.to_string(), got, sourcing: SOURCING_AGREED } };
        }
    }
    let r = deployment::recognise(rpc, eps, chain_id, address, want);
    if let (Some(rec), Some(k)) = (record, &key) {
        match &r {
            Recognised::Yes { code_hash: got, sourcing } | Recognised::RedLine { got, sourcing, .. } if *sourcing == SOURCING_AGREED => rec.keep(k, Value::Str(got.clone())),
            _ => {}
        }
    }
    r
}


#[allow(clippy::too_many_arguments)]
pub fn discover_in(rpc: &Nodes, eps: &Endpoints, chain_id: u64, judge: &str, at: Option<&str>, code_hash: &str, from_block: u64, record: Option<&dyn Record>) -> Result<Sourced<Discovered>, ReadError> {
    galeed::marks::mark(galeed::marks::Feature::A4);
    let (want0, want1) = (seated_topic0(), topic_of_address(judge));
    let logs = discovery_logs(rpc, eps, chain_id, judge, at, from_block)?;
    let unknown: Vec<String> = logs
        .value
        .iter()
        .filter_map(|lg| match instance_of(lg, &want0, &want1) {
            Take::Yes(a, ..) => Some((a, lg)),
            _ => None,
        })
        .filter(|(a, lg)| {
            let key = lg.get("blockHash").and_then(Value::as_str).map(|h| class_key(chain_id, a, code_hash, h));
            !matches!((record, key), (Some(rec), Some(k)) if rec.fact(&k).is_some())
        })
        .map(|(a, _)| a)
        .collect();
    deployment::codes_ahead(rpc, eps, chain_id, &unknown);
    let mut weakest = logs.sourcing;
    let (mut malformed, mut not_ours, mut unread) = (0usize, 0usize, Vec::new());
    let mut ours: Vec<(String, String, [u8; 32], u64, Recognised, Value)> = Vec::new();
    for lg in logs.value {
        let (address, case_id, seat) = match instance_of(&lg, &want0, &want1) {
            Take::Yes(a, c, s) => (a, c, s),
            Take::NotOurs => {
                not_ours += 1;
                continue;
            }
            Take::Malformed => {
                malformed += 1;
                continue;
            }
        };
        let r = emitter_class(rpc, eps, chain_id, &address, code_hash, &lg, record);
        match (r.ok(), case_word(&case_id)) {
            (true, Some(word)) => ours.push((address, case_id, word, seat, r, lg)),
            _ => {
                if let Recognised::Unavailable { reading, who } = r {
                    unread.push(UnreadSeat { address, case_id, seat, why: ReadError::Unread { what: deployment::CODE_METHOD, reading, who } });
                }
            }
        }
    }
    faces_together(rpc, eps, chain_id, &ours.iter().map(|(a, _, w, s, ..)| (a.clone(), *w, *s)).collect::<Vec<_>>());
    let mut out = Vec::new();
    for (address, case_id, word, seat, recognised, log) in ours {
        match held(rpc, eps, chain_id, &address, &word, seat) {
            Held::Seat(face) => {
                weakest = weaker(weaker(weakest, recognised.sourcing()), face.sourcing);
                out.push(Instance { address, case_id, seat, block: log_block(&log), recognised, log, face });
            }
            Held::Refused => {}
            Held::Unread(why) => unread.push(UnreadSeat { address, case_id, seat, why }),
        }
    }
    Ok(Sourced { value: Discovered { instances: out, malformed, not_ours, unread }, sourcing: weakest })
}

fn case_word(case_id: &str) -> Option<[u8; 32]> {
    deployment::code_bytes(case_id)?.try_into().ok()
}


fn log_block(log: &Value) -> Option<u64> {
    log.get("blockNumber").and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)
}

fn discovery_filter(judge: &str, at: Option<&str>) -> Vec<(String, Value)> {
    let mut filter = vec![("topics".to_string(), Value::Arr(vec![Value::Str(seated_topic0()), Value::Str(topic_of_address(judge))]))];
    if let Some(a) = discovery_address(at) {
        filter.insert(0, ("address".to_string(), Value::Str(a.to_string())));
    }
    filter
}

pub fn discover_ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, asks: &[(&str, Option<&str>, u64)]) {
    let filters: Vec<(Vec<(String, Value)>, u64)> = asks.iter().map(|(judge, at, from)| (discovery_filter(judge, *at), *from)).collect();
    let reads: Vec<galeed_chain::logs::Ahead> = filters.iter().map(|(f, from)| galeed_chain::logs::Ahead { filter: f, subject: galeed_chain::logs::Subject::At(1), from: *from, to: None }).collect();
    galeed_chain::logs::logs_ahead(rpc, eps, chain_id, &reads);
}

fn discovery_logs(rpc: &Nodes, eps: &Endpoints, chain_id: u64, judge: &str, at: Option<&str>, from_block: u64) -> Result<Sourced<Vec<Value>>, ReadError> {
    let filter = discovery_filter(judge, at);
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, galeed_chain::logs::Subject::At(1), from_block, None, &mut |_, _| {}).map_err(|e| logs_error("discovery", e))?;
    Ok(Sourced { sourcing: got.said(), value: got.logs })
}

fn logs_error(what: &'static str, e: galeed_chain::logs::LogsError) -> ReadError {
    use galeed_chain::logs::LogsError as E;
    match e {
        E::Unread { reading, .. } => ReadError::Unread { what, reading: reading.kind().to_string(), who: reading.who_said() },
        E::Head(h) => {
            let reading = h.reading();
            ReadError::Unread { what: HEAD, reading: reading.kind().to_string(), who: reading.who_said() }
        }
        E::Unnarrowed | E::Unnamed | E::Unwritten => ReadError::Shape { what },
        E::Undeployed { chain_id } => ReadError::Undeployed { what, chain_id },
    }
}

fn discovery_address(at: Option<&str>) -> Option<&str> {
    at
}


enum Take {
    Yes(String, String, u64),
    NotOurs,
    Malformed,
}

fn instance_of(lg: &Value, want_topic0: &str, want_topic1: &str) -> Take {
    let (Some(address), Some(Value::Arr(topics))) = (lg.get("address").and_then(Value::as_str), lg.get("topics")) else {
        return Take::Malformed;
    };
    if topics.len() != 3 {
        return Take::Malformed;
    }
    let tops: Vec<String> = topics.iter().filter_map(|t| t.as_str().map(str::to_lowercase)).collect();
    if tops.len() != 3 {
        return Take::Malformed;
    }
    let Some(seat) = lg.get("data").and_then(Value::as_str).and_then(seat_number) else {
        return Take::Malformed;
    };
    let (a, c) = (address.to_lowercase(), tops[2].clone());
    if tops[0] != want_topic0.to_lowercase() || tops[1] != want_topic1.to_lowercase() {
        return Take::NotOurs;
    }
    Take::Yes(a, c, seat)
}

fn seat_number(data: &str) -> Option<u64> {
    let b = deployment::code_bytes(data)?;
    if b.len() != 32 || !b[..24].iter().all(|x| *x == 0) {
        return None;
    }
    Some(b[24..].iter().fold(0u64, |a, x| (a << 8) | u64::from(*x)))
}

pub fn seat_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, case_id: &[u8; 32], seat: u64) -> Result<Sourced<Seat>, ReadError> {
    let data = seat_of_call(case_id, seat);
    let ret = eth_call(rpc, eps, chain_id, contract, &data, "seatOf").map_err(|e| refused_as(e, NO_SUCH_SEAT))?;
    let decoded = seat::decode(&ret.value).ok_or(ReadError::Shape { what: "seatOf" })?;
    Ok(Sourced { value: decoded, sourcing: ret.sourcing })
}

pub fn type_strings(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str) -> Result<Sourced<(String, String)>, ReadError> {
    let [quote, extra] = type_calls();
    let q = eth_call(rpc, eps, chain_id, contract, &quote, "quoteType").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let e = eth_call(rpc, eps, chain_id, contract, &extra, "extraType").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let pair = (
        seat::decode_string(&q.value).ok_or(ReadError::Shape { what: "quoteType" })?,
        seat::decode_string(&e.value).ok_or(ReadError::Shape { what: "extraType" })?,
    );
    Ok(Sourced { value: pair, sourcing: weaker(q.sourcing, e.sourcing) })
}

pub(crate) fn call_object(contract: &str, data: &[u8]) -> Value {
    Value::Obj(vec![("data".to_string(), Value::Str(hexform::encode(data))), ("to".to_string(), Value::Str(contract.to_string()))])
}

fn call_ask(contract: &str, data: &[u8], head: u64) -> galeed_chain::proved::Ask {
    (CALL_METHOD.to_string(), Value::Arr(vec![call_object(contract, data), galeed_chain::consensus::block_tag(head)]))
}

pub fn seat_ask(contract: &str, case_id: &[u8; 32], seat: u64, head: u64) -> galeed_chain::proved::Ask {
    call_ask(contract, &seat_of_call(case_id, seat), head)
}

pub fn succession_book_ask(contract: &str, head: u64) -> galeed_chain::proved::Ask {
    call_ask(contract, &abi::call_words(abi::SUCCESSION_BOOK, &[]), head)
}

fn seat_of_call(case_id: &[u8; 32], seat: u64) -> Vec<u8> {
    abi::call_words(abi::SEAT_OF, &[*case_id, abi::word_u64(seat)])
}

fn type_calls() -> [Vec<u8>; 2] {
    [abi::call_words(abi::QUOTE_TYPE, &[]), abi::call_words(abi::EXTRA_TYPE, &[])]
}

pub fn faces_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, seats: &[(String, [u8; 32], u64)]) -> usize {
    let calls: Vec<(String, Vec<u8>)> = seats.iter().map(|(contract, case, seat)| (contract.clone(), seat_of_call(case, *seat))).collect();
    crate::multi::ahead(rpc, eps, chain_id, &calls)
}

pub fn types_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contracts: &[String]) -> usize {
    types_and_views_together(rpc, eps, chain_id, contracts, &[])
}

pub fn types_and_views_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contracts: &[String], views: &[(String, Vec<u8>)]) -> usize {
    let calls: Vec<(String, Vec<u8>)> = contracts.iter().flat_map(|c| type_calls().into_iter().map(move |d| (c.clone(), d))).chain(views.iter().cloned()).collect();
    crate::multi::ahead(rpc, eps, chain_id, &calls)
}

pub fn seat_and_types_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, case: &[u8; 32], seat: u64) -> usize {
    types_and_views_together(rpc, eps, chain_id, &[contract.to_string()], &[(contract.to_string(), seat_of_call(case, seat))])
}

pub fn account_of_call(who: &str, token: &str) -> Option<Vec<u8>> {
    Some(abi::call_words(abi::ACCOUNT_OF, &[addr_word(who)?, addr_word(token)?]))
}

pub fn accounts_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, accounts: &[(String, String, String)]) -> usize {
    let calls: Vec<(String, Vec<u8>)> = accounts.iter().filter_map(|(c, w, t)| Some((c.clone(), account_of_call(w, t)?))).collect();
    crate::multi::ahead(rpc, eps, chain_id, &calls)
}

pub fn account_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, who: &str, token: &str) -> Result<Sourced<(String, String)>, ReadError> {
    let Some(data) = account_of_call(who, token) else { return Err(ReadError::Shape { what: "accountOf" }) };
    let ret = eth_call(rpc, eps, chain_id, contract, &data, "accountOf").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let pair = seat::decode_account(&ret.value).ok_or(ReadError::Shape { what: "accountOf" })?;
    Ok(Sourced { value: pair, sourcing: ret.sourcing })
}

pub fn party_roles(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str) -> Result<Sourced<Vec<String>>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, contract, &abi::call_words(abi::PARTY_ROLES, &[]), "partyRoles").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let roles = seat::decode_string(&ret.value).and_then(|s| seat::party_roles(&s)).ok_or(ReadError::Shape { what: "partyRoles" })?;
    Ok(Sourced { value: roles, sourcing: ret.sourcing })
}

fn outcome_call(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, data: &[u8], roles: usize, what: &'static str) -> Result<Sourced<Outcome>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, contract, data, what).map_err(|e| refused_as(e, REVERTED))?;
    let outcome = seat::decode_outcome(&ret.value, roles).ok_or(ReadError::Shape { what })?;
    Ok(Sourced { value: outcome, sourcing: ret.sourcing })
}

pub fn outcome_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, case_id: &[u8; 32], seat: u64, rung: u64, extra: &[u8], roles: usize) -> Result<Sourced<Outcome>, ReadError> {
    outcome_call(rpc, eps, chain_id, contract, &abi::call_outcome_of(case_id, seat, rung, extra), roles, "outcomeOf")
}

pub fn advance_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, case_id: &[u8; 32], seat: u64, roles: usize) -> Result<Sourced<Outcome>, ReadError> {
    outcome_call(rpc, eps, chain_id, contract, &abi::call_words(abi::ADVANCE_OF, &[*case_id, abi::word_u64(seat)]), roles, "advanceOf")
}

fn address_answer(ret: &[u8]) -> Option<String> {
    let w = ret.get(..32)?;
    w[..12].iter().all(|b| *b == 0).then(|| hexform::encode(&w[12..]))
}

pub fn succession_book(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str) -> Result<Sourced<String>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, contract, &abi::call_words(abi::SUCCESSION_BOOK, &[]), "successionBook").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let book = address_answer(&ret.value).ok_or(ReadError::Shape { what: "successionBook" })?;
    Ok(Sourced { value: book, sourcing: ret.sourcing })
}

pub fn route_gas(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str) -> Result<Sourced<u64>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, contract, &abi::call_words(abi::ROUTE_GAS, &[]), "routeGas").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    let w: [u8; 32] = ret.value.get(..32).and_then(|b| b.try_into().ok()).ok_or(ReadError::Shape { what: "routeGas" })?;
    if w[..24].iter().any(|b| *b != 0) {
        return Err(ReadError::Shape { what: "routeGas" });
    }
    let gas = w[24..].iter().fold(0u64, |a, x| (a << 8) | u64::from(*x));
    Ok(Sourced { value: gas, sourcing: ret.sourcing })
}

pub fn router_rules(rpc: &Nodes, eps: &Endpoints, chain_id: u64, router: &str) -> Result<Sourced<Result<Vec<seat::RouterRule>, &'static str>>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, router, &abi::call_words(abi::ROUTER_RULES, &[]), "rules").map_err(|e| refused_as(e, NOT_A_VENUE))?;
    Ok(Sourced { value: seat::router_rules_of(&ret.value), sourcing: ret.sourcing })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewDecl {
    pub function: String,
    pub input: ViewInput,
    pub returns: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewInput {
    None,
    Case,
    CaseSeat,
    Guild,
}

#[derive(Clone, Copy, Debug)]
pub struct ViewArgs<'a> {
    pub case_id: &'a [u8; 32],
    pub seat: u64,
    pub guild: Option<&'a str>,
}

pub mod view_key {
    pub const FUNCTION: &str = "function";
    pub const INPUT: &str = "input";
    pub const RETURNS: &str = "returns";
    pub const LABEL: &str = "label";
    pub const INPUT_NONE: &str = "none";
    pub const INPUT_CASE: &str = "caseId";
    pub const INPUT_CASE_SEAT: &str = "caseId,seat";
    pub const INPUT_GUILD: &str = "guild";
    pub const VALUES: &str = "values";
    pub const NAME: &str = "name";
    pub const TYPE: &str = "type";
    pub const VALUE: &str = "value";
}

impl ViewInput {
    fn abi_args(self) -> &'static str {
        match self {
            ViewInput::None => "",
            ViewInput::Case => "bytes32",
            ViewInput::CaseSeat => "bytes32,uint64",
            ViewInput::Guild => "address",
        }
    }

    pub fn of(input: &str) -> Option<ViewInput> {
        match input {
            view_key::INPUT_NONE => Some(ViewInput::None),
            view_key::INPUT_CASE => Some(ViewInput::Case),
            view_key::INPUT_CASE_SEAT => Some(ViewInput::CaseSeat),
            view_key::INPUT_GUILD => Some(ViewInput::Guild),
            _ => None,
        }
    }
}

pub fn view_decl(v: &Value) -> Option<ViewDecl> {
    let function = v.get(view_key::FUNCTION)?.as_str()?;
    let ident = function.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_') && function.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let input = ViewInput::of(v.get(view_key::INPUT)?.as_str()?)?;
    let returns = v.get(view_key::RETURNS)?.as_str()?;
    let fields = abi::tuple_types(returns)?;
    let statics = !fields.is_empty() && fields.iter().all(|(ty, _)| abi::decode_word(ty, &[0u8; 32]).is_some());
    let label = v.get(view_key::LABEL)?.as_str()?;
    (ident && statics).then(|| ViewDecl { function: function.to_string(), input, returns: returns.to_string(), label: label.to_string() })
}

pub fn declared_view(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, decl: &ViewDecl, case_id: &[u8; 32], seat: u64) -> Result<Sourced<Value>, ReadError> {
    declared_view_of(rpc, eps, chain_id, contract, decl, &ViewArgs { case_id, seat, guild: None })
}

fn declared_face(decl: &ViewDecl, ret: Sourced<Vec<u8>>) -> Result<Sourced<Value>, ReadError> {
    let fields = abi::tuple_types(&decl.returns).ok_or(ReadError::Shape { what: "declaredView" })?;
    if ret.value.len() != fields.len() * 32 {
        return Err(ReadError::Shape { what: "declaredView" });
    }
    let values = fields
        .iter()
        .zip(ret.value.chunks(32))
        .map(|((ty, name), chunk)| {
            let w: [u8; 32] = chunk.try_into().ok()?;
            let value = abi::decode_word(ty, &w)?;
            Some(Value::Obj(vec![(view_key::NAME.to_string(), Value::Str((*name).to_string())), (view_key::TYPE.to_string(), Value::Str((*ty).to_string())), (view_key::VALUE.to_string(), value)]))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(ReadError::Shape { what: "declaredView" })?;
    let face = Value::Obj(vec![(view_key::FUNCTION.to_string(), Value::Str(decl.function.clone())), (view_key::LABEL.to_string(), Value::Str(decl.label.clone())), (view_key::VALUES.to_string(), Value::Arr(values))]);
    Ok(Sourced { value: face, sourcing: ret.sourcing })
}

pub fn declared_view_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, decl: &ViewDecl, args: &ViewArgs<'_>) -> Result<Sourced<Value>, ReadError> {
    let data = declared_call(decl, args).ok_or(ReadError::Shape { what: "declaredView" })?;
    let ret = eth_call(rpc, eps, chain_id, contract, &data, "declaredView")?;
    declared_face(decl, ret)
}

pub fn declared_call(decl: &ViewDecl, args: &ViewArgs<'_>) -> Option<Vec<u8>> {
    let signature = format!("{}({})", decl.function, decl.input.abi_args());
    let words: Vec<[u8; 32]> = match decl.input {
        ViewInput::None => vec![],
        ViewInput::Case => vec![*args.case_id],
        ViewInput::CaseSeat => vec![*args.case_id, abi::word_u64(args.seat)],
        ViewInput::Guild => vec![args.guild.and_then(addr_word)?],
    };
    Some(abi::call_words(&signature, &words))
}


fn addr_word(a: &str) -> Option<[u8; 32]> {
    let b = deployment::code_bytes(a)?;
    (b.len() == 20).then(|| abi::word(&b))
}

pub mod erc20 {
    pub const DECIMALS: &str = "decimals()";
}

pub fn decimals(rpc: &Nodes, eps: &Endpoints, chain_id: u64, token: &str) -> Result<Sourced<u64>, ReadError> {
    let ret = eth_call(rpc, eps, chain_id, token, &abi::call_words(erc20::DECIMALS, &[]), erc20::DECIMALS)?;
    let one: [u8; 32] = ret.value.get(..32).and_then(|b| b.try_into().ok()).ok_or(ReadError::Shape { what: erc20::DECIMALS })?;
    if one[..24].iter().any(|b| *b != 0) {
        return Err(ReadError::Shape { what: erc20::DECIMALS });
    }
    let mut n: u64 = 0;
    for b in &one[24..32] {
        n = (n << 8) | u64::from(*b);
    }
    Ok(Sourced { value: n, sourcing: ret.sourcing })
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawStatus {
    pub phase: u64,
    pub ended: bool,
    pub pending: bool,
    pub deadline: u64,
    pub draw_block: u64,
    pub panel_index: u64,
    pub panel_hash: [u8; 32],
    pub root: String,
    pub router: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawForm {
    pub words: usize,
    pub ended_from: u64,
    pub pending: usize,
    pub deadline: usize,
    pub draw_block: usize,
    pub panel: PanelAt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAt {
    Words { index: usize, hash: usize, root: usize, router: usize },
    View,
}

struct Panel {
    index: u64,
    hash: [u8; 32],
    root: String,
    router: String,
}

fn small(w: &[u8]) -> Option<u64> {
    let w: [u8; 32] = w.try_into().ok()?;
    if w[..24].iter().any(|b| *b != 0) {
        return None;
    }
    let n = w[24..].iter().fold(0u64, |a, x| (a << 8) | u64::from(*x));
    (n <= galeed::json::INT_MAX).then_some(n)
}

fn panel_in(ret: &[u8], [index, hash, root, router]: [usize; 4]) -> Option<Panel> {
    let w = |i: usize| ret.get(32 * i..32 * (i + 1));
    let addr = |i: usize| w(i).filter(|w| w[..12].iter().all(|b| *b == 0)).map(|w| hexform::encode(&w[12..]));
    Some(Panel { index: small(w(index)?)?, hash: w(hash)?.try_into().ok()?, root: addr(root)?, router: addr(router)? })
}

fn draw_said(form: &DrawForm, ret: &[u8], panel: Panel) -> Option<DrawStatus> {
    let w = |i: usize| ret.get(32 * i..32 * (i + 1));
    let pending = match small(w(form.pending)?)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let phase = small(w(0)?)?;
    Some(DrawStatus { phase, ended: phase >= form.ended_from, pending, deadline: small(w(form.deadline)?)?, draw_block: small(w(form.draw_block)?)?, panel_index: panel.index, panel_hash: panel.hash, root: panel.root, router: panel.router })
}

pub fn draw_status(rpc: &Nodes, eps: &Endpoints, chain_id: u64, case: &str, forms: &[DrawForm]) -> Result<Sourced<DrawStatus>, ReadError> {
    let shape = |what: &'static str| ReadError::Shape { what };
    let ret = eth_call(rpc, eps, chain_id, case, &draw_status_call(), "status").map_err(|e| refused_as(e, REVERTED))?;
    let form = forms.iter().find(|f| f.words * 32 == ret.value.len()).ok_or(shape("status"))?;
    let (panel, sourcing) = match form.panel {
        PanelAt::Words { index, hash, root, router } => (panel_in(&ret.value, [index, hash, root, router]), ret.sourcing),
        PanelAt::View => {
            let got = eth_call(rpc, eps, chain_id, case, &abi::call_words(abi::PANEL, &[]), "panel").map_err(|e| refused_as(e, REVERTED))?;
            let whole = (got.value.len() == 5 * 32).then(|| panel_in(&got.value, [1, 2, 0, 4])).flatten().ok_or(shape("panel"))?;
            (Some(whole), if ret.sourcing == SOURCING_SINGLE { ret.sourcing } else { got.sourcing })
        }
    };
    let s = panel.and_then(|p| draw_said(form, &ret.value, p)).ok_or(shape("status"))?;
    Ok(Sourced { value: s, sourcing })
}

fn draw_status_call() -> Vec<u8> {
    abi::call_words(abi::STATUS, &[])
}

pub fn statuses_together(rpc: &Nodes, eps: &Endpoints, chain_id: u64, cases: &[String]) -> usize {
    let calls: Vec<(String, Vec<u8>)> = cases.iter().map(|c| (c.clone(), draw_status_call())).collect();
    crate::multi::ahead(rpc, eps, chain_id, &calls)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenPanel {
    pub case: String,
    pub block: u64,
    pub guild: String,
    pub root: String,
    pub index: u64,
    pub panel_hash: [u8; 32],
    pub router: String,
}

pub fn frozen_row(log: &Value) -> Option<FrozenPanel> {
    let Some(Value::Arr(topics)) = log.get("topics") else { return None };
    if topics.len() != 2 || !is_topic0(&topics[0], abi::PANEL_FROZEN) {
        return None;
    }
    let guild = topics[1].as_str().and_then(deployment::code_bytes).filter(|b| b.len() == 32 && b[..12].iter().all(|x| *x == 0)).map(|b| hexform::encode(&b[12..]))?;
    let data = log.get("data").and_then(Value::as_str).and_then(deployment::code_bytes).filter(|d| d.len() == 4 * 32)?;
    let w = |i: usize| &data[32 * i..32 * (i + 1)];
    let addr = |i: usize| w(i)[..12].iter().all(|b| *b == 0).then(|| hexform::encode(&w(i)[12..]));
    Some(FrozenPanel {
        case: log.get("address").and_then(Value::as_str)?.to_ascii_lowercase(),
        block: log_block(log)?,
        guild,
        root: addr(0)?,
        index: small(w(1))?,
        panel_hash: w(2).try_into().ok()?,
        router: addr(3)?,
    })
}

pub fn panels_frozen(rpc: &Nodes, eps: &Endpoints, chain_id: u64, guilds: &[String], from_block: u64) -> Result<Sourced<(Vec<FrozenPanel>, usize)>, ReadError> {
    let topics: Vec<Value> = guilds.iter().filter_map(|g| address_topic(g)).map(Value::Str).collect();
    let filter = vec![("topics".to_string(), Value::Arr(vec![Value::Str(hexform::encode(&abi::topic0(abi::PANEL_FROZEN))), Value::Arr(topics)]))];
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, galeed_chain::logs::Subject::At(1), from_block, None, &mut |_, _| {}).map_err(|e| logs_error("panel-frozen", e))?;
    let n = got.logs.len();
    let rows: Vec<FrozenPanel> = got.logs.iter().filter_map(frozen_row).filter(|r| guilds.iter().any(|g| g.eq_ignore_ascii_case(&r.guild))).collect();
    let bad = n - rows.len();
    Ok(Sourced { value: (rows, bad), sourcing: got.said() })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatedAt {
    pub address: String,
    pub case_id: String,
    pub seat: u64,
    pub judge: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewCases {
    pub panels: Vec<FrozenPanel>,
    pub seated: Vec<SeatedAt>,
}

fn seated_row(log: &Value, judges: &[String]) -> Option<SeatedAt> {
    let want = seated_topic0();
    judges.iter().find_map(|j| match instance_of(log, &want, &topic_of_address(j)) {
        Take::Yes(address, case_id, seat) => Some(SeatedAt { address, case_id, seat, judge: j.to_ascii_lowercase() }),
        _ => None,
    })
}

pub fn new_cases(rpc: &Nodes, eps: &Endpoints, chain_id: u64, guilds: &[String], judges: &[String], from: u64, to: u64) -> Result<Sourced<NewCases>, ReadError> {
    let mut who: Vec<Value> = Vec::new();
    for a in guilds.iter().chain(judges).filter_map(|a| address_topic(a)).map(Value::Str) {
        if !who.contains(&a) {
            who.push(a);
        }
    }
    let mut events: Vec<Value> = Vec::new();
    if !guilds.is_empty() {
        events.push(Value::Str(hexform::encode(&abi::topic0(abi::PANEL_FROZEN))));
    }
    if !judges.is_empty() {
        events.push(Value::Str(seated_topic0()));
    }
    let filter = vec![("topics".to_string(), Value::Arr(vec![Value::Arr(events), Value::Arr(who)]))];
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, galeed_chain::logs::Subject::At(1), from, Some(to), &mut |_, _| {}).map_err(|e| logs_error("new-cases", e))?;
    let sourcing = got.said();
    let panels = got.logs.iter().filter_map(frozen_row).filter(|r| guilds.iter().any(|g| g.eq_ignore_ascii_case(&r.guild))).collect();
    let seated = got.logs.iter().filter_map(|l| seated_row(l, judges)).collect();
    Ok(Sourced { value: NewCases { panels, seated }, sourcing })
}

pub(crate) fn cases_said(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, block: u64) -> Result<Vec<[u8; 32]>, ReadError> {
    let filter = [("address".to_string(), Value::Str(address.to_ascii_lowercase()))];
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, galeed_chain::logs::Wide::WholeCase.subject(), block, Some(block), &mut |_, _| {}).map_err(|e| logs_error("opened", e))?;
    let said = |log: &Value| match log.get("topics") {
        Some(Value::Arr(t)) => t.get(1).and_then(Value::as_str).and_then(case_word),
        _ => None,
    };
    Ok(got.logs.iter().filter(|l| l.get("address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(address))).filter_map(said).collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelRecord {
    Members { members: Vec<[u8; 20]>, word: [u8; 32], expires: u64, router: [u8; 20], recorded: u64 },
    Hash { panel_hash: [u8; 32], expires: u64, router: [u8; 20], recorded: u64 },
}

impl PanelRecord {
    pub fn expires(&self) -> u64 {
        match self {
            PanelRecord::Members { expires, .. } | PanelRecord::Hash { expires, .. } => *expires,
        }
    }

    pub fn router(&self) -> &[u8; 20] {
        match self {
            PanelRecord::Members { router, .. } | PanelRecord::Hash { router, .. } => router,
        }
    }

    pub fn recorded(&self) -> u64 {
        match self {
            PanelRecord::Members { recorded, .. } | PanelRecord::Hash { recorded, .. } => *recorded,
        }
    }
}

pub fn panel_count(rpc: &Nodes, eps: &Endpoints, chain_id: u64, book: &str, root: &str, terms: &[u8; 32]) -> Result<Sourced<u64>, ReadError> {
    let r = addr_word(root).ok_or(ReadError::Shape { what: "panelCount" })?;
    let ways = [(abi::PANEL_COUNT, "panelCount"), (abi::BOOK_COUNT, "count")].map(|(sig, what)| (abi::call_words(sig, &[r, *terms]), what));
    crate::multi::ahead(rpc, eps, chain_id, &ways.each_ref().map(|(data, _)| (book.to_string(), data.clone())));
    let asked = |(data, what): &(Vec<u8>, &'static str)| {
        let reading = galeed_chain::consensus::at_head(rpc, eps, chain_id, CALL_METHOD, vec![call_object(book, data)]);
        let said = reading.who_said();
        let ret = called(reading, what).map_err(|e| match e {
            ReadError::Unread { what, reading, .. } => ReadError::Unread { what, reading, who: said },
            other => other,
        })?;
        Ok(Sourced { value: ret.value.get(..32).and_then(small).ok_or(ReadError::Shape { what })?, sourcing: ret.sourcing })
    };
    let first = match asked(&ways[0]) {
        Ok(n) => return Ok(n),
        Err(e) => e,
    };
    asked(&ways[1]).map_err(|second| match (first, second) {
        (ReadError::Refused { .. } | ReadError::Shape { .. }, second) => refused_as(second, REVERTED),
        (first, _) => first,
    })
}

pub fn panel_at(rpc: &Nodes, eps: &Endpoints, chain_id: u64, book: &str, root: &str, terms: &[u8; 32], index: u64) -> Result<Sourced<PanelRecord>, ReadError> {
    let r = addr_word(root).ok_or(ReadError::Shape { what: "panelAt" })?;
    let ret = eth_call(rpc, eps, chain_id, book, &abi::call_words(abi::PANEL_AT, &[r, *terms, abi::word_u64(index)]), "panelAt").map_err(|e| refused_as(e, REVERTED))?;
    let rec = decode_panel_record(&ret.value).ok_or(ReadError::Shape { what: "panelAt" })?;
    Ok(Sourced { value: rec, sourcing: ret.sourcing })
}

pub fn panels_at_ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, book: &str, root: &str, terms: &[u8; 32], count: u64) -> usize {
    let Some(r) = addr_word(root) else { return 0 };
    let calls: Vec<(String, Vec<u8>)> = (0..count).map(|i| (book.to_string(), abi::call_words(abi::PANEL_AT, &[r, *terms, abi::word_u64(i)]))).collect();
    crate::multi::ahead(rpc, eps, chain_id, &calls)
}

const HASHED_RECORDED: usize = 3;
const HASHED_ROUTER: usize = 4;

pub fn decode_panel_record(ret: &[u8]) -> Option<PanelRecord> {
    let w = |i: usize| ret.get(32 * i..32 * (i + 1));
    let addr = |x: &[u8]| -> Option<[u8; 20]> { x[..12].iter().all(|b| *b == 0).then(|| x[12..].try_into().ok()).flatten() };
    if ret.len() == 6 * 32 {
        return Some(PanelRecord::Hash { panel_hash: w(0)?.try_into().ok()?, expires: small(w(2)?)?, router: addr(w(HASHED_ROUTER)?)?, recorded: small(w(HASHED_RECORDED)?)? });
    }
    let at = small(w(0)?)? as usize;
    let body = ret.get(at..)?;
    let b = |i: usize| body.get(32 * i..32 * (i + 1));
    let members_at = small(b(0)?)? as usize;
    let word: [u8; 32] = b(1)?.try_into().ok()?;
    let expires = small(b(3)?)?;
    let tail = body.get(members_at..)?;
    let n = small(tail.get(..32)?)? as usize;
    let mut members = Vec::with_capacity(n.min(1024));
    for i in 0..n {
        let m = tail.get(32 * (i + 1)..32 * (i + 2))?;
        if m[..12].iter().any(|x| *x != 0) {
            return None;
        }
        members.push(m[12..].try_into().ok()?);
    }
    Some(PanelRecord::Members { members, word, expires, router: addr(b(4)?)?, recorded: small(b(6)?)? })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngagedPanel {
    pub index: u64,
    pub members: Vec<[u8; 20]>,
    pub words: Vec<[u8; 32]>,
}

pub fn engaged_row(log: &Value) -> Option<EngagedPanel> {
    let Some(Value::Arr(topics)) = log.get("topics") else { return None };
    if topics.len() != 3 || !is_topic0(&topics[0], abi::BOOK_ENGAGED) {
        return None;
    }
    let data = log.get("data").and_then(Value::as_str).and_then(deployment::code_bytes)?;
    let w = |i: usize| data.get(32 * i..32 * (i + 1));
    let array = |at: usize| -> Option<Vec<[u8; 32]>> {
        let n = small(data.get(at..at + 32)?)? as usize;
        (0..n).map(|i| data.get(at + 32 * (i + 1)..at + 32 * (i + 2)).and_then(|x| x.try_into().ok())).collect()
    };
    let members = array(small(w(2)?)? as usize)?.into_iter().map(|m| (m[..12].iter().all(|x| *x == 0)).then(|| m[12..].try_into().ok()).flatten()).collect::<Option<Vec<[u8; 20]>>>()?;
    Some(EngagedPanel { index: small(w(0)?)?, members, words: array(small(w(3)?)? as usize)? })
}

fn engaged_filter(book: &str, root: &str, terms: &[u8; 32]) -> Option<Vec<(String, Value)>> {
    let root_topic = address_topic(root)?;
    Some(vec![
        ("address".to_string(), Value::Str(book.to_ascii_lowercase())),
        ("topics".to_string(), Value::Arr(vec![Value::Str(hexform::encode(&abi::topic0(abi::BOOK_ENGAGED))), Value::Str(root_topic), Value::Str(hexform::encode(terms))])),
    ])
}

pub fn engaged_ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, root: &str, asks: &[(&str, [u8; 32])], from_block: u64) {
    let filters: Vec<Vec<(String, Value)>> = asks.iter().filter_map(|(book, terms)| engaged_filter(book, root, terms)).collect();
    let reads: Vec<galeed_chain::logs::Ahead> = filters.iter().map(|f| galeed_chain::logs::Ahead { filter: f, subject: galeed_chain::logs::Subject::At(1), from: from_block, to: None }).collect();
    galeed_chain::logs::logs_ahead(rpc, eps, chain_id, &reads);
}

pub fn engaged(rpc: &Nodes, eps: &Endpoints, chain_id: u64, book: &str, root: &str, terms: &[u8; 32], from_block: u64) -> Result<Sourced<Vec<EngagedPanel>>, ReadError> {
    let filter = engaged_filter(book, root, terms).ok_or(ReadError::Shape { what: "engaged" })?;
    let got = galeed_chain::logs::logs(rpc, eps, chain_id, &filter, galeed_chain::logs::Subject::At(1), from_block, None, &mut |_, _| {}).map_err(|e| logs_error("engaged", e))?;
    Ok(Sourced { sourcing: got.said(), value: got.logs.iter().filter_map(engaged_row).collect() })
}

fn refused_as(e: ReadError, said: &'static str) -> ReadError {
    match e {
        ReadError::Refused { what, .. } => ReadError::Refused { what, said },
        other => other,
    }
}

pub(crate) fn eth_call(rpc: &Nodes, eps: &Endpoints, chain_id: u64, contract: &str, data: &[u8], what: &'static str) -> Result<Sourced<Vec<u8>>, ReadError> {
    called(galeed_chain::consensus::at_head(rpc, eps, chain_id, CALL_METHOD, vec![call_object(contract, data)]), what)
}

fn called(reading: galeed_chain::consensus::Reading, what: &'static str) -> Result<Sourced<Vec<u8>>, ReadError> {
    if reading.reverted() {
        return Err(ReadError::Refused { what, said: REVERTED });
    }
    if reading.reverted_by_one() {
        return Err(ReadError::Unread { what, reading: SOURCING_SINGLE.to_string(), who: reading.who_said() });
    }
    let v = sourced(reading, what)?;
    let bytes = v.value.as_str().and_then(deployment::code_bytes).ok_or(ReadError::Shape { what })?;
    Ok(Sourced { value: bytes, sourcing: v.sourcing })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_undeployed_registry_folds_to_its_own_state() {
        let e = logs_error("logs", galeed_chain::logs::LogsError::Undeployed { chain_id: 1 });
        assert_eq!(e, ReadError::Undeployed { what: "logs", chain_id: 1 });
        assert_eq!(e.face().get("error").and_then(Value::as_str), Some(galeed_chain::logs::UNDEPLOYED));
        assert!(!matches!(e, ReadError::Unread { .. }));
    }

    #[test]
    fn a_log_of_another_event_is_never_a_committed_row_or_an_anchor() {
        let t = |sig: &str| Value::Str(hexform::encode(&abi::topic0(sig)));
        let case = Value::Str(format!("0x{}", "22".repeat(32)));
        let by = Value::Str(format!("0x{}{}", "00".repeat(12), "33".repeat(20)));
        let log = |t0: Value| Value::Obj(vec![
            ("blockNumber".into(), Value::Str("0x7".into())),
            ("data".into(), Value::Str(format!("0x{}", "44".repeat(32)))),
            ("topics".into(), Value::Arr(vec![t0, case.clone(), by.clone()])),
        ]);
        assert!(committed_row(&log(t(abi::COMMITTED))).is_some());
        assert_eq!(committed_row(&log(t(abi::SEATED))), None, "别的事件同形也不成承诺");
        assert_eq!(committed_row(&log(Value::Str(hexform::encode(&abi::topic0(abi::COMMITTED)).to_ascii_uppercase().replace("0X", "0x")))).map(|r| r.3), Some(7), "topic 0 大小写不论");
        let hash = Value::Str(format!("0x{}", "55".repeat(32)));
        let anchor = |t0: Value| Value::Obj(vec![("data".into(), Value::Str("0x".into())), ("topics".into(), Value::Arr(vec![t0, by.clone(), hash.clone()]))]);
        assert!(anchored_row(&anchor(t(abi::ANCHORED))).is_some(), "携带形是锚");
        assert_eq!(anchored_row(&anchor(t(abi::COMMITTED))), None, "别的事件三位对得上也不是锚");
    }

    #[test]
    fn an_address_becomes_a_topic_with_twelve_zero_bytes() {
        let t = topic_of_address("0x1111111111111111111111111111111111111111");
        assert_eq!(t, "0x0000000000000000000000001111111111111111111111111111111111111111");
        assert_eq!(t.len(), 66);
    }

    #[test]
    fn pages_meet_end_to_end_and_every_boundary_block_is_in_exactly_one() {
        assert_eq!(page_spans(0, 16, 8), vec![(0, 7), (8, 15), (16, 16)]);
        assert_eq!(page_spans(3, 3, 10), vec![(3, 3)]);
        assert_eq!(page_spans(0, 9, 5), vec![(0, 4), (5, 9)]);
        assert!(page_spans(5, 4, 3).is_empty(), "段倒置即无页");
        assert!(page_spans(0, 9, 0).is_empty(), "页块数为零即无页");
        assert_eq!(page_spans(u64::MAX - 1, u64::MAX, 1), vec![(u64::MAX - 1, u64::MAX - 1), (u64::MAX, u64::MAX)], "顶上一块不绕回");
        let spans = page_spans(0, 100, 7);
        for b in 0..=100u64 {
            assert_eq!(spans.iter().filter(|(a, z)| *a <= b && b <= *z).count(), 1, "块 {b}");
        }
    }

    #[test]
    fn an_address_topic_is_twenty_bytes_or_nothing() {
        assert_eq!(address_topic("0xABABABABABABABABABABABABABABABABABABABAB").as_deref(), Some("0x000000000000000000000000abababababababababababababababababababab"));
        assert_eq!(address_topic("0x1234"), None);
        assert_eq!(address_topic("不是地址"), None);
    }

    fn both(ex: Vec<(&'static str, Value, Result<Value, Value>)>) -> Nodes {
        Nodes::answering("venue", &[("a", ex.clone()), ("b", ex)])
    }
    fn read(s: &str) -> Value {
        galeed::json::read_open(s.as_bytes()).unwrap()
    }
    fn two() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    #[test]
    fn a_refused_call_is_named_by_the_view_asked() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let head = ("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x9".into())));
        let token = "0xabababababababababababababababababababab";
        let call = read(&format!(r#"[{{"data":"{}","to":"{token}"}},"0x9"]"#, hexform::encode(&abi::call_words(erc20::DECIMALS, &[]))));
        let reverted = Err(read(r#"{"code":3,"message":"execution reverted","data":"0x"}"#));
        let r = both(vec![head.clone(), ("eth_call", call, reverted.clone())]);
        assert_eq!(decimals(&r, &two(), 1, token), Err(ReadError::Refused { what: erc20::DECIMALS, said: REVERTED }), "代币一问回滚,只说回滚");
        assert_eq!(refused_as(ReadError::Refused { what: "seatOf", said: REVERTED }, NO_SUCH_SEAT), ReadError::Refused { what: "seatOf", said: NO_SUCH_SEAT }, "场所视图各自命名");
        let venue = "0xcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";
        let ask = read(&format!(r#"[{{"data":"{}","to":"{venue}"}},"0x9"]"#, hexform::encode(&abi::call_outcome_of(&[1u8; 32], 0, 99, &[]))));
        let r = both(vec![head, ("eth_call", ask, reverted)]);
        assert_eq!(outcome_of(&r, &two(), 1, venue, &[1u8; 32], 0, 99, &[], 2).err(), Some(ReadError::Refused { what: "outcomeOf", said: REVERTED }), "后果视图回滚,只说回滚");
    }

    #[test]
    fn a_refused_block_is_unread_by_name_and_paging_needs_a_fixed_end() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let t0 = hexform::encode(&abi::topic0(abi::COMMITTED));
        let params = read(&format!(r#"[{{"address":"0xabababababababababababababababababababab","fromBlock":"0x7","toBlock":"0x7","topics":["{t0}",null,["0x0000000000000000000000000000000000000000000000000000000000000001"]]}}]"#));
        let r = both(vec![("eth_getLogs", params, Err(read(r#"{"code":3,"message":"x"}"#)))]);
        let by = vec!["0x0000000000000000000000000000000000000000000000000000000000000001".to_string()];
        let q = LogQuery { contract: "0xabababababababababababababababababababab", signature: abi::COMMITTED, others: &[], first: None, firsts: &[], second: &by, subject: Position::Second, from_block: 7, to_block: Some(7), page_blocks: None };
        match events(&r, &two(), 1, &q) {
            Err(ReadError::Unread { what: "logs", reading, .. }) => assert_eq!(reading, galeed_chain::consensus::SOURCING_UNAVAILABLE),
            other => panic!("{other:?}"),
        }
        let paged = LogQuery { to_block: None, page_blocks: Some(4), ..q };
        assert_eq!(events(&r, &two(), 1, &paged), Err(ReadError::Shape { what: LOGS_RANGE }), "分页要一个定死的 toBlock");
        let inverted = LogQuery { from_block: 10, to_block: Some(9), page_blocks: Some(4), ..q };
        assert_eq!(events(&r, &two(), 1, &inverted), Err(ReadError::Shape { what: LOGS_RANGE }), "段倒置不答一份没问过的空集");
    }

    #[test]
    fn a_log_that_does_not_hold_the_question_is_counted_not_handed_over() {
        let t0 = hexform::encode(&abi::topic0(abi::COMMITTED));
        let (case, by, other) = (format!("0x{}", "22".repeat(32)), format!("0x{}{}", "00".repeat(12), "33".repeat(20)), format!("0x{}{}", "00".repeat(12), "44".repeat(20)));
        let log = |at: &str, t1: &str, t2: &str| format!(r#"{{"address":"{at}","data":"0x","topics":["{t0}","{t1}","{t2}"]}}"#);
        let mine = log("0xabababababababababababababababababababab", &case, &by);
        let answers = [mine.clone(), log("0xcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd", &case, &by), log("0xabababababababababababababababababababab", &format!("0x{}", "88".repeat(32)), &by), log("0xabababababababababababababababababababab", &case, &other)].join(",");
        let params = read(&format!(r#"[{{"address":"0xabababababababababababababababababababab","fromBlock":"0x0","toBlock":"0x9","topics":["{t0}","{case}",["{by}"]]}}]"#));
        let r = both(vec![("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x9".into()))), ("eth_getLogs", params, Ok(read(&format!("[{answers}]"))))]);
        let second = vec![by.clone()];
        let q = LogQuery { contract: "0xabababababababababababababababababababab", signature: abi::COMMITTED, first: Some(&case), second: &second, ..LogQuery::default() };
        let got = events(&r, &two(), 1, &q).expect("两端点一致");
        assert_eq!(got.value.not_ours, 2, "别一合约与别一案各一条:位对不上,不交过来");
        assert_eq!(got.value.strays, 1, "别一提交人那一条在 topic 2 组外,交过去并数出来");
        assert_eq!(got.value.ours.len(), 2, "合前三位的那两条(含组外那一条)");
        assert!(holds(&galeed::json::read_open(mine.as_bytes()).expect("一条日志"), &q));
        let firsts = vec![case.clone(), format!("0x{}", "77".repeat(32))];
        let by_list = LogQuery { contract: "0xabababababababababababababababababababab", signature: abi::COMMITTED, firsts: &firsts, ..LogQuery::default() };
        let one = |l: &str| galeed::json::read_open(l.as_bytes()).expect("一条日志");
        assert!(holds(&one(&mine), &by_list), "组内的 topic 1 合");
        assert!(!holds(&one(&log("0xabababababababababababababababababababab", &format!("0x{}", "88".repeat(32)), &by)), &by_list), "组外的 topic 1 不合");
    }

    #[test]
    fn paging_asks_each_span_once_and_joins_the_answers() {
        let t0 = hexform::encode(&abi::topic0(abi::SEATED));
        let log = |n: u64| format!(r#"{{"address":"0xabababababababababababababababababababab","data":"0x{n:064x}","topics":["{t0}","0x{}{}"]}}"#, "00".repeat(12), "cc".repeat(20));
        let judge = format!("0x{}{}", "00".repeat(12), "cc".repeat(20));
        let row = |from: &str, to: &str, n: u64| ("eth_getLogs", read(&format!(r#"[{{"address":"0xabababababababababababababababababababab","fromBlock":"{from}","toBlock":"{to}","topics":["{t0}","{judge}"]}}]"#)), Ok(read(&format!("[{}]", log(n)))));
        let r = both(vec![row("0x0", "0x3", 1), row("0x4", "0x7", 2), row("0x8", "0x8", 3)]);
        let q = LogQuery { contract: "0xabababababababababababababababababababab", signature: abi::SEATED, first: Some(&judge), to_block: Some(8), page_blocks: Some(4), ..LogQuery::default() };
        let got = events(&r, &two(), 1, &q).expect("三页都答了");
        let pages: Vec<&str> = got.value.ours.iter().filter_map(|l| l.get("data").and_then(Value::as_str)).collect();
        assert_eq!(pages.len(), 3, "三页各一条,按页先后接起来");
        assert_eq!(pages[2].trim_start_matches("0x").trim_start_matches('0'), "3");
        assert_eq!(got.value.not_ours, 0);
        assert!(got.green());
    }

    #[test]
    fn a_commitment_is_read_by_the_declared_positions_and_nothing_is_guessed() {
        let case = format!("0x{}", "ca".repeat(32));
        let by = format!("0x{}{}", "00".repeat(12), "ab".repeat(20));
        let manifest = format!("0x{}", "5e".repeat(32));
        let log = |block: Value, data: &str| {
            Value::Obj(vec![
                ("topics".into(), Value::Arr(vec![Value::Str(hexform::encode(&abi::topic0(abi::COMMITTED))), Value::Str(case.clone()), Value::Str(by.clone())])),
                ("data".into(), Value::Str(data.to_string())),
                ("blockNumber".into(), block),
            ])
        };
        let got = committed_row(&log(Value::Str("0x1f".into()), &manifest)).expect("一条合规的承诺");
        assert_eq!(got, (case.clone(), format!("0x{}", "ab".repeat(20)), manifest.clone(), 31));
        assert_eq!(committed_row(&log(Value::Null, &manifest)), None, "块高读不出");
        assert_eq!(committed_row(&log(Value::Int(31), &manifest)), None, "块高不是十六进制串");
        assert_eq!(committed_row(&log(Value::Str("0x1f".into()), "0x")), None, "data 里没有清单那一字");
        let two_words = format!("{manifest}{}", "5e".repeat(32));
        assert_eq!(committed_row(&log(Value::Str("0x1f".into()), &two_words)), None, "data 多于一字");
        let mut four = log(Value::Str("0x1f".into()), &manifest);
        if let Value::Obj(m) = &mut four {
            if let Some((_, Value::Arr(t))) = m.iter_mut().find(|(k, _)| k == "topics") {
                t.push(Value::Str(format!("0x{}", "01".repeat(32))));
            }
        }
        assert_eq!(committed_row(&four), None, "topic 多于三枚");
        let mut high = log(Value::Str("0x1f".into()), &manifest);
        if let Value::Obj(m) = &mut high {
            if let Some((_, Value::Arr(t))) = m.iter_mut().find(|(k, _)| k == "topics") {
                t[2] = Value::Str(format!("0x{}{}", "01".repeat(12), "ab".repeat(20)));
            }
        }
        assert_eq!(committed_row(&high), None, "提交人那一字高十二字节非零");
    }

    fn w(n: u64) -> [u8; 32] {
        abi::word_u64(n)
    }

    fn wa(a: u8) -> [u8; 32] {
        abi::word(&[a; 20])
    }

    #[test]
    fn a_status_is_sixteen_words_read_as_the_draw_face_says_them() {
        let mut words = vec![w(1), w(0), w(0), w(0), w(0), w(0), w(0), w(0), w(1), w(500), w(42), w(3), [7u8; 32], w(2), wa(0xaa), wa(0)];
        let bytes: Vec<u8> = words.iter().flatten().copied().collect();
        let read = |b: &[u8]| panel_in(b, [11, 12, 14, 15]).and_then(|p| draw_said(&SIXTEEN, b, p));
        let s = read(&bytes).expect("reads");
        assert_eq!((s.phase, s.pending, s.deadline, s.draw_block, s.panel_index, s.panel_hash), (1, true, 500, 42, 3, [7u8; 32]));
        assert_eq!((s.root.as_str(), s.router.as_str()), (format!("0x{}", "aa".repeat(20)).as_str(), format!("0x{}", "00".repeat(20)).as_str()));
        words[8] = w(2);
        assert_eq!(read(&words.iter().flatten().copied().collect::<Vec<u8>>()), None, "旗字非零非一");
        assert_eq!(read(&bytes[..15 * 32]), None, "少一字");
    }

    pub(super) const SIXTEEN: DrawForm = DrawForm { words: 16, ended_from: 4, pending: 8, deadline: 9, draw_block: 10, panel: PanelAt::Words { index: 11, hash: 12, root: 14, router: 15 } };
    pub(super) const SEVENTEEN: DrawForm = DrawForm { words: 17, ended_from: 3, pending: 12, deadline: 14, draw_block: 13, panel: PanelAt::View };

    #[test]
    fn a_status_is_read_by_its_count_of_words_and_the_panel_is_asked_for_only_where_it_is_not_among_them() {
        const VENUE: &str = "0x00000000000000000000000000000000000000aa";
        let hex = |words: &[[u8; 32]]| hexform::encode(&words.concat());
        let ask = |status: String, panel: String| {
            let head = ("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x5".into())));
            let call = |data: Vec<u8>, says: String| ("eth_call", Value::Arr(vec![call_object(VENUE, &data), Value::Str("0x5".into())]), Ok(Value::Str(says)));
            let rows = vec![head, call(draw_status_call(), status), call(abi::call_words(abi::PANEL, &[]), panel)];
            let n = Nodes::answering("draw-forms", &[("a", rows.clone()), ("b", rows)]);
            let e = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
            draw_status(&n, &e, 1, VENUE, &[SIXTEEN, SEVENTEEN]).map(|s| s.value)
        };
        let mut seventeen = [w(0); 17];
        (seventeen[0], seventeen[12], seventeen[13], seventeen[14]) = (w(2), w(1), w(42), w(500));
        let panel = hex(&[wa(0xaa), w(3), [7u8; 32], w(9), wa(0xbb)]);
        let s = ask(hex(&seventeen), panel.clone()).expect("reads");
        assert_eq!((s.ended, s.pending, s.draw_block, s.deadline, s.panel_index, s.panel_hash), (false, true, 42, 500, 3, [7u8; 32]), "victim: a guild whose service contracts wait for a judge nobody draws");
        assert_eq!((s.root.as_str(), s.router.as_str()), (format!("0x{}", "aa".repeat(20)).as_str(), format!("0x{}", "bb".repeat(20)).as_str()));
        seventeen[0] = w(3);
        assert!(ask(hex(&seventeen), panel.clone()).expect("reads").ended, "its third phase is its last");
        let shape = |what: &'static str| Err(ReadError::Shape { what });
        assert_eq!(ask(hex(&seventeen), hex(&[w(0); 4])), shape("panel"), "a panel of another shape is not guessed at");
        for n in [0usize, 15, 18] {
            assert_eq!(ask(hex(&vec![w(0); n]), panel.clone()), shape("status"), "{n} words: not read, not guessed at");
        }
        let mut sixteen = vec![w(0); 16];
        (sixteen[0], sixteen[11], sixteen[12], sixteen[14]) = (w(3), w(6), [8u8; 32], wa(0xcc));
        let s = ask(hex(&sixteen), "0x".into()).expect("no question about a panel the status already holds");
        assert_eq!((s.ended, s.panel_index, s.root), (false, 6, format!("0x{}", "cc".repeat(20))));
    }

    #[test]
    fn a_panel_frozen_log_names_its_case_guild_and_panel() {
        let data: Vec<u8> = [wa(0xbb), w(5), [9u8; 32], wa(0)].iter().flatten().copied().collect();
        let log = |sig: &str, data: &[u8]| {
            Value::Obj(vec![
                ("address".to_string(), Value::Str(format!("0x{}", "cc".repeat(20)))),
                ("blockNumber".to_string(), Value::Str("0x10".to_string())),
                ("data".to_string(), Value::Str(hexform::encode(data))),
                ("topics".to_string(), Value::Arr(vec![Value::Str(hexform::encode(&abi::topic0(sig))), Value::Str(hexform::encode(&wa(0xdd)))])),
            ])
        };
        let r = frozen_row(&log(abi::PANEL_FROZEN, &data)).expect("reads");
        assert_eq!((r.case, r.block, r.guild, r.root, r.index, r.panel_hash), (format!("0x{}", "cc".repeat(20)), 16, format!("0x{}", "dd".repeat(20)), format!("0x{}", "bb".repeat(20)), 5, [9u8; 32]));
        assert_eq!(frozen_row(&log(abi::DRAW_ARMED, &data)), None, "别的事件");
        assert_eq!(frozen_row(&log(abi::PANEL_FROZEN, &data[..96])), None, "数据短");
    }

    #[test]
    fn a_panel_record_reads_in_either_shape_and_the_hash_is_over_the_two_arrays() {
        let members = [[1u8; 20], [2u8; 20]];
        let words = [[3u8; 32], [3u8; 32]];
        let hash = abi::panel_hash(&members, &words);
        assert_eq!(&abi::call_redraw(&members, &words)[4..], abi::encode_panel(&members, &words).as_slice());
        let six: Vec<u8> = [hash, [0u8; 32], w(99), w(7), wa(0), [0u8; 32]].iter().flatten().copied().collect();
        assert_eq!(decode_panel_record(&six), Some(PanelRecord::Hash { panel_hash: hash, expires: 99, router: [0u8; 20], recorded: 7 }));
        let mut fam: Vec<u8> = Vec::new();
        for x in [w(32), w(7 * 32), [3u8; 32], [0u8; 32], w(99), wa(0), [0u8; 32], w(7), w(2), abi::word(&members[0]), abi::word(&members[1])] {
            fam.extend_from_slice(&x);
        }
        assert_eq!(decode_panel_record(&fam), Some(PanelRecord::Members { members: members.to_vec(), word: [3u8; 32], expires: 99, router: [0u8; 20], recorded: 7 }));
    }

    #[test]
    fn an_engaged_log_carries_the_arrays_in_full() {
        let members = [[1u8; 20]];
        let words = [[3u8; 32]];
        let head: Vec<[u8; 32]> = vec![w(4), wa(0xee), w(8 * 32), w(8 * 32 + 64), [0u8; 32], w(99), wa(0), [0u8; 32]];
        let mut data: Vec<u8> = head.iter().flatten().copied().collect();
        data.extend_from_slice(&w(1));
        data.extend_from_slice(&abi::word(&members[0]));
        data.extend_from_slice(&w(1));
        data.extend_from_slice(&words[0]);
        let log = Value::Obj(vec![
            ("data".to_string(), Value::Str(hexform::encode(&data))),
            ("topics".to_string(), Value::Arr(vec![Value::Str(hexform::encode(&abi::topic0(abi::BOOK_ENGAGED))), Value::Str(hexform::encode(&wa(0xaa))), Value::Str(hexform::encode(&[5u8; 32]))])),
        ]);
        assert_eq!(engaged_row(&log), Some(EngagedPanel { index: 4, members: members.to_vec(), words: words.to_vec() }));
    }
}

#[cfg(test)]
mod t178_ahead_tests {
    use super::*;
    use galeed_chain::rpc::{Ask, Batched, Endpoint, Trouble};
    use galeed_chain::wire::W;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Took {
        singles: Mutex<Vec<String>>,
        batches: AtomicUsize,
    }

    struct Counting(String, Arc<Took>, &'static str);

    fn answer(m: &str, p: &Value, call: &str) -> Result<W, Trouble> {
        let text = match m {
            "eth_blockNumber" => "\"0x10\"".to_string(),
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_getCode" => "\"0x6000\"".to_string(),
            "eth_call" => format!("\"{call}\""),
            "eth_getBlockByNumber" => {
                let n = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("0x10").to_string();
                let n = if n == "latest" { "0x10".to_string() } else { n };
                format!("{{\"number\":\"{n}\",\"timestamp\":\"0x64\",\"hash\":\"0x01\"}}")
            }
            "eth_getBalance" => "\"0x100\"".to_string(),
            "eth_getTransactionCount" => "\"0x7\"".to_string(),
            _ => "null".to_string(),
        };
        galeed_chain::wire::parse(text.as_bytes()).ok_or(Trouble::Transport(galeed_chain::rpc::Broke::Short))
    }

    impl Endpoint for Counting {
        fn call(&mut self, m: &str, p: &galeed_chain::json::Value) -> Result<W, Trouble> {
            self.1.singles.lock().unwrap().push(m.to_string());
            answer(m, &galeed_chain::form::own(p.clone()), self.2)
        }
        fn call_batch(&mut self, asks: &[Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            self.1.batches.fetch_add(1, Ordering::SeqCst);
            Some(Ok(asks.iter().map(|(m, p)| Some(answer(m, &galeed_chain::form::own(p.clone()), self.2))).collect()))
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    const WORD: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";

    fn on_two(call: &'static str, work: impl FnOnce(&Nodes, &Endpoints)) -> Vec<Arc<Took>> {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let took: Vec<Arc<Took>> = vec![Arc::new(Took::default()), Arc::new(Took::default())];
        let t = took.clone();
        let nodes = Nodes::new(move |name| {
            let i = usize::from(name == "y");
            (name.to_string(), Ok(galeed_chain::endpoints::remembering(name, Box::new(Counting(name.to_string(), t[i].clone(), call)))))
        });
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["x","y"]}]}"#).unwrap();
        let _a = galeed_chain::action::open(None);
        work(&nodes, &eps);
        took
    }

    fn one_post_each(took: &[Arc<Took>], what: &str) {
        for t in took {
            let singles: Vec<String> = t.singles.lock().unwrap().iter().filter(|m| *m != "eth_blockNumber").cloned().collect();
            assert!(singles.is_empty(), "{what}: 循环里又上网 {singles:?}");
            assert_eq!(t.batches.load(Ordering::SeqCst), 1, "{what}: 每家一帖");
        }
    }

    const VENUE: &str = "0x00000000000000000000000000000000000000aa";
    const WHO: &str = "0x00000000000000000000000000000000000000bb";
    const TOKEN: &str = "0x00000000000000000000000000000000000000cc";

    type Says = std::sync::Arc<dyn Fn(&str, bool) -> Result<String, Trouble> + Send + Sync>;

    struct Book(String, Says);

    impl Endpoint for Book {
        fn call(&mut self, m: &str, p: &galeed_chain::json::Value) -> Result<W, Trouble> {
            let text = match m {
                "eth_call" => (self.1)(&self.0, galeed::json::canonical_text(&galeed_chain::form::own(p.clone())).contains(hexform::encode(&abi::selector(abi::PANEL_COUNT)).trim_start_matches("0x")))?,
                "eth_blockNumber" => "\"0x40\"".to_string(),
                "eth_chainId" => "\"0x1\"".to_string(),
                _ => "null".to_string(),
            };
            galeed_chain::wire::parse(text.as_bytes()).ok_or(Trouble::Transport(galeed_chain::rpc::Broke::Short))
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    fn counted(tag: &str, says: impl Fn(&str, bool) -> Result<String, Trouble> + Send + Sync + 'static) -> Result<Sourced<u64>, ReadError> {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let says: Says = std::sync::Arc::new(says);
        let nodes = Nodes::new(move |name| (name.to_string(), Ok(Box::new(Book(name.to_string(), says.clone())) as Box<dyn Endpoint + Send>)));
        let eps = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":["{tag}-x","{tag}-y","{tag}-z"]}}]}}"#).as_bytes()).unwrap();
        panel_count(&nodes, &eps, 1, VENUE, WHO, &[9u8; 32])
    }

    #[test]
    fn how_many_panels_a_book_holds_is_read_whichever_way_it_is_asked_and_whatever_the_other_way_answers() {
        let word = |n: u64| format!("\"0x{n:064x}\"");
        let bare = r#"{"code":3,"message":"execution reverted"}"#;
        let odd = r#"{"code":19,"message":"Temporary internal error. Please retry"}"#;
        type Shape = (&'static str, fn(&str) -> &'static str);
        let shapes: [Shape; 5] = [
            ("quota", |n| if n.ends_with('z') { r#"{"code":-32001,"message":"You've reached the usage limit for your current plan."}"# } else { r#"{"code":3,"message":"execution reverted"}"# }),
            ("data", |_| r#"{"code":3,"message":"execution reverted","data":"0x"}"#),
            ("bare", |_| r#"{"code":3,"message":"execution reverted"}"#),
            ("oneodd", |n| if n.ends_with('z') { r#"{"code":19,"message":"Temporary internal error. Please retry"}"# } else { r#"{"code":3,"message":"execution reverted"}"# }),
            ("onlyone", |n| if n.ends_with('x') { r#"{"code":3,"message":"execution reverted"}"# } else { r#"{"code":-32005,"message":"rate limit exceeded"}"# }),
        ];
        let mut wrong: Vec<String> = Vec::new();
        for (tag, says) in shapes {
            let got = counted(tag, move |name, newer| if newer { Err(Trouble::Node(says(name).to_string())) } else { Ok(word(2)) });
            wrong.extend((got.as_ref().map(|c| c.value) != Ok(2)).then(|| format!("{tag}: {got:?}")));
            let got = counted(&format!("{tag}-new"), move |name, newer| if newer { Ok(word(3)) } else { Err(Trouble::Node(says(name).to_string())) });
            assert_eq!(got.map(|c| c.value), Ok(3), "the other kind of book: {tag}");
        }
        assert!(wrong.is_empty(), "victim: a guild that can never engage on a network whose nodes word a revert another way: {wrong:#?}");
        let neither = counted("neither", move |_, _| Err(Trouble::Node(odd.to_string())));
        assert!(matches!(&neither, Err(ReadError::Unread { who, .. }) if who.iter().any(|(_, w)| w.contains("Temporary internal error"))), "read neither way: unread, in the nodes' own words: {neither:?}");
        assert_eq!(counted("gone", move |_, _| Err(Trouble::Node(bare.to_string()))).map(|c| c.value), Err(ReadError::Refused { what: "count", said: REVERTED }), "refused both ways: not a panel book");
    }

    #[test]
    fn calls_read_together_are_not_asked_again_one_by_one() {
        let case = [7u8; 32];
        let took = on_two(WORD, |n, e| {
            let faces: Vec<(String, [u8; 32], u64)> = (0..5).map(|s| (VENUE.to_string(), case, s)).collect();
            faces_together(n, e, 1, &faces);
            for (c, k, s) in &faces {
                let _ = seat_of(n, e, 1, c, k, *s);
            }
        });
        one_post_each(&took, "seatOf");
        let decl = ViewDecl { function: "capOf".into(), input: ViewInput::CaseSeat, returns: "(uint256)".into(), label: "cap".into() };
        let took = on_two(WORD, |n, e| {
            let views: Vec<(String, Vec<u8>)> = (0..3).map(|s| (VENUE.to_string(), declared_call(&decl, &ViewArgs { case_id: &case, seat: s, guild: None }).unwrap())).collect();
            types_and_views_together(n, e, 1, &[VENUE.to_string()], &views);
            let _ = type_strings(n, e, 1, VENUE);
            for s in 0..3 {
                let _ = declared_view(n, e, 1, VENUE, &decl, &case, s);
            }
        });
        one_post_each(&took, "quoteType/extraType/declaredView");
        let took = on_two(WORD, |n, e| {
            let accounts: Vec<(String, String, String)> = (0..4).map(|i| (format!("0x{:040x}", 0xa0 + i), WHO.to_string(), TOKEN.to_string())).collect();
            accounts_together(n, e, 1, &accounts);
            for (c, w, t) in &accounts {
                let _ = account_of(n, e, 1, c, w, t);
            }
        });
        one_post_each(&took, "accountOf");
        let took = on_two(WORD, |n, e| {
            let cases: Vec<String> = (0..4).map(|i| format!("0x{:040x}", 0xd0 + i)).collect();
            statuses_together(n, e, 1, &cases);
            for c in &cases {
                let _ = draw_status(n, e, 1, c, &[super::tests::SIXTEEN]);
            }
        });
        one_post_each(&took, "status");
    }

    #[test]
    fn codes_read_together_are_not_asked_again_one_by_one() {
        let took = on_two(WORD, |n, e| {
            let ats: Vec<String> = (0..4).map(|i| format!("0x{:040x}", 0xe0 + i)).collect();
            crate::deployment::codes_ahead(n, e, 1, &ats);
            for a in &ats {
                let _ = crate::deployment::recognise(n, e, 1, a, "");
            }
        });
        one_post_each(&took, "eth_getCode");
    }

    #[test]
    fn block_moments_read_together_are_not_asked_again_one_by_one() {
        let took = on_two(WORD, |n, e| {
            let blocks = [3u64, 5, 9];
            galeed_chain::chaintime::times_ahead(n, e, 1, &blocks);
            for b in blocks {
                assert_eq!(galeed_chain::chaintime::block_time(n, e, 1, b).seconds, Some(100));
            }
        });
        one_post_each(&took, "eth_getBlockByNumber");
    }

    #[test]
    fn a_second_action_in_one_process_still_asks_its_layer_together() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let took: Vec<Arc<Took>> = vec![Arc::new(Took::default()), Arc::new(Took::default())];
        let t = took.clone();
        let nodes = Nodes::new(move |name| {
            let i = usize::from(name == "y");
            (name.to_string(), Ok(galeed_chain::endpoints::remembering(name, Box::new(Counting(name.to_string(), t[i].clone(), WORD)))))
        });
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["x","y"]}]}"#).unwrap();
        let latest = Value::Arr(vec![Value::Str(WHO.into()), Value::Str("latest".into())]);
        let pending = Value::Arr(vec![Value::Str(WHO.into()), Value::Str("pending".into())]);
        for _ in 0..2 {
            let _a = galeed_chain::action::open(None);
            n_layer(&nodes, &eps, &latest, &pending);
        }
        for t in &took {
            assert_eq!(t.batches.load(Ordering::SeqCst), 2, "两个动作各一帖");
            assert!(!t.singles.lock().unwrap().iter().any(|m| m == "eth_getBalance" || m == "eth_getTransactionCount"));
        }
    }

    fn n_layer(n: &Nodes, e: &Endpoints, latest: &Value, pending: &Value) {
        n.ask_layer(e.of(1), &[("eth_getBalance".into(), latest.clone()), ("eth_getTransactionCount".into(), pending.clone())]);
        let _ = galeed_chain::settle::first_answer(n, e, 1, "eth_getBalance", latest);
        let _ = galeed_chain::consensus::load_bearing(n, e, 1, "eth_getTransactionCount", pending);
    }

    #[test]
    fn a_layer_hands_each_answer_back_once_to_where_it_is_read() {
        let latest = Value::Arr(vec![Value::Str(WHO.into()), Value::Str("latest".into())]);
        let pending = Value::Arr(vec![Value::Str(WHO.into()), Value::Str("pending".into())]);
        let took = on_two(WORD, |n, e| {
            n.ask_layer(e.of(1), &[("eth_getBalance".into(), latest.clone()), ("eth_getTransactionCount".into(), pending.clone()), galeed_chain::chaintime::latest_ask()]);
            assert_eq!(galeed_chain::settle::first_answer(n, e, 1, "eth_getBalance", &latest).unwrap(), Value::Str("0x100".into()));
            assert!(galeed_chain::consensus::load_bearing(n, e, 1, "eth_getTransactionCount", &pending).green());
            assert_eq!(galeed_chain::chaintime::chain_time(n, e, 1).seconds, Some(100));
        });
        one_post_each(&took, "layer");
        let took = on_two(WORD, |n, e| {
            n.ask_layer(e.of(1), &[("eth_getBalance".into(), latest.clone()), ("eth_getTransactionCount".into(), pending.clone())]);
            let _ = galeed_chain::consensus::load_bearing(n, e, 1, "eth_getTransactionCount", &pending);
            galeed_chain::phase::sent();
            let _ = galeed_chain::consensus::load_bearing(n, e, 1, "eth_getTransactionCount", &pending);
        });
        for t in &took {
            assert_eq!(t.singles.lock().unwrap().iter().filter(|m| *m == "eth_getTransactionCount").count(), 1, "交还的答只取一次,再问即上网");
        }
    }
}

#[cfg(test)]
mod held_tests {
    use super::*;

    const JUDGE: &str = "0x1111111111111111111111111111111111111111";
    const LOGIC: &str = "aabe2b547b555d08c26ad09cec4d9436bd5c2f80";
    const CASE: [u8; 32] = [0xca; 32];

    fn proxy() -> String {
        format!("0x363d3d373d3d3d363d73{LOGIC}5af43d82803e903d91602b57fd5bf3")
    }

    fn at(b: &str) -> String {
        format!("0x{}", b.repeat(20))
    }

    fn log(address: &str, topics: &[String], data: &str) -> Value {
        Value::Obj(vec![
            ("address".into(), Value::Str(address.into())),
            ("blockNumber".into(), Value::Str("0x5".into())),
            ("data".into(), Value::Str(data.into())),
            ("topics".into(), Value::Arr(topics.iter().map(|t| Value::Str(t.clone())).collect())),
        ])
    }

    fn face(judge: &str) -> String {
        let w = |n: u64| hexform::encode(&abi::word_u64(n))[2..].to_string();
        let mut out = vec![w(32), topic_of_address(judge)[2..].to_string(), "11".repeat(32), "22".repeat(32), "33".repeat(32)];
        out.extend([1u64, 0, 1, 0, 3, 0, 2].map(w));
        out.push(topic_of_address(&at("cc"))[2..].to_string());
        out.extend([5_000u64, 0, 0, 16 * 32, 0].map(w));
        format!("0x{}", out.concat())
    }

    type Said = Vec<(&'static str, Value, Result<Value, Value>)>;

    fn on(tag: &str, both: &Said) -> (Nodes, Endpoints) {
        let per: Vec<(&str, Vec<(&str, Value, Result<Value, Value>)>)> = ["a", "b"].iter().map(|n| (*n, both.clone())).collect();
        (Nodes::answering(tag, &per), Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap())
    }

    fn text(s: &str) -> Value {
        Value::Str(s.into())
    }

    fn found(tag: &str, only: Option<&str>) -> Discovered {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let seated = |a: &str, data: &str| log(a, &[seated_topic0(), topic_of_address(JUDGE), hexform::encode(&CASE)], data);
        let zero = format!("0x{}", "0".repeat(64));
        let emitters = [("f1", zero.as_str()), ("a1", &zero), ("c1", &zero), ("b1", &zero), ("d1", &zero), ("e1", "0x00")];
        let logs: Vec<Value> = emitters.iter().map(|(b, d)| seated(&at(b), d)).filter(|l| only.is_none_or(|o| l.get("address").and_then(Value::as_str) == Some(o))).collect();
        let mut filter = discovery_filter(JUDGE, only);
        filter.push(("fromBlock".into(), text("0x0")));
        filter.push(("toBlock".into(), text("0x9")));
        filter.sort_by(|a, b| a.0.cmp(&b.0));
        let call = |b: &str| Value::Arr(vec![call_object(&at(b), &seat_of_call(&CASE, 0)), text("0x9")]);
        let reverted = Value::Obj(vec![("code".into(), Value::Int(3)), ("data".into(), text("0x29e8fbc5")), ("message".into(), text("execution reverted"))]);
        let broke = Value::Obj(vec![("code".into(), Value::Int(1)), ("message".into(), text("internal server fault"))]);
        let mut both: Said = vec![
            ("eth_blockNumber", Value::Arr(vec![]), Ok(text("0x9"))),
            ("eth_getLogs", Value::Arr(vec![Value::Obj(filter)]), Ok(Value::Arr(logs))),
            ("eth_call", call("f1"), Err(reverted)),
            ("eth_call", call("a1"), Ok(text(&face(JUDGE)))),
            ("eth_call", call("c1"), Err(broke)),
            ("eth_call", call("b1"), Ok(text("0x01"))),
        ];
        for b in ["f1", "a1", "c1", "b1", "e1"] {
            both.push(("eth_getCode", Value::Arr(vec![text(&at(b)), text("0x9")]), Ok(text(&proxy()))));
        }
        both.push(("eth_getCode", Value::Arr(vec![text(&at("d1")), text("0x9")]), Ok(text("0x6001"))));
        let (n, e) = on(tag, &both);
        let code = hexform::encode(&galeed::cryptox::keccak256(&hexform::decode(&proxy()).unwrap()));
        discover(&n, &e, 1, JUDGE, only, &code, 0).expect("the logs read").value
    }

    #[test]
    fn discovery_hands_out_only_the_seats_their_contracts_answer_for() {
        let d = found("held-standard", None);
        assert_eq!(d.instances.iter().map(|i| (i.address.clone(), i.face.value.judge.clone())).collect::<Vec<_>>(), [(at("a1"), JUDGE.to_string())], "the seat it reads comes with it; victim: a judge named by an account of the standard's code that is no contract of it");
        assert_eq!(d.unread.iter().map(|u| (u.address.clone(), matches!(u.why, ReadError::Shape { .. }))).collect::<Vec<_>>(), [(at("c1"), false), (at("b1"), true)], "not read, or read as nothing a seat is: owed by name");
        assert_eq!((d.malformed, d.not_ours), (1, 0), "a log that names no seat is counted, and is neither a seat nor one unread");
        let one = found("held-by-address", Some(&at("e1")));
        assert_eq!((one.instances.len(), one.malformed), (0, 1));
        let refused = found("held-by-address-refused", Some(&at("f1")));
        assert_eq!((refused.instances.len(), refused.unread.len(), refused.malformed), (0, 0, 0));
    }

    fn standing(tag: &str, code: &str, address: &str, logs: Result<Vec<Value>, Value>) -> Result<bool, ReadError> {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let filter = Value::Obj(vec![("address".into(), text(address)), ("fromBlock".into(), text("0x5")), ("toBlock".into(), text("0x5"))]);
        let both: Said = vec![("eth_blockNumber", Value::Arr(vec![]), Ok(text("0x9"))), ("eth_getCode", Value::Arr(vec![text(address), text("0x9")]), Ok(text(code))), ("eth_getLogs", Value::Arr(vec![filter]), logs.map(Value::Arr))];
        let (n, e) = on(tag, &both);
        deployment::case_stands(&n, &e, 1, address, 5)
    }

    #[test]
    fn a_case_stands_where_its_own_number_gives_its_address() {
        let init = hexform::decode(&format!("0x3d602d80600a3d3981f3{}", &proxy()[2..])).unwrap();
        let deployer: [u8; 20] = hexform::decode(&galeed_anchor::chelek::DEPLOYER.to_ascii_lowercase()).unwrap().try_into().unwrap();
        let real = hexform::encode(&galeed_anchor::deploy::create2(&deployer, &CASE, &init));
        let opened = |a: &str| vec![log(a, &[format!("0x{}", "0e".repeat(32)), topic_of_address(JUDGE)], "0x"), log(a, &[format!("0x{}", "0f".repeat(32)), hexform::encode(&CASE)], "0x")];
        assert_eq!(standing("stands", &proxy(), &real, Ok(opened(&real))), Ok(true));
        assert_eq!(standing("stands-not", &proxy(), &at("f1"), Ok(opened(&at("f1")))), Ok(false), "the same code and the same logs at an address no case number gives; victim: a guild paying the gas of its draws");
        assert_eq!(standing("stands-silent", &proxy(), &real, Ok(Vec::new())), Ok(false));
        assert_eq!(standing("stands-own-code", "0x6001", &at("d1"), Ok(Vec::new())), Ok(true), "a venue that is no copy is its own code");
        let broke = Value::Obj(vec![("code".into(), Value::Int(1)), ("message".into(), text("internal server fault"))]);
        assert!(matches!(standing("stands-unread", &proxy(), &real, Err(broke)), Err(ReadError::Unread { .. })), "not read is neither");
    }
}
