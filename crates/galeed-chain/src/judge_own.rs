use crate::form::{core, own};
use crate::judge::{self, NoReading};
use crate::rpc::Trouble;
use crate::wire::{Body, W};
use galeed::json::Value;

pub const HEADER_FIELDS: [&str; 23] = [
    "parentHash",
    "sha3Uncles",
    "miner",
    "stateRoot",
    "transactionsRoot",
    "receiptsRoot",
    "logsBloom",
    "difficulty",
    "number",
    "gasLimit",
    "gasUsed",
    "timestamp",
    "extraData",
    "mixHash",
    "nonce",
    "baseFeePerGas",
    "withdrawalsRoot",
    "blobGasUsed",
    "excessBlobGas",
    "parentBeaconBlockRoot",
    "requestsHash",
    "blockAccessListHash",
    "slotNumber",
];

pub const HEADER_REQUIRED: usize = 15;

pub const HEADER_SCALARS: [&str; 9] = ["difficulty", "number", "gasLimit", "gasUsed", "timestamp", "baseFeePerGas", "blobGasUsed", "excessBlobGas", "slotNumber"];

pub const BLOCK_FACTS: [&str; 25] = [
    "baseFeePerGas",
    "blobGasUsed",
    "blockAccessListHash",
    "difficulty",
    "excessBlobGas",
    "extraData",
    "gasLimit",
    "gasUsed",
    "hash",
    "logsBloom",
    "miner",
    "mixHash",
    "nonce",
    "number",
    "parentBeaconBlockRoot",
    "parentHash",
    "receiptsRoot",
    "requestsHash",
    "sha3Uncles",
    "slotNumber",
    "stateRoot",
    "timestamp",
    "transactions",
    "transactionsRoot",
    "withdrawalsRoot",
];

pub const BLOCK_PRESENTATION: [&str; 4] = ["size", "totalDifficulty", "uncles", "withdrawals"];

pub fn unknown_block_member<'a>(members: impl IntoIterator<Item = &'a str>) -> Option<String> {
    members.into_iter().find(|k| !BLOCK_FACTS.contains(k) && !BLOCK_PRESENTATION.contains(k)).map(str::to_string)
}

pub const TX_FACTS: [&str; 25] = [
    "accessList",
    "address",
    "authorizationList",
    "blobVersionedHashes",
    "blockHash",
    "blockNumber",
    "chainId",
    "from",
    "gas",
    "gasPrice",
    "hash",
    "input",
    "maxFeePerBlobGas",
    "maxFeePerGas",
    "maxPriorityFeePerGas",
    "nonce",
    "r",
    "s",
    "storageKeys",
    "to",
    "transactionIndex",
    "type",
    "v",
    "value",
    "yParity",
];

pub const LOG_FACTS: [&str; 9] = ["address", "blockHash", "blockNumber", "data", "logIndex", "removed", "topics", "transactionHash", "transactionIndex"];

pub const RECEIPT_FACTS: [&str; 21] = [
    "address",
    "blockHash",
    "blockNumber",
    "contractAddress",
    "cumulativeGasUsed",
    "data",
    "depositNonce",
    "depositReceiptVersion",
    "effectiveGasPrice",
    "from",
    "gasUsed",
    "logIndex",
    "logs",
    "logsBloom",
    "removed",
    "status",
    "to",
    "topics",
    "transactionHash",
    "transactionIndex",
    "type",
];

pub const PROOF_FACTS: [&str; 10] = ["accountProof", "address", "balance", "codeHash", "key", "nonce", "proof", "storageHash", "storageProof", "value"];

pub const FACTS: judge::FactTables = judge::FactTables { block: &BLOCK_FACTS, fee_history: &[], tx: &TX_FACTS, receipt: &RECEIPT_FACTS, receipt_maybe: &[] };

const BESIDE: [(&str, &[&str]); 4] = [("eth_getBlockByHash", &BLOCK_FACTS), ("eth_getBlockReceipts", &RECEIPT_FACTS), ("eth_getProof", &PROOF_FACTS), ("eth_getLogs", &LOG_FACTS)];

pub fn compared_beside(method: &str) -> Option<(&'static str, &'static [&'static str])> {
    BESIDE.into_iter().find(|(m, _)| *m == method)
}

pub fn beside(method: &str) -> Option<&'static [&'static str]> {
    compared_beside(method).map(|(_, facts)| facts)
}

pub fn facts_of(method: &str, params: &Value) -> Option<&'static [&'static str]> {
    judge::facts_of(method, &core(params))
}

pub fn project(w: &W, facts: &[&str]) -> W {
    match &w.body {
        Body::Obj(ms) => W { body: Body::Obj(facts.iter().filter_map(|f| ms.iter().find(|(k, _)| k == f).map(|(k, v)| (k.clone(), project(v, facts)))).collect()), start: w.start, end: w.end },
        Body::Arr(a) => W { body: Body::Arr(a.iter().map(|x| project(x, facts)).collect()), start: w.start, end: w.end },
        _ => w.clone(),
    }
}

