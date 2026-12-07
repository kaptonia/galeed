use super::*;

pub(super) fn reconcile(root: &std::path::Path) -> Result<Done, crate::fault::Fault> {
    crate::task::stage_at(crate::task::Kind::Reconcile, 0);
    let home = crate::home::Home::open(root)?;
    let v = crate::auditx::offline(&home)?;
    Ok(Done::Reconciled { label: v.label, complete: v.complete, entries: v.entries })
}

pub(super) fn read_chain(eps: &[crate::chainx::Endpoint], who: &crate::key::Address, chain: Option<u64>) -> Result<Done, crate::fault::Fault> {
    crate::task::stage_at(crate::task::Kind::Chain, 0);
    let _shown = galeed_chain::nodes::shown();
    let Some(chain) = chain.or_else(|| eps.first().map(|e| e.chain)) else {
        return Err(crate::fault::Fault::known(crate::fault::Known::NoEndpoint, String::new()));
    };
    let (wei, reading) = crate::chainx::balance(eps, chain, who)?;
    let head_time = crate::scanx::serving_time(eps, chain).ok();
    Ok(Done::Chain {
        gas_wei: Some(wei),
        sources: reading.sources,
        single_source: reading.single_source,
        unanswered: reading.unanswered,
        differed: reading.differed,
        head_time,
    })
}

fn endpoints_typed(specs: &str) -> Result<Vec<crate::chainx::Endpoint>, crate::fault::Fault> {
    specs.split_whitespace().enumerate().map(|(i, one)| crate::chainx::typed(one).map_err(|said| crate::fault::Fault::known(crate::fault::Known::SettingsShape, node_named(i, said)))).collect()
}

fn node_named(i: usize, said: String) -> String {
    crate::lang::with_detail(&format!("{} {}", crate::lang::t(crate::lang::Key::SetNodes), i + 1), said)
}


#[cfg(test)]
mod node_cell_tests {
    #[test]
    fn another_chains_nodes_are_refused_in_the_tables_sentence() {
        let f = super::other_chain();
        assert_eq!(f.human(), crate::lang::t(crate::lang::Key::EndpointsOtherChain));
        assert_eq!(f.tail(), crate::endpoints::OTHER_CHAIN);
        assert_eq!(crate::lang::Key::of_said(crate::endpoints::OTHER_CHAIN), Some(crate::lang::Key::EndpointsOtherChain), "the same sentence as every reader of the name");
    }

    #[test]
    fn a_refused_node_is_named_with_its_place_in_the_cell() {
        use crate::lang::{t, Key};
        assert_eq!(super::endpoints_typed("1=http://127.0.0.1:8545 1=http://localhost:8545").map(|v| v.len()).ok(), Some(2));
        let bad = super::endpoints_typed("1=http://127.0.0.1:8545 1=http://a:8545,1=http://b:8545").expect_err("a comma is no separator");
        assert!(bad.tail().starts_with(&format!("{} 2", t(Key::SetNodes))), "{}", bad.tail());
    }
}

fn other_chain() -> crate::fault::Fault {
    crate::fault::Fault::unknown(crate::lang::t(crate::lang::Key::EndpointsOtherChain)).retold(crate::endpoints::OTHER_CHAIN)
}

pub(super) fn set_log_asks(shell: &mut Shell, n: u64) -> Result<u64, crate::fault::Fault> {
    if !galeed_chain::action::asks_within(n) {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::LogAsksRange).to_string())));
    }
    shell.commit_settings(|s| s.log_asks = Some(n))?;
    galeed_chain::action::take_asks_cap(n);
    Ok(n)
}

pub(super) fn set_endpoints(shell: &mut Shell, specs: &str) -> Result<usize, crate::fault::Fault> {
    let typed = endpoints_typed(specs)?;
    let said = match typed.first().map(|e| e.chain) {
        Some(c) if typed.iter().any(|e| e.chain != c) => return Err(other_chain()),
        Some(c) if shell.settings.chain_id().is_some_and(|home| home != c) && shell.settings.chain(c).is_some() => return other_nodes(shell, c, &typed),
        Some(c) if shell.settings.chain_id().is_some_and(|home| home != c) => return Err(other_chain()),
        Some(c) if shell.settings.chain_id().is_none() => Some(c),
        _ => None,
    };
    let specs: Vec<String> = typed.iter().map(|e| e.spec()).collect();
    shell.commit_settings(|s| {
        s.network = None;
        if let Some(c) = said.or(s.chain_id()) {
            let (registry, from_block) = s.chain(c).map(|x| (crate::key::Address(x.registry), x.from_block)).unwrap_or((crate::key::Address(galeed_cli::chain::registry_bytes()), 0));
            s.put_write_specs(c, registry, from_block, &specs);
        }
    })?;
    let eps = crate::chainx::nodes_of(&shell.settings);
    endpoints_changed(shell, eps);
    if let Err(f) = remember_custom(shell) {
        shell.faults.push(f);
    }
    Ok(shell.endpoints.len())
}

