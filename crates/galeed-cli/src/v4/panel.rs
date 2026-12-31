use super::*;

pub(super) fn venue_recognised(r: &deployment::Recognised) -> bool {
    r.ok()
}


pub(super) fn panel_refusal(members: &[[u8; 20]], words: &[[u8; 32]], expires: u64, now: u64) -> Option<&'static str> {
    if members.is_empty() {
        Some(n::PANEL_EMPTY)
    } else if members.len() != words.len() {
        Some(n::PANEL_LENGTHS)
    } else if words.iter().any(|w| *w == [0u8; 32]) {
        Some(n::PANEL_ZERO_WORD)
    } else if expires <= now {
        Some(n::PANEL_EXPIRES)
    } else {
        None
    }
}


pub enum Target {
    Venue { contract: String, code_hash: String },
    Book { book: String },
}

pub fn quoted_target(quotes: Option<&Value>, chain: u64, address: &str, code_hash: Option<&str>) -> bool {
    quotes.is_some_and(|q| ro::quotes_venue(q, chain, address, code_hash))
}



pub const ROUTE_SEATS: usize = 32;

pub fn seats_before(members: &[[u8; 20]]) -> Vec<[u8; 20]> {
    let gone = (0..=u8::MAX).map(|b| [b; 20]).find(|a| *a != [0u8; 20] && !members.contains(a)).unwrap_or([0xff; 20]);
    vec![gone; ROUTE_SEATS]
}

pub fn router_code_hash() -> Option<[u8; 32]> {
    let text = galeed::literals::datum_text(galeed::literals::DATA_ROUTER_CODE_HASH)?;
    hexform::decode(&text).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
}

pub fn router_gate(net: &Net, eps: &Endpoints, chain: u64, router: &[u8; 20], target: &str, view: &galeed_venue::abi::RouteViewIn) -> Result<Vec<Value>, Value> {
    if *router == [0u8; 20] {
        return Ok(Vec::new());
    }
    let at = hexform::encode(router);
    let refuse = |why: &str, more: Vec<(&str, Value)>| {
        let mut m = vec![(n::K_ROUTER, cmd::s(&at)), (n::K_WHY, cmd::s(why))];
        m.extend(more);
        cmd::refused(crate::codes::Reason::Panel, m)
    };
    if !code_at(net, eps, chain, &at)? {
        return Err(refuse(n::PANEL_ROUTER_NO_CODE, vec![]));
    }
    let Some(want) = router_code_hash() else { return Err(refuse(n::PANEL_ROUTER_CODE_HASH, vec![])) };
    match cmd::code_read(codehash::verify(&net.wire, eps, chain, router, &want), None, vec![(n::K_ROUTER, cmd::s(&at))])? {
        c if c.ok() => {}
        codehash::CodeCheck::NoCode => return Err(refuse(n::PANEL_ROUTER_NO_CODE, vec![])),
        c => return Err(refuse(n::PANEL_ROUTER_CODE_HASH, vec![(n::K_CODE_HASH, c.face())])),
    }
    let rules = match read::router_rules(&net.wire, eps, chain, &at) {
        Ok(r) => match r.value {
            Ok(rules) => rules,
            Err(fault) => return Err(refuse(n::PANEL_ROUTER_TABLE, vec![(n::K_ERROR, cmd::s(fault))])),
        },
        Err(e) => return Err(cmd::read_refused(crate::codes::Reason::Read, &e, vec![(n::K_ROUTER, cmd::s(&at))])),
    };
    let (seed, case_id) = galeed_venue::seat::worst_draw(&rules, view);
    let view = &galeed_venue::abi::RouteViewIn { seed, case_id, ..view.clone() };
    let gas = read::route_gas(&net.wire, eps, chain, target).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![(n::K_CONTRACT, cmd::s(target))]))?.value;
    let call = Value::Obj(vec![("data".to_string(), cmd::s(&hexform::encode(&galeed_venue::abi::call_route(view)))), ("from".to_string(), cmd::s(target)), ("to".to_string(), cmd::s(&at))]);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    Ok(match net.estimate(eps, chain, call, &mut weakest) {
        Ok(cost) if cost <= gas => Vec::new(),
        Ok(cost) => vec![cmd::obj(vec![(n::K_GAS, Value::Int(cost)), (n::K_ROUTE_GAS, Value::Int(gas)), (n::K_WHY, cmd::s(n::PANEL_ROUTE_OVER_GAS))])],
        Err(face) => vec![cmd::obj(vec![(n::K_ERROR, face), (n::K_ROUTE_GAS, Value::Int(gas)), (n::K_WHY, cmd::s(n::PANEL_ROUTE_UNESTIMATED))])],
    })
}


