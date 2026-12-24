use super::*;
use crate::fault::{Fault, Known};
use galeed_seal::ground::{Chain, Standing};

pub struct Cells<'a> {
    pub name: &'a str,
    pub chain: &'a str,
    pub from_block: &'a str,
    pub nodes: &'a str,
    pub rest: &'a str,
    pub log_indexes: &'a str,
    pub registry: &'a str,
    pub revocations: &'a str,
    pub book: &'a str,
}

fn address(typed: &str) -> Result<[u8; 20], Fault> {
    Address::parse(typed).map(|a| a.0).ok_or_else(|| Fault::known(Known::AddressShape, typed.trim().to_string()))
}

pub fn record_of(c: &Cells) -> Result<Chain, Fault> {
    let chain_id = crate::fault::whole_within_ceiling(c.chain, crate::lang::Key::Tail024)?;
    let from_block = if crate::own::finds_start(c.from_block) { 0 } else { crate::fault::whole_within_ceiling(c.from_block, crate::lang::Key::Tail025)? };
    let registry = address(c.registry)?;
    let book = address(c.book)?;
    let mut nodes: Vec<String> = Vec::new();
    for u in c.nodes.split_whitespace() {
        if galeed_net::parse(u).is_none() {
            return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::chainx::address_said(u))));
        }
        if !nodes.iter().any(|x| x == u) {
            nodes.push(u.to_string());
        }
    }
    if nodes.is_empty() {
        return Err(Fault::known(Known::FieldMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::TailReadNetNodes).to_string())));
    }
    let mut log_indexes: Vec<String> = Vec::new();
    for u in c.log_indexes.split_whitespace() {
        let url = crate::own::index_spelled(chain_id, &registry, super::archive::log_index_url(chain_id, u)?);
        if !log_indexes.contains(&url) {
            log_indexes.push(url);
        }
    }
    let name = match galeed_cli::chain::row(chain_id) {
        Some(_) => None,
        None => Some(c.name.trim().to_string()).filter(|n| !n.is_empty()),
    };
    let mut record = Chain { name, nodes, log_indexes, book: Some(book), ..Chain::new(chain_id, Standing::Watch, registry, from_block) };
    crate::own::index_offered(&mut record, false);
    Ok(record)
}

fn record_kept(c: &Cells, index_cleared: bool) -> Result<Chain, Fault> {
    let mut record = record_of(c)?;
    if index_cleared {
        crate::own::index_offered(&mut record, true);
    }
    Ok(record)
}

static UNFOUND: std::sync::Mutex<Vec<(Vec<String>, galeed_venue::deployment::NoFirst)>> = std::sync::Mutex::new(Vec::new());

fn unfound_put(cells: &[String], e: galeed_venue::deployment::NoFirst) {
    let mut all = UNFOUND.lock().unwrap_or_else(|p| p.into_inner());
    all.retain(|(c, _)| c != cells);
    all.push((cells.to_vec(), e));
}

fn unfound_take(cells: &[String]) -> Option<galeed_venue::deployment::NoFirst> {
    let mut all = UNFOUND.lock().unwrap_or_else(|p| p.into_inner());
    let at = all.iter().position(|(c, _)| c == cells)?;
    Some(all.remove(at).1)
}

pub fn cells_of(c: &Chain) -> Vec<String> {
    let mut cells = vec![c.name.clone().unwrap_or_default(), c.chain_id.to_string(), c.from_block.to_string(), c.nodes.join("\n"), String::new(), c.log_indexes.join(" ")];
    cells.extend(crate::own::Contract::ALL.iter().map(|k| k.at(c).map(|a| galeed::hexform::encode(&a)).unwrap_or_default()));
    cells
}

impl Cells<'_> {
    pub fn table(&self) -> Vec<String> {
        [self.name, self.chain, self.from_block, self.nodes, self.rest, self.log_indexes, self.registry, self.book].iter().map(|x| x.to_string()).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Watch,
    Write,
    Test,
}

fn rest_asks(shell: &Shell, base: &str) -> bool {
    let keys = &shell.machine.rest_keys;
    !galeed_chain::rest::needs_key(base) || galeed_chain::rest::service_key(base).is_some_and(|s| keys.of(&s).is_some_and(|k| !k.is_empty()) || galeed_chain::rest::file_gives(&s))
}

