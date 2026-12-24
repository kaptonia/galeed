use super::*;

pub(super) struct Ground {
    chain: u64,
    registry: String,
    from_block: u64,
    data: std::path::PathBuf,
    addr: String,
    others: Vec<(u64, String, u64)>,
}

pub(super) fn ground(shell: &Shell) -> Result<Ground, crate::fault::Fault> {
    let g = ground_of(&shell.settings, shell.desk.data.clone(), shell.desk.account().unwrap_or_default())?;
    shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    Ok(g)
}

fn ground_of(s: &crate::settings::Settings, data: std::path::PathBuf, addr: String) -> Result<Ground, crate::fault::Fault> {
    let chain = s.chain_id().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoChainId, String::new())
    })?;
    let registry = s.registry().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoRegistry, String::new())
    })?;
    Ok(Ground {
        chain,
        registry: registry.hex(),
        from_block: s.from_block(),
        data,
        addr,
        others: s.earlier().into_iter().map(|e| (e.chain_id, crate::key::Address(e.registry).hex(), e.from_block)).collect(),
    })
}

pub(super) fn home_ground(home: &crate::home::Home) -> Result<Option<(Vec<crate::chainx::Endpoint>, Ground)>, crate::fault::Fault> {
    let s = crate::settings::Settings::read(home)?;
    let eps = crate::chainx::nodes_of(&s);
    if s.chain_id().is_none() || s.registry().is_none() || eps.is_empty() {
        return Ok(None);
    }
    let data = crate::actions::data_dir();
    let me = crate::register::read()?.and_then(|reg| crate::identity::owner_of(&reg, home.root()).and_then(|(row, seat)| row.address(seat))).map(|a| crate::account::root_of(&data, &a.hex()));
    Ok(Some((eps, ground_of(&s, data, me.unwrap_or_default())?)))
}

pub(super) fn start_audit(shell: &mut Shell) -> Result<Spawned, crate::fault::Fault> {
    let g = ground(shell)?;
    let eps = shell.endpoints.clone();
    if eps.is_empty() {
        return Err(crate::fault::Fault::known(
            crate::fault::Known::NoEndpoint,
            crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail021).to_string()),
        ));
    }
    let root = shell
        .home
        .as_ref()
        .map(|h| h.root().to_path_buf())
        .ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoHome, String::new()))?;
    let spawned = shell.tasks.spawn(Kind::Audit, move || run_audit(&root, &eps, g));
    if matches!(spawned, Spawned::Started) {
        shell.audit_asked = Some(shell.book_mark);
    }
    Ok(spawned)
}

pub(super) fn run_audit(
    root: &std::path::Path,
    eps: &[crate::chainx::Endpoint],
    g: Ground,
) -> Result<Done, crate::fault::Fault> {
    let _round = galeed_chain::phase::open();
    let home = crate::home::Home::open(root)?;
    let pile = home.ledger()?.pile()?;
    let seat_root = crate::auditx::root_of(&pile.items)?;
    let mut parts = crate::audit::parts_at(&pile.items, &seat_root, &g.data, &g.addr, g.chain, Some(&g.registry))
        .map_err(|why| crate::fault::Fault::known(crate::fault::Known::AuditInput, why))?;
    let landed = landed_blocks(&home, eps);
    let head = |c: u64| crate::scanx::serving_head(eps, c).map_err(|f| crate::placing::named_on(Some(root), c, f)).map(|n| n.max(landed.iter().find(|(x, _)| *x == c).map_or(0, |(_, b)| *b)));
    let mut starts = vec![(g.chain, g.from_block)];
    for (c, registry, from) in &g.others {
        if let Ok(more) = crate::audit::parts_at(&pile.items, &seat_root, &g.data, &g.addr, *c, Some(registry)) {
            parts.extend(more);
            starts.push((*c, *from));
        }
    }
    let (basis, off) = crate::audit::to_heads(&parts, g.chain, head)?;
    starts.retain(|(c, _)| !off.iter().any(|(x, _)| x == c));
    let off_said = off.iter().map(|(c, f)| crate::lang::with_detail(&format!("{}={c}", galeed_cli::names::K_CHAIN), f.which().map_or_else(|| f.class().as_str(), |k| k.as_str())));
    let record = crate::checked::Checked::open(&g.data, &g.addr);
    let s = crate::scanx::scan_from_kept(eps, &basis, &starts, Some(&record));
    record.save_said();
    let s = s?;
    let unanswered = s.unanswered.into_iter().chain(off_said).collect();
    crate::audit::audited(&pile.items, &s.fragment, unanswered, s.asked, s.single_source)
}