pub fn expires_early(prior: &[Value], target: &str, terms_hex: &str, expires: u64, now: u64) -> Option<u64> {
    let _ = now;
    prior
        .iter()
        .filter(|r| str_at(r, n::K_KIND) == Some(n::ENGAGEMENT_ENGAGE) && str_at(r, n::K_TERMS_HASH) == Some(terms_hex) && landed_row(r))
        .filter(|r| str_at(r, n::K_VENUE).or_else(|| str_at(r, n::K_BOOK)).map(lower).as_deref() == Some(target))
        .filter_map(|r| int_at(r, n::R_EXPIRES))
        .filter(|e| expires < *e)
        .max()
}

pub fn book_expires_early(net: &Net, eps: &Endpoints, chain: u64, target: &str, root: &str, terms: &[u8; 32], expires: u64) -> Result<Option<u64>, Value> {
    let unread = |e: read::ReadError| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]);
    let count = read::panel_count(&net.wire, eps, chain, target, root, terms).map_err(unread)?.value;
    read::panels_at_ahead(&net.wire, eps, chain, target, root, terms, count);
    let mut last = 0;
    for i in 0..count {
        last = last.max(read::panel_at(&net.wire, eps, chain, target, root, terms, i).map_err(unread)?.value.expires());
    }
    Ok(Some(last).filter(|e| expires < *e))
}

pub fn row_chain(r: &Value, first: u64) -> u64 {
    int_at(r, n::K_CHAIN).filter(|c| *c != 0).unwrap_or(first)
}


pub fn landed_block(receipt: Option<&Value>) -> Value {
    receipt.and_then(|r| r.get(n::L_BLOCK_NUMBER).cloned()).unwrap_or(Value::Null)
}

pub fn row_block(r: &Value) -> Option<u64> {
    r.get(n::K_BLOCK).and_then(Value::as_str).and_then(|b| galeed_chain::chaintime::hex_quantity(&b.to_ascii_lowercase()))
}

pub fn landed_row(r: &Value) -> bool {
    r.get(n::K_BLOCK).is_some_and(|b| *b != Value::Null) || r.get(n::K_LANDED) == Some(&Value::Bool(true))
}

pub fn row_call(r: &Value) -> Option<([u8; 20], Vec<u8>)> {
    if str_at(r, n::K_KIND) != Some(n::ENGAGEMENT_ENGAGE) {
        return None;
    }
    let w20 = |s: &str| -> Option<[u8; 20]> { hexform::decode(&lower(s))?.try_into().ok() };
    let w32 = |s: &str| -> Option<[u8; 32]> { hexform::decode(&lower(s))?.try_into().ok() };
    let all = |k: &str| match r.get(k) {
        Some(Value::Arr(a)) => a.iter().map(Value::as_str).collect::<Option<Vec<&str>>>(),
        _ => None,
    };
    let target = w20(str_at(r, n::K_VENUE).or_else(|| str_at(r, n::K_BOOK))?)?;
    let members = all(n::K_MEMBERS)?.into_iter().map(w20).collect::<Option<Vec<_>>>()?;
    let amanahs = all(n::K_AMANAH_HASHES)?.into_iter().map(w32).collect::<Option<Vec<_>>>()?;
    let call = write::Account::Engage { terms: w32(str_at(r, n::K_TERMS_HASH)?)?, members, amanahs, roster: w32(str_at(r, n::K_ROSTER_HASH)?)?, expires: int_at(r, n::R_EXPIRES)?, router: w20(str_at(r, n::K_ROUTER)?)? };
    Some((target, call.data()))
}



