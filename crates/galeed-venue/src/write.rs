use crate::abi;
use crate::read::{self, ReadError};
use crate::seat::Seat;
use galeed::hexform;
use galeed::json::Value;
use galeed_anchor::tx;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    Accept { case_id: [u8; 32], seat: u64 },
    Commit { case_id: [u8; 32], manifest: [u8; 32] },
    Rule { case_id: [u8; 32], seat: u64, entry_id: [u8; 32], rung: u64, entry: Vec<u8>, extra: Vec<u8> },
    Resign { case_id: [u8; 32], seat: u64, entry_id: [u8; 32], entry: Vec<u8> },
    Advance { case_id: [u8; 32], seat: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Account {
    SetPayout { key: [u8; 20], payout: [u8; 20] },
    Withdraw { token: [u8; 20], key: [u8; 20], payout: [u8; 20] },
    Engage { terms: [u8; 32], members: Vec<[u8; 20]>, amanahs: Vec<[u8; 32]>, roster: [u8; 32], expires: u64, router: [u8; 20] },
}

impl Write {
    pub fn name(&self) -> &'static str {
        match self {
            Write::Accept { .. } => "accept",
            Write::Commit { .. } => "commit",
            Write::Rule { .. } => "rule",
            Write::Resign { .. } => "resign",
            Write::Advance { .. } => "advance",
        }
    }
    pub fn data(&self) -> Vec<u8> {
        match self {
            Write::Accept { case_id, seat } => abi::call_words(abi::ACCEPT, &[*case_id, abi::word_u64(*seat)]),
            Write::Commit { case_id, manifest } => abi::call_words(abi::COMMIT, &[*case_id, *manifest]),
            Write::Rule { case_id, seat, entry_id, rung, entry, extra } => abi::call_rule(case_id, *seat, entry_id, *rung, entry, extra),
            Write::Resign { case_id, seat, entry_id, entry } => abi::call_resign(case_id, *seat, entry_id, entry),
            Write::Advance { case_id, seat } => abi::call_words(abi::ADVANCE, &[*case_id, abi::word_u64(*seat)]),
        }
    }
    pub fn seat_key(&self) -> ([u8; 32], u64) {
        match self {
            Write::Accept { case_id, seat } | Write::Advance { case_id, seat } => (*case_id, *seat),
            Write::Rule { case_id, seat, .. } | Write::Resign { case_id, seat, .. } => (*case_id, *seat),
            Write::Commit { case_id, .. } => (*case_id, 0),
        }
    }
}

impl Account {
    pub fn name(&self) -> &'static str {
        match self {
            Account::SetPayout { .. } => "set-payout",
            Account::Withdraw { .. } => "withdraw",
            Account::Engage { .. } => "engage",
        }
    }
    pub fn data(&self) -> Vec<u8> {
        match self {
            Account::SetPayout { key, payout } => abi::call_words(abi::SET_PAYOUT, &[abi::word(key), abi::word(payout)]),
            Account::Withdraw { token, key, payout } => abi::call_words(abi::WITHDRAW, &[abi::word(token), abi::word(key), abi::word(payout)]),
            Account::Engage { terms, members, amanahs, roster, expires, router } => abi::call_engage(terms, members, amanahs, roster, *expires, router),
        }
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    SeatedJudge,
    Anyone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    OpenOffer,
    InFlight,
    Any,
}

pub const CALLERS: [(&str, Who, When); 5] = [
    ("accept", Who::SeatedJudge, When::OpenOffer),
    ("commit", Who::Anyone, When::Any),
    ("rule", Who::SeatedJudge, When::InFlight),
    ("resign", Who::SeatedJudge, When::InFlight),
    ("advance", Who::Anyone, When::InFlight),
];