fn landed_blocks(home: &crate::home::Home, eps: &[crate::chainx::Endpoint]) -> Vec<(u64, u64)> {
    use crate::queue::Kept;
    let Ok(q) = crate::queue::Queue::read(home) else { return Vec::new() };
    let mut out: Vec<(u64, u64)> = Vec::new();
    for b in &q.blocks {
        match out.iter_mut().find(|(c, _)| *c == b.chain) {
            Some((_, at)) => *at = (*at).max(b.block),
            None => out.push((b.chain, b.block)),
        }
    }
    for (c, b) in &out {
        let places: Vec<String> = eps.iter().filter(|e| e.chain == *c).map(|e| galeed_chain::endpoints::place_of(e.url.for_transport())).collect();
        galeed_chain::phase::note_landed(*c, &places, *b);
    }
    out
}

pub fn basis_cells(chain: &str, registry: &str, from_block: &str) -> Result<(u64, Address, u64), crate::fault::Fault> {
    let cell = |key: crate::lang::Key| move |f: crate::fault::Fault| crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::lang::with_detail(crate::lang::t(key), f.tail())));
    let c: u64 = crate::fault::whole_within_ceiling(chain, crate::lang::Key::Tail024).map_err(cell(crate::lang::Key::BasisChain))?;
    let r = Address::parse(registry).ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::AddressShape, crate::lang::both_of(|| crate::lang::with_detail(crate::lang::t(crate::lang::Key::SetRegistry), registry.trim()))))?;
    let f: u64 = if from_block.trim().is_empty() { 0 } else { crate::fault::whole_within_ceiling(from_block, crate::lang::Key::Tail025).map_err(cell(crate::lang::Key::BasisFrom))? };
    Ok((c, r, f))
}

#[cfg(test)]
mod basis_cell_tests {
    #[test]
    fn each_refused_cell_is_named_and_an_empty_start_is_block_zero() {
        use crate::lang::{t, Key};
        let reg = "0x5dA2894FC5260832330305f50F948401b3C904d8";
        assert_eq!(super::basis_cells("11155111", reg, " ").map(|(c, _, f)| (c, f)).ok(), Some((11_155_111, 0)));
        let past = super::basis_cells("11155111", reg, "99999999999999999999").expect_err("past the ceiling");
        assert!(past.tail().starts_with(t(Key::BasisFrom)), "{}", past.tail());
        let chain = super::basis_cells("x", reg, "0").expect_err("no number");
        assert!(chain.tail().starts_with(t(Key::BasisChain)), "{}", chain.tail());
        let registry = super::basis_cells("11155111", "0x12", "0").expect_err("no address");
        assert!(registry.tail().starts_with(t(Key::SetRegistry)), "the registry cell named too: {}", registry.tail());
    }
}

pub(super) fn set_basis(
    shell: &mut Shell,
    chain: &str,
    registry: &str,
    from_block: &str,
) -> Result<Basis, crate::fault::Fault> {
    if let Some(check) = basis_question(shell, chain, registry, from_block)? {
        check()?;
    }
    basis_answered(shell, chain, registry, from_block)
}

pub type BasisQuestion = Box<dyn FnOnce() -> Result<(), crate::fault::Fault> + Send>;

pub fn basis_question(shell: &Shell, chain: &str, registry: &str, from_block: &str) -> Result<Option<BasisQuestion>, crate::fault::Fault> {
    let (c, r, _) = basis_cells(chain, registry, from_block)?;
    if crate::deploy::KNOWN.iter().any(|d| d.chain_id == c && d.registry_address() == r) {
        return Ok(None);
    }
    let (data, acct) = (shell.desk.data.clone(), shell.desk.account().unwrap_or_default());
    Ok(Some(Box::new(move || {
        crate::endpoints::registry_code_checked(&data, &acct, c, &r.0).map(|_| ()).map_err(|(why, face)| {
            let detail = face.get("codeHash").and_then(galeed::json::Value::as_str).map_or_else(|| galeed::json::canonical_text(&face), str::to_string);
            crate::actions::Refusal::named(crate::lang::with_detail(why, detail)).as_family()
        })
    })))
}

pub(super) fn basis_answered(shell: &mut Shell, chain: &str, registry: &str, from_block: &str) -> Result<Basis, crate::fault::Fault> {
    let (c, r, f) = basis_cells(chain, registry, from_block)?;
    write_basis(shell, c, r, f)?;
    Ok(Basis::Saved(c))
}

pub(super) enum Basis {
    Saved(u64),
}

fn write_basis(shell: &mut Shell, c: u64, r: Address, f: u64) -> Result<(), crate::fault::Fault> {
    shell.commit_settings(|s| {
        let nodes = s.chain(c).map(|x| x.nodes.clone()).unwrap_or_default();
        s.put_write(c, r, f, nodes);
        s.network = None;
    })?;
    if let Err(f) = super::archive::remember_custom(shell) {
        shell.faults.push(f);
    }
    shell.tail_asked = None;
    tail_if_due(shell);
    Ok(())
}
