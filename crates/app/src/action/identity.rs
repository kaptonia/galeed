use super::*;
use crate::task::Made;

pub(super) fn confirm_identity(shell: &mut Shell, answers: &[(usize, crate::secret::Secret)], label: &str, network: &str) -> Result<Applied, crate::fault::Fault> {
    let Some(f) = shell.new_words.as_ref() else {
        return Err(crate::fault::Fault::known(crate::fault::Known::PhraseConfirm, String::new()));
    };
    crate::identity::confirm(f, answers)?;
    let network = network_choice(network)?;
    let f = f.twin();
    let (label, before, was) = staged(shell, label)?;
    Ok(vault(shell, move || {
        let row = words_stored(&f, true, &label, Some(&network))?;
        let restored = before.contains(&row.id);
        Ok(crate::task::Vault::Identity { row, restored, made: Made::Window, was, lands: None, unwritten: None })
    }))
}

fn staged(shell: &mut Shell, label: &str) -> Result<(String, Vec<String>, Option<(String, crate::roles::Role)>), crate::fault::Fault> {
    shell.new_label = Some(label.trim().to_string());
    Ok((label.trim().to_string(), registered()?, current_seat()?))
}

fn words_stored(f: &crate::identity::Fresh, backed: bool, label: &str, network: Option<&str>) -> Result<crate::identity::Row, crate::fault::Fault> {
    crate::register::change(|reg| {
        let row = crate::identity::add_words(reg, f, backed, label)?;
        match network {
            Some(n) => crate::identity::choose_network(reg, &row.id, n),
            None => Ok(row),
        }
    })
}

fn network_choice(name: &str) -> Result<String, crate::fault::Fault> {
    if !crate::deploy::is_choice(name) {
        return Err(crate::fault::Fault::known(crate::fault::Known::IdentitiesShape, name.to_string()));
    }
    Ok(name.to_string())
}

pub(super) fn identity_landed(shell: &mut Shell, row: crate::identity::Row, restored: bool, made: Made, was: Option<(String, crate::roles::Role)>, lands: Option<crate::roles::Role>, unwritten: Option<String>) -> Applied {
    if made == Made::Window {
        shell.new_words = None;
    }
    let mut mark_failed = false;
    if made == Made::Imported && !restored {
        for seat in row.seats() {
            if let Some(dir) = row.home(seat) {
                if let Err(f) = crate::home::Home::open_or_create(&dir).and_then(|h| crate::restorex::mark(&h)) {
                    shell.faults.push(f);
                    mark_failed = true;
                }
            }
        }
    }
    let mut row = row;
    if let Some(label) = shell.new_label.take().filter(|l| !l.trim().is_empty()) {
        match crate::register::change(|reg| crate::identity::rename(reg, &row.id, &label)) {
            Ok(fresh_row) => row = fresh_row,
            Err(f) => shell.faults.push(f),
        }
    }
    let landed = lands.filter(|s| row.seats().contains(s)).unwrap_or_else(|| row.seat_here_or_first(shell.settings.role));
    match enter(shell, &row, landed, Back::To(was)) {
        Ok(()) => {
            if mark_failed && shell.unfetched.is_none() {
                shell.unfetched = Some(crate::restorex::State::Unfetched);
            }
            tail_if_due(shell);
            if let Some(at) = unwritten {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::WordsUnwritten, format!("{} · {at}", row.id)));
            }
            Applied::IdentityMade { id: row.id.clone(), seats: seats_of(&row), restored }
        }
        Err(f) => shell.trouble(f),
    }
}

pub(super) fn seats_of(row: &crate::identity::Row) -> Vec<(crate::roles::Role, Address)> {
    row.seats().into_iter().filter_map(|s| row.address(s).map(|a| (s, a))).collect()
}

fn current_seat() -> Result<Option<(String, crate::roles::Role)>, crate::fault::Fault> {
    Ok(crate::register::read()?.and_then(|r| r.current))
}

pub(super) fn registered() -> Result<Vec<String>, crate::fault::Fault> {
    Ok(crate::register::read()?.map(|r| r.rows.into_iter().map(|x| x.id).collect()).unwrap_or_default())
}

