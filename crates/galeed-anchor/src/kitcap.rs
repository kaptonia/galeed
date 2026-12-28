use crate::codehash::hex_bytes;
use crate::trie::{index_key, Trie};
use galeed::cryptox;
use galeed::hexform;
use galeed::json::Value;
use galeed::rlp::{self, Rlp};
use galeed_chain::chaintime::{hex_quantity, BLOCK_METHOD};
use galeed_chain::consensus::load_bearing;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;
use galeed_chain::judge_own::{HEADER_FIELDS, HEADER_REQUIRED, HEADER_SCALARS};

pub const RECEIPT_METHOD: &str = "eth_getTransactionReceipt";
pub const BLOCK_RECEIPTS_METHOD: &str = "eth_getBlockReceipts";
pub const RAW_TX_METHOD: &str = "eth_getRawTransactionByHash";
pub const PROOF_METHOD: &str = "eth_getProof";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    Unread { what: &'static str, reading: String, who: Vec<(String, String)> },
    HeaderMismatch,
    ParentMismatch,
    TxRootMismatch,
    ReceiptRootMismatch,
    IndexMismatch,
    NoParent,
    SelfJudge { reason: String },
    HeaderField { field: String },
}

impl CaptureError {
    pub fn kind(&self) -> &'static str {
        match self {
            CaptureError::Unread { .. } => "unread",
            CaptureError::HeaderMismatch => "header-mismatch",
            CaptureError::ParentMismatch => "parent-mismatch",
            CaptureError::TxRootMismatch => "tx-root-mismatch",
            CaptureError::ReceiptRootMismatch => "receipt-root-mismatch",
            CaptureError::IndexMismatch => "index-mismatch",
            CaptureError::NoParent => "no-parent",
            CaptureError::SelfJudge { .. } => "self-judge",
            CaptureError::HeaderField { .. } => "header-field",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("error".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            CaptureError::Unread { what, reading, who } => {
                m.push(("what".to_string(), Value::Str((*what).to_string())));
                m.push(("reading".to_string(), Value::Str(reading.clone())));
                if !who.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(who)));
                }
            }
            CaptureError::SelfJudge { reason } => m.push(("reason".to_string(), Value::Str(reason.clone()))),
            CaptureError::HeaderField { field } => m.push(("field".to_string(), Value::Str(field.clone()))),
            _ => {}
        }
        Value::Obj(m)
    }
}

pub fn method_of(what: &str) -> Option<&'static str> {
    Some(match what {
        "receipt" => RECEIPT_METHOD,
        "block" | "parent-block" => BLOCK_METHOD,
        "block-receipts" => BLOCK_RECEIPTS_METHOD,
        "account-proof" => PROOF_METHOD,
        "raw-tx" => RAW_TX_METHOD,
        _ => return None,
    })
}

pub const OF_THE_LANDED_BLOCK: [&str; 4] = [BLOCK_METHOD, BLOCK_RECEIPTS_METHOD, PROOF_METHOD, RAW_TX_METHOD];

fn read(rpc: &Nodes, eps: &Endpoints, chain: u64, method: &str, params: Value, what: &'static str, weakest: &mut &'static str) -> Result<Value, CaptureError> {
    let mut pauses = if OF_THE_LANDED_BLOCK.contains(&method) { galeed_chain::judge_own::not_yet_pauses() } else { Vec::new() }.into_iter();
    loop {
        let reading = load_bearing(rpc, eps, chain, method, &params);
        let got = match (reading.agreed_value(), reading.single_source_value()) {
            (Some(v), _) if *v != Value::Null => Ok((v.clone(), false)),
            (None, Some(v)) if *v != Value::Null => Ok((v.clone(), true)),
            (Some(_), _) | (None, Some(_)) => Err(CaptureError::Unread { what, reading: "null".into(), who: reading.who_said() }),
            _ => Err(CaptureError::Unread { what, reading: reading.kind().to_string(), who: reading.who_said() }),
        };
        match got {
            Ok((v, single)) => {
                if single {
                    *weakest = SOURCING_SINGLE;
                }
                return Ok(v);
            }
            Err(unread) => match pauses.next() {
                Some(p) => galeed_chain::action::step_aside(p),
                None => return Err(unread),
            },
        }
    }
}

pub use galeed_chain::consensus::{SOURCING_AGREED, SOURCING_SINGLE};

