

pub fn follow(shell: &mut crate::shell::Shell) {
    take_over_asked(shell);
    let asked = watch_asked(shell);
    #[cfg(test)]
    PROBES.with(|n| n.set(n.get() + usize::from(asked.lock)));
    land_watch(shell, crate::desk_watch::look(asked));
    follow_held(shell);
}

pub fn page_at(place: crate::nav::Place) -> Option<crate::state::Page> {
    use crate::state::Page as D;
    const PAGES: [D; 18] = [D::Home, D::Settings, D::Ledger, D::Alerts, D::Cases, D::Verdicts, D::Studio, D::Guild, D::Tools, D::Wallet, D::Review, D::Stats, D::Tasks, D::Pass, D::Report, D::Subs, D::Book, D::Wizard];
    let same = |a: crate::nav::Place, b: crate::nav::Place| match (a, b) {
        (crate::nav::Place::View(x, _), crate::nav::Place::View(y, _)) => x == y,
        (a, b) => std::mem::discriminant(&a) == std::mem::discriminant(&b),
    };
    PAGES.into_iter().find(|p| same(page_place(*p), place))
}

pub(crate) fn mark_retakes(mark: Option<&str>, me: Option<&str>, held: Option<crate::lock::Mode>) -> bool {
    mark.zip(me).is_some_and(|(m, me)| m == me) && held == Some(crate::lock::Mode::OtherMachine)
}


pub const QUIT_WAITS: &str = "desk.quit-waits";

pub const ENTER_REFUSED: &str = "desk.enter-refused";

pub(crate) fn take_over_asked(shell: &mut crate::shell::Shell) {
    if std::mem::take(&mut shell.desk.take_over_asked) {
        let _ = crate::action::apply(shell, crate::action::Action::TakeWriter);
        shell.desk.probe_now.set(true);
    }
}

pub(crate) fn land_watch(shell: &mut crate::shell::Shell, w: crate::desk_watch::Watched) {
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf());
    if w.root != root {
        shell.desk.probe_now.set(true);
        return;
    }
    if let Some(l) = w.lock {
        lock_landed(shell, l, root);
    }
    register_landed(shell, w.register, w.listed);
    let papers = shell.desk.account().and_then(|a| galeed_store::places::papers_dir(&shell.desk.data, &a));
    if let Some(at) = papers {
        shell.desk.papers_stamps = Some((at, w.papers));
        for moved in w.papers_moved {
            shell.desk.reread_for(crate::desk_reads::Cause::Watched(moved));
        }
    }
}

pub(crate) fn page_place(page: crate::state::Page) -> crate::nav::Place {
    use crate::nav::View as V;
    use crate::state::Page as D;
    let view = match page {
        D::Home | D::Wizard => return crate::nav::Place::Home,
        D::Settings => return crate::nav::Place::Settings(crate::nav::Section::Keys),
        D::Ledger => V::Log,
        D::Alerts => V::Alerts,
        D::Cases => V::Cases,
        D::Verdicts => V::Verdicts,
        D::Studio => V::Studio,
        D::Guild => V::Guild,
        D::Tools => V::Tools,
        D::Wallet => V::Wallet,
        D::Review => V::Review,
        D::Stats => V::Stats,
        D::Tasks => V::Tasks,
        D::Pass => V::Pass,
        D::Report => V::Report,
        D::Subs => V::Subs,
        D::Book => V::Book,
    };
    crate::nav::Place::View(view, 0)
}

