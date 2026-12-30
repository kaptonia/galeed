use crate::fault::Fault;
use crate::key::Address;
use galeed::json::Value;
use galeed_chain::rpc;
pub use galeed_send::Why;

pub use galeed_send::batch::{before_of, fence, fence_open, Batch, Fenced, OnChain, FENCE_PAUSES};
pub use galeed_send::batch::Lane;
pub use galeed_send::node::{forget_serving, refusal_of, route_of, said, wei, Endpoint, Got, Https, Kind, Layer, NodeAddr, Refusal, Said, Wire, FEE_FACTS, MAX_HEAD_LAG, SEND_BACKOFF, TIP_FACTS, TX_FACTS};

pub fn speak() {
    galeed_send::node::say_layers(|l, node, detail| crate::lang::filln(layer_key(l), &[node, detail]));
    galeed_chain::rest::keys_from(crate::machine::rest_keys_now);
}

pub const REST_KEYS_ENV: &str = "GALEED_REST_KEYS";

static KEYS_FILE: std::sync::OnceLock<Option<galeed_chain::rest::KeysFileBad>> = std::sync::OnceLock::new();

pub fn keys_file() -> Option<galeed_chain::rest::KeysFileBad> {
    *KEYS_FILE.get_or_init(|| {
        let path = std::env::var_os(REST_KEYS_ENV).filter(|p| !p.is_empty())?;
        match galeed_chain::rest::keys_file(std::path::Path::new(&path)) {
            Ok(keys) => {
                galeed_chain::rest::hold_file_keys(keys);
                None
            }
            Err(why) => Some(why),
        }
    })
}

pub fn keys_file_said() -> Option<String> {
    use crate::lang::{fill1, Key};
    use galeed_chain::rest::KeysFileBad;
    let key = match keys_file()? {
        KeysFileBad::Unreadable => Key::NetRestFileUnreadable,
        KeysFileBad::NotUtf8 => Key::NetRestFileNotUtf8,
        KeysFileBad::Shape => Key::NetRestFileShape,
    };
    Some(fill1(key, REST_KEYS_ENV))
}

pub fn nodes_of(s: &crate::settings::Settings) -> Vec<Endpoint> {
    galeed_send::node::settings_nodes(&s.ground())
}

pub fn log_index_in_use(c: &galeed_seal::ground::Chain, url: &str) -> bool {
    galeed_send::node::log_index_in_use(c, url)
}

pub fn log_indexes_of(s: &crate::settings::Settings) -> Vec<(u64, String)> {
    galeed_send::node::log_indexes_of(&s.ground())
}

pub use galeed_send::node::IndexTable;

pub fn index_table(s: &crate::settings::Settings) -> galeed_send::node::IndexTable {
    galeed_send::node::index_table(&s.ground())
}

pub fn read_by_default(list: Vec<galeed_seal::ground::Chain>) {
    galeed_send::node::read_index_table_by_default(galeed_send::node::index_table(&galeed_seal::ground::Ground { list, ..galeed_seal::ground::Ground::default() }));
}

pub fn chain_nodes(g: &galeed_seal::ground::Ground, chain: u64) -> Vec<String> {
    galeed_send::node::written_of(g, chain)
}

fn layer_key(l: Layer) -> crate::lang::Key {
    match l {
        Layer::Name => crate::lang::Key::Tail232,
        Layer::Connect => crate::lang::Key::Tail233,
        Layer::Handshake => crate::lang::Key::Tail234,
        Layer::Certificate => crate::lang::Key::Tail235,
    }
}

pub fn typed(spec: &str) -> Result<Endpoint, String> {
    Endpoint::typed(spec).map_err(|w| said_of(&w))
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub value: Value,
    pub sources: usize,
    pub single_source: bool,
    pub unanswered: Vec<Why>,
    pub differed: Vec<Why>,
}

fn reading_of(r: galeed_send::node::Reading) -> Reading {
    Reading { value: galeed_chain::form::own(r.value), sources: r.sources, single_source: r.single_source, unanswered: r.unanswered, differed: r.differed }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Unreachable,
    Tls,
    Timeout,
    Unserved,
    NoKey,
    Limited,
    Credentials,
    OtherChain,
    Unreadable,
    Refused,
    Differed,
    Behind,
    BadAddress,
    Unproven,
    NoAnswer,
}

