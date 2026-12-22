use crate::codes::{Key, Reason};
use crate::out::{self, s, Answer, Said};
use std::path::{Path, PathBuf};
use galeed_seal::envelope::{self as env, Doc, Expect, Ident, Owner};
use galeed_seal::keybox::{self, LocalKey, Vault};
use galeed_seal::names::NameKey;
use galeed_seal::{Code, Trouble};

pub fn ledger_given(given: &str) -> String {
    let Ok(at) = std::path::absolute(Path::new(given)) else { return given.to_string() };
    if env::label_path(&at).is_file() && !env::label_path(galeed_os::parent_dir(&at)).is_file() {
        return at.join(env::LEDGER_DIR).display().to_string();
    }
    given.to_string()
}

pub fn is_home(ledger: &str) -> bool {
    env::label_path(&home_of(ledger)).is_file()
}

pub struct Opened {
    home: PathBuf,
    machine: PathBuf,
    account: String,
    ledger: galeed_seal::ledger::Ledger,
    local: LocalKey,
    names: NameKey,
    number: String,
    pub key: [u8; 32],
    pub author: String,
    pub items: Vec<Vec<u8>>,
    lock: Option<galeed_os::LockFile>,
}

pub const TAKE_BACK_WAIT: std::time::Duration = std::time::Duration::from_secs(60);
pub const TAKE_BACK_STEP: std::time::Duration = std::time::Duration::from_millis(100);

const UNFOUND: &str = "\u{0}machine unfound\u{0}";

fn unfound(e: &galeed_os::machine::Unread) -> String {
    let (token, detail) = unread_word(e);
    format!("{UNFOUND}{token}\u{0}{detail}")
}

pub fn refused(t: &Trouble) -> Answer {
    if let (Code::CredentialMissing, Some(rest)) = (t.code, t.tail.strip_prefix(UNFOUND)) {
        let (token, detail) = rest.split_once('\u{0}').unwrap_or((rest, ""));
        let token = ["NO_HOME", "NOT_ABSOLUTE", "POINTER_SHAPE", "POINTER_UNREAD"].into_iter().find(|w| *w == token).unwrap_or("NO_HOME");
        return no_machine((token, detail.to_string()));
    }
    if let Some(a) = crate::named::credential(t) {
        return a;
    }
    if let Some(said) = passcode_said(t.code) {
        if let Some((reason, _)) = crate::codes_own::desk_reason(&word(t.code)) {
            return out::denied(reason, vec![(Key::Detail, s(&t.tail))]).telling(said.text().to_string());
        }
    }
    let members = vec![(Key::Token, s(&word(t.code))), (Key::Detail, s(&t.tail))];
    match t.code {
        Code::HomeHeld => out::denied(Reason::HomeHeld, members).telling(Said::HomeHeld.text().to_string()),
        Code::HomeOtherMachine => out::denied(Reason::HomeOtherMachine, members).telling(Said::HomeOtherMachine.text().to_string()),
        Code::HandedOff => handed_off(&t.tail),
        _ => out::denied(Reason::Unreadable, members),
    }
}

pub fn handed_off(handoff: &str) -> Answer {
    crate::named::of(galeed_glue::door::Own::HandedOff, "", handoff, false, "")
}

pub fn word(c: Code) -> String {
    let mut out = String::new();
    for (i, ch) in format!("{c:?}").chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_uppercase());
    }
    out
}

fn passcode_said(c: Code) -> Option<Said> {
    match c {
        Code::PinWrong => Some(Said::PinWrong),
        Code::LockedOut => Some(Said::LockedOut),
        Code::KeyboxMissing => Some(Said::NoVault),
        _ => None,
    }
}

static PASSCODE: std::sync::OnceLock<crate::secretfile::Secret> = std::sync::OnceLock::new();

pub fn hold_passcode(p: crate::secretfile::Secret) {
    let _ = PASSCODE.set(p);
}

pub fn passcode() -> Option<&'static str> {
    PASSCODE.get().map(|p| p.expose())
}

