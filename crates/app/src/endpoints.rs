use galeed::json::{self, Value};
use galeed_chain::endpoints::{self as a5, Endpoints};
use std::path::Path;

pub const SECTION: &str = "endpoints";

pub const OTHER_CHAIN: &str = "endpoints.other-chain";

pub const SAMPLE_ENDPOINT: &str = galeed_cli::chain::SAMPLE_NODE;

pub fn home_chain(data: &Path, addr: &str) -> Option<u64> {
    if let Some(home) = family(data, addr) {
        let s = crate::settings::Settings::read(&home).ok()?;
        return settings_chain(&home, &s);
    }
    galeed_cli::chain::workdir_chain(data, addr).or_else(|| (!galeed_cli::chain::FIXED).then(|| galeed_cli::chain::first().id))
}

fn taken_on_open(home: &crate::home::Home) -> Option<u64> {
    let reg = crate::register::read().ok()??;
    let (row, _) = crate::identity::owner_of(&reg, home.root())?;
    match row.network_now()? {
        crate::deploy::Network::Known(d) => Some(d.chain_id),
        crate::deploy::Network::Custom(c) => Some(c.chain_id).filter(|c| galeed_cli::chain::row(*c).is_some()),
    }
}

fn settings_chain(home: &crate::home::Home, s: &crate::settings::Settings) -> Option<u64> {
    let bare = s.chain_id.is_none() && s.registry.is_none() && s.endpoints.is_empty();
    if bare { taken_on_open(home) } else { s.chain_id }
}

fn one_listed_chain(chains: &[u64]) -> bool {
    matches!(chains, [c] if galeed_cli::chain::row(*c).is_some())
}

pub fn table(chain: u64, endpoints: &[String], start: Option<u64>) -> Value {
    let mut row = vec![
        (a5::KEY_CHAIN_ID.to_string(), Value::Int(chain)),
        (a5::KEY_ENDPOINTS.to_string(), Value::Arr(endpoints.iter().map(|e| Value::Str(e.clone())).collect())),
    ];
    if let Some(n) = start {
        row.push((a5::KEY_START_BLOCK.to_string(), Value::Int(n)));
    }
    Value::Obj(vec![(a5::KEY_CHAINS.to_string(), Value::Arr(vec![Value::Obj(row)])), (a5::KEY_FORMAT.to_string(), Value::Int(a5::FORMAT_VERSION))])
}

pub fn sample() -> Value {
    table(galeed_cli::chain::first().id, &[SAMPLE_ENDPOINT.to_string()], None)
}

fn family(data: &Path, addr: &str) -> Option<crate::home::Home> {
    family_home(data, addr)
}

pub fn family_home(data: &Path, addr: &str) -> Option<crate::home::Home> {
    let dir = galeed_store::local::seat_dir(data, addr)??;
    crate::home::Home::open(dir).ok()
}

fn family_table(s: &crate::settings::Settings) -> Option<Value> {
    let chain = s.chain_id?;
    let eps: Vec<String> = s.endpoints.iter().filter_map(|e| galeed_chain::rpc::endpoint_spec(e).ok()).filter(|(c, _)| *c == chain).map(|(_, u)| u).collect();
    (!eps.is_empty()).then(|| table(chain, &eps, (s.from_block > 0).then_some(s.from_block)))
}

pub fn read(data: &Path, addr: &str) -> Option<Value> {
    if let Some(home) = family(data, addr) {
        let s = crate::settings::Settings::read(&home).ok()?;
        galeed_chain::action::take_asks_cap(s.log_asks());
        return family_table(&s);
    }
    galeed_chain::action::take_asks_cap(galeed_chain::action::ASKS_DEFAULT);
    galeed_store::identity::read_settings(data, addr).ok()?.get(SECTION).cloned()
}

pub fn load(data: &Path, addr: &str) -> Result<Endpoints, &'static str> {
    if let Some(s) = family(data, addr).and_then(|home| crate::settings::Settings::read(&home).ok()) {
        if s.endpoints.iter().filter_map(|e| galeed_chain::rpc::endpoint_spec(e).ok()).any(|(c, _)| Some(c) != s.chain_id) {
            return Err(OTHER_CHAIN);
        }
    }
    let v = read(data, addr).ok_or(NO_SECTION)?;
    let table = Endpoints::from_json(&json::canonical(&v).map_err(|_| BAD_SHAPE)?).map_err(|_| BAD_SHAPE)?;
    if !one_listed_chain(&table.chain_ids()) {
        return Err(OTHER_CHAIN);
    }
    Ok(table)
}