pub fn caller_of(call: &Write) -> (Who, When) {
    CALLERS.iter().find(|(n, _, _)| *n == call.name()).map(|(_, w, t)| (*w, *t)).unwrap_or((Who::SeatedJudge, When::InFlight))
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Precheck {
    Clear,
    NotTheCurrentKey { judge: String, current: String, sender: String },
    SenderHasCode,
    NotInFlight { state: u64 },
    NotAnOpenOffer { state: u64, accepted: u64 },
    ReadNotGreen { sourcing: String },
}

impl Precheck {
    pub fn clear(&self) -> bool {
        matches!(self, Precheck::Clear)
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Precheck::Clear => "clear",
            Precheck::NotTheCurrentKey { .. } => "not-the-current-key",
            Precheck::SenderHasCode => "sender-has-code",
            Precheck::NotInFlight { .. } => "not-in-flight",
            Precheck::NotAnOpenOffer { .. } => "not-an-open-offer",
            Precheck::ReadNotGreen { .. } => "read-not-green",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("precheck".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            Precheck::NotTheCurrentKey { judge, current, sender } => {
                m.push(("current".to_string(), Value::Str(current.clone())));
                m.push(("judge".to_string(), Value::Str(judge.clone())));
                m.push(("sender".to_string(), Value::Str(sender.clone())));
            }
            Precheck::NotInFlight { state } => m.push(("state".to_string(), Value::Int(*state))),
            Precheck::NotAnOpenOffer { state, accepted } => {
                m.push(("accepted".to_string(), Value::Int(*accepted)));
                m.push(("state".to_string(), Value::Int(*state)));
            }
            Precheck::ReadNotGreen { sourcing } => m.push(("sourcing".to_string(), Value::Str(sourcing.clone()))),
            _ => {}
        }
        m.push(("wouldSend".to_string(), Value::Bool(self.clear())));
        Value::Obj(m)
    }
}

pub fn precheck(call: &Write, seat: &Seat, current: &str, sender: &str, sender_code: &[u8]) -> Precheck {
    let (who, when) = caller_of(call);
    if who == Who::SeatedJudge && !current.eq_ignore_ascii_case(sender) {
        return Precheck::NotTheCurrentKey { judge: seat.judge.clone(), current: current.to_ascii_lowercase(), sender: sender.to_string() };
    }
    if !sender_code.is_empty() {
        return Precheck::SenderHasCode;
    }
    match when {
        When::OpenOffer if !(seat.state == 0 && seat.accepted == 0) => Precheck::NotAnOpenOffer { state: seat.state, accepted: seat.accepted },
        When::InFlight if !seat.in_flight() => Precheck::NotInFlight { state: seat.state },
        _ => Precheck::Clear,
    }
}

pub fn gate(sourcing: &'static str, call: &Write, seat: &Seat, current: &str, sender: &str, sender_code: &[u8]) -> Precheck {
    if sourcing != read::SOURCING_AGREED {
        return Precheck::ReadNotGreen { sourcing: sourcing.to_string() };
    }
    precheck(call, seat, current, sender, sender_code)
}


pub struct Sent {
    pub precheck: Precheck,
    pub before: Option<Seat>,
    pub after: Option<Seat>,
    pub raw: Option<Vec<u8>>,
    pub tx_hash: Option<String>,
    pub sourcing: &'static str,
}

impl Sent {
    pub fn face(&self) -> Value {
        let mut m = match self.precheck.face() {
            Value::Obj(m) => m,
            _ => vec![],
        };
        m.push(("before".to_string(), self.before.as_ref().map_or(Value::Null, Seat::face)));
        m.push(("after".to_string(), self.after.as_ref().map_or(Value::Null, Seat::face)));
        m.push(("sent".to_string(), Value::Bool(self.tx_hash.is_some())));
        m.push(("sourcing".to_string(), Value::Str(self.sourcing.to_string())));
        Value::Obj(m)
    }
}

pub fn sign_call(key: &galeed::cryptox::Privkey, plan: &tx::Plan, venue: &[u8; 20], data: Vec<u8>) -> Option<tx::Signed> {
    tx::sign_and_encode(key, plan, &tx::Call::Venue { venue: *venue, data })
}

pub fn send(
    rpc: &Nodes,
    eps: &Endpoints,
    chain_id: u64,
    contract: &str,
    key: &galeed::cryptox::Privkey,
    plan: &tx::Plan,
    call: &Write,
    current: &dyn Fn(&str) -> String,
    send_raw: &dyn Fn(&str) -> Option<String>,
) -> Result<Sent, ReadError> {
    let (case_id, seat_no) = call.seat_key();
    let before = read::seat_of(rpc, eps, chain_id, contract, &case_id, seat_no)?;
    let current = current(&before.value.judge);
    send_on(rpc, eps, chain_id, contract, key, plan, call, before, &current, send_raw)
}

#[allow(clippy::too_many_arguments)]
pub fn send_on(
    rpc: &Nodes,
    eps: &Endpoints,
    chain_id: u64,
    contract: &str,
    key: &galeed::cryptox::Privkey,
    plan: &tx::Plan,
    call: &Write,
    before: read::Sourced<Seat>,
    current: &str,
    send_raw: &dyn Fn(&str) -> Option<String>,
) -> Result<Sent, ReadError> {
    let (case_id, seat_no) = call.seat_key();
    let sender = hexform::encode(&key.address());
    let code = sender_code(rpc, eps, chain_id, &sender)?;
    let sourcing = read::weaker(before.sourcing, code.sourcing);
    let pre = gate(sourcing, call, &before.value, current, &sender, &code.value);
    if !pre.clear() {
        return Ok(Sent { precheck: pre, before: Some(before.value), after: None, raw: None, tx_hash: None, sourcing });
    }
    let Some(venue) = venue_bytes(contract) else { return Err(ReadError::Shape { what: "contract" }) };
    let Some(signed) = sign_call(key, plan, &venue, call.data()) else { return Err(ReadError::Shape { what: "key" }) };
    let tx_hash = send_raw(&signed.raw_hex());
    let after = read::seat_of(rpc, eps, chain_id, contract, &case_id, seat_no).ok();
    let sourcing = after.as_ref().map_or(sourcing, |a| read::weaker(sourcing, a.sourcing));
    Ok(Sent { precheck: pre, before: Some(before.value), after: after.map(|a| a.value), raw: Some(signed.raw), tx_hash, sourcing })
}

fn venue_bytes(contract: &str) -> Option<[u8; 20]> {
    let b = crate::deployment::code_bytes(contract)?;
    (b.len() == 20).then(|| {
        let mut a = [0u8; 20];
        a.copy_from_slice(&b);
        a
    })
}

fn sender_code(rpc: &Nodes, eps: &Endpoints, chain_id: u64, sender: &str) -> Result<read::Sourced<Vec<u8>>, ReadError> {
    let r = crate::deployment::recognise(rpc, eps, chain_id, sender, "");
    let sourcing = r.sourcing();
    let value = match r {
        crate::deployment::Recognised::NoCode { .. } => Vec::new(),
        crate::deployment::Recognised::RedLine { got, .. } => crate::deployment::code_bytes(&got).unwrap_or_else(|| vec![1]),
        crate::deployment::Recognised::Yes { .. } => vec![1],
        crate::deployment::Recognised::Unavailable { reading, who } => return Err(ReadError::Unread { what: "sender-code", reading, who }),
    };
    Ok(read::Sourced { value, sourcing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seat::Seat;


    fn seat(judge: &str, state: u64) -> Seat {
        Seat {
            judge: judge.to_string(),
            amanah_hash: String::new(),
            terms_hash: String::new(),
            quote_hash: String::new(),
            window_start: 0,
            window_end: 0,
            accepted: 0,
            state,
            rungs: 3,
            rung_min: 0,
            rung_max: 2,
            token: String::new(),
            amount: String::new(),
            standby_credited: String::new(),
            ruling_credited: String::new(),
            parties: vec![],
        }
    }

    #[test]
    fn the_precheck_refuses_three_kinds_before_any_gas_is_spent() {
        let judge = "0x1111111111111111111111111111111111111111";
        let stranger = "0x2222222222222222222222222222222222222222";
        let rule = Write::Rule { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], rung: 1, entry: vec![], extra: vec![] };
        assert!(precheck(&rule, &seat(judge, 0), judge, judge, &[]).clear());
        assert_eq!(precheck(&rule, &seat(judge, 0), judge, stranger, &[]).kind(), "not-the-current-key");
        assert_eq!(precheck(&rule, &seat(judge, 0), judge, judge, &[0x60]).kind(), "sender-has-code");
        assert_eq!(precheck(&rule, &seat(judge, 2), judge, judge, &[]).kind(), "not-in-flight");
        assert_eq!(precheck(&rule, &seat(judge, 1), judge, judge, &[]).kind(), "clear", "争议中仍在飞");
    }

    #[test]
    fn only_the_current_key_of_the_seated_judge_sends() {
        let judge = "0x1111111111111111111111111111111111111111";
        let moved = "0x3333333333333333333333333333333333333333";
        let rule = Write::Rule { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], rung: 1, entry: vec![], extra: vec![] };
        assert!(precheck(&rule, &seat(judge, 1), moved, moved, &[]).clear(), "现钥接旧席");
        let old = precheck(&rule, &seat(judge, 1), moved, judge, &[]);
        assert_eq!(old.kind(), "not-the-current-key", "落座地址已换出即拒");
        assert_eq!(old.face().get("current").and_then(Value::as_str), Some(moved), "说出现行钥");
        let advance = Write::Advance { case_id: [1u8; 32], seat: 0 };
        assert!(precheck(&advance, &seat(judge, 1), moved, judge, &[]).clear(), "推进谁都可发");
    }

    #[test]
    fn who_may_call_what_is_one_table() {
        let judge = "0x1111111111111111111111111111111111111111";
        let stranger = "0x2222222222222222222222222222222222222222";
        let advance = Write::Advance { case_id: [1u8; 32], seat: 0 };
        let commit = Write::Commit { case_id: [1u8; 32], manifest: [2u8; 32] };
        let accept = Write::Accept { case_id: [1u8; 32], seat: 0 };
        assert!(precheck(&advance, &seat(judge, 1), judge, stranger, &[]).clear(), "结案对谁都开");
        assert_eq!(precheck(&advance, &seat(judge, 2), judge, stranger, &[]).kind(), "not-in-flight");
        assert_eq!(precheck(&advance, &seat(judge, 1), judge, stranger, &[0x60]).kind(), "sender-has-code", "谁发都不带码");
        assert!(precheck(&commit, &seat(judge, 4), judge, stranger, &[]).clear(), "承诺由场所判");
        assert!(precheck(&accept, &seat(judge, 0), judge, judge, &[]).clear());
        let mut taken = seat(judge, 0);
        taken.accepted = 7;
        assert_eq!(precheck(&accept, &taken, judge, judge, &[]).kind(), "not-an-open-offer", "已受不再受");
        assert_eq!(precheck(&accept, &seat(judge, 1), judge, judge, &[]).kind(), "not-an-open-offer");
        assert_eq!(precheck(&accept, &seat(judge, 0), judge, stranger, &[]).kind(), "not-the-current-key");
        let names: Vec<&str> = CALLERS.iter().map(|(n, _, _)| *n).collect();
        assert_eq!(names, ["accept", "commit", "rule", "resign", "advance"], "五个写调用各一行");
    }

    #[test]
    fn the_five_writes_have_five_names_and_their_own_calldata() {
        let calls = [
            Write::Accept { case_id: [1u8; 32], seat: 0 },
            Write::Commit { case_id: [1u8; 32], manifest: [2u8; 32] },
            Write::Rule { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], rung: 1, entry: vec![7u8; 5], extra: vec![] },
            Write::Resign { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], entry: vec![7u8; 5] },
            Write::Advance { case_id: [1u8; 32], seat: 0 },
        ];
        let mut names: Vec<&str> = calls.iter().map(Write::name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 5);
        for c in &calls {
            let d = c.data();
            assert!(d.len() >= 4 + 32);
            assert_eq!(&d[..4], abi::selector(match c {
                Write::Accept { .. } => abi::ACCEPT,
                Write::Commit { .. } => abi::COMMIT,
                Write::Rule { .. } => abi::RULE,
                Write::Resign { .. } => abi::RESIGN,
                Write::Advance { .. } => abi::ADVANCE,
            }));
        }
    }

    #[test]
    fn the_two_entry_bearing_writes_carry_their_bytes() {
        let d = Write::Rule { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], rung: 1, entry: vec![9u8; 40], extra: vec![8u8; 2] }.data();
        assert_eq!(d.len(), 4 + 6 * 32 + (32 + 64) + (32 + 32), "两段各带自己的长度字与补零");
        assert_eq!(&d[4 + 6 * 32 + 32..4 + 6 * 32 + 32 + 40], [9u8; 40], "entry 的体原样在前一段");
        let g = Write::Resign { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], entry: vec![9u8; 40] }.data();
        assert_eq!(g.len(), 4 + 4 * 32 + (32 + 64));
        let empty = Write::Resign { case_id: [1u8; 32], seat: 0, entry_id: [3u8; 32], entry: vec![] }.data();
        assert_eq!(empty.len(), 4 + 4 * 32 + 32, "空字节串只有一个长度字");
    }

    #[test]
    fn the_panel_call_carries_both_array_lengths() {
        let d = Account::Engage { terms: [1u8; 32], members: vec![[2u8; 20], [3u8; 20]], amanahs: vec![[4u8; 32]], roster: [5u8; 32], expires: 99, router: [0u8; 20] }.data();
        assert_eq!(d.len(), 4 + 6 * 32 + (32 + 2 * 32) + (32 + 32), "两个数组各带自己的长度字");
        let w = Account::Withdraw { token: [1u8; 20], key: [2u8; 20], payout: [3u8; 20] }.data();
        assert_eq!((w.len(), &w[..4]), (4 + 3 * 32, abi::selector(abi::WITHDRAW).as_slice()));
        assert_eq!(&w[4 + 32 + 12..4 + 64], &[2u8; 20], "key 在第二字");
        assert_eq!(Account::SetPayout { key: [2u8; 20], payout: [3u8; 20] }.data().len(), 4 + 2 * 32);
    }
}