fn other_nodes(shell: &mut Shell, chain: u64, typed: &[crate::chainx::Endpoint]) -> Result<usize, crate::fault::Fault> {
    let mut nodes: Vec<String> = Vec::new();
    for (c, u) in typed.iter().filter_map(|e| galeed_seal::ground::node_of(&e.spec())) {
        if c == chain && !u.is_empty() && !nodes.contains(&u) {
            nodes.push(u);
        }
    }
    shell.commit_settings(|s| {
        if let Some(x) = s.chain_mut(chain) {
            x.nodes = nodes.clone();
        }
    })?;
    shell.chain_reads.retain(|(c, _)| *c != chain);
    Ok(nodes.len())
}

pub(super) fn watched_changed(shell: &mut Shell, chains: &[u64]) {
    shell.chain_gas.forget(chains);
}

pub(super) fn endpoints_changed(shell: &mut Shell, eps: Vec<crate::chainx::Endpoint>) {
    shell.endpoints = eps;
    shell.chain_read_at = None;
    shell.status = None;
    shell.audit = None;
    shell.audit_asked = None;
    shell.tail_asked = None;
    let chain = shell.settings.chain_id();
    if let Some(r) = shell.remembered.as_mut() {
        r.rows.retain(|(_, (c, _))| Some(*c) == chain);
    }
    shell.chain = None;
    shell.failed.remove(&Kind::Chain);
    shell.tasks.nodes_moved();
    if shell.anchor.is_some() && !shell.endpoints.is_empty() {
        let _ = apply(shell, Action::ReadChain);
    }
    shell.stale_rows();
    tail_if_due(shell);
}

pub(super) fn adopt_network(shell: &mut Shell, n: crate::deploy::Network, testing: Option<bool>) -> Result<(), crate::fault::Fault> {
    shell.commit_settings(|s| {
        network_into(s, n);
        if let Some(t) = testing {
            s.testing = t;
        }
    })?;
    let eps = crate::chainx::nodes_of(&shell.settings);
    endpoints_changed(shell, eps);
    Ok(())
}

pub(super) fn network_into(s: &mut crate::settings::Settings, n: crate::deploy::Network) {
    match n {
        crate::deploy::Network::Known(d) => {
            let specs: Vec<String> = crate::own::preset_specs(d).iter().filter_map(|x| crate::chainx::Endpoint::parse(x)).map(|e| e.spec()).collect();
            s.put_write_specs(d.chain_id, d.registry_address(), d.from_block, &specs);
            s.network = Some(d.name.to_string());
        }
        crate::deploy::Network::Custom(c) => {
            let specs: Vec<String> = c.endpoints.iter().filter_map(|x| crate::chainx::Endpoint::parse(x)).map(|e| e.spec()).collect();
            s.put_write_specs(c.chain_id, c.registry, c.from_block, &specs);
            if let Some(w) = s.chain_mut(c.chain_id) {
                w.name = c.name.clone().or(w.name.take());
                w.revocations = c.revocations.map(|a| a.0).or(w.revocations);
                w.book = c.book.map(|a| a.0).or(w.book);
                if !c.rest.is_empty() {
                    w.rest = c.rest.clone();
                }
            }
            s.network = Some(crate::deploy::CUSTOM.to_string());
        }
    }
}

pub(super) fn clear_network(shell: &mut Shell) -> Result<(), crate::fault::Fault> {
    shell.commit_settings(|s| {
        s.drop_write();
        s.network = None;
        s.testing = false;
    })?;
    endpoints_changed(shell, Vec::new());
    Ok(())
}

pub(super) fn remember_custom(shell: &mut Shell) -> Result<(), crate::fault::Fault> {
    let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) else { return Ok(()) };
    let Some(w) = shell.settings.write_chain() else { return Ok(()) };
    if w.nodes.is_empty() {
        return Ok(());
    }
    let c = crate::deploy::Custom { name: w.name.clone(), chain_id: w.chain_id, registry: crate::key::Address(w.registry), from_block: w.from_block, endpoints: w.specs(), revocations: w.revocations.map(crate::key::Address), book: w.book.map(crate::key::Address), rest: w.rest.clone() };
    let changed = crate::register::change_listed(|reg| match crate::identity::owner_of(reg, &root) {
        Some((row, _)) => crate::identity::remember_custom(reg, &row.id, c),
        None => Ok(false),
    })?;
    if changed == Some(true) {
        shell.seat_identities(Some(crate::register::view()?));
    }
    Ok(())
}
