use crate::chelek::{self, Chelek};
use crate::codehash::{self, CodeCheck};
use alloy_primitives::{Address, B256, U256};
use alloy_sol_types::{SolCall, SolEvent};
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::consensus::{at_head, SOURCING_AGREED};
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

pub const CALENDAR_BOUND: &str = <Chelek::calendarBoundCall as SolCall>::SIGNATURE;
pub const HOLDS: &str = <Chelek::holdsCall as SolCall>::SIGNATURE;
pub const MANAGER_OF: &str = <Chelek::managerOfCall as SolCall>::SIGNATURE;
pub const LEDGER: &str = <Chelek::ledgerCall as SolCall>::SIGNATURE;
pub const PROPOSE: &str = <Chelek::proposeCall as SolCall>::SIGNATURE;
pub const EXECUTE_PROPOSAL: &str = <Chelek::executeProposalCall as SolCall>::SIGNATURE;
pub const RESCUE: &str = <Chelek::rescueCall as SolCall>::SIGNATURE;
pub const PROPOSED: &str = <Chelek::Proposed as SolEvent>::SIGNATURE;
pub const OBJECTED: &str = <Chelek::Objected as SolEvent>::SIGNATURE;
pub const EXECUTED: &str = <Chelek::Executed as SolEvent>::SIGNATURE;
pub const DISMISSED: &str = <Chelek::Dismissed as SolEvent>::SIGNATURE;

pub const VIEWS: [&str; 4] = [CALENDAR_BOUND, HOLDS, MANAGER_OF, LEDGER];
pub const EVENTS: [&str; 4] = [PROPOSED, OBJECTED, EXECUTED, DISMISSED];
pub const WRITES: [&str; 3] = [PROPOSE, EXECUTE_PROPOSAL, RESCUE];

const CALL_METHOD: &str = "eth_call";
pub const SEND_MARGIN: u64 = 5 * 60;

pub fn proxy_code_hash() -> [u8; 32] {
    word32(chelek::PROXY_CODE_HASH).unwrap_or([0u8; 32])
}


