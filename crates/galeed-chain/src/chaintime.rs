use crate::consensus::{load_bearing, Reading};
use crate::endpoints::Endpoints;
use crate::endpoints::Nodes;
use galeed::json::Value;

pub const BLOCK_METHOD: &str = "eth_getBlockByNumber";
pub const BLOCK_LATEST: &str = "latest";
pub const TIMESTAMP: &str = "timestamp";
pub const NUMBER: &str = "number";
pub const RECEIPT_METHOD: &str = "eth_getTransactionReceipt";
pub const BLOCK_NUMBER: &str = "blockNumber";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainTime {
    pub reading: Reading,
    pub seconds: Option<u64>,
}

impl ChainTime {
    pub fn face(&self) -> Value {
        let Value::Obj(mut m) = self.reading.face() else { unreachable!() };
        m.push(("seconds".to_string(), self.seconds.map_or(Value::Null, Value::Int)));
        Value::Obj(m)
    }
}

pub fn hex_quantity(s: &str) -> Option<u64> {
    galeed::marks::mark(galeed::marks::Feature::A5);
    let d = s.strip_prefix("0x")?;
    if d.is_empty() || d.len() > 16 || !d.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    u64::from_str_radix(d, 16).ok().filter(|n| *n <= galeed::json::INT_MAX)
}

pub fn chain_time(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> ChainTime {
    galeed::marks::mark(galeed::marks::Feature::A5);
    let (method, params) = latest_ask();
    let reading = load_bearing(nodes, eps, chain_id, &method, &params);
    let seconds = reading.agreed_value().and_then(|v| v.get(TIMESTAMP)).and_then(Value::as_str).and_then(hex_quantity);
    ChainTime { reading, seconds }
}

pub fn latest_ask() -> crate::proved::Ask {
    (BLOCK_METHOD.to_string(), Value::Arr(vec![Value::Str(BLOCK_LATEST.to_string()), Value::Bool(false)]))
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockTime {
    pub reading: Reading,
    pub seconds: Option<u64>,
    pub single: bool,
}

impl BlockTime {
    pub fn face(&self) -> Value {
        let Value::Obj(mut m) = self.reading.face() else { unreachable!() };
        m.push(("seconds".to_string(), self.seconds.map_or(Value::Null, Value::Int)));
        m.push(("single".to_string(), Value::Bool(self.single)));
        Value::Obj(m)
    }
}

pub fn block_params(number: u64) -> Value {
    Value::Arr(vec![Value::Str(format!("0x{number:x}")), Value::Bool(false)])
}

pub fn times_ahead(nodes: &Nodes, eps: &Endpoints, chain_id: u64, blocks: &[u64]) {
    let asks: Vec<crate::proved::Ask> = blocks.iter().map(|b| (BLOCK_METHOD.to_string(), block_params(*b))).collect();
    crate::proved::ask_ahead(nodes, eps.of(chain_id), &asks);
}

pub fn block_time(nodes: &Nodes, eps: &Endpoints, chain_id: u64, number: u64) -> BlockTime {
    galeed::marks::mark(galeed::marks::Feature::A5);
    let reading = load_bearing(nodes, eps, chain_id, BLOCK_METHOD, &block_params(number));
    let (value, single) = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => (Some(v), false),
        (None, Some(v)) => (Some(v), true),
        _ => (None, false),
    };
    let block = value.filter(|v| v.get(NUMBER).and_then(Value::as_str).and_then(hex_quantity) == Some(number));
    let seconds = block.and_then(|v| v.get(TIMESTAMP)).and_then(Value::as_str).and_then(hex_quantity);
    BlockTime { single: single && seconds.is_some(), reading, seconds }
}


pub fn tx_block(nodes: &Nodes, eps: &Endpoints, chain_id: u64, tx: &str) -> Option<(u64, bool)> {
    galeed::marks::mark(galeed::marks::Feature::A5);
    let reading = load_bearing(nodes, eps, chain_id, RECEIPT_METHOD, &Value::Arr(vec![Value::Str(tx.to_ascii_lowercase())]));
    let (value, single) = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => (v, false),
        (None, Some(v)) => (v, true),
        _ => return None,
    };
    value.get(BLOCK_NUMBER).and_then(Value::as_str).and_then(hex_quantity).map(|n| (n, single))
}

pub fn window_open(now: u64, deadline: u64) -> bool {
    galeed::marks::mark(galeed::marks::Feature::A5);
    now <= deadline
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub number: u64,
    pub seconds: u64,
}