fn not_yet(method: &str, w: W) -> W {
    let pending = method == "eth_getTransactionByHash" && matches!(w.body, Body::Obj(_)) && w.member("blockHash").is_none_or(W::is_null);
    if pending {
        W { body: Body::Null, start: w.start, end: w.end }
    } else {
        w
    }
}

fn signed_only(method: &str, w: W) -> W {
    let W { body: Body::Obj(ms), start, end } = w else { return w };
    if method != "eth_getTransactionByHash" {
        return W { body: Body::Obj(ms), start, end };
    }
    let ty = ms.iter().find(|(k, _)| k == "type").and_then(|(_, v)| match &v.body {
        Body::Str(s) => crate::chaintime::hex_quantity(s),
        _ => None,
    });
    let parity = ms.iter().any(|(k, v)| k == "yParity" && !v.is_null());
    let dropped = |k: &str| match ty {
        Some(t) if t >= 2 && k == "gasPrice" => true,
        Some(t) if t >= 1 && k == "v" && parity => true,
        _ => false,
    };
    W { body: Body::Obj(ms.into_iter().filter(|(k, _)| !dropped(k)).collect()), start, end }
}

fn compared(method: &str, params: &Value, w: &W) -> W {
    match facts_of(method, params) {
        Some(facts) => project(w, facts),
        None => w.clone(),
    }
}

fn cut(method: &str, params: &Value, w: W) -> W {
    compared(method, params, &signed_only(method, not_yet(method, w)))
}

fn ruled(method: &str) -> &str {
    method
}


fn by_name<'a>(method: &'a str, _: &Value) -> &'a str {
    method
}


#[derive(Clone, Debug)]
pub struct Judged {
    pub value: Value,
    pub sources: Vec<String>,
    pub missing: Vec<(String, judge::Missing)>,
    pub single_source: bool,
    pub differed: Vec<String>,
}

impl From<judge::Judged> for Judged {
    fn from(j: judge::Judged) -> Judged {
        Judged { value: own(j.value), sources: j.sources, missing: j.missing, single_source: j.single_source, differed: j.differed }
    }
}

pub fn judge(method: &str, params: &Value, answers: Vec<(String, Result<W, Trouble>)>) -> Result<Judged, NoReading> {
    judge::judge(ruled(by_name(method, params)), &core(params), answers.into_iter().map(|(n, a)| (n, a.map(|w| cut(method, params, w)))).collect()).map(Judged::from)
}

pub fn judge_settled(method: &str, params: &Value, answers: Vec<(String, Result<W, Trouble>)>) -> Result<Judged, NoReading> {
    judge::judge_settled(ruled(by_name(method, params)), &core(params), answers.into_iter().map(|(n, a)| (n, a.map(|w| cut(method, params, w)).map_err(judge::Missing::from))).collect()).map(Judged::from)
}

pub fn read_as_decided(method: &str, params: &Value, w: &W) -> Option<Value> {
    judge::read_as_decided(method, &core(params), &cut(method, params, w.clone())).map(own)
}

pub fn read_as_compared(method: &str, params: &Value, w: &W) -> Option<Value> {
    judge::read_as_decided(method, &core(params), &compared(method, params, w)).map(own)
}

pub fn enough(method: &str, params: &Value, arrived: &[(String, Result<W, judge::Missing>)], floor: Option<u64>) -> bool {
    let arrived: Vec<(String, Result<W, judge::Missing>)> = arrived.iter().map(|(n, a)| (n.clone(), a.clone().map(|w| compared(method, params, &w)))).collect();
    judge::enough(ruled(by_name(method, params)), &core(params), &arrived, floor)
}

pub fn not_yet_pauses() -> Vec<std::time::Duration> {
    judge::not_yet_pauses()
}