pub const DRAW_ENDED: &str = "draw-case-ended";
pub const DRAW_OTHER_ROOT: &str = "draw-other-root";
pub const DRAW_NOT_ARMED: &str = "draw-not-armed";
pub const DRAW_ARMING_BLOCK: &str = "draw-arming-block";
pub const DRAW_PAST_DEADLINE: &str = "draw-past-deadline";
pub const DRAW_PANEL_UNKNOWN: &str = "draw-panel-unknown";
pub const DRAW_NO_FUNDS: &str = "draw-no-funds";

pub fn draw_held(s: &read::DrawStatus, root: &str, head_block: u64, head_secs: u64, interval: impl FnOnce() -> u64) -> Option<&'static str> {
    if s.ended {
        Some(DRAW_ENDED)
    } else if !s.root.eq_ignore_ascii_case(root) {
        Some(DRAW_OTHER_ROOT)
    } else if !s.pending {
        Some(DRAW_NOT_ARMED)
    } else if head_block <= s.draw_block {
        Some(DRAW_ARMING_BLOCK)
    } else if crate::v3::lands_late(s.deadline, head_secs, interval()) {
        Some(DRAW_PAST_DEADLINE)
    } else {
        None
    }
}


pub type PanelArrays = (Vec<[u8; 20]>, Vec<[u8; 32]>);

pub fn frozen_arrays(at_hand: &[PanelArrays], frozen: &[u8; 32]) -> Option<PanelArrays> {
    at_hand.iter().find(|(m, w)| galeed_venue::abi::panel_hash(m, w) == *frozen).cloned()
}


pub fn draw_gas(estimate: u64, route_gas: Option<u64>) -> Result<u64, Value> {
    match route_gas {
        Some(g) => {
            let sum = u128::from(estimate) + u128::from(g);
            u64::try_from(sum).map_err(|_| crate::net::over_cap(sum))
        }
        None => crate::net::gas_limit(estimate),
    }
}

pub fn draw_funded(have: u128, need: u128) -> bool {
    have >= need
}


pub fn record_is(rec: &read::PanelRecord, members: &[[u8; 20]], words: &[[u8; 32]], expires: u64) -> bool {
    rec.expires() == expires
        && match rec {
            read::PanelRecord::Members { members: m, word, .. } => m.as_slice() == members && words.iter().all(|w| w == word),
            read::PanelRecord::Hash { panel_hash, .. } => *panel_hash == galeed_venue::abi::panel_hash(members, words),
        }
}


pub fn newest_on_book(net: &Net, eps: &Endpoints, chain: u64, target: &str, root: &str, terms: &[u8; 32], now: u64) -> Result<Option<read::PanelRecord>, Value> {
    let unread = |e: read::ReadError| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]);
    let count = read::panel_count(&net.wire, eps, chain, target, root, terms).map_err(unread)?.value;
    let mut last = None;
    for i in (0..count).rev() {
        let rec = read::panel_at(&net.wire, eps, chain, target, root, terms, i).map_err(unread)?.value;
        if rec.expires() > now {
            return Ok(Some(rec));
        }
        last.get_or_insert(rec);
    }
    Ok(last)
}