impl NodeKind {
    pub fn of_trouble(node: &str, t: &rpc::Trouble) -> NodeKind {
        use galeed_send::Code as C;
        if matches!(t, rpc::Trouble::Transport(rpc::Broke::Proof(_))) {
            return NodeKind::Unproven;
        }
        use galeed_send::node::{Layer, Said, Wire};
        if let Said::Wire(Wire::Tls(Layer::Name | Layer::Connect)) = galeed_send::node::said(t) {
            return NodeKind::Unreachable;
        }
        match galeed_send::node::said_trouble(node, t).code {
            C::Unreachable | C::ProxyUnreachable => NodeKind::Unreachable,
            C::NodeTls => NodeKind::Tls,
            C::NodeTimeout => NodeKind::Timeout,
            C::ServiceUnserved | C::MethodMissing => NodeKind::Unserved,
            C::ServiceKeyMissing => NodeKind::NoKey,
            C::RateLimited => NodeKind::Limited,
            C::NodeAuth | C::ProxyCredentialsMissing | C::ProxyCredentialsRefused => NodeKind::Credentials,
            C::WrongChain => NodeKind::OtherChain,
            C::AnswerTooLong | C::AnswerNotJson | C::ChainShape => NodeKind::Unreadable,
            C::NodeRefused | C::ContractRefused => NodeKind::Refused,
            _ => NodeKind::NoAnswer,
        }
    }

    pub fn said(self) -> &'static str {
        use crate::lang::{t, Key};
        t(match self {
            NodeKind::Unreachable => Key::NetSaidUnreachable,
            NodeKind::Tls => Key::NetSaidTls,
            NodeKind::Timeout => Key::NetSaidTimeout,
            NodeKind::Unserved => Key::NetSaidUnserved,
            NodeKind::NoKey => Key::NetSaidNoKey,
            NodeKind::Limited => Key::NetSaidLimited,
            NodeKind::Credentials => Key::NetSaidCredentials,
            NodeKind::OtherChain => Key::NetSaidOtherChain,
            NodeKind::Unreadable => Key::NetSaidUnreadable,
            NodeKind::Refused => Key::NetSaidRefused,
            NodeKind::Differed => Key::NetSaidDiffered,
            NodeKind::Behind => Key::NetSaidBehind,
            NodeKind::BadAddress => Key::NetSaidBadAddress,
            NodeKind::Unproven => Key::NetSaidUnproven,
            NodeKind::NoAnswer => Key::NetSaidNoAnswer,
        })
    }
}

pub fn kinds_of(w: &Why) -> Vec<(String, NodeKind)> {
    match w {
        Why::Node { node, trouble } => vec![(node.clone(), NodeKind::of_trouble(node, trouble))],
        Why::Unreadable { node } | Why::NotHeight { node, .. } | Why::NoTime { node } | Why::NonceUnread { node } => vec![(node.clone(), NodeKind::Unreadable)],
        Why::Differs { node } => vec![(node.clone(), NodeKind::Differed)],
        Why::Scheme { node } | Why::Port { node } | Why::NotAddress { node } | Why::NotSpec { node } => vec![(node.clone(), NodeKind::BadAddress)],
        Why::Behind { node, .. } => vec![(node.clone(), NodeKind::Behind)],
        Why::WrongChainNode { node, .. } => vec![(node.clone(), NodeKind::OtherChain)],
        Why::AtChain { why, .. } => kinds_of(why),
        Why::Each(all) => all.iter().flat_map(kinds_of).collect(),
        Why::Scan { unanswered, .. } => unanswered.iter().flat_map(kinds_of).collect(),
        _ => Vec::new(),
    }
}

pub fn plain_of(ws: &[Why]) -> Vec<String> {
    ws.iter().flat_map(plain_lines).collect()
}

fn plain_lines(w: &Why) -> Vec<String> {
    match w {
        Why::Node { node, trouble } => {
            let kind = NodeKind::of_trouble(node, trouble);
            vec![match (kind, galeed_send::node_said(trouble)) {
                (NodeKind::Refused, Some(said)) => format!("{node}: {} \u{b7} {said}", kind.said()),
                _ => format!("{node}: {}", kind.said()),
            }]
        }
        Why::AtChain { why, .. } => plain_lines(why),
        Why::Each(all) => all.iter().flat_map(plain_lines).collect(),
        Why::Scan { unanswered, refused } => {
            let lines: Vec<String> = unanswered.iter().flat_map(|w| if let Why::Text(said) = w { vec![said.clone()] } else { plain_lines(w) }).collect();
            if lines.is_empty() {
                refused.iter().map(|r| r.detail()).collect()
            } else {
                lines
            }
        }
        other => kinds_of(other).into_iter().map(|(node, kind)| format!("{node}: {}", kind.said())).collect(),
    }
}

