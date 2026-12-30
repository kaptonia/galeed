pub const REGISTRY: &str = "0x5dA2894FC5260832330305f50F948401b3C904d8";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub chain_id: u64,
    pub registry: &'static str,
    pub from_block: u64,
    pub nodes: &'static [&'static str],
    pub log_indexes: &'static [&'static str],
    pub block_ms: u64,
}

pub const ROWS: [Row; 4] = [
    Row { name: "mainnet", chain_id: 1, registry: REGISTRY, from_block: 26_496_122, nodes: &["https://rpc.mevblocker.io", "https://ethereum-rpc.publicnode.com", "https://1rpc.io/eth", "https://mainnet.gateway.tenderly.co"], log_indexes: &["https://logs.galeed.xyz/mainnet"], block_ms: 12_000 },
    Row { name: "sepolia", chain_id: 11_155_111, registry: REGISTRY, from_block: 11_936_067, nodes: &["https://rpc.sepolia.ethpandaops.io", "https://ethereum-sepolia-rpc.publicnode.com", "https://sepolia.drpc.org", "https://sepolia.gateway.tenderly.co"], log_indexes: &["https://logs.galeed.xyz/sepolia"], block_ms: 12_000 },
    Row { name: "op-mainnet", chain_id: 10, registry: REGISTRY, from_block: 160_086_536, nodes: &["https://mainnet.optimism.io", "https://optimism-rpc.publicnode.com", "https://1rpc.io/op", "https://optimism.gateway.tenderly.co"], log_indexes: &["https://logs.galeed.xyz/optimism"], block_ms: 2_000 },
    Row { name: "base", chain_id: 8_453, registry: REGISTRY, from_block: 70_877_419, nodes: &["https://mainnet.base.org", "https://base-rpc.publicnode.com", "https://1rpc.io/base", "https://base.gateway.tenderly.co"], log_indexes: &["https://logs.galeed.xyz/base"], block_ms: 200 },
];

