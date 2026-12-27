pub const ALSO: [(u64, &[&str]); 1] = [(11_155_420, &["https://logs.galeed.xyz/op-sepolia"])];

pub fn known(chain_id: u64) -> bool {
    crate::deploy::ROWS.iter().any(|r| r.chain_id == chain_id) || ALSO.iter().any(|(c, _)| *c == chain_id)
}

pub fn indexes_of(chain_id: u64, registry: &[u8; 20]) -> &'static [&'static str] {
    let hex = galeed::hexform::encode(registry);
    if let Some(r) = crate::deploy::ROWS.iter().find(|r| r.chain_id == chain_id) {
        return if r.registry.eq_ignore_ascii_case(&hex) { r.log_indexes } else { &[] };
    }
    match ALSO.iter().find(|(c, _)| *c == chain_id) {
        Some((_, urls)) if crate::deploy::REGISTRY.eq_ignore_ascii_case(&hex) => urls,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_chain_has_its_index_under_its_own_registry_alone() {
        let registry: [u8; 20] = galeed::hexform::decode(crate::deploy::REGISTRY).and_then(|b| b.try_into().ok()).expect("an address");
        assert_eq!(indexes_of(11_155_420, &registry), ["https://logs.galeed.xyz/op-sepolia"]);
        assert!(ALSO.iter().all(|(c, u)| !u.is_empty() && crate::deploy::ROWS.iter().all(|r| r.chain_id != *c)), "a chain of the deploy table has its index in its own row");
        for r in crate::deploy::ROWS {
            assert_eq!(indexes_of(r.chain_id, &registry), r.log_indexes, "{}", r.name);
        }
        for c in [1, 10, 8_453, 11_155_111, 11_155_420] {
            assert!(known(c) && indexes_of(c, &[0x77; 20]).is_empty(), "{c}: a registry of one's own on a known chain takes none");
        }
        assert!(!known(31_337) && indexes_of(31_337, &registry).is_empty(), "a chain not known has none");
    }
}
