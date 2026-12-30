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
        crate::deploy::Network::Custom(c) => Some(c.chain_id),
    }
}

fn settings_chain(home: &crate::home::Home, s: &crate::settings::Settings) -> Option<u64> {
    if s.bare() { taken_on_open(home) } else { s.chain_id() }
}

fn one_chain(chains: &[u64]) -> bool {
    chains.len() == 1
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
    s.chain_id()?;
    let rows: Vec<Value> = s
        .ground()
        .chains()
        .into_iter()
        .filter_map(|chain| s.chain(chain))
        .filter(|c| !c.nodes.is_empty())
        .map(|c| {
            let mut row = vec![
                (a5::KEY_CHAIN_ID.to_string(), Value::Int(c.chain_id)),
                (a5::KEY_ENDPOINTS.to_string(), Value::Arr(c.nodes.iter().map(|e| Value::Str(e.clone())).collect())),
            ];
            if c.from_block > 0 {
                row.push((a5::KEY_START_BLOCK.to_string(), Value::Int(c.from_block)));
            }
            Value::Obj(row)
        })
        .collect();
    (!rows.is_empty()).then(|| Value::Obj(vec![(a5::KEY_CHAINS.to_string(), Value::Arr(rows)), (a5::KEY_FORMAT.to_string(), Value::Int(a5::FORMAT_VERSION))]))
}

pub type Got<R> = galeed_chain::endpoints::Got<R, String>;