pub(crate) fn follow_held(shell: &mut crate::shell::Shell) {
    crate::kept::hold();
    read_key_code(shell);
    use crate::action::Applied;
    if let Some((id, seat)) = shell.desk.identity_asked.take() {
        if let Err(f) = crate::moves::left_at(&id, seat) {
            shell.desk.fail(crate::actions::Refusal::of(&f));
        } else if !matches!(crate::action::apply(shell, crate::action::Action::SwitchIdentity { id: id.clone() }), Applied::Started(crate::task::Kind::Seat) | Applied::IdentitySwitched { .. } | Applied::IdentityKept { .. }) {
            shell.desk.fail(crate::actions::Refusal::named(crate::lang::with_detail(ENTER_REFUSED, &id)));
        }
    }
    if let Some(role) = shell.desk.enter_asked.take() {
        let got = crate::action::apply(shell, crate::action::Action::SwitchRole { to: role });
        if shell.settings.role != role && got != Applied::Started(crate::task::Kind::Seat) {
            shell.desk.fail(crate::actions::Refusal::named(crate::lang::with_detail(ENTER_REFUSED, role.as_str())));
        }
    }
    let code = family_code(shell);
    let owed = owed_code(shell);
    let open = shell.unlocked();
    let seat = shell.identities.as_ref().and_then(crate::identity::now_row).map_or_else(|| seat_of(shell.settings.role), |(_, s)| seat_of(s));
    let auto_anchor = shell.settings.auto_anchor;
    let seated = shell.identities.as_ref().and_then(crate::identity::now_row).map(|(row, _)| crate::roles::Role::ALL.map(|s| row.address(s).is_some()));
    let rekeying = shell.tasks.in_flight(crate::task::Kind::Vault);
    let lock_pending = shell.lock_pending;
    let unfetched = shell.unfetched.is_some();
    let lacking = match &shell.unfetched {
        Some(crate::restorex::State::NewerElsewhere { missing, .. }) => Some(*missing),
        _ => None,
    };
    let rooted = shell.rooted;
    let home = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let d = &mut shell.desk;
    d.vault_open = Some(open);
    d.rekeying = rekeying;
    d.unfetched = unfetched;
    d.lacking = lacking;
    d.home_rooted = rooted;
    d.seated = seated;
    d.auto_anchor = auto_anchor;
    if !open {
        if lock_pending {
            d.seat = seat;
            return;
        }
        if d.vault.is_some() || d.seat_key.is_some() {
            d.lock();
        }
        d.table_unread = false;
        d.seat = seat;
        return;
    }
    if d.vault.is_none() && !d.table_unread {
        d.seat = seat;
        d.opened();
        if d.vault.is_none() {
            d.table_unread = true;
            d.fail(crate::actions::Refusal::named(crate::lang::with_detail(crate::amanah::R_UNREADABLE, "keys")));
        }
    }
    if d.seat != seat {
        d.seat = seat;
        d.refresh();
        d.seat_key = None;
    }
    let key = shell.anchor.map(|a| a.hex());
    if key != d.seat_key {
        match key {
            Some(k) => match d.set_current(&k) {
                Ok(()) => d.current_refused = None,
                Err(r) if d.current_refused.as_deref() != Some(k.as_str()) => {
                    d.current_refused = Some(k);
                    d.fail(r);
                }
                Err(_) => {}
            },
            None => d.seat_key = None,
        }
    }
    d.edits_follow(home);
    if code != d.family_code {
        d.family_code = code;
        if std::mem::replace(&mut d.owed_code, owed) != owed {
            d.audit.on = None;
        }
        if d.vault.is_some() {
            d.reread();
        }
    }
    note_landed(shell);
    hand_over(shell);
    mark_followed(shell);
    shell.desk.read_opened();
    tail_owed(shell);
}

pub(crate) fn tail_owed(shell: &mut crate::shell::Shell) {
    let chain_holds_more = shell.audit.as_ref().is_some_and(|a| a.mark == shell.book_mark && Some(a.entries) > shell.seen_entries);
    if chain_holds_more && shell.unfetched.is_none() && shell.tail_asked != Some(shell.book_mark) {
        shell.tail_wanted = true;
    }
}

pub(crate) fn register_landed(shell: &mut crate::shell::Shell, stamps: Vec<(crate::register::Watch, Option<crate::reads::Stamp>)>, listed: Option<Result<crate::identity::Registry, crate::fault::Fault>>) {
    let Some(listed) = listed else {
        shell.desk.register_stamps = stamps;
        return;
    };
    if !shell.unlocked() || shell.tasks.in_flight(crate::task::Kind::Seat) || shell.tasks.in_flight(crate::task::Kind::Vault) {
        return;
    }
    shell.desk.register_stamps = stamps;
    let reg = match listed {
        Ok(r) => r,
        Err(f) => {
            shell.faults.push(f);
            return;
        }
    };
    let now = |r: &crate::identity::Registry| crate::identity::now_row(r).map(|(row, seat)| (row.id, seat));
    let (held, fresh) = (shell.identities.as_ref().and_then(now), now(&reg));
    if shell.identities.as_ref() == Some(&reg) {
        return;
    }
    if held != fresh {
        match (held, fresh) {
            (Some((was, _)), Some((to, seat))) if was == to => shell.desk.enter_asked = Some(seat),
            (Some(_), Some(to)) => shell.desk.identity_asked = Some(to),
            _ => {}
        }
        return;
    }
    crate::register::forget_held();
    let _ = crate::action::follow_register(shell);
}