#[allow(clippy::too_many_arguments)]
pub fn on_book(net: &Net, eps: &Endpoints, chain: u64, target: &str, root: &str, terms: &[u8; 32], members: &[[u8; 20]], words: &[[u8; 32]], expires: u64, look: u64) -> Result<Option<u64>, Value> {
    let unread = |e: read::ReadError| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]);
    let count = read::panel_count(&net.wire, eps, chain, target, root, terms).map_err(unread)?.value;
    for i in (count.saturating_sub(look)..count).rev() {
        let rec = read::panel_at(&net.wire, eps, chain, target, root, terms, i).map_err(unread)?.value;
        if record_is(&rec, members, words, expires) {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod draw_tests {
    use super::*;

    fn status(pending: bool, draw_block: u64, deadline: u64) -> read::DrawStatus {
        read::DrawStatus { phase: 1, ended: false, pending, deadline, draw_block, panel_index: 0, panel_hash: [0u8; 32], root: "0xaa".into(), router: format!("0x{}", "00".repeat(20)) }
    }

    #[test]
    fn the_draw_is_sent_from_the_next_block_while_armed_and_inside_its_deadline() {
        assert_eq!(draw_held(&status(true, 10, 1000), "0xaa", 11, 900, || 12), None, "布签后下一块即发");
        assert_eq!(draw_held(&status(true, 10, 1000), "0xaa", 10, 900, || 12), Some(DRAW_ARMING_BLOCK), "布签那一块不发");
        assert_eq!(draw_held(&status(false, 10, 1000), "0xaa", 11, 900, || 12), Some(DRAW_NOT_ARMED), "已被抽不发");
        assert_eq!(draw_held(&status(true, 10, 1000), "0xaa", 11, 995, || 12), Some(DRAW_PAST_DEADLINE), "最早落块已过期限");
        assert_eq!(draw_held(&status(true, 10, 1000), "0xaa", 11, 988, || 12), None, "落在期限那一秒仍算");
        assert_eq!(draw_held(&status(true, 10, 1000), "0xbb", 11, 900, || 12), Some(DRAW_OTHER_ROOT));
        let mut over = status(true, 10, 1000);
        over.ended = true;
        assert_eq!(draw_held(&over, "0xaa", 11, 900, || 12), Some(DRAW_ENDED));
    }

    #[test]
    fn the_arrays_sent_are_the_frozen_ones() {
        let old: PanelArrays = (vec![[1u8; 20]], vec![[9u8; 32]]);
        let new: PanelArrays = (vec![[2u8; 20]], vec![[9u8; 32]]);
        let frozen = galeed_venue::abi::panel_hash(&old.0, &old.1);
        assert_eq!(frozen_arrays(&[old.clone(), new.clone()], &frozen), Some(old));
        assert_eq!(frozen_arrays(&[new], &frozen), None);
    }

    #[test]
    fn a_router_adds_its_gas_and_a_short_balance_sends_nothing() {
        assert_eq!(draw_gas(100_000, Some(1_000_000)), Ok(1_100_000));
        assert_eq!(draw_gas(100_000, None), Ok(galeed_chain::send::limit_for(100_000)));
        let over = |r: Result<u64, Value>| r.err().and_then(|f| f.get(n::K_REASON).and_then(Value::as_str).map(str::to_string));
        assert_eq!(draw_gas(1_000_000, Some(20_000_000)), Ok(21_000_000), "no ceiling of this program's own");
        assert_eq!(over(draw_gas(1, Some(u64::MAX))).as_deref(), Some(crate::codes::Reason::GasOverCap.as_str()));
        assert_eq!(over(draw_gas(galeed_chain::send::GAS_MAX + 1, None)).as_deref(), Some(crate::codes::Reason::GasOverCap.as_str()));
        assert!(draw_funded(10, 10));
        assert!(!draw_funded(9, 10));
    }

    #[test]
    fn a_book_record_is_the_engagement_by_expiry_and_members_or_hash() {
        let (m, w) = (vec![[1u8; 20]], vec![[9u8; 32]]);
        let fam = read::PanelRecord::Members { members: m.clone(), word: [9u8; 32], expires: 50, router: [0u8; 20], recorded: 1 };
        assert!(record_is(&fam, &m, &w, 50));
        assert!(!record_is(&fam, &m, &w, 51), "到期不同");
        assert!(!record_is(&fam, &[[2u8; 20]], &w, 50), "成员不同");
        let era = read::PanelRecord::Hash { panel_hash: galeed_venue::abi::panel_hash(&m, &w), expires: 50, router: [0u8; 20], recorded: 1 };
        assert!(record_is(&era, &m, &w, 50));
        assert!(!record_is(&era, &[[2u8; 20]], &w, 50));
    }

    #[test]
    fn a_book_panel_is_keyed_by_the_standard_and_a_venue_panel_by_the_word() {
        let word = [5u8; 32];
        let code = format!("0x{}", "ab".repeat(32));
        assert_eq!(record_key(false, &code, word), Some(word));
        assert_eq!(record_key(true, &code, word), Some([0xab; 32]));
        assert_eq!(record_key(true, "", word), None);
    }

    #[test]
    fn an_accept_is_judged_at_the_earliest_landing() {
        assert!(!crate::v3::lands_late(1000, 988, 12), "恰落在最后一秒");
        assert!(crate::v3::lands_late(1000, 989, 12), "晚一秒即过窗");
        assert!(!crate::v3::lands_late(0, 5_000, 12), "零窗无钟");
        assert!(crate::v3::lands_late(1000, 999, 2), "间隔照链现读");
    }
}
