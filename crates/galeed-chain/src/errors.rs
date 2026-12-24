use crate::rpc::{Broke, ProofGap, Trouble};
use crate::judge::Missing;
use galeed::json::Value;

pub const TAIL_MAX: usize = 240;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    NoEndpoint(u64),
    Missing(Missing),
    Behind { by: u64, high: u64 },
    OverAsks { cap: u64, words: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainError {
    pub endpoint: String,
    pub why: Why,
    pub revert: Option<String>,
}

pub const KIND_NODE: &str = "node";
pub const KIND_TRANSPORT: &str = "transport";
pub const KIND_NOT_SERVED: &str = "not-served";
pub const KIND_CONTRADICTION: &str = "contradiction";
pub const KIND_UNREADABLE: &str = "unreadable";
pub const KIND_NO_ENDPOINT: &str = "no-endpoint";
pub const KIND_BEHIND: &str = "behind";
pub const KIND_OVER_ASKS: &str = "over-asks";
pub const K_ENDPOINT: &str = "endpoint";
pub const K_KIND: &str = "kind";
pub const K_WORDS: &str = "words";
pub const K_REVERT: &str = "revert";
pub const K_BROKE: &str = "broke";

impl ChainError {
    pub fn of(endpoint: &str, missing: Missing) -> ChainError {
        let revert = match &missing {
            Missing::Trouble(Trouble::Node(raw)) => revert_of(raw),
            _ => None,
        };
        ChainError { endpoint: endpoint.to_string(), why: Why::Missing(missing), revert }
    }

    pub fn over_asks(endpoint: &str, cap: u64, words: String) -> ChainError {
        ChainError { endpoint: endpoint.to_string(), why: Why::OverAsks { cap, words }, revert: None }
    }

    pub fn no_endpoint(chain_id: u64) -> ChainError {
        ChainError { endpoint: String::new(), why: Why::NoEndpoint(chain_id), revert: None }
    }

    pub fn trouble(&self) -> Option<&Trouble> {
        match &self.why {
            Why::Missing(Missing::Trouble(t)) => Some(t),
            _ => None,
        }
    }

    pub fn said(&self) -> (&'static str, String) {
        match &self.why {
            Why::NoEndpoint(c) => (KIND_NO_ENDPOINT, format!("chainId {c}")),
            Why::Behind { by, high } => (KIND_BEHIND, format!("{by} blocks behind {high}")),
            Why::OverAsks { words, .. } => (KIND_OVER_ASKS, words.clone()),
            Why::Missing(Missing::Unreadable(w)) => (KIND_UNREADABLE, w.clone()),
            Why::Missing(Missing::Trouble(t)) => match t {
                Trouble::Node(w) => (KIND_NODE, w.clone()),
                Trouble::Transport(b) => (KIND_TRANSPORT, b.evidence()),
                Trouble::NotServed(w) => (KIND_NOT_SERVED, w.clone()),
                Trouble::Contradiction(w) => (KIND_CONTRADICTION, w.clone()),
            },
        }
    }

    pub fn tail(&self) -> String {
        tail_of(&self.said().1)
    }

    pub fn face(&self) -> Value {
        let (kind, words) = self.said();
        let mut m = vec![
            (K_ENDPOINT.to_string(), Value::Str(crate::consensus::named_place(&self.endpoint))),
            (K_KIND.to_string(), Value::Str(kind.to_string())),
            (K_WORDS.to_string(), Value::Str(tail_of(&words))),
        ];
        if let Some(r) = &self.revert {
            m.push((K_REVERT.to_string(), Value::Str(r.clone())));
        }
        if let Some(Trouble::Transport(b)) = self.trouble() {
            m.push((K_BROKE.to_string(), broke_face(b)));
        }
        Value::Obj(m)
    }

    pub fn trouble_of_face(face: &Value) -> Option<Trouble> {
        if face.get(K_KIND)?.as_str()? == KIND_TRANSPORT {
            return broke_of_face(face.get(K_BROKE)?).map(Trouble::Transport);
        }
        let words = face.get(K_WORDS)?.as_str()?.to_string();
        Some(match face.get(K_KIND)?.as_str()? {
            KIND_NODE => Trouble::Node(words),
            KIND_NOT_SERVED => Trouble::NotServed(words),
            KIND_CONTRADICTION => Trouble::Contradiction(words),
            _ => return None,
        })
    }
}

pub const K_CODE: &str = "code";
pub const K_NODE: &str = "node";
pub const K_SAID: &str = "said";

pub fn broke_face(b: &Broke) -> Value {
    let s = |x: &str| Value::Str(tail_of(x));
    let at = |code: &str, rest: Vec<(&str, Value)>| {
        let mut m = vec![(K_CODE.to_string(), Value::Str(code.to_string()))];
        m.extend(rest.into_iter().map(|(k, v)| (k.to_string(), v)));
        Value::Obj(m)
    };
    match b {
        Broke::Late { node, deadline } => at("TIMEOUT", vec![(K_NODE, s(node)), ("ms", Value::Int(u64::try_from(deadline.as_millis()).unwrap_or(u64::MAX)))]),
        Broke::Overlong { node, max } => at("OVERSIZE", vec![(K_NODE, s(node)), ("max", Value::Int(*max as u64))]),
        Broke::Status { node, code } => at("HTTP", vec![(K_NODE, s(node)), ("status", Value::Int(u64::from(*code)))]),
        Broke::NotJson => at("NOT_JSON", vec![]),
        Broke::Shapeless { node } => at("NOT_AN_ANSWER", vec![(K_NODE, s(node))]),
        Broke::Proxy { node, said } => at("PROXY", vec![(K_NODE, s(node)), (K_SAID, s(said))]),
        Broke::ProxyCredentials { node, given, said } => at("PROXY_CREDENTIALS", vec![(K_NODE, s(node)), ("given", Value::Bool(*given)), (K_SAID, s(said))]),
        Broke::Closed { node } => at("CLOSED", vec![(K_NODE, s(node))]),
        Broke::Said(x) => at("SAID", vec![(K_SAID, s(x))]),
        Broke::Short => at("SHORT", vec![]),
        Broke::Unread { method } => at("UNREAD", vec![("method", s(method))]),
        Broke::NoEndpoint => at("NO_ENDPOINT", vec![]),
        Broke::KeyRange => at("KEY_OUT_OF_RANGE", vec![]),
        Broke::Unsigned => at("UNSIGNED", vec![]),
        Broke::NoRegistry => at("NO_REGISTRY", vec![]),
        Broke::EchoNotOurs => at("ECHO_NOT_OURS", vec![]),
        Broke::Unserved { node, method } => at("NOT_SERVED", vec![(K_NODE, s(node)), ("method", s(method))]),
        Broke::NoKey { node } => at("NO_KEY_HERE", vec![(K_NODE, s(node))]),
        Broke::LogsBehind { node } => at("LOGS_NOT_YET", vec![(K_NODE, s(node))]),
        Broke::HeadBehind { node, block } => at("HEAD_NOT_YET", vec![(K_NODE, s(node)), ("block", Value::Int(*block))]),
        Broke::ReceiptNotKept { node, block } => at("RECEIPT_NOT_KEPT", vec![(K_NODE, s(node)), ("block", Value::Int(*block))]),
        Broke::OtherChain { node, serves, chain } => at("OTHER_CHAIN", vec![(K_NODE, s(node)), ("serves", Value::Int(*serves)), ("chain", Value::Int(*chain))]),
        Broke::Proof(g) => {
            let (gap, said) = gap_name(g);
            let mut rest = vec![("gap", Value::Str(gap.to_string()))];
            if let Some(x) = said {
                rest.push((K_SAID, s(x)));
            }
            at("PROOF", rest)
        }
    }
}

fn gap_name(g: &ProofGap) -> (&'static str, Option<&str>) {
    match g {
        ProofGap::TxUnread(x) => ("TX_UNREAD", Some(x)),
        ProofGap::NotInBlock => ("NOT_IN_BLOCK", None),
        ProofGap::HeaderUnbuilt => ("HEADER_UNBUILT", None),
        ProofGap::HeaderUnread => ("HEADER_UNREAD", None),
        ProofGap::HeaderHash => ("HEADER_HASH", None),
        ProofGap::NoTxList => ("NO_TX_LIST", None),
        ProofGap::BlockTxUnread(x) => ("BLOCK_TX_UNREAD", Some(x)),
        ProofGap::ReceiptUnbuilt => ("RECEIPT_UNBUILT", None),
        ProofGap::NotInItsBlock => ("NOT_IN_ITS_BLOCK", None),
        ProofGap::TxRoot => ("TX_ROOT", None),
        ProofGap::ReceiptRoot => ("RECEIPT_ROOT", None),
        ProofGap::NoSender => ("NO_SENDER", None),
        ProofGap::ParentUnbuilt => ("PARENT_UNBUILT", None),
        ProofGap::NoAccountProof => ("NO_ACCOUNT_PROOF", None),
        ProofGap::AccountProof => ("ACCOUNT_PROOF", None),
        ProofGap::AccountProofShape => ("ACCOUNT_PROOF_SHAPE", None),
    }
}

pub fn broke_of_face(v: &Value) -> Option<Broke> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let int = |k: &str| match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    Some(match v.get(K_CODE)?.as_str()? {
        "TIMEOUT" => Broke::Late { node: text(K_NODE)?, deadline: std::time::Duration::from_millis(int("ms")?) },
        "OVERSIZE" => Broke::Overlong { node: text(K_NODE)?, max: usize::try_from(int("max")?).ok()? },
        "HTTP" => Broke::Status { node: text(K_NODE)?, code: u16::try_from(int("status")?).ok()? },
        "NOT_JSON" => Broke::NotJson,
        "NOT_AN_ANSWER" => Broke::Shapeless { node: text(K_NODE)? },
        "PROXY" => Broke::Proxy { node: text(K_NODE)?, said: text(K_SAID)? },
        "PROXY_CREDENTIALS" => Broke::ProxyCredentials { node: text(K_NODE)?, given: matches!(v.get("given")?, Value::Bool(true)), said: text(K_SAID)? },
        "CLOSED" => Broke::Closed { node: text(K_NODE)? },
        "SAID" => Broke::Said(text(K_SAID)?),
        "SHORT" => Broke::Short,
        "UNREAD" => Broke::Unread { method: text("method")? },
        "NO_ENDPOINT" => Broke::NoEndpoint,
        "KEY_OUT_OF_RANGE" => Broke::KeyRange,
        "UNSIGNED" => Broke::Unsigned,
        "NO_REGISTRY" => Broke::NoRegistry,
        "ECHO_NOT_OURS" => Broke::EchoNotOurs,
        "NOT_SERVED" => Broke::Unserved { node: text(K_NODE)?, method: text("method")? },
        "NO_KEY_HERE" => Broke::NoKey { node: text(K_NODE)? },
        "LOGS_NOT_YET" => Broke::LogsBehind { node: text(K_NODE)? },
        "HEAD_NOT_YET" => Broke::HeadBehind { node: text(K_NODE)?, block: int("block")? },
        "RECEIPT_NOT_KEPT" => Broke::ReceiptNotKept { node: text(K_NODE)?, block: int("block")? },
        "OTHER_CHAIN" => Broke::OtherChain { node: text(K_NODE)?, serves: int("serves")?, chain: int("chain")? },
        "PROOF" => Broke::Proof(match v.get("gap")?.as_str()? {
            "TX_UNREAD" => ProofGap::TxUnread(text(K_SAID)?),
            "NOT_IN_BLOCK" => ProofGap::NotInBlock,
            "HEADER_UNBUILT" => ProofGap::HeaderUnbuilt,
            "HEADER_UNREAD" => ProofGap::HeaderUnread,
            "HEADER_HASH" => ProofGap::HeaderHash,
            "NO_TX_LIST" => ProofGap::NoTxList,
            "BLOCK_TX_UNREAD" => ProofGap::BlockTxUnread(text(K_SAID)?),
            "RECEIPT_UNBUILT" => ProofGap::ReceiptUnbuilt,
            "NOT_IN_ITS_BLOCK" => ProofGap::NotInItsBlock,
            "TX_ROOT" => ProofGap::TxRoot,
            "RECEIPT_ROOT" => ProofGap::ReceiptRoot,
            "NO_SENDER" => ProofGap::NoSender,
            "PARENT_UNBUILT" => ProofGap::ParentUnbuilt,
            "NO_ACCOUNT_PROOF" => ProofGap::NoAccountProof,
            "ACCOUNT_PROOF" => ProofGap::AccountProof,
            "ACCOUNT_PROOF_SHAPE" => ProofGap::AccountProofShape,
            _ => return None,
        }),
        _ => return None,
    })
}

