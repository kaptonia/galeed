use crate::consensus::{self, Reading};
use crate::rpc::{Endpoint, Trouble};
use crate::endpoints::{Endpoints, Nodes};
use crate::errors::ChainError;
use crate::judge::Missing;
use crate::form::{core, own};
use crate::send::{self, Confirm, Fees};
use crate::wire::W;
use galeed::json::Value;

pub const RECEIPT_METHOD: &str = "eth_getTransactionReceipt";
pub const TX_METHOD: &str = "eth_getTransactionByHash";
pub const BLOCK_METHOD: &str = "eth_getBlockByNumber";
pub const FEE_HISTORY_METHOD: &str = "eth_feeHistory";
pub const BALANCE_METHOD: &str = "eth_getBalance";
pub const NONCE_METHOD: &str = "eth_getTransactionCount";
pub const LATEST: &str = "latest";

pub const RECEIPT_WAIT: std::time::Duration = std::time::Duration::from_secs(180);

pub const RESENDS_MAX: usize = 3;

pub fn raw_hash(raw: &str) -> String {
    let d = raw.strip_prefix("0x").unwrap_or(raw);
    galeed::hexform::decode_digits(d.as_bytes()).map_or_else(String::new, |b| galeed::hexform::encode(&galeed::cryptox::keccak256(&b)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeeReading {
    pub fees: Fees,
    pub base: Option<u64>,
    pub head: Option<u64>,
}

pub fn fee_reading(nodes: &Nodes, eps: &Endpoints, chain_id: u64) -> FeeReading {
    let Ok((head, _)) = consensus::head_block(nodes, eps, chain_id) else {
        return FeeReading { fees: send::fallback(), base: None, head: None };
    };
    let block = Value::Arr(vec![consensus::block_tag(head), Value::Bool(false)]);
    let taken = |r: Reading| r.agreed_value().or(r.single_source_value()).cloned();
    let base = taken(consensus::load_bearing(nodes, eps, chain_id, BLOCK_METHOD, &block)).and_then(|b| base_fee_of(&b));
    let tip = taken(consensus::load_bearing(nodes, eps, chain_id, FEE_HISTORY_METHOD, &tip_params(head))).and_then(|h| tip_of(&h));
    FeeReading { fees: send::fees_of(base, tip), base, head: Some(head) }
}

pub fn first_answer(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: &Value) -> Result<Value, Vec<ChainError>> {
    let urls = eps.of(chain_id);
    if urls.is_empty() {
        return Err(vec![ChainError::no_endpoint(chain_id)]);
    }
    let mut errors = Vec::new();
    for u in urls {
        match nodes.call(u, method, params) {
            Ok(v) => return Ok(v),
            Err(t) => errors.push(ChainError::of(u, Missing::Trouble(t))),
        }
    }
    Err(errors)
}

pub fn balance_first(nodes: &Nodes, eps: &Endpoints, chain_id: u64, who: &str) -> Result<u128, Vec<ChainError>> {
    let params = crate::phase::pinned(chain_id, &Value::Arr(vec![Value::Str(who.to_ascii_lowercase()), Value::Str(LATEST.into())]));
    let v = first_answer(nodes, eps, chain_id, BALANCE_METHOD, &params)?;
    v.as_str().and_then(wei).ok_or_else(|| vec![ChainError::of("", Missing::Unreadable(galeed::json::canonical_text(&v)))])
}

pub fn wei(hex: &str) -> Option<u128> {
    let bare = hex.strip_prefix("0x")?;
    if bare.is_empty() || bare.len() > 32 || !bare.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(bare, 16).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Held,
    NotHeld,
    Unread,
}

pub fn tx_seen(nodes: &Nodes, eps: &Endpoints, chain_id: u64, hash: &str) -> Seen {
    let q = Value::Arr(vec![Value::Str(hash.to_ascii_lowercase())]);
    let urls = eps.of(chain_id);
    let answers = nodes.ask(urls, TX_METHOD, &q);
    if answers.iter().any(|(_, got)| got.as_ref().is_ok_and(|w| !w.is_null())) {
        return Seen::Held;
    }
    let serving: Vec<String> = nodes.channels(urls).into_iter().map(|(n, _)| n).filter(|n| nodes.left(n).is_none()).collect();
    let none = serving.iter().filter(|n| answers.iter().any(|(a, got)| a == *n && got.as_ref().is_ok_and(W::is_null))).count();
    if !serving.is_empty() && none >= serving.len().min(2) {
        Seen::NotHeld
    } else {
        Seen::Unread
    }
}

pub fn said_unknown(nodes: &Nodes, eps: &Endpoints, chain_id: u64, hash: &str) -> bool {
    tx_seen(nodes, eps, chain_id, hash) == Seen::NotHeld
}

pub fn chain_nonce(nodes: &Nodes, eps: &Endpoints, chain_id: u64, from: &str) -> Option<u64> {
    nonce_heard(nodes, eps, chain_id, from).map(|(n, _)| n)
}

fn nonce_heard(nodes: &Nodes, eps: &Endpoints, chain_id: u64, from: &str) -> Option<(u64, Vec<String>)> {
    let params = crate::phase::pinned(chain_id, &Value::Arr(vec![Value::Str(from.to_ascii_lowercase()), Value::Str(LATEST.into())]));
    let answered: Vec<(String, u64)> = nodes
        .ask(eps.of(chain_id), NONCE_METHOD, &params)
        .into_iter()
        .filter_map(|(name, got)| got.ok().and_then(|w| crate::tx::hex_qty(&w)).map(|n| (name, n)))
        .collect();
    let least = answered.iter().map(|(_, n)| *n).min()?;
    Some((least, answered.into_iter().map(|(name, _)| name).collect()))
}

pub fn confirm(nodes: &Nodes, eps: &Endpoints, chain_id: u64, hashes: &[String], wait: std::time::Duration, backoff: &[std::time::Duration], first: Option<&str>) -> (Confirm, Option<String>) {
    let mut names: Vec<String> = eps.of(chain_id).to_vec();
    if let Some(i) = first.and_then(|f| names.iter().position(|n| n == f)) {
        let took = names.remove(i);
        names.insert(0, took);
    }
    let mut channels = nodes.channels(&names);
    let places: Vec<String> = names.iter().map(|u| nodes.place(u)).collect();
    if channels.is_empty() || hashes.is_empty() {
        return (Confirm::Unreachable(format!("chainId {chain_id}")), None);
    }
    let mut refs: Vec<&mut dyn Endpoint> = channels.iter_mut().map(|(_, b)| b.as_mut() as &mut dyn Endpoint).collect();
    let rank = |c: &Confirm| match c {
        Confirm::Included { .. } => 3,
        Confirm::Split { .. } => 2,
        Confirm::NotYet => 1,
        Confirm::Unreachable(_) => 0,
    };
    let read = |h: &String| galeed::hexform::decode_digits(h.strip_prefix("0x").unwrap_or(h).as_bytes()).and_then(|b| <[u8; 32]>::try_from(b).ok()).map(|b| (h.clone(), b));
    let mut asked: Vec<(String, [u8; 32])> = hashes.iter().filter_map(read).collect();
    let turns = asked.len() > 1 && !wait.is_zero();
    if turns {
        asked.reverse();
    }
    let until = std::time::Instant::now() + wait;
    let mut best: Option<Confirm> = None;
    loop {
        for (h, bytes) in &asked {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if turns && left.is_zero() {
                break;
            }
            let c = crate::send::confirm_each(&mut refs, bytes, if turns { left.min(TURN) } else { wait }, backoff);
            if let Confirm::Included { block_number, .. } = c {
                crate::phase::landed(chain_id, block_number);
                crate::phase::note_landed(chain_id, &places, block_number);
                crate::phase::keep_landed(chain_id, &places, block_number);
                spent_on(chain_id);
                return (c, Some(h.clone()));
            }
            if best.as_ref().is_none_or(|was| rank(&c) > rank(was)) {
                best = Some(c);
            }
        }
        if !turns || std::time::Instant::now() >= until {
            return (best.unwrap_or(Confirm::NotYet), None);
        }
    }
}

const TURN: std::time::Duration = crate::send::ONE_ASK;

static SPENT: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

pub fn spent_on(chain_id: u64) {
    let mut s = SPENT.lock().unwrap_or_else(|e| e.into_inner());
    if !s.contains(&chain_id) {
        s.push(chain_id);
    }
}

pub fn spent() -> Vec<u64> {
    std::mem::take(&mut *SPENT.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn data_fee_of(nodes: &Nodes, eps: &Endpoints, chain_id: u64, tx: &send::Unsigned) -> Option<u128> {
    let taken = |r: Reading| r.agreed_value().or(r.single_source_value()).cloned().ok_or(());
    data_fee(tx, &mut |m, p| taken(consensus::load_bearing(nodes, eps, chain_id, m, p)), &|_, _| ()).ok()
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Resend { fees: Fees, base_now: u64 },
    Again { fees: Fees, base_now: u64 },
    NotAbove { base_now: u64 },
    PriceUnread,
    Spent,
    Void,
}

#[allow(clippy::too_many_arguments)]
pub fn offer(nodes: &Nodes, eps: &Endpoints, chain_id: u64, sent: Fees, hashes: &[String], nonce: u64, from: &str, to: [u8; 20], value: u128, input: &[u8]) -> Offer {
    let priced = |fees: Fees| data_fee_of(nodes, eps, chain_id, &send::Unsigned { nonce, ..fees.draft(chain_id, to, value, input) }).map(|d| fees.with_data(d));
    let spent = hashes.len() > RESENDS_MAX;
    let seen: Vec<Seen> = hashes.iter().map(|h| tx_seen(nodes, eps, chain_id, h)).collect();
    let held = seen.contains(&Seen::Held);
    if !held {
        if seen.contains(&Seen::Unread) {
            return Offer::PriceUnread;
        }
        let Some((on_chain, past)) = nonce_heard(nodes, eps, chain_id, from) else { return Offer::PriceUnread };
        let none_included = || hashes.iter().all(|h| {
            let q = Value::Arr(vec![Value::Str(h.to_ascii_lowercase())]);
            let got = nodes.ask_every(&past, RECEIPT_METHOD, &q);
            !got.is_empty() && got.iter().all(|(_, a)| a.as_ref().is_ok_and(W::is_null))
        });
        match crate::send::unheld(Some(on_chain), nonce, none_included) {
            crate::send::Unheld::Void => return Offer::Void,
            crate::send::Unheld::Wait => return Offer::PriceUnread,
            crate::send::Unheld::Unused if spent => return Offer::Spent,
            crate::send::Unheld::Unused => {}
        }
        let now = fee_reading(nodes, eps, chain_id);
        return match now.base.and_then(|base_now| priced(Fees { gas_limit: sent.gas_limit, ..now.fees }).map(|fees| (fees, base_now))) {
            Some((fees, base_now)) => Offer::Again { fees, base_now },
            None => Offer::PriceUnread,
        };
    }
    if spent {
        return Offer::Spent;
    }
    let raise_never_taken = seen.last() == Some(&Seen::NotHeld);
    let now = fee_reading(nodes, eps, chain_id);
    match now.base {
        Some(base_now) if base_now > sent.max_fee || raise_never_taken => match priced(send::replacing(sent, now.fees)) {
            Some(fees) => Offer::Resend { fees, base_now },
            None => Offer::PriceUnread,
        },
        Some(base_now) => Offer::NotAbove { base_now },
        None => Offer::PriceUnread,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Retry,
    NextEndpoint,
    Stop,
}

pub fn next_after(t: &Trouble) -> Next {
    if crate::patience::class_of(t) == crate::patience::Class::RateLimited {
        return Next::Retry;
    }
    if crate::said::refuses_the_call(t) {
        return Next::Stop;
    }
    Next::NextEndpoint
}

pub fn already_taken(t: &Trouble) -> bool {
    matches!(crate::said::refusal(t), Some(crate::said::Refusal::Pending) | Some(crate::said::Refusal::NonceUsed))
}

pub fn refused_broadcast(url: &str, t: Trouble) -> ChainError {
    ChainError::of(url, Missing::Trouble(t))
}

pub fn estimate_call(from: &[u8; 20], to: &[u8; 20], data: &[u8]) -> Value {
    own(send::estimate_call(from, to, data))
}

pub fn nonce_params(from: &[u8; 20]) -> Value {
    own(send::nonce_params(from))
}

pub fn tip_params(block: u64) -> Value {
    own(send::tip_params(block))
}

pub fn tip_of(history: &Value) -> Option<u64> {
    send::tip_of(&core(history))
}

pub fn base_fee_of(block: &Value) -> Option<u64> {
    send::base_fee_of(&core(block))
}

pub fn estimate_gas<E>(head: impl FnOnce() -> Result<u64, E>, ask: impl FnOnce(&Value) -> Result<Value, E>, call: Value, is_network: impl Fn(&E) -> bool) -> Result<u64, send::NoGas<E>> {
    send::estimate_gas(head, |p| ask(&own(p.clone())).map(|v| core(&v)), core(&call), is_network)
}

pub fn data_fee<T>(tx: &send::Unsigned, ask: &mut dyn FnMut(&str, &Value) -> Result<Value, T>, shape: &dyn Fn(&str, &Value) -> T) -> Result<u128, T> {
    send::data_fee(tx, &mut |m, p| ask(m, &own(p.clone())).map(|v| core(&v)), &|m, v| shape(m, &own(v.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{self, W};
    use std::sync::{Arc, Mutex};

    type Rule = dyn Fn(&str, &str, &Value) -> Result<W, Trouble> + Send + Sync;

    fn nodes(rule: impl Fn(&str, &str, &Value) -> Result<W, Trouble> + Send + Sync + 'static) -> Nodes {
        let rule: Arc<Rule> = Arc::new(rule);
        Nodes::new(move |name| {
            struct One(String, Arc<Rule>);
            impl Endpoint for One {
                fn call(&mut self, m: &str, p: &crate::json::Value) -> Result<W, Trouble> {
                    (self.1)(&self.0, m, &crate::form::own(p.clone()))
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.name()
                }
            }
            (format!("settle#{name}"), Ok(Box::new(One(name.to_string(), rule.clone())) as Box<dyn Endpoint + Send>))
        })
    }

    fn w(s: &str) -> W {
        wire::parse(s.as_bytes()).unwrap()
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":5,"endpoints":["a","b"]}]}"#).unwrap()
    }

    fn endpoint_late() -> Trouble {
        crate::rpc::late("http://n", std::time::Duration::from_secs(1))
    }

    #[test]
    fn the_fees_are_read_at_the_least_head_and_unread_is_the_fallback() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let n = nodes(move |ep, m, p| {
            seen.lock().unwrap().push((m.to_string(), galeed::json::canonical_text(p)));
            match m {
                "eth_blockNumber" => Ok(w(if ep == "a" { "\"0x41\"" } else { "\"0x40\"" })),
                "eth_getBlockByNumber" => Ok(w(r#"{"baseFeePerGas":"0x10","size":"0x1"}"#)),
                _ => Ok(w(r#"{"reward":[["0x2"],["0x4"]],"gasUsedRatio":[0.5,0.25]}"#)),
            }
        });
        let r = fee_reading(&n, &eps(), 5);
        assert_eq!((r.base, r.head, r.fees.max_fee, r.fees.priority, r.fees.from_chain), (Some(16), Some(0x40), 34, 2, true));
        let asked = asked.lock().unwrap();
        assert!(asked.iter().any(|(m, p)| m == "eth_getBlockByNumber" && p.contains("\"0x40\"")), "钉在最小链头:{asked:?}");
        assert!(asked.iter().any(|(m, p)| m == "eth_feeHistory" && p.contains("\"0x40\"")), "费史也钉在那一块");
        let silent = nodes(|_, m, _| if m == "eth_blockNumber" { Ok(w("\"0x40\"")) } else { Err(Trouble::Node("{\"code\":-32601,\"message\":\"no\"}".into())) });
        let r = fee_reading(&silent, &eps(), 5);
        assert_eq!((r.fees, r.base), (send::fallback(), None), "读不出底费即保底一对");
    }

    #[test]
    fn the_balance_is_the_first_answer_and_unread_is_refused() {
        let n = nodes(|ep, _, _| if ep == "a" { Err(endpoint_late()) } else { Ok(w("\"0x64\"")) });
        assert_eq!(balance_first(&n, &eps(), 5, "0xAB"), Ok(100));
        let none = nodes(|_, _, _| Err(endpoint_late()));
        assert_eq!(balance_first(&none, &eps(), 5, "0xab").unwrap_err().len(), 2);
        let odd = nodes(|_, _, _| Ok(w("12")));
        assert!(balance_first(&odd, &eps(), 5, "0xab").is_err(), "不是数量形的答读不成");
    }

    #[test]
    fn a_stuck_send_is_offered_by_what_the_chain_says_now() {
        let sent = Fees { max_fee: 10, priority: 1, gas_limit: 21_000, from_chain: true, data: 0 };
        let hashes = vec![format!("0x{}", "ab".repeat(32))];
        let chain = |holds: bool, base: &'static str, nonce: &'static str| {
            nodes(move |_, m, _| match m {
                "eth_getTransactionByHash" => Ok(w(if holds { r#"{"nonce":"0x3"}"# } else { "null" })),
                "eth_blockNumber" => Ok(w("\"0x40\"")),
                "eth_getBlockByNumber" => Ok(w(&format!(r#"{{"baseFeePerGas":"{base}"}}"#))),
                "eth_feeHistory" => Ok(w(r#"{"reward":[["0x1"]]}"#)),
                "eth_getTransactionCount" => Ok(w(&format!("\"{nonce}\""))),
                "eth_getCode" => Ok(w("\"0x\"")),
                _ => Ok(w("null")),
            })
        };
        assert!(matches!(offer(&chain(true, "0x20", "0x3"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Resend { fees, base_now: 32 } if fees.max_fee >= 11 && fees.gas_limit == 21_000));
        assert_eq!(offer(&chain(true, "0x5", "0x3"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::NotAbove { base_now: 5 });
        assert_eq!(offer(&chain(false, "0x5", "0x4"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Void, "nonce 已过");
        assert!(matches!(offer(&chain(false, "0x5", "0x3"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Again { base_now: 5, .. }), "nonce 未过:按现价重发");
        let raised = vec![hashes[0].clone(), format!("0x{}", "cd".repeat(32))];
        let holding = |held: usize| {
            let held = raised[held].clone();
            nodes(move |_, m, p| match m {
                "eth_getTransactionByHash" => Ok(w(if galeed::json::canonical_text(p).contains(&held) { r#"{"nonce":"0x3"}"# } else { "null" })),
                "eth_blockNumber" => Ok(w("\"0x40\"")),
                "eth_getBlockByNumber" => Ok(w(r#"{"baseFeePerGas":"0x5"}"#)),
                "eth_getCode" => Ok(w("\"0x\"")),
                "eth_feeHistory" => Ok(w(r#"{"reward":[["0x1"]]}"#)),
                _ => Ok(w("null")),
            })
        };
        assert!(matches!(offer(&holding(0), &eps(), 5, sent, &raised, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Resend { fees, base_now: 5 } if fees.max_fee >= 11), "victim: one whose raise was written down and reached no node, told the price is within a cap no node was given");
        assert_eq!(offer(&holding(1), &eps(), 5, sent, &raised, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::NotAbove { base_now: 5 }, "the raise is held, the one it replaced let go");
        let four = vec![hashes[0].clone(); RESENDS_MAX + 1];
        assert_eq!(offer(&chain(true, "0x20", "0x3"), &eps(), 5, sent, &four, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Spent, "第四次拒");
    }

    #[test]
    fn a_resend_on_a_chain_that_charges_for_data_carries_the_charge_read_for_it_or_no_price() {
        let sent = Fees { max_fee: 10, priority: 1, gas_limit: 21_000, from_chain: true, data: 0 };
        let hashes = vec![format!("0x{}", "ab".repeat(32))];
        let chain = |holds: bool, fee: &'static str| {
            nodes(move |_, m, p| match m {
                "eth_getTransactionByHash" => Ok(w(if holds { r#"{"nonce":"0x3"}"# } else { "null" })),
                "eth_blockNumber" => Ok(w("\"0x40\"")),
                "eth_getBlockByNumber" => Ok(w(r#"{"baseFeePerGas":"0x20"}"#)),
                "eth_feeHistory" => Ok(w(r#"{"reward":[["0x1"]]}"#)),
                "eth_getTransactionCount" => Ok(w("\"0x3\"")),
                "eth_getCode" if galeed::json::canonical_text(p).contains("420000000000000000000000000000000000000f") => Ok(w("\"0x6080\"")),
                "eth_call" => Ok(w(&format!("\"{fee}\""))),
                _ => Ok(w("null")),
            })
        };
        let word = "0x0000000000000000000000000000000000000000000000000000000000001b58";
        match offer(&chain(true, word), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]) {
            Offer::Resend { fees, .. } => assert_eq!((fees.data, fees.cap_wei()), (7_000, fees.max_fee as u128 * 21_000 + 7_000), "the resend's cap carries the charge read for it"),
            other => panic!("{other:?}"),
        }
        match offer(&chain(false, word), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]) {
            Offer::Again { fees, .. } => assert_eq!(fees.data, 7_000),
            other => panic!("{other:?}"),
        }
        assert_eq!(offer(&chain(true, "0x1b58"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "a charge that does not read is no price");
        assert_eq!(offer(&chain(false, "0x1b58"), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread);
    }

    #[test]
    fn a_receipt_of_any_shape_or_a_silent_node_keeps_a_send_from_void() {
        let h = format!("0x{}", "cd".repeat(32));
        let sent = Fees { max_fee: 10, priority: 1, gas_limit: 21_000, from_chain: true, data: 0 };
        let chain = |receipt: fn(&str) -> Result<W, Trouble>| {
            nodes(move |ep, m, _| match m {
                "eth_getTransactionByHash" => Ok(w("null")),
                "eth_getTransactionCount" => Ok(w("\"0x4\"")),
                "eth_getTransactionReceipt" => receipt(ep),
                _ => Ok(w("null")),
            })
        };
        assert_eq!(offer(&chain(|_| Ok(w("null"))), &eps(), 5, sent, std::slice::from_ref(&h), 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Void, "every node: no receipt");
        assert_eq!(offer(&chain(|ep| Ok(w(if ep == "a" { r#"{"blockNumber":"0x11"}"# } else { "null" }))), &eps(), 5, sent, std::slice::from_ref(&h), 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "a receipt it cannot finish: no void");
        assert_eq!(offer(&chain(|ep| if ep == "a" { Err(endpoint_late()) } else { Ok(w("null")) }), &eps(), 5, sent, std::slice::from_ref(&h), 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "one node silent on the receipt: no void");
    }

    #[test]
    fn what_no_node_answered_is_never_read_as_not_there() {
        let h = format!("0x{}", "ab".repeat(32));
        assert_eq!(tx_seen(&nodes(|_, _, _| Err(endpoint_late())), &eps(), 5, &h), Seen::Unread);
        assert_eq!(tx_seen(&nodes(|ep, _, _| if ep == "a" { Err(endpoint_late()) } else { Ok(w("null")) }), &eps(), 5, &h), Seen::Unread);
        assert_eq!(tx_seen(&nodes(|_, _, _| Ok(w("null"))), &eps(), 5, &h), Seen::NotHeld, "every node answered, none holds it");
        let table = |names: &str| Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":5,"endpoints":[{names}]}}]}}"#).as_bytes()).unwrap();
        let late = |silent: &'static [&'static str], holds: &'static str| nodes(move |ep, _, _| if silent.contains(&ep) { Err(endpoint_late()) } else { Ok(w(if ep == holds { r#"{"nonce":"0x3"}"# } else { "null" })) });
        let three = table(r#""a","b","c""#);
        assert_eq!(tx_seen(&late(&["a"], ""), &three, 5, &h), Seen::NotHeld, "victim: one whose transaction was dropped while one node of the table never answers: no way to send it again opens");
        assert_eq!(tx_seen(&late(&["a", "b"], ""), &three, 5, &h), Seen::Unread, "one answer of three is not enough");
        assert_eq!(tx_seen(&late(&["a"], "c"), &three, 5, &h), Seen::Held, "one that holds it settles it");
        assert_eq!(tx_seen(&late(&[], "c"), &three, 5, &h), Seen::Held, "however many do not");
        assert_eq!(tx_seen(&late(&[], ""), &table(r#""a""#), 5, &h), Seen::NotHeld, "the only node set is taken at its word");
        assert_eq!(tx_seen(&late(&["a"], ""), &table(r#""a""#), 5, &h), Seen::Unread);
        for (silent, holds) in [(&[] as &'static [&'static str], ""), (&["a"], ""), (&["a", "b"], ""), (&["a", "b", "c"], ""), (&["a"], "c")] {
            assert_eq!(said_unknown(&late(silent, holds), &three, 5, &h), tx_seen(&late(silent, holds), &three, 5, &h) == Seen::NotHeld, "one judgement: {silent:?} {holds}");
        }
        assert_eq!(tx_seen(&nodes(|ep, _, _| if ep == "a" { Err(endpoint_late()) } else { Ok(w(r#"{"nonce":"0x3"}"#)) }), &eps(), 5, &h), Seen::Held);
        let sent = Fees { max_fee: 10, priority: 1, gas_limit: 21_000, from_chain: true, data: 0 };
        let hashes = vec![h.clone()];
        let unread_by_hash = nodes(|_, m, _| match m {
            "eth_getTransactionCount" => Ok(w("\"0x4\"")),
            _ => Err(endpoint_late()),
        });
        assert_eq!(offer(&unread_by_hash, &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "nonce 已过而按哈希问不到:不判作废");
        let unread_receipts = nodes(|_, m, _| match m {
            "eth_getTransactionByHash" => Ok(w("null")),
            "eth_getTransactionCount" => Ok(w("\"0x4\"")),
            _ => Err(endpoint_late()),
        });
        assert_eq!(offer(&unread_receipts, &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "收据问不到:不判作废");
    }

    #[test]
    fn only_a_node_past_the_nonce_says_not_yet_for_a_void() {
        let sent = Fees { max_fee: 10, priority: 1, gas_limit: 21_000, from_chain: true, data: 0 };
        let hashes = vec![format!("0x{}", "ab".repeat(32))];
        let looked = |a_receipt: Result<&'static str, ()>| {
            nodes(move |ep, m, _| match (ep, m) {
                (_, "eth_getTransactionByHash") => Ok(w("null")),
                ("a", "eth_getTransactionCount") => Ok(w("\"0x4\"")),
                ("b", "eth_getTransactionCount") => Err(endpoint_late()),
                ("a", "eth_getTransactionReceipt") => a_receipt.map(w).map_err(|_| endpoint_late()),
                ("b", "eth_getTransactionReceipt") => Ok(w("null")),
                _ => Err(endpoint_late()),
            })
        };
        assert_eq!(offer(&looked(Err(())), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::PriceUnread, "持回执的一家没答、落后一家说还没有:不判作废");
        assert_eq!(offer(&looked(Ok("null")), &eps(), 5, sent, &hashes, 3, "0xab", [0x22; 20], 0, &[1, 2]), Offer::Void, "越过了号的一家说还没有:作废");
    }

    #[test]
    fn the_receipt_wait_has_four_ends() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let h = vec![format!("0x{}", "cd".repeat(32))];
        let both = nodes(|_, _, _| Ok(w(r#"{"blockNumber":"0x9","status":"0x1"}"#)));
        assert_eq!(confirm(&both, &eps(), 5, &h, std::time::Duration::ZERO, &[], None), (Confirm::Included { status: 1, block_number: 9 }, Some(h[0].clone())));
        let one = nodes(|ep, _, _| Ok(w(if ep == "a" { r#"{"blockNumber":"0x9","status":"0x1"}"# } else { "null" })));
        assert!(matches!(confirm(&one, &eps(), 5, &h, std::time::Duration::ZERO, &[], None).0, Confirm::Split { has, not_yet } if has == ["a"] && not_yet == ["b"]));
        let none = nodes(|_, _, _| Ok(w("null")));
        assert_eq!(confirm(&none, &eps(), 5, &h, std::time::Duration::ZERO, &[], None).0, Confirm::NotYet);
        let silent = nodes(|_, _, _| Err(endpoint_late()));
        assert!(matches!(confirm(&silent, &eps(), 5, &h, std::time::Duration::ZERO, &[], None).0, Confirm::Unreachable(_)));
    }

    #[test]
    fn of_several_sent_at_one_number_the_one_that_lands_ends_the_wait_whichever_it_is() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let hash = |b: &str| format!("0x{}", b.repeat(32));
        let sent = vec![hash("a1"), hash("b2"), hash("c3")];
        for landed in &sent {
            let it = landed.clone();
            let n = nodes(move |_, m, p| match m {
                RECEIPT_METHOD if galeed::json::canonical_text(p).contains(&it) => Ok(w(r#"{"blockNumber":"0x9","status":"0x1"}"#)),
                "eth_blockNumber" => Ok(w("\"0x9\"")),
                _ => Ok(w("null")),
            });
            let began = std::time::Instant::now();
            let got = confirm(&n, &eps(), 5, &sent, std::time::Duration::from_secs(60), &crate::send::RECEIPT_BACKOFF, None);
            assert_eq!(got, (Confirm::Included { status: 1, block_number: 9 }, Some(landed.clone())));
            assert!(began.elapsed() < std::time::Duration::from_secs(16), "victim: one who sent it again at a higher price, included at once, and is left waiting as long as the first one had: {:?}", began.elapsed());
        }
        let none = nodes(|_, m, _| Ok(w(if m == "eth_blockNumber" { "\"0x9\"" } else { "null" })));
        let began = std::time::Instant::now();
        assert_eq!(confirm(&none, &eps(), 5, &sent, std::time::Duration::from_secs(2), &crate::send::RECEIPT_BACKOFF, None), (Confirm::NotYet, None));
        assert!((2..9).contains(&began.elapsed().as_secs()), "the whole wait and no more: {:?}", began.elapsed());
    }

    #[test]
    fn the_receipt_is_polled_first_at_the_node_that_took_the_broadcast() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let h = vec![format!("0x{}", "cd".repeat(32))];
        let order: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let seen = order.clone();
        let both = nodes(move |ep, m, _| {
            if m == RECEIPT_METHOD {
                seen.lock().unwrap().push(ep.to_string());
            }
            Ok(w(r#"{"blockNumber":"0x9","status":"0x1"}"#))
        });
        let first_asked = |took: Option<&str>| {
            order.lock().unwrap().clear();
            let _ = confirm(&both, &eps(), 5, &h, std::time::Duration::ZERO, &[], took);
            order.lock().unwrap().first().cloned()
        };
        assert_eq!(first_asked(None).as_deref(), Some("a"), "没说谁收下:照表序");
        assert_eq!(first_asked(Some("b")).as_deref(), Some("b"), "收下广播的 b 排首");
        assert_eq!(first_asked(Some("z")).as_deref(), Some("a"), "表里没有的名:照表序");
    }
}
