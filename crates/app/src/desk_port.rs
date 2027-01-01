use crate::fault::{Fault, Known};
use crate::home::Slot;
use crate::identity::{Keys, Row};
use crate::local::{self, Doc, Expect, Owner};
use crate::roles::Role;
use galeed::json::Value;
use galeed_cli::codes::Reason;
use galeed_cli::names as n;
use galeed_cli::vault_own::{self, Head, Ident, Secret32, SecretBytes};
use galeed_store::local::Child;
use galeed_store::{EntryName, Pile, Stored, Survey, Trouble};
use std::io;
use std::path::{Path, PathBuf};

pub fn install() {
    galeed_cli::net::asks_out();
    crate::casepost::asks_stations();
    static DESK: Desk = Desk;
    let _ = galeed_store::local::install(&DESK);
    let _ = vault_own::install(&DESK);
    static VERBS: crate::cli_app::Verbs = crate::cli_app::Verbs;
    galeed_cli::app_own::install(&VERBS);
    galeed_cli::chain::declare();
    galeed_cli::net::guild_chains_by(crate::panel::guild_chains);
    galeed_cli::net::home_chains_by(crate::endpoints::home_chains);
    galeed_cli::net::home_kept_by(crate::endpoints::kept);
    galeed_cli::net::home_indexed_by(crate::endpoints::indexed);
    galeed_cli::net::queued_by(queued);
    crate::bridge::wire_up();
}

fn queued() -> Vec<crate::queue::Queue> {
    use crate::queue::Kept as _;
    homes().filter_map(|h| crate::queue::Queue::read(&crate::home::Home::bare(h)).ok()).collect()
}

struct Desk;

fn code_of(f: &Fault) -> &str {
    f.said().split(':').next().unwrap_or("")
}

fn is(f: &Fault, k: Known) -> bool {
    code_of(f) == k.as_str()
}

fn made_on() -> String {
    crate::own::untouched(&crate::machine::read().unwrap_or_default())
}

fn custom_root(root: &vault_own::Root) -> Result<crate::deploy::Custom, Value> {
    crate::own::root_checked(root).map(|c| crate::own::custom_of(&c)).map_err(|f| crate::cli_family::fault_answer(&f))
}

fn network_on(reg: &mut crate::identity::Registry, id: &str, root: Option<&crate::deploy::Custom>) -> Result<Row, Fault> {
    let Some(c) = root else { return crate::identity::choose_network(reg, id, &made_on()) };
    let row = reg.rows.iter().find(|r| r.id == id).cloned().ok_or_else(|| Fault::known(Known::NoIdentity, id.to_string()))?;
    if let Some(n) = row.network_now() {
        let was = match n {
            crate::deploy::Network::Known(d) => d.chain_id,
            crate::deploy::Network::Custom(x) => x.chain_id,
        };
        crate::own::write_keeps_chain(Some(was), Some(c.chain_id))?;
        return Ok(row);
    }
    crate::identity::choose_network(reg, id, crate::deploy::CUSTOM)?;
    crate::identity::remember_custom(reg, id, c.clone())?;
    reg.rows.iter().find(|r| r.id == id).cloned().ok_or_else(|| Fault::known(Known::NoIdentity, id.to_string()))
}

fn add_existing_with(secret: &[u8; 32], seat: &'static str, label: &str, created: u64, root: Option<&crate::deploy::Custom>) -> Result<String, Value> {
    let role = role_of(seat).ok_or_else(|| no_key(seat))?;
    let k = crate::key::Secret::take(*secret).ok_or_else(|| galeed_cli::cmd::refused(Reason::Derive, vec![]))?;
    let row = crate::register::change(|reg| {
        let row = crate::identity::add_existing(reg, &k, role, true, label)?;
        network_on(reg, &row.id, root)
    })
    .map_err(refusal)?;
    named(&row, role, label)?;
    let address = row.address(role).map(|a| a.hex()).ok_or_else(|| no_key(seat))?;
    if !take(&address, seat, created).map_err(refusal)? {
        return Err(galeed_cli::cmd::refused(Reason::AlreadyHere, vec![(n::K_ADDRESS, galeed_cli::cmd::s(&address))]));
    }
    Ok(address)
}

fn add_words_with(entropy: &[u8], seat: &'static str, label: &str, created: u64, root: Option<&crate::deploy::Custom>) -> Result<String, Value> {
    let role = role_of(seat).ok_or_else(|| no_key(seat))?;
    let text = words_text(entropy).ok_or_else(|| galeed_cli::cmd::refused(Reason::Mnemonic, vec![]))?;
    let fresh = crate::identity::from_words(&text).map_err(refusal)?;
    let held = fresh.address(role).map(|a| a.hex()).and_then(|a| row_of(&a).ok().flatten().map(|(r, _)| (a, r.id)));
    let address = match held {
        Some((a, id)) => {
            if root.is_some() {
                crate::register::change(|reg| network_on(reg, &id, root)).map_err(refusal)?;
            }
            a
        }
        None => {
            let row = crate::register::change(|reg| {
                let row = crate::identity::add_words(reg, &fresh, true, label)?;
                network_on(reg, &row.id, root)
            })
            .map_err(refusal)?;
            named(&row, role, label)?;
            row.address(role).map(|a| a.hex()).ok_or_else(|| no_key(seat))?
        }
    };
    if !take(&address, seat, created).map_err(refusal)? {
        return Err(galeed_cli::cmd::refused(Reason::AlreadyHere, vec![(n::K_ADDRESS, galeed_cli::cmd::s(&address))]));
    }
    Ok(address)
}

fn wrong_count() -> u64 {
    crate::keybox::WRONG_LIMIT.saturating_sub(crate::keybox::tries_left().unwrap_or(0))
}

static OPENED: std::sync::Mutex<Option<crate::keybox::Opened>> = std::sync::Mutex::new(None);

pub fn take_opened() -> Option<crate::keybox::Opened> {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn refusal(f: Fault) -> Value {
    let tail = f.tail_in(crate::lang::Lang::En);
    let words = |f: &Fault| {
        let said = f.which().map_or_else(|| f.said().to_string(), |k| format!("{}:{}", k.as_str(), crate::lang::both(f.what_key().unwrap_or(k.what())).1));
        galeed_cli::cmd::s(&format!("{said} {tail}"))
    };
    if is(&f, Known::PinWrong) {
        return galeed_cli::cmd::refused(Reason::Passcode, vec![(n::K_WRONG_COUNT, Value::Int(wrong_count()))]);
    }
    if f.tail().contains(crate::key::ENTROPY) {
        return galeed_cli::cmd::refused(Reason::Random, vec![(n::K_DETAIL, galeed_cli::cmd::s(tail))]);
    }
    if is(&f, Known::LockedOut) {
        return galeed_cli::cmd::refused(Reason::Locked, vec![(n::K_WRONG_COUNT, Value::Int(wrong_count()))]);
    }
    let credential = |reason: Reason, code: &str| galeed_cli::cmd::refused(reason, vec![(n::K_TOKEN, galeed_cli::cmd::s(code)), (n::K_DETAIL, galeed_cli::cmd::s(tail))]);
    if is(&f, Known::CredentialExpired) {
        return credential(Reason::CredentialExpired, "CREDENTIAL_EXPIRED");
    }
    if is(&f, Known::CredentialShape) {
        return credential(Reason::CredentialShape, "CREDENTIAL_SHAPE");
    }
    if is(&f, Known::CredentialPassMissing) {
        return credential(Reason::CredentialPassMissing, "CREDENTIAL_PASS_MISSING");
    }
    if is(&f, Known::CredentialPassUnknown) {
        return credential(Reason::CredentialPassUnknown, "CREDENTIAL_PASS_UNKNOWN");
    }
    if is(&f, Known::CredentialMissing) || is(&f, Known::Locked) || is(&f, Known::KeyboxLocked) {
        return credential(Reason::CredentialMissing, "CREDENTIAL_MISSING");
    }
    if is(&f, Known::HomeHeld) {
        return credential(Reason::HomeHeld, "HOME_HELD");
    }
    if is(&f, Known::HomeOtherMachine) {
        return credential(Reason::HomeOtherMachine, "HOME_OTHER_MACHINE");
    }
    if is(&f, Known::PinSet) {
        return galeed_cli::cmd::refused(Reason::VaultPresent, vec![]);
    }
    if is(&f, Known::PinShape) {
        return galeed_cli::cmd::refused(Reason::Passcode, vec![(n::K_RULE, galeed_cli::cmd::s(tail))]);
    }
    if is(&f, Known::RecoveryNoMatch) || is(&f, Known::RecoveryNotPrimary) {
        return galeed_cli::cmd::refused(Reason::Recovery, vec![]);
    }
    if is(&f, Known::KdfBelowFloor) {
        return galeed_cli::cmd::refused(Reason::Kdf, vec![]);
    }
    if let Some((_, word)) = BACKUP_WORDS.iter().find(|(k, _)| is(&f, *k)) {
        return galeed_cli::cmd::refused_by(Reason::Backup, word.as_str(), vec![]);
    }
    if is(&f, Known::BackupNotLanded) {
        return galeed_cli::cmd::refused(Reason::BackupNotLanded, vec![(n::K_FILE, galeed_cli::cmd::s(tail))]);
    }
    galeed_cli::cmd::refused(Reason::Vault, vec![(n::K_ERROR, words(&f))])
}

pub const KEY_FILE_NOT_JSON: &str = "json";

fn keystore_unfit(file: &[u8]) -> Option<Value> {
    let (token, mut fields) = match crate::keystore::shape(file) {
        Err(_) => (Known::KeystoreShape, vec![KEY_FILE_NOT_JSON]),
        Ok(s) => {
            let mut shaped = s.unshaped();
            shaped.extend([(s.mac_len, "mac"), (s.ciphertext_len, "ciphertext")].into_iter().filter(|(l, _)| *l == Some(None)).map(|(_, f)| f));
            let over = s.over();
            if shaped.is_empty() && over.is_empty() {
                return None;
            }
            (if shaped.is_empty() { Known::KeystoreParams } else { Known::KeystoreShape }, shaped.into_iter().chain(over).collect())
        }
    };
    fields.sort_unstable();
    fields.dedup();
    let detail = galeed_cli::cmd::obj(vec![(n::K_FIELDS, Value::Arr(fields.into_iter().map(galeed_cli::cmd::s).collect()))]);
    Some(galeed_cli::cmd::refused(Reason::Keystore, vec![(n::K_DETAIL, detail), (n::K_TOKEN, galeed_cli::cmd::s(token.as_str()))]))
}

const BACKUP_WORDS: [(Known, crate::desk_fault::Name); 5] = [
    (Known::BackupPassword, crate::desk_fault::Name::BackupPassword),
    (Known::BackupNotOurs, crate::desk_fault::Name::BackupForeign),
    (Known::BackupTooNew, crate::desk_fault::Name::BackupTooNew),
    (Known::BackupShape, crate::desk_fault::Name::BackupMalformed),
    (Known::BackupNoIdentity, crate::desk_fault::Name::BackupMalformed),
];

fn io_of(f: Fault) -> io::Error {
    if is(&f, Known::Locked) || is(&f, Known::KeyboxLocked) || is(&f, Known::LockedOut) {
        return galeed_store::local::named(galeed_store::local::LOCKED);
    }
    if let Some(u) = local::Unread::of(&f) {
        return galeed_store::local::unread(u.word());
    }
    if is(&f, Known::LocalSeal) {
        return io::Error::new(io::ErrorKind::InvalidData, galeed_store::local::Named(galeed_store::local::LOCAL_SEAL));
    }
    if is(&f, Known::FileMissing) {
        return io::Error::new(io::ErrorKind::NotFound, format!("{} {}", f.said(), f.tail()));
    }
    io::Error::other(format!("{} {}", f.said(), f.tail()))
}

fn trouble_of(f: Fault) -> Trouble {
    let code = if is(&f, Known::Locked) || is(&f, Known::KeyboxLocked) { galeed_store::Code::Unreadable } else { galeed_store::Code::Io };
    Trouble { said: Some(format!("{} {}", f.said(), f.tail())), ..Trouble::of(code) }
}

fn pin_of(p: &[u8]) -> Result<&str, Value> {
    std::str::from_utf8(p).map_err(|_| galeed_cli::cmd::refused(Reason::Passcode, vec![(n::K_RULE, galeed_cli::cmd::s(n::R_PASSCODE_ALNUM))]))
}

pub(crate) fn role_of(seat: &str) -> Option<Role> {
    Role::ALL.into_iter().find(|r| r.as_str() == seat)
}

fn seat_name(r: Role) -> &'static str {
    galeed::literals::SEATS.into_iter().find(|s| *s == r.as_str()).unwrap_or(galeed::literals::SEAT_JUDGE)
}

const SEATS_FILE: &str = "seats.json";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Taken {
    address: String,
    seat: &'static str,
    created: u64,
}

fn machine() -> Result<PathBuf, Fault> {
    crate::home::machine_dir()
}

pub(crate) struct SeatRecords(Vec<(PathBuf, Option<Vec<u8>>)>);

pub(crate) fn seat_records() -> Result<SeatRecords, Fault> {
    let mut out = Vec::new();
    for p in [seats_path()?, opened_path()?] {
        let b = match std::fs::read(&p) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(crate::fault::classify(&e, &p.display().to_string())),
        };
        out.push((p, b));
    }
    Ok(SeatRecords(out))
}

pub(crate) fn put_back_seat_records(kept: &SeatRecords) -> Result<(), Fault> {
    for (p, b) in &kept.0 {
        match b {
            Some(b) => crate::home::put_at(p.parent().unwrap_or(p), &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), b)?,
            None => match std::fs::remove_file(p) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(crate::fault::classify(&e, &p.display().to_string())),
            },
        }
    }
    Ok(())
}

