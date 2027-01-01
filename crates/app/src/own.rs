use std::path::Path;

pub fn home_follows(from: &Path, to: &Path) -> Result<(), crate::fault::Fault> {
    crate::desk_port::home_moved(from, to)?;
    crate::account::forget();
    Ok(())
}

pub use crate::door_cut::door_cut;

fn names_node(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(i, _)| {
        let mut after = line[i + name.len()..].chars();
        match after.next() {
            Some(':' | '.' | '-') => !after.next().is_some_and(|c| c.is_ascii_alphanumeric()),
            Some(c) => !c.is_ascii_alphanumeric(),
            None => true,
        }
    })
}

fn unread_chain(line: &str) -> Option<u64> {
    let rest = line.split_once("chainId=")?.1;
    rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
}

pub fn logs_chain(line: &str) -> Option<u64> {
    line.strip_prefix(galeed_scan::scan::LOGS_SILENT)?.strip_prefix(':')?.parse().ok()
}

pub fn silent_among(nodes: &[crate::chainx::Endpoint], unanswered: &[String]) -> Vec<String> {
    let table: Vec<(u64, String)> = nodes.iter().map(|e| (e.chain, e.url.said())).collect();
    let host = |name: &str| name.split_once("://").map_or(name, |(_, host)| host).to_string();
    let on = |line: &str| table.iter().filter(|(_, name)| names_node(line, name)).map(|(c, name)| (*c, host(name))).collect::<Vec<_>>();
    let mut out: Vec<String> = Vec::new();
    for line in unanswered {
        let own: Vec<String> = on(line).into_iter().map(|(_, h)| h).collect();
        let named = match unread_chain(line).filter(|_| own.is_empty() || line.starts_with("chainId=")) {
            Some(chain) => {
                let all: Vec<String> = table.iter().filter(|(c, _)| *c == chain).map(|(_, name)| host(name)).collect();
                if all.is_empty() { vec![chain_in(None, chain)] } else { all }
            }
            None => match logs_chain(line) {
                Some(chain) if table.iter().filter(|(c, _)| *c == chain).count() == 1 => Vec::new(),
                Some(chain) if unanswered.iter().any(|l| on(l).iter().any(|(c, _)| *c == chain)) => Vec::new(),
                Some(chain) => vec![chain_in(None, chain)],
                None if own.is_empty() => vec![line.clone()],
                None => own,
            },
        };
        for n in named {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

pub fn silent_in(a: &crate::shell::AuditRead) -> Vec<String> {
    silent_among(&a.nodes, &a.unanswered)
}

pub fn silent(shell: &crate::shell::Shell) -> Vec<String> {
    shell.audit.as_ref().map(silent_in).unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lone {
    pub chains: Vec<String>,
    pub others: bool,
}

impl Lone {
    pub fn of(read: &[u64], nodes_on: impl Fn(u64) -> usize, nodes: usize) -> Lone {
        Lone { chains: read.iter().filter(|c| nodes_on(**c) == 1).map(|c| chain_in(None, *c)).collect(), others: nodes > 1 }
    }

    pub fn line(&self) -> String {
        use crate::lang::{t, Key};
        match (self.chains.is_empty(), self.others) {
            (true, _) => String::new(),
            (false, false) => t(Key::LoneNode).to_string(),
            (false, true) => format!("{} \u{b7} {}", self.chains.join(t(Key::ListJoin)), t(Key::LoneNode)),
        }
    }

    pub fn beside(&self, said: &str) -> String {
        if self.chains.is_empty() { said.to_string() } else { format!("{said} \u{b7} {}", self.line()) }
    }
}

pub fn lone_in(a: &crate::shell::AuditRead) -> Lone {
    let read = a.fragment.get("basis").map(|b| galeed_cli::basisgen::chain_ids_of(std::slice::from_ref(b))).unwrap_or_default();
    Lone::of(&read, |c| a.nodes.iter().filter(|e| e.chain == c).count(), a.nodes.len())
}

pub fn on_chain(shell: &crate::shell::Shell, rows: &[crate::ledgerx::Row]) -> Vec<(String, u64)> {
    let _ = rows;
    let Some(a) = shell.audit.as_ref() else { return Vec::new() };
    let first = shell.settings.chain_id().unwrap_or(shell.queue.chain);
    let waiting = shell.queue.items.iter().filter(|i| !i.step.in_flight()).map(|i| (i.id.clone(), if i.chain == 0 { first } else { i.chain }));
    waiting.filter(|(id, c)| crate::auditx::anchored_on(&a.report, *c).contains(&id.to_ascii_lowercase())).collect()
}

pub fn chains_read(shell: &crate::shell::Shell) -> Vec<u64> {
    let read = shell.audit.as_ref().and_then(|a| a.fragment.get("basis").cloned()).map(|b| galeed_cli::basisgen::chain_ids_of(&[b])).unwrap_or_default();
    shell.basis_chains().into_iter().map(|(c, _, _)| c).filter(|c| read.contains(c)).collect()
}

pub fn owed(shell: &crate::shell::Shell, rows: &[crate::ledgerx::Row]) -> Vec<(String, bool)> {
    use crate::ledgerx::Lamp;
    let Some(a) = crate::onchain::whole_reading(shell) else { return Vec::new() };
    let local: Vec<String> = rows.iter().filter(|r| matches!(r.lamp, Lamp::Landed | Lamp::Included) && !crate::onchain::held(shell, &r.id)).map(|r| r.id.clone()).collect();
    shell.home.as_ref().map_or_else(Vec::new, |h| crate::onchain::owed_at(h, &a.report, &local)).into_iter().map(|id| (id, false)).collect()
}



pub fn turn_rulings(shell: &mut crate::shell::Shell, on: bool) -> Result<(), crate::fault::Fault> {
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf()).ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoHome, String::new()))?;
    let (s, q) = crate::placing::turn_rulings_on_home(&crate::home::Home::bare(root), on)?;
    shell.settings = s;
    shell.queue = q;
    Ok(())
}

pub fn receipts_behind(shell: &crate::shell::Shell) -> Vec<String> {
    let Some(a) = shell.audit.as_ref().filter(|_| !shell.queue.blocks.is_empty()) else { return Vec::new() };
    let mut ids: Vec<String> = shell
        .queue
        .blocks
        .iter()
        .filter(|b| !crate::auditx::anchored_on(&a.report, if b.chain == 0 { shell.queue.chain } else { b.chain }).contains(&b.id.to_ascii_lowercase()))
        .map(|b| b.id.to_ascii_lowercase())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OwnStep {
    Seat,
    Genesis,
    Gas,
}

impl OwnStep {
    pub fn title(self) -> crate::lang::Key {
        match self {
            OwnStep::Seat => crate::lang::Key::WizSeatTitle,
            OwnStep::Genesis => crate::lang::Key::WizGenesisTitle,
            OwnStep::Gas => crate::lang::Key::WizGasTitle,
        }
    }

    pub fn deferrable(self, _role: crate::roles::Role) -> bool {
        match self {
            OwnStep::Seat => false,
            OwnStep::Genesis | OwnStep::Gas => true,
        }
    }

    pub fn opens(self, _role: crate::roles::Role) -> bool {
        false
    }
}

pub const WALK: [crate::steps::Step; 6] = [
    crate::steps::Step::Pin,
    crate::steps::Step::Own(OwnStep::Seat),
    crate::steps::Step::Key,
    crate::steps::Step::Own(OwnStep::Genesis),
    crate::steps::Step::Own(OwnStep::Gas),
    crate::steps::Step::Backup,
];

#[allow(non_upper_case_globals)]
impl crate::steps::Step {
    pub const Seat: crate::steps::Step = crate::steps::Step::Own(OwnStep::Seat);
    pub const Genesis: crate::steps::Step = crate::steps::Step::Own(OwnStep::Genesis);
    pub const Gas: crate::steps::Step = crate::steps::Step::Own(OwnStep::Gas);

    pub const OPEN_SEAT: [crate::steps::Step; 2] = [crate::steps::Step::Own(OwnStep::Genesis), crate::steps::Step::Own(OwnStep::Gas)];

    pub fn title_for(self, role: crate::roles::Role) -> crate::lang::Key {
        use crate::roles::Role;
        match (self, role) {
            (crate::steps::Step::Own(OwnStep::Genesis), Role::Judge) => crate::lang::Key::WizGenesisJudge,
            (crate::steps::Step::Own(OwnStep::Genesis), Role::Guild) => crate::lang::Key::WizGenesisGuild,
            (crate::steps::Step::Own(OwnStep::Genesis), Role::Verifier) => crate::lang::Key::WizGenesisVerifier,
            _ => self.title(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnProgress {
    pub seat: bool,
    pub gas: bool,
    pub genesis: bool,
}

impl OwnProgress {
    pub fn of(shell: &crate::shell::Shell) -> OwnProgress {
        use crate::roles::Role;
        OwnProgress {
            seat: shell.anchor.is_some() || shell.desk.seat_picked,
            gas: matches!(shell.chain_reading(), Ok(Some(crate::task::Done::Chain { gas_wei: Some(w), .. })) if *w > 0),
            genesis: match shell.settings.role {
                Role::Judge => shell.rooted,
                r => shell.desk.seat_ready(r.as_str()),
            },
        }
    }

    pub fn done(&self, s: OwnStep) -> bool {
        match s {
            OwnStep::Seat => self.seat,
            OwnStep::Gas => self.gas,
            OwnStep::Genesis => self.genesis,
        }
    }
}

pub const DEPLOYMENTS: [crate::deploy::Deployment; 4] = [MAINNET, SEPOLIA, OP_MAINNET, BASE];

const MAINNET: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "mainnet",
    label: crate::lang::Key::DeployMainnet,
    chain_id: galeed_cli::chain::ROWS[0].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[0].from_block,
    kind: crate::deploy::Kind::Wizard,
    nodes: preset(galeed_chain::deploy::ROWS[0].nodes),
    log_indexes: galeed_chain::deploy::ROWS[0].log_indexes,
    own: (),
};

const SEPOLIA: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "sepolia",
    label: crate::lang::Key::DeploySepolia,
    chain_id: galeed_cli::chain::ROWS[1].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[1].from_block,
    kind: crate::deploy::Kind::TestOnly,
    nodes: preset(galeed_chain::deploy::ROWS[1].nodes),
    log_indexes: galeed_chain::deploy::ROWS[1].log_indexes,
    own: (),
};

const OP_MAINNET: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "op-mainnet",
    label: crate::lang::Key::ChainOpMainnet,
    chain_id: galeed_cli::chain::ROWS[2].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[2].from_block,
    kind: crate::deploy::Kind::Preset,
    nodes: preset(galeed_chain::deploy::ROWS[2].nodes),
    log_indexes: galeed_chain::deploy::ROWS[2].log_indexes,
    own: (),
};

const BASE: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "base",
    label: crate::lang::Key::ChainName8453,
    chain_id: galeed_cli::chain::ROWS[3].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[3].from_block,
    kind: crate::deploy::Kind::Preset,
    nodes: preset(galeed_chain::deploy::ROWS[3].nodes),
    log_indexes: galeed_chain::deploy::ROWS[3].log_indexes,
    own: (),
};

pub const UPDATE_PAGE: &str = "https://api.github.com";

pub const UPDATE_REPO: &str = "kaptonia/galeed";

pub const UPDATE_PUBLISHER: &str = "0x3be672658efa08b9820bbebaf7c4f0e77433f878";

pub const UPDATE_REGISTRY: &str = "0x36ea8a857a5fe813429d4d9947000c644a88809a";

static UPDATE_ROW: crate::deploy::Deployment = crate::deploy::Deployment { registry: UPDATE_REGISTRY, ..MAINNET };

pub fn update_row() -> Option<&'static crate::deploy::Deployment> {
    Some(&UPDATE_ROW)
}

pub const UPDATE_PACKAGES: [crate::update::Package; 7] = [
    update_package(crate::update::Form::Dmg, "macos", "aarch64", "GALEED-{v}-macos-arm64.dmg"),
    update_package(crate::update::Form::Pkg, "macos", "aarch64", "GALEED-{v}-macos-arm64.pkg"),
    update_package(crate::update::Form::Deb, "linux", "x86_64", "galeed-desk_{v}_amd64.deb"),
    update_package(crate::update::Form::AppImage, "linux", "x86_64", "GALEED-{v}-x86_64.AppImage"),
    update_package(crate::update::Form::Zip, "windows", "x86_64", "GALEED-{v}-windows-x86_64.zip"),
    update_package(crate::update::Form::Msi, "windows", "x86_64", "GALEED-{v}-windows-x86_64.msi"),
    update_package(crate::update::Form::Source, "", "", "galeed-{v}-src.tar.gz"),
];

const fn update_package(form: crate::update::Form, os: &'static str, arch: &'static str, name: &'static str) -> crate::update::Package {
    crate::update::Package { form, os, arch, name }
}

const fn preset(public: &'static [&'static str]) -> &'static [&'static str] {
    if cfg!(feature = "no-public-nodes") { &CLOSED_NODES } else { public }
}