fn headed(key: crate::lang::Key, node: &str) -> String {
    let said = crate::lang::filln(key, &[node]);
    if !galeed_net::withheld(node) {
        return said;
    }
    let rest = said.strip_prefix(node).map(|r| r.trim_start_matches(':').trim_start()).unwrap_or(&said);
    let mut from = rest.chars();
    from.next().map(|c| c.to_uppercase().chain(from).collect()).unwrap_or_default()
}

pub fn said_of(w: &Why) -> String {
    use crate::lang::{filln, t, Key};
    match w {
        Why::Text(s) => s.clone(),
        Why::Each(all) => all.iter().map(said_of).collect::<Vec<_>>().join(" · "),
        Why::Node { node, trouble } => node_words(node, trouble),
        Why::Unreadable { node } => filln(Key::Tail094, &[node]),
        Why::Differs { node } => filln(Key::TailDiffers, &[node]),
        Why::Scheme { node } => headed(Key::Tail093, node),
        Why::Port { node } => headed(Key::TailNodePort, node),
        Why::NotAddress { node } => headed(Key::TailNodeAddress, node),
        Why::NotSpec { node } => filln(Key::Tail008, &[node]),
        Why::AtChain { chain, why } => format!("{chain}={}", said_of(why)),
        Why::NoHeadNode { chain } => filln(Key::Tail095, &[&chain.to_string()]),
        Why::NoTimeNode { chain } => filln(Key::Tail097, &[&chain.to_string()]),
        Why::NotHeight { node, text } => filln(Key::Tail096, &[node, text]),
        Why::Behind { node, lag, high } => filln(Key::TailNodeBehind, &[node, &lag.to_string(), &high.to_string()]),
        Why::NoTime { node } => filln(Key::Tail098, &[node]),
        Why::NotYetAt { has, not_yet } => filln(Key::TailNotYetAt, &[has, not_yet]),
        Why::Differ { count, sources } => filln(Key::Tail086, &[&count.to_string(), sources]),
        Why::NoHistory { nodes } => filln(Key::TailNoHistory, &[nodes]),
        Why::WrongChainNode { node, serves, chain } => filln(Key::TailWrongChainNode, &[node, &serves.to_string(), &chain.to_string()]),
        Why::BalanceNotText(s) => filln(Key::Tail099, &[s]),
        Why::BalanceNotQty(s) => filln(Key::Tail100, &[s]),
        Why::GasNotText(s) => filln(Key::Tail033, &[s]),
        Why::GasNotQty(s) => filln(Key::Tail034, &[s]),
        Why::NoAddress => t(Key::Tail013).to_string(),
        Why::Funds { need, have } => crate::action::funds_tail(*need, *have),
        Why::OnChain { names, tx, block, .. } => format!("{} · {tx} · {block}", names.join(" ")),
        Why::TooEarly { chain, head_time, after } => format!("chainId={chain} headTime={head_time} after={after}"),
        Why::NoNodes => t(Key::Tail084).to_string(),
        Why::NonceUnread { node } => filln(Key::TailNonceUnread, &[node]),
        Why::NonceGap { next, nonce } => format!("nextNonce={next} nonce={nonce}"),
        Why::InTheWay { tx, why } => format!("{} \u{b7} {tx}", said_of(why)),
        Why::Scan { unanswered, .. } => unanswered.iter().map(said_of).collect::<Vec<_>>().join(" · "),
    }
}

pub fn trouble_said(url: &str, t: &rpc::Trouble) -> String {
    node_words(&galeed_net::sayable(url), t)
}