fn hex_of(v: &Value, k: &str) -> Option<Vec<u8>> {
    hex_bytes(v.get(k)?.as_str()?)
}
fn qty_of(v: &Value, k: &str) -> Option<u64> {
    hex_quantity(v.get(k)?.as_str()?)
}

pub fn unknown_field(block: &Value) -> Option<String> {
    galeed_chain::judge_own::unknown_block_member(block.as_obj()?.iter().map(|(k, _)| k.as_str()))
}

fn mismatch_named(rpc: &Nodes, eps: &Endpoints, chain_id: u64, number: u64, mismatch: CaptureError) -> CaptureError {
    let members = |w: &galeed_chain::wire::W| match &w.body {
        galeed_chain::wire::Body::Obj(ms) => galeed_chain::judge_own::unknown_block_member(ms.iter().map(|(k, _)| k.as_str())),
        _ => None,
    };
    rpc.ask(eps.of(chain_id), BLOCK_METHOD, &block_params(number, false)).into_iter().filter_map(|(_, a)| a.ok()).find_map(|w| members(&w)).map_or(mismatch, |field| CaptureError::HeaderField { field })
}

pub fn header_rlp(block: &Value) -> Option<Vec<u8>> {
    let mut fields: Vec<Vec<u8>> = Vec::new();
    for k in &HEADER_FIELDS[..HEADER_REQUIRED] {
        fields.push(field_bytes(block, k)?);
    }
    for k in &HEADER_FIELDS[HEADER_REQUIRED..] {
        match block.get(k) {
            None | Some(Value::Null) => break,
            Some(_) => fields.push(field_bytes(block, k)?),
        }
    }
    let items: Vec<Rlp<'_>> = fields.iter().map(|f| Rlp::Bytes(f.as_slice())).collect();
    Some(rlp::encode(&Rlp::List(items)))
}

fn field_bytes(block: &Value, k: &str) -> Option<Vec<u8>> {
    if HEADER_SCALARS.contains(&k) {
        return qty_bytes(block.get(k)?.as_str()?);
    }
    hex_of(block, k)
}

pub fn qty_bytes(s: &str) -> Option<Vec<u8>> {
    let d = s.strip_prefix("0x")?;
    if d.is_empty() {
        return Some(Vec::new());
    }
    let padded = if d.len() % 2 == 1 { format!("0{d}") } else { d.to_string() };
    let raw = hexform::decode_digits(padded.as_bytes())?;
    Some(match raw.iter().position(|x| *x != 0) {
        Some(i) => raw[i..].to_vec(),
        None => Vec::new(),
    })
}

fn pad32(b: &[u8]) -> Option<[u8; 32]> {
    if b.len() > 32 {
        return None;
    }
    let mut out = [0u8; 32];
    out[32 - b.len()..].copy_from_slice(b);
    Some(out)
}

pub const DEPOSIT_RECEIPT_TAIL: [&str; 2] = ["depositNonce", "depositReceiptVersion"];

pub fn receipt_rlp(r: &Value) -> Option<Vec<u8>> {
    let status = qty_of(r, "status")?;
    let cumulative = qty_of(r, "cumulativeGasUsed")?;
    let bloom = hex_of(r, "logsBloom")?;
    let Some(Value::Arr(logs)) = r.get("logs") else { return None };
    let mut log_items: Vec<Vec<u8>> = Vec::new();
    for lg in logs {
        let address = hex_of(lg, "address")?;
        let Some(Value::Arr(topics)) = lg.get("topics") else { return None };
        let tps: Vec<Vec<u8>> = topics.iter().map(|t| hex_bytes(t.as_str()?)).collect::<Option<_>>()?;
        let data = hex_of(lg, "data")?;
        let topic_items: Vec<Rlp<'_>> = tps.iter().map(|t| Rlp::Bytes(t.as_slice())).collect();
        log_items.push(rlp::encode(&Rlp::List(vec![Rlp::Bytes(&address), Rlp::List(topic_items), Rlp::Bytes(&data)])));
    }
    let logs_rlp: Vec<Rlp<'_>> = log_items.iter().map(|l| decode_ref(l)).collect::<Option<_>>()?;
    let (s, c) = (rlp::uint_bytes(status), rlp::uint_bytes(cumulative));
    let deposit: Vec<Vec<u8>> = DEPOSIT_RECEIPT_TAIL.iter().map_while(|k| qty_of(r, k)).map(rlp::uint_bytes).collect();
    let mut items = vec![Rlp::Bytes(&s), Rlp::Bytes(&c), Rlp::Bytes(&bloom), Rlp::List(logs_rlp)];
    items.extend(deposit.iter().map(|d| Rlp::Bytes(d)));
    let body = rlp::encode(&Rlp::List(items));
    let ty = qty_of(r, "type").unwrap_or(0);
    Some(if ty == 0 {
        body
    } else {
        let mut out = vec![ty as u8];
        out.extend_from_slice(&body);
        out
    })
}

