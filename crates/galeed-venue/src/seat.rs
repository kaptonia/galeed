use galeed::hexform;
use galeed::json::{self, Value};

pub const STATES: [&str; 6] = ["seated", "disputed", "ruled", "resigned", "lapsed", "closed"];
pub const IN_FLIGHT_STATES: [&str; 2] = [STATES[0], STATES[1]];

pub fn in_flight_state(state: u64) -> bool {
    state == 0 || state == 1
}


pub fn is_final(state_name: &str) -> bool {
    match STATES.iter().position(|n| *n == state_name) {
        Some(i) => !in_flight_state(i as u64),
        None => true,
    }
}

pub fn past_window(window_end: u64, chain_now: u64) -> bool {
    window_end != 0 && chain_now > window_end
}


pub mod field {
    pub const ACCEPTED: &str = "accepted";
    pub const AMANAH_HASH: &str = "amanahHash";
    pub const AMOUNT: &str = "amount";
    pub const STANDBY_CREDITED: &str = "standbyCredited";
    pub const RULING_CREDITED: &str = "rulingCredited";
    pub const IN_FLIGHT: &str = "inFlight";
    pub const JUDGE: &str = "judge";
    pub const PARTIES: &str = "parties";
    pub const QUOTE_HASH: &str = "quoteHash";
    pub const RUNG_MAX: &str = "rungMax";
    pub const RUNG_MIN: &str = "rungMin";
    pub const RUNGS: &str = "rungs";
    pub const STATE: &str = "state";
    pub const STATE_NAME: &str = "stateName";
    pub const TERMS_HASH: &str = "termsHash";
    pub const TOKEN: &str = "token";
    pub const WINDOW_END: &str = "windowEnd";
    pub const WINDOW_START: &str = "windowStart";
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    pub judge: String,
    pub amanah_hash: String,
    pub terms_hash: String,
    pub quote_hash: String,
    pub window_start: u64,
    pub window_end: u64,
    pub accepted: u64,
    pub state: u64,
    pub rungs: u64,
    pub rung_min: u64,
    pub rung_max: u64,
    pub token: String,
    pub amount: String,
    pub standby_credited: String,
    pub ruling_credited: String,
    pub parties: Vec<String>,
}

impl Seat {
    pub fn state_name(&self) -> Option<&'static str> {
        usize::try_from(self.state).ok().and_then(|i| STATES.get(i)).copied()
    }
    pub fn in_flight(&self) -> bool {
        in_flight_state(self.state)
    }
    pub fn face(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        Value::Obj(vec![
            (field::ACCEPTED.to_string(), Value::Int(self.accepted)),
            (field::AMANAH_HASH.to_string(), s(&self.amanah_hash)),
            (field::AMOUNT.to_string(), s(&self.amount)),
            (field::IN_FLIGHT.to_string(), Value::Bool(self.in_flight())),
            (field::JUDGE.to_string(), s(&self.judge)),
            (field::PARTIES.to_string(), Value::Arr(self.parties.iter().map(|p| s(p)).collect())),
            (field::QUOTE_HASH.to_string(), s(&self.quote_hash)),
            (field::RUNG_MAX.to_string(), Value::Int(self.rung_max)),
            (field::RUNG_MIN.to_string(), Value::Int(self.rung_min)),
            (field::RULING_CREDITED.to_string(), s(&self.ruling_credited)),
            (field::RUNGS.to_string(), Value::Int(self.rungs)),
            (field::STANDBY_CREDITED.to_string(), s(&self.standby_credited)),
            (field::STATE.to_string(), Value::Int(self.state)),
            (field::STATE_NAME.to_string(), self.state_name().map_or(Value::Null, s)),
            (field::TERMS_HASH.to_string(), s(&self.terms_hash)),
            (field::TOKEN.to_string(), s(&self.token)),
            (field::WINDOW_END.to_string(), Value::Int(self.window_end)),
            (field::WINDOW_START.to_string(), Value::Int(self.window_start)),
        ])
    }
}

fn word_at(b: &[u8], i: usize) -> Option<[u8; 32]> {
    let start = i.checked_mul(32)?;
    let s = b.get(start..start.checked_add(32)?)?;
    let mut w = [0u8; 32];
    w.copy_from_slice(s);
    Some(w)
}

