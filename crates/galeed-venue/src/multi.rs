use galeed::hexform;
use galeed::json::Value;
use galeed_chain::consensus::{self, Reading};
use galeed_chain::endpoints::{Endpoints, Nodes};
use galeed_chain::phase;
use std::collections::BTreeSet;
use std::sync::Mutex;

pub const ADDRESS: &str = "0xca11bde05977b3631167028862be2a173976ca11";
pub const CODE_HASH: &str = "0xd5c15df687b16f2ff992fc8d767b4216323184a2bbc6ee2f9c398c318e770891";
const AGGREGATE3: [u8; 4] = [0x82, 0xad, 0x56, 0xcb];
pub const CHUNK: usize = 100;

static CARRIES: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
static CHECKED: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());

pub fn build_has(chain_id: u64) {
    CARRIES.lock().unwrap_or_else(|e| e.into_inner()).insert(chain_id);
}

pub fn active(chain_id: u64) -> bool {
    phase::current().is_some() && CARRIES.lock().unwrap_or_else(|e| e.into_inner()).contains(&chain_id)
}

fn call_params(to: &str, data: &[u8], block: &Value) -> Value {
    Value::Arr(vec![crate::read::call_object(to, data), block.clone()])
}

pub fn ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, calls: &[(String, Vec<u8>)]) -> usize {
    let aggregate = active(chain_id);
    if !aggregate && galeed_chain::action::current().is_none() {
        return 0;
    }
    let Ok((head, _)) = consensus::head_block(rpc, eps, chain_id) else { return 0 };
    let block = consensus::block_tag(head);
    let mut left: Vec<&(String, Vec<u8>)> = Vec::new();
    for c in calls {
        if !left.contains(&c) && phase::kept(rpc, eps, chain_id, crate::read::CALL_METHOD, &call_params(&c.0, &c.1, &block)).is_none() {
            left.push(c);
        }
    }
    if left.len() < 2 {
        return 0;
    }
    if !aggregate || !is_multicall3(rpc, eps, chain_id, &block) {
        let asks: Vec<galeed_chain::proved::Ask> = left.iter().map(|(to, data)| (crate::read::CALL_METHOD.to_string(), call_params(to, data, &block))).collect();
        galeed_chain::proved::ask_ahead(rpc, eps.of(chain_id), &asks);
        return 0;
    }
    let mut kept = 0;
    for part in left.chunks(CHUNK) {
        let Some(data) = encode(part) else { continue };
        let Reading::Agreed { value, endpoints } = consensus::load_bearing(rpc, eps, chain_id, crate::read::CALL_METHOD, &call_params(ADDRESS, &data, &block)) else { continue };
        let Some(rows) = value.as_str().and_then(crate::deployment::code_bytes).and_then(|out| decode(&out, part.len())) else { continue };
        for ((to, data), row) in part.iter().zip(rows) {
            let Some(bytes) = row else { continue };
            phase::keep(rpc, eps, chain_id, crate::read::CALL_METHOD, &call_params(to, data, &block), &Reading::Agreed { value: Value::Str(hexform::encode(&bytes)), endpoints });
            kept += 1;
        }
    }
    kept
}

fn is_multicall3(rpc: &Nodes, eps: &Endpoints, chain_id: u64, block: &Value) -> bool {
    if CHECKED.lock().unwrap_or_else(|e| e.into_inner()).contains(&chain_id) {
        return true;
    }
    let read = consensus::load_bearing(rpc, eps, chain_id, "eth_getCode", &Value::Arr(vec![Value::Str(ADDRESS.to_string()), block.clone()]));
    let ok = read.agreed_value().and_then(Value::as_str).and_then(crate::deployment::code_bytes).is_some_and(|code| !code.is_empty() && hexform::encode(&galeed::cryptox::keccak256(&code)) == CODE_HASH);
    if ok {
        CHECKED.lock().unwrap_or_else(|e| e.into_inner()).insert(chain_id);
    }
    ok
}

