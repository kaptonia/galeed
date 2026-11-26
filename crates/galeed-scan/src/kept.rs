use galeed::json::Value;
use galeed_chain::consensus::Reading;
use galeed_chain::endpoints::Endpoints;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub use galeed_chain::endpoints::Record;

pub const TX_METHOD: &str = crate::scan::TX_METHOD;
pub const RECEIPT_METHOD: &str = crate::scan::RECEIPT_METHOD;
pub const BLOCK_METHOD: &str = crate::scan::BLOCK_METHOD;
pub const CODE_METHOD: &str = crate::verdict::CODE_METHOD;

const AT: &str = "blockHash";
const NUMBER: &str = "blockNumber";
const HASH: &str = "hash";
const RAW: &str = "raw";

pub fn tx_of(kept: &Value, hash: &[u8; 32]) -> Option<galeed_chain::tx::Tx> {
    let raw = galeed::hexform::decode(kept.get(RAW)?.as_str()?)?;
    let mut t = galeed_chain::tx::from_raw(&raw)?;
    if t.hash != *hash {
        return None;
    }
    t.block_number = kept.get(NUMBER).and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity);
    Some(t)
}

pub struct Kept<'a> {
    record: &'a dyn Record,
    eps: &'a Endpoints,
    blocks: RefCell<BTreeMap<(u64, u64), String>>,
    txs: RefCell<BTreeMap<String, String>>,
}

impl<'a> Kept<'a> {
    pub fn new(eps: &'a Endpoints, record: &'a dyn Record) -> Kept<'a> {
        Kept { record, eps, blocks: RefCell::new(BTreeMap::new()), txs: RefCell::new(BTreeMap::new()) }
    }

    fn key(&self, chain: u64, method: &str, params: &Value) -> Option<(String, String)> {
        let Value::Arr(p) = params else { return None };
        let lower = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_ascii_lowercase);
        let number = |v: Option<&Value>| v.and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity);
        let block = |n: u64| self.blocks.borrow().get(&(chain, n)).cloned();
        match method {
            TX_METHOD | RECEIPT_METHOD => {
                let tx = lower(p.first())?;
                let at = self.txs.borrow().get(&tx).cloned()?;
                Some((format!("{method}|{at}|{tx}"), at))
            }
            BLOCK_METHOD if p.get(1) == Some(&Value::Bool(false)) => {
                let n = number(p.first())?;
                let at = block(n)?;
                Some((format!("{method}|{at}"), at))
            }
            CODE_METHOD => {
                let (addr, n) = (lower(p.first())?, number(p.get(1))?);
                match block(n) {
                    Some(at) => Some((format!("{method}|{at}|{addr}"), at)),
                    None => {
                        let child = block(n.checked_add(1)?)?;
                        Some((format!("{method}|parent:{child}|{addr}"), child))
                    }
                }
            }
            _ => None,
        }
    }

    fn names(method: &str, answer: &Value, at: &str) -> bool {
        let said = |k: &str| answer.get(k).and_then(Value::as_str).is_some_and(|h| h.eq_ignore_ascii_case(at));
        match method {
            TX_METHOD | RECEIPT_METHOD => said("blockHash"),
            BLOCK_METHOD => said("hash"),
            CODE_METHOD => answer.as_str().is_some(),
            _ => false,
        }
    }

    pub fn fact(&self, chain: u64, method: &str, params: &Value) -> Option<Value> {
        let (key, _) = self.key(chain, method, params)?;
        self.record.fact(&key)
    }

    pub fn heard(&self, chain: u64, method: &str, params: &Value, reading: &Reading) {
        let Some((key, at)) = self.key(chain, method, params) else { return };
        let Reading::Agreed { value, endpoints } = reading else { return };
        let all = self.eps.of(chain).len();
        if all >= 2 && *endpoints == all && *value != Value::Null && Kept::names(method, value, &at) {
            self.record.keep(&key, value.clone());
        }
    }

    pub fn proved(&self, chain: u64, method: &str, params: &Value, value: &Value) {
        let Some((key, at)) = self.key(chain, method, params) else { return };
        if self.eps.of(chain).len() >= 2 && *value != Value::Null && Kept::names(method, value, &at) {
            self.record.keep(&key, value.clone());
        }
    }


    pub fn proved_tx(&self, chain: u64, params: &Value, t: &galeed_chain::tx::Tx) {
        let Some((_, at)) = self.key(chain, TX_METHOD, params) else { return };
        let number = t.block_number.or_else(|| self.blocks.borrow().iter().find(|((c, _), h)| *c == chain && **h == at).map(|((_, n), _)| *n));
        let mut v = vec![(AT.to_string(), Value::Str(at))];
        if let Some(n) = number {
            v.push((NUMBER.to_string(), Value::Str(format!("0x{n:x}"))));
        }
        v.push((HASH.to_string(), Value::Str(galeed::hexform::encode(&t.hash))));
        v.push((RAW.to_string(), Value::Str(galeed::hexform::encode(&t.raw))));
        self.proved(chain, TX_METHOD, params, &Value::Obj(v));
    }



    pub fn logs_from_record(&self, chain: u64, filter: &[(String, Value)], ask: &mut dyn FnMut() -> Result<galeed_chain::logs::Got, crate::scan::ScanError>) -> Result<galeed_chain::logs::Got, crate::scan::ScanError> {
        let _ = (chain, filter);
        ask()
    }


    pub fn following(&self, chain_id: u64, logs: &[Value]) {
        for l in logs {
            let s = |k: &str| l.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
            let (Some(at), Some(tx), Some(n)) = (s("blockHash"), s("transactionHash"), l.get("blockNumber").and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)) else { continue };
            self.blocks.borrow_mut().insert((chain_id, n), at.clone());
            self.txs.borrow_mut().insert(tx, at);
        }
    }
}