pub fn head(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> (ChainTime, Option<Head>) {
    let t = chain_time(nodes, eps, chain_id);
    let number = t.reading.agreed_value().and_then(|v| v.get(NUMBER)).and_then(Value::as_str).and_then(hex_quantity);
    let head = t.seconds.zip(number).map(|(seconds, number)| Head { number, seconds });
    (t, head)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub secs: u64,
    pub fallback: bool,
}

pub const INTERVAL_CHAIN: &str = "chain";
pub const INTERVAL_FALLBACK: &str = "fallback";

impl Interval {
    pub fn face(&self) -> Value {
        Value::Obj(vec![("secs".to_string(), Value::Int(self.secs)), ("source".to_string(), Value::Str(if self.fallback { INTERVAL_FALLBACK } else { INTERVAL_CHAIN }.to_string()))])
    }
}

pub fn interval_after(nodes: &Nodes, eps: &Endpoints, chain_id: u64, head: &Head, fallback: u64) -> Interval {
    let back = Interval { secs: fallback, fallback: true };
    if head.number == 0 {
        return back;
    }
    let parent = block_time(nodes, eps, chain_id, head.number - 1);
    match parent.seconds {
        Some(p) if !parent.single && head.seconds > p => Interval { secs: head.seconds - p, fallback: false },
        _ => back,
    }
}

pub fn span_after(nodes: &Nodes, eps: &Endpoints, chain_id: u64, head: &Head, blocks: u64) -> Option<u64> {
    let back = blocks.min(head.number);
    let then = block_time(nodes, eps, chain_id, head.number.checked_sub(back)?);
    let took = then.seconds.filter(|_| !then.single && back > 0).and_then(|t| head.seconds.checked_sub(t)).filter(|t| *t > 0)?;
    Some((u128::from(took) * u128::from(blocks) / u128::from(back)) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(per: &[(&str, String)]) -> (Nodes, Endpoints) {
        let rpc: Vec<String> = per.iter().map(|(n, ex)| format!(r#""{n}":[{ex}]"#)).collect();
        let r = Nodes::replay("t", &crate::wire::parse(format!(r#"{{"rpc":{{{}}}}}"#, rpc.join(",")).as_bytes()).unwrap()).unwrap();
        let urls: Vec<String> = per.iter().map(|(n, _)| format!(r#""{n}""#)).collect();
        let e = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{}]}}]}}"#, urls.join(",")).as_bytes()).unwrap();
        (r, e)
    }

    #[test]
    fn chain_time_is_seconds_only_when_two_endpoints_agree() {
        let ex = r#"{"method":"eth_getBlockByNumber","params":["latest",false],"result":{"number":"0x2a","timestamp":"0x64"}}"#.to_string();
        let (r, e) = setup(&[("a", ex.clone()), ("b", ex.clone())]);
        let t = chain_time(&r, &e, 1);
        assert!(t.reading.green() && t.seconds == Some(100));
        let (r1, e1) = setup(&[("a", ex)]);
        let t1 = chain_time(&r1, &e1, 1);
        assert!(!t1.reading.green() && t1.seconds.is_none(), "单源不给秒数,调用者必须先看见单源");
    }

    #[test]
    fn a_block_moment_is_agreed_or_marked_single_source_and_only_for_the_block_asked() {
        let q = r#""method":"eth_getBlockByNumber","params":["0x2a",false]"#;
        let ex = format!(r#"{{{q},"result":{{"number":"0x2a","timestamp":"0x64"}}}}"#);
        let (r, e) = setup(&[("a", ex.clone()), ("b", ex.clone())]);
        let t = block_time(&r, &e, 1, 42);
        assert!(t.reading.green() && t.seconds == Some(100) && !t.single);
        let (r1, e1) = setup(&[("a", ex)]);
        let t1 = block_time(&r1, &e1, 1, 42);
        assert!(!t1.reading.green() && t1.seconds == Some(100) && t1.single, "单源给秒数,带单源标");
        let other = format!(r#"{{{q},"result":{{"number":"0x2b","timestamp":"0x64"}}}}"#);
        let (r2, e2) = setup(&[("a", other.clone()), ("b", other)]);
        assert_eq!(block_time(&r2, &e2, 1, 42).seconds, None, "答的不是问的那一块即无秒数");
    }

    #[test]
    fn a_transaction_block_is_its_receipt_block_number() {
        let q = r#""method":"eth_getTransactionReceipt","params":["0xaa"]"#;
        let rc = format!(r#"{{{q},"result":{{"blockNumber":"0x2a","status":"0x1"}}}}"#);
        let (r, e) = setup(&[("a", rc.clone()), ("b", rc.clone())]);
        assert_eq!(tx_block(&r, &e, 1, "0xAA"), Some((42, false)));
        let (r1, e1) = setup(&[("a", rc)]);
        assert_eq!(tx_block(&r1, &e1, 1, "0xaa"), Some((42, true)), "单源带标");
        let none = format!(r#"{{{q},"result":null}}"#);
        let (r2, e2) = setup(&[("a", none.clone()), ("b", none)]);
        assert_eq!(tx_block(&r2, &e2, 1, "0xaa"), None, "没有回执即无块");
    }

    #[test]
    fn hex_quantity_takes_odd_digits_and_refuses_the_rest() {
        assert_eq!(hex_quantity("0x5"), Some(5));
        assert_eq!(hex_quantity("0x64"), Some(100));
        assert_eq!(hex_quantity("0x1fffffffffffff"), Some(galeed::json::INT_MAX), "恰在 galeed/1 上界");
        assert_eq!(hex_quantity("0x20000000000000"), None, "上界加一读不成");
        assert_eq!(hex_quantity("0xffffffffffffffff"), None, "u64 顶读不成");
        assert_eq!(hex_quantity("0x0"), Some(0));
        assert_eq!(hex_quantity("0x"), None);
        assert_eq!(hex_quantity("64"), None);
        assert_eq!(hex_quantity("0xFF"), None, "大写不是数量形");
        assert_eq!(hex_quantity("0x10000000000000000"), None);
    }

    #[test]
    fn the_window_holds_its_last_second() {
        assert!(window_open(10, 10));
        assert!(!window_open(11, 10));
    }

    #[test]
    fn a_span_is_measured_over_its_blocks_and_an_empty_slot_at_the_head_does_not_double_it() {
        let at = |n: u64, t: u64| format!(r#"{{"method":"eth_getBlockByNumber","params":["0x{n:x}",false],"result":{{"number":"0x{n:x}","timestamp":"0x{t:x}"}}}}"#);
        let head = Head { number: 1_000, seconds: 100_000 };
        let (r, e) = setup(&[("a", at(744, 100_000 - 256 * 12 - 12)), ("b", at(744, 100_000 - 256 * 12 - 12))]);
        assert_eq!(span_after(&r, &e, 1, &head, 256), Some(256 * 12 + 12), "one empty slot adds one slot");
        let young = Head { number: 10, seconds: 120 };
        let (r, e) = setup(&[("a", at(0, 100)), ("b", at(0, 100))]);
        assert_eq!(span_after(&r, &e, 1, &young, 256), Some(512), "a chain shorter than the span is measured over what it has");
        assert_eq!(span_after(&r, &e, 1, &Head { number: 0, seconds: 100 }, 256), None);
        let (r, e) = setup(&[("a", at(744, 1))]);
        assert_eq!(span_after(&r, &e, 1, &head, 256), None, "one node alone is no measure");
    }

    #[test]
    fn the_block_interval_is_the_chains_own_or_the_fallback_said() {
        let latest = r#"{"method":"eth_getBlockByNumber","params":["latest",false],"result":{"number":"0x2a","timestamp":"0x64"}}"#;
        let parent = |ts: &str| format!(r#"{{"method":"eth_getBlockByNumber","params":["0x29",false],"result":{{"number":"0x29","timestamp":"{ts}"}}}}"#);
        let both = format!("{latest},{}", parent("0x62"));
        let (r, e) = setup(&[("a", both.clone()), ("b", both)]);
        let (_, h) = head(&r, &e, 1);
        let h = h.expect("head read");
        assert_eq!((h.number, h.seconds), (42, 100));
        assert_eq!(interval_after(&r, &e, 1, &h, 12), Interval { secs: 2, fallback: false }, "两块之差");
        let (r1, e1) = setup(&[("a", format!("{latest},{}", parent("0x62"))), ("b", latest.to_string())]);
        assert_eq!(interval_after(&r1, &e1, 1, &h, 12), Interval { secs: 12, fallback: true }, "父块只一端答即后备");
        let same = format!("{latest},{}", parent("0x64"));
        let (r2, e2) = setup(&[("a", same.clone()), ("b", same)]);
        assert_eq!(interval_after(&r2, &e2, 1, &h, 12), Interval { secs: 12, fallback: true }, "父块不早于链头即后备");
        assert_eq!(interval_after(&r2, &e2, 1, &Head { number: 0, seconds: 100 }, 12), Interval { secs: 12, fallback: true }, "首块无父");
    }
}