fn words_in(b: &[u8]) -> usize {
    b.len() / 32
}

fn num(w: &[u8; 32]) -> Option<u64> {
    (w[..24].iter().all(|x| *x == 0))
        .then(|| w[24..].iter().fold(0u64, |a, x| (a << 8) | u64::from(*x)))
        .filter(|n| *n <= json::INT_MAX)
}

fn addr(w: &[u8; 32]) -> Option<String> {
    (w[..12].iter().all(|x| *x == 0)).then(|| hexform::encode(&w[12..]))
}

pub const FIELDS_READ: usize = 16;


pub fn decode(ret: &[u8]) -> Option<Seat> {
    galeed::marks::mark(galeed::marks::Feature::A4);
    let head = num(&word_at(ret, 0)?)? as usize;
    if head % 32 != 0 {
        return None;
    }
    let base = head / 32;
    let at = |i: usize| word_at(ret, base + i);
    let parties_at = num(&at(FIELDS_READ - 1)?)? as usize;
    if parties_at % 32 != 0 {
        return None;
    }
    let pbase = base + parties_at / 32;
    let count = num(&word_at(ret, pbase)?)? as usize;
    if count > words_in(ret).saturating_sub(pbase.saturating_add(1)) {
        return None;
    }
    let mut parties = Vec::with_capacity(count);
    for i in 0..count {
        parties.push(addr(&word_at(ret, pbase + 1 + i)?)?);
    }
    Some(Seat {
        judge: addr(&at(0)?)?,
        amanah_hash: hexform::encode(&at(1)?),
        terms_hash: hexform::encode(&at(2)?),
        quote_hash: hexform::encode(&at(3)?),
        window_start: num(&at(4)?)?,
        window_end: num(&at(5)?)?,
        accepted: num(&at(6)?)?,
        state: num(&at(7)?)?,
        rungs: num(&at(8)?)?,
        rung_min: num(&at(9)?)?,
        rung_max: num(&at(10)?)?,
        token: addr(&at(11)?)?,
        amount: hexform::encode(&at(12)?),
        standby_credited: hexform::encode(&at(13)?),
        ruling_credited: hexform::encode(&at(14)?),
        parties,
    })
}


pub fn party_roles(s: &str) -> Option<Vec<String>> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    let words: Vec<&str> = s.split(',').collect();
    let word_ok = |w: &str| w.as_bytes().first().is_some_and(u8::is_ascii_lowercase) && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let mut seen: Vec<&str> = Vec::new();
    for w in &words {
        if !word_ok(w) || seen.contains(w) {
            return None;
        }
        seen.push(w);
    }
    Some(words.into_iter().map(str::to_string).collect())
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub state: u64,
    pub shares: Vec<String>,
    pub ruling_fee_from: Vec<String>,
    pub standby_fee: String,
    pub ruling_fee: String,
}

pub mod outcome_field {
    pub const STATE: &str = "state";
    pub const STATE_NAME: &str = "stateName";
    pub const SHARES: &str = "shares";
    pub const RULING_FEE_FROM: &str = "rulingFeeFrom";
    pub const STANDBY_FEE: &str = "standbyFee";
    pub const RULING_FEE: &str = "rulingFee";
}

impl Outcome {
    pub fn state_name(&self) -> Option<&'static str> {
        usize::try_from(self.state).ok().and_then(|i| STATES.get(i)).copied()
    }
    pub fn face(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        let arr = |v: &[String]| Value::Arr(v.iter().map(|x| s(x)).collect());
        Value::Obj(vec![
            (outcome_field::RULING_FEE.to_string(), s(&self.ruling_fee)),
            (outcome_field::RULING_FEE_FROM.to_string(), arr(&self.ruling_fee_from)),
            (outcome_field::SHARES.to_string(), arr(&self.shares)),
            (outcome_field::STANDBY_FEE.to_string(), s(&self.standby_fee)),
            (outcome_field::STATE.to_string(), Value::Int(self.state)),
            (outcome_field::STATE_NAME.to_string(), self.state_name().map_or(Value::Null, s)),
        ])
    }
}

