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
    let chain = shell.settings.chain_id().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoChainId, String::new())
    })?;
    let registry = shell.settings.registry().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoRegistry, String::new())
    })?;
    shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    Ok(Ground {
        chain,
        registry: registry.hex(),
        from_block: shell.settings.from_block(),
        data: shell.desk.data.clone(),
        addr: shell.desk.account().unwrap_or_default(),
        others: shell.settings.earlier().into_iter().map(|e| (e.chain_id, crate::key::Address(e.registry).hex(), e.from_block)).collect(),
    })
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
    let head = |c: u64| crate::scanx::serving_head(eps, c).map(|n| n.max(landed.iter().find(|(x, _)| *x == c).map_or(0, |(_, b)| *b)));
    let mut starts = vec![(g.chain, g.from_block)];
    for (c, registry, from) in &g.others {
        if head(*c).is_ok() {
            if let Ok(more) = crate::audit::parts_at(&pile.items, &seat_root, &g.data, &g.addr, *c, Some(registry)) {
                parts.extend(more);
                starts.push((*c, *from));
            }
        }
    }
    let basis = crate::audit::to_heads(&parts, head)?;
    let record = crate::checked::Checked::open(&g.data, &g.addr);
    let s = crate::scanx::scan_from_kept(eps, &basis, &starts, Some(&record));
    record.save_said();
    let s = s?;
    crate::audit::audited(&pile.items, &s.fragment, s.unanswered, s.asked, s.single_source)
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
    let (c, r, f) = basis_cells(chain, registry, from_block)?;
    if !crate::deploy::KNOWN.iter().any(|d| d.chain_id == c && d.registry_address() == r) {
        let acct = shell.desk.account().unwrap_or_default();
        if let Err((why, face)) = crate::endpoints::registry_code_checked(&shell.desk.data, &acct, c, &r.0) {
            let detail = face.get("codeHash").and_then(galeed::json::Value::as_str).map_or_else(|| galeed::json::canonical_text(&face), str::to_string);
            return Err(crate::actions::Refusal::named(crate::lang::with_detail(why, detail)).as_family());
        }
    }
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