fn decode_ref(encoded: &[u8]) -> Option<Rlp<'_>> {
    rlp::decode(encoded)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Captured {
    pub kit: Value,
    pub block_number: u64,
    pub tx_index: u64,
    pub sourcing: &'static str,
}

#[derive(Clone, Debug)]
pub struct Landed {
    header: Vec<u8>,
    parent_header: Vec<u8>,
    tx_proof: Vec<Vec<u8>>,
    receipt_proof: Vec<Vec<u8>>,
    before: Vec<Vec<u8>>,
    after: Vec<Vec<u8>>,
    emitter_proof: Option<Vec<Vec<u8>>>,
    number: u64,
    index: u64,
    sourcing: &'static str,
}

pub fn landed(rpc: &Nodes, eps: &Endpoints, chain_id: u64, tx_hash: &[u8; 32], class_emitter: Option<&[u8; 20]>) -> Result<Landed, CaptureError> {
    let mut weakest = SOURCING_AGREED;
    let receipt = read(rpc, eps, chain_id, RECEIPT_METHOD, Value::Arr(vec![Value::Str(hexform::encode(tx_hash))]), "receipt", &mut weakest)?;
    let number = qty_of(&receipt, "blockNumber").ok_or(CaptureError::Unread { what: "blockNumber", reading: "shape".into(), who: Vec::new() })?;
    if number == 0 {
        return Err(CaptureError::NoParent);
    }
    let whole = ahead_of_landed(rpc, eps, chain_id, number, sender_of(&receipt), class_emitter);
    let (block, receipts, number, index) = fetch(rpc, eps, chain_id, tx_hash, &mut weakest)?;
    let sender = sender_of(receipts.get(index as usize).ok_or(CaptureError::IndexMismatch)?).ok_or(CaptureError::Unread { what: "sender", reading: "shape".into(), who: Vec::new() })?;
    let before = account_proof(rpc, eps, chain_id, &sender, number - 1, &mut weakest)?;
    let after = account_proof(rpc, eps, chain_id, &sender, number, &mut weakest)?;
    let emitter_proof = class_emitter.map(|e| account_proof(rpc, eps, chain_id, e, number, &mut weakest)).transpose()?;
    let header = header_rlp(&block).ok_or_else(|| mismatch_named(rpc, eps, chain_id, number, CaptureError::HeaderMismatch))?;
    let block_hash = hex_of(&block, "hash").and_then(|b| pad32(&b)).ok_or(CaptureError::HeaderMismatch)?;
    if cryptox::keccak256(&header) != block_hash {
        return Err(mismatch_named(rpc, eps, chain_id, number, CaptureError::HeaderMismatch));
    }
    let Some(Value::Arr(txs)) = block.get("transactions") else { return Err(CaptureError::Unread { what: "transactions", reading: "shape".into(), who: Vec::new() }) };
    let hashes: Vec<[u8; 32]> = txs
        .iter()
        .map(|t| t.as_str().and_then(hex_bytes).and_then(|b| pad32(&b)).filter(|_| t.as_str().is_some_and(|x| x.len() == 66)))
        .collect::<Option<_>>()
        .ok_or(CaptureError::Unread { what: "tx-hash", reading: "shape".into(), who: Vec::new() })?;
    let raws = block_raws(rpc, eps, chain_id, &block_hash, &hashes, whole)?;
    let mut tx_pairs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (i, bytes) in raws.into_iter().enumerate() {
        if i as u64 == index && cryptox::keccak256(&bytes) != *tx_hash {
            return Err(CaptureError::IndexMismatch);
        }
        tx_pairs.push((index_key(i as u64), bytes));
    }
    let tx_trie = Trie::build(&tx_pairs);
    if tx_trie.root_hash != hex_of(&block, "transactionsRoot").and_then(|b| pad32(&b)).ok_or(CaptureError::TxRootMismatch)? {
        return Err(CaptureError::TxRootMismatch);
    }
    let mut rc_pairs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (i, r) in receipts.iter().enumerate() {
        rc_pairs.push((index_key(i as u64), receipt_rlp(r).ok_or(CaptureError::ReceiptRootMismatch)?));
    }
    let rc_trie = Trie::build(&rc_pairs);
    if rc_trie.root_hash != hex_of(&block, "receiptsRoot").and_then(|b| pad32(&b)).ok_or(CaptureError::ReceiptRootMismatch)? {
        return Err(CaptureError::ReceiptRootMismatch);
    }
    let parent = read(rpc, eps, chain_id, BLOCK_METHOD, block_params(number - 1, false), "parent-block", &mut weakest)?;
    let parent_header = header_rlp(&parent).ok_or_else(|| mismatch_named(rpc, eps, chain_id, number - 1, CaptureError::ParentMismatch))?;
    if cryptox::keccak256(&parent_header) != hex_of(&block, "parentHash").and_then(|b| pad32(&b)).ok_or(CaptureError::ParentMismatch)? {
        return Err(mismatch_named(rpc, eps, chain_id, number - 1, CaptureError::ParentMismatch));
    }
    let key = index_key(index);
    Ok(Landed { header, parent_header, tx_proof: tx_trie.proof(&key), receipt_proof: rc_trie.proof(&key), before, after, emitter_proof, number, index, sourcing: weakest })
}