fn seats_path() -> Result<PathBuf, Fault> {
    Ok(machine()?.join(Slot::Desk.as_str()).join(SEATS_FILE))
}

fn taken() -> Result<Vec<Taken>, Fault> {
    let p = seats_path()?;
    let Some(b) = read_machine(&p)? else { return Ok(Vec::new()) };
    let v = galeed::json::parse(&b).map_err(|_| Fault::known(Known::SettingsShape, SEATS_FILE.to_string()))?;
    let Some(Value::Arr(rows)) = v.get("seats") else { return Err(Fault::known(Known::SettingsShape, SEATS_FILE.to_string())) };
    let reg = crate::register::read()?.unwrap_or_default();
    let held: Vec<String> = reg.rows.iter().flat_map(|r| Role::ALL.into_iter().filter_map(|s| r.address(s)).map(|a| a.hex())).collect();
    Ok(rows
        .iter()
        .filter(|r| r.get("address").and_then(Value::as_str).is_some_and(|a| held.iter().any(|h| h == a)))
        .filter_map(|r| {
            Some(Taken {
                address: r.get("address")?.as_str()?.to_string(),
                seat: galeed::literals::SEATS.into_iter().find(|s| Some(*s) == r.get("seat").and_then(Value::as_str))?,
                created: r.get("created").and_then(Value::as_int).unwrap_or(0),
            })
        })
        .collect())
}

pub fn taken_as(address: &str, seat: &str) -> Result<(), Fault> {
    let seat = galeed::literals::SEATS.into_iter().find(|s| *s == seat).ok_or_else(|| Fault::known(Known::NoIdentity, seat.to_string()))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    take(&address.to_ascii_lowercase(), seat, now).map(|_| ())
}

fn write_taken(rows: &[Taken]) -> Result<(), Fault> {
    let mut rows = rows.to_vec();
    rows.sort_by(|a, b| a.address.cmp(&b.address));
    let v = Value::Obj(vec![(
        "seats".to_string(),
        Value::Arr(
            rows.iter()
                .map(|t| {
                    Value::Obj(vec![
                        ("address".to_string(), Value::Str(t.address.clone())),
                        ("created".to_string(), Value::Int(t.created)),
                        ("seat".to_string(), Value::Str(t.seat.to_string())),
                    ])
                })
                .collect(),
        ),
    )]);
    write_machine(&seats_path()?, &galeed::json::canon_bytes(&v))
}

fn take(address: &str, seat: &'static str, created: u64) -> Result<bool, Fault> {
    let mut rows = taken()?;
    if rows.iter().any(|t| t.address == address) {
        return Ok(false);
    }
    rows.push(Taken { address: address.to_string(), seat, created });
    write_taken(&rows)?;
    if let Some(h) = rows_of_register()?.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex() == address)).and_then(|s| home_of(r, s))) {
        crate::home::lay(&h)?;
    }
    Ok(true)
}

pub fn take_untaken() -> Result<(), Fault> {
    let have = taken()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let whole = rows_of_register()?.into_iter().filter(|r| Role::ALL.into_iter().filter_map(|s| r.address(s)).all(|a| !have.iter().any(|t| t.address == a.hex())));
    for r in whole {
        for s in Role::ALL {
            if let Some(a) = r.address(s) {
                take(&a.hex(), seat_name(s), now)?;
            }
        }
    }
    Ok(())
}

pub fn bed_all(data: &std::path::Path) -> Result<(), crate::actions::Refusal> {
    let rows = rows_of_register().map_err(|f| crate::actions::Refusal::named(f.said().to_string()))?;
    for a in rows.iter().flat_map(|r| Role::ALL.into_iter().filter_map(|s| r.address(s))) {
        crate::archive::bed(data, &a.hex())?;
        crate::endpoints::seed(data, &a.hex());
    }
    Ok(())
}

fn rows_of_register() -> Result<Vec<Row>, Fault> {
    Ok(crate::register::read()?.map(|r| r.rows).unwrap_or_default())
}

const RETIRED_FILE: &str = "retired-seats.json";

fn retired_path() -> Result<PathBuf, Fault> {
    Ok(machine()?.join(Slot::Desk.as_str()).join(RETIRED_FILE))
}

fn retired() -> Result<Vec<(String, PathBuf)>, Fault> {
    crate::kept::held(RETIRED_HELD, "", retired_now)
}

const RETIRED_HELD: &str = "retired";

pub fn forget_retired() {
    crate::kept::forget_kind(RETIRED_HELD);
}

fn retired_now() -> Result<Vec<(String, PathBuf)>, Fault> {
    let (m, p) = (machine()?, retired_path()?);
    let Some(b) = read_machine(&p)? else { return Ok(Vec::new()) };
    let shape = || Fault::known(Known::SettingsShape, RETIRED_FILE.to_string());
    let v = galeed::json::parse(&b).map_err(|_| shape())?;
    let Some(Value::Arr(rows)) = v.get("retired") else { return Err(shape()) };
    Ok(rows.iter().filter_map(|r| Some((r.get("address")?.as_str()?.to_string(), crate::home::here_under(&m, std::path::Path::new(r.get("home")?.as_str()?))))).collect())
}

pub fn retire(address: &str) -> Result<(), Fault> {
    let address = address.to_ascii_lowercase();
    let kept = keep_homes(&address, &address);
    crate::kept::forget_kind(RETIRED_HELD);
    kept
}

fn keep_homes(address: &str, key: &str) -> Result<(), Fault> {
    let homes: Vec<PathBuf> = rows_of_register()?.iter().flat_map(|r| Role::ALL.into_iter().filter(|s| r.address(*s).is_some_and(|a| a.hex() == key)).filter_map(|s| home_of(r, s)).collect::<Vec<_>>()).collect();
    let mut rows = retired()?;
    let before = rows.len();
    for h in homes {
        if !rows.iter().any(|(a, at)| a == address && *at == h) {
            rows.push((address.to_string(), h));
        }
    }
    if rows.len() == before {
        return Ok(());
    }
    write_retired(rows)
}

fn write_retired(mut rows: Vec<(String, PathBuf)>) -> Result<(), Fault> {
    rows.sort();
    let v = Value::Obj(vec![(
        "retired".to_string(),
        Value::Arr(rows.iter().map(|(a, h)| Value::Obj(vec![("address".to_string(), Value::Str(a.clone())), ("home".to_string(), Value::Str(h.to_string_lossy().into_owned()))])).collect()),
    )]);
    write_machine(&retired_path()?, &galeed::json::canon_bytes(&v))
}

pub fn home_moved(from: &Path, to: &Path) -> Result<(), Fault> {
    let rows = retired()?;
    if rows.iter().any(|(_, h)| crate::home::same_place(h, from)) {
        write_retired(rows.into_iter().map(|(a, h)| if crate::home::same_place(&h, from) { (a, to.to_path_buf()) } else { (a, h) }).collect())?;
    }
    let (src, dst) = (from.join(Slot::Desk.as_str()).join(galeed_store::places::RECORD), to.join(Slot::Desk.as_str()).join(galeed_store::places::RECORD));
    let (Some(rel), Some(rel_to)) = (rel_under(&src, from), rel_under(&dst, to)) else { return Ok(()) };
    if let Some(plain) = read_place(&src, &Place::Home { root: from.to_path_buf(), rel })? {
        write_place(&dst, &Place::Home { root: to.to_path_buf(), rel: rel_to }, None, &plain)?;
    }
    Ok(())
}

pub const OPENED_FILE: &str = "opened-seats.json";

fn opened_path() -> Result<PathBuf, Fault> {
    Ok(machine()?.join(Slot::Desk.as_str()).join(OPENED_FILE))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Opened {
    identity: String,
    seat: &'static str,
    address: String,
}

fn opened_rows() -> Result<Vec<Opened>, Fault> {
    let p = opened_path()?;
    let Some(b) = read_machine(&p)? else { return Ok(Vec::new()) };
    let shape = || Fault::known(Known::SettingsShape, OPENED_FILE.to_string());
    let v = galeed::json::parse(&b).map_err(|_| shape())?;
    let Some(Value::Arr(rows)) = v.get("opened") else { return Err(shape()) };
    rows.iter()
        .map(|r| {
            Some(Opened {
                identity: r.get("identity")?.as_str()?.to_string(),
                seat: galeed::literals::SEATS.into_iter().find(|s| Some(*s) == r.get("seat").and_then(Value::as_str))?,
                address: r.get("address")?.as_str()?.to_string(),
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(shape)
}

fn held(address: &str) -> Result<(Row, Role), Fault> {
    rows_of_register()?
        .into_iter()
        .find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex() == address)).map(|s| (r.clone(), s)))
        .ok_or_else(|| Fault::known(Known::NoIdentity, address.to_string()))
}

pub const OPENED_HELD: &str = "seat.opened";

pub fn opened_unsigned(address: &str) -> Result<bool, Fault> {
    let address = address.to_ascii_lowercase();
    let (row, seat) = held(&address)?;
    Ok(opened_rows()?.iter().any(|o| o.identity == row.id && o.seat == seat_name(seat) && o.address == address))
}

pub fn open_unsigned(address: &str) -> Result<(), Fault> {
    let address = address.to_ascii_lowercase();
    let (row, seat) = held(&address)?;
    if seat == Role::Judge {
        return Err(Fault::known(Known::SeatDomain, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailSeatDomain, &["galeed/1", crate::lang::t(crate::lang::Key::IdSeatAuthor)]))));
    }
    if let Some(h) = home_of(&row, seat) {
        crate::home::lay(&h)?;
    }
    let mut have = match opened_rows() {
        Ok(rows) => rows,
        Err(f) if f.which() == Some(Known::SettingsShape) => Vec::new(),
        Err(f) => return Err(f),
    };
    let one = Opened { identity: row.id.clone(), seat: seat_name(seat), address };
    if have.contains(&one) {
        return Ok(());
    }
    let first = with_first(&row, seat);
    have.push(one);
    write_opened(have, first)
}

type Firsts = Vec<(String, Role)>;

fn firsts() -> Firsts {
    let read = opened_path().ok().and_then(|p| read_machine(&p).ok().flatten()).and_then(|b| galeed::json::read_open(&b));
    let role = |r: &Value| Role::ALL.into_iter().find(|x| Some(seat_name(*x)) == r.get("seat").and_then(Value::as_str));
    read.and_then(|v| v.get("first").and_then(Value::as_arr).map(|rows| rows.iter().filter_map(|r| Some((r.get("identity")?.as_str()?.to_string(), role(r)?))).collect())).unwrap_or_default()
}

fn open_seats(row: &Row) -> Vec<Role> {
    let rows = opened_rows().unwrap_or_default();
    let rooted = || home_of(row, Role::Judge).is_some_and(|h| crate::ledgerx::rooted(&crate::home::Home::bare(h)));
    Role::ALL.into_iter().filter(|s| if *s == Role::Judge { rooted() } else { rows.iter().any(|o| o.identity == row.id && o.seat == seat_name(*s)) }).collect()
}

fn with_first(row: &Row, opening: Role) -> Firsts {
    let mut all = firsts();
    if !all.iter().any(|(id, _)| *id == row.id) {
        all.push((row.id.clone(), open_seats(row).first().copied().unwrap_or(opening)));
    }
    all
}

pub fn first_seat(row: &Row) -> Option<Role> {
    crate::kept::held(OPENED_HELD, &format!("first:{}", row.id), || firsts().into_iter().find(|(id, _)| *id == row.id).map(|(_, s)| s).or_else(|| open_seats(row).first().copied()))
}

pub fn judge_opening(home: &Path) -> Result<(), Fault> {
    let Some(row) = rows_of_register()?.into_iter().find(|r| home_of(r, Role::Judge).is_some_and(|h| crate::home::same_place(&h, home))) else { return Ok(()) };
    let first = with_first(&row, Role::Judge);
    if first == firsts() {
        return Ok(());
    }
    write_opened(opened_rows()?, first)
}

fn write_opened(mut have: Vec<Opened>, mut first: Firsts) -> Result<(), Fault> {
    first.sort_by(|a, b| a.0.cmp(&b.0));
    let first: Vec<Value> = first.into_iter().map(|(id, s)| Value::Obj(vec![("identity".to_string(), Value::Str(id)), ("seat".to_string(), Value::Str(seat_name(s).to_string()))])).collect();
    have.sort_by(|a, b| (&a.identity, a.seat, &a.address).cmp(&(&b.identity, b.seat, &b.address)));
    let rows = have
        .into_iter()
        .map(|o| Value::Obj(vec![("address".to_string(), Value::Str(o.address)), ("identity".to_string(), Value::Str(o.identity)), ("seat".to_string(), Value::Str(o.seat.to_string()))]))
        .collect();
    write_machine(&opened_path()?, &galeed::json::canon_bytes(&Value::Obj(vec![("first".to_string(), Value::Arr(first)), ("opened".to_string(), Value::Arr(rows))])))?;
    crate::kept::forget_kind(OPENED_HELD);
    Ok(())
}

enum Place {
    Home { root: PathBuf, rel: String },
    Machine { rel: String },
}