pub fn together<P, R>(chains: Vec<(u64, P)>, work: impl Fn(u64, P) -> Result<R, String> + Send + Sync + 'static) -> Vec<(u64, Got<R>)>
where
    P: Send + 'static,
    R: Send + 'static,
{
    let acting = galeed_cli::net::acting_now();
    let bare = galeed_cli::net::bare_now();
    let ticket = crate::desk_task::held_ticket();
    let each = chains.into_iter().map(|(c, p)| galeed_chain::endpoints::Each::new(c, p, None)).collect();
    galeed_chain::endpoints::each_chain(
        each,
        move |chain, part| {
            crate::desk_task::hold_ticket(ticket.clone());
            let _round = galeed_chain::phase::open();
            let _acting = galeed_cli::net::acting_as(acting.as_ref().map(|(d, s)| (d.as_path(), s.as_str())));
            let _bare = galeed_cli::net::bare_facts_in(bare.as_deref());
            work(chain, part)
        },
        |_, _| {},
    )
}

pub fn reader_rows(data: &Path, addr: &str) -> Vec<galeed_cli::net::Row> {
    let rows = listed(data, addr);
    if rows.len() < 2 {
        return Vec::new();
    }
    rows.into_iter().map(|(chain, nodes)| reader_row(data, addr, chain, nodes)).collect()
}

fn reader_row(data: &Path, addr: &str, chain: u64, nodes: Vec<String>) -> galeed_cli::net::Row {
    let start = row_of(data, addr, chain).filter(|r| r.0 == chain).and_then(|r| r.2);
    galeed_cli::net::Row { chain, nodes, start }
}

pub fn said_of<R>(got: &Got<R>) -> Option<String> {
    match got {
        Got::Read(_) => None,
        Got::Failed(e) => Some(e.clone()),
        Got::Late | Got::Lost => Some(crate::publish::CHAIN_UNREAD.to_string()),
    }
}

pub fn home_chains(data: &Path, addr: &str) -> Option<Vec<u64>> {
    let home = family(data, addr)?;
    let s = crate::settings::Settings::read(&home).ok()?;
    s.chain_id()?;
    Some(s.ground().chains())
}

pub fn kept_of(s: &crate::settings::Settings) -> Vec<galeed_seal::ground::Chain> {
    let g = galeed_cli::chain::ground(s.ground());
    g.chains().into_iter().filter_map(|c| g.of(c).cloned()).collect()
}

pub fn kept(data: &Path, addr: &str) -> Vec<galeed_seal::ground::Chain> {
    let root = crate::account::root_of(data, addr);
    match family(data, &root) {
        None => workdir_kept(data, &root),
        Some(home) => home_settings(&home).map(|s| kept_of(&s)).unwrap_or_default(),
    }
}

pub fn indexed(data: &Path, addr: &str) -> Vec<galeed_seal::ground::Chain> {
    let root = crate::account::root_of(data, addr);
    match family(data, &root) {
        None => workdir_kept(data, &root),
        Some(home) => home_settings(&home).map(|s| galeed_cli::chain::ground(s.ground()).list).unwrap_or_default(),
    }
}

pub fn read_by_default(data: Option<&Path>, addr: Option<&str>) {
    let list = match (data, addr) {
        (Some(d), Some(a)) => indexed(d, a),
        _ => Vec::new(),
    };
    crate::chainx::read_by_default(list);
}

pub fn indexes_of_home(data: &Path, addr: &str) -> Vec<String> {
    log_index_specs(&indexed(data, addr))
}

fn home_settings(home: &crate::home::Home) -> Option<crate::settings::Settings> {
    let Ok(mut s) = crate::settings::Settings::read(home) else { return None };
    if s.bare() {
        let owner = crate::register::read().ok().flatten().and_then(|reg| crate::identity::owner_of(&reg, home.root()));
        if let Some(n) = owner.as_ref().and_then(|(row, _)| row.network_now()) {
            let (chain, registry, from_block, nodes) = match n {
                crate::deploy::Network::Known(d) => (d.chain_id, d.registry_address(), d.from_block, d.nodes.iter().map(|u| u.to_string()).collect()),
                crate::deploy::Network::Custom(c) => (c.chain_id, c.registry, c.from_block, c.endpoints.clone()),
            };
            s.put_write(chain, registry, from_block, nodes);
        }
    }
    Some(s)
}

fn workdir_kept(data: &Path, root: &str) -> Vec<galeed_seal::ground::Chain> {
    use galeed_chain::nodes::{KEY_CHAINS, KEY_ENDPOINTS, KEY_START_BLOCK};
    let Ok(settings) = galeed_store::identity::read_settings(data, root) else { return Vec::new() };
    let Some(section) = settings.get(SECTION) else { return Vec::new() };
    let Some(chain) = galeed_cli::chain::said_chain(section) else { return Vec::new() };
    let Some(Value::Arr(rows)) = section.get(KEY_CHAINS) else { return Vec::new() };
    let Some(row) = rows.first() else { return Vec::new() };
    let nodes: Vec<String> = match row.get(KEY_ENDPOINTS) {
        Some(Value::Arr(e)) => e.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let from_block = match row.get(KEY_START_BLOCK) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    let registry = registry_read(data, root).ok().flatten().filter(|(c, _)| *c == chain).and_then(|(_, a)| galeed::hexform::decode(&a)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or_else(galeed_cli::chain::registry_bytes);
    let c = galeed_seal::ground::Chain { nodes, ..galeed_seal::ground::Chain::new(chain, galeed_seal::ground::Standing::Write, registry, from_block) };
    let mut g = galeed_cli::chain::ground(galeed_seal::ground::Ground { list: vec![c], ..galeed_seal::ground::Ground::default() });
    for c in &mut g.list {
        crate::own::seed_log_indexes(c);
    }
    g.list
}

fn in_set(set: &[u64], chains: &[u64]) -> bool {
    !chains.is_empty() && chains.iter().all(|c| set.contains(c))
}

pub fn read(data: &Path, addr: &str) -> Option<Value> {
    read_held(data, addr).map(|(v, _)| v)
}

fn read_held(data: &Path, addr: &str) -> Option<(Value, bool)> {
    read_indexed(data, addr).map(|(v, held, _)| (v, held))
}

pub fn log_index_specs(kept: &[galeed_seal::ground::Chain]) -> Vec<String> {
    kept.iter().flat_map(|c| c.log_indexes.iter().filter(|u| crate::chainx::log_index_in_use(c, u)).map(|u| format!("{}={u}", c.chain_id))).collect()
}

fn read_indexed(data: &Path, addr: &str) -> Option<(Value, bool, Vec<String>)> {
    if let Some(home) = family(data, addr) {
        let s = crate::settings::Settings::read(&home).ok()?;
        galeed_chain::action::take_asks_cap(s.log_asks());
        let indexes = indexes_of_home(data, addr);
        return family_table(&s).map(|v| (v, true, indexes));
    }
    galeed_chain::action::take_asks_cap(galeed_chain::action::ASKS_DEFAULT);
    let settings = galeed_store::identity::read_settings(data, addr).ok()?;
    galeed_cli::chain::workdir_book(&settings);
    let v = settings.get(SECTION).cloned()?;
    let own = matches!(v.get(a5::KEY_CHAINS), Some(Value::Arr(rows)) if rows.len() == 1);
    Some((v, own, indexes_of_home(data, addr)))
}

pub fn load(data: &Path, addr: &str) -> Result<Endpoints, &'static str> {
    let set = home_chains(data, addr);
    let v = read(data, addr).ok_or(NO_SECTION)?;
    let table = Endpoints::from_json(&json::canonical(&v).map_err(|_| BAD_SHAPE)?).map_err(|_| BAD_SHAPE)?;
    let held = match &set {
        Some(set) => in_set(set, &table.chain_ids()),
        None => one_chain(&table.chain_ids()),
    };
    if !held {
        return Err(OTHER_CHAIN);
    }
    Ok(table)
}

pub const NO_SECTION: &str = "endpoints.none";
pub const BAD_SHAPE: &str = "endpoints.shape";
pub const NO_CHAIN: &str = "endpoints.no-chain";

pub const CHAINS_HELD: [&str; 4] = ["tokens.page.chain", "tokens.page.set", "venue.chain.word", "venue.home.chains"];

pub fn chains_moved() {
    CHAINS_HELD.into_iter().for_each(crate::kept::forget_kind);
}

pub fn write(data: &Path, addr: &str, section: &Value) -> Result<(), String> {
    if let Some(home) = family(data, addr) {
        let st = crate::settings::Settings::read(&home).map_err(|f| f.said().to_string())?;
        checked_for(&st, section)?;
        let mut done = Ok(());
        crate::settings::Settings::amend(&home, |st| done = checked_for(st, section).map(|table| into_family(st, &table, section))).map_err(|f| f.said().to_string())?;
        chains_moved();
        return done;
    }
    checked(section)?;
    let _turn = crate::kept::changing();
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
            Kept::Home(home, s) => {
                let wrote = crate::settings::Settings::amend(&home, |now| (now.chains, now.network) = (s.chains, s.network));
                chains_moved();
                wrote.map(|_| ()).map_err(|f| f.said().to_string())
            }
            Kept::Dir(at, Some(bytes)) => galeed_store::local::write(&at, &bytes).map_err(|e| e.to_string()),
            Kept::Dir(at, None) => match galeed_store::local::remove_file(&at) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            },
        }
    }
}