#[derive(Default)]
pub struct InMemory {
    pub facts: RefCell<BTreeMap<String, Value>>,
}

impl Record for InMemory {
    fn fact(&self, key: &str) -> Option<Value> {
        self.facts.borrow().get(key).cloned()
    }
    fn keep(&self, key: &str, fact: Value) {
        self.facts.borrow_mut().insert(key.to_string(), fact);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::json;

    fn two_endpoints(fixture: &str) -> (crate::replay::Recording, Value) {
        let mut v = json::read_open(fixture.as_bytes()).unwrap();
        if let Some(Value::Obj(chains)) = v.get("rpc").cloned() {
            let doubled: Vec<(String, Value)> = chains.into_iter().map(|(c, conv)| (c, Value::Obj(vec![("alpha".into(), conv.clone()), ("beta".into(), conv)]))).collect();
            if let Value::Obj(m) = &mut v {
                m.retain(|(k, _)| k != "rpc");
                m.push(("rpc".into(), Value::Obj(doubled)));
            }
        }
        (crate::replay::read(&galeed_chain::wire::from_core(&v)).unwrap(), v.get("basis").cloned().unwrap())
    }

    fn after_log(asked: &[(String, String)]) -> usize {
        asked.iter().filter(|(_, m)| [TX_METHOD, RECEIPT_METHOD, BLOCK_METHOD, CODE_METHOD].contains(&m.as_str())).count()
    }

    fn questions(rec: &crate::replay::Recording) -> Vec<(String, String)> {
        rec.asked()
    }

    const FIXTURE: &str = include_str!("../testdata/registry-anchor.json");

    #[test]
    fn a_checked_anchor_is_not_asked_again_and_a_new_block_hash_is() {
        let (rec, basis) = two_endpoints(FIXTURE);
        let record = InMemory::default();
        let first = crate::scan::scan_kept(&rec.nodes, &rec.endpoints, &basis, &record).unwrap();
        let asked = questions(&rec);
        assert_eq!(after_log(&asked), 2 * 4 + 1, "头一趟:回执、块、两界代码两家各问;交易自证,只问一家(33)");
        assert_eq!(asked.iter().filter(|(_, m)| m == TX_METHOD).count(), 1, "交易按自己的哈希自证:一家答了即各处共用");
        assert_eq!(record.facts.borrow().len(), 5, "五件各家一致的事实进记录");
        let (again, _) = two_endpoints(FIXTURE);
        let second = crate::scan::scan_kept(&again.nodes, &again.endpoints, &basis, &record).unwrap();
        assert_eq!(after_log(&questions(&again)), 0, "第二趟:已核对的锚零追问");
        assert!(questions(&again).iter().any(|(_, m)| m == galeed_chain::logs::LOGS_METHOD), "名单照问");
        assert_eq!(json::canonical(&first.fragment).unwrap(), json::canonical(&second.fragment).unwrap(), "结论逐字节同");
        let moved = FIXTURE.replacen("\"blockHash\": \"0x4a06c29b7fc54b4400af21fef62f457e91b5bd96ba5020e342bd7eaf62e53c0d\"", "\"blockHash\": \"0x1111111111111111111111111111111111111111111111111111111111111111\"", 1);
        assert_ne!(moved, FIXTURE);
        let (third, _) = two_endpoints(&moved);
        let _ = crate::scan::scan_kept(&third.nodes, &third.endpoints, &basis, &record);
        assert_eq!(after_log(&questions(&third)), 2 * 4 + 1, "块哈希变了即当新锚重核(交易自证只问一家)");
        let facts = record.facts.borrow();
        assert_eq!(facts.keys().filter(|k| k.contains("0x1111")).count(), 2, "交易、回执、块的答里块哈希对不上新绑的那一枚:不收;只两界代码记在新那一枚下");
        assert!(facts.keys().filter(|k| k.contains("0x1111")).all(|k| k.starts_with(CODE_METHOD)));
    }

    #[test]
    fn a_record_read_back_from_its_bytes_answers_as_the_endpoints_did() {
        let (rec, basis) = two_endpoints(FIXTURE);
        let record = InMemory::default();
        let first = crate::scan::scan_kept(&rec.nodes, &rec.endpoints, &basis, &record).unwrap();
        let bytes = json::canonical(&Value::Obj(record.facts.borrow().iter().map(|(k, v)| (k.clone(), v.clone())).collect())).unwrap();
        let back = InMemory::default();
        if let Some(Value::Obj(m)) = json::read_open(&bytes) {
            for (k, v) in m {
                back.keep(&k, v);
            }
        }
        let (again, _) = two_endpoints(FIXTURE);
        let second = crate::scan::scan_kept(&again.nodes, &again.endpoints, &basis, &back).expect("读回的记录照答");
        assert_eq!(json::canonical(&first.fragment).unwrap(), json::canonical(&second.fragment).unwrap());
    }

    #[test]
    fn a_single_source_fact_is_never_kept() {
        let v = json::read_open(FIXTURE.as_bytes()).unwrap();
        let rec = crate::replay::read(&galeed_chain::wire::from_core(&v)).unwrap();
        let record = InMemory::default();
        crate::scan::scan_kept(&rec.nodes, &rec.endpoints, v.get("basis").unwrap(), &record).unwrap();
        assert!(record.facts.borrow().is_empty());
    }
}