pub(super) fn check_nodes(shell: &Shell, c: &Chain) -> Vec<String> {
    let mut out = c.nodes.clone();
    if shell.settings.rest_on {
        out.extend(c.rest.iter().filter(|b| rest_asks(shell, b)).map(|b| galeed_chain::rest::lane(b, c.chain_id)));
    }
    out
}

pub(super) fn read_chains(shell: &mut Shell) -> Result<Spawned, Fault> {
    let chains: Vec<(Chain, Vec<String>)> = shell.settings.chains.iter().filter(|c| c.standing.anchors()).map(|c| (c.clone(), check_nodes(shell, c))).collect();
    if chains.is_empty() {
        return Err(Fault::known(Known::NoChainId, String::new()));
    }
    Ok(shell.tasks.spawn(Kind::ChainReads, move || {
        crate::task::stage_at(Kind::ChainReads, 0);
        let total = chains.len() as u64;
        let mut done = 0u64;
        let each: Vec<galeed_chain::endpoints::Each<(Chain, Vec<String>)>> = chains.into_iter().map(|(c, n)| galeed_chain::endpoints::Each::new(c.chain_id, (c, n), Some(galeed_chain::patience::within(6)))).collect();
        let got = galeed_chain::endpoints::each_chain(each, |_, (c, nodes): (Chain, Vec<String>)| Ok::<_, ()>(crate::own::check_contracts(&c, &nodes)), |chain, got| {
            done += 1;
            crate::task::count(Kind::ChainReads, done, total);
            crate::task::land_part(Done::ChainRead { chain, verdicts: verdicts_of(got) });
        });
        Ok(Done::ChainsRead(got.iter().map(|(c, g)| (*c, verdicts_of(g))).collect()))
    }))
}

fn verdicts_of(got: &galeed_chain::endpoints::Got<crate::own::Verdicts, ()>) -> crate::own::Verdicts {
    match got {
        galeed_chain::endpoints::Got::Read(v) => v.clone(),
        _ => crate::own::Contract::ALL.into_iter().map(|k| (k, crate::own::Check::Read(crate::chainx::Checked::Down(Vec::new())))).collect(),
    }
}

fn may_add(shell: &Shell, chain: u64) -> Result<(), Fault> {
    shell.may_save_settings()?;
    if shell.settings.test_mode() && crate::deploy::listed(chain) {
        return Err(Fault::known(Known::TestModeFixed, chain.to_string()).worded(Some(crate::lang::Key::FaultWhatTestModeListed), Some(crate::lang::Key::FaultNextTestModeListed)));
    }
    if shell.settings.chain(chain).is_some_and(|c| c.standing.anchors()) {
        return Err(Fault::known(Known::NetworkListed, chain.to_string()));
    }
    if shell.settings.chains.iter().any(|c| c.standing == Standing::Watch && c.chain_id != chain) {
        return Err(Fault::known(Known::InFlight, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::CarryOther).to_string())));
    }
    Ok(())
}

fn spawn_check(shell: &mut Shell, cells: &Cells, record: Chain, then: Then) -> Spawned {
    let nodes = check_nodes(shell, &record);
    let table = cells.table();
    let find = then != Then::Test && crate::own::finds_start(cells.from_block);
    shell.chain_check = None;
    shell.desk.start_unfound = None;
    shell.tasks.spawn(Kind::ChainCheck, move || {
        crate::task::stage_at(Kind::ChainCheck, 0);
        let verdicts = crate::own::check_contracts(&record, &nodes);
        let mut record = record;
        if find && crate::own::check_said(&verdicts).is_none() {
            match crate::own::registry_start(&record) {
                Ok(n) => record.from_block = n,
                Err(e) => unfound_put(&table, e),
            }
        }
        Ok(Done::ChainChecked { cells: table, record, verdicts, then })
    })
}

pub(super) fn add_chain(shell: &mut Shell, cells: &Cells, index_cleared: bool) -> Result<Spawned, Fault> {
    shell.may_save_settings()?;
    let record = record_kept(cells, index_cleared)?;
    may_add(shell, record.chain_id)?;
    Ok(spawn_check(shell, cells, record, Then::Watch))
}

pub(super) fn test_chain(shell: &mut Shell, cells: &Cells) -> Result<Spawned, Fault> {
    let record = record_of(cells)?;
    Ok(spawn_check(shell, cells, record, Then::Test))
}

