use std::path::Path;

pub fn home_follows(from: &Path, to: &Path) -> Result<(), crate::fault::Fault> {
    crate::desk_port::home_moved(from, to)?;
    crate::account::forget();
    Ok(())
}

pub fn on_chain(shell: &crate::shell::Shell, rows: &[crate::ledgerx::Row]) -> Vec<(String, u64)> {
    use crate::ledgerx::Lamp;
    rows.iter().filter(|r| r.lamp == Lamp::Anchored && shell.queue.step_of(&r.id).is_some_and(|s| !s.in_flight())).map(|r| (r.id.clone(), shell.queue.chain)).collect()
}

pub fn owed(shell: &crate::shell::Shell, rows: &[crate::ledgerx::Row]) -> Vec<(String, bool)> {
    use crate::ledgerx::Lamp;
    let Some(a) = crate::onchain::whole_reading(shell) else { return Vec::new() };
    let local: Vec<String> = rows.iter().filter(|r| matches!(r.lamp, Lamp::Landed | Lamp::Included) && !crate::onchain::held(shell, &r.id)).map(|r| r.id.clone()).collect();
    shell.home.as_ref().map_or_else(Vec::new, |h| crate::onchain::owed_at(h, &a.report, &local)).into_iter().map(|id| (id, false)).collect()
}



pub fn receipts_behind(shell: &crate::shell::Shell) -> Vec<String> {
    let Some(a) = shell.audit.as_ref() else { return Vec::new() };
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

pub const DEPLOYMENTS: [crate::deploy::Deployment; 2] = [MAINNET, SEPOLIA];

const MAINNET: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "mainnet",
    label: crate::lang::Key::DeployMainnet,
    chain_id: galeed_cli::chain::ROWS[0].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[0].from_block,
    nodes: preset(["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io"]),
    own: (),
};

const SEPOLIA: crate::deploy::Deployment = crate::deploy::Deployment {
    name: "sepolia",
    label: crate::lang::Key::DeploySepolia,
    chain_id: galeed_cli::chain::ROWS[1].id,
    registry: galeed_cli::chain::REGISTRY,
    from_block: galeed_cli::chain::ROWS[1].from_block,
    nodes: preset(["https://sepolia.gateway.tenderly.co", "https://rpc.sepolia.ethpandaops.io"]),
    own: (),
};

const fn preset(public: [&'static str; 2]) -> [&'static str; 2] {
    if cfg!(feature = "no-public-nodes") { CLOSED_NODES } else { public }
}

pub const CLOSED_NODES: [&str; 2] = ["https://127.0.0.1:1", "https://127.0.0.1:2"];

pub type DeployOwn = ();

pub const DEPLOY_DEFAULT: &str = DEPLOYMENTS[0].name;

pub const DEPLOY_CODE_HASH: &str = "0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443";

pub fn home_keeps_chain(was: Option<u64>, chain_id: Option<u64>, endpoints: &[String]) -> Result<(), crate::fault::Fault> {
    let unlisted = |c: u64| galeed_cli::chain::FIXED && galeed_cli::chain::row(c).is_none();
    let node_chain = || endpoints.iter().filter_map(|e| galeed_chain::rpc::endpoint_spec(e).ok()).map(|(c, _)| c).find(|c| Some(*c) != chain_id);
    let other = match (was, chain_id) {
        (Some(w), now) if now != Some(w) => Some(now.unwrap_or(0)),
        (_, Some(c)) if unlisted(c) => Some(c),
        (_, Some(_)) => node_chain(),
        (_, None) => None,
    };
    match other {
        Some(c) => Err(crate::fault::Fault::unknown(crate::lang::with_detail(crate::lang::t(crate::lang::Key::EndpointsOtherChain), c.to_string()))),
        None => Ok(()),
    }
}

pub fn chosen_keeps_chain(shell: &crate::shell::Shell, name: &str) -> Result<(), crate::fault::Fault> {
    let was = shell.home.as_ref().and(shell.settings.chain_id);
    home_keeps_chain(was, crate::deploy::named(name).map(|d| d.chain_id), &[])
}

pub fn chain_pick(s: &crate::settings::Settings, d: &crate::deploy::Deployment) -> crate::action::Action {
    if s.registry.is_none() && s.endpoints.is_empty() {
        crate::action::Action::ChooseNetwork { name: d.name.to_string() }
    } else {
        crate::action::Action::SetBasis { chain: d.chain_id.to_string(), registry: d.registry.to_ascii_lowercase(), from_block: d.from_block.to_string() }
    }
}

pub fn untouched(machine: &crate::machine::Machine) -> String {
    let pick = crate::machine::pick(machine);
    if crate::deploy::named(&pick).is_some() { pick } else { crate::deploy::DEFAULT.to_string() }
}

#[cfg(test)]
mod deploy_own {
    use crate::deploy::{CUSTOM, DEFAULT, KNOWN};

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
            assert!(super::home_keeps_chain(None, Some(this), &[format!("{this}=https://a.example")]).is_ok(), "没链的家取哪一行都成");
            assert!(super::home_keeps_chain(Some(this), Some(this), &[format!("{this}=https://a.example")]).is_ok());
            let said = super::home_keeps_chain(Some(this), Some(other), &[]).unwrap_err();
            assert!(said.said().contains(&other.to_string()), "{said:?}");
            assert!(super::home_keeps_chain(Some(this), None, &[]).is_err(), "改成没链也拒");
            assert!(super::home_keeps_chain(Some(this), Some(this), &[format!("{other}=https://a.example")]).is_err(), "别链的节点拒");
        }
        assert!(super::home_keeps_chain(None, None, &[]).is_ok());
        assert_eq!(super::home_keeps_chain(None, Some(31337), &[]).is_err(), galeed_cli::chain::FIXED, "链表外的链");
    }

    #[test]
    fn a_chain_picked_for_a_home_on_no_chain_takes_effect_or_is_refused_by_name() {
        use crate::action::Action;
        for (i, d) in KNOWN.iter().enumerate() {
            let other = KNOWN[1 - i].chain_id;
            let bare = crate::settings::Settings::default();
            assert!(matches!(super::chain_pick(&bare, d), Action::ChooseNetwork { name } if name == d.name), "光家整行取");
            for nodes in [vec![format!("{}=https://a.example", d.chain_id)], vec![format!("{other}=https://a.example")]] {
                let s = crate::settings::Settings { endpoints: nodes.clone(), ..Default::default() };
                let Action::SetBasis { chain, registry, from_block } = super::chain_pick(&s, d) else { panic!("手填的家走依据那一写") };
                assert_eq!((chain, registry, from_block), (d.chain_id.to_string(), d.registry.to_ascii_lowercase(), d.from_block.to_string()));
                let judged = super::home_keeps_chain(None, Some(d.chain_id), &nodes);
                if nodes[0].starts_with(&format!("{other}=")) {
                    assert!(judged.unwrap_err().said().contains(&other.to_string()), "别链节点具名拒");
                } else {
                    assert!(judged.is_ok(), "同链节点即生效");
                }
            }
        }
    }
}
