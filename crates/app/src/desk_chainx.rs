use crate::lang::Key;
use galeed::json::Value;
use galeed_chain::rpc::{self, Trouble};
use galeed_chain::errors::{self, ChainError};
use galeed_chain::said::{self, Refusal};


const INDEX_BEHIND: &str = "BEHIND";

const NO_ADDRESS: &str = "eth_getLogs NO_ADDRESS";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Known {
    NoEndpoint,
    Address,
    Name,
    Connect,
    Handshake,
    Certificate,
    Timeout,
    Overlong,
    NotJson,
    Shape,
    Closed,
    Status,
    OtherChain,
    Node(crate::fault::Known),
    Behind,
    ReceiptNotKept,
    OverAsks,
    NotRecorded,
    Contradiction,
    Unreadable,
    IndexBehind,
    NoAddress,
}

impl Known {
    pub const ALL: [Known; 21] = [
        Known::NoEndpoint,
        Known::Address,
        Known::Name,
        Known::Connect,
        Known::Handshake,
        Known::Certificate,
        Known::Timeout,
        Known::Overlong,
        Known::NotJson,
        Known::Shape,
        Known::Closed,
        Known::Status,
        Known::OtherChain,
        Known::Behind,
        Known::ReceiptNotKept,
        Known::OverAsks,
        Known::NotRecorded,
        Known::Contradiction,
        Known::Unreadable,
        Known::IndexBehind,
        Known::NoAddress,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Known::NoEndpoint => "chain.no-endpoint",
            Known::Address => "chain.address",
            Known::Name => "chain.host-name",
            Known::Connect => "chain.unreachable",
            Known::Handshake => "chain.tls-protocol",
            Known::Certificate => "chain.certificate",
            Known::Timeout => "chain.timeout",
            Known::Overlong => "chain.overlong",
            Known::NotJson => "chain.not-json",
            Known::Shape => "chain.shape",
            Known::Closed => "chain.closed",
            Known::Status => "chain.http-status",
            Known::OtherChain => "chain.chain-mismatch",
            Known::Node(k) => k.as_str(),
            Known::Behind => "chain.node-behind",
            Known::ReceiptNotKept => "chain.receipt-not-kept",
            Known::OverAsks => "chain.over-asks",
            Known::NotRecorded => "chain.not-recorded",
            Known::Contradiction => "chain.recording-contradicts",
            Known::Unreadable => "chain.unreadable",
            Known::IndexBehind => "chain.index-behind",
            Known::NoAddress => "chain.no-address",
        }
    }

    pub fn sentence(self) -> Key {
        match self {
            Known::NoEndpoint => Key::ChainNoEndpoint,
            Known::Address => Key::ChainAddress,
            Known::Name => Key::ChainHostName,
            Known::Connect => Key::ChainUnreachable,
            Known::Handshake => Key::ChainTlsProtocol,
            Known::Certificate => Key::ChainCertificate,
            Known::Timeout => Key::ChainTimeout,
            Known::Overlong => Key::ChainOverlong,
            Known::NotJson => Key::ChainNotJson,
            Known::Shape => Key::ChainShape,
            Known::Closed => Key::ChainClosed,
            Known::Status => Key::ChainHttpStatus,
            Known::OtherChain => Key::ChainChainMismatch,
            Known::Node(k) => k.what(),
            Known::Behind => Key::ChainNodeBehind,
            Known::ReceiptNotKept => Key::ChainReceiptNotKept,
            Known::OverAsks => Key::TokScanOverAsks,
            Known::NotRecorded => Key::ChainNotRecorded,
            Known::Contradiction => Key::ChainRecordingContradicts,
            Known::Unreadable => Key::ChainUnreadable,
            Known::IndexBehind => Key::ChainIndexBehind,
            Known::NoAddress => Key::ChainNoAddress,
        }
    }

    pub fn of_key(key: &str) -> Option<Known> {
        Known::ALL.iter().copied().find(|k| k.key() == key).or_else(|| crate::fault::Known::ALL.iter().copied().find(|k| k.as_str() == key).map(Known::Node))
    }

    pub fn of(t: &Trouble) -> Known {
        match t {
            Trouble::NotServed(_) => Known::NotRecorded,
            Trouble::Contradiction(_) => Known::Contradiction,
            Trouble::Transport(rpc::Broke::ReceiptNotKept { .. }) => Known::ReceiptNotKept,
            Trouble::Transport(rpc::Broke::OtherChain { .. }) => Known::OtherChain,
            Trouble::Transport(_) => match said::refusal(t) {
                Some(Refusal::Other(_) | Refusal::Coded(_)) => Known::Status,
                Some(_) => Known::family(t),
                None => Known::of_transport(t),
            },
            Trouble::Node(_) => Known::family(t),
        }
    }

    fn family(t: &Trouble) -> Known {
        crate::chainx::said_fault("", t).which().map_or(Known::Unreadable, Known::Node)
    }

    fn of_transport(t: &Trouble) -> Known {
        use galeed_chain::body::Layer;
        use rpc::Broke;
        if galeed_chain::endpoints::unread_address(t).is_some() {
            return Known::Address;
        }
        if let Some(l) = Layer::of(t) {
            return match l {
                Layer::Name => Known::Name,
                Layer::Connect => Known::Connect,
                Layer::Handshake => Known::Handshake,
                Layer::Certificate => Known::Certificate,
            };
        }
        if galeed_chain::consensus::wrong_chain_of(t).is_some() {
            return Known::OtherChain;
        }
        if galeed_chain::endpoints::is_outside(t) {
            return Known::NotJson;
        }
        match t {
            Trouble::Transport(Broke::Late { .. }) => Known::Timeout,
            Trouble::Transport(Broke::Overlong { .. }) => Known::Overlong,
            Trouble::Transport(Broke::NotJson) => Known::NotJson,
            Trouble::Transport(Broke::Shapeless { .. }) => Known::Shape,
            Trouble::Transport(Broke::Closed { .. }) => Known::Closed,
            other => Known::family(other),
        }
    }

    pub fn of_error(e: &ChainError) -> Known {
        if let Some(Trouble::Transport(rpc::Broke::Said(w))) = e.trouble() {
            if w.ends_with(NO_ADDRESS) {
                return Known::NoAddress;
            }
        }
        match (&e.why, e.trouble()) {
            (_, Some(t)) => Known::of(t),
            (errors::Why::NoEndpoint(_), _) => Known::NoEndpoint,
            (errors::Why::Behind { .. }, _) => Known::Behind,
            (errors::Why::OverAsks { .. }, _) => Known::OverAsks,
            (errors::Why::Missing(galeed_chain::judge::Missing::Unreadable(words)), _) => Known::of_unreadable(words),
            _ => Known::Unreadable,
        }
    }

    fn of_unreadable(words: &str) -> Known {
        let said: Vec<&str> = words.split(' ').collect();
        let Some(at) = said.iter().position(|w| *w == galeed_chain::scan::LOG_INDEX) else { return Known::Unreadable };
        if said.get(at + 2) == Some(&INDEX_BEHIND) { Known::IndexBehind } else { Known::Unreadable }
    }

    pub fn answers(words: &str) -> bool {
        let hex = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_hexdigit());
        let counted = |w: &str| w.strip_prefix('[').and_then(|w| w.strip_suffix(']')).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        match words.split(' ').collect::<Vec<_>>().as_slice() {
            [w] => ["null", "true", "false"].contains(w) || hex(w.strip_prefix("0x").unwrap_or(w)) || counted(w),
            [n, digest] => counted(n) && hex(digest),
            _ => false,
        }
    }

    pub fn of_words(words: &str) -> Known {
        if words.ends_with(NO_ADDRESS) {
            return Known::NoAddress;
        }
        let said: Vec<&str> = words.split(' ').filter(|w| !w.is_empty()).collect();
        let index = said.iter().position(|w| *w == galeed_chain::scan::LOG_INDEX);
        if index.is_some_and(|at| said.get(at + 2) == Some(&INDEX_BEHIND)) {
            return Known::IndexBehind;
        }
        trouble_in(words).map_or(Known::Unreadable, |t| Known::of(&t))
    }

    pub fn of_face(face: &Value) -> Option<Known> {
        if let Some(Trouble::Transport(rpc::Broke::Said(w))) = ChainError::trouble_of_face(face) {
            if w.ends_with(NO_ADDRESS) {
                return Some(Known::NoAddress);
            }
        }
        if let Some(t) = ChainError::trouble_of_face(face) {
            return Some(Known::of(&t));
        }
        match face.get(errors::K_KIND)?.as_str()? {
            errors::KIND_NO_ENDPOINT => Some(Known::NoEndpoint),
            errors::KIND_BEHIND => Some(Known::Behind),
            errors::KIND_OVER_ASKS => Some(Known::OverAsks),
            errors::KIND_UNREADABLE => Some(face.get(errors::K_WORDS).and_then(Value::as_str).map_or(Known::Unreadable, Known::of_unreadable)),
            _ => None,
        }
    }
}