pub(crate) fn watch_asked(shell: &mut crate::shell::Shell) -> crate::desk_watch::Asked {
    let papers = shell.desk.account().and_then(|a| galeed_store::places::papers_dir(&shell.desk.data, &a));
    let papers_seen = shell.desk.papers_stamps.as_ref().filter(|(at, _)| Some(at) == papers.as_ref()).map(|(_, s)| s.clone()).unwrap_or_default();
    use crate::lock::Mode;
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let writes = shell.lock.as_ref().is_some_and(|l| l.mode() == Mode::Writer);
    let step = if writes { PROBE_WRITER } else { PROBE_READER };
    let account = shell.desk.account();
    let held_for = shell.desk.exit_held.as_ref().map(|(a, _)| a.clone());
    let due = shell.desk.probe_now.replace(false)
        || held_for.as_deref().map(str::to_ascii_lowercase) != account.as_deref().map(str::to_ascii_lowercase)
        || shell.desk.lock_probed.as_ref().is_none_or(|(at, r)| *r != root || at.elapsed() >= step);
    if due {
        shell.desk.lock_probed = Some((std::time::Instant::now(), root.clone()));
    }
    let held = shell.lock.as_ref().map(|l| (l.mode(), l.holder().to_string(), l.mark_trouble().map(|f| f.tail().to_string())));
    crate::desk_watch::Asked { root, held, me: None, account, data: shell.desk.data.clone(), machine: shell.desk.machine.clone(), locked: shell.desk.locked(), seen: shell.desk.register_stamps.clone(), lock: due, papers, papers_seen }
}

pub(crate) fn lock_landed(shell: &mut crate::shell::Shell, w: crate::desk_watch::LockLook, root: Option<std::path::PathBuf>) {
    use crate::lock::Mode;
    crate::kept::forget();
    if w.restored {
        shell.lock = None;
        shell.desk.probe_now.set(true);
        return;
    }
    let held = shell.lock.as_ref().map(|l| l.mode());
    if held != w.held {
        shell.desk.probe_now.set(true);
        return;
    }
    if w.retake {
        let taken = match (shell.lock.as_mut(), root.as_ref()) {
            (Some(l), Some(r)) => {
                crate::desk_port::marks_moved();
                l.take_over(&crate::home::Home::bare(r.clone())).is_ok()
            }
            _ => false,
        };
        if !taken {
            shell.lock = None;
        }
    }
    if let Some(l) = w.took {
        if shell.lock.as_ref().is_none_or(|l| l.mode() == Mode::Reader) {
            crate::desk_trace::mark(galeed::marks::Feature::H3);
            shell.lock = Some(l);
        }
    }
    let (mode, holder, trouble) = match shell.lock.as_ref() {
        Some(l) => (l.mode(), l.holder().to_string(), l.mark_trouble().map(|f| f.tail().to_string())),
        None => (Mode::Reader, String::new(), None),
    };
    let pen_holds = (mode, holder.clone(), trouble.clone()) == w.pen_as;
    shell.desk.pen_mode = mode;
    shell.desk.pen_seen = shell.lock.is_some();
    shell.desk.pen_holder = holder;
    shell.desk.pen_trouble = trouble;
    shell.desk.pen_mark = w.mark;
    shell.desk.pen_root = root;
    shell.desk.pen_me = w.me;
    shell.desk.exit_held = w.exit;
    match w.pen {
        Some(p) if pen_holds => shell.desk.pen_landed(p),
        Some(_) => shell.desk.probe_now.set(true),
        None => {}
    }
}

pub(crate) fn seat_of(r: crate::roles::Role) -> &'static str {
    crate::state::SEATS.into_iter().find(|s| *s == r.as_str()).unwrap_or(crate::state::SEATS[0])
}

pub const PROBE_WRITER: std::time::Duration = std::time::Duration::from_secs(10);

pub const PROBE_READER: std::time::Duration = std::time::Duration::from_secs(2);

pub(crate) fn read_key_code(shell: &mut crate::shell::Shell) {
    let n = shell.faults.len();
    if shell.desk.family_faults_read > n {
        shell.desk.family_faults_read = 0;
    }
    for i in shell.desk.family_faults_read..n {
        if shell.faults[i].which() == Some(crate::fault::Known::KeyHasCode) {
            let said = shell.faults[i].tail().to_string();
            shell.desk.note_key_code(&said);
        }
    }
    shell.desk.family_faults_read = n;
}

pub(crate) fn note_landed(shell: &mut crate::shell::Shell) {
    let key_file = shell.identities.as_ref().and_then(crate::identity::now_row).map(|(row, _)| row.backup_at.clone()).filter(|p| p.as_str() != crate::identity::NO_BACKUP_AT).unwrap_or_default();
    let backup = shell.backup_made.as_ref().map(|(p, _)| p.clone());
    let (now, data) = ((shell.clock)(), shell.desk.data.clone());
    match shell.desk.noted_key.clone() {
        None => shell.desk.noted_key = Some(key_file),
        Some(seen) if seen != key_file && !key_file.is_empty() => {
            let dir = std::path::Path::new(&key_file).parent().map(std::path::Path::to_path_buf).unwrap_or_default();
            if let Err(e) = crate::actions::note_export(&data, &dir, now) {
                shell.desk.fail(crate::actions::Refusal::named(e));
            }
            shell.desk.noted_key = Some(key_file);
        }
        Some(_) => {}
    }
    if let Some(path) = backup.filter(|p| shell.desk.noted_backup.as_ref() != Some(p)) {
        if let Err(e) = crate::actions::note_backup(&data, std::path::Path::new(&path), now) {
            shell.desk.fail(crate::actions::Refusal::named(e));
        }
        shell.desk.noted_backup = Some(path);
    }
}