fn may_choose(shell: &Shell) -> Result<(), Fault> {
    shell.may_save_settings()?;
    if shell.rooted {
        let have = shell.settings.chain_id().map(|c| c.to_string()).unwrap_or_default();
        return Err(Fault::known(Known::NetworkOtherChain, format!("{} {have}", crate::deploy::CUSTOM)));
    }
    Ok(())
}

pub(super) fn choose_chain(shell: &mut Shell, cells: &Cells, index_cleared: bool) -> Result<Spawned, Fault> {
    may_choose(shell)?;
    let record = record_kept(cells, index_cleared)?;
    Ok(spawn_check(shell, cells, record, Then::Write))
}

pub fn chain_checked(shell: &mut Shell, cells: &[String], record: &Chain, verdicts: &crate::own::Verdicts, then: Then) -> bool {
    shell.chain_check = Some(crate::chainpages::Judged { cells: cells.to_vec(), each: verdicts.clone() });
    shell.chain_saved = None;
    if let Some(f) = crate::own::check_said(verdicts) {
        shell.faults.push(f);
        return true;
    }
    if then == Then::Test {
        return true;
    }
    if let Some(e) = unfound_take(cells) {
        let said = crate::own::start_said(&e);
        shell.desk.start_unfound = Some((cells.to_vec(), said));
        shell.faults.push(Fault::known(Known::FieldMissing, crate::lang::both_of(|| crate::own::start_said(&e))));
        return true;
    }
    if then == Then::Watch && crate::own::chain_before_add(shell, record.chain_id) == crate::chainpages::Next::Hold {
        shell.desk.carry_ready = Some(record.clone());
        return true;
    }
    let saved = match then {
        Then::Watch => Ok(()),
        Then::Write => write_first(shell, record),
        Then::Test => Ok(()),
    };
    if let Err(f) = &saved {
        shell.faults.push(f.clone());
    }
    shell.chain_saved = Some(saved);
    true
}

fn write_first(shell: &mut Shell, record: &Chain) -> Result<(), Fault> {
    let c = crate::deploy::Custom {
        name: record.name.clone(),
        chain_id: record.chain_id,
        registry: crate::key::Address(record.registry),
        from_block: record.from_block,
        endpoints: record.specs(),
        revocations: None,
        book: record.book.map(crate::key::Address),
        rest: Vec::new(),
        log_indexes: crate::own::said_log_indexes(record),
    };
    shell.machine = crate::machine::update(|m| m.network = Some(crate::deploy::CUSTOM.to_string()))?;
    shell.desk.custom_chain = Some(c);
    Ok(())
}

pub fn custom_settle(shell: &mut Shell) {
    let Some(c) = shell.desk.custom_chain.clone() else { return };
    let Ok(Some(reg)) = crate::register::read() else { return };
    let waiting = |r: &crate::identity::Row| r.network.as_ref().is_some_and(|n| n.name() == crate::deploy::CUSTOM && n.custom().is_none());
    let Some(row) = reg.rows.iter().find(|r| waiting(r)).cloned() else { return };
    if crate::register::change_listed(|reg| crate::identity::remember_custom(reg, &row.id, c.clone())).is_err() {
        return;
    }
    if let Ok(v) = crate::register::view() {
        shell.seat_identities(Some(v));
    }
    shell.desk.custom_chain = None;
    let ours = shell.home.as_ref().and_then(|h| crate::identity::owner_of(&reg, h.root())).is_some_and(|(r, _)| r.id == row.id);
    if ours && shell.settings.bare() && shell.settings_writable() {
        let _ = super::identity::choose_network(shell, crate::deploy::CUSTOM);
    }
}

fn chain_of(typed: &str) -> Result<u64, Fault> {
    crate::fault::whole_within_ceiling(typed, crate::lang::Key::Tail024)
}

pub(super) fn fill_log_indexes(shell: &mut Shell) {
    if !shell.settings_writable() {
        return;
    }
    let mut next = shell.settings.chains.clone();
    if !next.iter_mut().fold(false, |any, c| crate::own::seed_log_indexes(c) | any) {
        return;
    }
    let _ = shell.commit_settings(|s| s.chains = next);
}

