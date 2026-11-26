pub struct Profile {
    pub id: u64,
    pub name: (&'static str, &'static str),
    pub slot_secs: u64,
    pub registry_deployed: bool,
    pub from_block: u64,
    pub book_from_block: u64,
    pub multicall3: bool,
}

pub const ROWS: [Profile; 2] = [MAINNET_ROW, SEPOLIA_ROW];

pub fn row(chain: u64) -> Option<&'static Profile> {
    ROWS.iter().find(|p| p.id == chain)
}

pub fn first() -> &'static Profile {
    &ROWS[0]
}

pub fn slot_secs(chain: u64) -> u64 {
    row(chain).unwrap_or(first()).slot_secs
}

pub fn book_at(chain: u64) -> Option<(String, u64)> {
    let book = galeed::literals::succession_book(chain)?;
    let from = if FIXED { row(chain).map_or(0, |p| p.book_from_block) } else { 0 };
    Some((book.to_ascii_lowercase(), from))
}

pub fn declare() {
    if FIXED {
        for p in &ROWS {
            declare_profile(p);
        }
    }
}

fn declare_profile(p: &Profile) {
    galeed_chain::nodes::build_starts(p.id, p.from_block);
    if p.multicall3 {
        galeed_venue::multi::build_has(p.id);
    }
    if !p.registry_deployed {
        galeed_chain::nodes::build_lacks(p.id, &REGISTRY.to_ascii_lowercase());
    }
}

impl Profile {
    pub fn book(&self) -> Option<String> {
        galeed::literals::succession_book(self.id)
    }
}

pub const REGISTRY: &str = "0x5dA2894FC5260832330305f50F948401b3C904d8";

pub const MAINNET_FROM_BLOCK: u64 = 26_496_122;

pub const SEPOLIA_FROM_BLOCK: u64 = 11_936_067;

pub const MAINNET_BOOK_FROM_BLOCK: u64 = 26_387_027;

pub const SEPOLIA_BOOK_FROM_BLOCK: u64 = 11_998_635;

pub const MAINNET_ROW: Profile = Profile {
    id: crate::names::MAINNET,
    name: ("以太坊主网", "Ethereum mainnet"),
    slot_secs: 12,
    registry_deployed: true,
    from_block: MAINNET_FROM_BLOCK,
    book_from_block: MAINNET_BOOK_FROM_BLOCK,
    multicall3: false,
};

pub const SEPOLIA_ROW: Profile = Profile {
    id: crate::names::SEPOLIA,
    name: ("Sepolia", "Sepolia"),
    slot_secs: 12,
    registry_deployed: true,
    from_block: SEPOLIA_FROM_BLOCK,
    book_from_block: SEPOLIA_BOOK_FROM_BLOCK,
    multicall3: true,
};

pub const ARGUMENT: &str = "`--chain` names a chain of this version's table ({rows}), and absent is {first}; any other whole number is misuse E_OTHER_CHAIN naming --chain (exit 2); a verb with a home runs on the home's chain, and one of a working directory on the chain it said (`--chain` once, with `endpoints-set` or `registry-save`; another `--chain` then is `network-fixed`)";

pub fn argument() -> String {
    let rows = ROWS.iter().map(|p| format!("{}: {}", p.name.1, p.id)).collect::<Vec<_>>().join(", ");
    ARGUMENT.replace("{rows}", &rows).replace("{first}", &first().id.to_string())
}

pub const FIXED: bool = !cfg!(feature = "wire-fixture");

pub fn registry_bytes() -> [u8; 20] {
    galeed::hexform::decode(&REGISTRY.to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).expect("REGISTRY 是一枚合法地址")
}

pub fn ground(g: galeed_seal::ground::Ground) -> galeed_seal::ground::Ground {
    if !FIXED {
        return g;
    }
    match g.chain_id.and_then(row) {
        Some(p) => galeed_seal::ground::Ground { chain_id: Some(p.id), registry: Some(registry_bytes()), from_block: p.from_block, ..g },
        None => galeed_seal::ground::Ground { chain_id: None, registry: None, from_block: 0, ..g },
    }
}

pub const SAMPLE_NODE: &str = "http://127.0.0.1:8545/";

pub const ENDPOINTS_SECTION: &str = "endpoints";

pub fn said_chain(section: &galeed::json::Value) -> Option<u64> {
    use galeed::json::Value;
    use galeed_chain::nodes::{KEY_CHAINS, KEY_CHAIN_ID, KEY_ENDPOINTS, KEY_START_BLOCK};
    let Some(Value::Arr(rows)) = section.get(KEY_CHAINS) else { return None };
    let [row] = rows.as_slice() else { return None };
    let Some(Value::Int(chain)) = row.get(KEY_CHAIN_ID) else { return None };
    let sample = matches!(row.get(KEY_ENDPOINTS), Some(Value::Arr(e)) if e.len() == 1 && e[0].as_str() == Some(SAMPLE_NODE)) && row.get(KEY_START_BLOCK).is_none();
    (!sample).then_some(*chain)
}