fn rel_under(path: &Path, root: &Path) -> Option<String> {
    let r = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = r.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn homes() -> impl Iterator<Item = PathBuf> {
    registered_homes().into_iter().chain(std::iter::once(()).flat_map(|()| on_record()))
}

fn on_record() -> Vec<PathBuf> {
    type Seen = (Option<std::ffi::OsString>, Vec<Option<(u64, std::time::SystemTime)>>);
    static KEPT: std::sync::Mutex<Option<(Vec<PathBuf>, Seen, Vec<PathBuf>)>> = std::sync::Mutex::new(None);
    let seen = |watched: &[PathBuf]| -> Seen { (std::env::var_os(crate::home::HOME_ENV), watched.iter().map(|p| stamp(p)).collect()) };
    if let Some((watched, was, homes)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if seen(watched) == *was {
            return homes.clone();
        }
    }
    #[cfg(test)]
    ON_RECORD.with(|n| n.set(n.get() + 1));
    let first = local::homes_on_record();
    let machine = crate::home::machine_dir().ok();
    let mut watched: Vec<PathBuf> = [machine.clone(), machine.map(|m| m.join(crate::home::PICKED)), crate::machine::path().ok(), crate::machine::sealed_path().ok()].into_iter().flatten().collect();
    watched.extend(first.iter().filter_map(|h| h.parent().map(Path::to_path_buf)));
    watched.sort();
    watched.dedup();
    let was = seen(&watched);
    let homes = local::homes_on_record();
    if homes == first {
        *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((watched, was, homes.clone()));
    }
    homes
}

pub(crate) fn stamp(p: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?))
}

fn registered_homes() -> Vec<PathBuf> {
    static KEPT: std::sync::Mutex<Option<((u64, std::time::SystemTime), Vec<PathBuf>)>> = std::sync::Mutex::new(None);
    let at = crate::register::path().ok().as_deref().and_then(stamp);
    if let (Some(at), Some((was, homes))) = (at, KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref()) {
        if at == *was {
            return homes.clone();
        }
    }
    let Ok(Some(reg)) = crate::register::read() else { return Vec::new() };
    let homes: Vec<PathBuf> = reg.rows.iter().flat_map(|r| Role::ALL.into_iter().filter_map(move |s| home_of(r, s))).collect();
    if let Some(at) = at {
        *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((at, homes.clone()));
    }
    homes
}

fn home_of(row: &Row, seat: Role) -> Option<PathBuf> {
    row.address(seat)?;
    row.home(seat).or_else(|| crate::home::identity_home(&row.id, seat).ok())
}

#[cfg(test)]
thread_local! {
    pub static PLACES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub static REALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub static ON_RECORD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn real(p: &Path) -> Option<PathBuf> {
    #[cfg(test)]
    REALS.with(|n| n.set(n.get() + 1));
    std::fs::canonicalize(p).ok()
}

fn place_of(path: &Path) -> Option<Place> {
    #[cfg(test)]
    PLACES.with(|n| n.set(n.get() + 1));
    let room = Slot::Desk.as_str();
    for h in homes() {
        if let Some(rel) = rel_under(path, &h) {
            if rel.split('/').next() == Some(room) {
                return Some(Place::Home { root: h, rel });
            }
        }
    }
    let m = machine().ok()?;
    let rel = rel_under(path, &m)?;
    (rel.split('/').next() == Some(room)).then_some(Place::Machine { rel })
}

fn expect_of(p: &Place) -> Result<Expect, Fault> {
    Ok(match p {
        Place::Home { root, rel } => Expect { owner: local::read_label(root)?.map(|l| Owner::Home(l.number)), doc: Doc::Desk, rel: Some(rel.clone()) },
        Place::Machine { rel } => Expect { owner: Some(Owner::Machine), doc: Doc::DeskMachine, rel: Some(rel.clone()) },
    })
}

fn open_at(path: &Path, p: &Place, bytes: &[u8]) -> Result<Vec<u8>, Fault> {
    let key = crate::keybox::local_key()?;
    local::open_with(&key, &expect_of(p)?, bytes, &path.display().to_string())
}

fn read_place(path: &Path, p: &Place) -> Result<Option<Vec<u8>>, Fault> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(crate::fault::classify(&e, &path.display().to_string())),
    };
    open_at(path, p, &bytes).map(Some)
}

fn write_place(path: &Path, p: &Place, seen: Option<Option<&[u8]>>, plain: &[u8]) -> Result<(), Fault> {
    let id = match p {
        Place::Home { root, rel } => {
            crate::home::lay(root)?;
            local::ident_in(Owner::Home(local::ensure_label(root)?.number), Doc::Desk, rel, plain)?
        }
        Place::Machine { rel } => local::ident_in(Owner::Machine, Doc::DeskMachine, rel, plain)?,
    };
    let raw = match std::fs::read(path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(crate::fault::classify(&e, &path.display().to_string())),
    };
    let have = raw.as_deref().map(|b| open_at(path, p, b)).transpose()?;
    if let Some(want) = seen {
        if have.as_deref() != want {
            return Err(Fault::known(Known::Conflict, path.display().to_string()));
        }
    }
    let sealed = local::seal(&id, plain)?;
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&dir).map_err(|e| crate::fault::classify(&e, &dir.display().to_string()))?;
    if seen.is_some() {
        return galeed_store::places::rewrite_onto(path, Some(raw.as_deref()), &sealed).map_err(|e| match e.kind() {
            io::ErrorKind::Interrupted | io::ErrorKind::AlreadyExists => Fault::known(Known::Conflict, path.display().to_string()),
            _ if e.to_string().starts_with(galeed_store::ticket::R_TICKET_VOID) => crate::task::void_ticket_fault(&dir),
            _ => crate::fault::classify(&e, &path.display().to_string()),
        });
    }
    let name = path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    crate::home::put_at(&dir, &name, &sealed)
}

fn read_machine(path: &Path) -> Result<Option<Vec<u8>>, Fault> {
    let rel = rel_under(path, &machine()?).unwrap_or_default();
    read_place(path, &Place::Machine { rel })
}

fn write_machine(path: &Path, plain: &[u8]) -> Result<(), Fault> {
    let rel = rel_under(path, &machine()?).unwrap_or_default();
    write_place(path, &Place::Machine { rel }, None, plain)
}

fn account_data(ledger: &Path, account: &str) -> Option<PathBuf> {
    galeed_cli::exit::data_of(ledger, account)
}

fn vault_above(path: &Path) -> Option<PathBuf> {
    let holds = |dir: &Path| dir.join(crate::places::keybox_file()).is_file();
    if let Some(dir) = path.ancestors().find(|a| !a.as_os_str().is_empty() && holds(a)) {
        return Some(dir.to_path_buf());
    }
    let at = path.ancestors().find_map(real)?;
    at.ancestors().find(|a| holds(a)).map(Path::to_path_buf)
}

fn not_desk(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("{} {}", Known::LocalSeal.as_str(), path.display()))
}

fn unwritten(dir: &Path, t: &Trouble) -> bool {
    t.code == galeed_store::Code::Absent && dir.is_dir() && ledger_home(dir).is_some_and(|h| h.is_dir())
}

static APPENDED: std::sync::Mutex<Vec<(PathBuf, String, bool)>> = std::sync::Mutex::new(Vec::new());

static HELD: std::sync::Mutex<Vec<galeed_os::LockFile>> = std::sync::Mutex::new(Vec::new());

thread_local! {
    static IMPORTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

static LANDING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

struct Landing(PathBuf, bool);

impl Drop for Landing {
    fn drop(&mut self) {
        let mut all = LANDING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = all.iter().position(|d| *d == self.0) {
            all.remove(i);
        }
        IMPORTING.with(|i| i.set(self.1));
    }
}

pub fn importing<T>(data: &Path, f: impl FnOnce() -> T) -> T {
    LANDING.lock().unwrap_or_else(|e| e.into_inner()).push(data.to_path_buf());
    let _landing = Landing(data.to_path_buf(), IMPORTING.with(|i| i.replace(true)));
    f()
}

pub fn landing_in(home: &Path) -> bool {
    let all = LANDING.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    all.iter().any(|data| home.starts_with(data) || whole(home).starts_with(whole(data)))
}

pub static MARKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn marks_moved() {
    MARKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn marks() -> u64 {
    MARKS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn take_appended() -> Vec<(PathBuf, String, bool)> {
    APPENDED.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

fn ledger_home(dir: &Path) -> Option<PathBuf> {
    (dir.file_name().map(|x| x.to_string_lossy().to_string()).as_deref() == Some(Slot::Ledger.as_str())).then(|| dir.parent().map(Path::to_path_buf)).flatten()
}

impl galeed_store::local::Sealed for Desk {
    fn root_of(&self, path: &Path) -> Option<PathBuf> {
        if let Some(m) = self.opened_root() {
            if path.starts_with(&m) || homes().any(|h| path.starts_with(&h)) || real(path).zip(real(&m)).is_some_and(|(a, b)| a.starts_with(b)) {
                return Some(m);
            }
        }
        vault_above(path)
    }

    fn opened_root(&self) -> Option<PathBuf> {
        machine().ok().filter(|_| crate::keybox::path().is_ok_and(|k| k.is_file()))
    }

    fn is_open(&self) -> bool {
        crate::keybox::state().is_ok_and(|s| s.keys_ready())
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if let (Some(dir), Some(name)) = (path.parent(), path.file_name()) {
            if ledger_home(dir).is_some_and(|h| homes().any(|x| x == h)) {
                let absent = || io::Error::new(io::ErrorKind::NotFound, path.display().to_string());
                let l = match local::Ledger::open(dir) {
                    Ok(l) => l,
                    Err(f) if unwritten(dir, &trouble_of(f.clone())) => return Err(absent()),
                    Err(f) => return Err(io_of(f)),
                };
                let id = galeed_store::places::entry_id_of(&name.to_string_lossy()).ok_or_else(absent)?;
                if !local::entry_path(dir, &id).map_err(io_of)?.is_file() {
                    return Err(absent());
                }
                return l.read_named(&name.to_string_lossy()).map_err(io_of);
            }
        }
        let p = place_of(path).ok_or_else(|| not_desk(path))?;
        match read_place(path, &p).map_err(io_of)? {
            Some(b) => Ok(b),
            None => Err(io::Error::new(io::ErrorKind::NotFound, path.display().to_string())),
        }
    }

    fn write(&self, path: &Path, plain: &[u8]) -> io::Result<()> {
        let p = place_of(path).ok_or_else(|| not_desk(path))?;
        write_place(path, &p, None, plain).map_err(io_of)
    }

    fn write_onto(&self, path: &Path, seen: Option<&[u8]>, plain: &[u8]) -> io::Result<()> {
        let p = place_of(path).ok_or_else(|| not_desk(path))?;
        write_place(path, &p, Some(seen), plain).map_err(|f| if is(&f, Known::Conflict) { io::Error::new(io::ErrorKind::Interrupted, f.tail().to_string()) } else { io_of(f) })
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<Child>> {
        if ledger_home(dir).is_some_and(|h| homes().any(|x| x == h)) {
            let pile = galeed_store::local::Sealed::pile(self, dir).map_err(|t| io::Error::other(t.code.as_str()))?;
            return Ok(pile
                .items
                .iter()
                .filter_map(|b| galeed_store::places::entry_file(&galeed::hexform::encode(&galeed::entry::entry_id(b))))
                .map(|name| Child { name, dir: false, raw: false })
                .collect());
        }
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            let ft = e.file_type()?;
            let name = e.file_name();
            let raw = name.to_str().is_none() || ft.is_symlink() || crate::home::is_temp_name(&name.to_string_lossy());
            out.push(Child { name: name.to_string_lossy().into_owned(), dir: ft.is_dir(), raw });
        }
        Ok(out)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir_all(&self, dir: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(dir)
    }

    fn seat_dir(&self, _root: &Path, address: &str) -> Option<PathBuf> {
        let reg = crate::register::read().ok()??;
        reg.rows
            .iter()
            .find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex() == address)).and_then(|s| home_of(r, s)))
            .or_else(|| reg.rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.current(*s).is_some_and(|a| a.hex() == address)).and_then(|s| home_of(r, s))))
            .or_else(|| retired().ok()?.into_iter().find(|(a, _)| a == address).map(|(_, h)| h))
    }

    fn machine_room(&self, _root: &Path) -> Option<PathBuf> {
        machine().ok().map(|m| m.join(Slot::Desk.as_str()))
    }

    fn seats(&self, _root: &Path) -> Vec<String> {
        let mut out: Vec<String> = match crate::register::read() {
            Ok(Some(reg)) => reg.rows.iter().flat_map(|r| Role::ALL.into_iter().filter_map(|s| r.address(s)).map(|a| a.hex())).collect(),
            _ => Vec::new(),
        };
        out.extend(retired().unwrap_or_default().into_iter().map(|(a, _)| a));
        out.sort();
        out.dedup();
        out
    }

    fn append(&self, dir: &Path, name: &EntryName, bytes: &[u8]) -> Result<Stored, Trouble> {
        if let Some(h) = ledger_home(dir) {
            crate::home::lay(&h).map_err(trouble_of)?;
        }
        let l = local::Ledger::open_or_create(dir).map_err(trouble_of)?;
        if let Ok(have) = l.read_named(&galeed_store::layout::entry_file_name(name)) {
            return if galeed_store::ledger::identical(&have, bytes) {
                Ok(Stored::AlreadyThere)
            } else {
                Err(Trouble::named(galeed_store::Code::Conflict, galeed_store::layout::entry_file_name(name)))
            };
        }
        let stored = l.append(name, bytes).map_err(trouble_of)?;
        if let (Some(home), Ok(mut v)) = (ledger_home(dir), APPENDED.lock()) {
            v.push((home, galeed::hexform::prefixed(name.as_str()), IMPORTING.with(std::cell::Cell::get)));
        }
        Ok(stored)
    }

    fn pile(&self, dir: &Path) -> Result<Pile, Trouble> {
        match local::Ledger::open(dir).and_then(|l| l.pile()).map_err(trouble_of) {
            Err(t) if unwritten(dir, &t) => Ok(Pile { items: Vec::new() }),
            got => got,
        }
    }

    fn survey(&self, dir: &Path) -> Result<Survey, Trouble> {
        match local::Ledger::open(dir).and_then(|l| l.survey()).map_err(trouble_of) {
            Err(t) if unwritten(dir, &t) => Ok(Survey { items: Vec::new(), skipped: Vec::new() }),
            got => got,
        }
    }
}