fn amounts_at(ret: &[u8], base: usize, offset_word: &[u8; 32]) -> Option<Vec<String>> {
    let off = num(offset_word)? as usize;
    if off % 32 != 0 {
        return None;
    }
    let at = base.checked_add(off / 32)?;
    let count = num(&word_at(ret, at)?)? as usize;
    if count > words_in(ret).saturating_sub(at.saturating_add(1)) {
        return None;
    }
    (0..count).map(|i| word_at(ret, at + 1 + i).map(|w| hexform::encode(&w))).collect()
}

pub fn decode_outcome(ret: &[u8], roles: usize) -> Option<Outcome> {
    let head = num(&word_at(ret, 0)?)? as usize;
    if head % 32 != 0 {
        return None;
    }
    let base = head / 32;
    let at = |i: usize| word_at(ret, base + i);
    let shares = amounts_at(ret, base, &at(1)?)?;
    let ruling_fee_from = amounts_at(ret, base, &at(2)?)?;
    if shares.len() != roles || ruling_fee_from.len() != roles {
        return None;
    }
    Some(Outcome { state: num(&at(0)?)?, shares, ruling_fee_from, standby_fee: hexform::encode(&at(3)?), ruling_fee: hexform::encode(&at(4)?) })
}

pub fn router_table(ret: &[u8]) -> Result<usize, &'static str> {
    router_rules_of(ret).map(|r| r.len())
}

pub fn router_rules_of(ret: &[u8]) -> Result<Vec<RouterRule>, &'static str> {
    const LARGEST: usize = 24_544;
    const WEIGHTED: u64 = 1;
    const ROTATION: u64 = 2;
    if ret.len() > LARGEST {
        return Err("table-too-large");
    }
    let shape = "table-shape";
    let head = num(&word_at(ret, 0).ok_or(shape)?).ok_or(shape)? as usize;
    if head % 32 != 0 {
        return Err(shape);
    }
    let base = head / 32;
    let count = num(&word_at(ret, base).ok_or(shape)?).ok_or(shape)? as usize;
    if count == 0 {
        return Err("empty-table");
    }
    if count > words_in(ret) {
        return Err(shape);
    }
    let items = base + 1;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = num(&word_at(ret, items + i).ok_or(shape)?).ok_or(shape)? as usize;
        if off % 32 != 0 {
            return Err(shape);
        }
        let r = items.checked_add(off / 32).ok_or(shape)?;
        let w = |k: usize| word_at(ret, r + k).ok_or(shape);
        let range = |a: [u8; 32], b: [u8; 32]| a <= b;
        if !range(w(1)?, w(2)?) || !range(w(4)?, w(5)?) || !range(w(6)?, w(7)?) {
            return Err("bad-range");
        }
        let mode = num(&w(8)?).ok_or("bad-mode")?;
        if mode > ROTATION {
            return Err("bad-mode");
        }
        let list = |k: usize| -> Result<Vec<[u8; 32]>, &'static str> {
            let off = num(&w(k)?).ok_or(shape)? as usize;
            if off % 32 != 0 {
                return Err(shape);
            }
            let at = r.checked_add(off / 32).ok_or(shape)?;
            let n = num(&word_at(ret, at).ok_or(shape)?).ok_or(shape)? as usize;
            if n > words_in(ret).saturating_sub(at.saturating_add(1)) {
                return Err(shape);
            }
            (0..n).map(|j| word_at(ret, at + 1 + j).ok_or(shape)).collect()
        };
        let (pool, weights) = (list(9)?, list(10)?);
        if mode == WEIGHTED {
            if pool.is_empty() || weights.len() != pool.len() || weights.iter().any(|x| x.iter().all(|b| *b == 0)) {
                return Err("bad-weights");
            }
        } else if !weights.is_empty() {
            return Err("bad-weights");
        }
        for (k, a) in pool.iter().enumerate() {
            if addr(a).is_none() || a.iter().all(|b| *b == 0) || pool[..k].contains(a) {
                return Err("bad-pool");
            }
        }
        let low = |x: [u8; 32]| x[24..].iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
        let pool20 = pool.iter().map(|a| a[12..].try_into().unwrap_or([0u8; 20])).collect();
        out.push(RouterRule {
            token: w(0)?[12..].try_into().unwrap_or([0u8; 20]),
            amount: (w(1)?, w(2)?),
            terms: w(3)?,
            rungs: (w(4)?, w(5)?),
            seats: (w(6)?, w(7)?),
            mode,
            pool: pool20,
            weights: weights.into_iter().map(low).collect(),
        });
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouterRule {
    pub token: [u8; 20],
    pub amount: ([u8; 32], [u8; 32]),
    pub terms: [u8; 32],
    pub rungs: ([u8; 32], [u8; 32]),
    pub seats: ([u8; 32], [u8; 32]),
    pub mode: u64,
    pub pool: Vec<[u8; 20]>,
    pub weights: Vec<u64>,
}