fn node_words(url: &str, t: &rpc::Trouble) -> String {
    let (what, inner) = match t {
        rpc::Trouble::Transport(rpc::Broke::OtherChain { serves, chain, .. }) => return crate::lang::filln(crate::lang::Key::TailWrongChainNode, &[url, &serves.to_string(), &chain.to_string()]),
        rpc::Trouble::Node(e) => (crate::lang::t(crate::lang::Key::Tail089), e.clone()),
        rpc::Trouble::Transport(b @ rpc::Broke::Status { .. }) => (crate::lang::t(crate::lang::Key::Tail089), b.evidence()),
        rpc::Trouble::Transport(b @ rpc::Broke::NoKey { .. }) => (crate::lang::t(crate::lang::Key::TailRestNoKey), b.evidence()),
        rpc::Trouble::Transport(b @ rpc::Broke::Unserved { .. }) => (crate::lang::t(crate::lang::Key::TailRestNotServed), b.evidence()),
        rpc::Trouble::Transport(rpc::Broke::LogsBehind { node }) => (crate::lang::t(crate::lang::Key::TailRestLogsBehind), node.clone()),
        rpc::Trouble::Transport(b @ rpc::Broke::HeadBehind { .. }) => (crate::lang::t(crate::lang::Key::TailHeadBehind), b.evidence()),
        rpc::Trouble::Transport(b @ rpc::Broke::ReceiptNotKept { .. }) => (crate::lang::t(crate::lang::Key::TailReceiptNotKept), b.evidence()),
        rpc::Trouble::Transport(b) => (crate::lang::t(crate::lang::Key::Tail090), b.evidence()),
        rpc::Trouble::NotServed(k) => (crate::lang::t(crate::lang::Key::Tail091), k.clone()),
        rpc::Trouble::Contradiction(k) => (crate::lang::t(crate::lang::Key::Tail092), k.clone()),
    };
    let reason = match t {
        rpc::Trouble::Node(e) if refusal_of(e) == Refusal::Reverted => galeed_chain::said::reverted(e).map(|r| format!(" \u{b7} {}", r.evidence())).unwrap_or_default(),
        _ => String::new(),
    };
    if inner.contains(url) {
        format!("{what}:{inner}{reason}")
    } else {
        format!("{url}: {what}:{inner}{reason}")
    }
}

pub fn said_fault(url: &str, t: &rpc::Trouble) -> Fault {
    galeed_send::node::said_trouble(url, t).into()
}

pub fn address_said(url: &str) -> String {
    said_of(&galeed_send::node::address_said(url))
}

pub fn fee_source_line(fees: Option<&galeed_chain::send::Fees>) -> Option<crate::lang::Key> {
    match fees {
        Some(f) if f.from_chain => None,
        _ => Some(crate::lang::Key::U3FeeFallback),
    }
}

pub fn endpoint_at(url: &str) -> Option<Box<dyn rpc::Endpoint + Send>> {
    speak();
    galeed_send::node::endpoint_at(url)
}

pub fn https(url: &str) -> Option<Https> {
    speak();
    galeed_send::node::https(url)
}

pub use galeed_send::node::OneRead;