pub fn workdir_chain(data: &std::path::Path, root: &str) -> Option<u64> {
    let settings = galeed_store::identity::read_settings(data, &root.trim().to_ascii_lowercase()).ok()?;
    said_chain(settings.get(ENDPOINTS_SECTION)?)
}

pub const R_CHAIN_UNSET: &str = "chain-unset";

pub const R_NETWORK_FIXED: &str = "network-fixed";

pub fn other_network(chain: u64, registry: Option<&str>, start_block: Option<&str>) -> Result<bool, crate::cmd::Misuse> {
    use crate::{cmd::Misuse, names as n, out::Said};
    if !FIXED {
        return Ok(false);
    }
    let reg = match registry.map(str::trim) {
        Some(r) if !galeed::hexform::is_hex20(&r.to_ascii_lowercase()) => return Err(Misuse::flag(n::O_REGISTRY, Said::NotHex20)),
        Some(r) => !r.eq_ignore_ascii_case(REGISTRY),
        None => false,
    };
    let start = match start_block.map(str::trim) {
        Some(b) => crate::cmd::int(std::ffi::OsStr::new(b)).map_err(|_| Misuse::flag(n::O_START_BLOCK, Said::NotInt))? != row(chain).unwrap_or(first()).from_block,
        None => false,
    };
    Ok(reg || start)
}

pub fn other_on_every_row(registry: Option<&str>, start_block: Option<&str>) -> Result<bool, crate::cmd::Misuse> {
    let mut other = true;
    for p in &ROWS {
        if !other_network(p.id, registry, start_block)? {
            other = false;
        }
    }
    Ok(other)
}