pub fn typed_node(spec: &str) -> Result<crate::chainx::Endpoint, String> {
    crate::chainx::typed(spec)
}

pub fn checked(section: &Value) -> Result<Endpoints, String> {
    let table = Endpoints::from_json(&json::canonical(section).map_err(|_| BAD_SHAPE.to_string())?).map_err(|_| BAD_SHAPE.to_string())?;
    if !one_chain(&table.chain_ids()) {
        return Err(OTHER_CHAIN.to_string());
    }
    urls_checked(table)
}

fn urls_checked(table: Endpoints) -> Result<Endpoints, String> {
    if let Some(why) = table.chain_ids().iter().flat_map(|c| table.of(*c).iter()).find_map(|e| galeed_chain::body::url_of(e).err()) {
        return Err(why.to_string());
    }
    Ok(table)
}

pub fn checked_for(st: &crate::settings::Settings, section: &Value) -> Result<Endpoints, String> {
    if st.chain_id().is_none() {
        return checked(section);
    }
    let table = Endpoints::from_json(&json::canonical(section).map_err(|_| BAD_SHAPE.to_string())?).map_err(|_| BAD_SHAPE.to_string())?;
    if !matches!(table.chain_ids().as_slice(), [c] if st.chain(*c).is_some()) {
        return Err(OTHER_CHAIN.to_string());
    }
    urls_checked(table)
}

