pub struct Profile {
    pub id: u64,
    pub name: (&'static str, &'static str),
    pub slot_secs: u64,
    pub registry_deployed: bool,
    pub from_block: u64,
    pub book_from_block: u64,
    pub multicall3: bool,
    pub own_record: bool,
}

pub const ROWS: [Profile; 4] = [MAINNET_ROW, SEPOLIA_ROW, OP_MAINNET_ROW, BASE_ROW];

pub fn row(chain: u64) -> Option<&'static Profile> {
    ROWS.iter().find(|p| p.id == chain)
}

pub fn admits(chain: u64, home: &[u64]) -> bool {
    row(chain).is_some() || home.contains(&chain)
}

pub fn first() -> &'static Profile {
    &ROWS[0]
}

pub fn slot_secs(chain: u64) -> u64 {
    row(chain).unwrap_or(first()).slot_secs
}

fn custom_books() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u64, String>> {
    static BOOKS: std::sync::Mutex<std::collections::BTreeMap<u64, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    BOOKS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn book_at(chain: u64) -> Option<(String, u64)> {
    let Some(book) = galeed::literals::succession_book(chain) else {
        return custom_books().get(&chain).map(|b| (b.clone(), 0));
    };
    let from = if FIXED { row(chain).map_or(0, |p| p.book_from_block) } else { 0 };
    Some((book.to_ascii_lowercase(), from))
}

pub fn book_of(c: &galeed_seal::ground::Chain) -> Option<(String, u64)> {
    match galeed::literals::succession_book(c.chain_id) {
        Some(_) => book_at(c.chain_id),
        None => c.book.map(|b| (galeed::hexform::encode(&b), 0)),
    }
}

fn declare_books(g: &galeed_seal::ground::Ground) {
    let mut books = custom_books();
    for c in &g.list {
        if galeed::literals::succession_book(c.chain_id).is_none() {
            if let Some(b) = c.book {
                books.insert(c.chain_id, galeed::hexform::encode(&b));
            }
        }
    }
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
    if p.own_record {
        galeed_chain::nodes::given_start_stands(p.id);
    }
    galeed_chain::nodes::build_floor(p.id, REGISTRY, p.from_block);
    if let Some(book) = p.book() {
        galeed_chain::nodes::build_floor(p.id, &book, p.book_from_block);
    }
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

pub const REGISTRY: &str = galeed_chain::deploy::REGISTRY;

pub const MAINNET_FROM_BLOCK: u64 = galeed_chain::deploy::ROWS[0].from_block;

pub const SEPOLIA_FROM_BLOCK: u64 = galeed_chain::deploy::ROWS[1].from_block;

pub const MAINNET_BOOK_FROM_BLOCK: u64 = 26_387_027;

pub const SEPOLIA_BOOK_FROM_BLOCK: u64 = 11_998_635;

pub const OP_MAINNET_FROM_BLOCK: u64 = galeed_chain::deploy::ROWS[2].from_block;

pub const OP_MAINNET_BOOK_FROM_BLOCK: u64 = 159_372_716;

pub const MAINNET_ROW: Profile = Profile {
    id: galeed_chain::deploy::ROWS[0].chain_id,
    name: ("以太坊主网", "Ethereum mainnet"),
    slot_secs: galeed_chain::deploy::secs_of(galeed_chain::deploy::ROWS[0].block_ms),
    registry_deployed: true,
    from_block: MAINNET_FROM_BLOCK,
    book_from_block: MAINNET_BOOK_FROM_BLOCK,
    multicall3: false,
    own_record: false,
};

pub const SEPOLIA_ROW: Profile = Profile {
    id: galeed_chain::deploy::ROWS[1].chain_id,
    name: ("Sepolia", "Sepolia"),
    slot_secs: galeed_chain::deploy::secs_of(galeed_chain::deploy::ROWS[1].block_ms),
    registry_deployed: true,
    from_block: SEPOLIA_FROM_BLOCK,
    book_from_block: SEPOLIA_BOOK_FROM_BLOCK,
    multicall3: true,
    own_record: false,
};

pub const OP_MAINNET_ROW: Profile = Profile {
    id: galeed_chain::deploy::ROWS[2].chain_id,
    name: ("OP Mainnet", "OP Mainnet"),
    slot_secs: galeed_chain::deploy::secs_of(galeed_chain::deploy::ROWS[2].block_ms),
    registry_deployed: true,
    from_block: OP_MAINNET_FROM_BLOCK,
    book_from_block: OP_MAINNET_BOOK_FROM_BLOCK,
    multicall3: true,
    own_record: false,
};

pub const BASE_FROM_BLOCK: u64 = galeed_chain::deploy::ROWS[3].from_block;

pub const BASE_BOOK_FROM_BLOCK: u64 = 70_877_371;

pub const BASE_ROW: Profile = Profile {
    id: galeed_chain::deploy::ROWS[3].chain_id,
    name: ("Base", "Base"),
    slot_secs: galeed_chain::deploy::secs_of(galeed_chain::deploy::ROWS[3].block_ms),
    registry_deployed: true,
    from_block: BASE_FROM_BLOCK,
    book_from_block: BASE_BOOK_FROM_BLOCK,
    multicall3: true,
    own_record: true,
};

pub const ARGUMENT: &str = "`--chain` names a chain of this version's table ({rows}) or one the home the verb acts for added, and absent is {first}; any other whole number is misuse E_OTHER_CHAIN naming --chain (exit 2); a verb with a home runs on the home's chain, and one of a working directory on the chain it said (`--chain` once, with `endpoints-set` or `registry-save`; another `--chain` then is `network-fixed`)";

pub fn argument() -> String {
    let rows = ROWS.iter().map(|p| format!("{}: {}", p.name.1, p.id)).collect::<Vec<_>>().join(", ");
    ARGUMENT.replace("{rows}", &rows).replace("{first}", &first().id.to_string())
}

pub const FIXED: bool = !cfg!(feature = "wire-fixture");

pub fn registry_bytes() -> [u8; 20] {
    galeed::hexform::decode(&REGISTRY.to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).expect("REGISTRY 是一枚合法地址")
}

pub fn ground(mut g: galeed_seal::ground::Ground) -> galeed_seal::ground::Ground {
    declare_books(&g);
    if !FIXED {
        return g;
    }
    for c in &mut g.list {
        match row(c.chain_id) {
            Some(p) if !p.own_record || c.registry == registry_bytes() => {
                c.registry = registry_bytes();
                c.from_block = p.from_block;
            }
            _ => {}
        }
    }
    g
}

pub fn ground_of(v: &galeed::json::Value) -> galeed_seal::ground::Ground {
    ground(galeed_seal::ground::of_settings(&listed_registry(v)))
}


fn listed_registry(v: &galeed::json::Value) -> galeed::json::Value {
    use galeed::json::Value;
    use galeed_seal::ground::{CHAIN_ID, REGISTRY as REGISTRY_KEY};
    if galeed_seal::ground::has_chains(v) || v.member(REGISTRY_KEY).is_some() {
        return v.clone();
    }
    match (v, v.member(CHAIN_ID)) {
        (Value::Obj(m), Some(Value::Int(c))) if row(*c).is_some() => {
            let mut m = m.clone();
            m.push((REGISTRY_KEY.to_string(), Value::Str(REGISTRY.to_ascii_lowercase())));
            Value::Obj(m)
        }
        _ => v.clone(),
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

pub const REGISTRY_SECTION: &str = "registry";
pub const K_REG_CHAIN: &str = "chainId";
pub const K_REG_ADDRESS: &str = "address";
pub const K_REG_BOOK: &str = "book";

pub fn workdir_book(settings: &galeed::json::Value) {
    let Some(r) = settings.get(REGISTRY_SECTION) else { return };
    let (Some(galeed::json::Value::Int(chain)), Some(book)) = (r.get(K_REG_CHAIN), r.get(K_REG_BOOK).and_then(galeed::json::Value::as_str)) else { return };
    if galeed::literals::succession_book(*chain).is_none() && galeed::hexform::is_hex20(&book.to_ascii_lowercase()) {
        custom_books().insert(*chain, book.to_ascii_lowercase());
    }
}

pub fn workdir_chain(data: &std::path::Path, root: &str) -> Option<u64> {
    let settings = galeed_store::identity::read_settings(data, &root.trim().to_ascii_lowercase()).ok()?;
    workdir_book(&settings);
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

pub fn other_network_kept(chain: u64, registry: Option<&str>, start_block: Option<&str>, kept: &[galeed_seal::ground::Chain]) -> Result<bool, crate::cmd::Misuse> {
    use crate::{cmd::Misuse, names as n, out::Said};
    let Some(own) = kept.iter().find(|c| c.chain_id == chain) else { return other_network(chain, registry, start_block) };
    if !FIXED {
        return Ok(false);
    }
    let reg = match registry.map(str::trim) {
        Some(r) if !galeed::hexform::is_hex20(&r.to_ascii_lowercase()) => return Err(Misuse::flag(n::O_REGISTRY, Said::NotHex20)),
        Some(r) => !r.eq_ignore_ascii_case(&galeed::hexform::encode(&own.registry)),
        None => false,
    };
    let start = match start_block.map(str::trim) {
        Some(b) => crate::cmd::int(std::ffi::OsStr::new(b)).map_err(|_| Misuse::flag(n::O_START_BLOCK, Said::NotInt))? != own.from_block,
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
        assert_eq!(ROWS.iter().map(|p| p.id).collect::<Vec<_>>(), vec![crate::names::MAINNET, crate::names::SEPOLIA, crate::names::OP_MAINNET, crate::names::BASE]);
        assert_eq!(ROWS.iter().map(|p| (p.id, p.from_block, p.slot_secs)).collect::<Vec<_>>(), galeed_chain::deploy::ROWS.iter().map(|r| (r.chain_id, r.from_block, galeed_chain::deploy::secs_of(r.block_ms))).collect::<Vec<_>>(), "the chains are the deploy table's rows, one by one; victim: one whose chain is read by two tables that drifted apart");
        assert_eq!(first().id, crate::names::MAINNET);
        for p in &ROWS {
            assert_eq!(row(p.id).map(|r| r.id), Some(p.id));
        }
        for other in [0, 5, 31337, 424_242] {
            assert!(row(other).is_none(), "{other}");
        }
        let said = argument();
        assert!(said.contains("Ethereum mainnet: 1") && said.contains("Sepolia: 11155111") && said.contains("OP Mainnet: 10") && said.contains("Base: 8453"), "{said}");
    }

    #[test]
    fn op_mainnets_row_is_the_values_read_on_that_chain() {
        let op = row(crate::names::OP_MAINNET).expect("OP Mainnet 一行");
        assert_eq!((op.id, op.slot_secs, op.registry_deployed, op.multicall3), (10, 2, true, true), "出块 2 秒,登记合约在,Multicall3 在(2026-11-29 公共节点只读现核)");
        assert_eq!((op.from_block, op.book_from_block), (160_086_536, 159_372_716), "登记合约头一个有码的块、继任簿头一个有码的块");
        assert_eq!(op.book().as_deref().map(str::to_ascii_lowercase).as_deref(), Some("0x3db7c505dd25361f1a66f6c5bd96b48df27f668c"), "字面册 OP 一行");
        let from = if FIXED { 159_372_716 } else { 0 };
        assert_eq!(book_at(10), Some(("0x3db7c505dd25361f1a66f6c5bd96b48df27f668c".to_string(), from)), "继任簿从部署块扫起");
    }

    #[test]
    fn bases_row_is_the_values_read_on_that_chain() {
        let base = row(crate::names::BASE).expect("Base's row");
        assert_eq!((base.id, base.slot_secs, base.registry_deployed, base.multicall3), (8_453, 1, true, true), "read on the chain by three nodes, 2026-12-27");
        assert_eq!((base.from_block, base.book_from_block), (70_877_419, 70_877_371), "the first block with the registry's code, and with the book's");
        let from = if FIXED { 70_877_371 } else { 0 };
        assert_eq!(book_at(8_453), Some(("0x3db7c505dd25361f1a66f6c5bd96b48df27f668c".to_string(), from)));
    }

    #[test]
    #[cfg(not(feature = "wire-fixture"))]
    fn a_home_that_added_base_before_it_was_listed_keeps_the_registry_it_put_in() {
        let own = |registry: [u8; 20], from_block: u64| ground(galeed_seal::ground::Ground { list: vec![record(first().id, [7; 20], 5, &[]), galeed_seal::ground::Chain { nodes: vec!["https://own.example".into()], ..galeed_seal::ground::Chain::new(crate::names::BASE, galeed_seal::ground::Standing::Earlier, registry, from_block) }], ..Default::default() });
        declare();
        let g = own([0xa7; 20], 9_000);
        let base = g.of(crate::names::BASE).expect("Base");
        assert_eq!((base.registry, base.from_block, base.nodes.clone()), ([0xa7; 20], 9_000, vec!["https://own.example".to_string()]), "victim: one whose ledger on a registry of his own is read off another one after an update");
        let reads_from = |start: &str| galeed_chain::endpoints::Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":8453,"endpoints":["https://own.example"]{start}}}]}}"#).as_bytes()).expect("a table").start(crate::names::BASE);
        assert_eq!((reads_from(r#","startBlock":9000"#), reads_from("")), (9_000, BASE_FROM_BLOCK), "read from where it began; with nothing said, from the row's; victim: one whose first entries, older than the family's registry there, read as never anchored");
        let g = own(registry_bytes(), 0);
        assert_eq!(g.of(crate::names::BASE).map(|c| (c.registry, c.from_block, c.nodes.clone())), Some((registry_bytes(), BASE_FROM_BLOCK, vec!["https://own.example".to_string()])), "on the family's registry the start left to be found is the row's, the nodes his own");
    }

    #[test]
    fn a_workdirs_recorded_book_on_a_custom_chain_is_the_book_read_for_that_chain() {
        let read = |t: &str| galeed::json::read_open(t.as_bytes()).expect("json");
        workdir_book(&read(r#"{"registry":{"address":"0x5fbdb2315678afecb367f032d93f642f64180aa3","book":"0x3DB7C505DD25361F1A66F6C5BD96B48DF27F668C","chainId":424401}}"#));
        assert_eq!(book_at(424_401), Some(("0x3db7c505dd25361f1a66f6c5bd96b48df27f668c".to_string(), 0)), "命令行记下的那一枚即这条链的继任簿");
        workdir_book(&read(r#"{"registry":{"address":"0x5fbdb2315678afecb367f032d93f642f64180aa3","book":"0x9999999999999999999999999999999999999999","chainId":10}}"#));
        assert_eq!(book_at(10).map(|(b, _)| b), galeed::literals::succession_book(10).map(|b| b.to_ascii_lowercase()), "链表里的链照取字面册");
        workdir_book(&read(r#"{"registry":{"address":"0x5fbdb2315678afecb367f032d93f642f64180aa3","chainId":424402}}"#));
        assert_eq!(book_at(424_402), None, "没记簿即没有簿");
    }

    #[test]
    fn a_chains_book_is_the_literal_on_a_listed_chain_and_the_records_own_off_it() {
        use galeed_seal::ground::{Chain, Standing};
        let listed = Chain { book: Some([0x99; 20]), ..Chain::new(crate::names::MAINNET, Standing::Write, [1; 20], 0) };
        assert_eq!(book_of(&listed), book_at(crate::names::MAINNET), "链表里的链取字面册那一行,不取记录里的");
        let custom = Chain { book: Some([0x99; 20]), ..Chain::new(424_244, Standing::Earlier, [1; 20], 0) };
        assert_eq!(book_of(&custom), Some((galeed::hexform::encode(&[0x99; 20]), 0)), "自定义链取记录里检测过的那一枚");
        assert_eq!(book_of(&Chain::new(424_244, Standing::Earlier, [1; 20], 0)), None, "自定义链没记簿即没有簿");
        assert_eq!(book_at(424_247), None, "没读过的自定义链:没有簿");
        let _ = ground(galeed_seal::ground::Ground { list: vec![Chain { book: Some([0x98; 20]), ..Chain::new(424_247, Standing::Earlier, [1; 20], 0) }], ..Default::default() });
        assert_eq!(book_at(424_247), Some((galeed::hexform::encode(&[0x98; 20]), 0)), "读过设置之后,换钥认得这条链的簿");
    }

    fn record(chain: u64, registry: [u8; 20], from_block: u64, nodes: &[&str]) -> galeed_seal::ground::Chain {
        galeed_seal::ground::Chain { nodes: nodes.iter().map(|n| n.to_string()).collect(), ..galeed_seal::ground::Chain::new(chain, galeed_seal::ground::Standing::Write, registry, from_block) }
    }

    #[test]
    #[cfg(not(feature = "wire-fixture"))]
    fn a_homes_basis_is_its_rows_and_its_nodes_its_own() {
        for p in ROWS.iter().filter(|p| !p.own_record) {
            let held = galeed_seal::ground::Ground { list: vec![record(p.id, [7; 20], 5, &["http://a.example"])], ..Default::default() };
            let g = ground(held);
            assert_eq!((g.chain_id(), g.registry(), g.from_block()), (Some(p.id), Some(registry_bytes()), p.from_block), "{}", p.id);
            assert_eq!(g.endpoints(), vec![format!("{}=http://a.example", p.id)], "节点照本家所存");
            assert_eq!(other_network(p.id, Some(&REGISTRY.to_ascii_lowercase()), Some(&p.from_block.to_string())).ok(), Some(false), "这一行的值照收");
            assert_eq!(other_network(p.id, Some("0x00000000000000000000000000000000000000a7"), None).ok(), Some(true), "别的登记合约");
            assert_eq!(other_network(p.id, Some("0x00000000000000000000000000000000000000A7"), None).ok(), Some(true), "大小写不拘的地址照判");
            assert_eq!(other_network(p.id, None, Some(&(p.from_block + 1).to_string())).ok(), Some(true), "别的起始块");
        }
        let mut two = vec![record(first().id, [7; 20], 5, &["http://a.example"])];
        two.push(galeed_seal::ground::Chain { nodes: vec!["http://b.example".into()], ..galeed_seal::ground::Chain::new(31337, galeed_seal::ground::Standing::Earlier, [8; 20], 6) });
        two.push(galeed_seal::ground::Chain::new(crate::names::OP_MAINNET, galeed_seal::ground::Standing::Earlier, [9; 20], 1));
        let g = ground(galeed_seal::ground::Ground { list: two, ..Default::default() });
        assert_eq!(g.chains(), vec![first().id, 31337, crate::names::OP_MAINNET], "链表外的链不抹");
        let custom = g.of(31337).expect("自定义链");
        assert_eq!((custom.registry, custom.from_block, custom.nodes.clone()), ([8; 20], 6, vec!["http://b.example".to_string()]), "链表外的链取记录自己的那几格");
        let op = g.of(crate::names::OP_MAINNET).expect("OP");
        assert_eq!((op.registry, op.from_block), (registry_bytes(), OP_MAINNET_ROW.from_block), "链表里的链照施产品钉的值");
        let alone = ground(galeed_seal::ground::Ground { list: vec![record(31337, [7; 20], 5, &[])], ..Default::default() });
        assert_eq!((alone.chain_id(), alone.registry(), alone.from_block()), (Some(31337), Some([7; 20]), 5), "链表外的写入链照记录读");
        let flag = |r: Result<bool, crate::cmd::Misuse>| r.err().map(|m| m.subject.spelled());
        for bad in ["not a number", "9007199254740992", "07", ""] {
            assert_eq!(flag(other_network(first().id, None, Some(bad))), Some("--start-block".to_string()), "{bad:?}");
        }
        for bad in ["0xa7", "5fbdb2315678afecb367f032d93f642f64180aa3", ""] {
            assert_eq!(flag(other_network(first().id, Some(bad), None)), Some("--registry".to_string()), "{bad:?}");
        }
    }

    #[test]
    fn an_old_flat_settings_file_with_a_listed_chain_and_no_registry_keeps_its_chain() {
        let read = |t: &str| ground_of(&galeed::json::read_open(t.as_bytes()).expect("json"));
        for p in &ROWS {
            let g = read(&format!(r#"{{"chainId":{},"endpoints":["{}=https://a.example"],"fromBlock":0}}"#, p.id, p.id));
            assert_eq!(g.chain_id(), Some(p.id), "旧形缺登记合约一格,照链表补出写入链:{}", p.id);
            assert_eq!(g.registry(), Some(registry_bytes()), "补的是产品钉的登记合约");
            assert_eq!(g.endpoints(), vec![format!("{}=https://a.example", p.id)], "手设的节点留着");
            let with = read(&format!(r#"{{"chainId":{},"registry":"0x{}","fromBlock":3}}"#, p.id, "22".repeat(20)));
            assert_eq!(with.chain_id(), Some(p.id), "旧形两格都在照读");
        }
        assert_eq!(read(r#"{"chainId":31337,"fromBlock":0}"#).chain_id(), None, "链表外的链号不补");
        assert_eq!(read(r#"{"endpoints":[]}"#).chain_id(), None, "没链号的家照旧没链");
        let bad = read(r#"{"chainId":1,"registry":"0x12"}"#);
        assert_eq!(bad.chain_id(), None, "登记合约一格在而不成形,不替它补");
        let new = read(&format!(r#"{{"chains":[{{"chainId":{},"fromBlock":0,"registry":"0x{}","standing":"write"}}]}}"#, first().id, "33".repeat(20)));
        assert_eq!(new.chain_id(), Some(first().id), "新形照读");
    }

    #[test]
    #[cfg(feature = "wire-fixture")]
    fn a_wire_fixture_build_reads_the_basis_as_written() {
        let held = galeed_seal::ground::Ground { list: vec![record(31337, [7; 20], 5, &[])], ..Default::default() };
        assert_eq!(ground(held.clone()), held);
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

#[cfg(test)]
mod kept_tests {
    use super::*;

    #[test]
    fn a_chain_the_home_keeps_is_judged_by_its_own_record() {
        let own = galeed_seal::ground::Chain::new(31_337, galeed_seal::ground::Standing::Write, [0xa1; 20], 7);
        let kept = [own];
        let mine = galeed::hexform::encode(&[0xa1; 20]);
        assert_eq!(other_network_kept(31_337, Some(&mine), Some("7"), &kept).ok(), Some(false), "its own registry and start");
        assert_eq!(other_network_kept(31_337, None, None, &kept).ok(), Some(false));
        let another = galeed::hexform::encode(&[0xa2; 20]);
        assert_eq!(other_network_kept(31_337, Some(&another), None, &kept).ok(), Some(FIXED), "another registry on the kept chain");
        assert_eq!(other_network_kept(31_337, None, Some("8"), &kept).ok(), Some(FIXED), "another start on the kept chain");
        assert!(!FIXED || other_network_kept(31_337, Some("0xa1"), None, &kept).is_err(), "a registry not in form is misuse");
        assert_eq!(other_network_kept(first().id, Some(&mine), None, &kept).ok(), other_network(first().id, Some(&mine), None).ok(), "a chain the home does not keep: the table's judgment");
    }

    #[test]
    fn every_preset_chain_reads_each_kind_of_log_from_its_contracts_first_block_and_never_from_block_zero() {
        if !FIXED {
            return;
        }
        declare();
        let eps = galeed_chain::endpoints::Endpoints::empty();
        let reg: [u8; 20] = galeed::hexform::decode(REGISTRY).unwrap().try_into().unwrap();
        let index_start = [(1u64, 26_087_229u64), (11_155_111, 11_715_660), (10, 157_735_914), (8_453, 52_140_621)];
        for p in &ROWS {
            let book: [u8; 20] = galeed::hexform::decode(&p.book().expect("each preset chain has a succession book")).unwrap().try_into().unwrap();
            let (at_registry, at_book, by_event) = (galeed_chain::logs::read_floor(&eps, p.id, &[reg]), galeed_chain::logs::read_floor(&eps, p.id, &[book]), galeed_chain::logs::read_floor(&eps, p.id, &[]));
            assert_eq!((at_registry, at_book, by_event), (p.from_block, p.book_from_block, p.from_block), "chain {}: registry, book and by-event reads", p.id);
            assert!(at_registry > 0 && at_book > 0 && by_event > 0, "victim: a read from block 0 on chain {} refused whole by a log index node", p.id);
            let (_, start) = index_start.iter().find(|(c, _)| *c == p.id).copied().unwrap();
            assert!(by_event >= start, "chain {}: a read by event alone starts inside the log index", p.id);
        }
        assert!(MAINNET_BOOK_FROM_BLOCK < MAINNET_FROM_BLOCK && OP_MAINNET_BOOK_FROM_BLOCK < OP_MAINNET_FROM_BLOCK && BASE_BOOK_FROM_BLOCK < BASE_FROM_BLOCK, "the book is older than the registry on mainnet, OP and Base: its reads start at its own block");
    }
}