pub const NO_SECTION: &str = "endpoints.none";
pub const BAD_SHAPE: &str = "endpoints.shape";
pub const NO_CHAIN: &str = "endpoints.no-chain";

pub fn write(data: &Path, addr: &str, section: &Value) -> Result<(), String> {
    let table = checked(section)?;
    if let Some(home) = family(data, addr) {
        let mut st = crate::settings::Settings::read(&home).map_err(|f| f.said().to_string())?;
        into_family(&mut st, &table, section);
        return st.write(&home).map_err(|f| f.said().to_string());
    }
    let current = galeed_store::identity::read_settings(data, addr).map_err(|e| e.kind().to_string())?;
    let Value::Obj(mut members) = current else { return Err(galeed_store::places::SETTINGS.to_string()) };
    members.retain(|(k, _)| k != SECTION);
    members.push((SECTION.to_string(), section.clone()));
    members.sort_by(|a, b| a.0.cmp(&b.0));
    let at = galeed_store::places::settings_path(data, addr).ok_or_else(|| addr.to_string())?;
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(members)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub enum Kept {
    Home(crate::home::Home, crate::settings::Settings),
    Dir(std::path::PathBuf, Option<Vec<u8>>),
}

pub fn keep(data: &Path, addr: &str) -> Result<Kept, String> {
    if let Some(home) = family(data, addr) {
        let s = crate::settings::Settings::read(&home).map_err(|f| f.said().to_string())?;
        return Ok(Kept::Home(home, s));
    }
    let at = galeed_store::places::settings_path(data, addr).ok_or_else(|| addr.to_string())?;
    let bytes = galeed_store::local::read_opt(&at).map_err(|e| e.to_string())?;
    Ok(Kept::Dir(at, bytes))
}

impl Kept {
    pub fn put_back(self) -> Result<(), String> {
        match self {
            Kept::Home(home, s) => s.write(&home).map_err(|f| f.said().to_string()),
            Kept::Dir(at, Some(bytes)) => galeed_store::local::write(&at, &bytes).map_err(|e| e.to_string()),
            Kept::Dir(at, None) => match galeed_store::local::remove_file(&at) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            },
        }
    }
}

pub fn checked(section: &Value) -> Result<Endpoints, String> {
    let table = Endpoints::from_json(&json::canonical(section).map_err(|_| BAD_SHAPE.to_string())?).map_err(|_| BAD_SHAPE.to_string())?;
    if !one_listed_chain(&table.chain_ids()) {
        return Err(OTHER_CHAIN.to_string());
    }
    if let Some(why) = table.chain_ids().iter().flat_map(|c| table.of(*c).iter()).find_map(|e| galeed_chain::body::url_of(e).err()) {
        return Err(why.to_string());
    }
    Ok(table)
}

pub fn into_family(st: &mut crate::settings::Settings, table: &Endpoints, section: &Value) {
    let chain = table.chain_ids().first().copied().unwrap_or(0);
    st.endpoints = table.of(chain).iter().map(|e| format!("{chain}={e}")).collect();
    st.chain_id = Some(chain);
    st.from_block = start_of(section).unwrap_or(0);
    st.network = None;
}