pub const SHIPPED: [(u64, &[&str]); 12] = [
    (1, &["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io"]),
    (1, &["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io", "https://ethereum-rpc.publicnode.com"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://rpc.sepolia.ethpandaops.io"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://rpc.sepolia.ethpandaops.io", "https://sepolia.drpc.org"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://rpc.sepolia.ethpandaops.io", "https://ethereum-sepolia-rpc.publicnode.com"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://rpc.sepolia.ethpandaops.io", "https://ethereum-sepolia-rpc.publicnode.com", "https://sepolia.drpc.org"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://rpc.sepolia.ethpandaops.io"]),
    (11_155_111, &["https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://rpc.sepolia.ethpandaops.io", "https://sepolia.drpc.org"]),
    (10, &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co"]),
    (10, &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com"]),
    (10, &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com", "https://optimism.drpc.org"]),
    (8_453, &["https://base.gateway.tenderly.co", "https://base-rpc.publicnode.com", "https://base.public.blockpi.network/v1/rpc/public"]),
];

pub fn shipped(chain_id: u64, registry: &[u8; 20], nodes: &[String]) -> bool {
    preset_registry(chain_id, registry) && SHIPPED.iter().any(|(c, table)| *c == chain_id && nodes == *table)
}

pub const BLOCK_MS_UNLISTED: u64 = 12_000;

pub fn block_ms(chain_id: u64) -> u64 {
    ROWS.iter().find(|r| r.chain_id == chain_id).map_or(BLOCK_MS_UNLISTED, |r| r.block_ms)
}

pub fn blocks_in(chain_id: u64, ms: u64) -> u64 {
    (ms / block_ms(chain_id).max(1)).max(1)
}

pub const fn secs_of(ms: u64) -> u64 {
    ms.div_ceil(1_000)
}

fn public_node(url: &str) -> bool {
    crate::rest::of_lane(url).is_none() && galeed_net::parse(url).is_some_and(|t| !galeed_net::only_nearby(&t.host))
}

pub fn preset_in(chain_id: u64, table: &str) -> bool {
    crate::known_index::known(chain_id) && table.split(' ').any(public_node)
}

pub fn deployed_at(chain_id: u64, at: &[u8; 20]) -> Option<u64> {
    crate::nodes::floor_of(chain_id, &galeed::hexform::encode(at))
}

pub fn deployed_floor(chain_id: u64, addresses: &[[u8; 20]]) -> Option<u64> {
    let deployed: Option<Vec<u64>> = addresses.iter().map(|a| deployed_at(chain_id, a)).collect();
    deployed.and_then(|d| d.into_iter().min())
}

pub fn preset_index(chain_id: u64, registry: &[u8; 20], url: &str) -> Option<&'static str> {
    let place = |u: &str| galeed_net::place_key(u).trim_end_matches('/').to_string();
    crate::known_index::indexes_of(chain_id, registry).iter().copied().find(|u| place(u) == place(url))
}

pub fn logs_from(chain_id: u64, addresses: &[[u8; 20]], from: u64) -> u64 {
    deployed_floor(chain_id, addresses).map_or(from, |d| from.max(d))
}


pub fn preset_registry(chain_id: u64, registry: &[u8; 20]) -> bool {
    !crate::known_index::indexes_of(chain_id, registry).is_empty()
}

pub fn keeps_its_nodes(chain_id: u64, registry: &[u8; 20], nodes: &[String]) -> bool {
    preset_registry(chain_id, registry) && nodes.iter().any(|n| public_node(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> [u8; 20] {
        galeed::hexform::decode(&REGISTRY.to_ascii_lowercase()).and_then(|b| b.try_into().ok()).expect("an address")
    }

    #[test]
    fn a_known_chain_is_judged_by_one_public_node_and_the_registry_it_keeps() {
        for r in ROWS {
            let nodes: Vec<String> = r.nodes.iter().map(|u| u.to_string()).collect();
            assert!(keeps_its_nodes(r.chain_id, &registry(), &nodes), "{}: its public nodes", r.name);
            assert!(keeps_its_nodes(r.chain_id, &registry(), &[nodes[0].clone(), "http://127.0.0.1:8545".into()]), "{}: one public node beside one of the owner's", r.name);
            assert!(keeps_its_nodes(r.chain_id, &registry(), &["https://node.example/".into()]), "{}: a public node of the owner's choosing; victim: one who added a known chain with nodes alone and read its logs from public nodes", r.name);
            assert!(!keeps_its_nodes(r.chain_id, &registry(), &["http://127.0.0.1:8545".into()]), "{}: the owner's nodes alone; victim: one on a fork at a preset chain id whose logs would come from the real chain", r.name);
            assert!(!keeps_its_nodes(r.chain_id, &[0x77; 20], &nodes), "{}: a custom registry at the preset chain id", r.name);
            assert!(preset_registry(r.chain_id, &registry()) && !preset_registry(r.chain_id, &[0x77; 20]), "{}: the registry of the row", r.name);
            let place = crate::endpoints::place_of(r.nodes[0]);
            assert!(preset_in(r.chain_id, &format!("{place} {}", crate::endpoints::place_of("http://127.0.0.1:8545"))), "{}: a read whose table holds a public node", r.name);
            assert!(!preset_in(r.chain_id, &crate::endpoints::place_of("http://127.0.0.1:8545")), "{}: a read on inline nodes alone", r.name);
            assert!(r.log_indexes.iter().all(|u| !r.nodes.contains(u)), "{}: a log index node is never one of the public nodes", r.name);
        }
        assert!(!keeps_its_nodes(31_337, &registry(), &["https://node.example/".into()]), "a chain not known keeps none");
        assert!(!preset_registry(31_337, &registry()), "a chain not preset has no registry of the table");
    }

    #[test]
    fn a_node_is_public_or_not_alike_to_the_settings_and_to_each_read() {
        for r in ROWS {
            let first = r.nodes[0];
            let host_upper = first.replacen("https://", "HTTPS://", 1).to_ascii_uppercase().replacen("HTTPS://", "https://", 1);
            for written in [format!("{first}/"), format!("{first}:443"), host_upper] {
                let kept = keeps_its_nodes(r.chain_id, &registry(), std::slice::from_ref(&written));
                let read = preset_in(r.chain_id, &crate::endpoints::place_of(&written));
                assert_eq!((kept, read), (true, true), "{}: {written}; victim: one whose preset node is written with a trailing slash, told the log index is not in use while the window's reads still ask it", r.name);
            }
            for u in ["https://node.example/", "http://192.168.1.2:8545", "http://[fd00::1]:8545", "http://node.lan"] {
                assert_eq!(keeps_its_nodes(r.chain_id, &registry(), &[u.into()]), preset_in(r.chain_id, &crate::endpoints::place_of(u)), "{}: {u}", r.name);
            }
        }
    }

    #[test]
    fn a_span_of_time_is_counted_in_each_chains_own_blocks() {
        assert_eq!((blocks_in(1, 768_000), blocks_in(11_155_111, 768_000), blocks_in(10, 768_000), blocks_in(31_337, 768_000)), (64, 64, 384, 64), "OP Mainnet's two-second blocks give six times the count; a chain not listed is read at twelve seconds; victim: one on OP whose kept logs would be judged stale while a reorganisation could still reach them");
        assert_eq!(blocks_in(10, 1), 1, "never zero blocks");
        assert_eq!(blocks_in(8_453, 768_000), 3_840, "Base's fifth of a second, read off the chain 2026-12-27");
        assert_eq!((secs_of(12_000), secs_of(2_000), secs_of(200), secs_of(51_200)), (12, 2, 1, 52), "a part of a second is a second; victim: a guild on Base whose desk asks its nodes without a pause, a block there taking no whole second");
    }
}