fn word(n: usize) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&(n as u64).to_be_bytes());
    w
}

fn padded_len(n: usize) -> usize {
    n.div_ceil(32) * 32
}

pub fn encode(calls: &[&(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let mut head = AGGREGATE3.to_vec();
    head.extend(word(32));
    head.extend(word(calls.len()));
    let mut offsets = Vec::with_capacity(calls.len());
    let mut tails = Vec::new();
    let mut at = 32 * calls.len();
    for (to, data) in calls {
        let address = hexform::decode(&to.to_ascii_lowercase()).filter(|a| a.len() == 20)?;
        offsets.extend(word(at));
        let mut t = vec![0u8; 12];
        t.extend(address);
        t.extend(word(1));
        t.extend(word(96));
        t.extend(word(data.len()));
        t.extend(data.iter());
        t.resize(t.len() + padded_len(data.len()) - data.len(), 0);
        at += t.len();
        tails.extend(t);
    }
    head.extend(offsets);
    head.extend(tails);
    Some(head)
}

pub fn decode(out: &[u8], n: usize) -> Option<Vec<Option<Vec<u8>>>> {
    let at = |p: usize| -> Option<usize> {
        let w = out.get(p..p.checked_add(32)?)?;
        if w[..24].iter().any(|b| *b != 0) {
            return None;
        }
        usize::try_from(u64::from_be_bytes(w[24..].try_into().ok()?)).ok()
    };
    let array = at(0)?;
    if at(array)? != n {
        return None;
    }
    let base = array.checked_add(32)?;
    (0..n)
        .map(|i| {
            let row = base.checked_add(at(base.checked_add(i.checked_mul(32)?)?)?)?;
            let ok = match at(row)? {
                0 => false,
                1 => true,
                _ => return None,
            };
            let bytes = row.checked_add(at(row.checked_add(32)?)?)?;
            let len = at(bytes)?;
            let start = bytes.checked_add(32)?;
            let data = out.get(start..start.checked_add(len)?)?.to_vec();
            Some(ok.then_some(data))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aggregate_is_written_in_the_abi_form() {
        let calls = [("0x00000000000000000000000000000000000000a1".to_string(), vec![0x09, 0x1d, 0xc3, 0xe2, 0xaa]), ("0x00000000000000000000000000000000000000B2".to_string(), vec![0x55, 0x92, 0x9b, 0x7e])];
        let refs: Vec<&(String, Vec<u8>)> = calls.iter().collect();
        let want = "0x82ad56cb00000000000000000000000000000000000000000000000000000000000000200000000000000000000000000000000000000000000000000000000000000002000000000000000000000000000000000000000000000000000000000000004000000000000000000000000000000000000000000000000000000000000000e000000000000000000000000000000000000000000000000000000000000000a1000000000000000000000000000000000000000000000000000000000000000100000000000000000000000000000000000000000000000000000000000000600000000000000000000000000000000000000000000000000000000000000005091dc3e2aa00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000b200000000000000000000000000000000000000000000000000000000000000010000000000000000000000000000000000000000000000000000000000000060000000000000000000000000000000000000000000000000000000000000000455929b7e00000000000000000000000000000000000000000000000000000000";
        assert_eq!(hexform::encode(&encode(&refs).unwrap()), want);
        assert_eq!(encode(&[&("0x12".to_string(), vec![])]), None, "收件不是地址即不写");
    }

    pub(crate) fn answer_of(rows: &[Option<Vec<u8>>]) -> Vec<u8> {
        let mut head = word(32).to_vec();
        head.extend(word(rows.len()));
        let mut tails = Vec::new();
        let mut at = 32 * rows.len();
        for r in rows {
            head.extend(word(at));
            let b = r.clone().unwrap_or_default();
            let mut t = word(usize::from(r.is_some())).to_vec();
            t.extend(word(64));
            t.extend(word(b.len()));
            t.extend(b.iter());
            t.resize(t.len() + padded_len(b.len()) - b.len(), 0);
            at += t.len();
            tails.extend(t);
        }
        head.extend(tails);
        head
    }

    #[test]
    fn the_answer_is_read_strictly() {
        let rows = vec![Some(vec![0xff; 33]), None];
        let a = answer_of(&rows);
        assert_eq!(decode(&a, 2), Some(rows.clone()));
        assert_eq!(decode(&a, 3), None, "行数对不上");
        let mut bad = a.clone();
        bad[4 * 32 + 31] = 2;
        assert_eq!(decode(&bad, 2), None, "成败栏只认 0 与 1");
        assert_eq!(decode(&a[..a.len() - 40], 2), None, "截短即读不成");
    }

    #[test]
    fn views_are_kept_only_where_every_node_answered_the_aggregate_alike() {
        use galeed_chain::rpc::{Endpoint, Trouble};
        use galeed_chain::wire::{self, W};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let code = include_str!("../tests/data/multicall3.code").trim().to_string();
        let calls = vec![("0x00000000000000000000000000000000000000a1".to_string(), vec![1u8, 2, 3, 4]), ("0x00000000000000000000000000000000000000a2".to_string(), vec![5u8, 6, 7, 8])];
        let answer = hexform::encode(&answer_of(&[Some(vec![0x11; 32]), None]));
        struct Node(String, String, String, Arc<AtomicUsize>, bool);
        impl Endpoint for Node {
            fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
                if method == "eth_call" {
                    self.3.fetch_add(1, Ordering::SeqCst);
                }
                let q = |s: &str| wire::parse(format!("\"{s}\"").as_bytes()).unwrap();
                match method {
                    "eth_blockNumber" => Ok(q("0x9")),
                    "eth_getCode" if self.4 => Ok(q(&self.1)),
                    "eth_getCode" => Ok(q("0x6001")),
                    "eth_call" if galeed::json::canonical_text(&galeed_chain::form::own(params.clone())).contains(ADDRESS) => Ok(q(&self.2)),
                    _ => Err(Trouble::Node("{\"code\":-32000,\"message\":\"not on the tape\"}".into())),
                }
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let asked = Arc::new(AtomicUsize::new(0));
        let nodes = |real: bool| {
            let (code, answer, asked) = (code.clone(), answer.clone(), asked.clone());
            Nodes::new(move |name| (format!("mc-{name}-{real}"), Ok(Box::new(Node(name.to_string(), code.clone(), answer.clone(), asked.clone(), real)) as Box<dyn Endpoint + Send>)))
        };
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":4401,"endpoints":["a","b"]},{"chainId":4402,"endpoints":["a","b"]},{"chainId":4403,"endpoints":["a"]}]}"#).unwrap();
        build_has(4401);
        build_has(4403);
        let held = |n: &Nodes, chain: u64, i: usize| phase::kept(n, &eps, chain, crate::read::CALL_METHOD, &call_params(&calls[i].0, &calls[i].1, &consensus::block_tag(9)));
        let real = nodes(true);
        assert_eq!(ahead(&real, &eps, 4401, &calls), 0, "轮外不读");
        let _round = phase::open();
        assert_eq!(ahead(&real, &eps, 4402, &calls), 0, "本版没说带 Multicall3 的链不读");
        assert_eq!(ahead(&nodes(false), &eps, 4401, &calls), 0, "别的码不读");
        assert_eq!(ahead(&real, &eps, 4403, &calls), 0, "只一家答,不留");
        assert_eq!(ahead(&real, &eps, 4401, &calls), 1, "两家同答:成的那件留下");
        assert!(held(&real, 4401, 0).is_some_and(|r| r.green()), "那件的读数在轮里");
        assert!(held(&real, 4401, 1).is_none(), "败了那件不留,照旧单问");
        let before = asked.load(Ordering::SeqCst);
        assert_eq!(ahead(&real, &eps, 4401, &calls[..1]), 0, "轮里已有的不再问");
        assert_eq!(asked.load(Ordering::SeqCst), before, "聚合一问也不多");
    }
}