pub fn into_family(st: &mut crate::settings::Settings, table: &Endpoints, section: &Value) {
    let chain = table.chain_ids().first().copied().unwrap_or(0);
    let nodes: Vec<String> = table.of(chain).to_vec();
    if st.chain_id().is_some_and(|w| w != chain) {
        if let Some(c) = st.chain_mut(chain) {
            c.nodes = nodes;
            crate::own::mark_nodes(c);
        }
        return;
    }
    let specs: Vec<String> = nodes.iter().map(|e| format!("{chain}={e}")).collect();
    let registry = st.chain(chain).map(|c| crate::key::Address(c.registry)).unwrap_or_else(|| crate::key::Address(galeed_cli::chain::registry_bytes()));
    st.put_write_specs(chain, registry, start_of(section).unwrap_or(0), &specs);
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
    held: bool,
    also: Vec<u64>,
    more: Vec<galeed_cli::net::Row>,
    indexes: Vec<String>,
}

impl Wire {
    pub fn also(&self) -> &[u64] {
        &self.also
    }

    pub fn with_home_nodes(mut self, data: &Path, addr: &str) -> Wire {
        for (chain, nodes) in listed(data, addr) {
            if chain == self.chain_id || nodes.is_empty() || self.also.contains(&chain) {
                continue;
            }
            self.more.push(reader_row(data, addr, chain, nodes));
            self.also.push(chain);
        }
        self
    }

    pub fn reader_rows(&self) -> Vec<galeed_cli::net::Row> {
        if self.more.is_empty() {
            return Vec::new();
        }
        let own = galeed_cli::net::Row { chain: self.chain_id, nodes: self.endpoint.split(SEP).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect(), start: self.start };
        std::iter::once(own).chain(self.more.iter().cloned()).collect()
    }

    pub fn asked_on(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        (self.chain_id, &self.registry, &self.endpoint, self.start, &self.indexes).hash(h);
        for r in self.reader_rows() {
            (r.chain, r.nodes, r.start).hash(h);
        }
    }

    pub fn held(&self) -> bool {
        self.held
    }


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

    pub fn log_indexes(&self) -> &[String] {
        &self.indexes
    }

