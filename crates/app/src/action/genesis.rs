use super::*;

pub(super) fn asked_first(shell: &mut Shell, statement: String) -> Applied {
    if let Err(f) = may_start(shell) {
        return shell.trouble(f);
    }
    let (Some(root), Some(key)) = (shell.home.as_ref().map(|h| h.root().to_path_buf()), shell.anchor) else { return started(shell, &statement) };
    let asks = crate::own::asked_by(&crate::own::asked_chains(&shell.settings), &key.hex());
    if asks.is_empty() {
        return started(shell, &statement);
    }
    match shell.tasks.spawn(Kind::Genesis, move || {
        crate::task::stage_at(Kind::Genesis, 0);
        Ok(Done::GenesisAsked(crate::own::Rooting { root, key, statement, found: crate::own::ask_each(asks) }))
    }) {
        Spawned::Started => Applied::Started(Kind::Genesis),
        Spawned::InFlight => Applied::Refused(Kind::Genesis),
    }
}

pub(super) fn landed(shell: &mut Shell, r: crate::own::Rooting) -> Applied {
    let a = Action::Genesis { statement: String::new() };
    if let Some(k) = held_back(shell, &a) {
        return shell.trouble(crate::fault::Fault::known(k, String::new()));
    }
    if shell.home.as_ref().map(|h| h.root()) != Some(r.root.as_path()) || shell.anchor != Some(r.key) {
        return shell.trouble(crate::task::void_ticket_fault(&r.root));
    }
    if let Err(f) = may_start(shell).and_then(|()| crate::own::ledger_elsewhere(&r.found, shell.settings.chain_id(), &r.key.hex())) {
        return shell.trouble(f);
    }
    started(shell, &r.statement)
}

fn started(shell: &mut Shell, statement: &str) -> Applied {
    match genesis(shell, statement) {
        Ok((id, n)) => Applied::Genesised { id, queued: n.queued, next: n.next },
        Err(f) => shell.trouble(f),
    }
}

fn may_start(shell: &Shell) -> Result<(), crate::fault::Fault> {
    if let Some((_, name, _)) = shell.desk.elsewhere() {
        return Err(crate::fault::Fault::known(crate::fault::Known::AlreadyRooted, name.clone()).worded(Some(crate::lang::Key::GenesisOfRecord), Some(crate::lang::Key::FaultNextSeat)));
    }
    shell.may_root()?;
    super::ledger::desk_may_write(shell)?;
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    let survey = home
        .ledger()?
        .survey()?;
    if !survey.items.is_empty() || !survey.skipped.is_empty() {
        let checked: Vec<Option<galeed::entry::Entry>> =
            survey.items.iter().map(|b| galeed::entry::check(b).ok()).collect();
        let mut roots: Vec<String> = checked
            .iter()
            .flatten()
            .filter(|e| e.seq == 0)
            .map(|e| e.id_hex())
            .collect();
        roots.sort();
        roots.dedup();
        if !roots.is_empty() {
            return Err(crate::fault::Fault::known(
                if roots.len() == 1 { crate::fault::Known::AlreadyRooted } else { crate::fault::Known::ForkedRoot },
                crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail009, &[&(roots.len()).to_string()])),
            ));
        }
        let refused = checked.iter().filter(|e| e.is_none()).count();
        let entries = checked.len() - refused;
        return Err(crate::fault::Fault::known(
            crate::fault::Known::Occupied,
            crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail010, &[&(checked.len() + survey.skipped.len()).to_string(), &(entries).to_string(), &(refused).to_string(), &(survey.skipped.len()).to_string()])),
        ));
    }
    Ok(())
}

fn genesis(shell: &mut Shell, statement: &str) -> Result<(String, Enqueued), crate::fault::Fault> {
    let secret = signing_key(shell, crate::sign::Use::Sign(crate::sign::Face::Entry))?;
    let sealed = crate::entryx::genesis(&secret, statement)?;
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf()).unwrap_or_default();
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    let ledger = home.ledger()?;
    let bare = sealed.id.trim_start_matches("0x");
    let name = galeed_store::EntryName::parse(bare).ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::Ledger, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail012, &[&(bare).to_string()])))
    })?;
    let _ = crate::desk_port::judge_opening(&root);
    ledger
        .append(&name, &sealed.bytes)?;
    shell.book_changed();
    shell.count_here();
    let (_, n) = enqueue(shell, &sealed.id);
    Ok((sealed.id, n))
}