pub fn vault_account(machine: &Path) -> Result<String, Trouble> {
    let listing = std::fs::read_dir(machine).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Trouble::new(Code::KeyboxMissing, machine.display().to_string()),
        _ => Trouble::io(&e, &machine.display().to_string()),
    })?;
    let mut found: Vec<String> = listing.filter_map(Result::ok).filter_map(|e| e.file_name().to_str().and_then(galeed_seal::places::keybox_file_account).map(str::to_string)).collect();
    found.sort();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(Trouble::new(Code::KeyboxMissing, machine.display().to_string())),
        _ => Err(Trouble::new(Code::KeyboxShape, found.join(" "))),
    }
}

fn opened_by_passcode(machine: &Path, pin: &str) -> Result<String, Trouble> {
    let account = vault_account(machine)?;
    let vault = Vault::new(machine.to_path_buf(), galeed_seal::places::keybox_file_for(&account), galeed_seal::places::keybox_lock_file_for(&account));
    keybox::unlock(&vault, pin)?;
    Ok(account)
}

struct Unlocked {
    machine: PathBuf,
    account: String,
    vault: Vault,
    local: LocalKey,
    names: NameKey,
}

fn unlock(now: u64, open: &mut dyn FnMut(u64, Option<&str>)) {
    let pass = std::env::var_os(galeed_seal::credential::PASS_ENV).map(|v| v.into_string().unwrap_or_else(|_| String::from("\u{0}")));
    open(now, pass.as_deref());
    drop(pass);
}

pub fn by_credential<T>(now: u64, open: impl FnOnce(u64, Option<&str>) -> Result<T, Trouble>) -> Result<T, Trouble> {
    let mut open = Some(open);
    let mut got = None;
    unlock(now, &mut |now, pass| {
        if let Some(o) = open.take() {
            got = Some(o(now, pass));
        }
    });
    got.unwrap_or_else(|| Err(Trouble::new(Code::CredentialPassMissing, String::new())))
}

fn unlocked(now: u64, home: &Path) -> Result<Unlocked, Trouble> {
    let machine = crate::desk::machine_of(home).map_err(|e| Trouble::new(Code::CredentialMissing, unfound(&e)))?;
    let account = match passcode() {
        Some(pin) => opened_by_passcode(&machine, pin)?,
        None => {
            let account = galeed_seal::credential::find(&machine)?;
            let mk = by_credential(now, |now, pass| galeed_seal::credential::open(&machine, &account, now, pass))?;
            let mk: [u8; 32] = mk.bytes().try_into().map_err(|_| Trouble::new(Code::CredentialShape, account.clone()))?;
            keybox::hold_master(&mk);
            let vault = Vault::new(machine.clone(), galeed_seal::places::keybox_file_for(&account), galeed_seal::places::keybox_lock_file_for(&account));
            if !keybox::master_is_this(&vault)? {
                galeed_seal::credential::remove(&machine, &account)?;
                return Err(Trouble::new(Code::CredentialShape, format!("{} master", galeed_seal::credential::path(&machine, &account).display())));
            }
            account
        }
    };
    let vault = Vault::new(machine.clone(), galeed_seal::places::keybox_file_for(&account), galeed_seal::places::keybox_lock_file_for(&account));
    let local = keybox::local_key()?;
    let names = keybox::name_key()?;
    galeed_chain::action::keep_in(std::sync::Arc::new(galeed_send::checked::Logs(galeed_send::checked::Sealed(machine.clone()))));
    Ok(Unlocked { machine, account, vault, local, names })
}

pub struct EntryOpener {
    now: u64,
    keys: Option<(LocalKey, NameKey)>,
    pub locked: Option<Trouble>,
}

impl EntryOpener {
    pub fn new(now: u64) -> EntryOpener {
        EntryOpener { now, keys: None, locked: None }
    }

    pub fn open(&mut self, at: &Path, raw: &[u8]) -> Result<Vec<u8>, Trouble> {
        if let Some(t) = &self.locked {
            return Err(t.clone());
        }
        let ledger = at.parent().unwrap_or(at);
        let home = ledger.parent().unwrap_or(ledger);
        let (local, names) = match self.keys.take() {
            Some(k) => k,
            None => match unlocked(self.now, home) {
                Ok(u) => (u.local, u.names),
                Err(t) => {
                    self.locked = Some(t.clone());
                    return Err(t);
                }
            },
        };
        let name = at.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let opened = env::read_label(home, &local).and_then(|label| env::open_with(&local, &Expect { owner: label.map(|l| Owner::Home(l.number)), doc: Doc::Entry, rel: None }, raw, &name, Some(&names)));
        self.keys = Some((local, names));
        opened
    }
}