fn http_status(words: &str) -> Option<u16> {
    words.split(' ').find_map(|w| w.strip_prefix("HTTP_")?.parse().ok())
}

fn trouble_in(words: &str) -> Option<Trouble> {
    let said: Vec<&str> = words.split(' ').filter(|w| !w.is_empty()).collect();
    let said = match said.iter().position(|w| *w == galeed_chain::scan::LOG_INDEX) {
        Some(at) => said.get(at + 2..).unwrap_or_default().to_vec(),
        None => said,
    };
    if said.is_empty() {
        return None;
    }
    if let Some(l) = galeed_chain::body::Layer::ALL.into_iter().find(|l| said.contains(&l.code())) {
        return Some(Trouble::Transport(rpc::Broke::Said(format!("{} \u{b7} ", l.code()))));
    }
    if let Some(code) = http_status(words) {
        return Some(rpc::status("", code));
    }
    if let Some(b) = transport_forms().into_iter().find(|b| b.evidence().split(' ').next().is_some_and(|head| said.contains(&head))) {
        return Some(Trouble::Transport(b));
    }
    let coded = said.windows(2).find(|w| w[0].trim_start_matches('{') == "\"code\"").and_then(|w| w[1].trim_matches(['"', '}']).parse::<i64>().ok());
    let plain: String = said.join(" ").chars().filter(|c| !['"', '\\', '{', '}'].contains(c)).collect();
    Some(Trouble::Node(coded.map_or_else(|| said.join(" "), |n| format!("{{\"code\":{n},\"message\":\"{plain}\"}}"))))
}