    pub fn of_nodes(chain_id: u64, nodes: &[&str]) -> Wire {
        Wire { endpoint: nodes.join(SEP), chain_id, registry: String::new(), start: None, tape: Vec::new(), held: false, also: Vec::new(), more: Vec::new(), indexes: Vec::new() }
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

fn kept_without_nodes(data: &Path, addr: &str, chain: u64) -> bool {
    home_chains(data, addr).is_some_and(|set| set.contains(&chain))
}


type RowOf = (u64, Vec<String>, Option<u64>, bool, Vec<String>);

fn row_of(data: &Path, addr: &str, chain: u64) -> Option<RowOf> {
    let (v, held, indexes) = read_indexed(data, addr)?;
    let Some(Value::Arr(chains)) = v.get(a5::KEY_CHAINS) else { return None };
    let id_of = |c: &Value| match c.get(a5::KEY_CHAIN_ID) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let unlisted = |c: &&Value| id_of(c).is_some_and(|n| galeed_cli::chain::row(n).is_none());
    let lone_unlisted = match chains.as_slice() {
        [only] => Some(only).filter(unlisted).filter(|c| id_of(c) == Some(chain) || !kept_without_nodes(data, addr, chain)),
        _ if !held => chains.iter().find(unlisted),
        _ => None,
    };
    let row = lone_unlisted.or_else(|| chains.iter().find(|c| chain == 0 || id_of(c) == Some(chain)))?;
    let Some(Value::Int(chain_id)) = row.get(a5::KEY_CHAIN_ID) else { return None };
    let eps: Vec<String> = match row.get(a5::KEY_ENDPOINTS) {
        Some(Value::Arr(eps)) => eps.iter().filter_map(|e| e.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    let start = match (row.get(a5::KEY_START_BLOCK), galeed_cli::chain::row(*chain_id)) {
        (Some(Value::Int(n)), Some(p)) if galeed_cli::chain::FIXED && p.own_record => Some(*n),
        (_, Some(p)) if galeed_cli::chain::FIXED => Some(p.from_block).filter(|n| *n > 0),
        (Some(Value::Int(n)), _) => Some(*n),
        _ => None,
    };
    Some((*chain_id, eps, start, held, indexes))
}

pub fn wire(data: &Path, addr: &str, chain: Option<u64>) -> Option<Wire> {
    let (chain_id, eps, start, held, indexes) = row_of(data, addr, chain.unwrap_or(0))?;
    (!eps.is_empty()).then(|| Wire { endpoint: eps.join(SEP), chain_id, registry: String::new(), start, tape: Vec::new(), held, also: Vec::new(), more: Vec::new(), indexes })
}

pub fn line(data: &Path, addr: &str, chain: u64, registry: &str) -> Wire {
    match row_of(data, addr, chain) {
        Some((chain_id, eps, start, held, indexes)) => Wire { endpoint: eps.join(SEP), chain_id, registry: registry.to_string(), start, tape: Vec::new(), held, also: Vec::new(), more: Vec::new(), indexes },
        None => Wire { endpoint: String::new(), chain_id: chain, registry: registry.to_string(), start: None, tape: Vec::new(), held: false, also: Vec::new(), more: Vec::new(), indexes: Vec::new() },
    }
}

pub fn given(data: &Path, addr: &str, typed: &Typed) -> Wire {
    let row = row_of(data, addr, typed.chain_id).filter(|r| r.0 == typed.chain_id);
    let endpoint = match typed.endpoint.trim() {
        "" => row.as_ref().map(|r| r.1.join(SEP)).unwrap_or_default(),
        e => e.to_string(),
    };
    let held = row.as_ref().is_some_and(|r| r.3);
    let indexes = row.as_ref().map(|r| r.4.clone()).unwrap_or_default();
    Wire { endpoint, chain_id: typed.chain_id, registry: typed.registry.clone(), start: row.and_then(|r| r.2), tape: Vec::new(), held, also: Vec::new(), more: Vec::new(), indexes }
}

pub fn door(typed: &Typed, start: Option<u64>) -> Wire {
    let nodes = typed.endpoint.split(SEP).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
    let indexes = crate::key::Address::parse(typed.registry.trim()).map(|r| log_index_specs(&[crate::own::row_record(typed.chain_id, r.0, start.unwrap_or(0), nodes)])).unwrap_or_default();
    Wire { endpoint: typed.endpoint.clone(), chain_id: typed.chain_id, registry: typed.registry.clone(), start, tape: Vec::new(), held: false, also: Vec::new(), more: Vec::new(), indexes }
}

pub fn unset(chain: u64) -> Wire {
    Wire { endpoint: String::new(), chain_id: chain, registry: String::new(), start: None, tape: Vec::new(), held: false, also: Vec::new(), more: Vec::new(), indexes: Vec::new() }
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
        if let Some(root) = home_chains(data, account).and_then(|set| set.first().copied().filter(|r| *r != own.chain_id && set.contains(&own.chain_id))) {
            return Err(crate::lang::with_detail(R_NO_NODES, root));
        }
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

pub fn registry_on(data: &Path, addr: &str, chain: u64) -> Option<String> {
    let home = family(data, addr)?;
    let s = crate::settings::Settings::read(&home).ok()?;
    let c = s.chain(chain).filter(|c| c.standing.anchors())?;
    Some(crate::key::Address(c.registry).hex())
}

pub fn press_line(data: &Path, account: &str, chain: u64, over: &str) -> Result<Wire, String> {
    let registry = match (over.trim().is_empty(), registry_on(data, account, chain)) {
        (true, Some(r)) if chain != 0 => r,
        _ => account_registry(data, account, over)?,
    };
    Ok(line(data, account, chain, &registry))
}

pub fn chain_line(data: &Path, account: &str, chain: u64) -> Option<Wire> {
    let home = family(data, account)?;
    let s = crate::settings::Settings::read(&home).ok()?;
    record_line(s.chain(chain)?).map(|w| Wire { indexes: indexes_of_home(data, account), ..w })
}

pub fn record_line(c: &galeed_seal::ground::Chain) -> Option<Wire> {
    (!c.nodes.is_empty()).then(|| Wire { endpoint: c.nodes.join(SEP), chain_id: c.chain_id, registry: crate::key::Address(c.registry).hex(), start: (c.from_block > 0).then_some(c.from_block), tape: Vec::new(), held: true, also: Vec::new(), more: Vec::new(), indexes: log_index_specs(std::slice::from_ref(c)) })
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

pub const REGISTRY_SECTION: &str = galeed_cli::chain::REGISTRY_SECTION;

pub const R_SETTINGS_UNREAD: &str = "settings-unread";
pub const K_REG_CHAIN: &str = galeed_cli::chain::K_REG_CHAIN;
pub const K_REG_ADDRESS: &str = galeed_cli::chain::K_REG_ADDRESS;

pub const SAMPLE_REGISTRY: &str = galeed_cli::chain::REGISTRY;

pub fn registry_read(data: &Path, addr: &str) -> Result<Option<(u64, String)>, String> {
    registry_or_refuse(data, addr)
}


fn registry_or_refuse(data: &Path, addr: &str) -> Result<Option<(u64, String)>, String> {
    let saved = saved_registry(data, addr)?;
    Ok(match saved {
        Some((chain, _)) if galeed_cli::chain::FIXED && galeed_cli::chain::row(chain).is_some_and(|p| !p.own_record) => Some((chain, crate::amanah::canon_addr(galeed_cli::chain::REGISTRY))),
        other => other,
    })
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
            Ok(match (st.registry(), settings_chain(&home, &st)) {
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
        let wrote = crate::settings::Settings::amend(&new, |st| {
            if let Some(w) = was.write_chain() {
                if !w.nodes.is_empty() {
                    st.network = was.network.clone();
                }
                st.put_chain(w.clone());
            }
        });
        chains_moved();
        return wrote.map(|_| ()).map_err(|f| f.said().to_string());
    }
    let _turn = crate::kept::changing();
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

pub const R_REG_UNREAD: &str = galeed_cli::names::REGISTRY_CHECK_UNREAD;

pub fn registry_unread(why: &str, face: &Value) -> Option<&'static str> {
    (why == R_REG_CHECK && face.get("codeHash").and_then(Value::as_str) == Some("unavailable")).then_some(R_REG_UNREAD)
}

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
    save_registry_with(data, addr, chain, address, None, over)
}

pub fn save_registry_with(data: &Path, addr: &str, chain: u64, address: &str, book: Option<[u8; 20]>, over: Option<&Wire>) -> Result<Value, (&'static str, Value)> {
    if home_chain(data, addr).is_some_and(|c| c != chain) {
        return Err((OTHER_CHAIN, Value::Int(chain)));
    }
    let a = crate::amanah::canon_addr(address);
    let bytes: [u8; 20] = galeed::hexform::is_hex20(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten().ok_or((R_REG_SHAPE, Value::Null))?;
    let check = registry_code_checked_over(data, addr, chain, &bytes, over)?;
    if let Some(home) = family(data, addr) {
        let wrote = crate::settings::Settings::amend(&home, |st| {
            let (from_block, nodes) = st.chain(chain).map(|c| (c.from_block, c.nodes.clone())).unwrap_or_default();
            st.put_write(chain, crate::key::Address(bytes), from_block, nodes);
            if let (Some(b), Some(c)) = (book, st.chain_mut(chain)) {
                c.book = Some(b);
            }
        });
        chains_moved();
        wrote.map_err(|f| (R_SETTINGS_IO, Value::Str(f.said().to_string())))?;
        crate::desk_trace::mark(galeed::marks::Feature::J3);
        return Ok(check);
    }
    let _turn = crate::kept::changing();
    let current = galeed_store::identity::read_settings(data, addr).map_err(|e| (R_SETTINGS_IO, Value::Str(e.kind().to_string())))?;
    let Value::Obj(mut members) = current else { return Err((R_REG_SHAPE, Value::Null)) };
    members.retain(|(k, _)| k != REGISTRY_SECTION);
    let mut record = vec![(K_REG_ADDRESS.to_string(), Value::Str(a)), (K_REG_CHAIN.to_string(), Value::Int(chain))];
    if let Some(b) = book {
        record.push((galeed_cli::chain::K_REG_BOOK.to_string(), Value::Str(galeed::hexform::encode(&b))));
        record.sort_by(|x, y| x.0.cmp(&y.0));
    }
    members.push((REGISTRY_SECTION.to_string(), Value::Obj(record)));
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
    fn a_key_right_after_the_host_is_read_as_the_query_where_it_is_typed_and_where_it_is_read() {
        let spec = format!("{CHAIN}=https://node.example?apikey=SECRETK");
        assert!(typed_node(&spec).is_ok(), "victim: one pasting a key right after the host, the address refused or its key taken as the host name");
        assert!(typed_node(&format!("{CHAIN}=https://node.example/?apikey=SECRETK")).is_ok());
        let section = Value::Obj(vec![(a5::KEY_FORMAT.to_string(), Value::Int(a5::FORMAT_VERSION)), (a5::KEY_CHAINS.to_string(), Endpoints::one(CHAIN, "https://node.example?apikey=SECRETK").face())]);
        assert!(checked(&section).is_ok(), "an address kept in this form reads");
        let named = galeed_chain::endpoints::address_trouble("https://node.example?apikey=SECRETK");
        assert!(!format!("{named:?}").contains("SECRETK") && format!("{named:?}").contains("https://node.example"), "{named:?}");
    }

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
    fn a_working_folder_keeps_its_chain_and_nodes_for_the_one_reader_and_the_sample_is_no_chain() {
        let d = tmp("kept-workdir");
        galeed_store::identity::bed(&d, A).unwrap();
        assert!(kept(&d, A).is_empty(), "nothing said yet");
        assert!(seed(&d, A));
        assert!(kept(&d, A).is_empty(), "the sample row is no chain the folder said");
        let nodes = vec!["https://a.example".to_string(), "https://b.example".to_string()];
        write(&d, A, &table(CHAIN, &nodes, None)).unwrap();
        let k = kept(&d, A);
        assert_eq!(k.iter().map(|c| (c.chain_id, c.nodes.clone(), c.standing)).collect::<Vec<_>>(), vec![(CHAIN, nodes, galeed_seal::ground::Standing::Write)], "the folder's chain and its nodes, read by the one reader of what a directory keeps; victim: a script on a working folder told chain 1 or unset");
        assert!(home_chains(&d, A).is_none(), "the working folder is still no home");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_log_index_nodes_in_use_ride_on_the_line_every_desk_read_opens() {
        use galeed_seal::ground::{Chain, Standing};
        let row = galeed_chain::deploy::ROWS.iter().find(|r| r.name == "sepolia").expect("the row");
        let registry: [u8; 20] = galeed::hexform::decode(row.registry).and_then(|b| b.try_into().ok()).expect("an address");
        let (seeded, own) = (row.log_indexes[0].to_string(), "https://idx.example/logs".to_string());
        let on_own_nodes = Chain { nodes: vec!["http://127.0.0.1:9".to_string()], log_indexes: vec![seeded.clone(), own.clone()], log_indexes_seeded: vec![seeded.clone()], ..Chain::new(row.chain_id, Standing::Write, registry, row.from_block) };
        let specs = log_index_specs(std::slice::from_ref(&on_own_nodes));
        assert_eq!(specs, vec![format!("{}={own}", row.chain_id)], "the one added by hand rides, the preset one idles on a chain read on the owner's own nodes");
        let w = Wire { endpoint: on_own_nodes.nodes.join(SEP), chain_id: row.chain_id, registry: String::new(), start: None, tape: Vec::new(), held: true, also: Vec::new(), more: Vec::new(), indexes: specs.clone() };
        let args: Vec<String> = crate::publish::line_args(&w).expect("a line").into_iter().map(|a| a.to_string_lossy().to_string()).collect();
        let flag = format!("{}{}", galeed_cli::names::OPTION_PREFIX, galeed_cli::names::O_LOG_INDEX);
        assert!(args.windows(2).any(|p| p[0] == flag && p[1] == specs[0]), "the desk's read line carries the home's log index node; victim: a desk thread whose wide log read goes to the public nodes alone: {args:?}");
        assert!(crate::publish::net_of(&w).is_ok(), "the line with its log index node opens; victim: every desk read on a home that keeps one");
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
        for bad in [of(vec![row(CHAIN), row(31337)]), of(vec![row(5), row(31337)])] {
            assert_eq!(write(&d, A, &bad), Err(OTHER_CHAIN.to_string()), "没定链的家一回只定一条链");
        }
        assert!(read(&d, A).is_none(), "拒掉的一份也没落盘");
        for old in [of(vec![row(CHAIN), row(31337)])] {
            let mut members = match galeed_store::identity::read_settings(&d, A).unwrap() { Value::Obj(m) => m, _ => unreachable!() };
            members.retain(|(k, _)| k != SECTION);
            members.push((SECTION.to_string(), old));
            members.sort_by(|a, b| a.0.cmp(&b.0));
            galeed_store::local::write(&galeed_store::places::settings_path(&d, A).unwrap(), &json::canonical(&Value::Obj(members)).unwrap()).unwrap();
            assert_eq!(load(&d, A).err(), Some(OTHER_CHAIN));
            let w = line(&d, A, CHAIN, "");
            assert_eq!(crate::publish::line_args(&w).err().as_deref(), Some(OTHER_CHAIN), "开线处具名拒");
        }
        write(&d, A, &table(CHAIN, &["https://a.example".to_string()], None)).unwrap();
        assert_eq!(save_registry(&d, A, 5, "0x00000000000000000000000000000000000000aa", None).err().map(|(w, _)| w), Some(OTHER_CHAIN), "定了链的家,别的链的登记合约照拒");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_homes_node_table_holds_each_chain_and_writes_land_on_the_chain_they_name() {
        use galeed_seal::ground::{Chain, Standing};
        let reg = crate::key::Address(galeed_cli::chain::registry_bytes());
        let mut st = crate::settings::Settings::default();
        let one = |c: u64, e: &str| table(c, &[e.to_string()], None);
        assert!(checked_for(&st, &one(31337, "http://127.0.0.1:8545/")).is_ok(), "t20:没定链的家,首链也可取链表外的链(命令行在写之前做合约检测)");
        st.put_write_specs(CHAIN, reg, 0, &[format!("{CHAIN}=https://a.example")]);
        st.put_chain(Chain { nodes: vec!["https://b.example".into()], ..Chain::new(galeed_cli::names::OP_MAINNET, Standing::Earlier, reg.0, 0) });
        let rows = family_table(&st).expect("两条链的节点表");
        let parsed = Endpoints::from_json(&json::canonical(&rows).unwrap()).unwrap();
        assert_eq!(parsed.chain_ids(), vec![CHAIN, galeed_cli::names::OP_MAINNET], "节点表每条链一行,首链在前");
        let second = one(galeed_cli::names::OP_MAINNET, "https://c.example");
        let t = checked_for(&st, &second).expect("链集合里的链写得进");
        into_family(&mut st, &t, &second);
        assert_eq!(st.chain_id(), Some(CHAIN), "写第二条链的节点不换首链");
        assert_eq!(st.chain(galeed_cli::names::OP_MAINNET).map(|c| c.nodes.clone()), Some(vec!["https://c.example".to_string()]), "节点落在它说的那条链");
        assert_eq!(checked_for(&st, &one(galeed_cli::names::SEPOLIA, "https://d.example")).err().as_deref(), Some(OTHER_CHAIN), "链集合外的链写不进,添链归添链的动作");
        assert_eq!(checked_for(&st, &Value::Str("x".into())).err().as_deref(), Some(BAD_SHAPE));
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

#[cfg(test)]
#[path = "../tests/common/index_road.rs"]
mod index_road_tests;