fn unread_word(e: &galeed_os::machine::Unread) -> (&'static str, String) {
    use galeed_os::machine::Unread;
    match e {
        Unread::NoHome => ("NO_HOME", galeed_os::HOME_VAR.to_string()),
        Unread::NotAbsolute(p) => ("NOT_ABSOLUTE", p.display().to_string()),
        Unread::PointerShape(p) => ("POINTER_SHAPE", p.display().to_string()),
        Unread::Pointer(p, err) => ("POINTER_UNREAD", format!("{}: {err}", p.display())),
    }
}

fn no_machine((token, detail): (&'static str, String)) -> Answer {
    out::denied(Reason::NoMachine, vec![(Key::Token, s(token)), (Key::Detail, s(&detail))]).telling(Said::NoMachine.text().to_string())
}

pub fn machine_dir() -> Result<PathBuf, Answer> {
    galeed_os::machine::here().map(|(m, _)| m).map_err(|e| no_machine(unread_word(&e)))
}

pub fn machine_here() -> Result<PathBuf, Answer> {
    let m = machine_dir()?;
    std::fs::create_dir_all(&m).map_err(|e| refused(&Trouble::io(&e, &m.display().to_string())))?;
    Ok(m)
}

fn home_of(ledger: &str) -> PathBuf {
    galeed_os::parent_dir(Path::new(ledger)).to_path_buf()
}

pub fn open(ledger: &str, now: u64) -> Result<Opened, Trouble> {
    crate::seam();
    let ledger_dir = PathBuf::from(ledger);
    let home = home_of(ledger);
    let Unlocked { machine, account, vault, local, names } = unlocked(now, &home)?;
    let lock = take_lock(&home, &machine)?;
    if let Ok(folder) = galeed_os::data_dir() {
        let _ = galeed_os::machine::settle_pointer(&folder, &machine);
    }
    let label = env::read_label(&home, &local)?.ok_or_else(|| Trouble::new(Code::LocalSeal, env::label_path(&home).display().to_string()))?;
    let author = office_of(&home, &machine, &account, &local, &names, &label)?;
    let key = key_in(&vault, &account, &author)?.ok_or_else(|| Trouble::new(Code::KeyboxSlot, author.clone()))?;
    let ledger = galeed_seal::ledger::Ledger::open(&ledger_dir)?;
    let items = ledger.pile(&keys(&local, &names, &label.number))?.items;
    Ok(Opened { home, machine, account, ledger, local, names, number: label.number, key, author, items, lock: Some(lock) })
}

fn office_of(home: &Path, machine: &Path, account: &str, local: &LocalKey, names: &NameKey, label: &env::Label) -> Result<String, Trouble> {
    let book = register_of(machine, account, local, names)?;
    let (identity, seat) = match (label.whose.clone(), book.current.clone()) {
        (Some(w), _) => w,
        (None, Some((id, seat))) => (id, seat.to_string()),
        (None, None) => return Err(Trouble::new(Code::IdentitiesShape, env::label_path(home).display().to_string())),
    };
    let line = book.lines.iter().find(|l| l.id == identity).ok_or_else(|| Trouble::new(Code::IdentitiesShape, identity.clone()))?;
    let address = line.office(&seat).map(|o| o.current).ok_or_else(|| Trouble::new(Code::IdentitiesShape, format!("{identity} {seat}")))?;
    Ok(galeed::hexform::encode(&address))
}

pub struct Reading {
    home: PathBuf,
    machine: PathBuf,
    account: String,
    local: LocalKey,
    names: NameKey,
    number: String,
    pub items: Vec<Vec<u8>>,
}

pub fn read(ledger: &str, now: u64) -> Result<Reading, Trouble> {
    crate::seam();
    let home = home_of(ledger);
    let Unlocked { machine, account, local, names, .. } = unlocked(now, &home)?;
    this_machines(&home, &machine)?;
    let label = env::read_label(&home, &local)?.ok_or_else(|| Trouble::new(Code::LocalSeal, env::label_path(&home).display().to_string()))?;
    let items = galeed_seal::ledger::Ledger::open(Path::new(ledger))?.pile(&keys(&local, &names, &label.number))?.items;
    Ok(Reading { home, machine, account, local, names, number: label.number, items })
}

pub(crate) fn this_machines(home: &Path, machine: &Path) -> Result<(), Trouble> {
    match galeed_seal::writer::mark_read(home) {
        galeed_seal::writer::Mark::None => Ok(()),
        galeed_seal::writer::Mark::Machine(m) if m == galeed_seal::writer::this_machine(machine)? => Ok(()),
        galeed_seal::writer::Mark::Machine(_) => Err(Trouble::new(Code::HomeOtherMachine, galeed_seal::writer::mark_path(home).display().to_string())),
        galeed_seal::writer::Mark::Unread(u) => Err(Trouble::new(Code::HomeOtherMachine, u.tail)),
    }
}

fn register_of(machine: &Path, account: &str, local: &LocalKey, names: &NameKey) -> Result<galeed_seal::identities::Book, Trouble> {
    let register_name = galeed_seal::places::registry_file_for(account);
    let register_at = machine.join(&register_name);
    let raw = std::fs::read(&register_at).map_err(|e| Trouble::io(&e, &register_at.display().to_string()))?;
    let ex = Expect { owner: Some(Owner::Machine), doc: Doc::Registry, rel: Some(register_name.clone()) };
    let plain = env::open_with(local, &ex, &raw, &register_name, Some(names))?;
    galeed_seal::identities::Book::parse(&plain).map_err(|w| Trouble::new(Code::IdentitiesShape, w))
}

fn key_in(vault: &Vault, account: &str, author: &str) -> Result<Option<[u8; 32]>, Trouble> {
    let Some(mut secret) = keybox::get(vault, &galeed_seal::places::key_slot_for(account, author))? else { return Ok(None) };
    let key: Result<[u8; 32], _> = secret.as_slice().try_into();
    galeed_os::wipe(&mut secret);
    let key = key.map_err(|_| Trouble::new(Code::KeyMalformed, author.to_string()))?;
    if galeed::cryptox::address_of_privkey(&key).map(|a| galeed::hexform::encode(&a)).as_deref() != Some(author) {
        return Err(Trouble::new(Code::KeyMalformed, author.to_string()));
    }
    Ok(Some(key))
}

fn last_anchored_at(local: &LocalKey, names: &NameKey, home: &Path, number: &str) -> Result<Option<galeed_seal::lastaudit::Anchored>, Trouble> {
    let rel = format!("{}/{}", env::SETTINGS_DIR, galeed_seal::lastaudit::FILE);
    match sealed_at(local, names, home, &rel, Doc::LastAudit, Owner::Home(number.to_string()))? {
        None => Ok(None),
        Some(plain) => galeed_seal::lastaudit::parse(&plain).map(Some).map_err(|w| Trouble::new(Code::SettingsShape, format!("{rel}: {w}"))),
    }
}

fn sealed_at(local: &LocalKey, names: &NameKey, dir: &Path, rel: &str, doc: Doc, owner: Owner) -> Result<Option<Vec<u8>>, Trouble> {
    let at = dir.join(rel);
    let raw = match std::fs::read(&at) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Trouble::io(&e, &at.display().to_string())),
    };
    let ex = Expect { owner: Some(owner), doc, rel: Some(rel.to_string()) };
    env::open_with(local, &ex, &raw, rel, Some(names)).map(Some)
}

