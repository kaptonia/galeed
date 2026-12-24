use std::collections::HashMap;
use std::sync::OnceLock;

const SIGNATURES: &str = include_str!("contract-errors.txt");

fn selector(signature: &str) -> [u8; 4] {
    let h = galeed::cryptox::keccak256(signature.as_bytes());
    [h[0], h[1], h[2], h[3]]
}

pub fn name_of(selected: [u8; 4]) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<[u8; 4], &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| SIGNATURES.lines().map(str::trim).filter(|s| !s.is_empty()).map(|s| (selector(s), s.split('(').next().unwrap_or(s))).collect()).get(&selected).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contract_error_is_named_and_every_error_the_router_declares_is_listed() {
        assert_eq!(selector("NoMember()"), selector(SIGNATURES.lines().find(|l| l.starts_with("NoMember")).expect("listed")));
        assert_eq!(name_of(selector("NoMember()")), Some("NoMember"));
        assert_eq!(name_of([0xde, 0xad, 0xbe, 0xef]), None, "one no contract here declares keeps its selector");
        let router = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../base/galeed-core/contracts/src/GaleedRouter.sol"));
        let Ok(router) = router else { return };
        let declared: Vec<&str> = router.lines().filter_map(|l| l.trim().strip_prefix("error ")).map(|l| l.split('(').next().unwrap_or(l)).collect();
        assert!(declared.len() >= 5 && declared.iter().all(|d| SIGNATURES.lines().any(|s| s.split('(').next() == Some(d))), "victim: a judge told a number where the contract gave a reason: {declared:?}");
        assert_eq!(SIGNATURES.lines().count(), SIGNATURES.lines().map(selector).collect::<std::collections::HashSet<_>>().len(), "no two share a selector");
    }
}