pub fn is_this(chain_id: u64, registry: &[u8; 20], from_block: u64) -> bool {
    !FIXED || row(chain_id).is_some_and(|p| *registry == registry_bytes() && from_block == p.from_block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registry_not_deployed_is_never_scanned_and_said_so() {
        assert!(MAINNET_ROW.registry_deployed && SEPOLIA_ROW.registry_deployed, "两行:登记簿都已部署");
        const LACKS: u64 = 424_242;
        let mainnet = Profile { id: LACKS, registry_deployed: false, ..MAINNET_ROW };
        declare_profile(&mainnet);
        assert!(galeed_chain::nodes::undeployed(LACKS, REGISTRY), "这一行的登记簿记为未部署");
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = asked.clone();
        let nodes = galeed_chain::endpoints::Nodes::new(move |name| {
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            (name.to_string(), Err(galeed_chain::rpc::Trouble::NotServed("never asked".into())))
        });
        let eps = galeed_chain::endpoints::Endpoints::one(LACKS, "http://node.example/");
        let basis = galeed::json::read_open(format!(r#"{{"chains":[{{"chainId":{LACKS},"fromBlock":0,"toBlock":9,"registries":["{}"],"senders":["0x00000000000000000000000000000000000000aa"]}}]}}"#, REGISTRY.to_ascii_lowercase()).as_bytes()).unwrap();
        let got = galeed_scan::scan::scan(&nodes, &eps, &basis).err().expect("refused");
        assert_eq!(got, galeed_scan::scan::ScanError::Undeployed { chain_id: LACKS });
        assert_eq!(got.kind(), galeed_chain::logs::UNDEPLOYED);
        let filter = vec![("address".to_string(), galeed::json::Value::Str(REGISTRY.to_ascii_lowercase())), ("topics".to_string(), galeed::json::Value::Arr(vec![galeed::json::Value::Null, galeed::json::Value::Str(format!("0x{}", "00".repeat(32)))]))];
        let logs = galeed_chain::logs::logs(&nodes, &eps, LACKS, &filter, galeed_chain::logs::Subject::At(1), 0, Some(9), &mut |_, _| {});
        assert_eq!(logs.err(), Some(galeed_chain::logs::LogsError::Undeployed { chain_id: LACKS }));
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0, "一家节点也不问");
        const HAS: u64 = 424_243;
        declare_profile(&Profile { id: HAS, ..SEPOLIA_ROW });
        assert!(!galeed_chain::nodes::undeployed(HAS, REGISTRY));
    }

    #[test]
    fn the_chains_are_one_table_with_mainnet_first() {
        assert_eq!(ROWS.iter().map(|p| p.id).collect::<Vec<_>>(), vec![crate::names::MAINNET, crate::names::SEPOLIA]);
        assert_eq!(first().id, crate::names::MAINNET);
        for p in &ROWS {
            assert_eq!(row(p.id).map(|r| r.id), Some(p.id));
        }
        for other in [0, 5, 31337, 424_242] {
            assert!(row(other).is_none(), "{other}");
        }
        let said = argument();
        assert!(said.contains("Ethereum mainnet: 1") && said.contains("Sepolia: 11155111"), "{said}");
    }

    #[test]
    #[cfg(not(feature = "wire-fixture"))]
    fn a_homes_basis_is_its_rows_and_its_nodes_its_own() {
        for p in &ROWS {
            let held = galeed_seal::ground::Ground { chain_id: Some(p.id), registry: Some([7; 20]), from_block: 5, endpoints: vec![format!("{}=http://a.example", p.id)], ..Default::default() };
            let g = ground(held);
            assert_eq!((g.chain_id, g.registry, g.from_block), (Some(p.id), Some(registry_bytes()), p.from_block), "{}", p.id);
            assert_eq!(g.endpoints, vec![format!("{}=http://a.example", p.id)], "节点照本家所存");
            assert!(is_this(p.id, &registry_bytes(), p.from_block));
            assert!(!is_this(p.id, &[7; 20], p.from_block), "别的登记合约");
            assert!(!is_this(p.id, &registry_bytes(), p.from_block + 1));
            assert_eq!(other_network(p.id, Some(&REGISTRY.to_ascii_lowercase()), Some(&p.from_block.to_string())).ok(), Some(false), "这一行的值照收");
            assert_eq!(other_network(p.id, Some("0x00000000000000000000000000000000000000a7"), None).ok(), Some(true), "别的登记合约");
            assert_eq!(other_network(p.id, Some("0x00000000000000000000000000000000000000A7"), None).ok(), Some(true), "大小写不拘的地址照判");
            assert_eq!(other_network(p.id, None, Some(&(p.from_block + 1).to_string())).ok(), Some(true), "别的起始块");
        }
        for unlisted in [Some(31337), None] {
            let g = ground(galeed_seal::ground::Ground { chain_id: unlisted, registry: Some([7; 20]), from_block: 5, ..Default::default() });
            assert_eq!((g.chain_id, g.registry, g.from_block), (None, None, 0), "{unlisted:?}");
        }
        assert!(!is_this(31337, &registry_bytes(), 0));
        let flag = |r: Result<bool, crate::cmd::Misuse>| r.err().map(|m| m.subject.spelled());
        for bad in ["not a number", "9007199254740992", "07", ""] {
            assert_eq!(flag(other_network(first().id, None, Some(bad))), Some("--start-block".to_string()), "{bad:?}");
        }
        for bad in ["0xa7", "5fbdb2315678afecb367f032d93f642f64180aa3", ""] {
            assert_eq!(flag(other_network(first().id, Some(bad), None)), Some("--registry".to_string()), "{bad:?}");
        }
    }

    #[test]
    #[cfg(feature = "wire-fixture")]
    fn a_wire_fixture_build_reads_the_basis_as_written() {
        let held = galeed_seal::ground::Ground { chain_id: Some(31337), registry: Some([7; 20]), from_block: 5, endpoints: vec![], rest: vec![], rest_on: false, log_asks: None };
        assert_eq!(ground(held.clone()), held);
        assert!(is_this(31337, &[7; 20], 5));
    }
}

#[cfg(test)]
mod workdir_tests {
    use super::*;
    use galeed::json::{self, Value};

    fn table(chain: u64, nodes: &[&str], start: Option<u64>) -> Value {
        let start = start.map(|s| format!(r#","startBlock":{s}"#)).unwrap_or_default();
        let nodes = nodes.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(",");
        json::read_open(format!(r#"{{"chains":[{{"chainId":{chain},"endpoints":[{nodes}]{start}}}],"format":1}}"#).as_bytes()).unwrap()
    }

    #[test]
    fn a_working_directory_is_on_the_chain_it_said_and_never_on_the_first_row_by_default() {
        assert_eq!(said_chain(&table(first().id, &[SAMPLE_NODE], None)), None, "出厂样表不算说过链");
        for p in &ROWS {
            assert_eq!(said_chain(&table(p.id, &["https://node.example"], None)), Some(p.id));
            assert_eq!(said_chain(&table(p.id, &[SAMPLE_NODE], Some(p.from_block + 1))), Some(p.id), "带起扫块即说过");
        }
        assert_eq!(said_chain(&json::read_open(br#"{"chains":[],"format":1}"#).unwrap()), None);
        let d = std::env::temp_dir().join(format!("gd-workdir-chain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(workdir_chain(&d, "0x00000000000000000000000000000000000000aa"), None, "没有工作目录也不落头一行");
    }
}