pub(super) fn backfill_root(shell: &mut Shell) {
    if !shell.rooted || shell.unfetched.is_some() || shell.may_write_entries().is_err() || shell.settings.chain_id().is_none() {
        return;
    }
    let known: Option<Vec<String>> = match (shell.audit.as_ref(), shell.remembered.as_ref()) {
        (Some(a), _) if crate::auditx::whole(&a.label, a.asked, &a.unanswered) => Some(crate::ledgerx::anchored_of(&a.report).into_iter().map(|(h, _)| h).collect()),
        (None, Some(r)) if r.whole => Some(r.rows.iter().map(|(h, _)| h.clone()).collect()),
        _ => None,
    };
    let Some(known) = known else { return };
    let Some(home) = shell.home.as_ref() else { return };
    let Ok(root) = crate::ledgerx::root_of(home) else { return };
    if known.iter().any(|id| id.eq_ignore_ascii_case(&root)) || shell.queue.has(&root) || shell.queue.anchored_here(&root) {
        return;
    }
    let _ = enqueue(shell, &root);
}

pub(super) fn adopt(shell: &mut Shell, dir: &str) -> Result<crate::firstrun::Adopted, crate::fault::Fault> {
    let home = shell.home.as_ref().ok_or_else(|| {
        crate::fault::Fault::known(crate::fault::Known::NoHome, String::new())
    })?;
    match shell.lock.as_ref() {
        Some(l) if l.mode().writable() => {}
        Some(l) => return Err(crate::fault::Fault::known(crate::fault::Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&(l.holder()).to_string()])))),
        None => return Err(crate::fault::Fault::known(crate::fault::Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail005).to_string()))),
    }
    let got = crate::firstrun::adopt(std::path::Path::new(dir), home);
    match crate::restorex::read(home) {
        Ok(s) => shell.unfetched = s,
        Err(f) => {
            shell.unfetched = Some(crate::restorex::State::Unfetched);
            shell.faults.push(f);
        }
    }
    shell.source_changed(crate::shell::Source::Ledger);
    remeasure(shell);
    let got = got?;
    shell.pen = crate::auditx::Pen::Held(crate::auditx::PenWhy::Unread);
    shell.reconciled = Some((got.label.clone(), got.complete, got.linked));
    shell.reconciled_at = Some(crate::when::wall_secs());
    tail_if_due(shell);
    Ok(got)
}

pub(super) fn remeasure(shell: &mut Shell) -> Option<crate::task::Spawned> {
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf())?;
    let mark = shell.book_mark;
    if shell.counting && shell.tasks.in_flight(Kind::Archive) {
        shell.measure_next = true;
        shell.archive_mark = Some(mark);
        return Some(crate::task::Spawned::Started);
    }
    let spawned = shell.tasks.spawn(Kind::Archive, move || measure(&root, mark));
    if matches!(spawned, crate::task::Spawned::Started) {
        shell.archive_mark = Some(mark);
    }
    Some(spawned)
}

pub(super) fn count_unbacked(shell: &mut Shell) {
    if matches!(shell.tasks.spawn(Kind::Archive, || Ok(Done::Unbacked(unbacked()))), crate::task::Spawned::Started) {
        shell.counting = true;
    }
}

pub fn count_turn(shell: &mut Shell) {
    if shell.counting && !shell.tasks.in_flight(Kind::Archive) {
        shell.counting = false;
        if std::mem::take(&mut shell.measure_next) {
            let _ = remeasure(shell);
        }
    }
}

fn unbacked() -> Result<u64, crate::fault::Fault> {
    crate::machine::read().and_then(|m| crate::backup::measured(m.backup.as_ref()))
}

pub(super) fn measure(root: &std::path::Path, mark: u64) -> Result<Done, crate::fault::Fault> {
    crate::task::stage_at(crate::task::Kind::Archive, 0);
    let home = crate::home::Home::open(root)?;
    let bytes = home.usage()?;
    let (items, skipped) = match home.ledger().and_then(|l| l.survey()) {
        Ok(s) => (s.items.len(), s.skipped.len()),
        Err(_) => (0, 0),
    };
    let machine_items = unbacked();
    let backed = crate::backup::content_now().ok();
    Ok(Done::Archive { bytes, items, skipped, machine_items, backed, mark })
}

