use crate::abi;

pub mod field {
    pub const AUTO_ACCEPT: &str = "autoAccept";
    pub const TOKEN: &str = "token";
    pub const FEE_UNIT: [&str; 2] = ["feeUnit", "referenceToken"];
    pub const FEED_TOKEN: [&str; 2] = ["feedToken", "priceSourceToken"];
    pub const FEED_UNIT: [&str; 2] = ["feedUnit", "priceSourceUnit"];
    pub const MAX_STALE: [&str; 2] = ["maxStale", "priceMaxAge"];
    pub const PREMIUM: [&str; 2] = ["premiumBps", "standbyBps"];
    pub const FEE_FIXED: [&str; 2] = ["feeFixed", "feeBase"];
    pub const FEE_BPS: [&str; 2] = ["feeBps", "feeRateBps"];
    pub const FEE_MIN: [&str; 2] = ["feeMin", "feeFloor"];
    pub const FEE_MAX: [&str; 2] = ["feeMax", "feeCap"];
    pub const AMOUNT_CAP: [&str; 2] = ["amountCap", "subjectCap"];
    pub const LAPSE_DEFAULT: &str = "lapseDefault";
    pub const LAPSE_FIRST: &str = "0";
    pub const LAPSE_HALF: &str = "1";
    pub const LAPSE_LAST: &str = "2";
    pub const LAPSE_VALUES: [&str; 3] = [LAPSE_FIRST, LAPSE_HALF, LAPSE_LAST];
    pub const RULING_WINDOW: &str = "rulingWindow";
    pub const OFFER_WINDOW: &str = "offerWindow";
    pub const CLOCKS: [&str; 2] = [RULING_WINDOW, OFFER_WINDOW];
    pub const ABSOLUTE: [&[&str]; 4] = [&FEE_FIXED, &FEE_MIN, &FEE_MAX, &AMOUNT_CAP];

    pub fn is(name: &str, family: &[&str]) -> bool {
        family.contains(&name)
    }

    pub fn standby() -> [&'static [&'static str]; 1] {
        [&PREMIUM]
    }
    pub fn litigation() -> [&'static [&'static str]; 4] {
        [&FEE_FIXED, &FEE_BPS, &FEE_MIN, &FEE_MAX]
    }
}

pub fn cells_of(type_string: &str, bytes: &[u8]) -> Option<Vec<String>> {
    let fields = abi::tuple_types(type_string)?;
    if bytes.len() != fields.len() * 32 {
        return None;
    }
    fields
        .iter()
        .zip(bytes.chunks(32))
        .map(|((ty, _), chunk)| {
            let w: [u8; 32] = chunk.try_into().ok()?;
            abi::decode_word(ty, &w).map(|v| match v {
                galeed::json::Value::Int(n) => n.to_string(),
                galeed::json::Value::Str(s) => s,
                galeed::json::Value::Bool(b) => b.to_string(),
                _ => String::new(),
            })
        })
        .collect()
}

pub fn cell_of(type_string: &str, bytes: &[u8], family: &[&str]) -> Option<String> {
    let fields = abi::tuple_types(type_string)?;
    let at = fields.iter().position(|(_, n)| field::is(n, family))?;
    cells_of(type_string, bytes)?.get(at).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPE2: &str = "(address token,uint16 premiumBps)";

    fn bytes(token: &str, bps: u64) -> Vec<u8> {
        let mut out = abi::encode_word("address", token).expect("地址编得出来").to_vec();
        out.extend_from_slice(&abi::encode_word("uint16", &bps.to_string()).expect("数编得出来"));
        out
    }

    #[test]
    fn a_named_cell_comes_out_of_the_bytes_by_the_type_string() {
        let b = bytes("0x00000000000000000000000000000000000000aa", 250);
        assert_eq!(cell_of(TYPE2, &b, &[field::TOKEN]).as_deref(), Some("0x00000000000000000000000000000000000000aa"));
        assert_eq!(cell_of(TYPE2, &b, &field::PREMIUM).as_deref(), Some("250"));
        assert_eq!(cell_of("(uint16 standbyBps)", &abi::encode_word("uint16", "77").unwrap().to_vec(), &field::PREMIUM).as_deref(), Some("77"));
        assert_eq!(cell_of(TYPE2, &b, &field::FEE_MIN), None);
        assert_eq!(cell_of(TYPE2, &b[..32], &field::PREMIUM), None);
    }
}