fn ahead_of_landed(rpc: &Nodes, eps: &Endpoints, chain_id: u64, number: u64, sender: Option<[u8; 20]>, class_emitter: Option<&[u8; 20]>) -> Option<galeed_chain::wire::W> {
    let proof = |who: &[u8; 20], n: u64| (PROOF_METHOD.to_string(), Value::Arr(vec![Value::Str(hexform::encode(who)), Value::Arr(vec![]), Value::Str(qty(n))]));
    let mut asks: Vec<galeed_chain::proved::Ask> = vec![(BLOCK_METHOD.to_string(), block_params(number, false)), (BLOCK_METHOD.to_string(), block_params(number - 1, false))];
    if let Some(s) = sender {
        asks.push(proof(&s, number - 1));
        asks.push(proof(&s, number));
    }
    if let Some(e) = class_emitter {
        asks.push(proof(e, number));
    }
    let names = eps.of(chain_id).to_vec();
    let jobs: Vec<u8> = vec![0, 1];
    let rpc = rpc.clone();
    let got = galeed_chain::endpoints::until_enough(
        jobs,
        move |j| match j {
            0 => {
                galeed_chain::proved::ask_ahead(&rpc, &names, &asks);
                None
            }
            _ => whole_block(&rpc, &names, number),
        },
        || None,
        galeed_chain::endpoints::every,
        |_| false,
    );
    got.into_iter().flatten().flatten().next()
}

fn whole_block(rpc: &Nodes, names: &[String], number: u64) -> Option<galeed_chain::wire::W> {
    rpc.channels(names).into_iter().find_map(|(_, mut ep)| galeed_chain::patience::ask(ep.as_mut(), BLOCK_METHOD, &galeed_chain::form::core(&block_params(number, true))).ok().filter(|w| !w.is_null()))
}

pub const DEPOSIT_TYPE: u8 = 0x7e;

pub fn raw_of(tx: &galeed_chain::wire::W) -> Option<Vec<u8>> {
    let word = |k: &str| tx.member(k).and_then(|v| v.as_str());
    let ty = word("type").and_then(hex_quantity).unwrap_or(0);
    if ty != u64::from(DEPOSIT_TYPE) {
        return galeed_chain::tx::read(tx).ok().map(|t| t.raw).filter(|raw| !raw.is_empty());
    }
    let bytes = |k: &str| word(k).and_then(hex_bytes);
    let amount = |k: &str| word(k).map_or(Some(Vec::new()), qty_bytes);
    let system = match tx.member("isSystemTx").map(|v| &v.body) {
        Some(galeed_chain::wire::Body::Bool(true)) => vec![1u8],
        _ => Vec::new(),
    };
    let fields = [bytes("sourceHash")?, bytes("from")?, bytes("to").unwrap_or_default(), amount("mint")?, amount("value")?, amount("gas")?, system, bytes("input")?];
    let mut raw = vec![DEPOSIT_TYPE];
    raw.extend(rlp::encode(&Rlp::List(fields.iter().map(|f| Rlp::Bytes(f)).collect())));
    Some(raw)
}