pub fn identity(rpc: &Nodes, eps: &Endpoints, chain: u64, company: &[u8; 20]) -> CodeCheck {
    galeed::marks::mark(galeed::marks::Feature::A2);
    codehash::verify(rpc, eps, chain, company, &proxy_code_hash())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Views {
    pub calendar_bound: u64,
    pub holds: bool,
    pub manager: bool,
    pub manager_tags: Vec<String>,
    pub ledger: String,
    pub sourcing: &'static str,
}

impl Views {
    pub fn may_propose(&self) -> bool {
        self.holds || self.manager
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub what: &'static str,
    pub reading: String,
    pub who: Vec<(String, String)>,
}

fn call(rpc: &Nodes, eps: &Endpoints, chain: u64, company: &str, data: &[u8], what: &'static str) -> Result<(Vec<u8>, &'static str), Unread> {
    let call = Value::Obj(vec![("data".to_string(), Value::Str(hexform::encode(data))), ("to".to_string(), Value::Str(company.to_string()))]);
    let reading = at_head(rpc, eps, chain, CALL_METHOD, vec![call]);
    let Some(v) = reading.agreed_value() else { return Err(Unread { what, reading: reading.kind().to_string(), who: reading.who() }) };
    let sourcing = SOURCING_AGREED;
    let bytes = v.as_str().and_then(codehash::hex_bytes).ok_or(Unread { what, reading: SHAPE.to_string(), who: Vec::new() })?;
    Ok((bytes, sourcing))
}

pub const SHAPE: &str = "shape";

fn weaker(a: &'static str, b: &'static str) -> &'static str {
    galeed_chain::logs::weaker(a, b)
}

pub fn views(rpc: &Nodes, eps: &Endpoints, chain: u64, company: &str, who: &[u8; 20]) -> Result<Views, Unread> {
    let shape = |what: &'static str| Unread { what, reading: SHAPE.to_string(), who: Vec::new() };
    let (b, s1) = call(rpc, eps, chain, company, &encode(CALENDAR_BOUND, &Chelek::calendarBoundCall {}), "calendarBound")?;
    let bound = <Chelek::calendarBoundCall as SolCall>::abi_decode_returns(&b).map_err(|_| shape("calendarBound"))?;
    let bound = u64::try_from(bound).map_err(|_| shape("calendarBound"))?;
    let who_a = Address::from(*who);
    let (b, s2) = call(rpc, eps, chain, company, &encode(HOLDS, &Chelek::holdsCall { who: who_a }), "holds")?;
    let holds = <Chelek::holdsCall as SolCall>::abi_decode_returns(&b).map_err(|_| shape("holds"))?;
    let (b, s3) = call(rpc, eps, chain, company, &encode(MANAGER_OF, &Chelek::managerOfCall { who: who_a }), "managerOf")?;
    let m = <Chelek::managerOfCall as SolCall>::abi_decode_returns(&b).map_err(|_| shape("managerOf"))?;
    let (b, s4) = call(rpc, eps, chain, company, &encode(LEDGER, &Chelek::ledgerCall {}), "ledger")?;
    let ledger = <Chelek::ledgerCall as SolCall>::abi_decode_returns(&b).map_err(|_| shape("ledger"))?;
    Ok(Views {
        calendar_bound: bound,
        holds,
        manager: m.active,
        manager_tags: m.tags,
        ledger: hexform::encode(ledger.as_slice()),
        sourcing: weaker(weaker(s1, s2), weaker(s3, s4)),
    })
}

fn encode<C: SolCall>(signature: &str, c: &C) -> Vec<u8> {
    let mut out = crate::abi::selector(signature).to_vec();
    c.abi_encode_raw(&mut out);
    out
}

pub fn propose_data(calls: &[([u8; 20], Vec<u8>)], file_hash: &[u8; 32]) -> Vec<u8> {
    let calls = calls.iter().map(|(to, data)| Chelek::Call { to: Address::from(*to), value: U256::ZERO, data: data.clone().into() }).collect();
    encode(PROPOSE, &Chelek::proposeCall { window_: U256::ZERO, calls, token: Address::ZERO, share: U256::ZERO, issue: Vec::new(), fileHash: B256::from(*file_hash) })
}

pub fn execute_data(id: u64) -> Vec<u8> {
    encode(EXECUTE_PROPOSAL, &Chelek::executeProposalCall { id: U256::from(id) })
}

pub fn rescue_data(token: &[u8; 20]) -> Vec<u8> {
    encode(RESCUE, &Chelek::rescueCall { token: Address::from(*token) })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposed {
    pub id: u64,
    pub proposer: String,
    pub digest: [u8; 32],
    pub file_hash: [u8; 32],
    pub deadline: u64,
    pub expiry: u64,
    pub structural: bool,
    pub block: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Events {
    pub proposed: Vec<Proposed>,
    pub objected: Vec<u64>,
    pub executed: Vec<(u64, String)>,
    pub dismissed: Vec<(String, u64)>,
    pub sourcing: &'static str,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mine<'a> {
    pub hashes: &'a [[u8; 32]],
    pub ids: &'a [u64],
}

pub fn events(rpc: &Nodes, eps: &Endpoints, chain: u64, company: &str, from: u64, mine: &Mine) -> Result<Events, Unread> {
    let mut ev = Events { sourcing: SOURCING_AGREED, ..Events::default() };
    let word = |n: u64| {
        let mut w = [0u8; 32];
        w[24..].copy_from_slice(&n.to_be_bytes());
        Value::Str(hexform::encode(&w))
    };
    let proposed_by = if mine.ids.len() < mine.hashes.len() {
        (Value::Null, galeed_chain::logs::Subject::Named(galeed_chain::logs::Wide::OwnProposal))
    } else {
        (Value::Arr(mine.ids.iter().map(|i| word(*i)).collect()), galeed_chain::logs::Subject::At(1))
    };
    for l in read_event(rpc, eps, chain, company, PROPOSED, "Proposed", proposed_by, from, &mut ev.sourcing)? {
        let p = proposed_of(&l).ok_or(Unread { what: "Proposed", reading: SHAPE.to_string(), who: Vec::new() })?;
        if mine.hashes.contains(&p.file_hash) {
            ev.proposed.push(p);
        }
    }
    let ids = Value::Arr(ev.proposed.iter().map(|p| word(p.id)).collect());
    let mut proposers: Vec<String> = ev.proposed.iter().map(|p| p.proposer.to_ascii_lowercase()).collect();
    proposers.sort();
    proposers.dedup();
    let proposers = Value::Arr(proposers.iter().map(|a| Value::Str(format!("0x{:0>64}", a.trim_start_matches("0x")))).collect());
    let at1 = galeed_chain::logs::Subject::At(1);
    let after: Vec<Vec<(String, Value)>> = [(OBJECTED, &ids), (EXECUTED, &ids), (DISMISSED, &proposers)].iter().map(|(sig, subject)| event_filter(company, sig, subject)).collect();
    let reads: Vec<galeed_chain::logs::Ahead> = after.iter().map(|f| galeed_chain::logs::Ahead { filter: f, subject: at1, from, to: None }).collect();
    galeed_chain::logs::logs_ahead(rpc, eps, chain, &reads);
    for l in read_event(rpc, eps, chain, company, OBJECTED, "Objected", (ids.clone(), at1), from, &mut ev.sourcing)? {
        ev.objected.push(l.topic_u64(1).ok_or(Unread { what: "Objected", reading: SHAPE.to_string(), who: Vec::new() })?);
    }
    for l in read_event(rpc, eps, chain, company, EXECUTED, "Executed", (ids, at1), from, &mut ev.sourcing)? {
        ev.executed.push((l.topic_u64(1).ok_or(Unread { what: "Executed", reading: SHAPE.to_string(), who: Vec::new() })?, l.tx.clone()));
    }
    for l in read_event(rpc, eps, chain, company, DISMISSED, "Dismissed", (proposers, at1), from, &mut ev.sourcing)? {
        ev.dismissed.push((l.topic_address(1).ok_or(Unread { what: "Dismissed", reading: SHAPE.to_string(), who: Vec::new() })?, l.block));
    }
    Ok(ev)
}

fn event_filter(company: &str, sig: &str, subject: &Value) -> Vec<(String, Value)> {
    let mut topics = vec![Value::Str(hexform::encode(&crate::abi::topic0(sig)))];
    if *subject != Value::Null {
        topics.push(subject.clone());
    }
    vec![("address".to_string(), Value::Str(company.to_string())), ("topics".to_string(), Value::Arr(topics))]
}

#[allow(clippy::too_many_arguments)]
fn read_event(rpc: &Nodes, eps: &Endpoints, chain: u64, company: &str, sig: &str, what: &'static str, subject: (Value, galeed_chain::logs::Subject), from: u64, sourcing: &mut &'static str) -> Result<Vec<Log>, Unread> {
    let topic0 = hexform::encode(&crate::abi::topic0(sig));
    let filter = event_filter(company, sig, &subject.0);
    let got = galeed_chain::logs::logs(rpc, eps, chain, &filter, subject.1, from, None, &mut |_, _| {}).map_err(|e| Unread { what, reading: logs_reading(&e), who: logs_who(&e) })?;
    *sourcing = weaker(*sourcing, got.said());
    got.logs
        .iter()
        .map(|log| Log::of(log).filter(|l| l.address.eq_ignore_ascii_case(company) && l.topics.first().is_some_and(|t| t.eq_ignore_ascii_case(&topic0))).ok_or(Unread { what, reading: SHAPE.to_string(), who: Vec::new() }))
        .collect()
}

fn logs_who(e: &galeed_chain::logs::LogsError) -> Vec<(String, String)> {
    match e {
        galeed_chain::logs::LogsError::Unread { reading, .. } => reading.who(),
        _ => Vec::new(),
    }
}

fn logs_reading(e: &galeed_chain::logs::LogsError) -> String {
    use galeed_chain::logs::LogsError;
    match e {
        LogsError::Unread { reading, .. } => reading.kind().to_string(),
        LogsError::Head(h) => h.clone().reading().kind().to_string(),
        LogsError::Unnarrowed => "unnarrowed".to_string(),
        LogsError::Unnamed => "unnamed".to_string(),
        LogsError::Unwritten => "unwritten".to_string(),
        LogsError::Undeployed { .. } => galeed_chain::logs::UNDEPLOYED.to_string(),
    }
}

struct Log {
    address: String,
    topics: Vec<String>,
    data: Vec<u8>,
    block: u64,
    tx: String,
}

impl Log {
    fn of(v: &Value) -> Option<Log> {
        let topics = match v.get("topics") {
            Some(Value::Arr(a)) => a.iter().map(|t| t.as_str().map(str::to_ascii_lowercase)).collect::<Option<Vec<_>>>()?,
            _ => return None,
        };
        let block = v.get("blockNumber").and_then(Value::as_str).and_then(|q| u64::from_str_radix(q.trim_start_matches("0x"), 16).ok())?;
        Some(Log {
            address: v.get("address")?.as_str()?.to_ascii_lowercase(),
            topics,
            data: codehash::hex_bytes(v.get("data")?.as_str()?)?,
            block,
            tx: v.get("transactionHash").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase(),
        })
    }

    fn topic_word(&self, i: usize) -> Option<[u8; 32]> {
        hexform::decode_form(self.topics.get(i)?).try_into().ok()
    }

    fn topic_u64(&self, i: usize) -> Option<u64> {
        let w = self.topic_word(i)?;
        w[..24].iter().all(|b| *b == 0).then(|| u64::from_be_bytes(w[24..].try_into().unwrap_or([0u8; 8])))
    }

    fn topic_address(&self, i: usize) -> Option<String> {
        let w = self.topic_word(i)?;
        w[..12].iter().all(|b| *b == 0).then(|| hexform::encode(&w[12..]))
    }
}

fn proposed_of(l: &Log) -> Option<Proposed> {
    let topics: Vec<B256> = (0..3).map(|i| l.topic_word(i).map(B256::from)).collect::<Option<_>>()?;
    let e = <Chelek::Proposed as SolEvent>::decode_raw_log(topics, &l.data).ok()?;
    Some(Proposed {
        id: u64::try_from(e.id).ok()?,
        proposer: hexform::encode(e.proposer.as_slice()),
        digest: e.digest.0,
        file_hash: e.fileHash.0,
        deadline: u64::try_from(e.deadline).ok()?,
        expiry: u64::try_from(e.expiry).ok()?,
        structural: e.structural,
        block: l.block,
    })
}

pub const P_UNSENT: &str = "unsent";
pub const P_PENDING: &str = "pending";
pub const P_DIFFERS: &str = "differs";
pub const P_OBJECTED: &str = "objected";
pub const P_EXPIRED: &str = "expired";
pub const P_EXECUTED: &str = "executed";
pub const PROGRESS: [&str; 6] = [P_UNSENT, P_PENDING, P_DIFFERS, P_OBJECTED, P_EXPIRED, P_EXECUTED];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Unsent,
    Pending { id: u64, deadline: u64, expiry: u64, executable: bool },
    Differs { id: u64, digest: [u8; 32] },
    Objected { id: u64, dismissed: bool },
    Expired { id: u64, expiry: u64 },
    Executed { id: u64, tx: String },
}

impl Progress {
    pub fn name(&self) -> &'static str {
        match self {
            Progress::Unsent => P_UNSENT,
            Progress::Pending { .. } => P_PENDING,
            Progress::Differs { .. } => P_DIFFERS,
            Progress::Objected { .. } => P_OBJECTED,
            Progress::Expired { .. } => P_EXPIRED,
            Progress::Executed { .. } => P_EXECUTED,
        }
    }

    pub fn id(&self) -> Option<u64> {
        match self {
            Progress::Unsent => None,
            Progress::Pending { id, .. } | Progress::Differs { id, .. } | Progress::Objected { id, .. } | Progress::Expired { id, .. } | Progress::Executed { id, .. } => Some(*id),
        }
    }
}

pub fn progress(ev: &Events, file_hash: &[u8; 32], digest: &[u8; 32], now: u64) -> Progress {
    let Some(p) = ev.proposed.iter().filter(|p| p.file_hash == *file_hash).max_by_key(|p| p.id) else { return Progress::Unsent };
    if p.digest != *digest {
        return Progress::Differs { id: p.id, digest: p.digest };
    }
    if let Some((_, tx)) = ev.executed.iter().find(|(id, _)| *id == p.id) {
        return Progress::Executed { id: p.id, tx: tx.clone() };
    }
    if ev.objected.contains(&p.id) {
        return Progress::Objected { id: p.id, dismissed: false };
    }
    if ev.dismissed.iter().any(|(m, b)| m.eq_ignore_ascii_case(&p.proposer) && *b >= p.block) {
        return Progress::Objected { id: p.id, dismissed: true };
    }
    if now > p.expiry {
        return Progress::Expired { id: p.id, expiry: p.expiry };
    }
    Progress::Pending { id: p.id, deadline: p.deadline, expiry: p.expiry, executable: now > p.deadline }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub what: &'static str,
    pub expiry: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub what: &'static str,
    pub expiry: u64,
    pub latest_send: u64,
    pub by: u64,
}

pub fn latest_send(expiry: u64, bound: u64) -> u64 {
    expiry.saturating_sub(bound.saturating_mul(2)).saturating_sub(SEND_MARGIN)
}

pub fn time_check(items: &[Item], bound: u64, now: u64, event: Option<u64>) -> Vec<Short> {
    items
        .iter()
        .filter_map(|i| {
            let latest = latest_send(i.expiry, bound);
            match event {
                None => (now >= latest).then(|| Short { what: i.what, expiry: i.expiry, latest_send: latest, by: now - latest + 1 }),
                Some(e) => (i.expiry <= e).then(|| Short { what: i.what, expiry: i.expiry, latest_send: latest, by: e - i.expiry + 1 }),
            }
        })
        .collect()
}


fn word32(s: &str) -> Option<[u8; 32]> {
    hexform::decode_form(s).try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_chain::consensus::SOURCING_SINGLE;

    #[test]
    fn the_declared_members_are_the_package_signatures() {
        assert_eq!(VIEWS, ["calendarBound()", "holds(address)", "managerOf(address)", "ledger()"]);
        assert_eq!(EVENTS, ["Proposed(uint256,address,bytes32,bytes32,uint256,uint256,bool)", "Objected(uint256,address)", "Executed(uint256,address)", "Dismissed(address,address)"]);
        assert_eq!(PROPOSE, "propose(uint256,(address,uint256,bytes)[],address,uint256,(address,address,uint256,uint256)[],bytes32)");
        assert_eq!(hexform::encode(&crate::abi::selector(EXECUTE_PROPOSAL)), hexform::encode(&<Chelek::executeProposalCall as SolCall>::SELECTOR));
    }

    #[test]
    fn the_time_check_counts_two_windows_and_the_margin() {
        let items = [Item { what: "engage", expiry: 100_000 }];
        let bound = 10_000;
        assert_eq!(latest_send(100_000, bound), 100_000 - 20_000 - 300);
        assert!(time_check(&items, bound, 79_699, None).is_empty(), "早于最晚发出时刻一秒即够");
        let s = time_check(&items, bound, 79_700, None);
        assert_eq!((s.len(), s[0].by), (1, 1), "恰等于即不够,差一秒(严格大于)");
        assert_eq!(time_check(&items, bound, 79_710, None)[0].by, 11, "差填差额,不填上界");
        let after = time_check(&items, bound, 0, Some(100_000));
        assert_eq!((after.len(), after[0].by), (1, 1), "有效期恰等于事件的 expiry 即不够,差一秒");
        assert!(time_check(&items, bound, 0, Some(99_999)).is_empty());
    }

    #[test]
    fn a_proposals_progress_is_asked_by_its_id_and_its_proposer() {
        let company = "0x00000000000000000000000000000000000000c0";
        let word = |n: u64| format!("0x{n:064x}");
        let addr_word = |a: &str| format!("0x{:0>64}", a.trim_start_matches("0x"));
        let t0 = |sig: &str| hexform::encode(&crate::abi::topic0(sig));
        let (mine, other) = ([0x11u8; 32], [0x22u8; 32]);
        let proposer = "0x00000000000000000000000000000000000000aa";
        let proposed = |id: u64, fh: &[u8; 32]| {
            let data = format!("0x{}{}{}{}{}", "33".repeat(32), hexform::encode(fh).trim_start_matches("0x"), format!("{:064x}", 100u64), format!("{:064x}", 200u64), format!("{:064x}", 0u64));
            format!(r#"{{"address":"{company}","topics":["{}","{}","{}"],"data":"{data}","blockNumber":"0x6","transactionHash":"0x{}"}}"#, t0(PROPOSED), word(id), addr_word(proposer), "ab".repeat(32))
        };
        let q = |sig: &str, t1: Option<String>| {
            let topics = match t1 {
                Some(t) => format!(r#"["{}",{t}]"#, t0(sig)),
                None => format!(r#"["{}"]"#, t0(sig)),
            };
            format!(r#"[{{"address":"{company}","fromBlock":"0x5","toBlock":"0x9","topics":{topics}}}]"#)
        };
        let rows = |pairs: Vec<(String, String)>| {
            let read = |s: &str| galeed::json::read_open(s.as_bytes()).unwrap();
            let mut ex: Vec<(&str, Value, Result<Value, Value>)> = vec![("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x9".into()))), ("eth_chainId", Value::Arr(vec![]), Ok(Value::Str("0x1".into())))];
            ex.extend(pairs.iter().map(|(p, a)| ("eth_getLogs", read(p), Ok(read(a)))));
            galeed_chain::endpoints::Nodes::answering("company", &[("a", ex.clone()), ("b", ex)])
        };
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
        let rest = |ids: &str| vec![(q(OBJECTED, Some(ids.to_string())), "[]".to_string()), (q(EXECUTED, Some(ids.to_string())), "[]".to_string()), (q(DISMISSED, Some(format!(r#"["{}"]"#, addr_word(proposer)))), "[]".to_string())];
        let mut first = vec![(q(PROPOSED, None), format!("[{},{}]", proposed(7, &mine), proposed(8, &other)))];
        first.extend(rest(&format!(r#"["{}"]"#, word(7))));
        let ev = events(&rows(first), &eps, 1, company, 5, &Mine { hashes: &[mine], ids: &[] }).expect("答得出");
        assert_eq!(ev.proposed.iter().map(|p| p.id).collect::<Vec<_>>(), vec![7], "别人的提案不收");
        let mut known = vec![(q(PROPOSED, Some(format!(r#"["{}"]"#, word(7)))), format!("[{}]", proposed(7, &mine)))];
        known.extend(rest(&format!(r#"["{}"]"#, word(7))));
        let ev = events(&rows(known), &eps, 1, company, 5, &Mine { hashes: &[mine], ids: &[7] }).expect("按号问");
        assert_eq!(ev.proposed.len(), 1);
    }

    #[test]
    fn events_one_site_answers_read_as_single_source_and_events_two_sites_answer_apart_do_not_read() {
        let company = "0x00000000000000000000000000000000000000c0";
        let word = |n: u64| format!("0x{n:064x}");
        let addr_word = |a: &str| format!("0x{:0>64}", a.trim_start_matches("0x"));
        let t0 = |sig: &str| hexform::encode(&crate::abi::topic0(sig));
        let mine = [0x11u8; 32];
        let proposer = "0x00000000000000000000000000000000000000aa";
        let proposed = |id: u64| {
            let data = format!("0x{}{}{}{}{}", "33".repeat(32), hexform::encode(&mine).trim_start_matches("0x"), format!("{:064x}", 100u64), format!("{:064x}", 200u64), format!("{:064x}", 0u64));
            format!(r#"{{"address":"{company}","topics":["{}","{}","{}"],"data":"{data}","blockNumber":"0x6","transactionHash":"0x{}"}}"#, t0(PROPOSED), word(id), addr_word(proposer), "ab".repeat(32))
        };
        let q = |sig: &str, t1: Option<String>| {
            let topics = match t1 {
                Some(t) => format!(r#"["{}",{t}]"#, t0(sig)),
                None => format!(r#"["{}"]"#, t0(sig)),
            };
            format!(r#"[{{"address":"{company}","fromBlock":"0x5","toBlock":"0x9","topics":{topics}}}]"#)
        };
        let read = |s: &str| galeed::json::read_open(s.as_bytes()).unwrap();
        let ids = format!(r#"["{}"]"#, word(7));
        let asked = |first: u64| {
            vec![
                (q(PROPOSED, None), format!("[{}]", proposed(first))),
                (q(OBJECTED, Some(ids.clone())), "[]".to_string()),
                (q(EXECUTED, Some(ids.clone())), "[]".to_string()),
                (q(DISMISSED, Some(format!(r#"["{}"]"#, addr_word(proposer)))), "[]".to_string()),
            ]
        };
        let head = || -> Vec<(&str, Value, Result<Value, Value>)> { vec![("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x9".into()))), ("eth_chainId", Value::Arr(vec![]), Ok(Value::Str("0x1".into())))] };
        let answers = |pairs: Vec<(String, String)>| {
            let mut ex = head();
            ex.extend(pairs.iter().map(|(p, a)| ("eth_getLogs", read(p), Ok(read(a)))));
            ex
        };
        let refusing = || {
            let mut ex = head();
            ex.extend(asked(7).iter().map(|(p, _)| ("eth_getLogs", read(p), Err(read(r#"{"code":3,"message":"refused"}"#)))));
            ex
        };
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
        let mine_only = Mine { hashes: &[mine], ids: &[] };
        let one = galeed_chain::endpoints::Nodes::answering("company-one", &[("a", answers(asked(7))), ("b", refusing())]);
        let ev = events(&one, &eps, 1, company, 5, &mine_only).expect("one site that answers is read; victim: one whose company page read nothing while one public node refused its logs");
        assert_eq!((ev.sourcing, ev.proposed.iter().map(|p| p.id).collect::<Vec<_>>()), (SOURCING_SINGLE, vec![7]), "the events of the site that answered, marked single-source");
        let both = galeed_chain::endpoints::Nodes::answering("company-both", &[("a", answers(asked(7))), ("b", answers(asked(7)))]);
        assert_eq!(events(&both, &eps, 1, company, 5, &mine_only).expect("both answer").sourcing, SOURCING_AGREED, "two sites alike read as agreed");
        let apart = galeed_chain::endpoints::Nodes::answering("company-apart", &[("a", answers(asked(7))), ("b", answers(asked(8)))]);
        assert!(events(&apart, &eps, 1, company, 5, &mine_only).is_err(), "two sites that answer apart are not read");
    }

    #[test]
    fn the_six_states_follow_the_table() {
        let (fh, dg) = ([1u8; 32], [2u8; 32]);
        let p = Proposed { id: 3, proposer: "0xaa".into(), digest: dg, file_hash: fh, deadline: 100, expiry: 200, structural: false, block: 10 };
        let mut ev = Events::default();
        assert_eq!(progress(&ev, &fh, &dg, 50).name(), P_UNSENT);
        ev.proposed.push(p.clone());
        assert_eq!(progress(&ev, &fh, &dg, 50), Progress::Pending { id: 3, deadline: 100, expiry: 200, executable: false });
        assert_eq!(progress(&ev, &fh, &dg, 101), Progress::Pending { id: 3, deadline: 100, expiry: 200, executable: true });
        assert_eq!(progress(&ev, &fh, &[9u8; 32], 50).name(), P_DIFFERS);
        assert_eq!(progress(&ev, &fh, &dg, 201).name(), P_EXPIRED);
        ev.dismissed.push(("0xaa".into(), 11));
        assert_eq!(progress(&ev, &fh, &dg, 50), Progress::Objected { id: 3, dismissed: true });
        ev.objected.push(3);
        assert_eq!(progress(&ev, &fh, &dg, 50), Progress::Objected { id: 3, dismissed: false });
        ev.executed.push((3, "0xt".into()));
        assert_eq!(progress(&ev, &fh, &dg, 50).name(), P_EXECUTED);
    }
}