fn transport_forms() -> [rpc::Broke; 12] {
    use rpc::Broke;
    let node = String::new;
    [
        Broke::Late { node: node(), deadline: std::time::Duration::ZERO },
        Broke::Overlong { node: node(), max: 0 },
        Broke::NotJson,
        Broke::Shapeless { node: node() },
        Broke::Proxy { node: node(), said: node() },
        Broke::ProxyCredentials { node: node(), given: false, said: node() },
        Broke::ProxyCredentials { node: node(), given: true, said: node() },
        Broke::Closed { node: node() },
        Broke::ReceiptNotKept { node: node(), block: 0 },
        Broke::OtherChain { node: node(), serves: 0, chain: 0 },
        Broke::Unserved { node: node(), method: node() },
        Broke::NoKey { node: node() },
    ]
}

pub fn said_by_node(place: Option<&str>, chain: Option<&str>, said: &str, answered: impl Fn(&str) -> String) -> String {
    use crate::lang::{t, with_detail};
    if Known::answers(said) {
        return answered(said);
    }
    let k = Known::of_words(said);
    if k == Known::NoAddress {
        return chain.map_or_else(|| t(k.sentence()).to_string(), |c| with_detail(c, t(k.sentence())));
    }
    let words = match (k, trouble_in(said), http_status(said)) {
        (Known::Status, _, Some(code)) => return answered(&format!("HTTP {code}")),
        (Known::Node(_), Some(trouble), _) => crate::chainx::NodeKind::of_trouble(place.unwrap_or_default(), &trouble).said(),
        _ => t(k.sentence()).trim_end_matches(['\u{3002}', '.']),
    };
    place.map_or_else(|| answered(words), |at| format!("{at}: {words}"))
}