pub(super) fn import_identity(shell: &mut Shell, form: ImportForm, seat: crate::roles::Role, label: &str, network: &str) -> Result<Applied, crate::fault::Fault> {
    if let ImportForm::PrivateKey { keyfile: Some(out), .. } = &form {
        key_file_checks(&out.password, &out.again, &out.dir)?;
    }
    let network = network_choice(network)?;
    shell.new_label = Some(label.trim().to_string());
    let before = registered()?;
    let was = current_seat()?;
    let label = label.trim().to_string();
    Ok(vault(shell, move || {
        let row = imported(form, seat, &network, &label)?;
        let restored = before.contains(&row.id);
        Ok(crate::task::Vault::Identity { row, restored, made: Made::Imported, was, lands: None, unwritten: None })
    }))
}

pub(super) fn imported(form: ImportForm, seat: crate::roles::Role, network: &str, label: &str) -> Result<crate::identity::Row, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let row = match form {
        ImportForm::Words(text) => {
            let f = crate::identity::from_words(text.expose())?;
            let roots = crate::identity::derived_keys(&f).map(|keys| crate::moves::book_roots(network, keys)).unwrap_or([None, None, None]);
            crate::register::change(|reg| {
                let row = crate::identity::add_words_rooted(reg, &f, true, label, roots)?;
                crate::identity::choose_network(reg, &row.id, network)
            })?
        }
        ImportForm::PrivateKey { key, keyfile } => {
            let s = crate::key::from_hex(key.expose()).ok_or_else(|| Fault::known(Known::KeyMalformed, String::new()))?;
            let root = book_root(network, &s);
            let becomes_primary = crate::keybox::primary()?.is_none();
            if let (Some(_), Some(addr)) = (&keyfile, root.or(s.address())) {
                let reg = crate::register::view()?;
                crate::identity::meets(&reg, &crate::identity::Keys::One { seat, addr }, label)?;
            }
            let landed = match keyfile {
                Some(out) => {
                    let dir = key_file_checks(&out.password, &out.again, &out.dir)?;
                    Some(write_key_file(&s, &out.password, &dir)?.0)
                }
                None if becomes_primary => return Err(Fault::known(Known::PrimaryNoKeyFile, String::new())),
                None => None,
            };
            crate::register::change(|reg| {
                let row = crate::identity::add_existing_rooted(reg, &s, seat, landed.is_some(), label, root)?;
                if let Some(at) = landed.as_deref() {
                    crate::identity::mark(reg, &row.id, false, true, Some(at))?;
                }
                crate::identity::choose_network(reg, &row.id, network)
            })?
        }
        ImportForm::Keystore { path, password } => {
            let p = path.trim();
            let bytes = std::fs::read(p).map_err(|e| crate::fault::classify(&e, p))?;
            let s = crate::keystore::decrypt_typed(&bytes, &password)?;
            let root = book_root(network, &s);
            crate::register::change(|reg| {
                let row = crate::identity::add_existing_rooted(reg, &s, seat, true, label, root)?;
                crate::identity::choose_network(reg, &row.id, network)
            })?
        }
    };
    Ok(row)
}

fn book_root(name: &str, s: &crate::key::Secret) -> Option<Address> {
    let [root] = crate::moves::book_roots(name, [s.address()?]);
    root
}

pub(super) fn delete_identity(shell: &mut Shell, id: &str) -> Result<String, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let reg = crate::register::view()?;
    let row = reg.find(id).cloned().ok_or_else(|| Fault::known(Known::NoIdentity, id.to_string()))?;
    for a in row.seats().into_iter().filter_map(|s| row.address(s)) {
        crate::actions::delete_gate(&a.hex(), (shell.clock)()).map_err(|r| r.as_family())?;
    }
    let handed = !row.backed() && {
        let mut items: Vec<Vec<u8>> = Vec::new();
        for s in row.seats() {
            let Some(home) = row.home(s) else { continue };
            let dir = home.join(crate::home::Slot::Ledger.as_str());
            if dir.is_dir() {
                items.extend(crate::local::Ledger::open(&dir)?.survey()?.items);
            }
        }
        row.seats()
            .into_iter()
            .filter_map(|s| row.current(s))
            .any(|a| crate::succeedx::handed_over(&items, Some(a)).is_some())
    };
    let stood = shell.identities.as_ref().and_then(crate::identity::now_row).is_some_and(|(r, _)| r.id.eq_ignore_ascii_case(id));
    let (gone, next) = crate::register::change(|reg| crate::identity::delete(reg, id, handed))?;
    match next {
        Some((r, s)) if stood => {
            if let Err(f) = enter(shell, &r, s, Back::Gone) {
                shell.faults.push(f);
            }
        }
        Some((r, s)) => enter(shell, &r, s, Back::Was)?,
        None => {
            shell.refresh_anchor()?;
            shell.seat_identities(Some(crate::register::view()?));
        }
    }
    Ok(gone.id)
}

