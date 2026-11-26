use crate::lang::Key;
use galeed_store::global;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Passcode(&'static str),
    WrongPasscode(u64),
    Locked(u64),
    Busy,
    ScreenLocked,
    Recovery,
    AlreadyHere,
    PrimaryUndeletable,
    KeyBound,
    Mismatch,
    Words(&'static str),
    Keystore(&'static str),
    KeystorePassphrase,
    PassphraseEmpty,
    PenElsewhere(String),
    KeyMaterial(String),
    HeadMismatch,
    WordsCheck,
    CreateSeal(String),
    Interrupted(&'static str),
    Fault(crate::desk_fault::Fault),
}

pub const REFUSAL_PREFIX: &str = "refusal.";

fn spelled_of(name: &str) -> String {
    format!("{REFUSAL_PREFIX}{name}")
}

pub fn refusal_key(name: &str) -> Option<Key> {
    Key::of_refusal(name)
}

fn own_name(name: &str) -> &str {
    if refusal_key(name).is_some() {
        return name;
    }
    name.split_once(crate::lang::DETAIL_JOIN).map_or(name, |(head, _)| head)
}


const R_RANDOM: &str = "random-unavailable";

pub fn no_random(e: std::io::Error) -> Refusal {
    Refusal::named(crate::lang::with_detail(R_RANDOM, e))
}

impl Refusal {
    pub fn count(&self) -> Option<usize> {
        match self {
            _ => None,
        }
    }

    pub fn key(&self) -> Key {
        refusal_key(own_name(&self.name())).unwrap_or(Key::RefusalOther)
    }

    pub fn spelled(&self) -> String {
        match self {
            Refusal::Passcode(rule) => spelled_of(&rule.to_string()),
            Refusal::WrongPasscode(_) => "refusal.passcode".into(),
            Refusal::Locked(_) => "refusal.locked".into(),
            Refusal::ScreenLocked => spelled_of(galeed_store::local::LOCKED),
            Refusal::Busy => "refusal.worker-busy".into(),
            Refusal::Recovery => "refusal.recovery".into(),
            Refusal::AlreadyHere => "refusal.already-here".into(),
            Refusal::PrimaryUndeletable => "refusal.primary-undeletable".into(),
            Refusal::KeyBound => "refusal.key-bound".into(),
            Refusal::Mismatch => "refusal.passcode-mismatch".into(),
            Refusal::Words(why) => format!("refusal.{why}"),
            Refusal::Keystore(why) => format!("refusal.{why}"),
            Refusal::KeystorePassphrase => "refusal.keystore-passphrase".into(),
            Refusal::PassphraseEmpty => "refusal.passphrase-empty".into(),
            Refusal::PenElsewhere(_) => "refusal.pen-elsewhere".into(),
            Refusal::KeyMaterial(_) => "refusal.key-material".into(),
            Refusal::HeadMismatch => "refusal.head-mismatch".into(),
            Refusal::WordsCheck => "refusal.words-check".into(),
            Refusal::CreateSeal(_) => spelled_of(galeed_store::local::CREATE_SEAL_FAILED),
            Refusal::Interrupted(_) => "refusal.interrupted".into(),
            Refusal::Fault(f) if f.name() == "vault" => "refusal.vault".into(),
            Refusal::Fault(f) if f.name() == crate::state::GREY_BROKEN_CHAIN => format!("refusal.{}", crate::state::GREY_BROKEN_CHAIN),
            Refusal::Fault(f) if refusal_key(own_name(f.name())).is_some() => spelled_of(own_name(f.name())),
            Refusal::Fault(_) => "refusal.other".into(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Refusal::Fault(f) => f.name().to_string(),
            other => other.spelled().trim_start_matches(REFUSAL_PREFIX).to_string(),
        }
    }

    pub fn named(said: String) -> Refusal {
        Refusal::Fault(crate::desk_fault::Fault::of(said))
    }

    pub fn of(f: &crate::fault::Fault) -> Refusal {
        Refusal::Fault(crate::desk_fault::Fault::family(f))
    }

    pub fn as_family(&self) -> crate::fault::Fault {
        let words = match self.count() {
            Some(n) => crate::lang::fill1(self.key(), &n.to_string()),
            None => crate::lang::t(self.key()).to_string(),
        };
        let name = self.name();
        let name = name.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default().to_string();
        let f = crate::fault::Fault::unknown(words).in_machine_words(name);
        if self.fault().is_network() {
            f.no_answer()
        } else {
            f
        }
    }

    pub fn fault(&self) -> crate::desk_fault::Fault {
        match self {
            Refusal::Fault(f) => f.clone(),
            other => crate::desk_fault::Fault::of(other.name()),
        }
    }
}

pub fn set_payout(data: &Path, address: &str, payout: &str) -> Result<(), Refusal> {
    let mut now = galeed_store::settings::read(data, address).map_err(|e| Refusal::named(e.kind().to_string()))?;
    let typed = payout.trim().to_lowercase();
    if !typed.is_empty() {
        payout_gate(&typed, address).map_err(Refusal::named)?;
    }
    now.payout = (!typed.is_empty()).then_some(typed);
    let got = galeed_store::settings::write(data, address, &galeed_store::settings::face(&now)).map(|_| ()).map_err(|e| Refusal::named(e.kind().to_string()));
    crate::kept::forget_kind(PAYOUT_HELD);
    got
}

const PAYOUT_HELD: &str = "settings.payout";

pub fn payout_held(data: &Path, address: &str) -> String {
    crate::kept::held(PAYOUT_HELD, address, || payout_of(data, address).ok().flatten().unwrap_or_default())
}


pub fn set_router(data: &Path, address: &str, router: &str) -> Result<(), Refusal> {
    let mut now = galeed_store::settings::read(data, address).map_err(|e| Refusal::named(e.kind().to_string()))?;
    let typed = router.trim().to_lowercase();
    now.router = (!typed.is_empty()).then_some(typed);
    let got = galeed_store::settings::write(data, address, &galeed_store::settings::face(&now)).map(|_| ()).map_err(|e| Refusal::named(e.kind().to_string()));
    crate::kept::forget_kind(ROUTER_HELD);
    got
}

const ROUTER_HELD: &str = "settings.router";

pub fn router_of(data: &Path, address: &str) -> Option<String> {
    crate::kept::held(ROUTER_HELD, address, || galeed_store::settings::read(data, address).ok().and_then(|now| now.router))
}

pub fn payout_of(data: &Path, address: &str) -> Result<Option<String>, Refusal> {
    galeed_store::settings::read(data, address).map(|now| now.payout).map_err(|e| Refusal::named(e.kind().to_string()))
}

pub fn payout_gate(payout: &str, sender: &str) -> Result<(), String> {
    let mut signers = galeed_cli::v3::vault_signers().map_err(|face| crate::publish::says_of(&face))?;
    signers.push(sender.to_lowercase());
    if galeed_cli::v3::payout_refused(payout, &signers) {
        return Err(galeed_cli::names::R_PAYOUT_SIGNING_KEY.to_string());
    }
    Ok(())
}

pub const READY_KEY: &str = "ready.key";
pub const READY_DIR: &str = "ready.dir";
pub const READY_PAYOUT: &str = "ready.payout";

pub fn ready_list(data: &Path, seat: &str) -> Vec<(&'static str, bool)> {
    let key = seat_key(seat);
    let bedded = key.as_deref().is_some_and(|a| galeed_store::places::identity_dir(data, a).is_some_and(|d| galeed_store::local::is_dir(&d)));
    let payout = key
        .as_deref()
        .and_then(|a| galeed_store::settings::read(data, a).ok())
        .and_then(|s| s.payout)
        .is_some();
    let mut rows = vec![(READY_KEY, key.is_some()), (READY_DIR, bedded)];
    if seat == galeed::literals::SEAT_JUDGE {
        rows.push((READY_PAYOUT, payout));
    }
    rows
}

pub fn delete_gate(address: &str, now: u64) -> Result<(), Refusal> {
    let _ = now;
    let port = galeed_cli::vault_own::port();
    let judge = port.identities().ok().and_then(|ids| ids.into_iter().find(|i| i.address.eq_ignore_ascii_case(address))).is_some_and(|i| i.seat == galeed::literals::SEAT_JUDGE);
    if let (true, Some(data), Ok(key)) = (judge, port.data(), port.own_key(address)) {
        let root = crate::account::root_of(&data, address);
        if galeed_store::places::ledger_dir(&data, &root).is_some_and(|dir| galeed_cli::ledger::binds_now(&dir, &key.0)) {
            return Err(Refusal::KeyBound);
        }
    }
    crate::desk_port::retire(address).map_err(|f| Refusal::of(&f))
}


pub fn seat_key(seat: &str) -> Option<String> {
    let role = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == seat)?;
    let (row, _) = crate::register::now_row_listed().ok()??;
    row.current(role).map(|a| a.hex())
}

pub fn backup_dir(data: &Path, chosen: Option<&Path>) -> PathBuf {
    if let Some(d) = chosen {
        return d.to_path_buf();
    }
    global::read(data).ok().and_then(|g| g.backups.last().and_then(|r| Path::new(&r.place).parent().map(Path::to_path_buf))).unwrap_or_else(documents_dir)
}

pub fn documents_dir() -> PathBuf {
    crate::platform::desk::documents_dir()
}

pub fn landed_words(head: &str, files: &[PathBuf]) -> (String, String) {
    let Some(first) = files.first() else { return (head.to_string(), String::new()) };
    let name = first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = first.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let named = if files.len() > 1 { crate::lang::fill2(Key::LandedFiles, &name, &(files.len() - 1).to_string()) } else { name };
    let raw = files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n");
    (crate::lang::fill2(Key::LandedAt, &format!("{head} · {named}"), &folder), raw)
}

pub fn read_handed(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

pub fn note_export(data: &Path, dir: &Path, at: u64) -> Result<(), String> {
    global::update(data, |g| {
        g.last_export = Some(global::LastExport { at, dir: dir.to_string_lossy().into_owned() });
        Ok(())
    })
    .map_err(|e| e.kind().to_string())
}

pub fn export_backup(dir: &Path, password: &str, now: u64) -> Result<crate::backup::Exported, crate::fault::Fault> {
    let made = std::fs::create_dir_all(dir).map_err(|e| crate::fault::classify(&e, &dir.display().to_string())).and_then(|_| crate::backup::export(dir, password, now));
    if made.is_err() {
        let _ = crate::machine::update(|m| m.backup_failed = Some(now));
    }
    made
}

pub fn note_backup(data: &Path, path: &Path, at: u64) -> Result<(), String> {
    let mark = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_micros() as u64);
    let row = global::BackupRow { at, place: path.to_string_lossy().into_owned(), copies: galeed_store::places::dossier_copies(data), mark, files: Vec::new() };
    global::update(data, |g| {
        g.backups.push(row.clone());
        Ok(())
    })
    .map_err(|e| e.kind().to_string())
}

pub fn backup_lag(data: &Path) -> (Option<usize>, Option<global::BackupRow>) {
    let last = global::read(data).ok().and_then(|g| g.backups.last().cloned());
    let m = crate::machine::read().ok();
    let backed = m.as_ref().and_then(|m| m.backup.clone());
    let lag = crate::backup::measured(backed.as_ref()).ok().and_then(|now| crate::machine::backup_behind(backed.as_ref(), Some(now))).map(|n| n as usize);
    (lag, last)
}

pub fn backups_holding(data: &Path, copy: &str) -> Result<Vec<global::BackupRow>, String> {
    Ok(backup_rows(data)?.into_iter().filter(|r| r.copies.iter().any(|c| c == copy)).collect())
}

fn backup_rows(data: &Path) -> Result<Vec<global::BackupRow>, String> {
    match global::read(data) {
        Ok(g) => Ok(g.backups),
        Err(global::GlobalError::Absent) => Ok(Vec::new()),
        Err(e) => Err(e.kind().to_string()),
    }
}

pub fn destroyed_in_backups(data: &Path) -> Result<Vec<(String, Vec<global::BackupRow>)>, String> {
    let rows = backup_rows(data)?;
    let here = galeed_store::places::dossier_copies(data);
    let mut gone: Vec<String> = rows.iter().flat_map(|r| r.copies.iter()).filter(|c| !here.contains(c)).cloned().collect();
    gone.sort();
    gone.dedup();
    Ok(gone.into_iter().map(|c| {
        let holding = rows.iter().filter(|r| r.copies.contains(&c)).cloned().collect();
        (c, holding)
    }).collect())
}


pub fn export_dir(data: &Path, chosen: Option<&Path>) -> PathBuf {
    if let Some(d) = chosen {
        return d.to_path_buf();
    }
    global::read(data).ok().and_then(|g| g.last_export).map(|e| PathBuf::from(e.dir)).unwrap_or_else(documents_dir)
}


pub fn land_export(at: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = at.parent() {
        std::fs::create_dir_all(parent).map_err(|_| galeed_glue::pack::R_UNWRITABLE.to_string())?;
    }
    if std::fs::read(at).is_ok_and(|have| have == bytes) {
        return Ok(());
    }
    galeed_glue::landing::land_bytes(at, bytes).map_err(|t| t.refusal().to_string())
}

pub fn keystore_file_name(address: &str, now: u64) -> String {
    let (y, mo, d) = galeed_store::places::utc_date(now);
    let s = now % 86_400;
    format!("{KEYSTORE_PREFIX}{y:04}-{mo:02}-{d:02}T{:02}-{:02}-{:02}.000000000Z--{}", s / 3600, s % 3600 / 60, s % 60, address.trim_start_matches("0x"))
}

pub const KEYSTORE_PREFIX: &str = "UTC--";

pub fn file_passphrase_twice(first: &str, again: &str) -> Result<Vec<u8>, Refusal> {
    let p = file_passphrase(first)?;
    if first != again {
        return Err(Refusal::Mismatch);
    }
    Ok(p)
}

pub fn file_passphrase(typed: &str) -> Result<Vec<u8>, Refusal> {
    let p = typed.as_bytes().to_vec();
    if p.is_empty() {
        return Err(Refusal::PassphraseEmpty);
    }
    Ok(p)
}

pub fn vault_present(data: &Path) -> bool {
    let _ = data;
    galeed_cli::vault_own::port().head().is_ok_and(|h| h.present)
}

pub fn data_dir() -> PathBuf {
    crate::home::machine_dir().unwrap_or_else(|_| crate::platform::desk::default_data_dir())
}

pub fn door_payload_kept(payload: &[u8]) {
    let _ = payload;
}



#[cfg(test)]
mod tests {
    #[test]
    fn the_copies_a_desk_holds_are_counted_in_its_homes() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[3u8; 16], "judge");
        let pack = "ab".repeat(32);
        let at = galeed_store::places::papers_dir(&d, &me).expect("the seat's papers").join(galeed_store::places::DOSSIER).join("case-1").join(&pack).join(galeed_store::places::BUNDLE_MANIFEST);
        galeed_store::local::write(&at, b"{}").expect("a copy's manifest");
        assert_eq!(galeed_store::places::dossier_copies(&d), vec![galeed_store::places::copy_id("case-1", &pack)]);
    }

    #[test]
    fn a_backup_table_that_does_not_read_is_never_read_as_no_backup() {
        let d = std::env::temp_dir().join(format!("gd-backups-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let copy = galeed_store::places::copy_id("case-1", &"ab".repeat(32));
        assert_eq!(super::backups_holding(&d, &copy), Ok(Vec::new()), "never written: none");
        assert_eq!(super::destroyed_in_backups(&d), Ok(Vec::new()));
        let at = galeed_store::places::global_settings_path(&d);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, b"not the settings").unwrap();
        assert!(super::backups_holding(&d, &copy).is_err(), "there and unreadable: refused by name");
        assert!(super::destroyed_in_backups(&d).is_err());
        let card = include_str!("window/desk_tools.rs");
        assert!(card.contains("if unread { t(Key::SetNotRead).to_string() } else if held_in.is_empty()"), "确认卡读败写「未读取」,不写「无」");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_referral_figure_that_does_not_read_is_never_zero() {
        use galeed::json::Value;
        let row = |credited: Value, due: Value| Value::Obj(vec![("credited".into(), credited), ("duesDue".into(), due), ("kind".into(), Value::Str("dues".into()))]);
        let got = crate::window::desk::referral::build_cases(&[row(Value::Str("120".into()), Value::Str("12".into())), row(Value::Str("一百".into()), Value::Null)]);
        assert_eq!((got[0].credited, got[0].due), (Some(120), Some(12)));
        assert_eq!((got[1].credited, got[1].due), (None, None), "读不成即未读,不是 0");
        let src = include_str!("publish/referral.rs");
        assert!(!src.contains("pr::due(&c, facts.credited).unwrap_or(0)") && !src.contains("pr::due(c, facts.credited).unwrap_or(0)"), "份额算不出不写 0");
    }

    #[test]
    fn reads_that_fail_are_said_as_unread_never_as_zero_or_none() {
        let gate = include_str!("action/ledger.rs");
        let body = &gate[gate.find("fn desk_may_write(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(body.contains("shell.home.as_ref()") && body.contains("home.dir(crate::home::Slot::Ledger)") && !body.contains("shell.desk.account()"), "the ledger is read from the home, not the desk's account");
        assert!(include_str!("window/desk_seats.rs").contains("let Some(amount) = s.seats[i].amount.value() else { return t(Key::SetNotRead).to_string() };"), "an amount that does not read is said");
        let state = include_str!("state.rs");
        assert!(state.contains("let Some(read) = self.ledger.as_ref() else { return Err(crate::cli_app::R_LEDGER_UNREAD.to_string()) };"), "a ledger not read is refused by name");
        assert!(include_str!("window/desk_cases.rs").contains("let mut subs = match s.my_subscriptions() {"), "the case page reads the subscriptions");
        let wizard = include_str!("window/desk_window.rs");
        assert!(wizard.contains("let key = format!(\"{who}|{}|{}|{}\", line.chain_id"), "a line is keyed by its chain");
        let duty = include_str!("duty.rs");
        assert!(duty.contains("Err(why) => out.push(Row::new(Item::Served, SERVED_UNREAD") && !duty.contains("crate::served::rows(&s.data, me).unwrap_or_default()"), "the served rows say a read that failed");
    }
}

#[cfg(test)]
mod payout_tests {
    #[test]
    fn a_signing_key_is_never_a_payout_and_a_cleared_cell_deletes_it() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let me = me.as_str();
        let other = "0x2222222222222222222222222222222222222222";
        crate::archive::bed(&d, me).map_err(|r| r.name()).unwrap();
        assert!(super::set_payout(&d, me, other).is_ok());
        assert_eq!(galeed_store::settings::read(&d, me).unwrap().payout.as_deref(), Some(other));
        let refused = super::set_payout(&d, me, &me.to_uppercase().replace("0X", "0x")).expect_err("the seat's own key");
        assert_eq!(refused.name(), galeed_cli::names::R_PAYOUT_SIGNING_KEY);
        assert_eq!(galeed_store::settings::read(&d, me).unwrap().payout.as_deref(), Some(other), "nothing written");
        super::set_payout(&d, me, "  ").unwrap();
        assert_eq!(galeed_store::settings::read(&d, me).unwrap().payout, None, "cleared: deleted");
        galeed_cli::vault_own::port().lock();
        let locked = super::set_payout(&d, me, other).expect_err("an unread vault refuses");
        assert_ne!(locked.name(), galeed_cli::names::R_PAYOUT_SIGNING_KEY);
        crate::keybox::unlock(crate::desk_port::bench::PIN).expect("the bench's vault opens again");
        assert_eq!(galeed_store::settings::read(&d, me).unwrap().payout, None, "nothing written");
    }

    #[test]
    fn the_payout_read_is_what_the_settings_keep_and_a_locked_vault_is_refused() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let me = me.as_str();
        crate::archive::bed(&d, me).map_err(|r| r.name()).unwrap();
        assert_eq!(super::payout_of(&d, me).map_err(|r| r.name()), Ok(None), "未设即无");
        let other = "0x2222222222222222222222222222222222222222";
        super::set_payout(&d, me, other).unwrap();
        assert_eq!(super::payout_of(&d, me).map_err(|r| r.name()), Ok(Some(other.to_string())), "读出所存");
        galeed_cli::vault_own::port().lock();
        assert!(super::payout_of(&d, me).is_err(), "库锁着具名拒,不读成未设");
        crate::keybox::unlock(crate::desk_port::bench::PIN).expect("the bench's vault opens again");
    }
}
