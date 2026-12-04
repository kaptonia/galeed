use crate::cmd;
use crate::names as n;
use crate::net::Net;
use crate::v3;
use galeed::body;
use galeed::hexform;
use galeed::json::Value;

pub const B_LEFT_GUILD: &str = "leftGuild";

pub fn leave_body(note: String, pointer: &str) -> Value {
    cmd::with(crate::v1::annotation_body(note, None), B_LEFT_GUILD, cmd::s(pointer))
}


pub fn bps_of(amount: u128, bps: impl Into<u128>) -> u128 {
    let b = bps.into();
    let (q, r) = (amount / 10_000, amount % 10_000);
    q.saturating_mul(b).saturating_add(r * (b / 10_000)).saturating_add(r * (b % 10_000) / 10_000)
}

pub struct Pool {
    pub pointer: String,
    pub logs: galeed_roster::Logs,
    pub guild: String,
    pub quotes: Option<Value>,
}

impl Pool {
    pub fn of_logs(logs: galeed_roster::Logs, chain: u64, pointer: &str) -> Pool {
        let addr = galeed_roster::pointer(pointer).map(|(_, a)| a.to_ascii_lowercase()).unwrap_or_default();
        let guild = galeed_roster::resolve_identity(&logs, &addr).final_addr;
        let quotes = v3::covenant_quotes(&logs, chain, pointer);
        Pool { pointer: pointer.to_string(), logs, guild, quotes }
    }

    pub fn read(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, pointer: &str) -> Result<Pool, Value> {
        let Some((_, addr)) = galeed_roster::pointer(pointer) else {
            return Err(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::T_POINTER, cmd::s(pointer))]));
        };
        let (logs, _) = crate::v4::identity_logs(net, eps, chain, registry, 0, &[addr.to_string()])?;
        Ok(Pool::of_logs(logs, chain, pointer))
    }

    pub fn read_held(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, pointer: &str, copies: &[String]) -> Result<Pool, Value> {
        let pool = Pool::read(net, eps, chain, registry, pointer)?;
        let mut logs = pool.logs;
        let others: Vec<String> = copies.iter().filter_map(|p| galeed_roster::pointer(p)).filter(|(c, a)| *c == chain && !a.eq_ignore_ascii_case(&pool.guild)).map(|(_, a)| a.to_ascii_lowercase()).collect();
        let (more, _) = crate::v4::identity_logs(net, eps, chain, registry, 0, &others)?;
        crate::v4::merge(&mut logs, more);
        Ok(Pool::of_logs(logs, chain, pointer))
    }

    pub fn holds(&self, chains: &[u64], pointer: &str) -> bool {
        crate::v4::guild_pointer_test(chains.to_vec(), &self.logs, &self.guild)(pointer)
    }

    pub fn quote(&self, copy: &v3::Version, chain: u64, contract: &str, code_hash: Option<&str>, token: &str) -> Option<Vec<u8>> {
        let covenant = v3::Version { quotes: self.quotes.clone()?, ..copy.clone() };
        v3::quote_bytes(&covenant, chain, contract, code_hash?, Some(token))
    }
}

pub fn versions_of(entries: &[Vec<u8>]) -> Vec<v3::Version> {
    entries
        .iter()
        .filter_map(|b| galeed::envelope::accept(b).ok())
        .filter_map(|e| v3::version_of_entry(e.body_of_type(body::AMANAH)?, &hexform::encode(&e.entry_id)))
        .collect()
}

pub fn hex_amount(s: &str) -> Option<u128> {
    match s.trim().strip_prefix("0x") {
        Some(h) => u128::from_str_radix(h, 16).ok(),
        None => s.trim().parse().ok(),
    }
}