pub(crate) fn mark_followed(shell: &mut crate::shell::Shell) {
    let now = crate::desk_port::marks();
    if shell.desk.marks_seen == now {
        return;
    }
    shell.desk.marks_seen = now;
    let was = shell.unfetched.is_some();
    ask_unfetched(shell);
    if !was && shell.unfetched == Some(crate::restorex::State::Unfetched) {
        shell.tail_asked = None;
    }
}

fn ask_unfetched(shell: &mut crate::shell::Shell) {
    let Some(home) = shell.home.as_ref() else { return };
    shell.unfetched = crate::restorex::standing(home).unwrap_or(Some(crate::restorex::State::Unfetched));
}

pub(crate) fn hand_over(shell: &mut crate::shell::Shell) {
    let appended = crate::desk_port::take_appended();
    let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) else { return };
    let mine: Vec<(String, bool)> = appended.into_iter().filter(|(h, _, _)| *h == root).map(|(_, id, imported)| (id, imported)).collect();
    let sending = crate::onchain::sending(shell);
    if !mine.is_empty() {
        shell.book_changed();
        shell.count_here();
        ask_unfetched(shell);
        shell.stale_rows();
        for (id, imported) in mine {
            if imported || shell.queue.has(&id) || shell.queue.anchored_here(&id) {
                continue;
            }
            if sending {
                shell.desk.held.push((root.clone(), id));
            } else {
                crate::placing::keep_owed(shell, id);
            }
        }
    }
    judge_held(shell, &root, sending);
    let rows = shell.desk.ledger.as_ref().and_then(|l| l.rows().ok());
    let first = shell.queue.chain;
    let several = crate::placing::set_of(&shell.settings).len() > 1;
    let on_first = |id: &str| !several || shell.desk.audit.report.as_ref().is_some_and(|r| crate::auditx::anchored_on(r, first).contains(&id.to_ascii_lowercase()));
    let done: Vec<String> = rows.map(|rows| rows.iter().filter(|r| r.lamp == crate::ledger::Lamp::Ok && shell.queue.step_on(&r.entry_id, first).is_some() && on_first(&r.entry_id)).map(|r| r.entry_id.clone()).collect()).unwrap_or_default();
    if done.is_empty() {
        return;
    }
    let Some(home) = shell.home.as_ref() else { return };
    match crate::queue::settle(home, &done, true, None) {
        Ok((0, q)) => shell.queue = q,
        Ok((_, q)) => {
            shell.queue = q;
            shell.book_changed();
            shell.stale_rows();
        }
        Err(f) => shell.desk.fail(crate::actions::Refusal::of(&f)),
    }
}

fn owed_code(shell: &crate::shell::Shell) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (shell.book_mark, format!("{:?}", shell.queue)).hash(&mut h);
    h.finish()
}

pub(crate) fn family_code(shell: &crate::shell::Shell) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (shell.book_mark, shell.gas_epoch, shell.unlocked(), shell.anchor.map(|a| a.hex())).hash(&mut h);
    shell.home.as_ref().map(|home| home.root().to_path_buf()).hash(&mut h);
    format!("{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", shell.settings, shell.machine, shell.endpoints, shell.queue, shell.identities, shell.handed, shell.pen).hash(&mut h);
    h.finish()
}

pub(crate) fn judge_held(shell: &mut crate::shell::Shell, root: &std::path::Path, sending: bool) {
    if !shell.desk.held.iter().any(|(h, _)| h == root) {
        return;
    }
    if sending {
        shell.desk.held_read = false;
        return;
    }
    if !shell.desk.held_read {
        shell.desk.held_read = true;
        shell.book_changed();
        shell.stale_rows();
        return;
    }
    if shell.audit_stale() || shell.tasks.in_flight(crate::task::Kind::Audit) {
        return;
    }
    shell.desk.held_read = false;
    let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut shell.desk.held).into_iter().partition(|(h, _)| h == root);
    shell.desk.held = others;
    let held: Vec<String> = mine.into_iter().map(|(_, id)| id).collect();
    let owed = match (crate::onchain::whole_reading(shell), shell.home.as_ref()) {
        (Some(a), Some(home)) => crate::onchain::owed_at(home, &a.report, &held),
        _ => held,
    };
    for id in owed {
        if !shell.queue.has(&id) && !shell.queue.anchored_here(&id) {
            crate::placing::keep_owed(shell, id);
        }
    }
}

#[cfg(test)]
thread_local! {
    pub static PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