const DRAW_TRIES: u64 = 1 << 16;

pub fn worst_draw(rules: &[RouterRule], view: &crate::abi::RouteViewIn) -> ([u8; 32], [u8; 32]) {
    const ROTATION: u64 = 2;
    const WEIGHTED: u64 = 1;
    let zero = [0u8; 32];
    let in_range = |r: &([u8; 32], [u8; 32]), x: [u8; 32]| r.0 <= x && x <= r.1;
    let word = |n: u64| crate::abi::word_u64(n);
    for r in rules {
        let holds = r.token == [0u8; 20] && in_range(&r.amount, zero) && (r.terms == zero || r.terms == view.terms) && in_range(&r.rungs, zero) && in_range(&r.seats, zero);
        if !holds {
            continue;
        }
        let panel = r.pool.is_empty();
        let list: &[[u8; 20]] = if panel { &view.members } else { &r.pool };
        let place = |a: &[u8; 20], k: usize| if panel { Some(k) } else { view.members.iter().position(|m| m == a) };
        let eligible: Vec<(usize, usize, u64)> = list.iter().enumerate().filter_map(|(k, a)| place(a, k).map(|p| (k, p, if r.mode == WEIGHTED { r.weights.get(k).copied().unwrap_or(0) } else { 1 }))).collect();
        let Some(&(_, _, last_w)) = eligible.last() else { continue };
        let n = list.len() as u64;
        if r.mode == ROTATION {
            let cost = |start: u64| -> (u64, usize) {
                (0..n).find_map(|k| eligible.iter().find(|e| e.0 as u64 == (start + k) % n).map(|e| (k, e.1))).unwrap_or((0, 0))
            };
            let mut best = (zero, (0u64, 0usize));
            for c in 0..DRAW_TRIES.min(n.saturating_mul(64).max(1)) {
                let case = word(c);
                let start = mod_word(&galeed::cryptox::keccak256(&case), u128::from(n)) as u64;
                let got = cost(start);
                if got > best.1 {
                    best = (case, got);
                }
            }
            return (zero, best.0);
        }
        let total: u128 = eligible.iter().map(|e| u128::from(e.2)).sum();
        let floor = total - u128::from(last_w);
        for s in 0..DRAW_TRIES {
            let seed = word(s);
            let mut pre = Vec::with_capacity(96);
            pre.extend_from_slice(&seed);
            pre.extend_from_slice(&zero);
            pre.extend_from_slice(&zero);
            if mod_word(&galeed::cryptox::keccak256(&pre), total) >= floor {
                return (seed, zero);
            }
        }
        return (zero, zero);
    }
    (zero, zero)
}

fn mod_word(w: &[u8; 32], m: u128) -> u128 {
    w.iter().fold(0u128, |r, b| (r * 256 + u128::from(*b)) % m)
}

pub fn decode_string(ret: &[u8]) -> Option<String> {
    let at = num(&word_at(ret, 0)?)? as usize;
    if at % 32 != 0 {
        return None;
    }
    let base = at / 32;
    let len = num(&word_at(ret, base)?)? as usize;
    let start = base.checked_add(1)?.checked_mul(32)?;
    let body = ret.get(start..start.checked_add(len)?)?;
    String::from_utf8(body.to_vec()).ok()
}

