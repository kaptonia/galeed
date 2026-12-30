use galeed::audit::Verdict;
use galeed::hexform;
use galeed::json::Value;

pub trait Kits {
    fn kit(&self, hash: &str) -> Option<Value>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub tx: String,
    pub sender: String,
    pub block_timestamp: u64,
    pub verdict: Option<Verdict>,
    pub emitter_code_hash: Option<[u8; 32]>,
}

pub fn given(kits: &dyn Kits, chain: u64, log: &Value) -> Option<Given> {
    let s = |k: &str| log.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
    let Some(Value::Arr(topics)) = log.get("topics") else { return None };
    let hash = topics.get(2)?.as_str()?.to_ascii_lowercase();
    let (block_hash, tx, emitter) = (s("blockHash")?, s("transactionHash")?, s("address")?);
    let number = log.get("blockNumber").and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)?;
    let kit = kits.kit(&hash)?;
    let galeed::kit::Judgment::Shows(shown) = galeed::kit::judge(&kit) else { return None };
    let kit_emitter = kit.get("emitter").and_then(Value::as_str).map(str::to_ascii_lowercase)?;
    let bound = shown.chain_id == chain
        && hexform::encode(&shown.hash) == hash
        && hexform::encode(&shown.block_hash) == block_hash
        && shown.block_number == number
        && hexform::encode(&shown.tx) == tx
        && kit_emitter == emitter;
    if !bound {
        return None;
    }
    let verdict = match shown.verdict {
        galeed::audit::VERDICT_COUNTED => Some(Verdict::Counted),
        galeed::audit::VERDICT_VOID => Some(Verdict::Void),
        _ => None,
    };
    Some(Given { tx, sender: hexform::encode(&shown.sender), block_timestamp: shown.block_timestamp, verdict, emitter_code_hash: shown.emitter_code_hash })
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::cryptox::{self, Privkey};
    use galeed::rlp::{self, Rlp};
    use galeed_chain::endpoints::{Endpoints, Nodes};
    use galeed_chain::rpc::{Endpoint, Trouble};
    use galeed_chain::wire::{self, W};
    use std::sync::{Arc, Mutex};

    const CHAIN: u64 = 7;

    fn list(items: Vec<Vec<u8>>) -> Vec<u8> {
        let decoded: Vec<Rlp<'_>> = items.iter().map(|x| rlp::decode(x).unwrap()).collect();
        rlp::encode(&Rlp::List(decoded))
    }
    fn bstr(b: &[u8]) -> Vec<u8> {
        rlp::encode(&Rlp::Bytes(b))
    }
    fn u(n: u64) -> Vec<u8> {
        bstr(&rlp::uint_bytes(n))
    }
    fn hp(path: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut it = path.iter();
        if path.len() % 2 == 1 {
            out.push(0x30 | it.next().unwrap());
        } else {
            out.push(0x20);
        }
        let rest: Vec<u8> = it.copied().collect();
        for pair in rest.chunks(2) {
            out.push((pair[0] << 4) | pair[1]);
        }
        out
    }
    fn nibbles(k: &[u8]) -> Vec<u8> {
        k.iter().flat_map(|b| [b >> 4, b & 0xf]).collect()
    }
    fn trie(pairs: &[(Vec<u8>, Vec<u8>)]) -> ([u8; 32], Vec<Vec<u8>>) {
        if let [(k, v)] = pairs {
            let leaf = list(vec![bstr(&hp(&nibbles(k))), bstr(v)]);
            return (cryptox::keccak256(&leaf), vec![leaf]);
        }
        let mut slots: Vec<Vec<u8>> = vec![bstr(&[]); 16];
        let mut nodes = Vec::new();
        for (k, v) in pairs {
            let n = nibbles(k);
            let leaf = list(vec![bstr(&hp(&n[1..])), bstr(v)]);
            slots[usize::from(n[0])] = if leaf.len() >= 32 { bstr(&cryptox::keccak256(&leaf)) } else { leaf.clone() };
            nodes.push(leaf);
        }
        slots.push(bstr(&[]));
        let branch = list(slots);
        nodes.push(branch.clone());
        (cryptox::keccak256(&branch), nodes)
    }
    fn hex(b: &[u8]) -> String {
        hexform::encode(b)
    }
    fn hexl(l: &[Vec<u8>]) -> Value {
        Value::Arr(l.iter().map(|x| Value::Str(hex(x))).collect())
    }
    fn q(n: u64) -> String {
        format!("0x{n:x}")
    }
    fn qb(b: &[u8; 32]) -> String {
        let digits = hex(&rlp::uint_bytes_of(b));
        let d = digits.trim_start_matches("0x").trim_start_matches('0');
        format!("0x{}", if d.is_empty() { "0" } else { d })
    }

    struct Chain {
        header: Vec<u8>,
        parent: Vec<u8>,
        tx: Vec<u8>,
        tx_proof: Vec<Vec<u8>>,
        rc_proof: Vec<Vec<u8>>,
        before: Vec<Vec<u8>>,
        after: Vec<Vec<u8>>,
        proof_before: Vec<Vec<u8>>,
        proof_after: Vec<Vec<u8>>,
        roots: ([u8; 32], [u8; 32], [u8; 32]),
        registry: [u8; 20],
        sender: [u8; 20],
        hash: [u8; 32],
        data: Vec<u8>,
        input: Vec<u8>,
        sig: galeed::cryptox::Sig,
        coded: bool,
        rc_root: [u8; 32],
        empty_root: [u8; 32],
    }

    fn abi_bytes(b: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; 32];
        out[31] = 32;
        let mut len = [0u8; 32];
        len[24..].copy_from_slice(&(b.len() as u64).to_be_bytes());
        out.extend_from_slice(&len);
        out.extend_from_slice(b);
        out.extend(std::iter::repeat_n(0u8, (32 - b.len() % 32) % 32));
        out
    }

    fn build(coded: bool) -> Chain {
        build_with(coded, b"entry t165")
    }

    fn build_with(coded: bool, entry: &[u8]) -> Chain {
        let key = Privkey::from_bytes(&[0x16; 32]).unwrap();
        let sender = key.address();
        let entry = entry.to_vec();
        let hash = cryptox::sha256(&entry);
        let registry = [0xabu8; 20];
        let mut input = vec![0x55, 0x66, 0x77, 0x88];
        input.extend_from_slice(&hash);
        input.extend_from_slice(&abi_bytes(&entry));
        let fields = vec![u(CHAIN), u(2), u(1), u(2), u(100_000), bstr(&registry), u(0), bstr(&input), list(vec![])];
        let mut pre = vec![0x02];
        pre.extend_from_slice(&list(fields.clone()));
        let sig = key.sign(&cryptox::keccak256(&pre));
        let mut all = fields;
        all.extend([u(u64::from(sig.v - 27)), bstr(&rlp::uint_bytes_of(&sig.r)), bstr(&rlp::uint_bytes_of(&sig.s))]);
        let mut tx = vec![0x02];
        tx.extend_from_slice(&list(all));
        let carried0 = cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes());
        let mut topic1 = [0u8; 32];
        topic1[12..].copy_from_slice(&sender);
        let data = abi_bytes(&entry);
        let log = list(vec![bstr(&registry), list(vec![bstr(&carried0), bstr(&topic1), bstr(&hash)]), bstr(&data)]);
        let mut rc = vec![0x02];
        rc.extend_from_slice(&list(vec![u(1), u(50_000), bstr(&[0u8; 256]), list(vec![log])]));
        let (tx_root, tx_proof) = trie(&[(bstr(&[]), tx.clone())]);
        let (rc_root, rc_proof) = trie(&[(bstr(&[]), rc)]);
        let empty_root = cryptox::keccak256(&bstr(&[]));
        let account = |code: bool| list(vec![u(1), u(1_000_000), bstr(&empty_root), bstr(&if code { cryptox::keccak256(b"code") } else { cryptox::keccak256(b"") })]);
        let mut state = vec![(cryptox::keccak256(&sender).to_vec(), account(false))];
        let (state_before, before) = trie(&state);
        state[0].1 = account(coded);
        state.push((cryptox::keccak256(&registry).to_vec(), account(true)));
        assert_ne!(nibbles(&state[0].0)[0], nibbles(&state[1].0)[0], "两枚键首半字节不同,一层分叉即够");
        let (state_after, after) = trie(&state);
        let proof_after = vec![after.last().unwrap().clone(), after[0].clone()];
        let proof_before = before.clone();
        let head = |parent: [u8; 32], number: u64, ts: u64, st: [u8; 32], txs: [u8; 32], rcs: [u8; 32]| {
            list(vec![bstr(&parent), bstr(&[0u8; 32]), bstr(&[0u8; 20]), bstr(&st), bstr(&txs), bstr(&rcs), bstr(&[0u8; 256]), u(0), u(number), u(30_000_000), u(50_000), u(ts), bstr(b""), bstr(&[0u8; 32]), bstr(&[0u8; 8])])
        };
        let parent = head([0x55u8; 32], 9, 1000, state_before, empty_root, empty_root);
        let header = head(cryptox::keccak256(&parent), 10, 1010, state_after, tx_root, rc_root);
        Chain { header, parent, tx, tx_proof, rc_proof, before, after, proof_before, proof_after, roots: (state_before, state_after, tx_root), registry, sender, hash, data, input, sig, coded, rc_root, empty_root }
    }

    impl Chain {
        fn block_hash(&self) -> [u8; 32] {
            cryptox::keccak256(&self.header)
        }
        fn tx_hash(&self) -> [u8; 32] {
            cryptox::keccak256(&self.tx)
        }
        fn kit(&self, before: bool, emitter_proof: bool) -> Value {
            let mut m: Vec<(String, Value)> = vec![
                ("chainId".into(), Value::Int(CHAIN)),
                ("hash".into(), Value::Str(hex(&self.hash))),
                ("emitter".into(), Value::Str(hex(&self.registry))),
                ("header".into(), Value::Str(hex(&self.header))),
                ("parentHeader".into(), Value::Str(hex(&self.parent))),
                ("txIndex".into(), Value::Int(0)),
                ("txProof".into(), hexl(&self.tx_proof)),
                ("receiptProof".into(), hexl(&self.rc_proof)),
                ("accountProofAfter".into(), hexl(&self.after)),
            ];
            if before {
                m.push(("accountProofBefore".into(), hexl(&self.before)));
            }
            if emitter_proof {
                m.push(("emitterProof".into(), hexl(&self.after)));
            }
            Value::Obj(m)
        }
        fn log(&self) -> Value {
            let mut topic1 = [0u8; 32];
            topic1[12..].copy_from_slice(&self.sender);
            Value::Obj(vec![
                ("address".into(), Value::Str(hex(&self.registry))),
                ("blockHash".into(), Value::Str(hex(&self.block_hash()))),
                ("blockNumber".into(), Value::Str(q(10))),
                ("data".into(), Value::Str(hex(&self.data))),
                ("logIndex".into(), Value::Str(q(0))),
                ("topics".into(), Value::Arr(vec![Value::Str(hex(&cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes()))), Value::Str(hex(&topic1)), Value::Str(hex(&self.hash))])),
                ("transactionHash".into(), Value::Str(hex(&self.tx_hash()))),
                ("transactionIndex".into(), Value::Str(q(0))),
            ])
        }
        fn answer(&self, method: &str, params: &Value) -> Value {
            let p = |i: usize| params.as_arr().and_then(|a| a.get(i)).cloned().unwrap_or(Value::Null);
            let block_hash = Value::Str(hex(&self.block_hash()));
            match method {
                "eth_chainId" => Value::Str(q(CHAIN)),
                "eth_blockNumber" => Value::Str(q(20)),
                "eth_getLogs" => {
                    let f = p(0);
                    let at = |k: &str| f.get(k).and_then(Value::as_str).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok());
                    let inside = at("fromBlock").unwrap_or(0) <= 10 && at("toBlock").unwrap_or(u64::MAX) >= 10;
                    Value::Arr(if inside { vec![self.log()] } else { Vec::new() })
                }
                "eth_getTransactionByHash" => Value::Obj(vec![
                    ("accessList".into(), Value::Arr(Vec::new())),
                    ("blockHash".into(), block_hash),
                    ("blockNumber".into(), Value::Str(q(10))),
                    ("chainId".into(), Value::Str(q(CHAIN))),
                    ("from".into(), Value::Str(hex(&self.sender))),
                    ("gas".into(), Value::Str(q(100_000))),
                    ("hash".into(), Value::Str(hex(&self.tx_hash()))),
                    ("input".into(), Value::Str(hex(&self.input))),
                    ("maxFeePerGas".into(), Value::Str(q(2))),
                    ("maxPriorityFeePerGas".into(), Value::Str(q(1))),
                    ("nonce".into(), Value::Str(q(2))),
                    ("r".into(), Value::Str(qb(&self.sig.r))),
                    ("s".into(), Value::Str(qb(&self.sig.s))),
                    ("to".into(), Value::Str(hex(&self.registry))),
                    ("transactionIndex".into(), Value::Str(q(0))),
                    ("type".into(), Value::Str(q(2))),
                    ("v".into(), Value::Str(q(u64::from(self.sig.v - 27)))),
                    ("value".into(), Value::Str(q(0))),
                    ("yParity".into(), Value::Str(q(u64::from(self.sig.v - 27)))),
                ]),
                "eth_getTransactionReceipt" => Value::Obj(vec![("blockHash".into(), block_hash), ("blockNumber".into(), Value::Str(q(10))), ("status".into(), Value::Str(q(1))), ("transactionHash".into(), Value::Str(hex(&self.tx_hash())))]),
                "eth_getBlockByNumber" => Value::Obj(vec![("hash".into(), block_hash), ("number".into(), Value::Str(q(10))), ("timestamp".into(), Value::Str(q(1010)))]),
                "eth_getBlockByHash" => {
                    let asked = p(0).as_str().unwrap_or_default().to_string();
                    let (state_before, state_after, tx_root) = self.roots;
                    let (raw, parent, number, ts, st, txs, rcs) = if asked == hex(&self.block_hash()) {
                        (&self.header, cryptox::keccak256(&self.parent), 10u64, 1010u64, state_after, tx_root, self.rc_root)
                    } else if asked == hex(&cryptox::keccak256(&self.parent)) {
                        (&self.parent, [0x55u8; 32], 9, 1000, state_before, self.empty_root, self.empty_root)
                    } else {
                        return Value::Null;
                    };
                    let _ = raw;
                    Value::Obj(vec![
                        ("difficulty".into(), Value::Str(q(0))),
                        ("extraData".into(), Value::Str("0x".into())),
                        ("gasLimit".into(), Value::Str(q(30_000_000))),
                        ("gasUsed".into(), Value::Str(q(50_000))),
                        ("hash".into(), Value::Str(asked.clone())),
                        ("logsBloom".into(), Value::Str(hex(&[0u8; 256]))),
                        ("miner".into(), Value::Str(hex(&[0u8; 20]))),
                        ("mixHash".into(), Value::Str(hex(&[0u8; 32]))),
                        ("nonce".into(), Value::Str(hex(&[0u8; 8]))),
                        ("number".into(), Value::Str(q(number))),
                        ("parentHash".into(), Value::Str(hex(&parent))),
                        ("receiptsRoot".into(), Value::Str(hex(&rcs))),
                        ("sha3Uncles".into(), Value::Str(hex(&[0u8; 32]))),
                        ("stateRoot".into(), Value::Str(hex(&st))),
                        ("timestamp".into(), Value::Str(q(ts))),
                        ("transactionsRoot".into(), Value::Str(hex(&txs))),
                    ])
                }
                "eth_getProof" => {
                    let proof = if p(2).as_str() == Some(q(9).as_str()) { &self.proof_before } else { &self.proof_after };
                    Value::Obj(vec![("accountProof".into(), hexl(proof))])
                }
                "eth_getCode" => {
                    let who = p(0).as_str().unwrap_or_default().to_ascii_lowercase();
                    let at = p(1).as_str().unwrap_or_default().to_string();
                    let code = if who == hex(&self.registry) || (self.coded && who == hex(&self.sender) && at == q(10)) { hex(b"code") } else { "0x".to_string() };
                    Value::Str(code)
                }
                _ => Value::Null,
            }
        }
    }

    struct Node(String, Arc<Chain>, Arc<Mutex<Vec<String>>>);

    impl Endpoint for Node {
        fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
            self.2.lock().unwrap().push(method.to_string());
            Ok(wire::written(&self.1.answer(method, &galeed_chain::form::own(params.clone()))))
        }
        fn call_batch(&mut self, asks: &[galeed_chain::rpc::Ask<'_>]) -> Option<Result<galeed_chain::rpc::Batched, Trouble>> {
            Some(Ok(asks.iter().map(|(m, p)| Some(self.call(m, p))).collect()))
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    struct Held(BTreeMap<String, Value>);
    use std::collections::BTreeMap;

    impl Kits for Held {
        fn kit(&self, hash: &str) -> Option<Value> {
            self.0.get(hash).cloned()
        }
    }

    fn scan(c: &Arc<Chain>, basis: &Value, kits: Option<&Held>) -> (Vec<u8>, usize, Vec<String>) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (cc, aa) = (c.clone(), asked.clone());
        let nodes = Nodes::new(move |name| (format!("t165#{name}"), Ok(Box::new(Node(format!("t165#{name}"), cc.clone(), aa.clone())) as Box<dyn Endpoint + Send>)));
        let eps = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":{CHAIN},"endpoints":["alpha","beta"]}}]}}"#).as_bytes()).unwrap();
        let got = crate::scan::scan_from(&nodes, &eps, basis, None, kits.map(|k| k as &dyn Kits)).expect("扫得成");
        let after: Vec<String> = asked.lock().unwrap().iter().filter(|m| !["eth_chainId", "eth_blockNumber", "eth_getLogs"].contains(&m.as_str())).cloned().collect();
        (galeed::json::canonical(&got.fragment).unwrap(), got.kits, after)
    }

    fn basis(c: &Chain, class: bool) -> Value {
        let registries = if class { format!(r#"[{{"codeHash":"{}"}}]"#, hex(&cryptox::keccak256(b"code"))) } else { format!(r#"["{}"]"#, hex(&c.registry)) };
        galeed::json::read_open(format!(r#"{{"chains":[{{"chainId":{CHAIN},"fromBlock":0,"registries":{registries},"senders":["{}"],"toBlock":15}}]}}"#, hex(&c.sender)).as_bytes()).unwrap()
    }

    fn held(c: &Chain, kit: Value) -> Held {
        Held(BTreeMap::from([(hex(&c.hash), kit)]))
    }

    #[test]
    fn a_kit_bound_to_its_log_answers_the_anchor_and_the_audit_input_is_the_same_bytes() {
        let clean = Arc::new(build(false));
        let coded = Arc::new(build(true));
        let verdict = |bytes: &[u8]| galeed::json::read_open(bytes).and_then(|v| v.get("anchors").and_then(|a| a.as_arr().and_then(|a| a.first().cloned()))).and_then(|r| r.get("verdict").and_then(Value::as_str).map(str::to_string));
        for (c, form, want) in [(&clean, "计入", galeed::audit::VERDICT_COUNTED), (&coded, "作废", galeed::audit::VERDICT_VOID)] {
            let b = basis(c, false);
            let (bare, none, asked) = scan(c, &b, None);
            assert!(!asked.is_empty(), "{form}:全取那一趟向节点问了锚的事实");
            let (with, used, after) = scan(c, &b, Some(&held(c, c.kit(true, false))));
            assert_eq!((none, used), (0, 1), "{form}:包答了一条锚");
            assert_eq!(bare, with, "{form}:审计输入逐字节同");
            assert_eq!(verdict(&with).as_deref(), Some(want), "{form}");
            assert!(after.is_empty(), "{form}:日志之外零问,问了 {after:?}");
        }
        let b = basis(&clean, false);
        let (bare, _, _) = scan(&clean, &b, None);
        let (with, used, after) = scan(&clean, &b, Some(&held(&clean, clean.kit(false, false))));
        assert_eq!(bare, with, "缺一处边界证明:审计输入逐字节同");
        assert_eq!(used, 1);
        assert!(after.iter().all(|m| m == "eth_getCode") && !after.is_empty(), "只边界之码退回节点,问了 {after:?}");
        let b = basis(&clean, true);
        let (bare, _, _) = scan(&clean, &b, None);
        let (with, _, after) = scan(&clean, &b, Some(&held(&clean, clean.kit(true, true))));
        assert_eq!(bare, with, "类目发射者(包带发射者证明):逐字节同");
        assert!(after.is_empty(), "类目发射者之码由包答,问了 {after:?}");
        let (with, _, after) = scan(&clean, &b, Some(&held(&clean, clean.kit(true, false))));
        assert_eq!(bare, with, "类目发射者(包不带发射者证明):逐字节同");
        assert!(after.iter().all(|m| m == "eth_getCode") && !after.is_empty(), "发射者之码退回节点,问了 {after:?}");
    }

    #[test]
    fn a_kit_that_does_not_bind_to_the_log_leaves_the_anchor_to_the_nodes() {
        let clean = Arc::new(build(false));
        let b = basis(&clean, false);
        let (bare, _, full) = scan(&clean, &b, None);
        let mut broken = clean.kit(true, false);
        if let Value::Obj(m) = &mut broken {
            for (k, v) in m.iter_mut() {
                if k == "header" {
                    let mut h = clean.header.clone();
                    h[40] ^= 1;
                    *v = Value::Str(hex(&h));
                }
            }
        }
        let other = Arc::new(build_with(true, b"another anchor"));
        for (form, kit) in [("包改一字节", broken), ("别家锚的包", other.kit(true, false))] {
            let (with, used, after) = scan(&clean, &b, Some(&held(&clean, kit)));
            assert_eq!(used, 0, "{form}:不由包答");
            assert_eq!(with, bare, "{form}:审计输入同全取");
            assert_eq!(after, full, "{form}:整条退回节点,问法同全取");
        }
        let mut stray = held(&clean, clean.kit(true, false));
        stray.0.insert(hex(&other.hash), other.kit(true, false));
        let (with, used, _) = scan(&clean, &b, Some(&stray));
        assert_eq!((with, used), (scan(&clean, &b, Some(&held(&clean, clean.kit(true, false)))).0, 1), "日志里没有的锚,带了包也不进结论");
    }
}