pub fn amount_word(s: &str) -> Option<[u8; 32]> {
    let t = s.trim();
    match t.strip_prefix("0x") {
        Some(h) => {
            let digits = h.trim_start_matches('0');
            if h.is_empty() || digits.len() > 64 {
                return None;
            }
            let padded = format!("{digits:0>64}").to_ascii_lowercase();
            let b = galeed::hexform::decode_digits(padded.as_bytes())?;
            let mut w = [0u8; 32];
            w.copy_from_slice(&b);
            Some(w)
        }
        None => galeed_venue::abi::encode_word("uint256", t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basis_points_are_taken_apart_never_multiplied_first() {
        assert_eq!(bps_of(u128::MAX, 100u64), 3_402_823_669_209_384_634_633_746_074_317_682_114, "案值 2^128−1、比例 100:整除值,不因先乘而饱和");
        assert_eq!(bps_of(1_000_000, 100u64), 10_000);
        assert_eq!(bps_of(9_999, 10_000u64), 9_999);
        assert_eq!(bps_of(u128::MAX, 10_001u64), u128::MAX, "结果本身越出 u128 才饱和");
        assert_eq!(bps_of(3u128, u128::MAX), 3 * (u128::MAX / 10_000) + 3 * (u128::MAX % 10_000) / 10_000, "比例本身大到先乘即溢出,分拆照样逐位同");
        for (a, b) in [(0u128, 0u64), (1, 1), (12_345, 250), (10_000_000_000_007, 9_999), (u128::MAX / 10_001, 10_000)] {
            assert_eq!(bps_of(a, b), a * u128::from(b) / 10_000, "{a} × {b}");
        }
    }

    #[test]
    fn an_amount_that_cannot_be_read_is_never_zero() {
        assert_eq!(hex_amount("0x00000000000000000000000000000000000000000000000000000000000003e8"), Some(1_000));
        assert_eq!(hex_amount("0x0000000000000000000000000000000100000000000000000000000000000000"), None, "越出 u128");
        assert_eq!(hex_amount("0xzz"), None);
        assert_eq!(hex_amount("1000"), Some(1_000));
        let word = |n: u128| {
            let mut w = [0u8; 32];
            w[16..].copy_from_slice(&n.to_be_bytes());
            w
        };
        assert_eq!(amount_word("0x00000000000000000000000000000000000000000000000000000000000003e8"), Some(word(1_000)));
        assert_eq!(amount_word("1000"), Some(word(1_000)));
        let mut two128 = [0u8; 32];
        two128[15] = 1;
        assert_eq!(amount_word("0x0000000000000000000000000000000100000000000000000000000000000000"), Some(two128), "越出 u128 照读");
        assert_eq!(amount_word("340282366920938463463374607431768211456"), Some(two128), "十进制 2^128");
        assert_eq!(amount_word(&format!("0x{}", "f".repeat(64))), Some([0xff; 32]), "2^256 − 1");
        assert_eq!(amount_word(&format!("0x1{}", "0".repeat(64))), None, "过 2^256 − 1");
        assert_eq!(amount_word("115792089237316195423570985008687907853269984665640564039457584007913129639936"), None, "十进制 2^256");
        assert_eq!(amount_word("0x"), None);
        assert_eq!(amount_word("0xzz"), None);
        assert_eq!(amount_word("不是数"), None);
        assert!(amount_word("0x0000000000000000000000000000000100000000000000000000000000000000") > amount_word(&format!("0x{}", "f".repeat(32))), "按字比即按数值比");
    }

    #[test]
    fn the_leaving_annotation_carries_the_pointer_it_left() {
        let b = leave_body("退出".into(), "galeed:guild:1:0x00000000000000000000000000000000000000aa");
        assert_eq!(b.get(B_LEFT_GUILD).and_then(Value::as_str), Some("galeed:guild:1:0x00000000000000000000000000000000000000aa"));
    }

}

pub fn pool_version<'a>(word: &str, versions: &'a [v3::Version], pool: &Pool, chains: &[u64]) -> Option<&'a v3::Version> {
    match v3::resolve(word, versions, &std::collections::BTreeSet::new()) {
        v3::Frozen::Pool(v) if pool.holds(chains, &v.track) => Some(v),
        _ => None,
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    const A: &str = "0x00000000000000000000000000000000000000a1";
    const B: &str = "0x00000000000000000000000000000000000000b2";
    const X: &str = "0x00000000000000000000000000000000000000c3";
    const CHAIN: u64 = 31337;

    fn copy(pointer: &str, quotes: Value) -> v3::Version {
        v3::Version { entry_id: format!("0x{}", "11".repeat(32)), text_sha256: format!("0x{}", "22".repeat(32)), version: Value::Int(1), track: pointer.into(), quotes, standards: Vec::new() }
    }

    fn handed_over() -> galeed_roster::Logs {
        galeed_roster::Logs {
            declarations: vec![galeed_roster::Declaration { emitter: A.into(), block_number: 3, log_index: 0, to: B.into() }],
            accessions: vec![galeed_roster::Accession { emitter: B.into(), block_number: 3, log_index: 1, holder: A.into(), root: A.into() }],
            ..galeed_roster::Logs::default()
        }
    }

    #[test]
    fn a_pool_copy_made_before_the_hand_over_is_still_reckoned() {
        let pool = Pool::of_logs(handed_over(), CHAIN, &galeed_roster::pointer_string(CHAIN, B));
        let old = copy(&galeed_roster::pointer_string(CHAIN, A), Value::Null);
        let versions = vec![old.clone()];
        assert!(pool_version(&old.text_sha256, &versions, &pool, &[CHAIN]).is_some(), "交接前的抄本照认");
        let other = vec![copy(&galeed_roster::pointer_string(CHAIN, X), Value::Null)];
        assert!(pool_version(&other[0].text_sha256, &other, &pool, &[CHAIN]).is_none(), "别会的抄本不认");
    }

    #[test]
    fn on_an_added_chain_a_copy_tracked_to_the_guilds_first_chain_is_the_guilds() {
        const FIRST: u64 = 1;
        let pool = Pool::of_logs(handed_over(), CHAIN, &galeed_roster::pointer_string(CHAIN, B));
        let joined_on_first = copy(&galeed_roster::pointer_string(FIRST, B), Value::Null);
        let versions = vec![joined_on_first.clone()];
        assert!(pool_version(&joined_on_first.text_sha256, &versions, &pool, &[CHAIN, FIRST]).is_some(), "行会链集合里的首链指针照认");
        assert!(pool_version(&joined_on_first.text_sha256, &versions, &pool, &[CHAIN]).is_none(), "行会只有这一条链时,别链的指针不认");
        let elsewhere = vec![copy(&galeed_roster::pointer_string(42, B), Value::Null)];
        assert!(pool_version(&elsewhere[0].text_sha256, &elsewhere, &pool, &[CHAIN, FIRST]).is_none(), "集合外的链不认");
    }

    #[test]
    fn a_pool_seat_is_priced_by_the_guild_s_covenant_never_the_member_s_copy() {
        let key = format!("{CHAIN}:{X}");
        let member_says = Value::Obj(vec![(key.clone(), Value::Str(format!("0x{}", "01".repeat(32))))]);
        let covenant_says = Value::Obj(vec![(key, Value::Str(format!("0x{}", "02".repeat(32))))]);
        let pool = Pool { pointer: galeed_roster::pointer_string(CHAIN, B), logs: galeed_roster::Logs::default(), guild: B.into(), quotes: Some(covenant_says) };
        let token = "0x00000000000000000000000000000000000000d4";
        assert_eq!(pool.quote(&copy(&pool.pointer, member_says.clone()), CHAIN, X, Some(&format!("0x{}", "ab".repeat(32))), token), Some(vec![2u8; 32]));
        let none = Pool { quotes: None, ..pool };
        assert_eq!(none.quote(&copy(&none.pointer, member_says), CHAIN, X, Some(&format!("0x{}", "ab".repeat(32))), token), None, "读不到判法即不取会员抄本的报价");
    }

    #[test]
    fn a_deployment_whose_code_did_not_read_has_no_quote() {
        let bare = Value::Obj(vec![(CHAIN.to_string(), Value::Str(format!("0x{}", "03".repeat(32))))]);
        let pool = Pool { pointer: galeed_roster::pointer_string(CHAIN, B), logs: galeed_roster::Logs::default(), guild: B.into(), quotes: Some(bare) };
        let token = "0x00000000000000000000000000000000000000d4";
        let v = copy(&pool.pointer, Value::Null);
        assert_eq!(pool.quote(&v, CHAIN, X, None, token), None, "码读不成即不猜");
        assert_eq!(pool.quote(&v, CHAIN, X, Some(&format!("0x{}", "ab".repeat(32))), token), Some(vec![3u8; 32]), "码读成而只有裸链键,照法序取裸键");
    }
}
