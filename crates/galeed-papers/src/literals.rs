pub const NOTE: &str = "galeed.note/1";
pub const PASS: &str = "galeed.pass/1";
pub const REPORT: &str = "galeed.report/1";
pub const REFUSAL: &str = "galeed.refusal/1";

pub const DOMAINS: [&str; 4] = [NOTE, PASS, REPORT, REFUSAL];

pub const SERVICE: &str = "galeed.verifier/1";

pub const DISPATCH: &str = "galeed.dispatch/1";

pub const PAYLOAD_PREFIX: &str = "galeed-pass:";

pub const DATA_PAYLOAD_CAP: &str = "payloadCap";

pub fn payload_cap() -> usize {
    galeed::literals::datum(DATA_PAYLOAD_CAP).map_or(0, |n| n as usize)
}

pub fn all_registered() -> bool {
    let allowed = galeed::sign::registered_domains();
    DOMAINS.iter().all(|d| allowed.iter().any(|a| a == d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_domains_are_registered_and_distinct() {
        assert!(all_registered(), "四域须先登记后使用");
        let mut s = DOMAINS.to_vec();
        s.sort_unstable();
        s.dedup();
        assert_eq!(s.len(), 4);
        assert!(DOMAINS.iter().all(|d| d.as_bytes()[6] == b'.'));
        assert_eq!(PAYLOAD_PREFIX.len(), 12);
    }

    #[test]
    fn message_lengths_are_eighty_eighty_eightytwo_eightythree() {
        let m = |d: &str| d.len() + 1 + 66;
        assert_eq!([m(NOTE), m(PASS), m(REPORT), m(REFUSAL)], [80, 80, 82, 83]);
    }
}