pub fn seats_with_entries(row: &crate::identity::Row) -> (Vec<crate::roles::Role>, Vec<crate::fault::Fault>) {
    let mut seats = Vec::new();
    let mut troubles = Vec::new();
    for s in row.seats() {
        let Some(home) = row.home(s) else { continue };
        let dir = home.join(crate::home::Slot::Ledger.as_str());
        if !dir.is_dir() {
            continue;
        }
        match crate::local::Ledger::open(&dir).and_then(|l| l.store().layout().map_err(|t| crate::fault::Fault::known(crate::fault::Known::Ledger, format!("{t:?}")))) {
            Ok(l) if l.entries > 0 => seats.push(s),
            Ok(_) => {}
            Err(f) => {
                seats.push(s);
                troubles.push(f);
            }
        }
    }
    (seats, troubles)
}

pub(super) fn same_twice(pin: &crate::secret::Secret, again: &crate::secret::Secret) -> Result<(), crate::fault::Fault> {
    if pin != again {
        return Err(crate::fault::Fault::known(crate::fault::Known::PasswordsDiffer, String::new()).worded(Some(crate::lang::Key::FaultWhatPinsDiffer), Some(crate::lang::Key::FaultNextPinsDiffer)));
    }
    Ok(())
}

fn building(shell: &Shell) -> bool {
    !shell.rooted || shell.settings.chain_id().is_none()
}

pub(super) fn choose_network(shell: &mut Shell, name: &str) -> Result<bool, crate::fault::Fault> {
    let building = building(shell);
    let row = crate::deploy::named(name);
    let stands = building && row.is_some_and(|d| shell.settings.chain_id() == Some(d.chain_id) && shell.settings.test_mode() == crate::deploy::is_test_row(d.name));
    crate::own::chosen_keeps_chain(shell, name)?;
    shell.machine = crate::machine::update(|m| m.network = Some(name.to_string()))?;
    if let Some((row, _)) = crate::register::now_row_listed()? {
        crate::register::change_listed(|reg| crate::identity::set_network(reg, &row.id, name))?;
        shell.seat_identities(Some(crate::register::view()?));
    }
    let s = &shell.settings;
    let bare = s.bare();
    let from_a_choice = bare || s.network.is_some() || (building && row.is_some());
    if shell.home.is_none() || !shell.settings_writable() || !from_a_choice {
        return Ok(false);
    }
    if stands {
        return Ok(true);
    }
    let held = if name == crate::deploy::CUSTOM { crate::register::now_row_listed()?.and_then(|(r, _)| r.network.and_then(|n| n.custom().cloned())) } else { None };
    let picked = match (row, held.as_ref()) {
        (Some(d), _) => Some((crate::deploy::Network::Known(d), crate::deploy::is_test_row(d.name))),
        (None, Some(c)) => Some((crate::deploy::Network::Custom(c), false)),
        (None, None) => None,
    };
    match picked {
        Some((n, test)) if building || row.is_some() => adopt_network(shell, n, building.then_some(test)).map(|()| true),
        Some(_) | None if !building => Ok(false),
        _ => clear_network(shell).map(|()| false),
    }
}

#[cfg(test)]
pub(crate) fn chain_kept(settings: &crate::settings::Settings, rooted: bool, name: &str) -> Result<(), crate::fault::Fault> {
    let have = match settings.chain_id() {
        Some(c) if rooted && crate::deploy::is_choice(name) => c,
        _ => return Ok(()),
    };
    let same = match crate::deploy::named(name) {
        Some(d) => d.chain_id == have,
        None => settings.network.as_deref().is_none_or(|n| n == crate::deploy::CUSTOM),
    };
    if same {
        return Ok(());
    }
    Err(crate::fault::Fault::known(crate::fault::Known::NetworkOtherChain, format!("{name} {have}")))
}