pub const REVERT_RPC_CODE: i64 = 3;

pub fn reverted(e: &ChainError) -> Option<(String, Option<String>)> {
    e.revert.as_ref().map(|d| (d.clone(), revert_reason(&format!("{{\"data\":\"{d}\"}}"))))
}

fn revert_of(raw: &str) -> Option<String> {
    let err = crate::wire::parse(raw.as_bytes())?;
    let code = err.member("code").map(crate::wire::write).and_then(|s| s.trim_matches('"').parse::<i64>().ok());
    let data = err.member("data").and_then(|d| d.as_str().or_else(|| d.member("data").and_then(|x| x.as_str())));
    match data.map(str::trim).filter(|d| d.starts_with("0x") && galeed::hexform::decode_digits(&d.as_bytes()[2..]).is_some()) {
        Some(d) => Some(d.to_string()),
        None if code == Some(REVERT_RPC_CODE) => Some(String::new()),
        None => None,
    }
}

pub fn revert_reason(raw: &str) -> Option<String> {
    crate::said::reverted(raw).map(|r| match r {
        crate::said::Reverted::Text(t) => t,
        other => other.evidence(),
    })
}


pub fn tail_of(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        let c = if c.is_control() { '.' } else { c };
        if out.len() + c.len_utf8() > TAIL_MAX {
            break;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trouble_is_faced_as_it_came_and_read_back() {
        for t in [Trouble::Node("{\"code\":-32000,\"message\":\"x\"}".into()), Trouble::Transport(Broke::Status { node: "http://a".into(), code: 503 }), Trouble::NotServed("k".into()), Trouble::Contradiction("k".into())] {
            let e = ChainError::of("alpha", Missing::Trouble(t.clone()));
            assert_eq!(ChainError::trouble_of_face(&e.face()), Some(t));
        }
        let u = ChainError::of("beta", Missing::Trouble(Trouble::Transport(Broke::Said("tls: handshake\u{7}failed".into()))));
        assert_eq!(u.tail(), "tls: handshake.failed", "控制字节换成 . ,原话仍在");
        assert_eq!(ChainError::of("c", Missing::Unreadable("\"x\"".into())).face().get(K_KIND).and_then(Value::as_str), Some(KIND_UNREADABLE));
        assert_eq!(ChainError::no_endpoint(7).face().get(K_KIND).and_then(Value::as_str), Some(KIND_NO_ENDPOINT));
        assert_eq!(ChainError::trouble_of_face(&ChainError::no_endpoint(7).face()), None);
    }

    #[test]
    fn every_transport_trouble_is_faced_as_its_structure_and_read_back() {
        let n = || "http://a:1".to_string();
        let all = [
            Broke::Late { node: n(), deadline: std::time::Duration::from_millis(5000) },
            Broke::Overlong { node: n(), max: 64 },
            Broke::Status { node: n(), code: 429 },
            Broke::NotJson,
            Broke::Shapeless { node: n() },
            Broke::Proxy { node: n(), said: "no answer".into() },
            Broke::ProxyCredentials { node: n(), given: false, said: "407".into() },
            Broke::ProxyCredentials { node: n(), given: true, said: "407".into() },
            Broke::Closed { node: n() },
            Broke::Said("net.connect · http://a:1: refused".into()),
            Broke::Short,
            Broke::Unread { method: "eth_blockNumber".into() },
            Broke::NoEndpoint,
            Broke::KeyRange,
            Broke::Unsigned,
            Broke::NoRegistry,
            Broke::EchoNotOurs,
            Broke::Unserved { node: n(), method: "eth_getProof".into() },
            Broke::NoKey { node: n() },
            Broke::Proof(ProofGap::TxUnread("x".into())),
            Broke::Proof(ProofGap::AccountProofShape),
        ];
        for b in all {
            let e = ChainError::of("alpha", Missing::Trouble(Trouble::Transport(b.clone())));
            assert_eq!(ChainError::trouble_of_face(&e.face()), Some(Trouble::Transport(b.clone())), "{b:?}");
            assert_eq!(e.face().get(K_WORDS).and_then(Value::as_str), Some(b.evidence().as_str()), "the words are the machine form");
        }
        let words_only = Value::Obj(vec![(K_KIND.to_string(), Value::Str(KIND_TRANSPORT.into())), (K_WORDS.to_string(), Value::Str("HTTP_429 http://a:1".into()))]);
        assert_eq!(ChainError::trouble_of_face(&words_only), None, "words are never read back as a trouble");
        let unknown = Value::Obj(vec![(K_CODE.to_string(), Value::Str("SOMETHING_ELSE".into()))]);
        assert_eq!(broke_of_face(&unknown), None, "a code outside the closed table reads as nothing");
        let unknown_gap = Value::Obj(vec![(K_CODE.to_string(), Value::Str("PROOF".into())), ("gap".to_string(), Value::Str("NO_SUCH_GAP".into()))]);
        assert_eq!(broke_of_face(&unknown_gap), None, "a proof gap outside its closed table reads as nothing");
    }

    #[test]
    fn tail_is_capped_and_never_splits_a_char() {
        let long: String = "漢".repeat(200);
        let t = tail_of(&long);
        assert!(t.len() <= TAIL_MAX);
        assert_eq!(t.chars().count(), TAIL_MAX / 3);
        assert!(long.starts_with(&t));
    }
}

#[cfg(test)]
mod revert_tests {
    use super::*;

    fn error_string(said: &str) -> String {
        let mut b = vec![0x08, 0xc3, 0x79, 0xa0];
        let mut word = [0u8; 32];
        word[31] = 32;
        b.extend_from_slice(&word);
        let mut len = [0u8; 32];
        len[31] = said.len() as u8;
        b.extend_from_slice(&len);
        let mut body = said.as_bytes().to_vec();
        body.resize(body.len().div_ceil(32) * 32, 0);
        b.extend_from_slice(&body);
        galeed::hexform::encode(&b)
    }

    #[test]
    fn a_venue_that_refuses_says_it_in_words() {
        for said in ["unknown seat", "not open", "window has not passed"] {
            let raw = format!(r#"{{"code":3,"message":"execution reverted","data":"{}"}}"#, error_string(said));
            assert_eq!(revert_reason(&raw).as_deref(), Some(said), "{said}");
            let e = ChainError::of("a", Missing::Trouble(Trouble::Node(raw)));
            assert_eq!(reverted(&e).map(|(d, w)| (d.len() > 2, w)), Some((true, Some(said.to_string()))));
        }
        assert_eq!(revert_reason("execution reverted 0xdeadbeef"), None, "没有 data 成员即不当回滚读");
        assert_eq!(revert_reason(r#"{"data":"0x"}"#).as_deref(), Some("no reason given"));
        assert!(revert_reason(r#"{"data":"0xdeadbeef"}"#).is_some_and(|w| w.starts_with("custom error")));
        let silent = ChainError::of("a", Missing::Trouble(Trouble::Node(r#"{"code":3,"message":"execution reverted"}"#.into())));
        assert_eq!(reverted(&silent).map(|(d, _)| d), Some(String::new()), "码 3 而无 data:回滚,原因空");
    }
}