pub const CLOSED_NODES: [&str; 3] = ["https://127.0.0.1:1", "https://127.0.0.1:2", "https://127.0.0.1:3"];

pub type DeployOwn = ();

pub const DEPLOY_DEFAULT: &str = DEPLOYMENTS[0].name;

pub const DEPLOY_CODE_HASH: &str = "0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443";

fn other_chain(c: u64) -> crate::fault::Fault {
    crate::fault::Fault::unknown(crate::lang::with_detail(crate::lang::t(crate::lang::Key::EndpointsOtherChain), c.to_string()))
}

pub fn write_keeps_chain(was: Option<u64>, chain_id: Option<u64>) -> Result<(), crate::fault::Fault> {
    let other = match (was, chain_id) {
        (Some(w), now) if now != Some(w) => Some(now.unwrap_or(0)),
        _ => None,
    };
    match other {
        Some(c) => Err(other_chain(c)),
        None => Ok(()),
    }
}


pub fn home_keeps_chain(was: &[galeed_seal::ground::Chain], now: &[galeed_seal::ground::Chain]) -> Result<(), crate::fault::Fault> {
    let write = |l: &[galeed_seal::ground::Chain]| l.iter().find(|c| c.standing == galeed_seal::ground::Standing::Write).map(|c| c.chain_id);
    write_keeps_chain(write(was), write(now))?;
    match was.iter().find(|w| !now.iter().any(|c| c.chain_id == w.chain_id)) {
        Some(gone) => Err(crate::fault::Fault::known(crate::fault::Known::ChainNotAdded, gone.chain_id.to_string())),
        None => Ok(()),
    }
}