pub(super) fn remove_chain(shell: &mut Shell, chain: &str) -> Result<u64, Fault> {
    let c = chain_of(chain)?;
    match shell.settings.chain(c) {
        None => Err(Fault::known(Known::ChainNotAdded, c.to_string())),
        Some(_) => Err(Fault::known(Known::ChainKept, c.to_string()).worded(Some(crate::lang::Key::FaultWhatChainKeptHere), None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells<'a>(chain: &'a str, from: &'a str, nodes: &'a str, registry: &'a str, book: &'a str) -> Cells<'a> {
        Cells { name: "x", chain, from_block: from, nodes, rest: "", log_indexes: "", registry, revocations: "", book }
    }

    #[test]
    fn a_home_in_test_mode_adds_a_custom_chain_as_any_home_and_a_main_network_chain_is_named() {
        let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x5du8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| {
            s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()]);
            s.testing = true;
        })
        .expect("a home in test mode");
        assert!(may_add(&sh, 424_263).is_ok(), "victim: one running several chains from a home in test mode, refused at the first step");
        let main = crate::deploy::of_kind(crate::deploy::Kind::Preset).next().expect("the preset").chain_id;
        let f = may_add(&sh, main).expect_err("a main network's chain in a home in test mode");
        assert_eq!(f.which(), Some(Known::TestModeFixed));
        sh.commit_settings(|s| s.testing = false).expect("out of test mode");
        assert!(may_add(&sh, main).is_ok(), "a home not in test mode adds the preset as before");
    }

    #[test]
    fn an_empty_start_block_is_left_to_be_found_and_a_typed_one_is_taken_as_typed() {
        let reg = "0x5da2894fc5260832330305f50f948401b3c904d8";
        let book = "0x3db7c505dd25361f1a66f6c5bd96b48df27f668c";
        assert_eq!(record_of(&cells("424242", " ", "https://a.example", reg, book)).unwrap().from_block, 0);
        assert!(crate::own::finds_start(" "));
        assert_eq!(record_of(&cells("424242", "0", "https://a.example", reg, book)).unwrap().from_block, 0, "a typed 0 stands as typed");
        assert!(!crate::own::finds_start("0"));
        let table = cells("424242", "", "https://a.example", reg, book).table();
        unfound_put(&table, galeed_venue::deployment::NoFirst::OneNode);
        assert_eq!(unfound_take(&cells("424242", "", "https://b.example", reg, book).table()), None, "kept for the cells it was asked for only");
        assert_eq!(unfound_take(&table), Some(galeed_venue::deployment::NoFirst::OneNode));
        assert_eq!(unfound_take(&table), None, "taken once");
    }

    #[test]
    fn a_typed_chain_becomes_a_record_being_added_and_each_bad_cell_is_refused_by_its_name() {
        let reg = "0x5da2894fc5260832330305f50f948401b3c904d8";
        let book = "0x3db7c505dd25361f1a66f6c5bd96b48df27f668c";
        let r = record_of(&cells("424242", "7", "https://a.example https://a.example http://b.example", reg, book)).unwrap();
        assert_eq!((r.chain_id, r.from_block, r.standing), (424242, 7, Standing::Watch));
        assert_eq!(r.nodes, vec!["https://a.example".to_string(), "http://b.example".to_string()], "a node typed twice is kept once");
        assert_eq!(r.name.as_deref(), Some("x"), "a chain off the table keeps the name typed");
        assert_eq!(r.book.map(|b| galeed::hexform::encode(&b)), Some(book.to_string()));
        assert_eq!(record_of(&cells("10", "0", "https://o.example", reg, book)).unwrap().name, None, "a chain of the table is named by the table");
        assert!(record_of(&cells("x", "0", "https://o.example", reg, book)).is_err(), "chain id not a number");
        assert!(record_of(&cells("10", "y", "https://o.example", reg, book)).is_err(), "start block not a number");
        assert_eq!(record_of(&cells("10", "0", "", reg, book)).unwrap_err().which(), Some(Known::FieldMissing), "no node");
        assert_eq!(record_of(&cells("10", "0", "ftp://o.example", reg, book)).unwrap_err().which(), Some(Known::SettingsShape), "a node that is no node");
        assert_eq!(record_of(&cells("10", "0", "https://o.example", "0x12", book)).unwrap_err().which(), Some(Known::AddressShape), "registry not an address");
        assert_eq!(record_of(&cells("10", "0", "https://o.example", reg, "")).unwrap_err().which(), Some(Known::AddressShape), "book not an address");
        let back = cells_of(&r);
        assert_eq!(back[crate::chainpages::CHAIN], "424242");
        assert_eq!(back[crate::chainpages::CONTRACTS + 1], book);
    }
}
