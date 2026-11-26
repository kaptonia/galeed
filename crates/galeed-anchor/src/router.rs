use alloy_primitives::{Address, FixedBytes, U256};
use alloy_sol_types::{sol, SolValue};
use galeed::json::Value;

sol! {
    struct Rule {
        address token;
        uint256 amountMin;
        uint256 amountMax;
        bytes32 termsHash;
        uint64 rungsMin;
        uint64 rungsMax;
        uint64 seatMin;
        uint64 seatMax;
        uint8 mode;
        address[] pool;
        uint64[] weights;
    }
}

const INIT_HEX: &str = include_str!("router-init.hex");

pub const SALT_WORDS: &str = "galeed/router";

pub const R_RULES_SHAPE: &str = "rules-shape";

pub const MODES: [&str; 3] = ["uniform", "weighted", "rotation"];

pub const MEMBERS: [&str; 11] = ["token", "amountMin", "amountMax", "termsHash", "rungsMin", "rungsMax", "seatMin", "seatMax", "mode", "pool", "weights"];

pub fn init_code() -> Option<Vec<u8>> {
    galeed::hexform::decode_digits(INIT_HEX.trim().as_bytes())
}

pub fn init_is(init: &[u8], want: &str) -> bool {
    galeed::hexform::encode(&galeed::cryptox::keccak256(init)).eq_ignore_ascii_case(want.trim())
}

pub fn salt(sender: &[u8; 20]) -> [u8; 32] {
    let mut b = SALT_WORDS.as_bytes().to_vec();
    b.extend_from_slice(sender);
    galeed::cryptox::keccak256(&b)
}

pub fn deploy_data(init: &[u8], sender: &[u8; 20], table: &[u8]) -> Vec<u8> {
    let mut d = salt(sender).to_vec();
    d.extend_from_slice(init);
    d.extend_from_slice(table);
    d
}

pub fn address(deployer: &[u8; 20], init: &[u8], sender: &[u8; 20], table: &[u8]) -> [u8; 20] {
    let mut code = init.to_vec();
    code.extend_from_slice(table);
    crate::deploy::create2(deployer, &salt(sender), &code)
}

pub fn catch_all() -> Vec<u8> {
    vec![open_rule(0)].abi_encode()
}

fn open_rule(mode: u8) -> Rule {
    Rule {
        token: Address::ZERO,
        amountMin: U256::ZERO,
        amountMax: U256::MAX,
        termsHash: FixedBytes::ZERO,
        rungsMin: 0,
        rungsMax: u64::MAX,
        seatMin: 0,
        seatMax: u64::MAX,
        mode,
        pool: Vec::new(),
        weights: Vec::new(),
    }
}

