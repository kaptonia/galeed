use crate::rpc::Trouble;
use crate::endpoints::{Endpoints, Nodes};
use crate::errors::ChainError;
use crate::form::core;
use crate::judge::{self, NoReading};
use crate::judge_own::Judged;
use crate::wire::W;
use galeed::json::{self, Value};

pub const SOURCING_AGREED: &str = "agreed";
pub const SOURCING_SINGLE: &str = "single-source";
pub const SOURCING_DISAGREED: &str = "disagreed";
pub const SOURCING_UNAVAILABLE: &str = "unavailable";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Agreed { value: Value, endpoints: usize },
    SingleSource { value: Value, endpoint: String, errors: Vec<ChainError> },
    Disagreed { answers: Vec<(String, Option<Value>)> },
    Unavailable { errors: Vec<ChainError> },
}

impl Reading {
    pub fn green(&self) -> bool {
        matches!(self, Reading::Agreed { .. })
    }

    pub fn agreed_value(&self) -> Option<&Value> {
        match self {
            Reading::Agreed { value, .. } => Some(value),
            _ => None,
        }
    }

    fn reverts(&self) -> usize {
        let Reading::Unavailable { errors } = self else { return 0 };
        let refusal = |e: &ChainError| e.trouble().and_then(crate::said::refusal);
        let reverted = |e: &ChainError| e.revert.is_some() || refusal(e) == Some(crate::said::Refusal::Reverted);
        let of_this_call = |r: crate::said::Refusal| r.about_the_call() && !matches!(r, crate::said::Refusal::Coded(_));
        if errors.iter().any(|e| !reverted(e) && refusal(e).is_some_and(of_this_call)) {
            return 0;
        }
        errors.iter().filter(|e| reverted(e)).count()
    }


    pub fn reverted(&self) -> bool {
        self.reverts() >= 2
    }

    pub fn reverted_by_one(&self) -> bool {
        self.reverts() == 1
    }

    pub fn single_source_value(&self) -> Option<&Value> {
        match self {
            Reading::SingleSource { value, .. } => Some(value),
            _ => None,
        }
    }

    pub fn who(&self) -> Vec<(String, String)> {
        match self {
            Reading::Disagreed { answers } => answers.iter().map(|(e, v)| (e.clone(), v.as_ref().map(summary).unwrap_or_default())).collect(),
            _ => Vec::new(),
        }
    }