fn hold_rest_keys(g: &galeed_seal::ground::Ground, read: impl FnOnce() -> Result<galeed_seal::machine::Cli, Trouble>) -> Result<(), Trouble> {
    if g.all().iter().any(|c| !g.rest_asked(c.chain_id).is_empty()) {
        galeed_chain::rest::hold_keys(read()?.rest_keys.0);
    }
    Ok(())
}

fn ground_of(local: &LocalKey, names: &NameKey, home: &Path, number: &str, _machine: &Path) -> Result<galeed_seal::ground::Ground, Trouble> {
    let rel = format!("{}/{}", env::SETTINGS_DIR, galeed_seal::ground::SETTINGS_FILE);
    match sealed_at(local, names, home, &rel, Doc::Settings, Owner::Home(number.to_string()))? {
        None => Ok(crate::chain::ground(galeed_seal::ground::Ground::default())),
        Some(plain) => {
            let v = galeed::json::parse(&plain).map_err(|t| Trouble::new(Code::SettingsShape, format!("{rel}: {t:?}")))?;
            let g = crate::chain::ground_of(&v);
            galeed_chain::action::take_asks_cap(g.log_asks.unwrap_or(galeed_chain::action::ASKS_DEFAULT));
            let table = galeed_send::node::index_table(&g);
            if !galeed_chain::action::reads_logs_set() {
                galeed_send::node::read_index_table(table.clone());
            }
            galeed_send::node::read_index_table_by_default(table);
            Ok(g)
        }
    }
}