pub fn table_of(rules: &Value) -> Result<Vec<u8>, String> {
    let bad = |at: usize, what: &str| format!("{R_RULES_SHAPE}:rule={at}:member={what}");
    let Value::Arr(list) = rules else { return Err(format!("{R_RULES_SHAPE}:not-an-array")) };
    let mut out = Vec::with_capacity(list.len());
    for (at, r) in list.iter().enumerate() {
        let Some(members) = r.as_obj() else { return Err(bad(at, "-")) };
        if let Some((k, _)) = members.iter().find(|(k, _)| !MEMBERS.contains(&k.as_str())) {
            return Err(bad(at, k));
        }
        let get = |k: &str| r.get(k);
        let mode = match get("mode").and_then(Value::as_str).and_then(|m| MODES.iter().position(|x| *x == m)) {
            Some(m) => m as u8,
            None => return Err(bad(at, "mode")),
        };
        let mut rule = open_rule(mode);
        let word = |k: &str, v: &Value| -> Result<U256, String> {
            match v {
                Value::Int(i) => Ok(U256::from(*i)),
                Value::Str(t) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => U256::from_str_radix(t, 10).map_err(|_| bad(at, k)),
                _ => Err(bad(at, k)),
            }
        };
        let small = |k: &str, v: &Value| -> Result<u64, String> { u64::try_from(word(k, v)?).map_err(|_| bad(at, k)) };
        let addr = |k: &str, v: &Value| -> Result<Address, String> {
            let b = v.as_str().filter(|t| t.len() == 42).map(galeed::hexform::decode_form).filter(|b| b.len() == 20).ok_or_else(|| bad(at, k))?;
            Ok(Address::from_slice(&b))
        };
        for (k, v) in members {
            match k.as_str() {
                "token" => rule.token = addr(k, v)?,
                "amountMin" => rule.amountMin = word(k, v)?,
                "amountMax" => rule.amountMax = word(k, v)?,
                "termsHash" => {
                    let b = v.as_str().filter(|t| t.len() == 66).map(galeed::hexform::decode_form).filter(|b| b.len() == 32).ok_or_else(|| bad(at, k))?;
                    rule.termsHash = FixedBytes::from_slice(&b);
                }
                "rungsMin" => rule.rungsMin = small(k, v)?,
                "rungsMax" => rule.rungsMax = small(k, v)?,
                "seatMin" => rule.seatMin = small(k, v)?,
                "seatMax" => rule.seatMax = small(k, v)?,
                "pool" => {
                    let Value::Arr(a) = v else { return Err(bad(at, k)) };
                    rule.pool = a.iter().map(|x| addr(k, x)).collect::<Result<_, _>>()?;
                }
                "weights" => {
                    let Value::Arr(a) = v else { return Err(bad(at, k)) };
                    rule.weights = a.iter().map(|x| small(k, x)).collect::<Result<_, _>>()?;
                }
                _ => {}
            }
        }
        out.push(rule);
    }
    Ok(out.abi_encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_table_names_the_routers_members_only() {
        let v = |t: &str| galeed::json::read_open(t.as_bytes()).unwrap();
        assert_eq!(table_of(&v(r#"[{"mode":"uniform"}]"#)).unwrap(), catch_all(), "a mode alone is the catch-all rule");
        assert_eq!(table_of(&v(r#"[{"mode":"uniform","amountmax":"5"}]"#)).unwrap_err(), "rules-shape:rule=0:member=amountmax");
        assert_eq!(table_of(&v(r#"[{"mode":"random"}]"#)).unwrap_err(), "rules-shape:rule=0:member=mode");
        assert_eq!(table_of(&v(r#"[{"mode":"uniform"},{"mode":"rotation","seatMax":"1e3"}]"#)).unwrap_err(), "rules-shape:rule=1:member=seatMax");
        assert_eq!(table_of(&v(r#"[{"mode":"uniform","seatMax":"18446744073709551616"}]"#)).unwrap_err(), "rules-shape:rule=0:member=seatMax", "past a uint64");
        assert_eq!(table_of(&v(r#"[{"mode":"weighted","pool":["0x12"],"weights":[1]}]"#)).unwrap_err(), "rules-shape:rule=0:member=pool");
        assert_eq!(table_of(&v(r#"{"mode":"uniform"}"#)).unwrap_err(), "rules-shape:not-an-array");
        assert!(table_of(&v(r#"[{"mode":"weighted","pool":["0x00000000000000000000000000000000000000a1"],"weights":["3"],"amountMax":"115792089237316195423570985008687907853269984665640564039457584007913129639935"}]"#)).is_ok());
    }

    #[test]
    fn a_routers_address_is_its_keys_and_its_tables() {
        let (d, init) = ([0x4eu8; 20], b"code".to_vec());
        let t = catch_all();
        let at = address(&d, &init, &[1; 20], &t);
        assert_eq!(at, address(&d, &init, &[1; 20], &t));
        assert_ne!(at, address(&d, &init, &[2; 20], &t));
        assert_ne!(at, address(&d, &init, &[1; 20], &[t.clone(), vec![0]].concat()));
        assert_eq!(deploy_data(&init, &[1; 20], &t)[..32], salt(&[1; 20]));
    }
}