pub fn decode_account(ret: &[u8]) -> Option<(String, String)> {
    Some((addr(&word_at(ret, 0)?)?, hexform::encode(&word_at(ret, 1)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi;

    fn table(rules: &[(u64, Vec<u8>, Vec<u64>, u64, u64)]) -> Vec<u8> {
        let w = |n: u64| abi::word_u64(n);
        let mut tuples: Vec<Vec<u8>> = Vec::new();
        for (mode, pool, weights, lo, hi) in rules {
            let mut t = Vec::new();
            for x in [w(0), w(*lo), w(*hi), [0u8; 32], w(0), w(9), w(0), w(9), w(*mode)] {
                t.extend_from_slice(&x);
            }
            let pool_off = 11 * 32;
            let weights_off = pool_off + 32 + pool.len() * 32;
            t.extend_from_slice(&w(pool_off as u64));
            t.extend_from_slice(&w(weights_off as u64));
            t.extend_from_slice(&w(pool.len() as u64));
            for a in pool {
                t.extend_from_slice(&abi::word(&[*a; 20]));
            }
            t.extend_from_slice(&w(weights.len() as u64));
            for x in weights {
                t.extend_from_slice(&w(*x));
            }
            tuples.push(t);
        }
        let mut out = w(32).to_vec();
        out.extend_from_slice(&w(tuples.len() as u64));
        let mut off = tuples.len() * 32;
        for t in &tuples {
            out.extend_from_slice(&w(off as u64));
            off += t.len();
        }
        for t in &tuples {
            out.extend_from_slice(t);
        }
        out
    }

    #[test]
    fn the_draw_measured_lands_on_the_last_eligible_place() {
        let members: Vec<[u8; 20]> = (1..=5u8).map(|b| [b; 20]).collect();
        let view = abi::RouteViewIn { members: members.clone(), ..Default::default() };
        let rules = |t: &[(u64, Vec<u8>, Vec<u64>, u64, u64)]| router_rules_of(&table(t)).expect("表合");
        let at = |seed: &[u8; 32], m: u128| {
            let mut pre = seed.to_vec();
            pre.extend_from_slice(&[0u8; 64]);
            mod_word(&galeed::cryptox::keccak256(&pre), m)
        };
        let (seed, case) = worst_draw(&rules(&[(0, vec![], vec![], 0, 9)]), &view);
        assert_eq!((at(&seed, 5), case), (4, [0u8; 32]), "统一抽、池为全员:落末位");
        let (seed, _) = worst_draw(&rules(&[(1, vec![2, 9, 4], vec![1, 7, 3], 0, 9)]), &view);
        assert!(at(&seed, 4) >= 1, "加权:落在末一可选者的那一份");
        let (seed, case) = worst_draw(&rules(&[(2, vec![], vec![], 0, 9)]), &view);
        assert_eq!((seed, mod_word(&galeed::cryptox::keccak256(&case), 5)), ([0u8; 32], 4), "轮转:起点即末位");
        let (seed, _) = worst_draw(&rules(&[(2, vec![], vec![], 1, 9), (0, vec![], vec![], 0, 9)]), &view);
        assert_eq!(at(&seed, 5), 4, "首条金额不合,落到第二条统一抽");
        assert_eq!(worst_draw(&rules(&[(0, vec![], vec![], 1, 9)]), &view), ([0u8; 32], [0u8; 32]));
    }

    #[test]
    fn a_router_table_is_judged_by_the_constructors_checks() {
        assert_eq!(router_table(&table(&[(0, vec![], vec![], 0, 9)])), Ok(1), "统一抽、池为面板全员");
        assert_eq!(router_table(&table(&[(1, vec![1, 2], vec![3, 4], 0, 9), (2, vec![5], vec![], 0, 0)])), Ok(2));
        assert_eq!(router_table(&table(&[])), Err("empty-table"));
        assert_eq!(router_table(&table(&[(0, vec![], vec![], 9, 0)])), Err("bad-range"));
        assert_eq!(router_table(&table(&[(3, vec![], vec![], 0, 9)])), Err("bad-mode"));
        assert_eq!(router_table(&table(&[(1, vec![], vec![], 0, 9)])), Err("bad-weights"), "加权而池空");
        assert_eq!(router_table(&table(&[(1, vec![1], vec![0], 0, 9)])), Err("bad-weights"), "零权");
        assert_eq!(router_table(&table(&[(0, vec![1], vec![2], 0, 9)])), Err("bad-weights"), "非加权带权");
        assert_eq!(router_table(&table(&[(0, vec![0], vec![], 0, 9)])), Err("bad-pool"), "零址");
        assert_eq!(router_table(&table(&[(0, vec![1, 1], vec![], 0, 9)])), Err("bad-pool"), "重址");
        assert_eq!(router_table(&[0u8; 24_576]), Err("table-too-large"));
        assert_eq!(router_table(&[1u8; 3]), Err("table-shape"));
    }

    fn encoded() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&abi::word_u64(32));
        out.extend_from_slice(&abi::word(&[0x11u8; 20]));
        out.extend_from_slice(&[0x22u8; 32]);
        out.extend_from_slice(&[0x33u8; 32]);
        out.extend_from_slice(&[0x44u8; 32]);
        for n in [7u64, 8, 9] {
            out.extend_from_slice(&abi::word_u64(n));
        }
        out.extend_from_slice(&abi::word_u64(1));
        for n in [3u64, 0, 2] {
            out.extend_from_slice(&abi::word_u64(n));
        }
        out.extend_from_slice(&abi::word(&[0x55u8; 20]));
        out.extend_from_slice(&abi::word_u64(1_000));
        out.extend_from_slice(&abi::word_u64(30));
        out.extend_from_slice(&abi::word_u64(40));
        out.extend_from_slice(&abi::word_u64(16 * 32));
        out.extend_from_slice(&abi::word_u64(2));
        out.extend_from_slice(&abi::word(&[0x66u8; 20]));
        out.extend_from_slice(&abi::word(&[0x77u8; 20]));
        out
    }

    #[test]
    fn sixteen_fields_come_out_and_the_state_has_a_name() {
        let s = decode(&encoded()).unwrap();
        assert_eq!(s.judge, "0x1111111111111111111111111111111111111111");
        assert_eq!(s.window_start, 7);
        assert_eq!(s.window_end, 8);
        assert_eq!(s.accepted, 9);
        assert_eq!(s.state, 1);
        assert_eq!(s.state_name(), Some("disputed"));
        assert!(s.in_flight());
        assert_eq!((s.rungs, s.rung_min, s.rung_max), (3, 0, 2));
        assert_eq!(s.token, "0x5555555555555555555555555555555555555555");
        assert_eq!(s.parties, vec!["0x6666666666666666666666666666666666666666".to_string(), "0x7777777777777777777777777777777777777777".to_string()], "parties 取第十六字的偏移");
        assert!(s.standby_credited.ends_with("1e") && s.ruling_credited.ends_with("28"), "两格按金额读");
        assert_eq!(s.face().get("stateName").and_then(Value::as_str), Some("disputed"));
    }

    #[test]
    fn a_state_outside_the_closed_set_has_no_name() {
        let mut raw = encoded();
        raw[32 * 8 + 31] = 9;
        let s = decode(&raw).unwrap();
        assert_eq!(s.state, 9);
        assert_eq!(s.state_name(), None, "闭集之外不猜");
        assert!(!s.in_flight());
    }

    #[test]
    fn a_state_whose_low_byte_falls_back_into_the_set_is_not_mistaken_for_it() {
        let mut raw = encoded();
        raw[32 * 8 + 30] = 1;
        raw[32 * 8 + 31] = 0;
        let s = decode(&raw).unwrap();
        assert_eq!(s.state, 256, "原数带出来,不截");
        assert_eq!(s.state_name(), None, "闭集之外无名");
        assert!(!s.in_flight(), "不在飞");
        let face = s.face();
        assert_eq!(face.get("state"), Some(&Value::Int(256)));
        assert_eq!(face.get("stateName"), Some(&Value::Null));
    }

    #[test]
    fn a_seat_is_final_exactly_when_it_is_not_in_flight() {
        for n in 0..300u64 {
            let name = usize::try_from(n).ok().and_then(|i| STATES.get(i)).copied().unwrap_or("");
            assert_eq!(is_final(name), !in_flight_state(n), "{n}");
        }
        assert!(is_final("") && is_final("unknown") && is_final("ruled") && !is_final("disputed"));
        assert!(!past_window(100, 100), "末秒仍在窗内");
        assert!(past_window(100, 101));
        assert!(!past_window(0, u64::MAX), "零窗不计时");
    }

    #[test]
    fn a_party_count_larger_than_the_answer_is_refused_not_allocated() {
        let mut raw = encoded();
        let n = raw.len() - 32 - 2 * 32;
        for (i, b) in (0x00_ff_ff_ff_ff_ff_ff_ffu64).to_be_bytes().iter().enumerate() {
            raw[n + 24 + i] = *b;
        }
        assert_eq!(decode(&raw), None, "个数越过答话真有的字数即答不出");
    }

    #[test]
    fn a_head_offset_that_would_overflow_the_index_is_refused() {
        let mut raw = encoded();
        let huge = (usize::MAX / 32 + 2) as u64;
        raw[24..32].copy_from_slice(&huge.to_be_bytes());
        assert_eq!(decode(&raw), None, "偏移绕回即答不出");
    }

    #[test]
    fn a_string_length_past_the_answer_is_refused() {
        let mut s = Vec::new();
        s.extend_from_slice(&abi::word_u64(32));
        s.extend_from_slice(&abi::word_u64(u64::MAX));
        s.extend_from_slice(&[0u8; 32]);
        assert_eq!(decode_string(&s), None);
    }

    #[test]
    fn roles_and_an_outcome_read_by_their_forms() {
        assert_eq!(party_roles("buyer,seller"), Some(vec!["buyer".to_string(), "seller".to_string()]));
        assert_eq!(party_roles(""), Some(Vec::new()));
        for bad in ["Buyer", "buyer,,seller", "buyer,buyer", "1st", "buyer ,seller", ",buyer", "buyer,"] {
            assert_eq!(party_roles(bad), None, "{bad}");
        }
        let outcome = |n_shares: u64, n_from: u64| {
            let mut o = abi::word_u64(32).to_vec();
            o.extend_from_slice(&abi::word_u64(2));
            o.extend_from_slice(&abi::word_u64(5 * 32));
            o.extend_from_slice(&abi::word_u64((6 + n_shares) * 32));
            o.extend_from_slice(&abi::word_u64(7));
            o.extend_from_slice(&abi::word_u64(9));
            o.extend_from_slice(&abi::word_u64(n_shares));
            for i in 0..n_shares {
                o.extend_from_slice(&abi::word_u64(100 + i));
            }
            o.extend_from_slice(&abi::word_u64(n_from));
            for i in 0..n_from {
                o.extend_from_slice(&abi::word_u64(i));
            }
            o
        };
        let got = decode_outcome(&outcome(2, 2), 2).unwrap();
        assert_eq!((got.state, got.state_name(), got.shares.len(), got.ruling_fee_from.len()), (2, Some("ruled"), 2, 2));
        assert!(got.standby_fee.ends_with("07") && got.ruling_fee.ends_with("09"));
        assert_eq!(decode_outcome(&outcome(2, 1), 2), None, "数组长与角色数不等");
        assert_eq!(decode_outcome(&outcome(3, 3), 2), None);
        assert_eq!(decode_outcome(&outcome(2, 2)[..32 * 8], 2), None, "框读不全");
    }

    #[test]
    fn a_string_return_and_an_account_return_read_back() {
        let mut s = Vec::new();
        s.extend_from_slice(&abi::word_u64(32));
        s.extend_from_slice(&abi::word_u64(17));
        let mut body = b"(bool autoAccept)".to_vec();
        body.resize(32, 0);
        s.extend_from_slice(&body);
        assert_eq!(decode_string(&s).as_deref(), Some("(bool autoAccept)"));
        let mut a = Vec::new();
        a.extend_from_slice(&abi::word(&[0x88u8; 20]));
        a.extend_from_slice(&abi::word_u64(42));
        let (payout, claimable) = decode_account(&a).unwrap();
        assert_eq!(payout, "0x8888888888888888888888888888888888888888");
        assert!(claimable.ends_with("2a"));
    }
}