fn block_raws(rpc: &Nodes, eps: &Endpoints, chain_id: u64, block_hash: &[u8; 32], hashes: &[[u8; 32]], whole: Option<galeed_chain::wire::W>) -> Result<Vec<Vec<u8>>, CaptureError> {
    let mut raws: Vec<Option<Vec<u8>>> = vec![None; hashes.len()];
    let named = |w: &galeed_chain::wire::W| galeed_chain::tx::data(w, "hash").and_then(|b| pad32(&b)).as_ref() == Some(block_hash);
    if let Some(objs) = whole.as_ref().filter(|w| named(w)).and_then(|w| w.member("transactions")).and_then(|t| t.as_arr()).filter(|objs| objs.len() == hashes.len()) {
        for ((slot, h), obj) in raws.iter_mut().zip(hashes).zip(objs) {
            *slot = raw_of(obj).filter(|raw| cryptox::keccak256(raw) == *h);
        }
    }
    let by_hash = |h: &[u8; 32]| Value::Arr(vec![Value::Str(hexform::encode(h))]);
    for (_, mut ep) in rpc.channels(eps.of(chain_id)) {
        let left: Vec<usize> = (0..hashes.len()).filter(|i| raws[*i].is_none()).collect();
        if left.len() < 2 {
            break;
        }
        for part in left.chunks(galeed_chain::ahead::BATCH_MAX) {
            let asks: Vec<galeed_chain::rpc::Ask<'_>> = part.iter().map(|i| (RAW_TX_METHOD, galeed_chain::form::core(&by_hash(&hashes[*i])))).collect();
            let Some(Ok(got)) = ep.call_batch(&asks) else { break };
            for (i, a) in part.iter().zip(got) {
                if let Some(bytes) = a.and_then(Result::ok).and_then(|w| w.as_str().and_then(hex_bytes)).filter(|b| cryptox::keccak256(b) == hashes[*i]) {
                    raws[*i] = Some(bytes);
                }
            }
        }
    }
    let mut weakest = SOURCING_AGREED;
    let mut out = Vec::with_capacity(hashes.len());
    for (raw, h) in raws.into_iter().zip(hashes) {
        let bytes = match raw {
            Some(b) => b,
            None => {
                let raw = read(rpc, eps, chain_id, RAW_TX_METHOD, by_hash(h), "raw-tx", &mut weakest)?;
                raw.as_str().and_then(hex_bytes).ok_or(CaptureError::Unread { what: "raw-tx", reading: "shape".into(), who: Vec::new() })?
            }
        };
        out.push(bytes);
    }
    Ok(out)
}


pub fn kit(l: &Landed, chain_id: u64, anchored: &[u8; 32], emitter: &[u8; 20], entry: &[u8]) -> Result<Captured, CaptureError> {
    let mut m = vec![
        ("chainId".to_string(), Value::Int(chain_id)),
        ("emitter".to_string(), Value::Str(hexform::encode(emitter))),
        ("entry".to_string(), Value::Str(hexform::encode(entry))),
        ("hash".to_string(), Value::Str(hexform::encode(anchored))),
        ("header".to_string(), Value::Str(hexform::encode(&l.header))),
        ("parentHeader".to_string(), Value::Str(hexform::encode(&l.parent_header))),
        ("txIndex".to_string(), Value::Int(l.index)),
        ("txProof".to_string(), hex_arr(&l.tx_proof)),
        ("receiptProof".to_string(), hex_arr(&l.receipt_proof)),
        ("accountProofBefore".to_string(), hex_arr(&l.before)),
        ("accountProofAfter".to_string(), hex_arr(&l.after)),
    ];
    if let Some(p) = &l.emitter_proof {
        m.push(("emitterProof".to_string(), hex_arr(p)));
    }
    let kit = Value::Obj(m);
    self_judge(&kit)?;
    Ok(Captured { kit, block_number: l.number, tx_index: l.index, sourcing: l.sourcing })
}