fn queue_at(local: &LocalKey, names: &NameKey, home: &Path, number: &str, chain: u64) -> Result<galeed_seal::queue::Queue, Trouble> {
    use galeed_seal::queue::{Queue, FILE};
    let rel = format!("{}/{FILE}", env::SETTINGS_DIR);
    match sealed_at(local, names, home, &rel, Doc::Queue, Owner::Home(number.to_string()))? {
        Some(plain) => Queue::parse(&plain, chain).map_err(|w| Trouble::new(Code::QueueShape, format!("{rel}: {w:?}"))),
        None => Ok(Queue { chain, ..Queue::default() }),
    }
}

impl Reading {
    pub fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Trouble> {
        queue_at(&self.local, &self.names, &self.home, &self.number, self.ground()?.chain_id().unwrap_or(0))
    }

    pub fn machine_settings(&self) -> Result<galeed_seal::machine::Cli, Trouble> {
        galeed_seal::machine::read(&self.machine, &self.account, &self.local, &self.names)
    }

    pub fn ground(&self) -> Result<galeed_seal::ground::Ground, Trouble> {
        let g = ground_of(&self.local, &self.names, &self.home, &self.number, &self.machine)?;
        hold_rest_keys(&g, || self.machine_settings())?;
        Ok(g)
    }
}

fn keys<'a>(local: &'a LocalKey, names: &'a NameKey, number: &str) -> galeed_seal::ledger::Keys<'a> {
    galeed_seal::ledger::Keys { local, names, owner: Some(Owner::Home(number.to_string())) }
}

fn take_lock(home: &Path, machine: &Path) -> Result<galeed_os::LockFile, Trouble> {
    let t = galeed_seal::writer::take(home, machine)?;
    match t.took {
        galeed_seal::writer::Took::Writer => Ok(t.held),
        galeed_seal::writer::Took::Busy { .. } => Err(Trouble::new(Code::HomeHeld, home.display().to_string())),
        galeed_seal::writer::Took::OtherMachine => Err(Trouble::new(Code::HomeOtherMachine, galeed_seal::writer::mark_path(home).display().to_string())),
        galeed_seal::writer::Took::Unread(u) => Err(Trouble::new(Code::HomeOtherMachine, u.tail)),
    }
}