pub(super) fn set_auto_lock(shell: &mut Shell, on: bool, secs: u64) -> Result<(bool, u64), crate::fault::Fault> {
    shell.machine = crate::machine::update(|m| {
        m.auto_lock = on;
        m.auto_lock_secs = secs;
    })?;
    Ok((shell.machine.auto_lock, shell.machine.auto_lock_secs))
}

pub(super) fn export_backup(shell: &mut Shell, password: crate::secret::Secret, again: &crate::secret::Secret, dir: &str) -> Result<Spawned, crate::fault::Fault> {
    crate::backup::password_ok(&password, again)?;
    let dir = crate::home::landing(dir)?;
    let now = (shell.clock)();
    Ok(shell.tasks.spawn(Kind::Backup, move || {
        let done = crate::actions::export_backup(&dir, password.expose(), now)?;
        Ok(Done::BackupMade { path: done.path.display().to_string(), summary: done.summary })
    }))
}

pub(super) fn set_appearance(shell: &mut Shell, appearance: &str) -> Result<String, crate::fault::Fault> {
    shell.machine = crate::machine::update(|m| m.appearance = Some(appearance.to_string()))?;
    Ok(shell.machine.appearance.clone().unwrap_or_default())
}

pub(super) fn set_proxy(shell: &mut Shell, choice: &str) -> Result<String, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let c = choice.trim();
    let shown_typed = galeed_net::proxy_text_shown(c).0;
    let written = match c {
        crate::machine::proxy::SYSTEM | crate::machine::proxy::NONE => c.to_string(),
        typed => match galeed_net::proxy_of(typed) {
            Ok(mut p) => {
                let before = shell.machine.proxy.as_deref().and_then(|w| galeed_net::proxy_of(w).ok()).filter(|b| crate::proxycells::password_stays(b, &p));
                if let (Some(a), Some(b)) = (p.auth.as_mut(), before.and_then(|b| b.auth)) {
                    a.pass = b.pass;
                }
                p.written()
            }
            Err(galeed_net::NotAProxy::Credentials) => return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailProxyCredentials, &[&shown_typed])))),
            Err(galeed_net::NotAProxy::Shape) => return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailProxyShape, &[&shown_typed])))),
        },
    };
    shell.machine = crate::machine::update(|m| m.proxy = Some(written))?;
    Ok(shell.machine.proxy.as_deref().map(|w| galeed_net::proxy_text_shown(w).0).unwrap_or_default())
}

pub(super) fn reveal_words(shell: &mut Shell) -> Result<(), crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let view = crate::register::view()?;
    let id = crate::identity::now_row(&view)
        .map(|(r, _)| r.id)
        .ok_or_else(|| Fault::known(Known::NoIdentity, String::new()))?;
    shell.words = Some(crate::identity::words_of(&view, &id)?);
    Ok(())
}

pub(super) fn name_identity(shell: &mut Shell, id: &str, label: &str) -> Result<crate::identity::Row, crate::fault::Fault> {
    let row = crate::register::change(|reg| crate::identity::rename(reg, id, label))?;
    shell.seat_identities(Some(crate::register::view()?));
    Ok(row)
}

pub(super) fn key_file_checks(password: &crate::secret::Secret, again: &crate::secret::Secret, dir: &str) -> Result<String, crate::fault::Fault> {
    crate::backup::password_ok(password, again)?;
    Ok(crate::home::landing(dir)?.display().to_string())
}

pub(super) fn write_key_file(secret: &crate::key::Secret, password: &crate::secret::Secret, dir: &str) -> Result<(String, Address), crate::fault::Fault> {
    let ks = crate::keystore::encrypt(secret, password.expose(), Params::standard(), now_secs())?;
    std::fs::create_dir_all(dir).map_err(|e| crate::fault::classify(&e, dir))?;
    let path = std::path::Path::new(dir).join(&ks.file_name);
    galeed_glue::landing::land_bytes_for(galeed_glue::landing::Readers::Owner, &path, &ks.json)
        .map_err(|t| crate::fault::Fault::of_landing(t))?;
    if let Some(tamper) = LANDED_TAMPER.get() {
        tamper(&path);
    }
    landed_check(&path, ks.address)?;
    Ok((path.display().to_string(), ks.address))
}