fn self_judge(kit: &Value) -> Result<(), CaptureError> {
    match galeed::kit::judge(kit) {
        galeed::kit::Judgment::Nothing(reason) => Err(CaptureError::SelfJudge { reason: reason.to_string() }),
        _ => Ok(()),
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emitter {
    pub address: [u8; 20],
    pub by_class: bool,
}

pub fn capture(rpc: &Nodes, eps: &Endpoints, chain_id: u64, tx_hash: &[u8; 32], emitter: &Emitter, entry: &[u8]) -> Result<Captured, CaptureError> {
    let class = emitter.by_class.then_some(&emitter.address);
    kit(&landed(rpc, eps, chain_id, tx_hash, class)?, chain_id, &cryptox::sha256(entry), &emitter.address, entry)
}

pub fn capture_all(rpc: &Nodes, eps: &Endpoints, chain_id: u64, tx_hash: &[u8; 32], emitter: &Emitter, entries: &[&[u8]]) -> Vec<Result<Captured, CaptureError>> {
    let class = emitter.by_class.then_some(&emitter.address);
    match landed(rpc, eps, chain_id, tx_hash, class) {
        Ok(l) => entries.iter().map(|entry| kit(&l, chain_id, &cryptox::sha256(entry), &emitter.address, entry)).collect(),
        Err(e) => entries.iter().map(|_| Err(e.clone())).collect(),
    }
}

fn fetch(rpc: &Nodes, eps: &Endpoints, chain_id: u64, tx_hash: &[u8; 32], weakest: &mut &'static str) -> Result<(Value, Vec<Value>, u64, u64), CaptureError> {
    let receipt = read(rpc, eps, chain_id, RECEIPT_METHOD, Value::Arr(vec![Value::Str(hexform::encode(tx_hash))]), "receipt", weakest)?;
    let number = qty_of(&receipt, "blockNumber").ok_or(CaptureError::Unread { what: "blockNumber", reading: "shape".into(), who: Vec::new() })?;
    let index = qty_of(&receipt, "transactionIndex").ok_or(CaptureError::Unread { what: "transactionIndex", reading: "shape".into(), who: Vec::new() })?;
    let block = read(rpc, eps, chain_id, BLOCK_METHOD, block_params(number, false), "block", weakest)?;
    let all = read(rpc, eps, chain_id, BLOCK_RECEIPTS_METHOD, Value::Arr(vec![Value::Str(qty(number))]), "block-receipts", weakest)?;
    let Value::Arr(receipts) = all else { return Err(CaptureError::Unread { what: "block-receipts", reading: "shape".into(), who: Vec::new() }) };
    if receipts.len() as u64 <= index {
        return Err(CaptureError::IndexMismatch);
    }
    Ok((block, receipts, number, index))
}

fn account_proof(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &[u8; 20], number: u64, weakest: &mut &'static str) -> Result<Vec<Vec<u8>>, CaptureError> {
    let params = Value::Arr(vec![Value::Str(hexform::encode(address)), Value::Arr(vec![]), Value::Str(qty(number))]);
    let v = read(rpc, eps, chain_id, PROOF_METHOD, params, "account-proof", weakest)?;
    let Some(Value::Arr(nodes)) = v.get("accountProof") else { return Err(CaptureError::Unread { what: "accountProof", reading: "shape".into(), who: Vec::new() }) };
    nodes
        .iter()
        .map(|n| n.as_str().and_then(hex_bytes).ok_or(CaptureError::Unread { what: "accountProof", reading: "shape".into(), who: Vec::new() }))
        .collect()
}

fn sender_of(receipt: &Value) -> Option<[u8; 20]> {
    let b = hex_of(receipt, "from")?;
    (b.len() == 20).then(|| {
        let mut a = [0u8; 20];
        a.copy_from_slice(&b);
        a
    })
}

pub fn qty(n: u64) -> String {
    if n == 0 {
        return "0x0".to_string();
    }
    let s = hexform::encode(&rlp::uint_bytes(n));
    let t = s.trim_start_matches("0x").trim_start_matches('0');
    format!("0x{t}")
}

fn block_params(number: u64, full: bool) -> Value {
    Value::Arr(vec![Value::Str(qty(number)), Value::Bool(full)])
}

fn hex_arr(nodes: &[Vec<u8>]) -> Value {
    Value::Arr(nodes.iter().map(|n| Value::Str(hexform::encode(n))).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_header_past_the_fork_that_added_two_fields_hashes_to_its_block() {
        let block = galeed::json::read_open(br#"{"baseFeePerGas":"0x11","blobGasUsed":"0x160000","blockAccessListHash":"0x789a06dad59bebcabb9a4b6332e939940808e647013cf22e4801c04a35a50f29","difficulty":"0x0","excessBlobGas":"0x22dfff7","extraData":"0x726275696c6465722e6d6967616c6162732e657468","gasLimit":"0xbe8c711","gasUsed":"0x455a3f3","hash":"0xdf94eb94b6005530841b8a55c9f4a437b88f7e3e8a011500b327497f6cbd9c8b","logsBloom":"0x1df91546949479501fdfe7cab48af25c31d872ccc99da29a79c12b46b70eaceb5d1a49664ba3e8979220670f71b5e1b8823fa8355ef647c92e6118a92bad65065a0cf7c3ea95b7c06de8464ed0799c311f9596ed23c49d0b206d037aac089ca6f7321d233e786070ab5886e21ce8ae60ee2a7ac42094c49290114ef5c86418910bc20ad51996488809d76350d09613762185dc81285a847b7855d053517a67300e0342227e5de8cf761c8d00d029d55e42ff1feb6584420b93cc61bb12e948116a3fad8775b83009a58dd2065bc2729c5b9744053f4801f468d1b142447ee244aaf0a76b45a36a8be06b503d2e0961a435aa17279bac0d59e0ca8e439bcd4a6d","miner":"0x421df94fe5cb177c666df6402e7de7d368319ec3","mixHash":"0xed8a1a3a51cd08a8a96fa6cd41c18bd5e2abe7dc8f274f42b17f4b2bbe54dff6","nonce":"0x0000000000000000","number":"0xb7238d","parentBeaconBlockRoot":"0x24a911856aac47786b4374780217bc50e0bc29ccd7cc13690b09d4f773a9548d","parentHash":"0xd0d8f158ff5ea8b2b998bcdc167743bba2958c7baa438f9295809ef014970682","receiptsRoot":"0x45b1f1db36faf59eb55762f027744885665c49344ab548f6e8b6c59b22597740","requestsHash":"0xe3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","sha3Uncles":"0x1dcc4de8dec75d7aab85b567b6ccd41ad312451b948a7413f0a142fd40d49347","slotNumber":"0xaea166","stateRoot":"0x2a1ff2a4a5e5510e6e8dfed94a52119aea6f0da5222e1ef0608a541d6227635a","timestamp":"0x6ae00e28","transactionsRoot":"0x2a6b29fc29aeb48cdab18f708e3f5864e4e120746aa27a9a3155a5317c0a5b42","withdrawalsRoot":"0x48b0c5c96b1d17c42dfd2874e4adc817cf215de6ded5432703615ec4c3d31f92"}"#).unwrap();
        let header = super::header_rlp(&block).unwrap();
        let hash = super::hex_of(&block, "hash").unwrap();
        assert_eq!(galeed::cryptox::keccak256(&header).to_vec(), hash);
        assert_eq!(super::unknown_field(&block), None);
    }


    #[test]
    fn a_block_on_an_op_chain_gives_every_original_byte_when_no_node_serves_the_original_transaction() {
        use galeed_chain::endpoints::{Endpoints, Nodes};
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/landed-txs/txs.json");
        let rows = galeed::json::read_open(&std::fs::read(at).unwrap()).unwrap();
        let txs: Vec<super::Value> = rows.as_arr().unwrap().iter().map(|r| r.get("tx").unwrap().clone()).collect();
        let hashes: Vec<[u8; 32]> = txs.iter().map(|t| super::hex_of(t, "hash").and_then(|b| super::pad32(&b)).unwrap()).collect();
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":10,"endpoints":["alpha","beta"]}]}"#).unwrap();
        let none = Nodes::answering("kitraw", &[("alpha", vec![]), ("beta", vec![])]);
        let whole = |txs: &[super::Value]| Some(galeed_chain::wire::written(&super::Value::Obj(vec![("hash".into(), super::Value::Str(format!("0x{}", "07".repeat(32)))), ("transactions".into(), super::Value::Arr(txs.to_vec()))])));
        let raws = super::block_raws(&none, &eps, 10, &[7; 32], &hashes, whole(&txs)).expect("victim: a judge on OP whose ruling landed and whose evidence kit waits on the one node that serves original transactions");
        assert!(raws.iter().zip(&hashes).all(|(r, h)| galeed::cryptox::keccak256(r) == *h));
        let mut forged = txs.clone();
        if let super::Value::Obj(m) = &mut forged[0] {
            m.iter_mut().filter(|(k, _)| k == "value").for_each(|(_, v)| *v = super::Value::Str("0x99".into()));
        }
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        assert!(matches!(super::block_raws(&none, &eps, 10, &[7; 32], &hashes, whole(&forged)), Err(super::CaptureError::Unread { what: "raw-tx", .. })), "a field changed is never taken for the transaction");
        assert_eq!(super::method_of("raw-tx"), Some(super::RAW_TX_METHOD));
    }

    #[test]
    fn a_header_that_does_not_hash_is_named_by_the_member_this_build_does_not_know() {
        use galeed_chain::endpoints::{Endpoints, Nodes};
        let params = super::block_params(7, false);
        let at = |block: &str| {
            let b = galeed::json::read_open(block.as_bytes()).unwrap();
            let ex = || vec![(super::BLOCK_METHOD, params.clone(), Ok(b.clone())), (super::BLOCK_METHOD, params.clone(), Ok(b.clone()))];
            Nodes::answering("kitcap", &[("alpha", ex()), ("beta", ex())])
        };
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["alpha","beta"]}]}"#).unwrap();
        let newer = at(r#"{"hash":"0x01","number":"0x7","size":"0x3","somethingRoot":"0x02"}"#);
        let mut weakest = super::SOURCING_AGREED;
        let judged = super::read(&newer, &eps, 1, super::BLOCK_METHOD, params.clone(), "block", &mut weakest).unwrap();
        assert_eq!(super::unknown_field(&judged), None, "the judged answer is cut to the facts read");
        assert_eq!(super::mismatch_named(&newer, &eps, 1, 7, super::CaptureError::HeaderMismatch), super::CaptureError::HeaderField { field: "somethingRoot".into() });
        let known = at(r#"{"hash":"0x01","number":"0x7","size":"0x3","totalDifficulty":"0x0"}"#);
        assert_eq!(super::mismatch_named(&known, &eps, 1, 7, super::CaptureError::ParentMismatch), super::CaptureError::ParentMismatch);
    }

    #[test]
    fn an_unknown_block_member_is_named_as_a_header_field() {
        let known = galeed::json::read_open(br#"{"hash":"0x01","number":"0x1","requestsHash":"0x02","size":"0x3","totalDifficulty":"0x0","transactions":[],"uncles":[],"withdrawals":[]}"#).unwrap();
        assert_eq!(unknown_field(&known), None);
        let newer = galeed::json::read_open(br#"{"hash":"0x01","number":"0x1","somethingRoot":"0x02"}"#).unwrap();
        assert_eq!(unknown_field(&newer).as_deref(), Some("somethingRoot"));
    }
    use super::*;

    #[test]
    fn quantities_have_no_leading_zeros() {
        assert_eq!(qty(0), "0x0");
        assert_eq!(qty(1), "0x1");
        assert_eq!(qty(255), "0xff");
        assert_eq!(qty(256), "0x100");
    }

    #[test]
    fn a_quantity_may_have_odd_digits_and_loses_its_leading_zeros() {
        assert_eq!(qty_bytes("0x0"), Some(vec![]));
        assert_eq!(qty_bytes("0x1c9c380"), Some(vec![0x01, 0xc9, 0xc3, 0x80]));
        assert_eq!(qty_bytes("0x00ff"), Some(vec![0xff]));
        assert_eq!(qty_bytes("ff"), None, "没有 0x 就不是数量形");
    }

    #[test]
    fn a_receipt_re_encodes_into_its_typed_envelope() {
        let v = galeed::json::read_open(
            br#"{"type":"0x2","status":"0x1","cumulativeGasUsed":"0x5208","logsBloom":"0x00","logs":[
                 {"address":"0xabababababababababababababababababababab","topics":["0x11","0x22"],"data":"0x"}]}"#,
        )
        .unwrap();
        let enc = receipt_rlp(&v).unwrap();
        assert_eq!(enc[0], 2, "带类型的收据前面是类型字节");
        let body = rlp::decode(&enc[1..]).unwrap();
        let items = body.list().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].uint().unwrap(), 1);
        assert_eq!(items[3].list().unwrap().len(), 1);
        let mut more = v.clone();
        if let Value::Obj(m) = &mut more {
            m.push(("l1Fee".into(), Value::Str("0x9".into())));
        }
        let read = galeed_chain::judge_own::project_value(&more, &galeed_chain::judge_own::RECEIPT_FACTS);
        assert_eq!(receipt_rlp(&read), Some(enc), "点名事实投影之后收据根的料一字节不少");
    }
}