pub fn key_in(face: &Value) -> Option<&'static str> {
    if let Some(k) = Known::of_face(face) {
        return Some(k.key());
    }
    match face {
        Value::Obj(m) => m.iter().find_map(|(_, v)| key_in(v)),
        Value::Arr(a) => a.iter().find_map(key_in),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trouble_lands_on_one_member_with_a_sentence() {
        for k in Known::ALL {
            assert!(!crate::lang::both(k.sentence()).0.is_empty(), "{} 无句", k.key());
        }
        let node = |w: &str| Trouble::Node(format!("{{\"code\":-32000,\"message\":\"{w}\"}}"));
        let family = |t: &Trouble| Known::Node(crate::chainx::said_fault("", t).which().expect("a family member"));
        for w in ["insufficient funds for gas * price + value", "nonce too low", "something else"] {
            assert_eq!(Known::of(&node(w)), family(&node(w)), "{w}");
        }
        let limited = galeed_chain::rpc::status("http://n", 429);
        assert_eq!(Known::of(&limited), family(&limited), "429 是网关替节点说的,照来家那一表");
        assert_eq!(Known::of(&galeed_chain::rpc::late("http://n", std::time::Duration::from_secs(1))), Known::Timeout);
        assert_eq!(Known::of(&galeed_chain::rpc::status("http://n", 502)), Known::Status);
        assert_eq!(Known::of(&galeed_chain::endpoints::address_trouble("127.0.0.1:1")), Known::Address);
        assert_eq!(Known::of(&galeed_chain::consensus::wrong_chain(1, 2)), Known::OtherChain);
        assert_eq!(Known::of(&Trouble::NotServed("k".into())), Known::NotRecorded);
        let asks = Trouble::Transport(galeed_chain::rpc::Broke::ProxyCredentials { node: "http://n".into(), given: false, said: "407".into() });
        let refuses = Trouble::Transport(galeed_chain::rpc::Broke::ProxyCredentials { node: "http://n".into(), given: true, said: "407".into() });
        assert_eq!(Known::of(&asks), Known::Node(crate::fault::Known::ProxyCredentialsMissing));
        assert_eq!(Known::of(&refuses), Known::Node(crate::fault::Known::ProxyCredentialsRefused));
        assert_ne!(Known::of(&Trouble::Transport(galeed_chain::rpc::Broke::Proxy { node: "http://n".into(), said: "down".into() })), Known::Connect);
        assert_eq!(Known::of_error(&ChainError::no_endpoint(1)), Known::NoEndpoint);
        let index_said = |said: &str| ChainError::of("https://logs.example/", galeed_chain::judge::Missing::Unreadable(format!("logs.example {} {said}", galeed_chain::scan::LOG_INDEX)));
        let e = index_said("eth_blockNumber BEHIND 90");
        assert_eq!((Known::of_error(&e), Known::of_face(&e.face())), (Known::IndexBehind, Some(Known::IndexBehind)), "victim: one told only that an answer did not read");
        let unaddressed = ChainError::of("https://node.example/", galeed_chain::judge::Missing::Trouble(Trouble::Transport(rpc::Broke::Said("chain 1 eth_getLogs NO_ADDRESS".into()))));
        assert_eq!((Known::of_error(&unaddressed), Known::of_face(&unaddressed.face())), (Known::NoAddress, Some(Known::NoAddress)), "victim: one told a node failed while no public node was asked");
        let not_kept = ChainError::of("https://node.example/", galeed_chain::judge::Missing::Trouble(Trouble::Transport(rpc::Broke::ReceiptNotKept { node: "node.example".into(), block: 5 })));
        assert_eq!((Known::of_error(&not_kept), Known::of_face(&not_kept.face())), (Known::ReceiptNotKept, Some(Known::ReceiptNotKept)), "victim: one told a node failed while it only keeps no receipt so old");
        let other = ChainError::of("https://logs.example/", galeed_chain::judge::Missing::Unreadable(format!("logs.example {} eth_getLogs NOT_LOGS", galeed_chain::scan::LOG_INDEX)));
        assert_eq!(Known::of_error(&other), Known::Unreadable, "another miss of the log index keeps its sentence");
        let funds = node("insufficient funds");
        let face = Value::Obj(vec![("errors".into(), Value::Arr(vec![ChainError::of("a", galeed_chain::judge::Missing::Trouble(funds.clone())).face()]))]);
        assert_eq!(key_in(&face), Some(family(&funds).key()), "答形深处的那一枚错照读");
        assert_eq!(Known::of_key(family(&funds).key()), Some(family(&funds)), "来家成员按其码读回");
    }
}