pub(super) fn backup_key(shell: &mut Shell, password: crate::secret::Secret, again: &crate::secret::Secret, dir: &str) -> Result<Spawned, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let dir = key_file_checks(&password, again, dir)?;
    let seat = shell.settings.role;
    let view = crate::register::view()?;
    let acct = crate::identity::account_now(&view)
        .ok_or_else(|| Fault::known(Known::SeatUnseated, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::IdSeatEmpty).to_string())))?;
    let secret = crate::key::load(Some(&acct))?.ok_or_else(|| Fault::known(Known::KeychainMissing, acct.clone()))?;
    let id = crate::identity::now_row(&view).map(|(r, _)| r.id);
    Ok(shell.tasks.spawn(Kind::Keystore, move || {
        let (path, address) = write_key_file(&secret, &password, &dir)?;
        Ok(Done::Keystore(crate::task::Keystore::BackedUp { path, address, id, seat }))
    }))
}

pub fn set_landed_tamper(f: fn(&std::path::Path)) -> bool {
    LANDED_TAMPER.set(f).is_ok()
}

pub(super) fn landed_check(path: &std::path::Path, want: Address) -> Result<(), crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let at = path.display().to_string();
    let back = std::fs::read(path).map_err(|e| crate::fault::classify(&e, &at))?;
    let shape = crate::keystore::shape(&back)
        .map_err(|f| Fault::known(Known::BackupNotLanded, crate::lang::both_of(|| format!("{at}: {}", f.said()))))?;
    let bad = shape.compliant();
    if !bad.is_empty() {
        return Err(Fault::known(Known::BackupNotLanded, format!("{at}: {}", bad.join(" "))));
    }
    if shape.address != Some(want) {
        return Err(Fault::known(Known::BackupNotLanded, format!("{at}: {} ≠ {}", shape.address_text, want.hex())));
    }
    Ok(())
}

#[cfg(test)]
mod chain_tests {
    use crate::fault::Known;

    #[test]
    fn a_home_with_a_ledger_keeps_its_chain() {
        let mainnet = crate::deploy::named(crate::deploy::DEFAULT).expect("the default row");
        let other = crate::deploy::KNOWN.iter().find(|d| d.chain_id != mainnet.chain_id).expect("a row on another chain");
        let on = |chain: Option<u64>, network: Option<&str>| {
            let mut s = crate::settings::Settings { network: network.map(str::to_string), ..Default::default() };
            if let Some(c) = chain {
                s.put_write(c, crate::key::Address([0x11; 20]), 0, Vec::new());
            }
            s
        };
        let refused = |s: &crate::settings::Settings, rooted: bool, name: &str| super::chain_kept(s, rooted, name).err().and_then(|f| f.which());
        let known = on(Some(mainnet.chain_id), Some(mainnet.name));
        assert_eq!(refused(&known, true, other.name), Some(Known::NetworkOtherChain), "a ledger here: another chain refused");
        assert_eq!(refused(&known, true, crate::deploy::CUSTOM), Some(Known::NetworkOtherChain), "custom would clear the chain it is on");
        assert_eq!(refused(&known, true, mainnet.name), None, "the same chain");
        assert_eq!(refused(&known, false, other.name), None, "no ledger yet: any chain");
        assert_eq!(refused(&known, true, "nowhere"), None, "a name off the table is the machine's refusal, not this one");
        let custom = on(Some(31337), Some(crate::deploy::CUSTOM));
        assert_eq!(refused(&custom, true, crate::deploy::CUSTOM), None, "custom again: the chain it is on stays");
        assert_eq!(refused(&custom, true, mainnet.name), Some(Known::NetworkOtherChain));
        let set_by_hand = on(Some(mainnet.chain_id), None);
        assert_eq!(refused(&set_by_hand, true, mainnet.name), None, "a chain set by hand: the same chain chosen");
        assert_eq!(refused(&set_by_hand, true, crate::deploy::CUSTOM), None, "a chain off the table, as a custom one reads back: custom leaves it as it is");
        assert_eq!(refused(&on(None, None), true, other.name), None, "a ledger and no chain yet: chosen, not changed");
        let tail = super::chain_kept(&known, true, other.name).err().map(|f| f.tail().to_string()).unwrap_or_default();
        assert!(tail.contains(other.name) && tail.contains(&mainnet.chain_id.to_string()), "{tail}");
    }
}
