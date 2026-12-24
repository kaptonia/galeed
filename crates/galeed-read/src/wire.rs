use galeed::cryptox::keccak256;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_payout::reads::{quantity, Item};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

pub fn opt<T>(x: Option<T>, f: impl Fn(T) -> Value) -> Value {
    x.map_or(Value::Null, f)
}

pub fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Obj(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn list<T>(rows: impl IntoIterator<Item = T>, f: impl Fn(T) -> Value) -> Value {
    Value::Arr(rows.into_iter().map(f).collect())
}

pub fn canon(v: &Value) -> Vec<u8> {
    json::canonical(v).unwrap_or_default()
}

pub fn hex(n: u64) -> Value {
    Value::Str(format!("0x{n:x}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Node,
    Index,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub item: Item,
    pub why: &'static str,
    pub detail: Vec<(String, String)>,
    pub entry: Option<String>,
}

pub mod why {
    pub const TIMEOUT: &str = "timeout";
    pub const ERROR: &str = "error";
    pub const DISAGREE: &str = "disagree";
    pub const INDEX: &str = "index-down";
    pub const ENTRY: &str = "entry-missing";
}

impl Failed {
    pub fn error(item: Item, said: impl Into<String>) -> Failed {
        Failed { item, why: why::ERROR, detail: vec![(String::new(), said.into())], entry: None }
    }

    pub fn item_word(&self) -> &'static str {
        match self.item {
            Item::Seat | Item::Judge | Item::Split => "seat",
            Item::Venue => "venue-code",
            Item::Seats => "seated-log",
            Item::Documents | Item::Consents | Item::Anchors | Item::Proofs => "registry-log",
            Item::Book => "key-log",
            Item::Times | Item::Head => "block-time",
            Item::Root => "ledger-root",
        }
    }

    pub fn face(&self, cases: &[String]) -> Value {
        let detail = list(&self.detail, |(source, said)| obj(vec![("said", s(said)), ("source", s(source))]));
        let mut out = vec![("cases", list(cases, |c| s(c))), ("detail", detail), ("item", s(self.item_word())), ("why", s(self.why))];
        out.extend(self.entry.as_deref().map(|e| ("entry", s(e))));
        obj(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Wait,
    Unread(Failed),
}

#[derive(Clone, Debug)]
struct Reply {
    source: String,
    got: Result<Value, (String, String)>,
}

#[derive(Default)]
pub struct Wire {
    replies: BTreeMap<String, Vec<Reply>>,
    need: RefCell<BTreeMap<String, (Item, Value)>>,
    split: RefCell<BTreeSet<String>>,
    answered: BTreeSet<String>,
    index: Option<String>,
}

fn reduced(method: &str, v: &Value) -> Value {
    if method != BLOCK {
        return v.clone();
    }
    obj(["hash", "number", "timestamp"].into_iter().map(|k| (k, v.get(k).cloned().unwrap_or(Value::Null))).collect())
}

pub const BLOCK: &str = "eth_getBlockByNumber";
const HEAD: &str = "eth_blockNumber";
const CODE: &str = "eth_getCode";
const CALL: &str = "eth_call";
const LOGS: &str = "eth_getLogs";
const KINDS: [&str; 4] = ["timeout", "http", "rpc", "blocked"];

impl Wire {
    pub fn clear(&self) {
        self.need.borrow_mut().clear();
    }

    pub fn needs(&self) -> Vec<(Item, Value)> {
        self.need.borrow().values().cloned().collect()
    }

    pub fn answers(&self) -> u64 {
        self.replies.len() as u64
    }

    pub fn take(&mut self, v: &Value) -> Option<()> {
        for r in v.as_arr()? {
            let word = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_string);
            let (id, source) = (word("id")?, word("source")?);
            let got = match (word("result"), r.get("error")) {
                (Some(text), None) => json::read_open(text.as_bytes()).ok_or_else(|| ("rpc".to_string(), "the answer does not read".to_string())),
                (None, Some(e)) => {
                    let kind = e.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k))?;
                    Err((kind.to_string(), e.get("text").and_then(Value::as_str).unwrap_or_default().to_string()))
                }
                _ => return None,
            };
            if got.is_ok() {
                if id.starts_with("index:") {
                    self.index = Some(source.clone());
                } else {
                    self.answered.insert(source.clone());
                }
            }
            let rows = self.replies.entry(id).or_default();
            rows.retain(|x| x.source != source);
            rows.push(Reply { source, got });
        }
        Some(())
    }

    pub fn sources(&self) -> Value {
        obj(vec![("agreed", Value::Bool(self.split.borrow().is_empty())), ("index", opt(self.index.as_deref(), s)), ("node", Value::Int(self.answered.len() as u64))])
    }

    fn rows(&self, item: Item, via: Via, method: &str, params: Value, settled: bool) -> Result<(&[Reply], String), Stop> {
        let word = if via == Via::Node { "node" } else { "index" };
        let id = format!("{word}:{method}:{}", String::from_utf8(canon(&params)).unwrap_or_default());
        if let Some(rows) = self.replies.get(&id) {
            return Ok((rows, id));
        }
        let ask = obj(vec![("every", Value::Bool(via == Via::Node)), ("final", Value::Bool(settled)), ("id", s(&id)), ("method", s(method)), ("params", params), ("via", s(word))]);
        self.need.borrow_mut().insert(id, (item, ask));
        Err(Stop::Wait)
    }

    fn ask(&self, item: Item, via: Via, method: &str, params: Value) -> Result<Value, Stop> {
        let (rows, id) = self.rows(item, via, method, params, true)?;
        let good: Vec<Value> = rows.iter().filter_map(|r| r.got.as_ref().ok()).map(|v| reduced(method, v)).collect();
        let detail = || rows.iter().map(|r| (r.source.clone(), r.got.as_ref().map_or_else(|e| e.1.clone(), |v| String::from_utf8(canon(&reduced(method, v))).unwrap_or_default()))).collect();
        match good.split_first() {
            Some((first, rest)) if rest.iter().all(|v| v == first) => Ok(first.clone()),
            Some(_) => {
                self.split.borrow_mut().insert(id);
                Err(Stop::Unread(Failed { item, why: why::DISAGREE, detail: detail(), entry: None }))
            }
            None => {
                let timed = rows.iter().all(|r| matches!(&r.got, Err((k, _)) if k == "timeout"));
                let why = if via == Via::Index { why::INDEX } else if timed { why::TIMEOUT } else { why::ERROR };
                Err(Stop::Unread(Failed { item, why, detail: detail(), entry: None }))
            }
        }
    }

    pub fn head(&self) -> Result<u64, Stop> {
        let (rows, _) = self.rows(Item::Head, Via::Node, HEAD, Value::Arr(Vec::new()), false)?;
        let heads = rows.iter().filter_map(|r| r.got.as_ref().ok()?.as_str().and_then(quantity));
        heads.min().ok_or_else(|| Stop::Unread(Failed { item: Item::Head, why: why::ERROR, detail: rows.iter().filter_map(|r| Some((r.source.clone(), r.got.as_ref().err()?.1.clone()))).collect(), entry: None }))
    }

    pub fn block(&self, at: u64) -> Result<(String, u64), Stop> {
        let v = self.ask(Item::Times, Via::Node, BLOCK, Value::Arr(vec![hex(at), Value::Bool(false)]))?;
        let read = || Some((v.get("hash")?.as_str()?.to_ascii_lowercase(), quantity(v.get("timestamp")?.as_str()?)?));
        read().ok_or_else(|| Stop::Unread(Failed::error(Item::Times, at.to_string())))
    }

    pub fn code(&self, item: Item, at: &str, block: u64) -> Result<Vec<u8>, Stop> {
        let v = self.ask(item, Via::Node, CODE, Value::Arr(vec![s(at), hex(block)]))?;
        galeed_payout::reads::bytes_of(&v).ok_or_else(|| Stop::Unread(Failed::error(item, at)))
    }

    pub fn code_hash(&self, item: Item, at: &str, block: u64) -> Result<Option<String>, Stop> {
        self.code(item, at, block).map(|c| (!c.is_empty()).then(|| hexform::encode(&keccak256(&c))))
    }

    pub fn call(&self, item: Item, to: &str, data: &[u8], block: u64) -> Result<Vec<u8>, Stop> {
        let v = self.ask(item, Via::Node, CALL, Value::Arr(vec![obj(vec![("data", s(&hexform::encode(data))), ("to", s(to))]), hex(block)]))?;
        galeed_payout::reads::bytes_of(&v).ok_or_else(|| Stop::Unread(Failed::error(item, to)))
    }

    pub fn logs(&self, item: Item, address: Option<&str>, signature: &str, more: Vec<Value>, from: u64, to: u64) -> Result<Vec<Value>, Stop> {
        let sig = hexform::encode(&keccak256(signature.as_bytes()));
        let mut filter = vec![("fromBlock", hex(from.min(to))), ("toBlock", hex(to)), ("topics", Value::Arr(std::iter::once(s(&sig)).chain(more).collect()))];
        filter.extend(address.map(|a| ("address", s(a))));
        let v = self.ask(item, Via::Index, LOGS, Value::Arr(vec![obj(filter)]))?;
        let ours = |l: &Value| {
            let at = l.get("address").and_then(Value::as_str);
            let block = galeed_payout::reads::position(l).is_some_and(|(b, _)| (from..=to).contains(&b));
            let first = l.get("topics").and_then(Value::as_arr).and_then(|t| t.first()).and_then(Value::as_str);
            at.is_some() && block && address.is_none_or(|a| at.is_some_and(|x| x.eq_ignore_ascii_case(a))) && first.is_some_and(|t| t.eq_ignore_ascii_case(&sig))
        };
        match v.as_arr() {
            Some(rows) if rows.iter().all(ours) => Ok(rows.to_vec()),
            _ => Err(Stop::Unread(Failed::error(item, "a log that was not asked for"))),
        }
    }
}