fn rows() -> Result<Vec<Row>, Value> {
    Ok(crate::register::read().map_err(refusal)?.map(|r| r.rows).unwrap_or_default())
}

pub(crate) fn handed_over(row: &Row) -> Result<bool, Fault> {
    let outside = crate::identity::outside_words(row);
    if row.backed() && outside.is_empty() {
        return Ok(false);
    }
    let mut handed = Vec::new();
    for s in row.seats() {
        let Some(home) = row.home(s) else { continue };
        let dir = home.join(Slot::Ledger.as_str());
        if dir.is_dir() && crate::succeedx::handed_over(&crate::local::Ledger::open(&dir)?.survey()?.items, row.current(s)).is_some() {
            handed.push(s);
        }
    }
    let filed = std::fs::read(&row.backup_at).ok().and_then(|b| crate::keystore::shape(&b).ok()).and_then(|k| k.address);
    let outside: Vec<Role> = outside.into_iter().filter(|s| filed.is_none() || row.current(*s) != filed).collect();
    Ok(lets_go(&outside, &handed))
}

fn lets_go(outside: &[Role], handed: &[Role]) -> bool {
    !handed.is_empty() && outside.iter().all(|s| handed.contains(s))
}

fn row_of(address: &str) -> Result<Option<(Row, Role)>, Value> {
    let named = |r: &Row, s: Role| r.address(s).is_some_and(|a| a.hex() == address) || r.current(s).is_some_and(|a| a.hex() == address);
    let rows = rows()?;
    Ok(rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex() == address)).map(|s| (r.clone(), s))).or_else(|| rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| named(r, *s)).map(|s| (r.clone(), s)))))
}

fn password_fits(password: &[u8]) -> Result<(), Value> {
    if password.len() > galeed_ui::secret::CAP {
        return Err(galeed_cli::cmd::refused_by(Reason::Keystore, Known::PasswordLong.as_str(), vec![]));
    }
    Ok(())
}

fn no_key(address: &str) -> Value {
    galeed_cli::cmd::refused(Reason::NoKey, vec![(n::K_ADDRESS, galeed_cli::cmd::s(address))])
}

pub fn fresh_words_out(fresh: &crate::identity::Fresh, out: &Path) -> Result<Vec<(usize, crate::secret::Secret)>, Fault> {
    let text = words_text(fresh.entropy()).ok_or_else(|| Fault::known(Known::Entropy, String::new()))?;
    galeed_cli::cmd::write_secret(out.as_os_str(), format!("{text}\n").as_bytes()).map_err(|m| Fault::known(Known::Denied, m.said.text().to_string()))?;
    Ok(text.split(' ').map(crate::secret::Secret::of).enumerate().collect())
}

fn words_text(entropy: &[u8]) -> Option<String> {
    let e: [u8; crate::family::ENTROPY_BYTES] = entropy.try_into().ok()?;
    Some(crate::cryptx::phrase_of(&e))
}

fn owner_only(data: &Path) {
    if !crate::keybox::path().is_ok_and(|k| k.is_file()) {
        return;
    }
    if let Err(e) = galeed_os::keep_owner_only(data) {
        galeed_cli::out::tell(&format!("{}: {e}", galeed_cli::names::BINARY));
    }
}

fn take_writer_command(data: &Path, account: &str) -> String {
    let d = data.display();
    let vault = if galeed_store::local::seat_dir(data, account).is_some() { format!(" --vault {d}") } else { String::new() };
    format!("{} --data {d}{vault} --root {account}", n::A_TAKE_WRITER)
}

impl vault_own::Port for Desk {
    fn machine_proxy(&self) -> galeed_net::Choice {
        crate::machine::proxy_now()
    }

    fn open_data(&self, data: &Path) -> Result<(), Value> {
        let want = crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(data.to_path_buf()), user_home: None };
        if crate::places::set(want) {
            owner_only(data);
            return Ok(());
        }
        let same = machine().is_ok_and(|m| m == data || real(&m) == real(data));
        if same {
            Ok(())
        } else {
            Err(galeed_cli::cmd::refused(Reason::Vault, vec![(n::K_DATA, galeed_cli::cmd::s(&data.to_string_lossy()))]))
        }
    }

    fn data(&self) -> Option<PathBuf> {
        machine().ok()
    }

    fn holds_vault(&self, dir: &Path) -> bool {
        dir.join(crate::places::keybox_file()).is_file()
    }

    fn pen(&self, ledger: &Path, account: &str) -> Option<Value> {
        let data = account_data(ledger, account)?;
        if let Some(r) = crate::audit::write_blocked_at(&data, account) {
            return Some(galeed_cli::cmd::refused_by(Reason::DeskRule, &r.name(), vec![(n::K_ADDRESS, galeed_cli::cmd::s(account))]));
        }
        if galeed_cli::exit::behind(&data, account) {
            let mut more = vec![(n::K_ADDRESS, galeed_cli::cmd::s(account))];
            if crate::exit::state(&data, account).unread.is_some() {
                more.push((n::K_DETAIL, galeed_cli::cmd::s(n::A_TAKE_WRITER)));
                more.push((n::K_COMMAND, galeed_cli::cmd::s(&take_writer_command(&data, account))));
            }
            return Some(galeed_cli::cmd::refused_by(Reason::DeskRule, galeed_cli::exit::R_BEHIND, more));
        }
        let Err(refused) = crate::pen::here(&data, account) else {
            let home = crate::endpoints::family_home(&data, account)?;
            let f = crate::sendx::write_gates(home.root()).err()?;
            let k = f.which().filter(|k| matches!(k, crate::fault::Known::LedgerNotFetched | crate::fault::Known::NewerElsewhere))?;
            return Some(galeed_cli::named::of(galeed_glue::door::Own::ReadOnly, k.as_str(), f.tail(), false, "").value);
        };
        let name = refused.name();
        let next = if name == crate::pen::R_PENDING {
            Some(n::A_ACCOUNT_RECEIVE)
        } else if name == crate::pen::R_HANDED {
            Some(n::A_ACCOUNT_TAKE_OVER)
        } else if name == crate::desk_fault::Name::PenElsewhere.as_str() {
            Some(n::A_TAKE_WRITER)
        } else {
            None
        };
        let mut more = vec![(n::K_ADDRESS, galeed_cli::cmd::s(account))];
        more.extend(next.map(|v| (n::K_DETAIL, galeed_cli::cmd::s(v))));
        if next == Some(n::A_TAKE_WRITER) {
            more.push((n::K_COMMAND, galeed_cli::cmd::s(&take_writer_command(&data, account))));
        }
        Some(galeed_cli::cmd::refused_by(Reason::DeskRule, &name, more))
    }

    fn took_over(&self, data: &Path, account: &str) -> Result<(), Value> {
        took_over_at(data, account)
    }

    fn may_hand(&self, data: &Path, account: &str) -> Option<Value> {
        may_hand_at(data, account)
    }

    fn checked_read(&self, machine: &Path, file: &str) -> Option<Vec<u8>> {
        crate::local::read(&machine.join(crate::sendx::record::DIR).join(file), crate::local::Doc::Checked).ok().flatten()
    }

    fn checked_put(&self, machine: &Path, file: &str, plain: &[u8]) -> Result<(), String> {
        crate::local::put(&machine.join(crate::sendx::record::DIR), file, crate::local::Doc::Checked, plain).map_err(|f| f.raw())
    }

    fn mark_behind(&self, data: &Path, account: &str, missing: Option<usize>) {
        let Some(home) = crate::endpoints::family_home(data, account) else { return };
        let kept = match missing {
            Some(n) => crate::restorex::write(&home, &crate::restorex::State::NewerElsewhere { missing: n, lacks: Vec::new() }).is_ok(),
            None => match crate::restorex::read(&home) {
                Ok(Some(crate::restorex::State::NewerElsewhere { .. })) => crate::restorex::clear(&home).is_ok(),
                _ => false,
            },
        };
        if kept {
            marks_moved();
        }
    }

    fn proven(&self, ledger: &Path, account: &str) -> Option<std::collections::BTreeSet<String>> {
        let data = account_data(ledger, account)?;
        let rows = crate::ledger::read(&data, account).rows().ok()?.to_vec();
        Some(rows.into_iter().filter(|r| r.proven).map(|r| r.entry_id.to_ascii_lowercase()).collect())
    }

    fn landed(&self, ledger: &Path, account: &str) -> Option<std::collections::BTreeSet<String>> {
        crate::ledger::landed(&account_data(ledger, account)?, account)
    }

    fn head(&self) -> Result<Head, Value> {
        let s = crate::keybox::state().map_err(refusal)?;
        Ok(Head {
            present: !matches!(s, crate::keybox::State::Absent),
            locked: matches!(s, crate::keybox::State::LockedOut),
            wrong_count: match s {
                crate::keybox::State::Locked { wrong } => wrong,
                crate::keybox::State::LockedOut => crate::keybox::WRONG_LIMIT,
                _ => wrong_count(),
            },
        })
    }

    fn unlock(&self, passcode: &[u8]) -> Result<(), Value> {
        crate::keybox::unlock(pin_of(passcode)?).map_err(refusal)?;
        let _ = local::settle_pending();
        if let Ok(m) = machine() {
            let _ = crate::pen::settle_restore(&m);
        }
        Ok(())
    }

    fn unlock_credential(&self, now: u64, pass: Option<&str>) -> Result<(), Value> {
        let opened = crate::keybox::open_with_credential(now, pass).map_err(|t| refusal(Fault::from(t)))?;
        *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some(opened);
        galeed_chain::action::keep_in(crate::sendx::record::settled_keeper());
        let _ = local::settle_pending();
        if let Ok(m) = machine() {
            let _ = crate::pen::settle_restore(&m);
        }
        Ok(())
    }

    fn is_open(&self) -> bool {
        crate::keybox::state().is_ok_and(|s| s.keys_ready())
    }

    fn lock(&self) {
        crate::keybox::lock();
    }

    fn passcode_rule(&self, passcode: &[u8]) -> Option<&'static str> {
        match std::str::from_utf8(passcode) {
            Ok(p) => crate::keybox::pin_trouble(p).map(|t| t.as_str()),
            Err(_) => Some(crate::keybox::PinTrouble::Shape.as_str()),
        }
    }

    fn init(&self, passcode: &[u8], entropy: &[u8], seat: &'static str, label: &str, created: u64) -> Result<String, Value> {
        let role = role_of(seat).ok_or_else(|| no_key(seat))?;
        let text = words_text(entropy).ok_or_else(|| galeed_cli::cmd::refused(Reason::Mnemonic, vec![]))?;
        crate::keybox::set_pin(pin_of(passcode)?).map_err(refusal)?;
        let fresh = crate::identity::from_words(&text).map_err(refusal)?;
        let held = fresh.address(role).map(|a| a.hex()).filter(|a| row_of(a).ok().flatten().is_some());
        let address = match held {
            Some(a) => a,
            None => {
                let network = made_on();
                let row = crate::register::change(|reg| {
                    let row = crate::identity::add_words(reg, &fresh, true, label)?;
                    crate::identity::choose_network(reg, &row.id, &network)
                })
                .map_err(refusal)?;
                named(&row, role, label)?;
                row.address(role).map(|a| a.hex()).ok_or_else(|| no_key(seat))?
            }
        };
        take(&address, seat, created).map_err(refusal)?;
        if let Ok(m) = machine() {
            owner_only(&m);
        }
        Ok(address)
    }

    fn change_passcode(&self, old: &[u8], new: &[u8]) -> Result<(), Value> {
        crate::keybox::change_pin(pin_of(old)?, pin_of(new)?).map_err(refusal)
    }

    fn recover(&self, secret: &[u8], new: &[u8]) -> Result<(), Value> {
        let pin = pin_of(new)?;
        if secret.len() == crate::family::ENTROPY_BYTES {
            let fresh = words_text(secret).map(|t| crate::identity::from_words(&t)).transpose().map_err(refusal)?.ok_or_else(|| galeed_cli::cmd::refused(Reason::Recovery, vec![]))?;
            crate::identity::recover_with(&fresh, pin).map_err(refusal)?;
        } else {
            let s: [u8; 32] = secret.try_into().map_err(|_| galeed_cli::cmd::refused(Reason::Recovery, vec![]))?;
            let k = crate::key::Secret::take(s).ok_or_else(|| galeed_cli::cmd::refused(Reason::Recovery, vec![]))?;
            crate::key::recover_with(&k, pin).map_err(refusal)?;
        }
        let _ = local::settle_pending();
        Ok(())
    }

    fn identities(&self) -> Result<Vec<Ident>, Value> {
        let rows = rows()?;
        let taken = taken().map_err(refusal)?;
        let primary = crate::keybox::primary().map_err(refusal)?.map(|(id, _)| id);
        let mut out = Vec::new();
        for r in &rows {
            let first = Role::ALL
                .into_iter()
                .filter_map(|s| r.address(s).map(|a| a.hex()))
                .filter_map(|a| taken.iter().find(|t| t.address == a))
                .min_by_key(|t| t.created)
                .map(|t| t.address.clone());
            for s in Role::ALL {
                let Some(a) = r.address(s) else { continue };
                let address = a.hex();
                let Some(t) = taken.iter().find(|t| t.address == address) else { continue };
                let is_primary = primary.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&r.id)) && first.as_deref() == Some(address.as_str());
                let current = r.current(s).map_or_else(|| address.clone(), |c| c.hex());
                let m = machine().ok();
                let office = m.as_deref().and_then(|m| crate::moves::retired_key(m, &address));
                let retired = office.is_some();
                let current_retired = m.as_deref().is_some_and(|m| crate::moves::successor(m, &current).is_some());
                out.push(Ident {
                    address,
                    current,
                    seat: seat_name(s),
                    kind: if matches!(r.keys, Keys::Both { .. }) { vault_own::KIND_WORDS } else { vault_own::KIND_EXISTING },
                    label: r.label.clone(),
                    primary: is_primary,
                    created: t.created,
                    retired,
                    current_retired,
                    office: office.flatten().unwrap_or_default(),
                    identity: r.id.clone(),
                });
            }
        }
        Ok(out)
    }

    fn key(&self, address: &str) -> Result<Secret32, Value> {
        let (row, seat) = row_of(address)?.ok_or_else(|| no_key(address))?;
        let a = row.current(seat).ok_or_else(|| no_key(address))?;
        let k = crate::key::load(Some(&crate::places::key_slot(&a))).map_err(refusal)?.ok_or_else(|| no_key(address))?;
        Ok(Secret32(k.lend_to_desk(|b| *b)))
    }

    fn own_key(&self, address: &str) -> Result<Secret32, Value> {
        let a = crate::key::Address::parse(address).ok_or_else(|| no_key(address))?;
        let k = crate::key::load(Some(&crate::places::key_slot(&a))).map_err(refusal)?.ok_or_else(|| no_key(address))?;
        Ok(Secret32(k.lend_to_desk(|b| *b)))
    }

    fn receiving(&self, address: &str, make: bool) -> Result<galeed::cryptox::AgeIdentity, Value> {
        crate::keybind::receiving(address, make).map_err(refusal)
    }

    fn add_existing(&self, secret: &[u8; 32], seat: &'static str, label: &str, created: u64) -> Result<String, Value> {
        add_existing_with(secret, seat, label, created, None)
    }

    fn add_words(&self, entropy: &[u8], seat: &'static str, label: &str, created: u64) -> Result<String, Value> {
        add_words_with(entropy, seat, label, created, None)
    }

    fn add_existing_on(&self, secret: &[u8; 32], seat: &'static str, label: &str, created: u64, root: &vault_own::Root) -> Result<String, Value> {
        add_existing_with(secret, seat, label, created, Some(&custom_root(root)?))
    }

    fn add_words_on(&self, entropy: &[u8], seat: &'static str, label: &str, created: u64, root: &vault_own::Root) -> Result<String, Value> {
        add_words_with(entropy, seat, label, created, Some(&custom_root(root)?))
    }

    fn remove(&self, address: &str) -> Result<(Ident, bool), Value> {
        let gone = self.identities()?.into_iter().find(|i| i.address == address).ok_or_else(|| no_key(address))?;
        let (row, seat) = row_of(address)?.ok_or_else(|| no_key(address))?;
        let others = matches!(row.keys, Keys::Both { .. })
            && Role::ALL.into_iter().filter(|s| *s != seat).filter_map(|s| row.address(s)).any(|a| taken().unwrap_or_default().iter().any(|t| t.address == a.hex()));
        if !others {
            let handed = handed_over(&row).map_err(refusal)?;
            retire(address).map_err(refusal)?;
            crate::register::change(|reg| crate::identity::delete(reg, &row.id, handed)).map_err(|f| {
                if is(&f, Known::DeleteUnbacked) {
                    galeed_cli::cmd::refused_by(Reason::DeskRule, Known::DeleteUnbacked.as_str(), vec![(n::K_ADDRESS, galeed_cli::cmd::s(address))])
                } else {
                    refusal(f)
                }
            })?;
        }
        let mut rows = taken().map_err(refusal)?;
        rows.retain(|t| t.address != address);
        write_taken(&rows).map_err(refusal)?;
        Ok((gone, !others))
    }

    fn mark_retired(&self, address: &str, to: &str) -> Result<Ident, Value> {
        if !taken().map_err(refusal)?.iter().any(|t| t.address == address) {
            return Err(no_key(address));
        }
        let (row, seat) = row_of(address)?.ok_or_else(|| no_key(address))?;
        let from = row.current(seat).map(|a| a.hex()).ok_or_else(|| no_key(address))?;
        if crate::key::Address::parse(to).is_none() {
            return Err(no_key(address));
        }
        let m = machine().map_err(refusal)?;
        let household = crate::account::root_of(&m, &from);
        crate::moves::settle_landed(&m, &household, &from, &to.to_ascii_lowercase()).map_err(|e| galeed::answer::refused(&e, vec![]))?;
        self.identities()?.into_iter().find(|i| i.address == address).ok_or_else(|| no_key(address))
    }

    fn hold_writer(&self, at: &std::path::Path, keep: bool) -> Result<(), Value> {
        let dirs = |d: &std::path::Path| -> Vec<std::path::PathBuf> { std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default() };
        let below = dirs(at).into_iter().flat_map(|d| dirs(&d));
        let above = at.ancestors().take(4).map(std::path::Path::to_path_buf);
        for home in below.chain(above).filter(|d| galeed_seal::writer::lock_path(d).is_file()) {
            let path = galeed_seal::writer::lock_path(&home);
            let mut o = galeed_os::Options::new();
            o.read(true).write(true);
            let Ok(held) = galeed_os::LockFile::open(&o, &path) else { continue };
            if !galeed_os::lock_now(held.file()) {
                return Err(galeed_cli::cmd::refused(Reason::HomeHeld, vec![(n::K_TOKEN, galeed_cli::cmd::s("HOME_HELD")), (n::K_DETAIL, galeed_cli::cmd::s(&home.display().to_string()))]));
            }
            if keep {
                HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(held);
            }
        }
        Ok(())
    }

    fn export_key(&self, address: &str, password: &[u8]) -> Result<Vec<u8>, Value> {
        password_fits(password)?;
        if std::str::from_utf8(password).map_or(0, |p| p.chars().count()) < crate::backup::PASSWORD_MIN {
            return Err(galeed_cli::cmd::refused_by(Reason::Keystore, Known::PasswordShort.as_str(), vec![]));
        }
        let (row, seat) = row_of(address)?.ok_or_else(|| no_key(address))?;
        let a = row.current(seat).ok_or_else(|| no_key(address))?;
        let k = crate::key::load(Some(&crate::places::key_slot(&a))).map_err(refusal)?.ok_or_else(|| no_key(address))?;
        let pw = std::str::from_utf8(password).map_err(|_| galeed_cli::cmd::refused(Reason::Keystore, vec![]))?;
        let ks = crate::keystore::encrypt(&k, pw, crate::keystore::Params::standard(), now_secs()).map_err(refusal)?;
        Ok(ks.json)
    }

    fn key_backed_up(&self, address: &str, at: &Path) -> Result<(), Value> {
        let (row, _) = row_of(address)?.ok_or_else(|| no_key(address))?;
        let at = at.display().to_string();
        crate::register::change(|reg| crate::identity::mark(reg, &row.id, false, true, Some(&at))).map_err(refusal)
    }

    fn read_key_file(&self, file: &[u8], password: &[u8]) -> Result<Secret32, Value> {
        password_fits(password)?;
        let pw = std::str::from_utf8(password).map_err(|_| galeed_cli::cmd::refused(Reason::Keystore, vec![]))?;
        if let Some(refused) = keystore_unfit(file) {
            return Err(refused);
        }
        let k = crate::keystore::decrypt(file, pw).map_err(|f| galeed_cli::cmd::refused(Reason::Keystore, vec![(n::K_TOKEN, galeed_cli::cmd::s(code_of(&f)))]))?;
        Ok(Secret32(k.lend_to_desk(|b| *b)))
    }

    fn words_entropy(&self, words: &str) -> Result<SecretBytes, Value> {
        crate::cryptx::entropy_of(words).map(|e| SecretBytes(e.to_vec())).map_err(|t| {
            let token = match t {
                crate::cryptx::PhraseTrouble::WordCount(_) => "word-count",
                crate::cryptx::PhraseTrouble::NotAPhrase => "checksum",
            };
            galeed_cli::cmd::refused(Reason::Mnemonic, vec![(n::K_TOKEN, galeed_cli::cmd::s(token))])
        })
    }


    fn words_of(&self, entropy: &[u8]) -> Option<String> {
        words_text(entropy)
    }

    fn backup(&self, password: &[u8], dir: &Path, now: u64) -> Result<(PathBuf, Vec<String>), Value> {
        let pw = std::str::from_utf8(password).map_err(|_| galeed_cli::cmd::refused(Reason::Backup, vec![]))?;
        let done = crate::actions::export_backup(dir, pw, now).map_err(refusal)?;
        let m = machine().map_err(refusal)?;
        crate::actions::note_backup(&m, &done.path, now).map_err(|e| galeed_cli::cmd::refused_by(Reason::Vault, &e, vec![(n::K_FILE, galeed_cli::cmd::s(&done.path.to_string_lossy()))]))?;
        let copies = galeed_store::places::dossier_copies(&m);
        Ok((done.path, copies))
    }

    fn swap_account(&self, data: &Path, addr: &str, land: &mut dyn FnMut() -> Result<(), String>) -> Result<String, Value> {
        crate::exit::swap_account(data, addr, land).map_err(|r| galeed_cli::cmd::refused(Reason::DeskRule, vec![(n::K_TOKEN, galeed_cli::cmd::s(&r.name()))]))
    }
}