    pub fn who_said(&self) -> Vec<(String, String)> {
        match self {
            Reading::SingleSource { errors, .. } | Reading::Unavailable { errors } => errors.iter().filter(|e| !e.endpoint.is_empty()).map(|e| (named_place(&e.endpoint), e.tail())).collect(),
            _ => self.who(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Reading::Agreed { .. } => SOURCING_AGREED,
            Reading::SingleSource { .. } => SOURCING_SINGLE,
            Reading::Disagreed { .. } => SOURCING_DISAGREED,
            Reading::Unavailable { .. } => SOURCING_UNAVAILABLE,
        }
    }

    pub fn face(&self) -> Value {
        let mut m = vec![
            ("reading".to_string(), Value::Str(self.kind().to_string())),
            ("green".to_string(), Value::Bool(self.green())),
        ];
        match self {
            Reading::Agreed { value, endpoints } => {
                m.push(("endpoints".to_string(), Value::Int(*endpoints as u64)));
                m.push(("value".to_string(), value.clone()));
            }
            Reading::SingleSource { value, endpoint, .. } => {
                m.push(("endpoint".to_string(), Value::Str(endpoint.clone())));
                m.push(("singleSource".to_string(), Value::Bool(true)));
                m.push(("value".to_string(), value.clone()));
            }
            Reading::Disagreed { answers } => m.push((
                "answers".to_string(),
                Value::Arr(
                    answers
                        .iter()
                        .map(|(e, v)| {
                            let mut m = vec![("endpoint".to_string(), Value::Str(e.clone()))];
                            if let Some(v) = v {
                                m.push(("value".to_string(), v.clone()));
                            }
                            Value::Obj(m)
                        })
                        .collect(),
                ),
            )),
            Reading::Unavailable { errors } => {
                m.push(("errors".to_string(), Value::Arr(errors.iter().map(ChainError::face).collect())));
            }
        }
        Value::Obj(m)
    }
}

pub fn named_place(endpoint: &str) -> String {
    galeed_net::parse(endpoint).map_or_else(|| endpoint.to_string(), |t| t.sayable())
}

pub fn summary(v: &Value) -> String {
    let digest = || json::canonical(v).map_or_else(|_| "?".to_string(), |b| galeed::hexform::encode(&galeed::cryptox::sha256(&b))[2..14].to_string());
    match v {
        Value::Null => "null".to_string(),
        Value::Arr(a) => format!("[{}] {}", a.len(), digest()),
        Value::Str(s) if s.len() <= SUMMARY_MAX => s.clone(),
        Value::Int(_) | Value::Bool(_) => json::canonical_text(v),
        _ => digest(),
    }
}

pub const K_WHO: &str = "who";
const K_SAID: &str = "said";
const K_ENDPOINT: &str = "endpoint";

pub fn who_face(who: &[(String, String)]) -> Value {
    Value::Arr(
        who.iter()
            .map(|(e, s)| {
                let mut m = vec![(K_ENDPOINT.to_string(), Value::Str(e.clone()))];
                if !s.is_empty() {
                    m.push((K_SAID.to_string(), Value::Str(s.clone())));
                }
                Value::Obj(m)
            })
            .collect(),
    )
}

pub fn who_in(face: &Value) -> Vec<(String, String)> {
    let pairs = |a: &[Value], said: &dyn Fn(&Value) -> Option<String>| -> Vec<(String, String)> {
        a.iter().filter_map(|x| Some((x.get(K_ENDPOINT)?.as_str()?.to_string(), said(x).unwrap_or_default()))).collect()
    };
    if let Some(Value::Arr(a)) = face.get(K_WHO) {
        return pairs(a, &|x| x.get(K_SAID).and_then(Value::as_str).map(str::to_string));
    }
    if face.get("reading").and_then(Value::as_str) == Some(SOURCING_DISAGREED) {
        if let Some(Value::Arr(a)) = face.get("answers") {
            return pairs(a, &|x| x.get("value").map(summary));
        }
    }
    match face {
        Value::Obj(m) => m.iter().map(|(_, v)| who_in(v)).find(|w| !w.is_empty()).unwrap_or_default(),
        Value::Arr(a) => a.iter().map(who_in).find(|w| !w.is_empty()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub const SUMMARY_MAX: usize = 66;

pub fn load_bearing(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: &Value) -> Reading {
    galeed::marks::mark(galeed::marks::Feature::A5);
    if method == HEAD_METHOD && (crate::phase::landed_at(chain_id).is_some() || floor_here(nodes, eps, chain_id).is_some()) {
        return match head_block(nodes, eps, chain_id) {
            Ok((_, r)) => r,
            Err(e) => e.reading(),
        };
    }
    let params = &crate::phase::pinned(chain_id, params);
    if let Some(r) = crate::phase::kept(nodes, eps, chain_id, method, params) {
        return r;
    }
    let urls = eps.of(chain_id);
    let reading = if urls.is_empty() { Reading::Unavailable { errors: vec![ChainError::no_endpoint(chain_id)] } } else { judged(nodes, urls, chain_id, method, params, None) };
    crate::phase::keep(nodes, eps, chain_id, method, params, &reading);
    reading
}

pub fn receipt_logged(nodes: &Nodes, eps: &Endpoints, chain_id: u64, tx: &str, block: u64) -> Reading {
    galeed::marks::mark(galeed::marks::Feature::A5);
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return Reading::Unavailable { errors: vec![ChainError::no_endpoint(chain_id)] };
    }
    let stood = |u: &&String| {
        let place = nodes.place(u);
        nodes.left(u).is_none() && crate::phase::passed_over(&place).is_some() && line_of(&place).is_none_or(|l| l.fits())
    };
    let passed: Vec<String> = urls.iter().filter(stood).cloned().collect();
    judged(nodes, urls, chain_id, RECEIPT_METHOD, &Value::Arr(vec![Value::Str(tx.to_ascii_lowercase())]), Some(&Logged { block, passed }))
}

struct Logged {
    block: u64,
    passed: Vec<String>,
}

pub const BEHIND_PAUSES: [std::time::Duration; 6] = [
    std::time::Duration::from_millis(250),
    std::time::Duration::from_millis(500),
    std::time::Duration::from_secs(1),
    std::time::Duration::from_secs(2),
    std::time::Duration::from_secs(4),
    std::time::Duration::from_secs(8),
];

const TX_METHOD: &str = "eth_getTransactionByHash";
const RECEIPT_METHOD: &str = "eth_getTransactionReceipt";

type Answer = (String, Result<W, Trouble>);

fn receipts_not_kept(nodes: &Nodes, chain_id: u64, answers: &mut [Answer], not_yet: &[String]) -> bool {
    let Some(block) = answers.iter().filter_map(|(_, a)| crate::wire::value_of(&a.as_ref().ok()?.member("blockNumber").cloned()?)?.as_str().and_then(crate::chaintime::hex_quantity)).max() else { return false };
    let margin = crate::settled::margin_of(chain_id);
    let mut any = false;
    for (u, a) in answers.iter_mut().filter(|(u, a)| not_yet.contains(u) && matches!(a, Ok(w) if w.is_null())) {
        if crate::patience::well_past(&mut nodes.node(u), block, margin) {
            *a = Err(Trouble::Transport(crate::rpc::Broke::ReceiptNotKept { node: galeed_net::sayable(u), block }));
            any = true;
        }
    }
    any
}

fn apart_by_block_hash_alone(answers: &[Answer]) -> bool {
    let facts: Vec<&str> = crate::judge_own::RECEIPT_FACTS.iter().copied().filter(|f| *f != "blockHash").collect();
    let mut said = answers.iter().filter_map(|(_, a)| a.as_ref().ok()).filter(|w| !w.is_null()).map(|w| crate::wire::write(&crate::judge_own::project(w, &facts)));
    said.next().is_some_and(|first| said.all(|w| w == first))
}

fn receipts_anew(nodes: &Nodes, params: &Value, answers: &[Answer]) {
    let Some(tx) = params.as_arr().and_then(|a| a.first()).and_then(Value::as_str).and_then(galeed::hexform::decode).and_then(|b| <[u8; 32]>::try_from(b).ok()) else { return };
    for (u, _) in answers.iter().filter(|(_, a)| matches!(a, Ok(w) if !w.is_null())) {
        let _ = crate::action::receipt_anew(&mut nodes.node(u), &tx);
    }
}

fn aside_alone(answers: &[Answer], aside: &[Answer], method: &str, params: &Value) -> Option<Reading> {
    if answers.iter().any(|(_, a)| a.is_ok()) || !aside.iter().any(|(_, a)| a.is_ok()) {
        return None;
    }
    let j = crate::judge_own::judge(method, params, aside.to_vec()).ok()?;
    let endpoint = j.sources.first().cloned().unwrap_or_default();
    let errors = answers.iter().filter_map(|(u, a)| a.as_ref().err().map(|t| ChainError::of(u, judge::Missing::Trouble(t.clone())))).collect();
    Some(Reading::SingleSource { value: j.value, endpoint, errors })
}

fn without_none(answers: Vec<Answer>, block: u64) -> Vec<Answer> {
    answers
        .into_iter()
        .map(|(u, a)| match a {
            Ok(w) if w.is_null() => {
                let node = galeed_net::sayable(&u);
                (u, Err(Trouble::Transport(crate::rpc::Broke::ReceiptNotKept { node, block })))
            }
            a => (u, a),
        })
        .collect()
}

fn of_logged(nodes: &Nodes, params: &Value, logged: &Logged, answers: Vec<Answer>, aside: Vec<Answer>) -> Reading {
    let block = logged.block;
    let mut answers = without_none(answers, block);
    let aside = without_none(aside, block);
    if !answers.iter().chain(&aside).any(|(_, a)| a.is_ok()) {
        for (u, a) in answers.iter_mut().filter(|(u, _)| logged.passed.contains(u)) {
            *a = crate::patience::ask(&mut nodes.node(u), RECEIPT_METHOD, &core(params));
        }
        answers = without_none(answers, block);
    }
    if let Some(r) = aside_alone(&answers, &aside, RECEIPT_METHOD, params) {
        return r;
    }
    match crate::judge_own::judge(RECEIPT_METHOD, params, answers.clone()) {
        Ok(j) => reading_of(j),
        Err(NoReading::NoneAnswered(missing)) => Reading::Unavailable { errors: missing.into_iter().map(|(u, m)| ChainError::of(&u, m)).collect() },
        Err(_) => split(RECEIPT_METHOD, params, answers),
    }
}

fn judged(nodes: &Nodes, urls: &[String], chain_id: u64, method: &str, params: &Value, logged: Option<&Logged>) -> Reading {
    let split_pauses = crate::judge_own::not_yet_pauses();
    let behind_pauses = &split_pauses;
    let mut round = 0usize;
    let mut last = false;
    loop {
        let all = nodes.ask(urls, method, params);
        let (mut answers, aside): (Vec<_>, Vec<_>) = all.into_iter().partition(|(u, _)| !unheard(&nodes.place(u)));
        for (u, _) in &aside {
            crate::fates::out(&nodes.place(u), &chain_pending());
        }
        if let Some(r) = aside_alone(&answers, &aside, method, params).filter(|r| logged.is_none() || r.single_source_value() != Some(&Value::Null)) {
            return r;
        }
        let mut judged = crate::judge_own::judge(method, params, answers.clone());
        if let Err(NoReading::NotYet { not_yet, .. }) = &judged {
            if method == RECEIPT_METHOD {
                let not_yet = not_yet.clone();
                if receipts_not_kept(nodes, chain_id, &mut answers, &not_yet) {
                    judged = crate::judge_own::judge(method, params, answers.clone());
                }
            } else if !judge::NOT_YET_METHODS.contains(&method) {
                if last || round >= split_pauses.len() {
                    judged = crate::judge_own::judge_settled(method, params, answers.clone());
                } else if not_yet.iter().all(|u| crate::patience::past_it(&mut nodes.node(u), method, &core(params))) {
                    last = true;
                    continue;
                }
            }
        }
        if let Some(logged) = logged {
            let none = match &judged {
                Ok(j) => j.value == Value::Null,
                Err(NoReading::NotYet { .. }) => round >= split_pauses.len(),
                Err(NoReading::NoneAnswered(_)) => true,
                Err(NoReading::Differ(_)) => false,
            };
            if none {
                return of_logged(nodes, params, logged, answers, aside);
            }
        }
        match judged {
            Ok(j) if method == TX_METHOD && j.value == Value::Null && round < behind_pauses.len() => {
                crate::action::step_aside(behind_pauses[round]);
                round += 1;
            }
            Ok(j) => return reading_of(j),
            Err(NoReading::NotYet { .. }) if round < split_pauses.len() => {
                crate::action::step_aside(split_pauses[round]);
                round += 1;
            }
            Err(NoReading::NotYet { .. }) => return split(method, params, answers),
            Err(NoReading::Differ(_)) if method == RECEIPT_METHOD && round < split_pauses.len() && apart_by_block_hash_alone(&answers) => {
                crate::action::step_aside(split_pauses[round]);
                round += 1;
                receipts_anew(nodes, params, &answers);
            }
            Err(NoReading::Differ(_)) => return split(method, params, answers),
            Err(NoReading::NoneAnswered(missing)) => return Reading::Unavailable { errors: missing.into_iter().map(|(u, m)| ChainError::of(&u, m)).collect() },
        }
    }
}


fn reading_of(j: Judged) -> Reading {
    if j.single_source {
        let endpoint = j.sources.first().cloned().unwrap_or_default();
        return Reading::SingleSource { value: j.value, endpoint, errors: j.missing.into_iter().map(|(u, m)| ChainError::of(&u, m)).collect() };
    }
    Reading::Agreed { value: j.value, endpoints: j.sources.len() }
}

fn split(method: &str, params: &Value, answers: Vec<(String, Result<W, Trouble>)>) -> Reading {
    let answers = answers.into_iter().filter_map(|(u, got)| Some((u, Some(crate::judge_own::read_as_decided(method, params, &got.ok()?)?)))).collect();
    Reading::Disagreed { answers }
}

pub const HEAD_METHOD: &str = "eth_blockNumber";

pub const MAX_HEAD_LAG: u64 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoHead {
    Behind { node: String, by: u64, high: u64 },
    Unread(Reading),
}

pub fn head_block(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> Result<(u64, Reading), NoHead> {
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return Err(NoHead::Unread(Reading::Unavailable { errors: vec![ChainError::no_endpoint(chain_id)] }));
    }
    let empty = Value::Arr(Vec::new());
    let pin = crate::phase::landed_at(chain_id);
    let floor = pin.into_iter().chain(floor_here(nodes, eps, chain_id)).max();
    let mut answers = nodes.ask_at(urls, HEAD_METHOD, &empty, floor);
    if let Some(f) = floor {
        caught_up(nodes, f, &mut answers);
    }
    if let Some(b) = pin {
        return match crate::judge_own::judge(HEAD_METHOD, &empty, answers) {
            Ok(j) => Ok((b, reading_of(Judged { value: block_tag(b), ..j }))),
            Err(NoReading::NoneAnswered(missing)) => Err(NoHead::Unread(Reading::Unavailable { errors: missing.into_iter().map(|(u, m)| ChainError::of(&u, m)).collect() })),
            Err(_) => Err(NoHead::Unread(Reading::Unavailable { errors: Vec::new() })),
        };
    }
    let heights: Vec<(String, u64)> = answers
        .iter()
        .filter_map(|(u, a)| a.as_ref().ok().and_then(|w| crate::judge_own::read_as_decided(HEAD_METHOD, &empty, w)).and_then(|v| v.as_str().and_then(crate::chaintime::hex_quantity)).map(|n| (u.clone(), n)))
        .collect();
    match crate::judge_own::judge(HEAD_METHOD, &empty, answers) {
        Ok(j) => {
            let low = crate::judge::reached(&heights).map(|(i, h)| (&heights[i].0, h));
            let high = heights.iter().map(|(_, h)| *h).max();
            if let (Some((low_at, low)), Some(high)) = (low, high) {
                if lagging(high - low) {
                    return Err(NoHead::Behind { node: low_at.clone(), by: high - low, high });
                }
            }
            let n = j.value.as_str().and_then(crate::chaintime::hex_quantity);
            match n {
                Some(n) => Ok((n, reading_of(j))),
                None => Err(NoHead::Unread(reading_of(j))),
            }
        }
        Err(NoReading::NoneAnswered(missing)) => Err(NoHead::Unread(Reading::Unavailable { errors: missing.into_iter().map(|(u, m)| ChainError::of(&u, m)).collect() })),
        Err(_) => Err(NoHead::Unread(Reading::Unavailable { errors: Vec::new() })),
    }
}

fn floor_here(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> Option<u64> {
    let places: Vec<String> = eps.of(chain_id).iter().map(|u| nodes.place(u)).collect();
    crate::phase::floor(chain_id, &places)
}

fn caught_up(nodes: &Nodes, block: u64, answers: &mut [(String, Result<W, Trouble>)]) {
    let empty = Value::Arr(Vec::new());
    let height = |a: &Result<W, Trouble>| a.as_ref().ok().and_then(|w| crate::judge_own::read_as_decided(HEAD_METHOD, &empty, w)).and_then(|v| v.as_str().and_then(crate::chaintime::hex_quantity));
    let below = |answers: &[(String, Result<W, Trouble>)]| -> Vec<usize> { answers.iter().enumerate().filter(|(_, (_, a))| height(a).is_some_and(|h| h < block)).map(|(i, _)| i).collect() };
    let places = |answers: &[(String, Result<W, Trouble>)]| -> Vec<(String, u64)> { answers.iter().filter_map(|(n, a)| height(a).map(|h| (nodes.place(n), h))).collect() };
    let reached = |answers: &[(String, Result<W, Trouble>)]| crate::judge::reached(&places(answers)).is_some_and(|(_, h)| h >= block);
    for pause in BEHIND_PAUSES {
        let behind = below(answers);
        if behind.is_empty() || reached(answers) {
            break;
        }
        let names: Vec<String> = behind.iter().map(|i| answers[*i].0.clone()).collect();
        let again = head_again(nodes, &names, pause);
        for i in behind {
            if let Some((_, a)) = again.iter().find(|(n, _)| *n == answers[i].0) {
                answers[i].1 = a.clone();
            }
        }
    }
    let any_reached = answers.iter().any(|(_, a)| height(a).is_some_and(|h| h >= block));
    for i in below(answers) {
        let t = Trouble::Transport(crate::rpc::Broke::HeadBehind { node: galeed_net::sayable(&answers[i].0), block });
        if any_reached {
            nodes.heard(&answers[i].0, HEAD_METHOD, &Err(t.clone()));
        }
        answers[i].1 = Err(t);
    }
}

pub fn head_again(nodes: &Nodes, names: &[String], pause: std::time::Duration) -> Vec<(String, Result<W, Trouble>)> {
    crate::action::after_a_beat(crate::patience::waited(pause), || nodes.ask_every(names, HEAD_METHOD, &Value::Arr(Vec::new())))
}


impl NoHead {
    pub fn reading(self) -> Reading {
        match self {
            NoHead::Behind { node, by, high } => Reading::Unavailable { errors: vec![ChainError { endpoint: node, why: crate::errors::Why::Behind { by, high }, revert: None }] },
            NoHead::Unread(r) => r,
        }
    }
}

pub fn head_reached(nodes: &Nodes, eps: &Endpoints, chain_id: u64, block: u64) -> Option<u64> {
    let (urls, empty) = (eps.of(chain_id), Value::Arr(Vec::new()));
    let mut answers = nodes.ask_at(urls, HEAD_METHOD, &empty, Some(block));
    caught_up(nodes, block, &mut answers);
    let height = |a: &Result<W, Trouble>| a.as_ref().ok().and_then(|w| crate::judge_own::read_as_decided(HEAD_METHOD, &empty, w)).and_then(|v| v.as_str().and_then(crate::chaintime::hex_quantity));
    let places = |of: Vec<&String>| of.into_iter().map(|u| nodes.place(u)).collect::<std::collections::BTreeSet<String>>().len();
    let there = places(answers.iter().filter(|(_, a)| height(a).is_some_and(|h| h >= block)).map(|(u, _)| u).collect());
    (there > 0 && there >= places(urls.iter().collect()).min(2)).then_some(block)
}

pub fn at_head(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: Vec<Value>) -> Reading {
    match head_block(nodes, eps, chain_id) {
        Ok((head, _)) => {
            let mut p = params;
            p.push(block_tag(head));
            let p = Value::Arr(p);
            let mut reading = load_bearing(nodes, eps, chain_id, method, &p);
            for pause in BEHIND_PAUSES {
                if !pinned_behind(nodes, method, &p, &reading) {
                    break;
                }
                crate::action::step_aside(crate::patience::waited(pause));
                reading = load_bearing(nodes, eps, chain_id, method, &p);
            }
            reading
        }
        Err(e) => e.reading(),
    }
}

fn pinned_behind(nodes: &Nodes, method: &str, params: &Value, reading: &Reading) -> bool {
    match reading {
        Reading::SingleSource { errors, .. } => !errors.is_empty() && errors.iter().all(|e| e.trouble().is_some_and(crate::said::block_not_there) && crate::patience::past_it(&mut nodes.node(&e.endpoint), method, &core(params))),
        _ => false,
    }
}

pub fn pinned_wait_most() -> std::time::Duration {
    BEHIND_PAUSES.iter().sum()
}

fn lagging(gap: u64) -> bool {
    gap > MAX_HEAD_LAG
}


pub fn block_tag(n: u64) -> Value {
    Value::Str(format!("0x{n:x}"))
}

static SERVES: std::sync::Mutex<std::collections::BTreeMap<String, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

static ASKED: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub const CHAIN_ID_METHOD: &str = "eth_chainId";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Served {
    Said(u64),
    Silent(Trouble),
    Pending,
}

impl Served {
    pub fn chain(&self) -> Option<u64> {
        match self {
            Served::Said(c) => Some(*c),
            _ => None,
        }
    }
}

const CHAIN_NOT_IN: &str = "节点尚未返回链号";

pub fn chain_pending() -> Trouble {
    Trouble::Transport(crate::rpc::Broke::Said(CHAIN_NOT_IN.to_string()))
}

pub struct Line {
    want: Option<u64>,
    run: u64,
    state: std::sync::Mutex<Asked>,
    came: std::sync::Condvar,
    early: std::sync::atomic::AtomicUsize,
}

pub struct Early(std::sync::Arc<Line>);

impl Drop for Early {
    fn drop(&mut self) {
        self.0.early.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[derive(Clone)]
enum Asked {
    Out,
    Open,
    In(Result<u64, Trouble>),
}

impl Asked {
    fn again(&self) -> bool {
        match self {
            Asked::Open => true,
            Asked::In(Err(t)) => crate::oneread::passes_over(CHAIN_ID_METHOD, t),
            _ => false,
        }
    }
}

impl Line {
    fn new(want: Option<u64>, run: u64) -> std::sync::Arc<Line> {
        std::sync::Arc::new(Line { want, run, state: std::sync::Mutex::new(Asked::Out), came: std::sync::Condvar::new(), early: std::sync::atomic::AtomicUsize::new(0) })
    }

    fn set(&self, to: Asked) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = to;
        self.came.notify_all();
    }

    fn now(&self) -> Option<Result<u64, Trouble>> {
        match &*self.state.lock().unwrap_or_else(|e| e.into_inner()) {
            Asked::In(r) => Some(r.clone()),
            _ => None,
        }
    }

    fn again(&self) -> bool {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).again()
    }

    pub fn asking(self: &std::sync::Arc<Line>) -> Option<Early> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*state, Asked::In(Ok(_))) {
            return None;
        }
        self.early.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Some(Early(self.clone()))
    }

    fn sound(&self) -> bool {
        matches!(self.now(), Some(Ok(_))) && self.early.load(std::sync::atomic::Ordering::SeqCst) == 0
    }

    pub fn fits(&self) -> bool {
        matches!(&*self.state.lock().unwrap_or_else(|e| e.into_inner()), Asked::In(Ok(c)) if self.want.is_none_or(|w| w == *c))
    }

    pub fn waited(&self, ep: &mut dyn crate::rpc::Endpoint) -> Result<(), Trouble> {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.again() {
            *g = Asked::Open;
        }
        let said = loop {
            match g.clone() {
                Asked::In(r) => break r,
                Asked::Out => g = self.came.wait(g).unwrap_or_else(|e| e.into_inner()),
                Asked::Open => {
                    *g = Asked::Out;
                    drop(g);
                    match chain_of(ep, self.run) {
                        Some(r) => self.set(Asked::In(r)),
                        None => {
                            self.set(Asked::Open);
                            return Err(Trouble::Transport(crate::rpc::Broke::Short));
                        }
                    }
                    g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        match said {
            Ok(c) => match self.want {
                Some(w) if w != c => Err(wrong_chain(w, c)),
                _ => Ok(()),
            },
            Err(t) if crate::oneread::passes_over(CHAIN_ID_METHOD, &t) => Err(t),
            Err(_) => Ok(()),
        }
    }
}

static LINES: std::sync::Mutex<std::collections::BTreeMap<String, std::sync::Arc<Line>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

static UNDECLARED: std::sync::Mutex<(u64, std::collections::BTreeSet<String>)> = std::sync::Mutex::new((0, std::collections::BTreeSet::new()));

pub fn undeclared(place: &str) -> bool {
    let u = UNDECLARED.lock().unwrap_or_else(|e| e.into_inner());
    u.0 == RUN.load(std::sync::atomic::Ordering::SeqCst) && u.1.contains(place)
}

static UNHEARD: std::sync::Mutex<(u64, std::collections::BTreeSet<String>)> = std::sync::Mutex::new((0, std::collections::BTreeSet::new()));

pub fn unheard(place: &str) -> bool {
    let marked = {
        let u = UNHEARD.lock().unwrap_or_else(|e| e.into_inner());
        u.0 == RUN.load(std::sync::atomic::Ordering::SeqCst) && u.1.contains(place)
    };
    marked && !line_of(place).is_some_and(|l| l.sound())
}

pub fn not_heard(place: &str) {
    let run = RUN.load(std::sync::atomic::Ordering::SeqCst);
    let mut u = UNHEARD.lock().unwrap_or_else(|e| e.into_inner());
    if u.0 != run {
        *u = (run, std::collections::BTreeSet::new());
    }
    u.1.insert(place.to_string());
}

pub fn line_of(place: &str) -> Option<std::sync::Arc<Line>> {
    LINES.lock().unwrap_or_else(|e| e.into_inner()).get(place).cloned()
}

pub fn chain_ids_for(nodes: &Nodes, names: &[String], want: Option<u64>) -> Vec<(String, Served)> {
    let known_now = || SERVES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let known = known_now();
    let mut asked: std::collections::BTreeMap<String, Served> = std::collections::BTreeMap::new();
    let mut unknown: Vec<String> = Vec::new();
    for n in names.iter().filter(|n| !known.contains_key(&nodes.place(n))) {
        match line_of(&nodes.place(n)).filter(|l| !l.again()) {
            Some(l) => {
                let s = match l.now() {
                    Some(Ok(c)) => Served::Said(c),
                    Some(Err(t)) => Served::Silent(t),
                    None => Served::Pending,
                };
                asked.insert(n.clone(), s);
            }
            None => unknown.push(n.clone()),
        }
    }
    if !unknown.is_empty() {
        let run = RUN.load(std::sync::atomic::Ordering::SeqCst);
        let channels: Vec<(String, Box<dyn crate::rpc::Endpoint + Send>, std::sync::Arc<Line>)> = nodes
            .channels(&unknown)
            .into_iter()
            .map(|(n, ep)| {
                let line = Line::new(want, run);
                LINES.lock().unwrap_or_else(|e| e.into_inner()).insert(nodes.place(&n), line.clone());
                (n, ep, line)
            })
            .collect();
        let order: Vec<String> = channels.iter().map(|(n, _, _)| n.clone()).collect();
        let places: Vec<String> = order.iter().map(|n| nodes.place(n)).collect();
        ASKED.lock().unwrap_or_else(|e| e.into_inner()).extend(places.iter().cloned());
        let before: usize = match want {
            Some(w) => names.iter().map(|n| nodes.place(n)).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|p| known.get(p) == Some(&w)).count(),
            None => 0,
        };
        let got = crate::endpoints::until_enough(
            channels,
            move |(_, mut ep, line): (String, Box<dyn crate::rpc::Endpoint + Send>, std::sync::Arc<Line>)| {
                let got = chain_of(ep.as_mut(), run);
                match &got {
                    Some(Ok(_)) => crate::fates::answered(&ep.place()),
                    Some(Err(t)) => crate::fates::heard(&ep.place(), CHAIN_ID_METHOD, &Err(t)),
                    None => {}
                }
                line.set(match &got {
                    Some(r) => Asked::In(r.clone()),
                    None => Asked::Open,
                });
                got
            },
            || Some(Err(Trouble::Transport(crate::rpc::Broke::Short))),
            |slots| match want {
                Some(w) => before + slots.iter().filter(|s| matches!(s, Some(Some(Ok(c))) if *c == w)).count() >= 2,
                None => false,
            },
            |_| false,
        );
        for (name, slot) in order.into_iter().zip(got) {
            let served = match slot.flatten() {
                Some(Ok(c)) => Served::Said(c),
                Some(Err(t)) => {
                    nodes.heard(&name, CHAIN_ID_METHOD, &Err(t.clone()));
                    Served::Silent(t)
                }
                None => {
                    let mut u = UNDECLARED.lock().unwrap_or_else(|e| e.into_inner());
                    if u.0 != run {
                        *u = (run, std::collections::BTreeSet::new());
                    }
                    u.1.insert(nodes.place(&name));
                    Served::Pending
                }
            };
            asked.insert(name, served);
        }
    }
    let known = known_now();
    let served: Vec<(String, Served)> = names
        .iter()
        .map(|n| {
            let s = match known.get(&nodes.place(n)) {
                Some(c) => Served::Said(*c),
                None => asked.get(n).cloned().unwrap_or(Served::Pending),
            };
            (n.clone(), s)
        })
        .collect();
    if let Some(w) = want {
        kept_out(nodes, &served, w);
    }
    served
}

pub fn kept_out(nodes: &Nodes, served: &[(String, Served)], chain_id: u64) {
    for (name, s) in served {
        match s {
            Served::Said(c) if *c != chain_id => crate::fates::out(&nodes.place(name), &wrong_chain(chain_id, *c)),
            Served::Silent(t) => crate::fates::out(&nodes.place(name), t),
            _ => {}
        }
    }
}

fn chain_of(ep: &mut dyn crate::rpc::Endpoint, run: u64) -> Option<Result<u64, Trouble>> {
    let empty = Value::Arr(Vec::new());
    let place = ep.place();
    if let Some(t) = crate::action::unnamed(&place) {
        return Some(Err(t));
    }
    if crate::endpoints::limited_in_action(&place, CHAIN_ID_METHOD) {
        return Some(Err(crate::endpoints::resting(&place, CHAIN_ID_METHOD).unwrap_or(Trouble::Transport(crate::rpc::Broke::Short))));
    }
    if crate::endpoints::stopped() {
        return None;
    }
    let nothing = core(&empty);
    let asks: [crate::rpc::Ask<'_>; 2] = [(CHAIN_ID_METHOD, nothing.clone()), (HEAD_METHOD, nothing.clone())];
    let got = match ep.call_batch(&asks) {
        Some(Ok(mut b)) => b.swap_remove(0).unwrap_or_else(|| Err(Trouble::NotServed(CHAIN_ID_METHOD.to_string()))),
        Some(Err(t)) if !matches!(crate::patience::class_of(&t), crate::patience::Class::RateLimited | crate::patience::Class::Timeout) => ep.call(CHAIN_ID_METHOD, &nothing),
        Some(Err(t)) => Err(t),
        None => ep.call(CHAIN_ID_METHOD, &nothing),
    };
    if matches!(got, Err(Trouble::Transport(crate::rpc::Broke::Short))) && crate::endpoints::stopped() {
        return None;
    }
    crate::action::chain_asked(&place, &got);
    if let Err(t) = &got {
        if crate::patience::class_of(t) == crate::patience::Class::RateLimited {
            crate::endpoints::note_limited(&place, CHAIN_ID_METHOD, t);
        }
    }
    let said = match got {
        Ok(w) => w,
        Err(t) => return Some(Err(t)),
    };
    let Some(id) = crate::judge_own::read_as_decided(CHAIN_ID_METHOD, &empty, &said).and_then(|v| v.as_str().and_then(crate::chaintime::hex_quantity)) else {
        return Some(Err(Trouble::Transport(crate::rpc::Broke::Short)));
    };
    if RUN.load(std::sync::atomic::Ordering::SeqCst) == run {
        SERVES.lock().unwrap_or_else(|e| e.into_inner()).insert(place, id);
    }
    Some(Ok(id))
}

pub fn chain_ids(nodes: &Nodes, names: &[String]) -> Vec<(String, Option<u64>)> {
    chain_ids_for(nodes, names, None).into_iter().map(|(n, s)| (n, s.chain())).collect()
}

pub fn served_places() -> Vec<String> {
    let mut all: std::collections::BTreeSet<String> = ASKED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    all.extend(SERVES.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned());
    all.into_iter().collect()
}

pub fn forget_serving() {
    RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    SERVES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    LINES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    UNDECLARED.lock().unwrap_or_else(|e| e.into_inner()).1.clear();
    UNHEARD.lock().unwrap_or_else(|e| e.into_inner()).1.clear();
}

const SERVES_OTHER: &str = "节点自称链";
const LISTED_FOR: &str = "列为链";

pub fn wrong_chain(want: u64, said: u64) -> Trouble {
    Trouble::Transport(crate::rpc::Broke::Said(format!("{SERVES_OTHER} {said},{LISTED_FOR} {want}")))
}

pub fn wrong_chain_of(t: &Trouble) -> Option<(u64, u64)> {
    let Trouble::Transport(crate::rpc::Broke::Said(words)) = t else { return None };
    let rest = words.strip_prefix(SERVES_OTHER)?.trim_start();
    let (said, want) = rest.split_once(',')?;
    Some((want.strip_prefix(LISTED_FOR)?.trim().parse().ok()?, said.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revert_is_the_targets_own_answer() {
        use crate::judge::Missing;
        let node = |w: &str| ChainError::of("a", Missing::Trouble(Trouble::Node(w.to_string())));
        let reverted = node(r#"{"code":3,"message":"execution reverted","data":"0x"}"#);
        let gone = ChainError::of("b", Missing::Trouble(Trouble::Transport(crate::rpc::Broke::Short)));
        let limited = node(r#"{"code":-32005,"message":"rate limit exceeded"}"#);
        let funds = node(r#"{"code":-32000,"message":"insufficient funds for gas"}"#);
        let one = |errors: Vec<ChainError>| Reading::Unavailable { errors };
        assert!(one(vec![reverted.clone(), reverted.clone()]).reverted());
        assert!(!one(vec![reverted.clone()]).reverted() && one(vec![reverted.clone()]).reverted_by_one(), "victim: one told there is no such seat on the word of a single node");
        assert!(one(vec![reverted.clone(), reverted.clone(), gone.clone()]).reverted() && one(vec![reverted.clone(), gone.clone()]).reverted_by_one(), "连不上的那一家不改结论");
        assert!(one(vec![reverted.clone(), reverted.clone(), limited]).reverted(), "限流不是对这一问的答");
        assert!(!Reading::Unavailable { errors: vec![reverted.clone(), reverted.clone(), funds] }.reverted(), "另一家对这一问另有所拒,不是回滚");
        let bare = node(r#"{"code":3,"message":"execution reverted"}"#);
        for word in [r#"{"code":-32001,"message":"You've reached the usage limit for your current plan."}"#, r#"{"code":19,"message":"Temporary internal error. Please retry"}"#, r#"{"code":-31999,"message":"words no table knows"}"#] {
            assert!(one(vec![node(word), bare.clone(), bare.clone(), bare.clone()]).reverted(), "victim: a guild that can never engage while one of its nodes is out of quota: {word}");
            assert!(one(vec![node(word), bare.clone()]).reverted_by_one(), "one node's word is still one node's");
            assert!(!one(vec![node(word)]).reverted());
        }
        assert!(!Reading::Unavailable { errors: vec![gone] }.reverted(), "只是连不上");
        assert!(!Reading::Unavailable { errors: vec![] }.reverted());
        assert!(!Reading::Agreed { value: Value::Null, endpoints: 2 }.reverted());
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    fn heads(tag: &str, a: u64, b: u64) -> Nodes {
        let head = |n: u64| (HEAD_METHOD, Value::Arr(vec![]), Ok(Value::Str(format!("0x{n:x}"))));
        Nodes::answering(tag, &[("a", vec![head(a)]), ("b", vec![head(b)])])
    }

    #[test]
    fn heads_sixty_four_apart_read_the_least_and_sixty_five_are_refused_by_name() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        assert_eq!(MAX_HEAD_LAG, 64);
        for gap in [0, 63, 64] {
            let got = head_block(&heads(&format!("lag{gap}"), 1000, 1000 + gap), &eps(), 1).map(|(n, _)| n);
            assert_eq!(got, Ok(1000), "相差 {gap}");
        }
        assert_eq!(head_block(&heads("lag65", 1065, 1000), &eps(), 1).map(|(n, _)| n), Err(NoHead::Behind { node: "b".into(), by: 65, high: 1065 }));
        match head_block(&heads("lag65r", 1065, 1000), &eps(), 1).unwrap_err().reading() {
            Reading::Unavailable { errors } => assert_eq!(errors[0].face().get(crate::errors::K_KIND).and_then(Value::as_str), Some(crate::errors::KIND_BEHIND)),
            other => panic!("{other:?}"),
        }
        assert!(matches!(head_block(&heads("none", 1, 1), &eps(), 9), Err(NoHead::Unread(Reading::Unavailable { .. }))));
    }

    #[test]
    fn a_question_at_the_head_is_pinned_at_the_least_head() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let head = |n: &str| (HEAD_METHOD, Value::Arr(vec![]), Ok(Value::Str(n.into())));
        let code = |at: &str| ("eth_getCode", Value::Arr(vec![Value::Str("0xab".into()), Value::Str(at.into())]), Ok(Value::Str("0x60".into())));
        let n = Nodes::answering("pin", &[("a", vec![head("0x9"), code("0x9")]), ("b", vec![head("0xa"), code("0x9")])]);
        let got = at_head(&n, &eps(), 1, "eth_getCode", vec![Value::Str("0xab".into())]);
        assert!(matches!(&got, Reading::Agreed { value, .. } if *value == Value::Str("0x60".into())), "{got:?}");
        let n = Nodes::answering("pin2", &[("a", vec![head("0x9"), code("latest")]), ("b", vec![head("0x9"), code("latest")])]);
        assert!(matches!(at_head(&n, &eps(), 1, "eth_getCode", vec![Value::Str("0xab".into())]), Reading::Unavailable { .. }));
    }

    struct NotYetThen {
        misses: usize,
        asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl crate::rpc::Endpoint for NotYetThen {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            if method == HEAD_METHOD {
                return Ok(crate::wire::parse(b"\"0x9\"").unwrap());
            }
            let n = self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if n < self.misses {
                return Err(Trouble::Node(r#"{"code":-32000,"message":"block not found"}"#.into()));
            }
            Ok(crate::wire::parse(b"\"0x60\"").unwrap())
        }
        fn name(&self) -> String {
            "b".into()
        }
        fn place(&self) -> String {
            "b".into()
        }
    }

    struct Steady;

    impl crate::rpc::Endpoint for Steady {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            Ok(crate::wire::parse(if method == HEAD_METHOD { b"\"0x9\"" as &[u8] } else { b"\"0x60\"" }).unwrap())
        }
        fn name(&self) -> String {
            "a".into()
        }
        fn place(&self) -> String {
            "a".into()
        }
    }

    #[test]
    fn a_pinned_block_one_node_has_not_got_yet_is_waited_for_and_one_source_still_carries_nothing() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let read = |misses: usize| {
            let run = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let seen = asked.clone();
            let n = Nodes::new(move |name| {
                let ep: Box<dyn crate::rpc::Endpoint + Send> = if name == "a" { Box::new(Steady) } else { Box::new(NotYetThen { misses, asked: seen.clone() }) };
                (format!("pinned-{run}#{name}"), Ok(ep))
            });
            (at_head(&n, &eps(), 1, "eth_getCode", vec![Value::Str("0xab".into())]), asked.load(std::sync::atomic::Ordering::SeqCst))
        };
        let (got, _) = read(4);
        assert!(matches!(&got, Reading::Agreed { value, endpoints: 2 } if *value == Value::Str("0x60".into())), "victim: one saving a registry through a node a block behind, refused at once: {got:?}");
        let (got, asked) = read(usize::MAX);
        assert!(matches!(got, Reading::SingleSource { .. }), "a node that never has the block leaves one source, never two agreeing: {got:?}");
        assert!(!got.green(), "one source carries nothing");
        assert!(asked > BEHIND_PAUSES.len(), "asked again through the wait table: {asked}");
        assert_eq!(pinned_wait_most(), std::time::Duration::from_millis(15_750), "the wait has a ceiling");
    }

    struct Climbs {
        name: &'static str,
        heads: Vec<u64>,
        asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl crate::rpc::Endpoint for Climbs {
        fn call(&mut self, _: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            let n = self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(crate::wire::parse(format!("\"0x{:x}\"", self.heads[n.min(self.heads.len() - 1)]).as_bytes()).unwrap())
        }
        fn name(&self) -> String {
            self.name.into()
        }
        fn place(&self) -> String {
            self.name.into()
        }
    }

    #[test]
    fn a_block_two_nodes_reach_a_moment_later_is_waited_for_and_one_they_never_reach_is_not_claimed() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let reached = |b: Vec<u64>, block: u64| {
            let run = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let (one, two) = (std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)), std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)));
            let n = Nodes::new(move |name| {
                let ep: Box<dyn crate::rpc::Endpoint + Send> = if name == "a" { Box::new(Climbs { name: "a", heads: vec![10], asked: one.clone() }) } else { Box::new(Climbs { name: "b", heads: b.clone(), asked: two.clone() }) };
                (format!("climbs-{run}#{name}"), Ok(ep))
            });
            head_reached(&n, &eps(), 1, block)
        };
        assert_eq!(reached(vec![9, 10], 10), Some(10), "victim: one whose scan on Base is refused because one node is a block behind");
        assert_eq!(reached(vec![9], 10), None, "a block only one node has");
        assert_eq!(reached(vec![10], 10), Some(10));
    }

    struct Down {
        asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl crate::rpc::Endpoint for Down {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            if method == HEAD_METHOD {
                return Ok(crate::wire::parse(b"\"0x9\"").unwrap());
            }
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err(Trouble::Transport(crate::rpc::Broke::Closed { node: "b".into() }))
        }
        fn name(&self) -> String {
            "b".into()
        }
        fn place(&self) -> String {
            "b".into()
        }
    }

    #[test]
    fn a_pinned_read_with_one_node_down_is_not_waited_for() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let run = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = asked.clone();
        let n = Nodes::new(move |name| {
            let ep: Box<dyn crate::rpc::Endpoint + Send> = if name == "a" { Box::new(Steady) } else { Box::new(Down { asked: seen.clone() }) };
            (format!("pinned-down-{run}#{name}"), Ok(ep))
        });
        let got = at_head(&n, &eps(), 1, "eth_getCode", vec![Value::Str("0xab".into())]);
        assert!(matches!(got, Reading::SingleSource { .. }), "{got:?}");
        let pinned_asks = asked.load(std::sync::atomic::Ordering::SeqCst);
        assert!(pinned_asks <= 2, "victim: one with a node down, every pinned read held back through the wait table: asked {pinned_asks} times");
    }

    struct Flaky {
        name: String,
        down: bool,
        head: u64,
        asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl crate::rpc::Endpoint for Flaky {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if self.down {
                return Err(Trouble::Node(r#"{"code":-32603,"message":"service temporarily unavailable"}"#.into()));
            }
            let v = if method == HEAD_METHOD { format!("\"0x{:x}\"", self.head) } else { "\"0x60\"".to_string() };
            Ok(crate::wire::parse(v.as_bytes()).unwrap())
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    fn flaky(tag: &str, down_b: bool, heads: (u64, u64)) -> (Nodes, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (b_asked, tag) = (asked.clone(), tag.to_string());
        let n = Nodes::new(move |name| {
            let (down, head, asked) = if name == "b" { (down_b, heads.1, b_asked.clone()) } else { (false, heads.0, std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0))) };
            (format!("{tag}-{name}"), Ok(Box::new(Flaky { name: name.to_string(), down, head, asked }) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        (n, asked)
    }

    #[test]
    fn a_node_that_gives_nothing_is_asked_once_more_then_passed_over_for_the_round() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let p = Value::Arr(vec![]);
        let (n, asked) = flaky("down", true, (9, 9));
        {
            let _round = crate::phase::open();
            let first = load_bearing(&n, &eps(), 1, "eth_call", &p);
            assert!(matches!(&first, Reading::SingleSource { endpoint, .. } if endpoint == "a"), "{first:?}");
            assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2, "问一次,稍等再问一次");
            let later = load_bearing(&n, &eps(), 1, "eth_getCode", &p);
            assert!(matches!(&later, Reading::SingleSource { errors, .. } if errors.len() == 1 && errors[0].endpoint == "b"), "{later:?}");
            assert!(head_block(&n, &eps(), 1).is_ok());
            assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2, "这一趟不再问它");
        }
        let _again = crate::phase::open();
        let _ = load_bearing(&n, &eps(), 1, "eth_call", &p);
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 4, "下一趟重新问");
        let (n, _) = flaky("up", false, (9, 9));
        assert!(load_bearing(&n, &eps(), 1, "eth_call", &p).green(), "两家都答照旧比对");
    }

    #[test]
    fn a_read_after_a_landed_send_waits_for_the_nodes_and_leaves_one_behind_out() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (n, _) = flaky("floor", false, (9, 8));
        let places: Vec<String> = eps().of(1).iter().map(|u| n.place(u)).collect();
        crate::phase::note_landed(1, &places, 9);
        let (h, r) = head_block(&n, &eps(), 1).expect("one node reached it");
        assert_eq!(h, 9);
        assert!(matches!(&r, Reading::SingleSource { errors, .. } if errors[0].endpoint == "b" && errors[0].tail().contains("HEAD_NOT_YET")), "{r:?}");
        let (n, _) = flaky("floor2", false, (8, 8));
        let places: Vec<String> = eps().of(1).iter().map(|u| n.place(u)).collect();
        crate::phase::note_landed(1, &places, 9);
        assert!(head_block(&n, &eps(), 1).is_err(), "没有一家到那一块:不读成旧的");
    }

    #[test]
    fn the_floor_of_a_landed_send_is_read_by_every_head_reading_by_each_place() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (n, _) = flaky("r1floor", false, (9, 8));
        let mut places: Vec<String> = eps().of(1).iter().map(|u| n.place(u)).collect();
        places.push("r1floor-gone".into());
        crate::phase::note_landed(1, &places, 9);
        let empty = Value::Arr(vec![]);
        let v = |r: &Reading| r.agreed_value().or(r.single_source_value()).cloned();
        {
            let _round = crate::phase::open();
            assert_eq!(crate::phase::landed_at(1), None, "这一趟里没有发送");
            let r = load_bearing(&n, &eps(), 1, HEAD_METHOD, &empty);
            assert_eq!(v(&r), Some(Value::Str("0x9".into())), "{r:?}");
            assert!(matches!(&r, Reading::SingleSource { errors, .. } if errors[0].endpoint == "b" && errors[0].tail().contains("HEAD_NOT_YET")), "{r:?}");
        }
        let r = load_bearing(&n, &eps(), 1, HEAD_METHOD, &empty);
        assert_eq!(v(&r), Some(Value::Str("0x9".into())), "轮外同样照下限:{r:?}");
        let (fresh, _) = flaky("r1none", false, (9, 8));
        let r = load_bearing(&fresh, &eps(), 1, HEAD_METHOD, &empty);
        assert_eq!(v(&r), Some(Value::Str("0x8".into())), "没记下限的节点照取最低:{r:?}");
    }

    #[test]
    fn a_not_yet_split_still_split_after_the_pauses_is_a_disagreement() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let q = Value::Arr(vec![Value::Str("0xab".into())]);
        let receipt = galeed::json::read_open(br#"{"blockNumber":"0x5","status":"0x1"}"#).unwrap();
        let n = Nodes::answering("split", &[("a", vec![("eth_getTransactionReceipt", q.clone(), Ok(receipt))]), ("b", vec![("eth_getTransactionReceipt", q.clone(), Ok(Value::Null))])]);
        let got = load_bearing(&n, &eps(), 1, "eth_getTransactionReceipt", &q);
        assert!(matches!(&got, Reading::Disagreed { .. }), "{got:?}");
        assert_eq!(got.who().len(), 2);
    }

    struct Keeps {
        name: String,
        asked: std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>,
    }

    impl crate::rpc::Endpoint for Keeps {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            self.asked.lock().unwrap().push((self.name.clone(), method.to_string()));
            let kind = self.name.split('-').next().unwrap_or_default();
            let receipt = |status: &str| galeed::json::read_open(format!("{{\"blockNumber\":\"0x10\",\"status\":\"{status}\"}}").as_bytes()).unwrap();
            let v = match (method, kind) {
                (RECEIPT_METHOD, "has") => receipt("0x1"),
                (TX_METHOD, "has") => galeed::json::read_open(format!(r#"{{"blockHash":"0xbb","blockNumber":"0x10","from":"0x01","hash":"0x{}","input":"0x","nonce":"0x3"}}"#, "01".repeat(32)).as_bytes()).unwrap(),
                (RECEIPT_METHOD, "other") => receipt("0x0"),
                (RECEIPT_METHOD, "refuses") => return Err(Trouble::Node(r#"{"code":-32602,"message":"Archive requests require a personal token"}"#.into())),
                (HEAD_METHOD, "pruned") => Value::Str(format!("0x{:x}", 0x10 + crate::settled::margin_of(1) + 1)),
                (HEAD_METHOD, "fresh") => Value::Str(format!("0x{:x}", 0x10 + crate::settled::margin_of(1))),
                (HEAD_METHOD, _) => return Err(Trouble::Node("busy".into())),
                _ => Value::Null,
            };
            Ok(crate::wire::written(&v))
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            format!("keeps-{}", self.name)
        }
    }

    #[test]
    fn an_old_receipt_a_node_no_longer_keeps_is_that_nodes_absence_and_a_new_one_is_waited_for() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let read = |method: &str, names: &[&str]| {
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let a = asked.clone();
            let n = Nodes::new(move |name| (format!("keeps-{name}"), Ok(Box::new(Keeps { name: name.to_string(), asked: a.clone() }) as Box<dyn crate::rpc::Endpoint + Send>)));
            let row = names.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",");
            let eps = Endpoints::from_json(format!("{{\"formatVersion\":1,\"chains\":[{{\"chainId\":1,\"endpoints\":[{row}]}}]}}").as_bytes()).unwrap();
            let r = load_bearing(&n, &eps, 1, method, &Value::Arr(vec![Value::Str(format!("0x{}", "01".repeat(32)))]));
            let times = asked.lock().unwrap().iter().filter(|(n, m)| n == names[1] && m == method).count();
            (r, times)
        };
        let rounds = 1 + judge::NOT_YET_PAUSES.len();
        let (r, times) = read(RECEIPT_METHOD, &["has-a", "pruned-b"]);
        assert!(matches!(&r, Reading::SingleSource { endpoint, errors, .. } if endpoint == "has-a" && errors.len() == 1 && errors[0].endpoint == "pruned-b" && errors[0].tail().contains("NO_RECEIPT")), "victim: one whose self-audit reads an old record while one node keeps no receipt so old: {r:?}");
        assert_eq!(times, 1, "read at once, not waited for");
        let (r, _) = read(RECEIPT_METHOD, &["has-c", "pruned-d", "refuses-e"]);
        assert!(matches!(&r, Reading::SingleSource { errors, .. } if errors.len() == 2), "victim: the same, a third node wanting a token: {r:?}");
        let (r, _) = read(RECEIPT_METHOD, &["has-f", "refuses-g"]);
        assert!(matches!(&r, Reading::SingleSource { endpoint, .. } if endpoint == "has-f"), "{r:?}");
        for beside in ["fresh-h", "silent-i"] {
            let (r, times) = read(RECEIPT_METHOD, &["has-j", beside]);
            assert!(matches!(&r, Reading::Disagreed { .. }), "{beside}: not deep on that node's own head, or its head unread: {r:?}");
            assert_eq!(times, rounds, "{beside}: waited for as before");
        }
        let (r, _) = read(RECEIPT_METHOD, &["has-k", "other-l", "pruned-m"]);
        assert!(matches!(&r, Reading::Disagreed { answers } if answers.len() == 2), "two that differ are said to differ: {r:?}");
        let (r, times) = read(TX_METHOD, &["has-n", "pruned-o"]);
        assert!(matches!(&r, Reading::Disagreed { .. }) && times == rounds, "a transaction is waited for as before: {times} {r:?}");
    }

    struct Settles {
        name: String,
        until: usize,
        asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl crate::rpc::Endpoint for Settles {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            if method != RECEIPT_METHOD {
                return Ok(crate::wire::parse(b"null").unwrap());
            }
            let n = {
                let mut a = self.asked.lock().unwrap();
                a.push(self.name.clone());
                a.iter().filter(|x| **x == self.name).count()
            };
            let (hash, status) = (if n <= self.until { "aa" } else { "bb" }, if self.name.starts_with("failed") { "0x0" } else { "0x1" });
            let block = if self.name.starts_with("moved") { "0x11" } else { "0x10" };
            Ok(crate::wire::parse(format!(r#"{{"blockHash":"0x{0}","blockNumber":"{block}","logs":[{{"address":"0x01","blockHash":"0x{0}","blockNumber":"{block}","data":"0x07","logIndex":"0x0"}}],"status":"{status}"}}"#, hash.repeat(32)).as_bytes()).unwrap())
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    #[test]
    fn a_receipt_told_before_its_block_is_sealed_is_asked_for_again_and_not_called_a_disagreement() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let read = |names: &[(&str, usize)]| {
            let _action = crate::action::open(None);
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let (a, held) = (asked.clone(), names.iter().map(|(n, u)| (n.to_string(), *u)).collect::<Vec<_>>());
            let n = Nodes::new(move |name| {
                let until = held.iter().find(|(x, _)| x == name).map_or(0, |(_, u)| *u);
                (format!("settles-{name}"), Ok(Box::new(Settles { name: name.to_string(), until, asked: a.clone() }) as Box<dyn crate::rpc::Endpoint + Send>))
            });
            let row = names.iter().map(|(x, _)| format!("\"{x}\"")).collect::<Vec<_>>().join(",");
            let eps = Endpoints::from_json(format!("{{\"formatVersion\":1,\"chains\":[{{\"chainId\":1,\"endpoints\":[{row}]}}]}}").as_bytes()).unwrap();
            let r = load_bearing(&n, &eps, 1, RECEIPT_METHOD, &Value::Arr(vec![Value::Str(format!("0x{}", "01".repeat(32)))]));
            let times = asked.lock().unwrap().iter().filter(|n| *n == names[0].0).count();
            (r, times)
        };
        let (r, _) = read(&[("early-a", 1), ("final-b", 0)]);
        assert!(matches!(&r, Reading::Agreed { value, endpoints: 2 } if value.get("blockHash").and_then(Value::as_str) == Some(&format!("0x{}", "bb".repeat(32)))), "victim: a judge on OP whose record just landed, told two nodes disagree because one answered before the block was sealed: {r:?}");
        let (r, times) = read(&[("never-c", usize::MAX), ("final-d", 0)]);
        assert!(matches!(&r, Reading::Disagreed { answers } if answers.len() == 2), "still apart after the waits: {r:?}");
        assert!(times > judge::NOT_YET_PAUSES.len(), "asked anew at each pause: {times}");
        for apart in ["failed-e", "moved-f"] {
            let (r, times) = read(&[(apart, 0), ("final-g", 0)]);
            assert!(matches!(&r, Reading::Disagreed { answers } if answers.len() == 2) && times == 1, "{apart}: another status or another block is a disagreement at once: {times} {r:?}");
        }
    }
}

#[cfg(test)]
mod t179_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Behind {
        name: String,
        behind: usize,
        low: u64,
        high: u64,
        heads: Arc<AtomicUsize>,
    }

    impl crate::rpc::Endpoint for Behind {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            let v = if method == HEAD_METHOD {
                let n = self.heads.fetch_add(1, Ordering::SeqCst);
                format!("\"0x{:x}\"", if n < self.behind { self.low } else { self.high })
            } else {
                format!("{{\"status\":\"0x1\",\"blockNumber\":\"0x{:x}\",\"blockHash\":\"0x01\"}}", self.high)
            };
            Ok(crate::wire::parse(v.as_bytes()).unwrap())
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    fn nodes(tag: &str, behind: usize, low: u64, high: u64) -> (Nodes, Arc<AtomicUsize>) {
        let (tag, counted) = (tag.to_string(), Arc::new(AtomicUsize::new(0)));
        let b_heads = counted.clone();
        let n = Nodes::new(move |name| {
            let (behind, heads) = if name == "b" { (behind, b_heads.clone()) } else { (0, Arc::new(AtomicUsize::new(0))) };
            (format!("{tag}-{name}"), Ok(Box::new(Behind { name: name.to_string(), behind, low, high, heads }) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        (n, counted)
    }

    #[test]
    fn two_of_three_at_the_landed_block_go_on_and_the_one_behind_is_not_waited_for() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let c_heads = Arc::new(AtomicUsize::new(0));
        let counted = c_heads.clone();
        let n = Nodes::new(move |name| {
            let (behind, heads) = if name == "c" { (usize::MAX, counted.clone()) } else { (0, Arc::new(AtomicUsize::new(0))) };
            (format!("t198-two-{name}"), Ok(Box::new(Behind { name: name.to_string(), behind, low: 8, high: 9, heads }) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        let three = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b","c"]}]}"#).unwrap();
        let places: Vec<String> = three.of(1).iter().map(|u| n.place(u)).collect();
        crate::phase::note_landed(1, &places, 9);
        let started = std::time::Instant::now();
        let (h, r) = head_block(&n, &three, 1).expect("two reached it");
        assert_eq!(h, 9);
        assert!(c_heads.load(Ordering::SeqCst) <= 1, "the one behind asked at most once, no beat for it");
        assert!(started.elapsed() < BEHIND_PAUSES[0], "nothing slept: {:?}", started.elapsed());
        assert!(matches!(&r, Reading::Agreed { .. }), "the two at the block agree: {r:?}");
    }

    #[test]
    fn a_node_a_few_hundred_milliseconds_behind_is_not_slept_two_seconds_for() {
        assert!(BEHIND_PAUSES[0] <= std::time::Duration::from_millis(250), "追头从短拍起:{:?}", BEHIND_PAUSES[0]);
        assert!(BEHIND_PAUSES.iter().sum::<std::time::Duration>() >= std::time::Duration::from_secs(12), "各拍之和仍过一个公共链块时");
        let (n, b_heads) = nodes("t163-behind", 1, 8, 9);
        let places: Vec<String> = eps().of(1).iter().map(|u| n.place(u)).collect();
        crate::phase::note_landed(1, &places, 9);
        let (h, r) = head_block(&n, &eps(), 1).expect("both reach it");
        assert_eq!(h, 9);
        assert!(r.green(), "两家都到了那一块,照旧两家同答:{r:?}");
        assert_eq!(b_heads.load(Ordering::SeqCst), 2, "落后的那一家只在头一拍(最短那一拍)之后再问一次即过");
    }

    #[test]
    fn after_the_first_receipt_the_send_and_its_read_go_on_without_a_second_of_idle_wait() {
        let (a_heads, b_heads) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let mut a = Behind { name: "a".into(), behind: 0, low: 10, high: 11, heads: a_heads };
        let mut b = Behind { name: "b".into(), behind: usize::MAX, low: 10, high: 11, heads: b_heads.clone() };
        let got = crate::send::confirm_each(&mut [&mut a, &mut b], &[5u8; 32], std::time::Duration::from_secs(30), &[]);
        assert!(matches!(got, crate::send::Confirm::Included { block_number: 11, .. }), "{got:?}");
        assert_eq!(b_heads.load(Ordering::SeqCst), 0, "头一家给出之后,第二家不先问头,当拍问回执");
        let (n, read_heads) = nodes("t163-whole", 1, 10, 11);
        let places: Vec<String> = eps().of(1).iter().map(|u| n.place(u)).collect();
        crate::phase::note_landed(1, &places, 11);
        let (h, r) = head_block(&n, &eps(), 1).expect("both reach it");
        assert_eq!(h, 11);
        assert!(r.green(), "{r:?}");
        assert_eq!(read_heads.load(Ordering::SeqCst), 2, "发后读只多等最短的那一拍");
    }


    #[test]
    fn a_hung_node_holds_up_no_reading_two_places_alike_are_enough() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        struct Slow(String, std::time::Duration);
        impl crate::rpc::Endpoint for Slow {
            fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
                std::thread::sleep(self.1);
                let v = if method == HEAD_METHOD { "\"0x20\"" } else { "\"0x60\"" };
                Ok(crate::wire::parse(v.as_bytes()).unwrap())
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let n = Nodes::new(|name| {
            let pause = if name == "c" { std::time::Duration::from_secs(2) } else { std::time::Duration::ZERO };
            (format!("hung-{name}"), Ok(Box::new(Slow(name.to_string(), pause)) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        let three = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b","c"]}]}"#).unwrap();
        let p = Value::Arr(vec![]);
        for method in ["eth_getCode", HEAD_METHOD, "eth_estimateGas"] {
            let started = std::time::Instant::now();
            let r = load_bearing(&n, &three, 1, method, &p);
            let took = started.elapsed();
            assert!(r.green(), "{method}: two places alike: {r:?}");
            assert!(took < std::time::Duration::from_millis(1500), "{method}: the hung node not waited for: {took:?}");
        }
    }


    struct Says {
        name: String,
        chain: Option<u64>,
        pause: std::time::Duration,
        asked: Arc<AtomicUsize>,
    }

    impl crate::rpc::Endpoint for Says {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.pause);
            match self.chain {
                None => Err(Trouble::Node(r#"{"code":-32005,"message":"rate limit exceeded"}"#.into())),
                Some(c) if method == CHAIN_ID_METHOD => Ok(crate::wire::parse(format!("\"0x{c:x}\"").as_bytes()).unwrap()),
                Some(_) => Ok(crate::wire::parse(b"\"0x10\"").unwrap()),
            }
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    fn saying(nodes: &[(&str, Option<u64>, u64)]) -> (Nodes, Vec<String>, std::collections::BTreeMap<String, Arc<AtomicUsize>>) {
        let counts: std::collections::BTreeMap<String, Arc<AtomicUsize>> = nodes.iter().map(|(n, _, _)| (n.to_string(), Arc::new(AtomicUsize::new(0)))).collect();
        let table: Vec<(String, Option<u64>, u64)> = nodes.iter().map(|(n, c, p)| (n.to_string(), *c, *p)).collect();
        let c2 = counts.clone();
        let n = Nodes::new(move |name| {
            let (_, chain, pause) = table.iter().find(|(n, _, _)| n == name).cloned().expect("a node of the table");
            let s = Says { name: name.to_string(), chain, pause: std::time::Duration::from_millis(pause), asked: c2[name].clone() };
            (format!("says-{name}"), Ok(Box::new(s) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        (n, nodes.iter().map(|(n, _, _)| n.to_string()).collect(), counts)
    }

    #[test]
    fn the_chain_step_has_enough_with_two_places_and_keeps_a_late_answer() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (n, names, asked) = saying(&[("t149-a", Some(1), 0), ("t149-b", Some(1), 0), ("t149-c", Some(1), 2000)]);
        let started = std::time::Instant::now();
        let got = chain_ids_for(&n, &names, Some(1));
        assert!(started.elapsed() < std::time::Duration::from_millis(1500), "the slow node not waited for: {:?}", started.elapsed());
        assert_eq!(got.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>(), vec![Served::Said(1), Served::Said(1), Served::Pending], "{got:?}");
        std::thread::sleep(std::time::Duration::from_millis(2300));
        let again = chain_ids_for(&n, &names, Some(1));
        assert_eq!(again[2].1, Served::Said(1), "the late answer kept as it came");
        assert_eq!(asked["t149-c"].load(Ordering::SeqCst), 1, "asked once, never again");
    }

    #[test]
    fn a_node_set_aside_while_its_chain_answer_was_late_is_heard_once_the_answer_comes() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (n, names, _) = saying(&[("t5-a", Some(1), 0), ("t5-b", Some(1), 0), ("t5-c", Some(1), 1500)]);
        let got = chain_ids_for(&n, &names, Some(1));
        assert_eq!(got[2].1, Served::Pending, "{got:?}");
        let late = n.place(&names[2]);
        not_heard(&late);
        assert!(unheard(&late), "while its chain answer is out, its answers stay aside");
        std::thread::sleep(std::time::Duration::from_millis(1800));
        let _ = chain_ids_for(&n, &names, Some(1));
        assert!(!unheard(&late), "a healthy node whose chain answer came late is heard again, so a reading of two places is not left with one");
    }

    #[test]
    fn a_node_whose_chain_question_never_went_is_asked_it_once_next_time() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (n, names, asked) = saying(&[("t152-c", Some(1), 0)]);
        let line = Line::new(Some(1), RUN.load(Ordering::SeqCst));
        line.set(Asked::Open);
        LINES.lock().unwrap_or_else(|e| e.into_inner()).insert(n.place("t152-c"), line);
        let got = chain_ids_for(&n, &names, Some(1));
        assert_eq!(got[0].1, Served::Said(1), "{got:?}");
        assert_eq!(asked["t152-c"].load(Ordering::SeqCst), 1, "asked once, never twice");
    }

    #[test]
    fn two_slow_nodes_of_another_chain_are_never_taken_for_this_one() {
        let (n, names, _) = saying(&[("b865b-a", Some(1), 0), ("b865b-b", Some(5), 300), ("b865b-c", Some(5), 300)]);
        let got = chain_ids_for(&n, &names, Some(1));
        assert_eq!(got.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>(), vec![Served::Said(1), Served::Said(5), Served::Said(5)], "{got:?}");
    }

    #[test]
    fn with_two_nodes_the_slow_one_is_waited_for_once() {
        let (n, names, asked) = saying(&[("b865g-a", Some(1), 0), ("b865g-b", Some(1), 600)]);
        let started = std::time::Instant::now();
        let got = chain_ids_for(&n, &names, Some(1));
        assert!(started.elapsed() >= std::time::Duration::from_millis(600), "waited for the second place");
        assert_eq!(got[1].1, Served::Said(1));
        assert_eq!(asked["b865g-b"].load(Ordering::SeqCst), 1, "asked once");
    }

    #[test]
    fn a_slow_node_that_takes_no_batch_is_asked_its_chain_at_its_next_question() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        struct NoBatch(String, std::time::Duration, &'static str, Arc<AtomicUsize>);
        impl crate::rpc::Endpoint for NoBatch {
            fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
                std::thread::sleep(self.1);
                let v = if method == CHAIN_ID_METHOD {
                    self.3.fetch_add(1, Ordering::SeqCst);
                    "\"0x1\""
                } else if method == HEAD_METHOD {
                    "\"0x10\""
                } else {
                    self.2
                };
                Ok(crate::wire::parse(v.as_bytes()).unwrap())
            }
            fn call_batch(&mut self, _: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
                if self.1.is_zero() {
                    return None;
                }
                std::thread::sleep(self.1);
                Some(Err(Trouble::Node(r#"{"code":-32600,"message":"batch requests are not supported"}"#.into())))
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let c_chain = Arc::new(AtomicUsize::new(0));
        let counted = c_chain.clone();
        let n = Nodes::new(move |name| {
            let (pause, code, chain) = match name {
                "c" => (std::time::Duration::from_millis(300), "\"0x60\"", counted.clone()),
                "b" => (std::time::Duration::ZERO, "\"0x61\"", Arc::new(AtomicUsize::new(0))),
                _ => (std::time::Duration::ZERO, "\"0x60\"", Arc::new(AtomicUsize::new(0))),
            };
            (format!("t151-{name}"), Ok(crate::endpoints::remembering(&format!("t151-{name}"), Box::new(NoBatch(name.to_string(), pause, code, chain)))))
        });
        let names: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let got = chain_ids_for(&n, &names, Some(1));
        assert_eq!(got[2].1, Served::Pending, "the question that never went is no word of the node: {got:?}");
        std::thread::sleep(std::time::Duration::from_millis(800));
        assert_eq!(c_chain.load(Ordering::SeqCst), 0, "the stop kept the single question in");
        let r = judged(&n, &names, 1, "eth_getCode", &Value::Arr(vec![]), None);
        assert!(matches!(&r, Reading::Agreed { value: Value::Str(v), .. } if v == "0x60"), "a and c alike make the reading: {r:?}");
        assert_eq!(c_chain.load(Ordering::SeqCst), 1, "c asked its chain once, at its next question");
    }

    #[test]
    fn a_node_that_limits_is_asked_once_in_an_action() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let _action = crate::action::open(None);
        let (n, names, asked) = saying(&[("t150-a", Some(1), 0), ("t150-b", Some(1), 0), ("t150-c", None, 0)]);
        let got = chain_ids_for(&n, &names, Some(1));
        assert!(matches!(got[2].1, Served::Silent(_) | Served::Pending), "{got:?}");
        let _ = chain_ids_for(&n, &names, Some(1));
        assert!(asked["t150-c"].load(Ordering::SeqCst) <= 1, "asked once in the action: {}", asked["t150-c"].load(Ordering::SeqCst));
    }

    struct Spent(String, Option<u64>, Arc<AtomicUsize>, Arc<AtomicUsize>);

    impl crate::rpc::Endpoint for Spent {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            let count = if method == CHAIN_ID_METHOD { &self.2 } else { &self.3 };
            count.fetch_add(1, Ordering::SeqCst);
            match self.1 {
                None => Err(Trouble::Node(r#"{"code":-32001,"message":"You've reached the usage limit for your current plan"}"#.into())),
                Some(c) if method == CHAIN_ID_METHOD => Ok(crate::wire::parse(format!("\"0x{c:x}\"").as_bytes()).unwrap()),
                Some(_) => Ok(crate::wire::parse(b"\"0x10\"").unwrap()),
            }
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    #[test]
    fn a_node_that_does_not_say_its_chain_is_asked_for_it_once_an_action() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (chain, other) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (c, o) = (chain.clone(), other.clone());
        let n = Nodes::new(move |name| {
            let silent = name == "m67-s";
            let count = |x: &Arc<AtomicUsize>| if silent { x.clone() } else { Arc::default() };
            (name.to_string(), Ok(Box::new(Spent(name.to_string(), (!silent).then_some(1), count(&c), count(&o))) as Box<dyn crate::rpc::Endpoint + Send>))
        });
        let names: Vec<String> = ["m67-s", "m67-a", "m67-b"].iter().map(|s| s.to_string()).collect();
        for action in 1..=2 {
            let _action = crate::action::open(None);
            for method in ["eth_getBalance", "eth_getCode", "eth_getTransactionCount"] {
                let _ = chain_ids_for(&n, &names, None);
                let r = judged(&n, &names, 1, method, &Value::Arr(vec![]), None);
                assert!(matches!(&r, Reading::Agreed { endpoints: 2, .. }), "the other two make the reading: {r:?}");
            }
            assert_eq!(chain.load(Ordering::SeqCst), action, "victim: one with a node past its limit in the table, for whom every step asks it again and waits");
            assert_eq!(other.load(Ordering::SeqCst), 0, "and it is asked nothing else: which chain it is on is not known");
        }
    }

    #[derive(Default)]
    struct Told {
        chain_held: std::sync::Mutex<bool>,
        came: std::sync::Condvar,
        limits: AtomicUsize,
        chain_limits: AtomicUsize,
        down: std::sync::atomic::AtomicBool,
    }

    struct Scripted {
        name: String,
        told: Arc<Told>,
    }

    impl crate::rpc::Endpoint for Scripted {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            let limited = || Err(Trouble::Node("{\"code\":-32005,\"message\":\"rate limit exceeded\"}".into()));
            let once = |n: &AtomicUsize| n.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |x| x.checked_sub(1)).is_ok();
            if method == CHAIN_ID_METHOD {
                let mut held = self.told.chain_held.lock().unwrap();
                while *held {
                    held = self.told.came.wait(held).unwrap();
                }
                return if once(&self.told.chain_limits) { limited() } else { Ok(crate::wire::parse(b"\"0x1\"").unwrap()) };
            }
            if self.told.down.load(Ordering::SeqCst) {
                return Err(Trouble::Transport(crate::rpc::Broke::Closed { node: self.name.clone() }));
            }
            if once(&self.told.limits) {
                return limited();
            }
            Ok(crate::wire::parse(b"\"0x01\"").unwrap())
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    struct Window {
        nodes: Nodes,
        names: Vec<String>,
        told: Vec<Arc<Told>>,
    }

    impl Window {
        fn open(tag: &str, late: &[usize]) -> Window {
            crate::patience::set_waits(Some(std::time::Duration::ZERO));
            let names: Vec<String> = ["a", "b", "c"].iter().map(|x| format!("{tag}-{x}")).collect();
            let told: Vec<Arc<Told>> = names.iter().map(|_| Arc::new(Told::default())).collect();
            for i in late {
                *told[*i].chain_held.lock().unwrap() = true;
            }
            let table: std::collections::BTreeMap<String, Arc<Told>> = names.iter().cloned().zip(told.iter().cloned()).collect();
            let nodes = Nodes::new(move |name| (name.to_string(), Ok(Box::new(Scripted { name: name.to_string(), told: table[name].clone() }) as Box<dyn crate::rpc::Endpoint + Send>)));
            Window { nodes, names, told }
        }

        fn read(&self, on: &[usize], method: &str) -> Reading {
            let _act = crate::action::open(None);
            let _round = crate::phase::open();
            let names: Vec<String> = on.iter().map(|i| self.names[*i].clone()).collect();
            let listed: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
            let eps = Endpoints::from_json(format!("{{\"formatVersion\":1,\"chains\":[{{\"chainId\":1,\"endpoints\":[{}]}}]}}", listed.join(",")).as_bytes()).unwrap();
            let _ = chain_ids_for(&self.nodes, &names, Some(1));
            load_bearing(&self.nodes, &eps, 1, method, &Value::Arr(vec![]))
        }

        fn chain_comes(&self, i: usize) {
            *self.told[i].chain_held.lock().unwrap() = false;
            self.told[i].came.notify_all();
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !line_of(&self.names[i]).is_some_and(|l| l.fits()) && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn two(r: &Reading) -> bool {
        matches!(r, Reading::Agreed { endpoints: 2, .. })
    }

    #[test]
    fn a_node_limited_once_after_its_late_chain_answer_vouches_again_on_a_table_of_three() {
        let w = Window::open("t79-three", &[2]);
        assert!(two(&w.read(&[0, 1, 2], "eth_call")), "a and b are enough; c has not said its chain");
        assert!(unheard("t79-three-c"), "c is noted as not having said its chain");
        w.chain_comes(2);
        w.told[1].down.store(true, Ordering::SeqCst);
        assert!(two(&w.read(&[0, 1, 2], "eth_getBalance")), "its chain in, c vouches with a");
        w.told[2].limits.store(9, Ordering::SeqCst);
        assert!(matches!(w.read(&[0, 1, 2], "eth_getCode"), Reading::SingleSource { .. }), "the one read c was limited on is a's alone");
        w.told[2].limits.store(0, Ordering::SeqCst);
        let later = w.read(&[0, 1, 2], "eth_getTransactionCount");
        assert!(two(&later), "victim: a desk left open, told for good that one node vouches while two agree: {later:?}");
    }

    #[test]
    fn a_node_limited_once_after_its_late_chain_answer_vouches_again_on_a_table_of_two() {
        let w = Window::open("t79-two", &[2]);
        let _ = w.read(&[0, 1, 2], "eth_call");
        assert!(unheard("t79-two-c"));
        w.chain_comes(2);
        w.told[2].limits.store(9, Ordering::SeqCst);
        assert!(matches!(w.read(&[0, 2], "eth_getCode"), Reading::SingleSource { .. }));
        w.told[2].limits.store(0, Ordering::SeqCst);
        let later = w.read(&[0, 2], "eth_getBalance");
        assert!(two(&later), "{later:?}");
    }

    #[test]
    fn a_node_limited_on_the_chain_question_itself_is_asked_it_again_in_the_next_action() {
        let w = Window::open("t79-chain", &[]);
        w.told[1].chain_limits.store(9, Ordering::SeqCst);
        let first = w.read(&[0, 1], "eth_call");
        assert!(matches!(first, Reading::SingleSource { .. }), "{first:?}");
        w.told[1].chain_limits.store(0, Ordering::SeqCst);
        let later = w.read(&[0, 1], "eth_getBalance");
        assert!(two(&later), "one limit on the chain question does not leave the node out for as long as the desk is open: {later:?}");
    }

    #[test]
    fn a_question_sent_before_the_chain_answer_leaves_the_node_aside_until_it_is_back() {
        let w = Window::open("t79-early", &[2]);
        let _ = w.read(&[0, 1, 2], "eth_call");
        let line = line_of("t79-early-c").expect("its line");
        let early = line.asking().expect("counted: the chain answer is not in");
        w.chain_comes(2);
        assert!(unheard("t79-early-c"), "a question sent before the chain answer is still out: its node does not vouch yet");
        w.told[1].down.store(true, Ordering::SeqCst);
        {
            let _act = crate::action::open(None);
            let _round = crate::phase::open();
            let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["t79-early-a","t79-early-b","t79-early-c"]}]}"#).unwrap();
            let alone = load_bearing(&w.nodes, &eps, 1, "eth_getBalance", &Value::Arr(vec![]));
            assert!(matches!(alone, Reading::SingleSource { .. }), "{alone:?}");
            let unread: Vec<String> = crate::logs::unread_of(&w.nodes, &eps, 1).into_iter().filter(|e| e.said().1.contains(CHAIN_NOT_IN)).map(|e| e.endpoint).collect();
            assert_eq!(unread, ["t79-early-c"], "the node set aside is named, with the reason");
        }
        assert!(line.asking().is_none(), "a question sent since the chain answer is not one of them");
        drop(early);
        assert!(!unheard("t79-early-c"), "back, whatever it said: heard");
    }

    #[test]
    fn a_node_kept_out_is_named_unread_in_every_action_and_not_only_in_the_one_that_first_asked_it() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let (nodes, names, _) = saying(&[("t80-ok", Some(1), 0), ("t80-other", Some(5), 0), ("t80-limits", None, 0)]);
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["t80-ok","t80-other","t80-limits"]}]}"#).unwrap();
        let mut said = Vec::new();
        for _ in 0..2 {
            let _act = crate::action::open(None);
            let _round = crate::phase::open();
            let _ = chain_ids_for(&nodes, &names, Some(1));
            let read = load_bearing(&nodes, &eps, 1, HEAD_METHOD, &Value::Arr(vec![]));
            assert!(matches!(read, Reading::SingleSource { .. }), "{read:?}");
            let unread = crate::logs::unread_of(&nodes, &eps, 1);
            said.push(unread.iter().map(|e| (e.endpoint.clone(), e.said().1)).collect::<Vec<_>>());
        }
        assert_eq!(said[0].iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["t80-other", "t80-limits"], "each node kept out, by name: {said:?}");
        assert_eq!(said[0], said[1], "victim: whoever reads through an open desk and is not told which node gave nothing: {said:?}");
    }
}