pub fn project_value(v: &Value, facts: &[&str]) -> Value {
    match v {
        Value::Obj(m) => Value::Obj(facts.iter().filter_map(|f| m.iter().find(|(k, _)| k == f).map(|(k, x)| (k.clone(), project_value(x, facts)))).collect()),
        Value::Arr(a) => Value::Arr(a.iter().map(|x| project_value(x, facts)).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod not_yet_tests {
    use crate::judge::NoReading;
    use crate::wire::parse;

    const PENDING: &[u8] = br#"{"blockHash":null,"blockNumber":null,"from":"0x01","hash":"0xaa","nonce":"0x3"}"#;
    const MINED: &[u8] = br#"{"blockHash":"0xbb","blockNumber":"0x5","from":"0x01","hash":"0xaa","nonce":"0x3"}"#;

    fn by_hash(answers: &[&[u8]]) -> Result<super::Judged, NoReading> {
        let q = galeed::json::Value::Arr(vec![galeed::json::Value::Str("0xaa".into())]);
        super::judge("eth_getTransactionByHash", &q, answers.iter().enumerate().map(|(i, a)| (format!("n{i}"), Ok(parse(a).expect("wire")))).collect())
    }

    #[test]
    fn a_transaction_one_node_holds_pending_and_another_in_a_block_is_not_yet() {
        assert!(matches!(by_hash(&[PENDING, MINED]), Err(NoReading::NotYet { .. })));
        assert!(matches!(by_hash(&[b"null", MINED]), Err(NoReading::NotYet { .. })));
    }

    #[test]
    fn a_typed_transaction_agrees_over_what_its_sender_signed_whatever_each_node_fills_in() {
        const A: &[u8] = br#"{"blockHash":"0xbb","blockNumber":"0x5","from":"0x01","gasPrice":"0x3b9aca1e","hash":"0xaa","maxFeePerGas":"0x3b9aca1e","nonce":"0x3","type":"0x2","v":"0x1","yParity":"0x1"}"#;
        const B: &[u8] = br#"{"blockHash":"0xbb","blockNumber":"0x5","from":"0x01","gasPrice":"0x3b9aca0f","hash":"0xaa","maxFeePerGas":"0x3b9aca1e","nonce":"0x3","type":"0x2","v":"0x26","yParity":"0x1"}"#;
        let j = by_hash(&[A, B]).expect("one reading");
        assert!(j.value.get("gasPrice").is_none() && j.value.get("v").is_none() && j.value.get("yParity").is_some());
        const L1: &[u8] = br#"{"blockHash":"0xbb","blockNumber":"0x5","from":"0x01","gasPrice":"0x10","hash":"0xaa","nonce":"0x3","type":"0x1","yParity":"0x1"}"#;
        const L2: &[u8] = br#"{"blockHash":"0xbb","blockNumber":"0x5","from":"0x01","gasPrice":"0x11","hash":"0xaa","nonce":"0x3","type":"0x1","yParity":"0x1"}"#;
        assert!(matches!(by_hash(&[L1, L2]), Err(NoReading::Differ(_))));
    }

    #[test]
    fn the_same_block_agrees_and_pending_everywhere_is_nothing_on_chain() {
        assert!(by_hash(&[MINED, MINED]).is_ok_and(|j| j.value != galeed::json::Value::Null));
        assert!(by_hash(&[PENDING, PENDING]).is_ok_and(|j| j.value == galeed::json::Value::Null));
    }
}

#[cfg(test)]
mod one_node_proof_tests {
    use crate::rpc::Trouble;
    use crate::wire::parse;

    #[test]
    fn a_proof_one_node_gives_while_the_other_lacks_the_method_or_the_block_is_read_from_that_one_node() {
        const PROOF: &[u8] = br#"{"accountProof":["0xf8"],"address":"0x4200000000000000000000000000000000000016","balance":"0x0","codeHash":"0x00","nonce":"0x0","storageHash":"0x00","storageProof":[{"key":"0x01","proof":["0xe2"],"value":"0x1"}]}"#;
        let q = galeed::json::Value::Arr(vec![galeed::json::Value::Str("0x4200000000000000000000000000000000000016".into()), galeed::json::Value::Arr(vec![galeed::json::Value::Str("0x01".into())]), galeed::json::Value::Str("0x10".into())]);
        for other in [Trouble::Node("the method eth_getProof does not exist".into()), Trouble::Node("missing trie node".into())] {
            let j = super::judge("eth_getProof", &q, vec![("https://a.example/".into(), Ok(parse(PROOF).expect("wire"))), ("https://b.example/".into(), Err(other))]).expect("read from the node that gave it");
            assert!(j.single_source, "victim: a judge whose other node keeps no old state and who could never prove");
            assert_eq!(j.value.get("accountProof").and_then(galeed::json::Value::as_arr).map(Vec::len), Some(1));
        }
    }
}

#[cfg(test)]
mod header_table_tests {
    use super::{BLOCK_FACTS, HEADER_FIELDS, HEADER_REQUIRED, HEADER_SCALARS};

    #[test]
    fn the_block_cut_holds_every_header_field_and_only_the_hash_and_transactions_besides() {
        assert!(HEADER_FIELDS.iter().all(|f| BLOCK_FACTS.contains(f)), "块答所留须含块头每一员");
        let besides: Vec<&str> = BLOCK_FACTS.iter().copied().filter(|f| !HEADER_FIELDS.contains(f)).collect();
        assert_eq!(besides, vec!["hash", "transactions"]);
        assert!(HEADER_SCALARS.iter().all(|f| HEADER_FIELDS.contains(f)));
        assert_eq!(HEADER_FIELDS[HEADER_REQUIRED - 1], "nonce");
    }
}