fn named(row: &Row, _role: Role, label: &str) -> Result<(), Value> {
    if label.trim().is_empty() {
        return Ok(());
    }
    crate::register::change(|reg| crate::identity::rename(reg, &row.id, label.trim())).map(|_| ()).map_err(refusal)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
#[path = "../tests/common/desk_bench.rs"]
pub mod bench;

#[cfg(feature = "tests-name-a-place")]
fn a_test_program(exe: &std::path::Path) -> bool {
    exe.parent().and_then(|d| d.file_name()).is_some_and(|d| d == "deps")
}

#[cfg(not(feature = "tests-name-a-place"))]
pub fn unplaced() -> crate::places::Places {
    crate::places::Places::product()
}

#[cfg(feature = "tests-name-a-place")]
pub fn unplaced() -> crate::places::Places {
    if galeed_os::data_named() == Ok(None) && std::env::current_exe().is_ok_and(|e| a_test_program(&e)) {
        panic!("this test reads the data place and set none: the product's own place is this user's real home; call app::places::set with a folder of the test first");
    }
    crate::places::Places::product()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ledger_handed_over_on_one_seat_does_not_let_go_of_another_seats_key() {
        use Role::{Guild, Judge};
        assert!(!lets_go(&[Guild], &[Judge]), "victim: one whose judge ledger was handed over and whose guild key, backed up nowhere, went with the identity");
        assert!(!lets_go(&[Judge, Guild], &[Judge]));
        assert!(lets_go(&[Judge], &[Judge]) && lets_go(&[Judge, Guild], &[Guild, Judge]), "every key the words do not give is one handed over");
        assert!(lets_go(&[], &[Judge]) && !lets_go(&[], &[]), "a key brought in, with no words to look among");
    }

    #[test]
    fn no_backup_fault_is_answered_as_a_vault_refusal() {
        let backup: Vec<Known> = Known::ALL.into_iter().filter(|k| k.as_str().starts_with("BACKUP_")).collect();
        assert!(backup.len() >= 6, "the backup faults are found: {backup:?}");
        for k in backup {
            let v = refusal(Fault::known(k, "x"));
            let reason = v.get(n::K_REASON).and_then(Value::as_str).unwrap_or_default().to_string();
            assert_ne!(reason, "E_VAULT", "{k:?}: {v:?}");
            assert!(v.get(n::K_ERROR).is_none(), "{k:?} carries no family words: {v:?}");
        }
    }

    #[test]
    fn an_import_inside_an_import_leaves_the_outer_one_standing() {
        let flag = || IMPORTING.with(std::cell::Cell::get);
        let data = std::path::Path::new("/nowhere/gl-landing");
        let home = data.join("0xab/judge");
        importing(data, || {
            importing(data, || assert!(flag() && landing_in(&home)));
            assert!(flag() && landing_in(&home), "the outer import still stands");
        });
        assert!(!flag() && !landing_in(&home));
        let _ = std::panic::catch_unwind(|| importing(data, || panic!("an import that breaks off")));
        assert!(!flag() && !landing_in(&home), "an import that broke off is no longer landing");
    }

    #[cfg(feature = "tests-name-a-place")]
    #[test]
    fn only_a_test_program_is_told_apart_from_the_product() {
        use std::path::Path;
        assert!(a_test_program(&std::env::current_exe().unwrap()), "this one");
        for p in ["/x/deps/app", "/x/deps/galeed-desk-app", "C:/deps/app.exe"] {
            assert!(a_test_program(Path::new(p)), "{p}: a folder alone does not tell the product apart, so the product carries none of this");
        }
        for p in ["/Applications/Galeed.app/Contents/MacOS/app", "/usr/bin/galeed", "/x/target/release/galeed", "C:/Program Files/Galeed/app.exe"] {
            assert!(!a_test_program(Path::new(p)), "{p}: a program a test starts reads the place it was given");
        }
    }

    fn guild_key(byte: u8, backed: bool) -> String {
        let k = crate::key::Secret::take([byte; 32]).expect("a key in range");
        let row = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Guild, backed, "")).expect("the key comes in");
        let address = row.address(Role::Guild).expect("its guild seat").hex();
        assert!(take(&address, "guild", 2).expect("the seat table writes"), "taken here");
        address
    }

    #[test]
    fn a_home_whose_writer_lock_is_held_is_refused_from_its_data_directory_and_from_inside_it() {
        let (_turn, machine) = bench::empty();
        let home_dir = machine.join("keyed").join("judge");
        std::fs::create_dir_all(home_dir.join("settings")).unwrap();
        std::fs::write(galeed_seal::writer::lock_path(&home_dir), b"").unwrap();
        let port = galeed_cli::vault_own::port();
        let code = |got: Result<(), Value>| got.err().and_then(|v| v.get("reason").and_then(Value::as_str).map(str::to_string));
        assert_eq!(code(port.hold_writer(&machine, false)), None, "没人拿着即拿得到,试过即放");
        let holder = galeed_seal::writer::take(&home_dir, &machine).unwrap();
        assert!(matches!(holder.took, galeed_seal::writer::Took::Writer));
        assert_eq!(code(port.hold_writer(&machine, true)).as_deref(), Some("E_HOME_HELD"), "从数据目录看得见");
        let ledger = home_dir.join("ledger");
        std::fs::create_dir_all(&ledger).unwrap();
        assert_eq!(code(port.hold_writer(&ledger, true)).as_deref(), Some("E_HOME_HELD"), "从家里的账本目录也看得见");
        drop(holder);
        assert_eq!(code(port.hold_writer(&machine, false)), None, "放了即拿得到");
    }

    #[test]
    fn a_retired_home_on_record_is_read_in_the_machine_directory_open_now() {
        let (_turn, machine, _me) = bench::vault(&[9u8; 16], "judge");
        let old = machine.with_file_name(format!("{}-old", machine.file_name().and_then(|n| n.to_str()).unwrap_or("m")));
        let _ = std::fs::remove_dir_all(&old);
        std::fs::create_dir_all(machine.join("keyed").join("judge")).expect("the home here");
        let here = super::machine().expect("the machine directory").join("keyed").join("judge");
        let address = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d";
        let recorded = old.join("keyed").join("judge");
        let row = Value::Obj(vec![("address".to_string(), Value::Str(address.into())), ("home".to_string(), Value::Str(recorded.to_string_lossy().into_owned()))]);
        let v = Value::Obj(vec![("retired".to_string(), Value::Arr(vec![row]))]);
        write_machine(&retired_path().expect("the record's place"), &galeed::json::canon_bytes(&v)).expect("the record writes");
        let rows = retired().expect("the record reads");
        assert_eq!(rows, vec![(address.to_string(), here.clone())], "read where it lies now, not at {}", recorded.display());
    }

    #[test]
    fn a_moved_seat_home_carries_its_record_for_each_of_the_three_seats() {
        for (i, seat) in [Role::Judge, Role::Guild, Role::Verifier].into_iter().enumerate() {
            let (_turn, machine, me) = bench::vault(&[21 + i as u8; 16], seat.as_str());
            let (row, _) = crate::register::now_row_listed().expect("the register").expect("a seat");
            assert_eq!(row.address(seat).map(|a| a.hex()), Some(me.clone()), "{seat:?}: the key sits in this seat");
            let from = row.home(seat).expect("the seat's home");
            let keys = vec![me.clone(), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d".to_string()];
            galeed_store::identity::keep_record(&machine, &me, &keys).expect("the record kept");
            let household = "0x00000000000000000000000000000000000000aa".to_string();
            write_retired(vec![(household.clone(), from.clone())]).expect("a household on record");
            let to = machine.join(format!("moved-{}", seat.as_str()));
            std::fs::create_dir_all(&to).expect("the new folder");
            let was = crate::register::change_listed(|reg| Ok(crate::identity::seat_home_set(reg, &row.id, seat, &to.display().to_string()))).expect("the register follows").flatten();
            assert!(was.is_some(), "{seat:?}: the seat moved");
            crate::own::home_follows(&from, &to).expect("the records follow");
            assert_eq!(galeed_store::identity::record_keys(&machine, &me), keys, "{seat:?}: the record reads at the new home");
            assert!(to.join(Slot::Desk.as_str()).join(galeed_store::places::RECORD).is_file(), "{seat:?}: it lies there");
            assert_eq!(retired().expect("the record reads"), vec![(household.clone(), to.clone())], "{seat:?}: the household follows");
            crate::register::change_listed(|reg| Ok(crate::identity::seat_home_set(reg, &row.id, seat, &from.display().to_string()))).expect("back").flatten();
            crate::own::home_follows(&to, &from).expect("the records follow back");
            assert_eq!(galeed_store::identity::record_keys(&machine, &me), keys, "{seat:?}: and back");
            assert_eq!(retired().expect("the record reads"), vec![(household, from.clone())], "{seat:?}: the household back");
        }
    }

    #[test]
    fn a_move_to_a_key_held_elsewhere_lands_in_the_record_and_keeps_the_office_here() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let port = galeed_cli::vault_own::port();
        let elsewhere = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d";
        let id = port.mark_retired(&me, elsewhere).expect("lands");
        assert!(id.retired, "the record says the key retired");
        assert_eq!(id.current, me, "the key in office is still the one held here");
        assert_eq!(crate::moves::successor(&data, &me).as_deref(), Some(elsewhere), "its successor is named");
        let reg = crate::register::read().unwrap().unwrap();
        assert!(reg.rows.iter().all(|r| Role::ALL.into_iter().all(|s| r.current(s).is_none_or(|c| c.hex() != elsewhere))), "no key of another desk in office");
        assert!(crate::identity::account_now(&reg).is_some_and(|a| crate::keybox::present(&a).unwrap_or(false)), "the slot that signs is held here");
        assert!(port.key(&me).is_ok(), "the key door still opens the seat's key");
        let stranger = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c";
        let refused = port.mark_retired(stranger, &me).expect_err("不在库里即具名拒,不答空");
        assert_eq!(refused.get(n::K_ADDRESS).and_then(Value::as_str), Some(stranger));
    }

    #[test]
    fn a_move_to_a_key_held_here_moves_the_office_to_it() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let k = crate::key::Secret::take([0x61; 32]).expect("a key");
        let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Judge, true, "next")).expect("comes in").address(Role::Judge).expect("judge seat").hex();
        let household = crate::account::root_of(&data, &me);
        assert_eq!(crate::moves::settle_landed(&data, &household, &me, &to).expect("lands"), Value::Bool(true), "the old key is this vault's");
        let reg = crate::register::read().unwrap().unwrap();
        let row = reg.rows.iter().find(|r| r.address(Role::Judge).is_some_and(|a| a.hex() == me)).expect("the old row");
        assert_eq!(row.current(Role::Judge).map(|a| a.hex()), Some(to.clone()), "the office moved to the held key");
        assert_eq!(crate::moves::successor(&data, &me).as_deref(), Some(to.as_str()));
        assert_eq!(crate::moves::successor(&data, &to), None, "the new key is in office");
        assert_eq!(crate::moves::settle_landed(&data, &household, "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c", &to).expect("lands"), Value::Null, "a key this vault never held");
    }

    fn paper_entries(tag: &str, n: u8, to: Option<&str>) -> (String, Vec<Vec<u8>>) {
        use galeed_cli::names as n_;
        let key = galeed::cryptox::Privkey::from_bytes(&[n; 32]).expect("a key");
        let root = galeed::hexform::encode(&key.address());
        let dir = std::env::temp_dir().join(format!("gd-paper-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a ledger folder");
        let mint = |entry_type: &str, body: Value| {
            let k = galeed::cryptox::Privkey::from_bytes(&[n; 32]).expect("a key");
            let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: k, root: root.clone(), dir: dir.clone(), entry_type, body });
            assert_eq!(minted.get(n_::K_OK), Some(&Value::Bool(true)), "{minted:?}");
        };
        mint(galeed::body::GENESIS, Value::Obj(vec![(n_::B_STATEMENT_MD.to_string(), Value::Str("open".into()))]));
        if let Some(to) = to {
            mint(galeed::body::SUCCESSION, Value::Obj(vec![(n_::B_EFFECTIVE.to_string(), Value::Int(3)), (n_::B_KIND.to_string(), Value::Str(n_::SUCCESSION_REASONS[1].into())), (n_::B_STATEMENT_MD.to_string(), Value::Str("handed".into())), (n_::B_TO.to_string(), Value::Str(to.to_string()))]));
        }
        let items = galeed_store::local::pile(&dir).expect("the ledger reads").items;
        let _ = std::fs::remove_dir_all(&dir);
        (root, items)
    }

    #[test]
    fn a_paper_of_no_key_here_is_refused_by_name_and_lays_nothing() {
        let (_turn, data, _me) = bench::vault(&[7u8; 16], "judge");
        let (theirs, items) = paper_entries("theirs", 0x71, None);
        let rows = rows_of_register().unwrap().len();
        let got = crate::archive::landing(&data, "", &theirs, &items).expect_err("not ours");
        assert!(got.name().starts_with(crate::archive::R_PAPER_NOT_OURS), "{}", got.name());
        assert_eq!(rows_of_register().unwrap().len(), rows, "no row for it");
        assert!(!matches!(galeed_store::local::seat_dir(&data, &theirs), Some(Some(_))), "no home for it");
    }

    #[test]
    fn a_paper_of_no_key_here_named_by_its_own_account_is_refused_not_ours() {
        let (_turn, data, _me) = bench::vault(&[7u8; 16], "judge");
        let (theirs, items) = paper_entries("theirs-named", 0x75, None);
        let rows = rows_of_register().unwrap().len();
        let got = crate::archive::landing(&data, &theirs, &theirs, &items).expect_err("not ours");
        assert!(got.name().starts_with(crate::archive::R_PAPER_NOT_OURS), "{}", got.name());
        assert_eq!(rows_of_register().unwrap().len(), rows, "no row for it");
    }

    #[test]
    fn a_paper_named_by_its_own_account_is_housed_as_when_the_successor_is_named() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let (household, items) = paper_entries("ours-named", 0x76, Some(&me));
        assert_eq!(crate::archive::landing(&data, &household, &household, &items).expect("lands"), household);
        assert!(matches!(galeed_store::local::seat_dir(&data, &household), Some(Some(_))), "the household has its home");
    }

    #[test]
    fn a_home_not_given_whole_leaves_nothing_and_answers_alike_again() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let household = "0x00000000000000000000000000000000000000ab";
        let reg = rows_of_register().unwrap();
        let key_home = reg.iter().find(|r| r.address(Role::Judge).is_some_and(|a| a.hex() == me)).and_then(|r| home_of(r, Role::Judge)).expect("the key's home");
        crate::home::lay(&key_home).expect("laid");
        std::fs::write(key_home.join(Slot::Settings.as_str()).join(crate::settings::FILE), b"not a sealed file").expect("a settings file that does not read");
        let records = seat_records().expect("the seat records");
        let before: Vec<Option<Vec<u8>>> = records.0.iter().map(|(_, b)| b.clone()).collect();
        let first = crate::moves::house(household, &me).expect_err("the copy fails");
        assert!(first.starts_with(crate::moves::R_HOUSE_UNCOPIED), "{first}");
        assert_eq!(rows_of_register().unwrap(), reg, "the register as it was");
        assert!(!matches!(galeed_store::local::seat_dir(&data, household), Some(Some(_))), "no home for the household");
        assert!(!crate::home::identity_home(household, Role::Judge).expect("its place").exists(), "nothing laid");
        let after: Vec<Option<Vec<u8>>> = seat_records().expect("again").0.iter().map(|(_, b)| b.clone()).collect();
        assert_eq!(after, before, "the seat table and the opening record as they were");
        assert_eq!(crate::moves::house(household, &me).expect_err("again"), first, "the same answer again");
    }

    #[test]
    fn a_paper_naming_a_key_here_is_housed_then_landed_and_another_account_named_is_refused() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let (household, items) = paper_entries("ours", 0x72, Some(&me));
        let other = crate::archive::landing(&data, "0x00000000000000000000000000000000000000ab", &household, &items).expect_err("another account named");
        assert!(other.name().starts_with(crate::archive::R_PAPER_OTHER), "{}", other.name());
        assert!(!matches!(galeed_store::local::seat_dir(&data, &household), Some(Some(_))), "no home before");
        assert_eq!(crate::archive::landing(&data, "", &household, &items).expect("lands"), household);
        assert!(matches!(galeed_store::local::seat_dir(&data, &household), Some(Some(_))), "the household has its home");
        assert!(rows_of_register().unwrap().iter().any(|r| r.id.eq_ignore_ascii_case(&household)), "a row named by the household");
        let file = data.join("handoff-ours.glhand");
        galeed_cli::handoff::write_file(&file, &items, &galeed_seal::handover::Note { id: galeed_seal::handover::HandId([3; 16]), after: None }).ok().expect("a handoff file");
        let got = crate::archive::take_over(&data, "", crate::lock::Mode::Writer, &crate::lock::this_machine().expect("this machine's mark"), &file).expect("taken over");
        assert_eq!(got.entries, items.len(), "every entry landed");
        assert!(crate::pen::here(&data, &household).is_ok(), "this machine holds the pen");
    }

    #[test]
    fn an_old_keys_own_care_is_signed_by_that_key_after_the_office_moved() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let k = crate::key::Secret::take([0x63; 32]).expect("a key");
        let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Judge, true, "next")).expect("comes in").address(Role::Judge).expect("judge seat").hex();
        let household = crate::account::root_of(&data, &me);
        crate::moves::settle_landed(&data, &household, &me, &to).expect("lands");
        let old = crate::account::Signer::of(&data, &me);
        let own = crate::publish::key_for(&data, &old, crate::publish::Effect::KeyOwn).expect("the old key's own slot");
        assert_eq!(galeed::hexform::encode(&own.address()), me, "signed by the old key itself");
        match crate::publish::key_for(&data, &old, crate::publish::Effect::Write) {
            Err(r) => assert_eq!(r.name(), crate::lang::with_detail(galeed_cli::names::R_KEY_RETIRED, &me), "refused naming the old key"),
            Ok(k) => panic!("the old key's write signed, by {}", galeed::hexform::encode(&k.address())),
        }
        let new = crate::account::Signer::of(&data, &to);
        let seat = crate::publish::key_for(&data, &new, crate::publish::Effect::Write).expect("the seat signs");
        assert_eq!(galeed::hexform::encode(&seat.address()), to, "a write for the seat signs with its key in office");
    }

    fn as_key(data: &std::path::Path, key: &str, seat: &str) -> Result<galeed_cli::keysource::Held, Value> {
        const SPEC: galeed_cli::cmd::Spec = galeed_cli::cmd::Spec { single: &[n::O_VAULT, n::O_AS], multi: &[], dirs: &[], switches: &[] };
        let args: Vec<std::ffi::OsString> = [format!("--{}", n::O_VAULT), data.display().to_string(), format!("--{}", n::O_AS), key.to_string()].into_iter().map(Into::into).collect();
        let o = galeed_cli::cmd::Opts::parse(&args, &SPEC).expect("the flags");
        galeed_cli::keysource::open(&o, seat).expect("the key route")
    }

    #[test]
    fn a_move_to_a_key_held_here_retires_the_key_listed_and_the_new_key_signs() {
        for (entropy, seat, role, scalar) in [([7u8; 16], "judge", Role::Judge, 0x64u8), ([8u8; 16], "guild", Role::Guild, 0x65), ([9u8; 16], "verifier", Role::Verifier, 0x66)] {
            let (_turn, data, me) = bench::vault(&entropy, seat);
            let port = galeed_cli::vault_own::port();
            let to = port.add_existing(&[scalar; 32], seat, "next", 2).expect("the new key comes in");
            let id = port.mark_retired(&me, &to).expect("lands");
            assert!(id.retired, "{seat}: the old key's line says retired");
            assert_eq!(id.office, to, "{seat}: its key in office named, held here");
            assert_eq!(id.current, to, "{seat}: the office moved to the new key");
            assert!(!id.current_retired, "{seat}: the key that signs did not retire");
            let ids = port.identities().expect("the table");
            let fresh = ids.iter().find(|i| i.address == to).expect("the new key's line");
            assert!(!fresh.retired && !fresh.current_retired, "{seat}: the new key's line is not retired");
            assert!(ids.iter().all(|i| !i.retired_of(&to)), "{seat}: no line says the new key retired");
            assert!(ids.iter().any(|i| i.retired_of(&me)), "{seat}: the old key is retired");
            let new = crate::account::Signer::of(&data, &to);
            let signed = crate::publish::key_for(&data, &new, crate::publish::Effect::Write).expect("the new key signs");
            assert_eq!(galeed::hexform::encode(&signed.address()), to, "{seat}");
            let old = crate::account::Signer::of(&data, &me);
            match crate::publish::key_for(&data, &old, crate::publish::Effect::Write) {
                Err(r) => assert_eq!(r.name(), crate::lang::with_detail(galeed_cli::names::R_KEY_RETIRED, &me), "{seat}"),
                Ok(_) => panic!("{seat}: the old key's write signed"),
            }
            let own = crate::publish::key_for(&data, &old, crate::publish::Effect::KeyOwn).expect("the old key's own care");
            assert_eq!(galeed::hexform::encode(&own.address()), me, "{seat}: by its own slot");
            let held = as_key(&data, &me, seat).expect("the old key opens");
            let refused = held.deny_retired().expect("refused as retired");
            assert_eq!(refused.get(n::K_REASON).and_then(Value::as_str), Some("E_KEY_RETIRED"), "{seat}: {refused:?}");
            assert_eq!(refused.get(n::K_ADDRESS).and_then(Value::as_str), Some(me.as_str()), "{seat}: names the old key");
            let held = as_key(&data, &to, seat).expect("the new key opens");
            assert!(held.deny_retired().is_none(), "{seat}: the new key is not retired");
            assert_eq!(galeed::hexform::encode(&held.key.address()), to, "{seat}: signs with the new key");
            let mut shell = crate::state::Shell::new(data.clone());
            shell.seat = role.as_str();
            shell.refresh();
            assert_eq!(shell.key(), Some(to.as_str()), "{seat}: the seat signs with the new key");
            assert_ne!(shell.grey(), Some(crate::state::GREY_RETIRED), "{seat}: not grey as retired");
            let table = shell.vault.as_ref().expect("the table");
            assert!(!table.retired(&to) && table.retired(&me), "{seat}: the write gate asks the key that signs");
            assert!(table.signs_for(seat), "{seat}: the seat is held");
        }
    }

    #[test]
    fn the_key_in_office_with_no_line_of_its_own_signs_by_the_old_line() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let k = crate::key::Secret::take([0x67; 32]).expect("a key");
        let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Judge, true, "next")).expect("comes in").address(Role::Judge).expect("judge seat").hex();
        let household = crate::account::root_of(&data, &me);
        crate::moves::settle_landed(&data, &household, &me, &to).expect("lands");
        let port = galeed_cli::vault_own::port();
        let ids = port.identities().expect("the table");
        assert!(!ids.iter().any(|i| i.address == to), "the new key has no line of its own");
        let line = ids.iter().find(|i| i.current == to).expect("the old line, its key in office the new key");
        assert!(line.retired && !line.retired_of(&to), "the line's key retired, its key in office not");
        let held = as_key(&data, &to, "judge").expect("the new key opens by the old line");
        assert!(held.deny_retired().is_none(), "not refused by the old key's mark");
        assert_eq!(galeed::hexform::encode(&held.key.address()), to, "signs with the new key");
        assert!(crate::publish::key_for(&data, &crate::account::Signer::of(&data, &to), crate::publish::Effect::Write).is_ok(), "the press gate lets it sign");
        let table = crate::state::KeyTable::read().expect("the table");
        assert!(!table.retired(&to), "the window's write gate lets the key in office write");
        assert!(table.signs_for("judge"), "the seat is held by its key in office");
    }

    #[test]
    fn the_households_line_on_the_new_desk_says_the_root_retired_and_the_key_held_here_signs() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let household = "0x00000000000000000000000000000000000000aa";
        crate::moves::keep_moved(&data, household, household, &me).expect("the move kept, the household housed");
        let port = galeed_cli::vault_own::port();
        let ids = port.identities().expect("the table");
        let line = ids.iter().find(|i| i.address == household).expect("the household's line");
        assert!(line.retired && line.office == me && line.current == me && !line.current_retired, "{line:?}");
        let own = ids.iter().find(|i| i.address == me).expect("the key's own line");
        assert!(!own.retired, "{own:?}");
        let refused = as_key(&data, household, "judge").expect("the root opens").deny_retired().expect("refused as retired");
        assert_eq!(refused.get(n::K_ADDRESS).and_then(Value::as_str), Some(household), "names the root");
        let held = as_key(&data, &me, "judge").expect("the key held here opens");
        assert!(held.deny_retired().is_none(), "signs");
        assert!(crate::publish::key_for(&data, &crate::account::Signer::of(&data, &me), crate::publish::Effect::Write).is_ok(), "the press gate lets it sign");
        let mut shell = crate::state::Shell::new(data.clone());
        shell.seat = Role::Judge.as_str();
        shell.refresh();
        assert_ne!(shell.grey(), Some(crate::state::GREY_RETIRED), "not grey as retired");
        let table = shell.vault.as_ref().expect("the table");
        assert!(!table.retired(&me) && table.retired(household), "the write gate asks the key held here");
        assert!(table.signs_for("judge"), "the seat is held");
    }

    #[test]
    fn a_move_to_a_key_held_for_another_seat_keeps_the_office() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let k = crate::key::Secret::take([0x62; 32]).expect("a key");
        let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Verifier, true, "other seat")).expect("comes in").address(Role::Verifier).expect("verifier seat").hex();
        let household = crate::account::root_of(&data, &me);
        crate::moves::settle_landed(&data, &household, &me, &to).expect("lands");
        let reg = crate::register::read().unwrap().unwrap();
        let row = reg.rows.iter().find(|r| r.address(Role::Judge).is_some_and(|a| a.hex() == me)).expect("the old row");
        assert_eq!(row.current(Role::Judge).map(|a| a.hex()), Some(me.clone()), "the office stays");
        assert_eq!(crate::moves::successor(&data, &me).as_deref(), Some(to.as_str()), "the record keeps the move");
    }

    #[test]
    fn the_new_keys_seat_gives_the_household_a_home() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let household = "0x00000000000000000000000000000000000000aa";
        let before = rows_of_register().unwrap().into_iter().find(|r| r.address(Role::Judge).is_some_and(|a| a.hex() == me)).expect("the row");
        let kept = vec![me.clone(), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d".to_string()];
        galeed_store::identity::keep_record(&data, &me, &kept).expect("a file in the key's home");
        assert!(crate::moves::house(household, &me).expect("housed"), "housed");
        let rows = rows_of_register().unwrap();
        let row = rows.iter().find(|r| r.id == household).expect("a row named by the household");
        assert_eq!(row.current(Role::Judge).map(|a| a.hex()), Some(me.clone()), "the new key in office");
        assert!(rows.iter().any(|r| r.id == before.id), "the key's own row stays");
        let home = row.home(Role::Judge).expect("its home");
        assert_eq!(galeed_store::local::seat_dir(&data, household), Some(Some(home.clone())), "found by the household's address");
        assert!(home.join(Slot::Desk.as_str()).join(galeed_store::places::RECORD).is_file(), "what the key's home held is copied");
        let port = galeed_cli::vault_own::port();
        assert!(port.key(household).is_ok() && port.key(&me).is_ok(), "the key door opens it either way");
        assert!(port.identities().unwrap().iter().any(|i| i.address == household && i.current == me), "taken, under the household");
        assert!(!crate::moves::house(household, &me).expect("again"), "a second time makes nothing");
    }

    #[test]
    fn a_key_with_a_ledger_of_its_own_takes_up_no_other_record() {
        let (_turn, data, me) = bench::vault(&[7u8; 16], "judge");
        let holder = "0x00000000000000000000000000000000000000aa";
        assert_eq!(crate::moves::one_record(&data, &me, holder), Ok(()), "nothing of its own yet");
        let dir = galeed_store::places::ledger_dir(&data, &me).expect("its ledger's place");
        std::fs::create_dir_all(&dir).expect("the ledger");
        std::fs::write(dir.join("0.json"), b"{}").expect("a file there: a ledger that does not read counts as opened");
        assert_eq!(crate::moves::one_record(&data, &me, holder), Err(galeed_cli::names::R_TO_OPENED_HERE.to_string()), "a ledger of its own");
    }

    #[test]
    fn a_guild_seat_is_opened_by_its_opening_record_only() {
        let (_turn, _data, me) = bench::vault(&[8u8; 16], "judge");
        let g = guild_key(11, true);
        assert!(!opened_unsigned(&g).expect("the record reads"), "在登记里不等于已开设");
        open_unsigned(&g).expect("opens");
        assert!(opened_unsigned(&g).expect("the record reads"), "开设即记下这一把");
        let other = guild_key(12, true);
        assert!(!opened_unsigned(&other).expect("the record reads"), "另一身份各算各的");
        let home = rows_of_register().unwrap().iter().find_map(|r| home_of(r, Role::Guild).filter(|_| r.address(Role::Guild).is_some_and(|a| a.hex() == g))).expect("its home");
        assert!(home.join(Slot::Ledger.as_str()).is_dir(), "只铺这一席的家");
        open_unsigned(&g).expect("again");
        assert_eq!(opened_rows().unwrap().len(), 1, "再开设仍是同一条记录");
        assert_eq!(open_unsigned(&me).expect_err("判官以创世开设").which(), Some(Known::SeatDomain));
        write_machine(&opened_path().unwrap(), br#"{"opened":[{"seat":"guild"}]}"#).expect("写坏形的记录");
        assert_eq!(opened_unsigned(&g).expect_err("形不对").which(), Some(Known::SettingsShape));
        open_unsigned(&g).expect("形坏可重写");
        assert!(opened_unsigned(&g).expect("重写后读得出"), "重写后这一把已开设");
        assert_eq!(open_unsigned("0x00000000000000000000000000000000000000aa").expect_err("登记里没有").which(), Some(Known::NoIdentity));
    }

    #[test]
    fn the_command_line_never_deletes_an_identity_never_backed_up() {
        let (_turn, _data, _me) = bench::vault(&[7u8; 16], "judge");
        let port = galeed_cli::vault_own::port();
        let bare = guild_key(9, false);
        let refused = port.remove(&bare).expect_err("未备份也未移交即拒");
        assert_eq!(refused.get(n::K_TOKEN).and_then(Value::as_str), Some(Known::DeleteUnbacked.as_str()), "{refused:?}");
        assert!(port.identities().expect("the table reads").iter().any(|i| i.address == bare), "钥仍在库");
        let backed = guild_key(10, true);
        let (gone, left) = port.remove(&backed).expect("已备份即删");
        assert_eq!((gone.address.as_str(), left), (backed.as_str(), true));
        assert!(!port.identities().expect("the table reads").iter().any(|i| i.address == backed), "离库");
    }

    #[test]
    fn a_key_file_exported_on_the_command_line_counts_as_backed_up() {
        let (_turn, data, _me) = bench::vault(&[7u8; 16], "judge");
        let port = galeed_cli::vault_own::port();
        let bare = guild_key(13, false);
        let short = port.export_key(&bare, b"short").expect_err("under the floor");
        assert_eq!(short.get(n::K_TOKEN).and_then(Value::as_str), Some(Known::PasswordShort.as_str()), "{short:?}");
        assert!(port.export_key(&bare, b"a keystore passphrase").is_ok(), "eight or more: sealed");
        let unbacked = port.remove(&bare).expect_err("not yet recorded: refused");
        assert_eq!(unbacked.get(n::K_TOKEN).and_then(Value::as_str), Some(Known::DeleteUnbacked.as_str()), "{unbacked:?}");
        port.key_backed_up(&bare, &data.join("guild-key.json")).expect("recorded");
        let (gone, _) = port.remove(&bare).expect("backed up by the command line's export: deleted");
        assert_eq!(gone.address, bare);
    }

    #[test]
    fn a_seat_that_leaves_alone_is_said_to_keep_its_key() {
        let (_turn, _data, _judge) = bench::vault(&[7u8; 16], "judge");
        let port = galeed_cli::vault_own::port();
        let guild = port.add_words(&[7u8; 16], "guild", "", 2).expect("同一套词的行会席");
        let (_, left) = port.remove(&guild).expect("这一席退出");
        assert!(!left, "钥未离库");
        let (row, _) = row_of(&guild).expect("the register reads").expect("同词身份仍在登记册");
        let a = row.address(Role::Guild).expect("the guild seat");
        assert!(crate::key::load(Some(&crate::places::key_slot(&a))).expect("the slot reads").is_some(), "那把钥仍在库里取得到");
    }

    fn credential_at(data: &Path) -> PathBuf {
        galeed_seal::credential::path(data, crate::places::key_account())
    }

    fn credential_with_a_row(data: &Path) -> crate::secret::Secret {
        crate::keybox::issue_credential(galeed_seal::credential::Term { issued: 100, expires: None }).expect("the credential is issued");
        let (pass, _row) = crate::keybox::add_pass("t", 100).expect("a program key row");
        assert!(credential_at(data).is_file(), "the credential is on disk");
        pass
    }

    #[test]
    fn emptying_the_keybox_drops_the_credential_with_it() {
        let (_turn, data) = bench::empty();
        crate::keybox::set_pin(bench::PIN).expect("an empty keybox under a passcode");
        let _ = credential_with_a_row(&data);
        crate::keybox::reset_empty().expect("the keybox empties");
        assert!(!credential_at(&data).exists(), "no credential stays behind an emptied keybox");
    }

    #[test]
    fn a_program_key_no_row_opens_is_refused_by_name_and_the_credential_stays() {
        let (_turn, data, _me) = bench::vault(&[8u8; 16], "judge");
        let pass = credential_with_a_row(&data);
        let before = std::fs::read(credential_at(&data)).expect("the credential reads");
        let other = format!("{}{}", galeed_seal::credential::PASS_PREFIX, "0".repeat(64));
        assert_ne!(other, pass.expose());
        crate::keybox::lock();
        let got = crate::keybox::open_with_credential(150, Some(&other)).err().map(|t| t.code);
        assert_eq!(got, Some(galeed_seal::Code::CredentialPassUnknown), "a key no row opens is refused by its own name");
        assert_eq!(std::fs::read(credential_at(&data)).ok(), Some(before), "the credential stays, byte for byte");
        assert!(crate::keybox::open_with_credential(150, Some(pass.expose())).is_ok(), "the row's own key still opens it");
    }

    fn beside(machine: &Path, tag: &str) -> PathBuf {
        let name = machine.file_name().and_then(|n| n.to_str()).unwrap_or("m");
        let at = machine.with_file_name(format!("{name}-{tag}"));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a folder beside the data directory");
        at
    }

    fn seat_home_to(seat: Role, to: &Path) {
        let (row, _) = crate::register::now_row_listed().expect("the register").expect("a seat");
        crate::register::change_listed(|reg| Ok(crate::identity::seat_home_set(reg, &row.id, seat, &to.display().to_string()))).expect("the register follows");
    }

    fn reals_in(f: impl FnOnce()) -> (usize, usize) {
        REALS.with(|n| n.set(0));
        ON_RECORD.with(|n| n.set(0));
        f();
        (REALS.with(std::cell::Cell::get), ON_RECORD.with(std::cell::Cell::get))
    }

    fn in_room(home: &Path, name: &str) -> PathBuf {
        home.join(Slot::Desk.as_str()).join(name)
    }

    #[test]
    fn reading_more_files_of_a_home_beside_the_data_directory_resolves_no_more_paths() {
        let (_turn, machine, _me) = bench::vault(&[31u8; 16], "judge");
        let side = beside(&machine, "homes");
        let home = side.join("judge");
        std::fs::create_dir_all(&home).expect("the home's folder");
        seat_home_to(Role::Judge, &home);
        const N: usize = 200;
        let file = |i: usize| in_room(&home, &format!("read-{i}"));
        for i in 0..N {
            galeed_store::local::write(&file(i), format!("{i}").as_bytes()).expect("written sealed");
        }
        assert_ne!(std::fs::read(file(0)).expect("on disk"), b"0".to_vec(), "the files lie sealed");
        let one = reals_in(|| {
            galeed_store::local::read(&file(0)).expect("reads");
        });
        let all = reals_in(|| {
            for i in 0..N {
                assert_eq!(galeed_store::local::read(&file(i)).expect("reads"), format!("{i}").into_bytes());
            }
        });
        let _ = std::fs::remove_dir_all(&side);
        assert_eq!(all, one, "{N} files: (paths resolved, homes on record gathered) {all:?}; one file {one:?}");
    }

    #[test]
    fn a_home_moved_beside_the_data_directory_is_sealed_where_it_lies_now() {
        let (_turn, machine, _me) = bench::vault(&[32u8; 16], "judge");
        let side = beside(&machine, "moved");
        let (was, now) = (side.join("a"), side.join("bb"));
        std::fs::create_dir_all(&was).expect("the first folder");
        seat_home_to(Role::Judge, &was);
        galeed_store::local::write(&in_room(&was, "x"), b"kept").expect("written sealed");
        assert_eq!(galeed_store::local::root_of(&in_room(&now, "x")), None, "nothing at the second place yet");
        std::fs::rename(&was, &now).expect("moved");
        seat_home_to(Role::Judge, &now);
        assert_eq!(galeed_store::local::root_of(&in_room(&now, "x")), Some(machine.clone()), "sealed where it lies now");
        assert_eq!(galeed_store::local::read(&in_room(&now, "x")).expect("reads where it lies now"), b"kept".to_vec());
        assert_eq!(galeed_store::local::root_of(&in_room(&was, "x")), None, "the place it left counts no more");
        let _ = std::fs::remove_dir_all(&side);
    }

    #[test]
    fn a_home_the_register_names_anew_is_sealed_there_from_the_next_read() {
        let (_turn, machine, _me) = bench::vault(&[33u8; 16], "judge");
        let side = beside(&machine, "renamed");
        let (first, second) = (side.join("a"), side.join("bb"));
        std::fs::create_dir_all(&first).expect("the first folder");
        std::fs::create_dir_all(&second).expect("the second folder");
        seat_home_to(Role::Judge, &first);
        assert_eq!(galeed_store::local::root_of(&in_room(&first, "x")), Some(machine.clone()));
        assert_eq!(galeed_store::local::root_of(&in_room(&second, "x")), None);
        seat_home_to(Role::Judge, &second);
        assert_eq!(galeed_store::local::root_of(&in_room(&second, "x")), Some(machine.clone()), "the home the register names now");
        assert_eq!(galeed_store::local::root_of(&in_room(&first, "x")), None, "the home it named before counts no more");
        let _ = std::fs::remove_dir_all(&side);
    }

    #[test]
    fn a_home_this_machine_records_counts_from_the_next_read_and_stops_once_dropped() {
        let (_turn, machine, _me) = bench::vault(&[38u8; 16], "judge");
        let side = beside(&machine, "record");
        let kept = side.join("kept");
        std::fs::create_dir_all(&kept).expect("the folder");
        assert_eq!(galeed_store::local::root_of(&in_room(&kept, "x")), None, "not on record yet");
        crate::machine::remember_home(&kept).expect("recorded");
        assert_eq!(galeed_store::local::root_of(&in_room(&kept, "x")), Some(machine.clone()), "on record now");
        crate::machine::update(|m| m.homes.retain(|h| Path::new(h) != kept)).expect("dropped");
        assert_eq!(galeed_store::local::root_of(&in_room(&kept, "x")), None, "off the record again");
        let _ = std::fs::remove_dir_all(&side);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_data_directory_counts_as_it_while_it_points_there() {
        let (_turn, machine, _me) = bench::vault(&[34u8; 16], "judge");
        let side = beside(&machine, "link");
        let (link, elsewhere) = (side.join("data"), side.join("elsewhere"));
        for d in [&machine, &elsewhere] {
            std::fs::create_dir_all(d.join(Slot::Desk.as_str())).expect("a room");
            std::fs::write(in_room(d, "x"), b"x").expect("a file");
        }
        std::os::unix::fs::symlink(&machine, &link).expect("a link to the data directory");
        assert_eq!(galeed_store::local::root_of(&in_room(&link, "x")), Some(machine.clone()), "through the link");
        let real_machine = std::fs::canonicalize(&machine).expect("its real path");
        assert_eq!(galeed_store::local::root_of(&in_room(&real_machine, "x")), Some(machine.clone()), "by its real path");
        std::fs::remove_file(&link).expect("the link taken away");
        std::os::unix::fs::symlink(&elsewhere, &link).expect("the link pointed elsewhere");
        assert_eq!(galeed_store::local::root_of(&in_room(&link, "x")), None, "the link points elsewhere now");
        let _ = std::fs::remove_file(in_room(&machine, "x"));
        let _ = std::fs::remove_dir_all(&side);
    }

    #[test]
    fn a_home_label_is_read_anew_when_another_home_takes_its_folder() {
        let (_turn, machine, _me) = bench::vault(&[35u8; 16], "judge");
        let side = beside(&machine, "label");
        let (here, other, aside) = (side.join("h"), side.join("o"), side.join("h-aside"));
        for d in [&here, &other] {
            std::fs::create_dir_all(d.join(galeed_store::places::LEDGER)).expect("a home's folder");
        }
        let (first, second) = (local::ensure_label(&here).expect("labelled").number, local::ensure_label(&other).expect("labelled").number);
        assert_ne!(first, second);
        let owner = |h: &Path| local::expect_entry(&h.join(galeed_store::places::LEDGER)).expect("its owner").owner;
        assert_eq!(owner(&here), Some(Owner::Home(first)));
        std::fs::rename(&here, &aside).expect("set aside");
        std::fs::rename(&other, &here).expect("the other in its folder");
        assert_eq!(owner(&here), Some(Owner::Home(second)), "the label of the home that lies there now");
        let _ = std::fs::remove_dir_all(&side);
    }

    fn void_ticket() -> std::sync::Arc<std::sync::atomic::AtomicU64> {
        let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        galeed_store::ticket::hold(Some((0, now.clone())));
        now.store(1, std::sync::atomic::Ordering::SeqCst);
        assert!(galeed_store::ticket::is_void(), "the source changed under this read");
        now
    }

    fn carried_in_a_read(tx: [u8; 32], body: &[u8]) {
        let _read = galeed_chain::action::open(Some(crate::sendx::record::settled_keeper()));
        galeed_chain::settled::keep_carried(&[((31337, tx), Some(body.to_vec()))]);
    }

    fn said_of_notes() -> Vec<String> {
        galeed_chain::settled::unkept().into_iter().filter(|w| w.starts_with(galeed_chain::settled::NOTES)).collect()
    }

    #[test]
    fn a_read_that_lands_after_a_seat_switch_keeps_what_it_read_and_says_nothing() {
        let (_turn, machine, _me) = bench::vault(&[36u8; 16], "judge");
        let _ = said_of_notes();
        let _now = void_ticket();
        carried_in_a_read([0x51; 32], b"carried");
        let (row, _) = crate::register::now_row_listed().expect("the register").expect("a seat");
        let home = row.home(Role::Judge).expect("the seat's home");
        let refused = galeed_store::local::write(&in_room(&home, "after-switch"), b"x");
        galeed_store::ticket::hold(None);
        assert_eq!(said_of_notes(), Vec::<String>::new(), "nothing said for a read the switch overtook");
        let refused = refused.expect_err("a write into a home is still refused once the source changed").to_string();
        assert!(refused.contains(Known::HomeUnreachable.as_str()), "{refused}");
        assert!(machine.join(crate::sendx::record::DIR).join(crate::sendx::record::logs_file(galeed_chain::settled::NOTES)).is_file(), "kept in this machine's shared record");
        let _read = galeed_chain::action::open(Some(crate::sendx::record::settled_keeper()));
        assert_eq!(galeed_chain::settled::carried_kept(31337, &[0x51; 32]), Some(Some(b"carried".to_vec())), "the next read goes on from what was kept");
    }

    #[test]
    fn a_shared_record_that_cannot_be_written_is_still_said_after_a_seat_switch() {
        let (_turn, machine, _me) = bench::vault(&[37u8; 16], "judge");
        let _ = said_of_notes();
        let dir = machine.join(crate::sendx::record::DIR);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::write(&dir, b"not a folder").expect("a file where the folder goes");
        let _now = void_ticket();
        carried_in_a_read([0x52; 32], b"carried");
        galeed_store::ticket::hold(None);
        let said = said_of_notes();
        std::fs::remove_file(&dir).expect("the file taken away");
        assert_eq!(said.len(), 1, "a write that fails is said by name: {said:?}");
    }
}

fn took_over_at(data: &Path, account: &str) -> Result<(), Value> {
    let said = |r: crate::actions::Refusal| galeed_cli::cmd::refused_by(Reason::DeskRule, &r.name(), vec![(n::K_ADDRESS, galeed_cli::cmd::s(account))]);
    let machine = crate::pen::this_machine(data).map_err(said)?;
    crate::pen::receive(crate::lock::Mode::Writer, data, account, &machine).map_err(said)?;
    let _ = crate::pen::standing_after(data, account);
    Ok(())
}


fn may_hand_at(data: &Path, account: &str) -> Option<Value> {
    crate::pen::is_pending(data, account).then(|| galeed_cli::cmd::refused_by(Reason::DeskRule, crate::pen::R_PENDING, vec![(n::K_ADDRESS, galeed_cli::cmd::s(account)), (n::K_DETAIL, galeed_cli::cmd::s(n::A_ACCOUNT_RECEIVE))]))
}