impl Opened {
    pub fn last_anchored(&self) -> Result<Option<galeed_seal::lastaudit::Anchored>, Trouble> {
        last_anchored_at(&self.local, &self.names, &self.home, &self.number)
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    pub fn ledger_root(&self) -> String {
        self.ledger.root().to_string_lossy().into_owned()
    }

    pub fn append(&self, id: &str, bytes: &[u8], now: u64) -> Result<bool, Trouble> {
        let name = galeed_store::layout::EntryName::parse(id.trim_start_matches("0x")).ok_or_else(|| Trouble::new(Code::Ledger, id.to_string()))?;
        let stored = self.ledger.append(&name, bytes, &keys(&self.local, &self.names, &self.number), &self.number)?;
        let written = matches!(stored, galeed_store::ledger::Stored::Written);
        if written {
            self.queue(id, bytes, now)?;
        }
        Ok(written)
    }

    pub fn take(&self, id: &str, bytes: &[u8]) -> Result<bool, Trouble> {
        let name = galeed_store::layout::EntryName::parse(id.trim_start_matches("0x")).ok_or_else(|| Trouble::new(Code::Ledger, id.to_string()))?;
        let stored = self.ledger.append(&name, bytes, &keys(&self.local, &self.names, &self.number), &self.number)?;
        Ok(matches!(stored, galeed_store::ledger::Stored::Written))
    }

    fn queue(&self, id: &str, bytes: &[u8], now: u64) -> Result<(), Trouble> {
        let mut q = self.read_queue()?;
        let ground = self.ground()?;
        let alone = galeed::entry::check(bytes).is_ok_and(|e| galeed_seal::queue::Place::of(&e).alone);
        q.push_entry(id, alone, &ground.other_chains(), now);
        self.write_queue(&q)
    }

    pub fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Trouble> {
        queue_at(&self.local, &self.names, &self.home, &self.number, self.ground()?.chain_id().unwrap_or(0))
    }

    pub fn write_queue(&self, q: &galeed_seal::queue::Queue) -> Result<(), Trouble> {
        use galeed_seal::queue::FILE;
        let rel = format!("{}/{FILE}", env::SETTINGS_DIR);
        let sealed = env::seal_checked(&self.local, &Ident { owner: Owner::Home(self.number.clone()), doc: Doc::Queue, logical: rel }, &q.to_bytes())?;
        galeed_seal::land::put_at(&self.home.join(env::SETTINGS_DIR), FILE, &sealed)
    }

    pub fn amend_queue<T>(&self, f: impl FnOnce(&mut galeed_seal::queue::Queue) -> T) -> Result<T, Trouble> {
        let mut q = self.read_queue()?;
        let t = f(&mut q);
        self.write_queue(&q)?;
        Ok(t)
    }

    pub fn pile(&self) -> Result<Vec<Vec<u8>>, Trouble> {
        Ok(self.ledger.pile(&keys(&self.local, &self.names, &self.number))?.items)
    }

    pub fn ground(&self) -> Result<galeed_seal::ground::Ground, Trouble> {
        let g = ground_of(&self.local, &self.names, &self.home, &self.number, &self.machine)?;
        hold_rest_keys(&g, || self.machine_settings())?;
        Ok(g)
    }

    pub fn machine_settings(&self) -> Result<galeed_seal::machine::Cli, Trouble> {
        galeed_seal::machine::read(&self.machine, &self.account, &self.local, &self.names)
    }

    pub fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Trouble> {
        galeed_seal::unfetched::read(&self.home, &self.local, &self.names, &self.number)
    }

    pub fn place_mark(&self, s: &galeed_seal::unfetched::State) -> Result<(), Trouble> {
        galeed_seal::unfetched::write(&self.home, &self.local, &self.number, s)
    }

    pub fn lift_mark(&self) -> Result<(), Trouble> {
        match self.lock {
            Some(_) => galeed_seal::unfetched::clear(&self.home),
            None => Ok(()),
        }
    }

    pub fn machine(&self) -> &Path {
        &self.machine
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn let_go(&mut self) {
        self.lock = None;
    }

    pub fn take_back(&mut self) -> Result<(), Trouble> {
        if self.lock.is_some() {
            return Ok(());
        }
        let until = std::time::Instant::now() + TAKE_BACK_WAIT;
        loop {
            match take_lock(&self.home, &self.machine) {
                Ok(l) => {
                    self.lock = Some(l);
                    return Ok(());
                }
                Err(t) if t.code == Code::HomeHeld && std::time::Instant::now() < until => std::thread::sleep(TAKE_BACK_STEP),
                Err(t) => return Err(t),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_ledgers_home_is_the_directory_it_is_in() {
        use std::path::Path;
        assert_eq!(super::home_of("ledger"), Path::new("."));
        assert_eq!(super::home_of("./ledger"), Path::new("."));
        assert_eq!(super::home_of("h/ledger"), Path::new("h"));
        assert_eq!(super::home_of("/abs/h/ledger"), Path::new("/abs/h"));
    }
}
