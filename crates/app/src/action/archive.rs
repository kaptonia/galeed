use super::*;

pub(super) fn reconcile(root: &std::path::Path) -> Result<Done, crate::fault::Fault> {
    crate::task::stage_at(crate::task::Kind::Reconcile, 0);
    let home = crate::home::Home::open(root)?;
    if let Some((eps, ground)) = super::audit::home_ground(&home)? {
        return super::audit::run_audit(root, &eps, ground);
    }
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
    specs.split_whitespace().enumerate().map(|(i, one)| crate::endpoints::typed_node(one).map_err(|said| crate::fault::Fault::known(crate::fault::Known::SettingsShape, node_named(i, said)))).collect()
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

fn cleared_chain(specs: &str) -> Option<u64> {
    specs.trim().strip_suffix('=').and_then(|c| c.parse().ok())
}

pub(super) fn set_endpoints(shell: &mut Shell, specs: &str) -> Result<usize, crate::fault::Fault> {
    let (cleared, typed) = match cleared_chain(specs) {
        Some(c) => (Some(c), Vec::new()),
        None => (None, endpoints_typed(specs)?),
    };
    let Some(chain) = cleared.or_else(|| typed.first().map(|e| e.chain)) else {
        return Err(crate::fault::Fault::known(crate::fault::Known::FieldMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::SetNodes).to_string())));
    };
    let said = match Some(chain) {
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
            crate::own::mark_nodes(x);
        }
    })?;
    shell.endpoints = crate::chainx::nodes_of(&shell.settings);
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

fn log_index_chain(shell: &Shell, chain: &str) -> Result<u64, crate::fault::Fault> {
    let c = crate::fault::whole_within_ceiling(chain, crate::lang::Key::Tail024)?;
    if shell.settings.chain(c).is_none() {
        return Err(crate::fault::Fault::known(crate::fault::Known::ChainNotAdded, c.to_string()));
    }
    Ok(c)
}

pub(super) fn log_index_url(chain: u64, typed: &str) -> Result<String, crate::fault::Fault> {
    let text = typed.trim();
    let text = text.strip_prefix(&format!("{chain}=")).unwrap_or(text);
    if text.chars().any(char::is_whitespace) {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::NetRpcSpace).to_string())));
    }
    if galeed_chain::rest::of_lane(text).is_some() {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::chainx::said_of(&galeed_send::node::address_said(text)))));
    }
    let spec = format!("{chain}={text}");
    let e = crate::endpoints::typed_node(&spec).map_err(|_| crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::endpoints::typed_node(&spec).err().unwrap_or_default())))?;
    Ok(e.url.for_transport().to_string())
}

pub fn log_index_refused(chain: u64, typed: &str) -> Option<crate::fault::Fault> {
    log_index_url(chain, typed).err()
}

pub(super) fn add_log_index(shell: &mut Shell, chain: &str, url: &str) -> Result<(String, bool), crate::fault::Fault> {
    shell.may_save_settings()?;
    let c = log_index_chain(shell, chain)?;
    let typed = log_index_url(c, url)?;
    let url = shell.settings.chain(c).map_or(typed.clone(), |x| crate::own::index_spelled(c, &x.registry, typed));
    if shell.settings.chain(c).is_some_and(|x| x.log_indexes.iter().any(|u| crate::own::index_spelled(c, &x.registry, u.clone()) == url)) {
        return Ok((url, false));
    }
    shell.commit_settings(|s| {
        if let Some(x) = s.chain_mut(c) {
            x.log_indexes.push(url.clone());
            crate::own::index_listed(x);
        }
    })?;
    watched_changed(shell, &[c]);
    if let Err(f) = remember_custom(shell) {
        shell.faults.push(f);
    }
    Ok((url, true))
}

pub(super) fn remove_log_index(shell: &mut Shell, chain: &str, url: &str) -> Result<usize, crate::fault::Fault> {
    shell.may_save_settings()?;
    let c = log_index_chain(shell, chain)?;
    let url = log_index_url(c, url)?;
    let said = galeed_net::sayable(&url);
    let ours = |u: &String| *u == url || galeed_net::sayable(u) == said;
    if !shell.settings.chain(c).is_some_and(|x| x.log_indexes.iter().any(ours)) {
        return Err(crate::fault::Fault::known(crate::fault::Known::NotInList, said));
    }
    shell.commit_settings(|s| {
        if let Some(x) = s.chain_mut(c) {
            crate::own::index_listed(x);
            x.log_indexes.retain(|u| !ours(u));
        }
    })?;
    watched_changed(shell, &[c]);
    if let Err(f) = remember_custom(shell) {
        shell.faults.push(f);
    }
    Ok(shell.settings.chain(c).map_or(0, |x| x.log_indexes.len()))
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
            let specs: Vec<String> = d.endpoint_specs().iter().filter_map(|x| crate::chainx::Endpoint::parse(x)).map(|e| e.spec()).collect();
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
                if let Some(said) = &c.log_indexes {
                    w.log_indexes = said.clone();
                    crate::own::index_offered(w, said.is_empty());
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
    let c = crate::deploy::Custom { name: w.name.clone(), chain_id: w.chain_id, registry: crate::key::Address(w.registry), from_block: w.from_block, endpoints: w.specs(), revocations: w.revocations.map(crate::key::Address), book: w.book.map(crate::key::Address), rest: w.rest.clone(), log_indexes: crate::own::said_log_indexes(w) };
    let changed = crate::register::change_listed(|reg| match crate::identity::owner_of(reg, &root) {
        Some((row, _)) => crate::identity::remember_custom(reg, &row.id, c),
        None => Ok(false),
    })?;
    if changed == Some(true) {
        shell.seat_identities(Some(crate::register::view()?));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::network_into as adopt;

    #[test]
    fn a_custom_network_chosen_again_keeps_its_log_index_nodes_as_left() {
        let row = crate::deploy::named("sepolia").expect("a row");
        let laid = |kept: Option<Vec<String>>| {
            let c = crate::deploy::Custom { name: None, chain_id: row.chain_id, registry: row.registry_address(), from_block: row.from_block, endpoints: vec![format!("{}=https://own.example", row.chain_id)], revocations: None, book: None, rest: Vec::new(), log_indexes: kept };
            let mut s = crate::settings::Settings::default();
            adopt(&mut s, crate::deploy::Network::Custom(&c));
            s.write_chain().map(|w| w.log_indexes.clone()).unwrap_or_default()
        };
        assert_eq!(laid(None), row.log_indexes, "one kept before log index nodes takes the row's");
        assert!(laid(Some(Vec::new())).is_empty(), "one cleared stays cleared; victim: one whose removed log index node comes back with the network");
        assert_eq!(laid(Some(vec!["https://logs.mine.example/x".into()])), ["https://logs.mine.example/x"], "one of the owner's alone stays alone");
    }
}