pub fn chosen_keeps_chain(shell: &crate::shell::Shell, name: &str) -> Result<(), crate::fault::Fault> {
    let was = shell.home.as_ref().and(shell.settings.chain_id());
    write_keeps_chain(was, crate::deploy::named(name).map(|d| d.chain_id))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contract {
    Registry,
    Book,
}

impl Contract {
    pub const ALL: [Contract; 2] = [Contract::Registry, Contract::Book];

    pub fn pin(self) -> String {
        match self {
            Contract::Registry => DEPLOY_CODE_HASH.to_string(),
            Contract::Book => galeed::literals::datum_text(galeed::literals::DATA_BOOK_CODE_HASH).unwrap_or_default(),
        }
    }

    pub fn label(self) -> crate::lang::Key {
        match self {
            Contract::Registry => crate::lang::Key::SetRegistry,
            Contract::Book => crate::lang::Key::SetBook,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Contract::Registry => "registry",
            Contract::Book => "book",
        }
    }

    pub fn at(self, c: &galeed_seal::ground::Chain) -> Option<[u8; 20]> {
        match self {
            Contract::Registry => Some(c.registry),
            Contract::Book => c.book.or_else(|| Contract::Book.table(c.chain_id).map(|a| a.0)),
        }
    }

    pub fn table(self, chain: u64) -> Option<crate::key::Address> {
        match self {
            Contract::Registry => crate::key::Address::parse(&galeed_cli::chain::REGISTRY.to_ascii_lowercase()),
            Contract::Book => galeed::literals::succession_book(chain).and_then(|b| crate::key::Address::parse(&b)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    NoAddress,
    NoNodes,
    Read(crate::chainx::Checked),
}

impl Check {
    pub fn passed(&self) -> bool {
        matches!(self, Check::Read(x) if x.passed())
    }
}

pub type Verdicts = Vec<(Contract, Check)>;


pub fn check_contracts(c: &galeed_seal::ground::Chain, nodes: &[String]) -> Verdicts {
    crate::chainpages::each(&Contract::ALL, |k| match k.at(c) {
        None => Check::NoAddress,
        Some(_) if nodes.is_empty() => Check::NoNodes,
        Some(at) => Check::Read(crate::chainx::contract_check(c.chain_id, &at, nodes, &k.pin())),
    })
}

fn chain_said(served: &str) -> String {
    let bare = served.trim().strip_prefix("0x").unwrap_or(served.trim());
    u64::from_str_radix(bare, 16).map(|n| n.to_string()).unwrap_or_else(|_| served.to_string())
}

pub fn verdict_word(x: &Check) -> Option<String> {
    use crate::chainx::Checked;
    use crate::lang::{fill1, t, Key};
    match x {
        Check::NoAddress => Some(t(Key::CheckNoAddress).to_string()),
        Check::NoNodes => Some(t(Key::NoEndpointYet).to_string()),
        Check::Read(Checked::Pass(_)) => None,
        Check::Read(Checked::NoContract) => Some(t(Key::CheckNoContract).to_string()),
        Check::Read(Checked::NotPinned) => Some(t(Key::CheckNotPinned).to_string()),
        Check::Read(Checked::OtherChain(said)) => Some(fill1(Key::CheckOtherChain, &chain_said(said))),
        Check::Read(Checked::Down(_)) => Some(t(Key::CheckDown).to_string()),
    }
}

pub fn verdict_kind(x: &Check) -> &'static str {
    use crate::chainx::Checked;
    match x {
        Check::NoAddress => "noAddress",
        Check::NoNodes => "noNodes",
        Check::Read(Checked::Pass(_)) => "pass",
        Check::Read(Checked::NoContract) => "noContract",
        Check::Read(Checked::NotPinned) => "notPinned",
        Check::Read(Checked::OtherChain(_)) => "otherChain",
        Check::Read(Checked::Down(_)) => "down",
    }
}

pub fn gas_unit(chain: Option<u64>) -> Option<&'static str> {
    match chain {
        Some(c) => COINS.iter().find(|(x, _)| *x == c).map(|(_, coin)| *coin),
        None => Some(GAS_UNIT),
    }
}

pub fn gas_said(chain: Option<u64>, amount: &str) -> String {
    match gas_unit(chain) {
        Some(unit) => format!("{amount} {unit}"),
        None => amount.to_string(),
    }
}

const GAS_UNIT: &str = "ETH";

pub const COINS: [(u64, &str); 7] = [(1, GAS_UNIT), (10, GAS_UNIT), (8453, GAS_UNIT), (42_161, GAS_UNIT), (84_532, GAS_UNIT), (11_155_111, GAS_UNIT), (11_155_420, GAS_UNIT)];

pub fn gas_spent(reads: &mut crate::chainpages::GasReads) -> Vec<u64> {
    let spent = galeed_chain::settle::spent();
    for chain in &spent {
        reads.void(*chain);
    }
    spent
}

pub fn chain_named(chain: u64) -> Option<String> {
    crate::lang::Key::of_chain_name(&chain.to_string()).map(|k| crate::lang::t(k).to_string())
}

pub fn chain_in(s: Option<&crate::settings::Settings>, chain: u64) -> String {
    chain_name(s.and_then(|s| s.chain(chain)).and_then(|c| c.name.as_deref()), chain).unwrap_or_else(|| chain_numbered(chain))
}

pub fn chain_words(data: &std::path::Path, account: &str, chains: &[u64]) -> String {
    joined(chains, |c| chain_word(data, account, c))
}

pub fn chains_said(chains: &[u64]) -> String {
    joined(chains, chain_numbered)
}

fn joined(chains: &[u64], name: impl Fn(u64) -> String) -> String {
    chains.iter().map(|c| name(*c)).collect::<Vec<_>>().join(crate::lang::t(crate::lang::Key::ListJoin))
}

fn chain_numbered(chain: u64) -> String {
    chain_named(chain).unwrap_or_else(|| crate::lang::fill1(crate::lang::Key::ChainNumbered, &chain.to_string()))
}

pub fn chain_word(data: &std::path::Path, account: &str, chain: u64) -> String {
    let own = crate::endpoints::family_home(data, account).and_then(|h| crate::settings::Settings::read(&h).ok()).and_then(|s| s.chain(chain).and_then(|c| c.name.clone()));
    chain_name(own.as_deref(), chain).unwrap_or_else(|| chain_numbered(chain))
}

pub fn chain_name(own: Option<&str>, chain: u64) -> Option<String> {
    own.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).or_else(|| chain_named(chain))
}

pub fn served_chain(x: &Check) -> Option<u64> {
    match x {
        Check::Read(crate::chainx::Checked::OtherChain(said)) => chain_said(said).parse().ok(),
        _ => None,
    }
}

pub fn said_of(v: &Verdicts) -> Option<(crate::fault::Known, String)> {
    use crate::chainx::Checked;
    use crate::fault::Known;
    let failed: Vec<&(Contract, Check)> = v.iter().filter(|(_, x)| !x.passed()).collect();
    if failed.is_empty() {
        return None;
    }
    if failed.iter().any(|(_, x)| *x == Check::NoNodes) {
        return Some((Known::Unreachable, verdict_word(&Check::NoNodes).unwrap_or_default()));
    }
    if failed.iter().all(|(_, x)| matches!(x, Check::Read(Checked::Down(_) | Checked::OtherChain(_)))) {
        let one = failed.iter().map(|(_, x)| x).find(|x| matches!(x, Check::Read(Checked::OtherChain(_)))).unwrap_or(&failed[0].1);
        return Some((Known::Unreachable, verdict_word(one).unwrap_or_default()));
    }
    let words: Vec<(String, String)> = failed.iter().filter_map(|(k, x)| verdict_word(x).map(|w| (crate::lang::t(k.label()).to_string(), w))).collect();
    Some((Known::ContractCheck, crate::chainpages::said(&words).unwrap_or_default()))
}

pub fn check_said(v: &Verdicts) -> Option<crate::fault::Fault> {
    let (known, _) = said_of(v)?;
    let f = crate::fault::Fault::known(known, crate::lang::both_of(|| said_of(v).map(|(_, w)| w).unwrap_or_default()));
    let other = v.iter().any(|(_, x)| matches!(x, Check::Read(crate::chainx::Checked::OtherChain(_))));
    Some(if known == crate::fault::Known::Unreachable && other { f.worded(Some(crate::lang::Key::FaultWhatWrongChain), Some(crate::lang::Key::FaultNextWrongChain)) } else { f })
}

pub fn root_checked(r: &galeed_cli::vault_own::Root) -> Result<galeed_seal::ground::Chain, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let at = |k: Contract, typed: Option<[u8; 20]>| typed.or_else(|| crate::key::Address::parse(&prefilled(k, Some(r.chain))).map(|a| a.0)).ok_or_else(|| Fault::known(Known::AddressShape, k.word().to_string()));
    let registry = at(Contract::Registry, r.registry)?;
    let book = if galeed::literals::succession_book(r.chain).is_some() { None } else { Some(at(Contract::Book, r.book)?) };
    let mut record = galeed_seal::ground::Chain { book, ..galeed_seal::ground::Chain::new(r.chain, galeed_seal::ground::Standing::Write, registry, r.from_block) };
    if let Some(f) = check_said(&check_contracts(&record, &r.nodes)) {
        return Err(f);
    }
    record.nodes = r.nodes.clone();
    Ok(record)
}

pub fn custom_of(c: &galeed_seal::ground::Chain) -> crate::deploy::Custom {
    crate::deploy::Custom { name: c.name.clone(), chain_id: c.chain_id, registry: crate::key::Address(c.registry), from_block: c.from_block, endpoints: c.specs(), revocations: c.revocations.map(crate::key::Address), book: c.book.map(crate::key::Address), rest: Vec::new(), log_indexes: said_log_indexes(c) }
}

pub fn said_log_indexes(c: &galeed_seal::ground::Chain) -> Option<Vec<String>> {
    (!c.log_indexes.is_empty() || !c.log_indexes_seeded.is_empty()).then(|| c.log_indexes.clone())
}

pub fn log_index_for(chain: &str, registry: &str, nodes: &str) -> String {
    let (Ok(chain), Some(registry)) = (chain.trim().parse::<u64>(), crate::key::Address::parse(registry)) else { return String::new() };
    let nodes: Vec<String> = nodes.split_whitespace().filter(|u| galeed_net::parse(u).is_some()).map(str::to_string).collect();
    if !nodes.is_empty() && !galeed_chain::deploy::keeps_its_nodes(chain, &registry.0, &nodes) {
        return String::new();
    }
    galeed_chain::known_index::indexes_of(chain, &registry.0).join(" ")
}

pub fn index_prefilled(cells: &[String]) -> String {
    use crate::chainpages as cp;
    let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
    log_index_for(cell(cp::CHAIN), cell(cp::CONTRACTS), cell(cp::NODES))
}

pub fn index_preset_in(cells: &[String]) -> bool {
    use crate::chainpages as cp;
    let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
    let (Ok(chain), Some(registry)) = (cell(cp::CHAIN).trim().parse::<u64>(), crate::key::Address::parse(cell(cp::CONTRACTS))) else { return false };
    cell(cp::INDEXES).split_whitespace().any(|x| galeed_chain::deploy::preset_index(chain, &registry.0, x).is_some())
}