fn start_of(section: &Value) -> Option<u64> {
    match section.get(a5::KEY_CHAINS) {
        Some(Value::Arr(rows)) => match rows.first()?.get(a5::KEY_START_BLOCK) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

pub fn seed(data: &Path, addr: &str) -> bool {
    if family(data, addr).is_some() || read(data, addr).is_some() {
        return false;
    }
    write(data, addr, &sample()).is_ok()
}



pub const SEP: &str = ",";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wire {
    pub endpoint: String,
    pub chain_id: u64,
    pub registry: String,
    start: Option<u64>,
    tape: Vec<(String, String)>,
}

impl Wire {
    pub fn with_tape(self, endpoint: String, start: Option<u64>, tape: Vec<(String, String)>) -> Wire {
        Wire { endpoint, tape, start: start.or(self.start), ..self }
    }

    pub fn with_kits(mut self, kits: Option<String>) -> Wire {
        if let Some(k) = kits {
            self.tape.push((galeed_cli::names::O_KITS.to_string(), k));
        }
        self
    }

    pub fn tape(&self) -> &[(String, String)] {
        &self.tape
    }

    pub fn start(&self) -> Option<u64> {
        self.start
    }

    pub fn of_nodes(chain_id: u64, nodes: &[&str]) -> Wire {
        Wire { endpoint: nodes.join(SEP), chain_id, registry: String::new(), start: None, tape: Vec::new() }
    }

    pub fn with_registry(self, registry: impl Into<String>) -> Wire {
        Wire { registry: registry.into(), ..self }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub endpoint: String,
    pub chain_id: u64,
    pub registry: String,
}

fn row_of(data: &Path, addr: &str, chain: u64) -> Option<(u64, Vec<String>, Option<u64>)> {
    let v = read(data, addr)?;
    let Some(Value::Arr(chains)) = v.get(a5::KEY_CHAINS) else { return None };
    let other = chains.iter().find(|c| !matches!(c.get(a5::KEY_CHAIN_ID), Some(Value::Int(n)) if galeed_cli::chain::row(*n).is_some()));
    let row = other.or_else(|| chains.iter().find(|c| chain == 0 || matches!(c.get(a5::KEY_CHAIN_ID), Some(Value::Int(n)) if *n == chain)))?;
    let Some(Value::Int(chain_id)) = row.get(a5::KEY_CHAIN_ID) else { return None };
    let eps: Vec<String> = match row.get(a5::KEY_ENDPOINTS) {
        Some(Value::Arr(eps)) => eps.iter().filter_map(|e| e.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    let start = match row.get(a5::KEY_START_BLOCK) {
        _ if galeed_cli::chain::FIXED => galeed_cli::chain::row(*chain_id).map(|p| p.from_block).filter(|n| *n > 0),
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    Some((*chain_id, eps, start))
}

pub fn wire(data: &Path, addr: &str, chain: Option<u64>) -> Option<Wire> {
    let (chain_id, eps, start) = row_of(data, addr, chain.unwrap_or(0))?;
    (!eps.is_empty()).then(|| Wire { endpoint: eps.join(SEP), chain_id, registry: String::new(), start, tape: Vec::new() })
}

pub fn line(data: &Path, addr: &str, chain: u64, registry: &str) -> Wire {
    match row_of(data, addr, chain) {
        Some((chain_id, eps, start)) => Wire { endpoint: eps.join(SEP), chain_id, registry: registry.to_string(), start, tape: Vec::new() },
        None => Wire { endpoint: String::new(), chain_id: chain, registry: registry.to_string(), start: None, tape: Vec::new() },
    }
}

pub fn given(data: &Path, addr: &str, typed: &Typed) -> Wire {
    let row = row_of(data, addr, typed.chain_id).filter(|(c, _, _)| *c == typed.chain_id);
    let endpoint = match typed.endpoint.trim() {
        "" => row.as_ref().map(|(_, eps, _)| eps.join(SEP)).unwrap_or_default(),
        e => e.to_string(),
    };
    Wire { endpoint, chain_id: typed.chain_id, registry: typed.registry.clone(), start: row.and_then(|(_, _, s)| s), tape: Vec::new() }
}

pub fn door(typed: &Typed, start: Option<u64>) -> Wire {
    Wire { endpoint: typed.endpoint.clone(), chain_id: typed.chain_id, registry: typed.registry.clone(), start, tape: Vec::new() }
}

pub fn unset(chain: u64) -> Wire {
    Wire { endpoint: String::new(), chain_id: chain, registry: String::new(), start: None, tape: Vec::new() }
}

pub const R_NO_NODES: &str = "endpoints-none";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub rpcs: Vec<String>,
    pub start: Option<u64>,
    pub tape: Vec<(String, String)>,
}

pub fn account_line(data: &Path, account: &str, named: &Named) -> Result<Wire, String> {
    let registry = account_registry(data, account, "")?;
    let w = if named.rpcs.is_empty() {
        let own = wire(data, account, None).ok_or_else(|| R_NO_NODES.to_string())?;
        let endpoint = own.endpoint.clone();
        if named.tape.is_empty() { own } else { own.with_tape(endpoint, None, named.tape.clone()) }
    } else {
        wire(data, account, None).unwrap_or_else(|| unset(home_chain(data, account).unwrap_or(0))).with_tape(named.rpcs.join(SEP), named.start, named.tape.clone())
    };
    Ok(w.with_registry(registry))
}

pub fn account_registry(data: &Path, account: &str, over: &str) -> Result<String, String> {
    if !over.trim().is_empty() {
        return Ok(over.trim().to_string());
    }
    Ok(registry_read(data, account)?.map(|(_, r)| r).unwrap_or_default())
}

pub fn press_line(data: &Path, account: &str, chain: u64, over: &str) -> Result<Wire, String> {
    Ok(line(data, account, chain, &account_registry(data, account, over)?))
}

pub fn read_line(data: &Path, account: &str, chain: u64) -> Wire {
    press_line(data, account, chain, "").unwrap_or_else(|_| line(data, account, chain, ""))
}

pub fn seat_line(data: &Path, account: &str) -> Wire {
    read_line(data, account, 0)
}

pub fn listed(data: &Path, addr: &str) -> Vec<(u64, Vec<String>)> {
    let Some(v) = read(data, addr) else { return Vec::new() };
    let Some(Value::Arr(chains)) = v.get(a5::KEY_CHAINS) else { return Vec::new() };
    chains
        .iter()
        .filter_map(|c| {
            let id = match c.get(a5::KEY_CHAIN_ID) {
                Some(Value::Int(n)) => *n,
                _ => return None,
            };
            let Some(Value::Arr(eps)) = c.get(a5::KEY_ENDPOINTS) else { return None };
            Some((id, eps.iter().filter_map(|e| e.as_str().map(str::to_string)).collect()))
        })
        .collect()
}

pub const REGISTRY_SECTION: &str = "registry";

pub const R_SETTINGS_UNREAD: &str = "settings-unread";
pub const K_REG_CHAIN: &str = "chainId";
pub const K_REG_ADDRESS: &str = "address";

pub const SAMPLE_REGISTRY: &str = galeed_cli::chain::REGISTRY;

pub fn registry_read(data: &Path, addr: &str) -> Result<Option<(u64, String)>, String> {
    registry_or_refuse(data, addr)
}


fn registry_or_refuse(data: &Path, addr: &str) -> Result<Option<(u64, String)>, String> {
    let saved = saved_registry(data, addr)?;
    Ok(if galeed_cli::chain::FIXED { saved.map(|(chain, _)| (chain, crate::amanah::canon_addr(galeed_cli::chain::REGISTRY))) } else { saved })
}

fn saved_registry(data: &Path, addr: &str) -> Result<Option<(u64, String)>, String> {
    let unread = || crate::endpoints::R_SETTINGS_UNREAD.to_string();
    let sample = |chain: Option<u64>| {
        let a = crate::amanah::canon_addr(SAMPLE_REGISTRY);
        chain.filter(|_| galeed::hexform::is_hex20(&a)).map(|c| (c, a))
    };
    match galeed_store::local::seat_dir(data, addr) {
        Some(None) => Err(unread()),
        Some(Some(dir)) => {
            let home = crate::home::Home::open(dir).map_err(|_| unread())?;
            let st = crate::settings::Settings::read(&home).map_err(|_| unread())?;
            Ok(match (st.registry, settings_chain(&home, &st)) {
                (Some(a), Some(c)) => Some((c, a.hex())),
                (Some(a), None) if !galeed_cli::chain::FIXED => Some((galeed_cli::chain::first().id, a.hex())),
                (_, chain) => sample(chain),
            })
        }
        None => {
            let settings = match galeed_store::identity::read_settings(data, addr) {
                Ok(v) => v,
                Err(_) if !galeed_store::places::settings_path(data, addr).is_some_and(|p| galeed_store::local::exists(&p)) => return Ok(None),
                Err(_) => return Err(unread()),
            };
            let Some(v) = settings.get(REGISTRY_SECTION).cloned() else { return Ok(sample(home_chain(data, addr))) };
            let chain = match v.get(K_REG_CHAIN) {
                Some(Value::Int(n)) => *n,
                _ => return Err(unread()),
            };
            let a = crate::amanah::canon_addr(v.get(K_REG_ADDRESS).and_then(Value::as_str).ok_or_else(unread)?);
            if galeed::hexform::is_hex20(&a) {
                Ok(Some((chain, a)))
            } else {
                Err(unread())
            }
        }
    }
}

pub fn registry(data: &Path, addr: &str) -> Option<(u64, String)> {
    registry_read(data, addr).ok().flatten()
}

pub fn carry(data: &Path, from: &str, to: &str) -> Result<(), String> {
    if let (Some(old), Some(new)) = (family(data, from), family(data, to)) {
        let was = crate::settings::Settings::read(&old).map_err(|f| f.said().to_string())?;
        let mut st = crate::settings::Settings::read(&new).map_err(|f| f.said().to_string())?;
        if !was.endpoints.is_empty() {
            (st.endpoints, st.from_block, st.network) = (was.endpoints.clone(), was.from_block, was.network.clone());
        }
        if was.registry.is_some() {
            (st.registry, st.chain_id) = (was.registry, was.chain_id);
        }
        return st.write(&new).map_err(|f| f.said().to_string());
    }
    let old = galeed_store::identity::read_settings(data, from).map_err(|e| e.kind().to_string())?;
    let current = galeed_store::identity::read_settings(data, to).map_err(|e| e.kind().to_string())?;
    let Value::Obj(mut members) = current else { return Err(galeed_store::places::SETTINGS.to_string()) };
    for k in [SECTION, REGISTRY_SECTION] {
        if let Some(v) = old.get(k) {
            members.retain(|(x, _)| x != k);
            members.push((k.to_string(), v.clone()));
        }
    }
    members.sort_by(|a, b| a.0.cmp(&b.0));
    let at = galeed_store::places::settings_path(data, to).ok_or_else(|| to.to_string())?;
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(members)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub const R_REG_SHAPE: &str = "registry-shape";
pub const R_REG_NO_NODE: &str = "registry-no-node";
pub const R_REG_CHECK: &str = "registry-check";

const R_SETTINGS_IO: &str = "io";

pub fn registry_code_checked(data: &Path, addr: &str, chain: u64, registry: &[u8; 20]) -> Result<Value, (&'static str, Value)> {
    registry_code_checked_over(data, addr, chain, registry, None)
}

pub fn registry_code_checked_over(data: &Path, addr: &str, chain: u64, registry: &[u8; 20], over: Option<&Wire>) -> Result<Value, (&'static str, Value)> {
    let want: [u8; 32] = galeed::literals::datum_text(galeed::literals::DATA_REGISTRY_CODE_HASH)
        .and_then(|h| galeed::hexform::decode_form(&h).try_into().ok())
        .ok_or((R_REG_SHAPE, Value::Null))?;
    if galeed_chain::nodes::undeployed(chain, &galeed::hexform::encode(registry)) {
        return Err((galeed_chain::logs::UNDEPLOYED, Value::Int(chain)));
    }
    let w = match over {
        Some(w) => w.clone(),
        None => wire(data, addr, Some(chain)).ok_or((R_REG_NO_NODE, Value::Int(chain)))?,
    };
    let net = crate::publish::net_for(&w).map_err(|_| (R_REG_NO_NODE, Value::Int(chain)))?;
    let table = net.endpoints(&[chain]).map_err(|_| (R_REG_NO_NODE, Value::Int(chain)))?;
    let check = galeed_anchor::codehash::verify(&net.wire, &table, chain, registry, &want);
    if !check.ok() {
        return Err((R_REG_CHECK, check.face()));
    }
    Ok(check.face())
}

pub fn save_registry(data: &Path, addr: &str, chain: u64, address: &str, over: Option<&Wire>) -> Result<Value, (&'static str, Value)> {
    if galeed_cli::chain::row(chain).is_none() || home_chain(data, addr).is_some_and(|c| c != chain) {
        return Err((OTHER_CHAIN, Value::Int(chain)));
    }
    let a = crate::amanah::canon_addr(address);
    let bytes: [u8; 20] = galeed::hexform::is_hex20(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten().ok_or((R_REG_SHAPE, Value::Null))?;
    let check = registry_code_checked_over(data, addr, chain, &bytes, over)?;
    if let Some(home) = family(data, addr) {
        let mut st = crate::settings::Settings::read(&home).map_err(|f| (R_SETTINGS_IO, Value::Str(f.said().to_string())))?;
        (st.registry, st.chain_id) = (Some(crate::key::Address(bytes)), Some(chain));
        st.write(&home).map_err(|f| (R_SETTINGS_IO, Value::Str(f.said().to_string())))?;
        crate::desk_trace::mark(galeed::marks::Feature::J3);
        return Ok(check);
    }
    let current = galeed_store::identity::read_settings(data, addr).map_err(|e| (R_SETTINGS_IO, Value::Str(e.kind().to_string())))?;
    let Value::Obj(mut members) = current else { return Err((R_REG_SHAPE, Value::Null)) };
    members.retain(|(k, _)| k != REGISTRY_SECTION);
    members.push((REGISTRY_SECTION.to_string(), Value::Obj(vec![(K_REG_ADDRESS.to_string(), Value::Str(a)), (K_REG_CHAIN.to_string(), Value::Int(chain))])));
    members.sort_by(|x, y| x.0.cmp(&y.0));
    let at = galeed_store::places::settings_path(data, addr).ok_or((R_REG_SHAPE, Value::Null))?;
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(members)).map_err(|t| (R_REG_SHAPE, Value::Str(t.name().to_string())))?).map_err(|e| (R_REG_SHAPE, Value::Str(e.to_string())))?;
    crate::desk_trace::mark(galeed::marks::Feature::J3);
    Ok(check)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAIN: u64 = galeed_cli::chain::ROWS[0].id;

    #[test]
    fn a_press_line_carries_the_accounts_registry() {
        let d = tmp("press-line");
        let addr = "0x2222222222222222222222222222222222222222";
        let saved = account_registry(&d, addr, "").unwrap();
        let w = press_line(&d, addr, CHAIN, "").unwrap();
        assert_eq!(w.registry, saved, "the account's own registry, as `account_line` carries it");
        let typed = "0x00000000000000000000000000000000000000ab";
        assert_eq!(press_line(&d, addr, CHAIN, typed).unwrap().registry, typed, "a registry named by hand is an explicit override");
        assert!(w.endpoint.is_empty(), "no node table: a line with no endpoint, refused where it opens");
        let named = press_line(&d, addr, CHAIN, typed).unwrap();
        let blank = crate::publish::Wire { registry: String::new(), ..w.clone() };
        assert_eq!(crate::exit::of(&blank).or_registry(typed).registry, typed, "a line handed in with no registry reads the saved one");
        assert_eq!(crate::exit::of(&named).or_registry("0x01").registry, typed, "a line naming one keeps it");
    }

    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-eps-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    const A: &str = "0x1111111111111111111111111111111111111111";

    #[test]
    fn the_sample_lands_once_and_never_overwrites_what_the_user_changed() {
        let d = tmp("seed");
        galeed_store::identity::bed(&d, A).unwrap();
        assert!(read(&d, A).is_none(), "还没走过网络那一步即没有这一节");
        assert!(seed(&d, A), "头一次落得下");
        assert!(!seed(&d, A), "已有一节即不动");
        let mine = table(CHAIN, &["http://example.test:8545/".to_string()], None);
        write(&d, A, &mine).unwrap();
        assert!(!seed(&d, A));
        assert_eq!(read(&d, A), Some(mine));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_line_from_the_table_carries_its_start_block() {
        let d = tmp("start");
        galeed_store::identity::bed(&d, A).unwrap();
        write(&d, A, &table(CHAIN, &["https://a.example".to_string(), "https://b.example".to_string()], Some(9_000_000))).unwrap();
        let start = if galeed_cli::chain::FIXED { Some(galeed_cli::chain::ROWS[0].from_block).filter(|n| *n > 0) } else { Some(9_000_000) };
        let w = wire(&d, A, None).unwrap();
        assert_eq!((w.chain_id, w.start(), w.endpoint.as_str()), (CHAIN, start, "https://a.example,https://b.example"));
        assert_eq!(crate::audit::wire_of(&d, A).and_then(|w| w.start()), start, "自审计与出口闸那条线带起点块");
        let typed = |endpoint: &str| Typed { endpoint: endpoint.to_string(), chain_id: CHAIN, registry: "0xr".to_string() };
        let g = given(&d, A, &typed("https://c.example"));
        assert_eq!((g.endpoint.as_str(), g.start(), g.registry.as_str()), ("https://c.example", start, "0xr"), "手填端点照用,起点块取表上那一行");
        assert_eq!(given(&d, A, &typed("")).endpoint, "https://a.example,https://b.example", "端点格空即取表上的端点");
        assert_eq!(line(&d, A, CHAIN, "0xr").start(), start);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_section_whose_shape_a5_refuses_never_lands() {
        let d = tmp("shape");
        galeed_store::identity::bed(&d, A).unwrap();
        let mut refused = 0;
        for bad in [Value::Obj(vec![]), Value::Str("不是表".into()), Value::Arr(vec![])] {
            if write(&d, A, &bad).is_err() {
                refused += 1;
            }
        }
        assert_eq!(refused, 3, "这三形 A5 都拒");
        assert!(read(&d, A).is_none(), "拒掉的那几份一份也没落盘");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_four_keys_beside_it_are_left_alone() {
        let d = tmp("beside");
        galeed_store::identity::bed(&d, A).unwrap();
        let before = galeed_store::settings::read(&d, A).unwrap();
        write(&d, A, &sample()).unwrap();
        assert_eq!(galeed_store::settings::read(&d, A).unwrap(), before, "本席那四键一格没动");
        assert_eq!(listed(&d, A), vec![(CHAIN, vec![SAMPLE_ENDPOINT.to_string()])]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_section_and_a_bad_one_answer_different_things() {
        let d = tmp("load");
        galeed_store::identity::bed(&d, A).unwrap();
        assert_eq!(load(&d, A).err(), Some(NO_SECTION));
        write(&d, A, &sample()).unwrap();
        assert!(load(&d, A).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_table_naming_another_chain_is_refused_by_name() {
        let d = tmp("other");
        galeed_store::identity::bed(&d, A).unwrap();
        let row = |chain: u64| Value::Obj(vec![(a5::KEY_CHAIN_ID.to_string(), Value::Int(chain)), (a5::KEY_ENDPOINTS.to_string(), Value::Arr(vec![Value::Str("http://127.0.0.1:8545/".into())]))]);
        let of = |rows: Vec<Value>| Value::Obj(vec![(a5::KEY_CHAINS.to_string(), Value::Arr(rows)), (a5::KEY_FORMAT.to_string(), Value::Int(a5::FORMAT_VERSION))]);
        for bad in [of(vec![row(5)]), of(vec![row(CHAIN), row(31337)])] {
            assert_eq!(write(&d, A, &bad), Err(OTHER_CHAIN.to_string()), "别的链写不进去");
        }
        assert!(read(&d, A).is_none(), "拒掉的一份也没落盘");
        for old in [of(vec![row(31337)]), of(vec![row(CHAIN), row(31337)])] {
            let mut members = match galeed_store::identity::read_settings(&d, A).unwrap() { Value::Obj(m) => m, _ => unreachable!() };
            members.retain(|(k, _)| k != SECTION);
            members.push((SECTION.to_string(), old));
            members.sort_by(|a, b| a.0.cmp(&b.0));
            galeed_store::local::write(&galeed_store::places::settings_path(&d, A).unwrap(), &json::canonical(&Value::Obj(members)).unwrap()).unwrap();
            assert_eq!(load(&d, A).err(), Some(OTHER_CHAIN));
            let w = line(&d, A, CHAIN, "");
            assert_eq!(crate::publish::line_args(&w).err().as_deref(), Some(OTHER_CHAIN), "开线处具名拒");
        }
        assert_eq!(save_registry(&d, A, 5, "0x00000000000000000000000000000000000000aa", None).err().map(|(w, _)| w), Some(OTHER_CHAIN));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_table_on_any_row_of_the_chains_is_the_seats_chain() {
        for p in &galeed_cli::chain::ROWS {
            let d = tmp(&format!("row-{}", p.id));
            galeed_store::identity::bed(&d, A).unwrap();
            write(&d, A, &table(p.id, &["https://a.example".to_string()], None)).unwrap();
            assert_eq!(home_chain(&d, A), Some(p.id));
            let w = wire(&d, A, None).unwrap();
            let start = if galeed_cli::chain::FIXED { Some(p.from_block).filter(|n| *n > 0) } else { None };
            assert_eq!((w.chain_id, w.start()), (p.id, start), "{}", p.id);
            assert!(crate::publish::line_args(&line(&d, A, p.id, "0xr")).is_ok(), "{}", p.id);
            assert_eq!(registry_read(&d, A).unwrap().map(|(c, _)| c), Some(p.id), "{}", p.id);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