pub fn ask(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, Fault> {
    speak();
    galeed_send::node::ask(eps, method, &galeed_chain::form::core(params)).map(reading_of).map_err(Fault::from)
}

pub fn ask_named(eps: &[Endpoint], method: &str, params: &Value, facts: &[&str]) -> Result<Reading, Fault> {
    speak();
    galeed_send::node::ask_named(eps, method, &galeed_chain::form::core(params), facts).map(reading_of).map_err(Fault::from)
}

pub fn ask_call(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, (Fault, bool)> {
    speak();
    galeed_send::node::ask_call(eps, method, &galeed_chain::form::core(params)).map(reading_of).map_err(|(t, call)| (Fault::from(t), call))
}

pub fn tx_known(urls: &[NodeAddr], chain: u64, hash: &[u8; 32]) -> bool {
    speak();
    galeed_send::node::tx_known(urls, chain, hash)
}

pub use galeed_send::node::AsHeld;

pub fn tx_as_held(urls: &[NodeAddr], chain: u64, tx: &str) -> AsHeld {
    speak();
    galeed_send::node::tx_as_held(urls, chain, tx)
}

pub fn head_block(eps: &[Endpoint], chain: u64) -> Result<(u64, usize), Fault> {
    speak();
    galeed_send::node::head_block(eps, chain).map_err(Fault::from)
}

pub fn heads(eps: &[Endpoint], chains: &[u64], within: Option<std::time::Duration>) -> Vec<(u64, Result<(u64, usize), Fault>)> {
    let each: Vec<galeed_chain::endpoints::Each<Vec<Endpoint>>> = chains.iter().map(|c| galeed_chain::endpoints::Each::new(*c, eps.iter().filter(|e| e.chain == *c).cloned().collect(), within)).collect();
    galeed_chain::endpoints::each_chain(each, |c, mine: Vec<Endpoint>| head_block(&mine, c), |_, _| {})
        .into_iter()
        .map(|(c, got)| {
            let r = match got {
                galeed_chain::endpoints::Got::Read(h) => Ok(h),
                galeed_chain::endpoints::Got::Failed(f) => Err(f),
                galeed_chain::endpoints::Got::Late | galeed_chain::endpoints::Got::Lost => Err(late(c)),
            };
            (c, r)
        })
        .collect()
}

pub fn late(chain: u64) -> Fault {
    Fault::known(crate::fault::Known::Unreachable, crate::lang::both_of(|| format!("chainId={chain} {}", crate::lang::t(crate::lang::Key::BadgeDown))))
}

pub fn head_time(eps: &[Endpoint], chain: u64) -> Result<(u64, u64, usize), Fault> {
    speak();
    galeed_send::node::head_time(eps, chain).map_err(Fault::from)
}

pub fn serving(eps: &[Endpoint], chain: u64) -> Result<(Vec<Endpoint>, Vec<String>), Fault> {
    speak();
    galeed_send::node::serving(eps, chain).map(|(kept, left)| (kept, left.iter().map(said_of).collect())).map_err(Fault::from)
}

#[cfg(test)]
pub fn disagree_trouble(words: &str) -> SendTrouble {
    galeed_send::Trouble::text(galeed_send::Code::Disagree, words.to_string())
}

pub use galeed_send::Trouble as SendTrouble;

pub use galeed_send::fingerprint::{check as contract_check, Checked, Gate as FingerprintGate, Why as FingerprintMiss};

pub fn balance(eps: &[Endpoint], chain: u64, who: &Address) -> Result<(u128, Reading), Fault> {
    crate::trace::mark(crate::feature::Feature::H4);
    speak();
    galeed_send::node::balance(eps, chain, &who.0).map(|(n, r)| (n, reading_of(r))).map_err(Fault::from)
}

pub fn fees(eps: &[Endpoint], chain: u64) -> (galeed_chain::send::Fees, Vec<String>) {
    let r = fee_reading(eps, chain);
    (r.fees, r.left)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeeReading {
    pub base: Option<u64>,
    pub fees: galeed_chain::send::Fees,
    pub left: Vec<String>,
}

pub fn fee_reading(eps: &[Endpoint], chain: u64) -> FeeReading {
    speak();
    let r = galeed_send::node::fee_reading(eps, chain);
    FeeReading { base: r.base, fees: r.fees, left: r.left.iter().map(said_of).collect() }
}

#[cfg(test)]
mod plain_tests {
    use super::*;

    #[test]
    fn a_node_is_said_by_its_kind_without_its_code() {
        let node = |n: &str, b: rpc::Broke| Why::Node { node: n.to_string(), trouble: rpc::Trouble::Transport(b) };
        let ws = vec![
            node("https://a", rpc::Broke::Said("TLS_HANDSHAKE https://a: received fatal alert: HandshakeFailure".into())),
            node("http://b", rpc::Broke::Said("http://b: Connection refused (os error 61)".into())),
            node("https://f", rpc::Broke::Said("TLS_CONNECT https://f: Connection refused (os error 61)".into())),
            node("http://c", rpc::Broke::Late { node: "http://c".into(), deadline: std::time::Duration::from_secs(1) }),
            Why::AtChain { chain: 1, why: Box::new(node("http://d", rpc::Broke::Proof(rpc::ProofGap::NotInBlock))) },
            Why::Differs { node: "http://e".into() },
            Why::Text("eth_getLogs".into()),
        ];
        let w = crate::lang::both_of(|| plain_of(&ws).join(" · "));
        assert_eq!(w.zh, "https://a: 建立安全连接失败 · http://b: 无法连接 · https://f: 无法连接 · http://c: 未在时限内响应 · http://d: 无法证实 · http://e: 结果不一致");
        assert_eq!(w.en, "https://a: Secure connection failed · http://b: Could not connect · https://f: Could not connect · http://c: No response in time · http://d: No proof · http://e: Results differ");
        let evidence = ws.iter().map(said_of).collect::<Vec<_>>().join(" · ");
        assert!(evidence.contains("TLS_HANDSHAKE") && evidence.contains("os error 61"), "the evidence keeps them: {evidence}");
    }
}