pub fn index_spelled(chain: u64, registry: &[u8; 20], url: String) -> String {
    galeed_chain::deploy::preset_index(chain, registry, &url).map_or(url, str::to_string)
}

fn holds_index(c: &galeed_seal::ground::Chain, preset: &str) -> bool {
    c.log_indexes.iter().any(|x| galeed_chain::deploy::preset_index(c.chain_id, &c.registry, x) == Some(preset))
}

pub fn index_edited(cells: &[String]) -> bool {
    cells.get(crate::chainpages::INDEXES).is_some_and(|x| x.trim() != index_prefilled(cells))
}

pub fn seed_log_indexes(c: &mut galeed_seal::ground::Chain) -> bool {
    if !galeed_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes) {
        return false;
    }
    let mut changed = false;
    for u in galeed_chain::known_index::indexes_of(c.chain_id, &c.registry) {
        if c.log_indexes_seeded.iter().any(|x| x == u) {
            continue;
        }
        if !holds_index(c, u) {
            c.log_indexes.push(u.to_string());
        }
        c.log_indexes_seeded.push(u.to_string());
        changed = true;
    }
    changed
}

pub fn mark_nodes(c: &mut galeed_seal::ground::Chain) {
    let Some(row) = crate::deploy::of_chain(Some(c.chain_id), Some(crate::key::Address(c.registry))) else { return };
    for u in row.nodes {
        if !c.nodes_seeded.iter().any(|x| x == u) {
            c.nodes_seeded.push(u.to_string());
        }
    }
}

pub fn renew_nodes(c: &mut galeed_seal::ground::Chain) -> bool {
    let Some(row) = crate::deploy::of_chain(Some(c.chain_id), Some(crate::key::Address(c.registry))) else { return false };
    let as_given = galeed_chain::deploy::shipped(c.chain_id, &c.registry, &c.nodes) && c.nodes_seeded.iter().all(|u| c.nodes.contains(u));
    if !as_given {
        return false;
    }
    c.nodes = row.nodes.iter().map(|u| u.to_string()).collect();
    c.nodes_seeded.clear();
    mark_nodes(c);
    true
}

pub fn prefilled(k: Contract, chain: Option<u64>) -> String {
    let home = crate::deploy::of_kind(crate::deploy::Kind::Wizard).next().map_or(1, |d| d.chain_id);
    chain.and_then(|c| k.table(c)).or_else(|| k.table(home)).map(|a| a.hex()).unwrap_or_default()
}

pub fn refill(cells: &mut [String], was_chain: &str) {
    let now = cells.get(crate::chainpages::CHAIN).cloned().unwrap_or_default();
    for (i, k) in Contract::ALL.iter().enumerate() {
        if let Some(cell) = cells.get_mut(crate::chainpages::CONTRACTS + i) {
            if cell.trim() == prefilled(*k, was_chain.trim().parse().ok()) {
                *cell = prefilled(*k, now.trim().parse().ok());
            }
        }
    }
}

pub fn preset_cells(d: &crate::deploy::Deployment) -> Vec<String> {
    let mut cells = vec![crate::lang::t(d.label).to_string(), d.chain_id.to_string(), d.from_block.to_string(), d.nodes.join("\n"), String::new(), String::new()];
    cells.extend(Contract::ALL.iter().map(|k| prefilled(*k, Some(d.chain_id))));
    cells[crate::chainpages::INDEXES] = index_prefilled(&cells);
    cells
}

pub fn start_said(e: &galeed_venue::deployment::NoFirst) -> String {
    use crate::lang::{fill1, t, Key};
    use galeed_venue::deployment::NoFirst;
    match e {
        NoFirst::Head => t(Key::StartNoHead).to_string(),
        NoFirst::NoCode => t(Key::StartNoCode).to_string(),
        NoFirst::OtherCode => t(Key::StartOtherCode).to_string(),
        NoFirst::OneNode => t(Key::StartOneNode).to_string(),
        NoFirst::Disagree(b) => fill1(Key::StartDisagree, &b.to_string()),
        NoFirst::NoHistory(b) => fill1(Key::StartNoHistory, &b.to_string()),
    }
}

pub fn finds_start(from_cell: &str) -> bool {
    from_cell.trim().is_empty()
}

pub fn registry_start(record: &galeed_seal::ground::Chain) -> Result<u64, galeed_venue::deployment::NoFirst> {
    let w = crate::endpoints::record_line(record).ok_or(galeed_venue::deployment::NoFirst::Head)?;
    crate::publish::first_code_at(&w, &galeed::hexform::encode(&record.registry))
}

fn mark_indexes(c: &mut galeed_seal::ground::Chain, all: bool) {
    for u in galeed_chain::known_index::indexes_of(c.chain_id, &c.registry) {
        if (all || holds_index(c, u)) && !c.log_indexes_seeded.iter().any(|x| x == u) {
            c.log_indexes_seeded.push(u.to_string());
        }
    }
}

pub fn index_listed(c: &mut galeed_seal::ground::Chain) {
    mark_indexes(c, false);
}

pub fn index_offered(c: &mut galeed_seal::ground::Chain, cleared: bool) {
    let shown = cleared || galeed_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes);
    mark_indexes(c, shown);
}

pub fn index_cleared(c: &galeed_seal::ground::Chain) -> bool {
    galeed_chain::known_index::indexes_of(c.chain_id, &c.registry).iter().any(|u| c.log_indexes_seeded.iter().any(|x| x == u) && !holds_index(c, u))
}

pub fn online(v: &Verdicts) -> bool {
    v.iter().any(|(k, x)| *k == Contract::Registry && x.passed())
}

pub fn chain_before_add(shell: &crate::shell::Shell, chain: u64) -> crate::chainpages::Next {
    let _ = (shell, chain);
    crate::chainpages::Next::Hold
}

pub fn chain_pick(s: &crate::settings::Settings, d: &crate::deploy::Deployment) -> crate::action::Action {
    let _ = s;
    crate::action::Action::ChooseNetwork { name: d.name.to_string() }
}

pub fn pick_rows() -> Vec<&'static str> {
    let mut rows: Vec<&'static str> = crate::deploy::of_kind(crate::deploy::Kind::Wizard).map(|d| d.name).collect();
    rows.push(crate::deploy::CUSTOM);
    rows.extend(crate::deploy::test_row().map(|d| d.name));
    rows
}

pub fn pick_label(name: &str) -> String {
    match crate::deploy::named(name) {
        Some(d) if crate::deploy::is_test_row(d.name) => format!("{} \u{b7} {}", crate::lang::t(crate::lang::Key::ChainTagTest), crate::lang::t(d.label)),
        Some(d) => crate::lang::t(d.label).to_string(),
        None => crate::lang::t(crate::lang::Key::U3Custom).to_string(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetPick(&'static str);

impl NetPick {
    pub fn of_name(name: &str) -> NetPick {
        if name == crate::deploy::CUSTOM {
            return NetPick(crate::deploy::CUSTOM);
        }
        NetPick(crate::deploy::named(name).map_or(crate::deploy::DEFAULT, |d| d.name))
    }

    pub fn name(self) -> &'static str {
        self.0
    }
}

pub fn untouched(machine: &crate::machine::Machine) -> String {
    let pick = crate::machine::pick(machine);
    if crate::deploy::named(&pick).is_some() { pick } else { crate::deploy::DEFAULT.to_string() }
}

#[derive(Clone, Debug)]
pub struct Asked {
    pub chain: u64,
    pub nodes: Vec<crate::chainx::Endpoint>,
    pub registry: String,
    pub from_block: u64,
    pub sender: String,
    pub index: Option<galeed_seal::ground::Chain>,
}

#[derive(Clone, Debug)]
pub struct Rooting {
    pub root: std::path::PathBuf,
    pub key: crate::key::Address,
    pub statement: String,
    pub found: Vec<(u64, Found)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Ledger(usize),
    None,
    Unasked(String),
}

pub fn row_record(chain: u64, registry: [u8; 20], from_block: u64, nodes: Vec<String>) -> galeed_seal::ground::Chain {
    let mut c = galeed_seal::ground::Chain { nodes, ..galeed_seal::ground::Chain::new(chain, galeed_seal::ground::Standing::Watch, registry, from_block) };
    seed_log_indexes(&mut c);
    c
}

fn preset_record(chain: u64) -> Option<galeed_seal::ground::Chain> {
    if cfg!(feature = "no-public-nodes") {
        return None;
    }
    let d = crate::deploy::KNOWN.iter().find(|d| d.chain_id == chain)?;
    Some(row_record(chain, d.registry_address().0, d.from_block, d.nodes.iter().map(|u| u.to_string()).collect()))
}

fn nodes_in(c: &galeed_seal::ground::Chain) -> Vec<crate::chainx::Endpoint> {
    c.nodes.iter().filter_map(|u| crate::chainx::Endpoint::parse(&format!("{}={u}", c.chain_id))).collect()
}

fn own_nodes(held: &[crate::chainx::Endpoint], chain: u64) -> Vec<crate::chainx::Endpoint> {
    let closed: Vec<String> = crate::own::CLOSED_NODES.iter().map(|u| u.to_string()).collect();
    held.iter().filter(|e| e.chain == chain && !closed.contains(&e.url.to_string())).cloned().collect()
}

fn read_at(s: Option<&crate::settings::Settings>, chain: u64) -> Option<(String, u64)> {
    match (s.and_then(|s| s.chain(chain)), galeed_cli::chain::row(chain)) {
        (Some(r), _) => Some((galeed::hexform::encode(&r.registry), r.from_block)),
        (None, Some(p)) => Some((galeed_cli::chain::REGISTRY.to_ascii_lowercase(), p.from_block)),
        (None, None) => None,
    }
}

pub fn asked_chains(s: &crate::settings::Settings) -> Vec<Asked> {
    let held = crate::chainx::nodes_of(s);
    let mut chains: Vec<u64> = galeed_cli::chain::ROWS.iter().map(|p| p.id).collect();
    for c in s.ground().chains() {
        if !chains.contains(&c) {
            chains.push(c);
        }
    }
    chains
        .into_iter()
        .filter_map(|c| {
            let mine = own_nodes(&held, c);
            let (nodes, index) = if mine.is_empty() { preset_record(c).map(|r| (nodes_in(&r), Some(r))).unwrap_or_default() } else { (mine, s.chain(c).cloned()) };
            let (registry, from_block) = read_at(Some(s), c)?;
            (!nodes.is_empty()).then_some(Asked { chain: c, nodes, registry, from_block, sender: String::new(), index })
        })
        .collect()
}

pub struct Called {
    pub chain: u64,
    pub nodes: Vec<crate::chainx::Endpoint>,
    pub registry: Option<String>,
    pub from_block: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unset {
    Nodes,
    Registry,
    FromBlock,
}

pub fn called_chains(s: Option<&crate::settings::Settings>, called: Option<Called>) -> Result<Vec<Asked>, Unset> {
    let mut out: Vec<Asked> = Vec::new();
    if let Some(s) = s {
        let held = crate::chainx::nodes_of(s);
        for c in s.ground().chains() {
            let nodes = own_nodes(&held, c);
            if let (false, Some((registry, from_block))) = (nodes.is_empty(), read_at(Some(s), c)) {
                out.push(Asked { chain: c, nodes, registry, from_block, sender: String::new(), index: s.chain(c).cloned() });
            }
        }
    }
    let Some(n) = called else { return Ok(out) };
    let at = out.iter().position(|a| a.chain == n.chain);
    let given = !n.nodes.is_empty();
    let nodes = if given { n.nodes } else { at.map(|i| out[i].nodes.clone()).unwrap_or_default() };
    if nodes.is_empty() {
        return Err(Unset::Nodes);
    }
    let known = read_at(s, n.chain);
    let registry = n.registry.or_else(|| known.as_ref().map(|k| k.0.clone())).ok_or(Unset::Registry)?;
    let from_block = n.from_block.or_else(|| known.as_ref().map(|k| k.1)).ok_or(Unset::FromBlock)?;
    let index = match (given, at) {
        (false, Some(i)) => out[i].index.clone(),
        _ => crate::key::Address::parse(&registry).map(|r| row_record(n.chain, r.0, from_block, nodes.iter().map(|e| e.url.to_string()).collect())),
    };
    let a = Asked { chain: n.chain, nodes, registry, from_block, sender: String::new(), index };
    match at {
        Some(i) => out[i] = a,
        None => out.push(a),
    }
    Ok(out)
}

pub fn ask_each(asks: Vec<Asked>) -> Vec<(u64, Found)> {
    crate::publish::asking();
    let each: Vec<galeed_chain::endpoints::Each<Asked>> = asks.into_iter().map(|a| galeed_chain::endpoints::Each::new(a.chain, a, Some(galeed_chain::patience::within(2)))).collect();
    galeed_chain::endpoints::each_chain(
        each,
        |_, a: Asked| -> Result<Vec<String>, String> { crate::scanx::anchored_by(&a.nodes, a.index, a.chain, &a.registry, a.from_block, &a.sender).map_err(|f| f.which().map_or_else(|| f.class().as_str().to_string(), |k| k.as_str().to_string())) },
        |_, _| {},
    )
    .into_iter()
    .map(|(c, got)| {
        (c, match got {
            galeed_chain::endpoints::Got::Read(hashes) if hashes.is_empty() => Found::None,
            galeed_chain::endpoints::Got::Read(hashes) => Found::Ledger(hashes.len()),
            galeed_chain::endpoints::Got::Failed(why) => Found::Unasked(why),
            galeed_chain::endpoints::Got::Late | galeed_chain::endpoints::Got::Lost => Found::Unasked(crate::fault::Known::Unreachable.as_str().to_string()),
        })
    })
    .collect()
}

fn unasked_confirmed() -> std::sync::MutexGuard<'static, Option<(String, Vec<u64>)>> {
    static SEEN: std::sync::Mutex<Option<(String, Vec<u64>)>> = std::sync::Mutex::new(None);
    SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn asked_by(asks: &[Asked], key: &str) -> Vec<Asked> {
    let sender = galeed::hexform::prefixed(key.to_ascii_lowercase().trim_start_matches("0x"));
    asks.iter().map(|a| Asked { sender: sender.clone(), ..a.clone() }).collect()
}

pub fn ledger_elsewhere(found: &[(u64, Found)], first: Option<u64>, key: &str) -> Result<(), crate::fault::Fault> {
    let mut seen = unasked_confirmed();
    judged(found, first, None, key, &mut seen)
}

fn numbers_of(chains: &[u64]) -> String {
    chains.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
}

fn on_chains(f: crate::fault::Fault, chains: &[u64]) -> crate::fault::Fault {
    match f.what_key() {
        Some(k) => f.said_as(Some(crate::lang::both_of(|| format!("{} \u{b7} {}", chains_said(chains), crate::lang::t(k))))),
        None => f,
    }
}

pub fn judged(found: &[(u64, Found)], first: Option<u64>, named: Option<u64>, key: &str, seen: &mut Option<(String, Vec<u64>)>) -> Result<(), crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    use crate::lang::Key;
    let key = key.to_ascii_lowercase();
    let on: Vec<u64> = found.iter().filter(|(_, f)| matches!(f, Found::Ledger(_))).map(|(c, _)| *c).collect();
    if !on.is_empty() {
        return Err(on_chains(Fault::known(Known::AlreadyRooted, numbers_of(&on)).worded(Some(Key::GenesisElsewhere), Some(Key::GenesisElsewhereNext)), &on));
    }
    if let Some(c) = named.filter(|c| found.iter().any(|(x, f)| x == c && matches!(f, Found::Unasked(_)))) {
        return Err(on_chains(Fault::known(Known::Unreachable, numbers_of(&[c])), &[c]));
    }
    let mut unasked: Vec<u64> = found.iter().filter(|(c, f)| matches!(f, Found::Unasked(_)) && Some(*c) != first && Some(*c) != named).map(|(c, _)| *c).collect();
    unasked.sort_unstable();
    if unasked.is_empty() {
        return Ok(());
    }
    if seen.as_ref() == Some(&(key.clone(), unasked.clone())) {
        *seen = None;
        return Ok(());
    }
    *seen = Some((key, unasked.clone()));
    Err(on_chains(Fault::known(Known::Unreachable, numbers_of(&unasked)).worded(Some(Key::GenesisUnasked), None), &unasked))
}


pub const UNASKED_FILE: &str = "genesis-unasked.txt";

fn unasked_at(home: &crate::home::Home) -> std::path::PathBuf {
    home.dir(crate::home::Slot::Desk).join(UNASKED_FILE)
}

fn unasked_kept(home: &crate::home::Home) -> Result<Option<(String, Vec<u64>)>, crate::fault::Fault> {
    let at = unasked_at(home);
    let raw = galeed_store::local::read_opt(&at).map_err(|e| crate::fault::classify(&e, &at.display().to_string()))?;
    Ok(raw.and_then(|raw| {
        let text = String::from_utf8_lossy(&raw);
        let (key, chains) = text.trim().split_once(' ')?;
        Some((key.to_string(), chains.split(',').filter_map(|c| c.parse().ok()).collect()))
    }))
}

fn keep_unasked(home: &crate::home::Home, seen: &Option<(String, Vec<u64>)>) -> Result<(), crate::fault::Fault> {
    let at = unasked_at(home);
    let done = match seen {
        Some((key, chains)) => {
            let line = format!("{key} {}\n", chains.iter().map(u64::to_string).collect::<Vec<_>>().join(","));
            galeed_store::local::write(&at, line.as_bytes())
        }
        None => match galeed_store::local::remove_file(&at) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        },
    };
    done.map_err(|e| crate::fault::classify(&e, &at.display().to_string()))
}

pub enum Genesis {
    Asked(Vec<u64>),
    Refused(galeed::json::Value),
    Unset(Unset),
}

pub fn genesis_asked(data: &std::path::Path, home: &str, key: &str, called: Option<Called>) -> Genesis {
    let named = called.as_ref().map(|c| c.chain);
    let home = crate::endpoints::family_home(data, home);
    let s = match home.as_ref().map(crate::settings::Settings::read) {
        Some(Err(f)) => return Genesis::Refused(crate::cli_family::fault_answer(&f)),
        Some(Ok(s)) => Some(s),
        None => None,
    };
    let asks = match called_chains(s.as_ref(), called) {
        Ok(a) => a,
        Err(u) => return Genesis::Unset(u),
    };
    if asks.is_empty() {
        return Genesis::Asked(Vec::new());
    }
    let found = ask_each(asked_by(&asks, key));
    let mut seen = match home.as_ref().map(unasked_kept).transpose() {
        Ok(s) => s.flatten(),
        Err(f) => return Genesis::Refused(crate::cli_family::fault_answer(&f)),
    };
    let got = judged(&found, s.as_ref().and_then(|s| s.chain_id()), named, key, &mut seen);
    if got.is_ok() {
        seen = None;
    }
    if let Some(Err(f)) = home.as_ref().map(|h| keep_unasked(h, &seen)) {
        return Genesis::Refused(crate::cli_family::fault_answer(&f));
    }
    match got {
        Ok(()) => Genesis::Asked(asks.iter().map(|a| a.chain).collect()),
        Err(f) => {
            let mut answer = crate::cli_family::fault_answer(&f);
            if f.which() == Some(crate::fault::Known::AlreadyRooted) {
                answer = galeed_cli::cmd::with(answer, galeed_cli::names::K_THEN, galeed_cli::cmd::s(galeed_cli::names::A_LEDGER_RETRIEVE));
            }
            Genesis::Refused(answer)
        }
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use crate::chainx::Checked;

    #[test]
    fn a_named_chain_is_asked_with_what_the_call_gives_and_a_chain_off_the_table_needs_its_registry_and_start() {
        let node = |c: u64| crate::chainx::Endpoint::parse(&format!("{c}=http://127.0.0.1:8545/")).unwrap();
        assert_eq!(called_chains(None, None).map(|a| a.len()), Ok(0), "没有家、没点名:一条都不问");
        let on_table = called_chains(None, Some(Called { chain: 1, nodes: vec![node(1)], registry: None, from_block: None })).unwrap();
        assert_eq!((on_table.len(), on_table[0].chain, on_table[0].registry.clone()), (1, 1, galeed_cli::chain::REGISTRY.to_ascii_lowercase()), "链表内的链取表上的登记合约与起始块");
        assert_eq!(called_chains(None, Some(Called { chain: 1, nodes: vec![], registry: None, from_block: None })).err(), Some(Unset::Nodes), "点了名没给节点、家里也没有:具名缺");
        assert_eq!(called_chains(None, Some(Called { chain: 424_301, nodes: vec![node(424_301)], registry: None, from_block: Some(0) })).err(), Some(Unset::Registry));
        assert_eq!(called_chains(None, Some(Called { chain: 424_301, nodes: vec![node(424_301)], registry: Some("0x5fbdb2315678afecb367f032d93f642f64180aa3".into()), from_block: None })).err(), Some(Unset::FromBlock));
        let off = called_chains(None, Some(Called { chain: 424_301, nodes: vec![node(424_301)], registry: Some("0x5fbdb2315678afecb367f032d93f642f64180aa3".into()), from_block: Some(7) })).unwrap();
        assert_eq!((off[0].chain, off[0].from_block), (424_301, 7));
        let bare = crate::settings::Settings::default();
        assert_eq!(called_chains(Some(&bare), None).map(|a| a.len()), Ok(0), "家里没有带节点的链:不问");
    }


    #[test]
    fn a_named_chain_not_asked_is_refused_by_name_each_time_and_a_home_chain_not_asked_lets_the_same_group_through_once_more() {
        let key = "0xabc";
        let mut seen = None;
        let rooted = judged(&[(1, Found::Ledger(1))], None, Some(1), key, &mut seen).unwrap_err();
        assert_eq!(rooted.which(), Some(crate::fault::Known::AlreadyRooted));
        for _ in 0..2 {
            let f = judged(&[(424_301, Found::Unasked("unreachable".into()))], None, Some(424_301), key, &mut seen).unwrap_err();
            assert_eq!(f.which(), Some(crate::fault::Known::Unreachable), "点名的链没问成:回回具名拒,不当没锚过");
            assert!(f.tail().contains("424301"), "{}", f.tail());
        }
        assert!(judged(&[(424_301, Found::None)], None, Some(424_301), key, &mut seen).is_ok(), "点名问成、没有锚:照建");
        let home = [(10, Found::Unasked("unreachable".into()))];
        assert_eq!(judged(&home, Some(1), None, key, &mut seen).unwrap_err().which(), Some(crate::fault::Known::Unreachable));
        assert_eq!(seen, Some((key.to_string(), vec![10])));
        assert!(judged(&home, Some(1), None, key, &mut seen).is_ok(), "同一组再来一次即许");
        assert!(judged(&[(1, Found::Unasked("unreachable".into()))], Some(1), None, key, &mut None).is_ok(), "首链没问成不拦");
    }

    #[test]
    fn the_group_let_through_once_more_is_kept_in_the_home_across_command_line_runs() {
        let dir = std::env::temp_dir().join(format!("t23-unasked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::home::lay(&dir).unwrap();
        let h = crate::home::Home::open(&dir).unwrap();
        assert_eq!(unasked_kept(&h), Ok(None));
        keep_unasked(&h, &Some(("0xabc".into(), vec![10, 424_301]))).unwrap();
        assert_eq!(unasked_kept(&h), Ok(Some(("0xabc".to_string(), vec![10, 424_301]))), "下一个进程读得回上一回拒的那一组");
        assert_eq!(std::fs::read(unasked_at(&h)).unwrap(), b"0xabc 10,424301\n", "没有钥匙库的家照 A1 那一判落明文");
        keep_unasked(&h, &None).unwrap();
        assert_eq!(unasked_kept(&h), Ok(None), "放行或建成之后清掉");
        keep_unasked(&h, &None).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn under_a_keybox_the_group_let_through_once_more_is_sealed_in_the_home_and_read_back_only_through_the_seal() {
        let (_turn, data, me) = crate::desk_port::bench::vault(&[0x32u8; 16], "judge");
        let h = crate::endpoints::family_home(&data, &me).expect("the judge's home is on record");
        let bare = me.trim_start_matches("0x").to_ascii_lowercase();
        keep_unasked(&h, &Some((me.clone(), vec![10, 424_301]))).unwrap();
        let raw = std::fs::read(unasked_at(&h)).expect("the record is on disk");
        assert!(crate::local::is_sealed(&raw), "钥匙库之下的家里这一记以本机封装写");
        let text = String::from_utf8_lossy(&raw).to_ascii_lowercase();
        assert!(!text.contains(&bare) && !text.contains("424301"), "盘上原字节里读不到这把钥的地址与链号");
        assert_eq!(unasked_kept(&h), Ok(Some((me.clone(), vec![10, 424_301]))), "下一个进程从盘上经封那一扇读得回");
        std::fs::write(unasked_at(&h), b"0xabc 10\n").unwrap();
        assert!(unasked_kept(&h).is_err(), "钥匙库之下换成明文的这一档读不成即具名答,不当没有");
        keep_unasked(&h, &None).unwrap();
        assert_eq!(unasked_kept(&h), Ok(None), "放行或建成之后清掉");
    }

    #[test]
    fn a_chain_is_named_by_its_own_name_then_by_the_table_and_a_chain_in_neither_has_none() {
        assert_eq!(chain_name(Some("示例链"), 424242).as_deref(), Some("示例链"));
        assert_eq!(chain_name(None, 1).as_deref(), Some(crate::lang::t(crate::lang::Key::DeployMainnet)), "a home on mainnet reads mainnet's name, not its number");
        assert_eq!(chain_name(None, 10).as_deref(), Some(crate::lang::t(crate::lang::Key::ChainOpMainnet)));
        assert_eq!(chain_name(Some(" "), 424242), None);
        assert_eq!(chain_name(None, 424242), None);
    }

    #[test]
    fn a_chains_book_is_its_records_own_else_the_literals_line_for_that_chain() {
        let bare = |chain: u64, book: Option<[u8; 20]>| galeed_seal::ground::Chain { book, ..galeed_seal::ground::Chain::new(chain, galeed_seal::ground::Standing::Write, [0; 20], 0) };
        let literal = |chain: u64| galeed::literals::succession_book(chain).and_then(|b| crate::key::Address::parse(&b)).map(|a| a.0);
        assert!(literal(1).is_some());
        assert_eq!(Contract::Book.at(&bare(1, None)), literal(1), "mainnet's record keeps no book; the book is the literals' line");
        assert_eq!(Contract::Book.at(&bare(10, None)), literal(10));
        assert_eq!(Contract::Book.at(&bare(424242, Some([7; 20]))), Some([7; 20]), "a custom chain's checked book is its record's own");
        assert_eq!(Contract::Book.at(&bare(1, Some([7; 20]))), Some([7; 20]));
        assert_eq!(Contract::Book.at(&bare(424242, None)), None);
    }

    #[test]
    fn the_two_required_contracts_are_pinned_to_the_registrys_code_hash_and_the_books_from_the_literals() {
        assert_eq!(Contract::Registry.pin(), DEPLOY_CODE_HASH);
        assert_eq!(Some(Contract::Book.pin()), galeed::literals::datum_text(galeed::literals::DATA_BOOK_CODE_HASH));
        assert!(!Contract::Book.pin().is_empty());
        assert_eq!(prefilled(Contract::Book, Some(10)), galeed::literals::succession_book(10).unwrap().to_ascii_lowercase(), "OP Mainnet's book from the literals");
        assert_eq!(prefilled(Contract::Book, Some(424242)), prefilled(Contract::Book, None), "a chain off the literals is prefilled with the same address");
        assert_eq!(prefilled(Contract::Registry, Some(424242)), galeed_cli::chain::REGISTRY.to_ascii_lowercase());
        let op = crate::deploy::of_kind(crate::deploy::Kind::Preset).next().unwrap();
        let cells = preset_cells(op);
        assert_eq!((cells[crate::chainpages::CHAIN].as_str(), cells[crate::chainpages::FROM].as_str()), ("10", "160086536"));
        assert_eq!(cells.len(), crate::chainpages::CONTRACTS + Contract::ALL.len());
    }

    #[test]
    fn a_check_with_one_contract_failing_names_that_contract_and_a_check_no_node_answered_is_unreachable() {
        let v = |reg: Checked, book: Checked| vec![(Contract::Registry, Check::Read(reg)), (Contract::Book, Check::Read(book))];
        assert!(said_of(&v(Checked::Pass(2), Checked::Pass(2))).is_none());
        for (reg, book, named) in [(Checked::NoContract, Checked::Pass(2), Contract::Registry), (Checked::Pass(2), Checked::NoContract, Contract::Book), (Checked::NotPinned, Checked::Pass(1), Contract::Registry)] {
            let (k, said) = said_of(&v(reg, book)).unwrap();
            assert_eq!(k, crate::fault::Known::ContractCheck);
            assert!(said.starts_with(crate::lang::t(named.label())), "{said}");
            assert!(!said.contains(crate::lang::t(if named == Contract::Registry { Contract::Book.label() } else { Contract::Registry.label() })), "only the failing one is named: {said}");
        }
        let (k, _) = said_of(&v(Checked::Down(Vec::new()), Checked::Down(Vec::new()))).unwrap();
        assert_eq!(k, crate::fault::Known::Unreachable);
        let f = check_said(&v(Checked::OtherChain("0xa".into()), Checked::Down(Vec::new()))).unwrap();
        assert_eq!(f.what_key(), Some(crate::lang::Key::FaultWhatWrongChain));
        assert_eq!(served_chain(&Check::Read(Checked::OtherChain("0xa".into()))), Some(10));
        assert_eq!(verdict_kind(&Check::Read(Checked::NotPinned)), "notPinned");
        let own = galeed_seal::ground::Chain::new(424_242, galeed_seal::ground::Standing::Watch, [0x11; 20], 0);
        let bare = check_contracts(&own, &[]);
        assert_eq!(bare, vec![(Contract::Registry, Check::NoNodes), (Contract::Book, Check::NoAddress)]);
        assert_eq!(said_of(&bare), Some((crate::fault::Known::Unreachable, crate::lang::t(crate::lang::Key::NoEndpointYet).to_string())), "victim: one with no node set, sent to look at a network that is up");
        let (_, said) = said_of(&vec![(Contract::Registry, Check::Read(Checked::Pass(2))), (Contract::Book, Check::NoAddress)]).unwrap();
        assert!(said.contains(crate::lang::t(crate::lang::Key::CheckNoAddress)) && !said.contains(crate::lang::t(crate::lang::Key::CheckNoContract)), "victim: one who never gave the address, sent to look at the contract: {said}");
    }

    #[test]
    fn the_wizard_and_the_identity_menu_list_mainnet_custom_and_test_mode_on_sepolia() {
        assert_eq!(pick_rows(), vec!["mainnet", crate::deploy::CUSTOM, "sepolia"]);
        assert!(pick_label("sepolia").contains(crate::lang::t(crate::lang::Key::ChainTagTest)));
        assert_eq!(pick_label(crate::deploy::CUSTOM), crate::lang::t(crate::lang::Key::U3Custom));
    }
}

#[cfg(test)]
mod same_key_tests {
    use super::*;

    #[test]
    fn a_key_already_on_this_machine_is_pointed_to_adding_the_network_like_the_ledger_found_on_a_chain() {
        let page = [crate::lang::t(crate::lang::Key::NavSettings), crate::lang::t(crate::lang::Key::SetChain)];
        for k in [crate::fault::Known::IdentityExists, crate::fault::Known::IdentityHereAs] {
            let next = k.next().map(crate::lang::t).unwrap_or_default();
            assert!(page.iter().all(|w| next.contains(w)), "{k:?} 的去处引到设置里的网络页:{next}");
        }
        let elsewhere = crate::lang::t(crate::lang::Key::GenesisElsewhereNext);
        assert!(page.iter().all(|w| elsewhere.contains(w)), "与链上那一道的去处同一处");
    }

    #[test]
    fn a_key_with_a_ledger_on_any_chain_starts_no_other_and_a_chain_not_asked_is_named_until_confirmed() {
        let key = "0x00000000000000000000000000000000000000c1";
        let had = ledger_elsewhere(&vec![(1, Found::None), (10, Found::Ledger(3))], Some(1), key).unwrap_err();
        assert_eq!((had.which(), had.what_key(), had.then_key()), (Some(crate::fault::Known::AlreadyRooted), Some(crate::lang::Key::GenesisElsewhere), Some(crate::lang::Key::GenesisElsewhereNext)), "有即不许创世,去处引到添链");
        assert!(had.human().contains(&chains_said(&[10])) && had.tail() == "10", "说出在哪条链;机器读的那一格只有链号:{had:?}");
        assert!(ledger_elsewhere(&vec![(1, Found::None), (10, Found::None)], Some(1), key).is_ok(), "各链都无即许");
        assert!(ledger_elsewhere(&vec![(1, Found::Ledger(1)), (10, Found::None)], Some(10), key).is_err(), "首链之外的链上有也拦");
        assert!(ledger_elsewhere(&vec![(1, Found::Unasked("E_UNREACHABLE".into())), (10, Found::None)], Some(1), key).is_ok(), "首链没问成不拦:锚首链时出口闸头一道读的就是它");
        let unasked = vec![(1, Found::None), (10, Found::Unasked("E_UNREACHABLE".into()))];
        let first = ledger_elsewhere(&unasked, Some(1), key).unwrap_err();
        assert_eq!((first.which(), first.what_key()), (Some(crate::fault::Known::Unreachable), Some(crate::lang::Key::GenesisUnasked)), "没问成点名");
        assert!(first.human().contains(&chains_said(&[10])) && first.tail() == "10");
        assert!(ledger_elsewhere(&unasked, Some(1), key).is_ok(), "人确认之后(再按一次)才许");
        assert!(ledger_elsewhere(&unasked, Some(1), key).is_err(), "确认只算那一次");
        assert!(ledger_elsewhere(&[], Some(1), key).is_ok(), "无处可问即照旧");
    }

    #[test]
    fn the_chains_asked_are_the_tables_rows_and_the_homes_own_each_with_its_nodes() {
        let mut s = crate::settings::Settings::default();
        let reg = crate::key::Address(galeed_cli::chain::registry_bytes());
        s.put_write_specs(galeed_cli::names::SEPOLIA, reg, 0, &[format!("{}=https://s.example", galeed_cli::names::SEPOLIA)]);
        s.put_chain(galeed_seal::ground::Chain { nodes: vec!["https://c.example".into()], ..galeed_seal::ground::Chain::new(424_248, galeed_seal::ground::Standing::Earlier, [0x77; 20], 4) });
        let got = asked_chains(&s);
        let chains: Vec<u64> = got.iter().map(|a| a.chain).collect();
        let want: Vec<u64> = if cfg!(feature = "no-public-nodes") { vec![galeed_cli::names::SEPOLIA, 424_248] } else { vec![galeed_cli::names::MAINNET, galeed_cli::names::SEPOLIA, galeed_cli::names::OP_MAINNET, galeed_cli::names::BASE, 424_248] };
        assert_eq!(chains, want, "链表各行(本机没节点的用预置节点)加这个家自己的链");
        let custom = got.iter().find(|a| a.chain == 424_248).unwrap();
        assert_eq!((custom.registry.clone(), custom.from_block), (galeed::hexform::encode(&[0x77; 20]), 4), "自定义链用它自己的登记合约与起始块");
    }
}

#[cfg(test)]
mod deploy_own {
    use crate::deploy::{CUSTOM, DEFAULT, KNOWN};

    #[test]
    fn each_preset_row_lists_its_nodes_read_in_one_place_and_a_build_without_public_nodes_has_none() {
        for d in KNOWN {
            if !cfg!(feature = "no-public-nodes") {
                assert_eq!(d.nodes.len(), 4, "{}: four nodes", d.name);
            }
            assert!(d.nodes.iter().all(|u| u.starts_with("https://")), "{:?}", d.nodes);
            assert_eq!(d.endpoint_specs(), d.nodes.iter().map(|u| format!("{}={u}", d.chain_id)).collect::<Vec<_>>());
            assert_eq!(super::preset_record(d.chain_id).map_or(0, |r| super::nodes_in(&r).len()), if cfg!(feature = "no-public-nodes") { 0 } else { d.nodes.len() }, "the chain is asked through the same row");
            assert_eq!(super::preset_cells(&d)[crate::chainpages::NODES], d.nodes.join("\n"), "the add-chain form and the wizard prefill the same row");
            let row = galeed_chain::deploy::ROWS.iter().find(|r| r.chain_id == d.chain_id).expect("one row each");
            if cfg!(feature = "no-public-nodes") {
                assert_eq!(d.nodes, &super::CLOSED_NODES[..], "a build kept off the net names no public node");
            } else {
                assert_eq!(d.nodes, row.nodes);
            }
        }
    }

    #[test]
    fn the_pinned_code_hash_is_the_registrys_datum() {
        assert_eq!(galeed::literals::datum_text(galeed::literals::DATA_REGISTRY_CODE_HASH).as_deref(), Some(super::DEPLOY_CODE_HASH));
    }

    #[test]
    fn a_fresh_identity_nobody_picked_a_network_for_takes_the_machines_last_row() {
        let mut m = crate::machine::Machine::default();
        assert_eq!(super::untouched(&m), DEFAULT, "本机没挑过即链表头一行");
        assert_eq!(DEFAULT, KNOWN[0].name);
        for d in &KNOWN {
            m.network = Some(d.name.to_string());
            assert_eq!(super::untouched(&m), d.name, "本机上次挑的那一行");
        }
        m.network = Some(CUSTOM.to_string());
        assert_eq!(super::untouched(&m), DEFAULT, "自定不是建家的一行");
    }

    #[test]
    fn the_deployments_are_the_chains_table_row_for_row() {
        let ids: Vec<u64> = KNOWN.iter().map(|d| d.chain_id).collect();
        assert_eq!(ids, galeed_cli::chain::ROWS.iter().map(|p| p.id).collect::<Vec<_>>());
        for (d, p) in KNOWN.iter().zip(galeed_cli::chain::ROWS.iter()) {
            assert_eq!((d.from_block, d.registry), (p.from_block, galeed_cli::chain::REGISTRY));
        }
    }

    #[test]
    fn a_homes_chain_is_kept_where_settings_are_written() {
        let (one, two) = (KNOWN[0].chain_id, KNOWN[1].chain_id);
        for (this, other) in [(one, two), (two, one)] {
            assert!(super::write_keeps_chain(None, Some(this)).is_ok(), "没链的家取哪一行都成");
            assert!(super::write_keeps_chain(Some(this), Some(this)).is_ok());
            let said = super::write_keeps_chain(Some(this), Some(other)).unwrap_err();
            assert!(said.said().contains(&other.to_string()), "{said:?}");
            assert!(super::write_keeps_chain(Some(this), None).is_err(), "改成没链也拒");
        }
        assert!(super::write_keeps_chain(None, None).is_ok());
        assert!(super::write_keeps_chain(None, Some(31337)).is_ok(), "t20:没链的家定到链表外的链,两种构建都许(检测在写之前)");
    }

    #[test]
    fn a_homes_chains_only_grow_and_its_write_chain_stays() {
        use galeed_seal::ground::{Chain, Standing};
        let reg = galeed_cli::chain::registry_bytes();
        let first = Chain::new(KNOWN[0].chain_id, Standing::Write, reg, 0);
        let added = Chain::new(galeed_cli::names::OP_MAINNET, Standing::Earlier, reg, 0);
        let custom = Chain { book: Some([0x55; 20]), ..Chain::new(424_245, Standing::Earlier, [0x66; 20], 3) };
        let keeps = |was: &[Chain], now: &[Chain]| super::home_keeps_chain(was, now);
        assert!(keeps(&[], &[first.clone()]).is_ok(), "光家定首链");
        assert!(keeps(&[first.clone()], &[first.clone(), added.clone()]).is_ok(), "添一条链表里的链");
        assert!(keeps(&[first.clone(), added.clone()], &[first.clone(), added.clone(), custom.clone()]).is_ok(), "添一条链表外的链");
        let dropped = keeps(&[first.clone(), added.clone()], &[first.clone()]).unwrap_err();
        assert_eq!((dropped.which(), dropped.tail().contains(&added.chain_id.to_string())), (Some(crate::fault::Known::ChainNotAdded), true), "少一条即拒,说出是哪条");
        let swapped = keeps(&[first.clone(), added.clone()], &[Chain { standing: Standing::Earlier, ..first.clone() }, Chain { standing: Standing::Write, ..added.clone() }]).unwrap_err();
        assert!(swapped.said().contains(&added.chain_id.to_string()), "第二条写入链顶替首链即拒:{swapped:?}");
        assert!(keeps(&[first.clone()], &[Chain { nodes: vec!["https://n.example".into()], ..first.clone() }, added]).is_ok(), "节点改了不算换链");
    }

    #[test]
    fn a_chain_picked_for_a_home_on_no_chain_takes_effect_or_is_refused_by_name() {
        use crate::action::Action;
        for d in KNOWN.iter() {
            let other = KNOWN.iter().map(|x| x.chain_id).find(|c| *c != d.chain_id).expect("another row");
            let bare = crate::settings::Settings::default();
            assert!(matches!(super::chain_pick(&bare, d), Action::ChooseNetwork { name } if name == d.name), "光家整行取");
            let mut s = crate::settings::Settings::default();
            s.put_write_specs(other, crate::key::Address(galeed_cli::chain::registry_bytes()), 0, &[format!("{other}=https://a.example")]);
            assert!(matches!(super::chain_pick(&s, d), Action::ChooseNetwork { name } if name == d.name), "有链的家也只走选网络那一写,别链由守卫具名拒");
            assert!(super::write_keeps_chain(s.chain_id(), Some(d.chain_id)).unwrap_err().said().contains(&d.chain_id.to_string()), "别链具名拒");
        }
    }
}

pub fn consent_hex(identity: &str) -> &str {
    let text = identity.trim();
    text.strip_prefix(galeed_glue::face::MARKER_PREFIX).unwrap_or(text)
}

pub fn consent_root(identity: &str) -> Option<crate::key::Address> {
    crate::key::Address::parse(consent_hex(identity))
}

pub fn consent_role(seat: crate::roles::Role) -> &'static str {
    let at = match seat {
        crate::roles::Role::Judge => 0,
        crate::roles::Role::Guild => 1,
        crate::roles::Role::Verifier => 2,
    };
    galeed_cli::names::CONSENT_ROLES[at]
}

pub fn update_check_set(on: bool) -> Result<crate::machine::Machine, crate::fault::Fault> {
    crate::machine::update(|m| m.update_check = on)
}

