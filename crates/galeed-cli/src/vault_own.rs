use galeed::json::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const NO_DESK: &str = "no-desk";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Root {
    pub chain: u64,
    pub nodes: Vec<String>,
    pub registry: Option<[u8; 20]>,
    pub from_block: u64,
    pub book: Option<[u8; 20]>,
}

pub const KIND_WORDS: &str = "words";
pub const KIND_EXISTING: &str = "existing";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    pub address: String,
    pub current: String,
    pub seat: &'static str,
    pub kind: &'static str,
    pub label: String,
    pub primary: bool,
    pub created: u64,
    pub retired: bool,
    pub current_retired: bool,
    pub office: String,
    pub identity: String,
}

impl Ident {
    pub fn retired_of(&self, key: &str) -> bool {
        if self.address.eq_ignore_ascii_case(key) {
            self.retired
        } else {
            self.current.eq_ignore_ascii_case(key) && self.current_retired
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub present: bool,
    pub locked: bool,
    pub wrong_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    FirstRun,
    LockedCard,
    Settings,
}

impl Entry {
    pub fn name(self) -> &'static str {
        match self {
            Entry::FirstRun => crate::names::ENTRY_FIRST_RUN,
            Entry::LockedCard => crate::names::ENTRY_LOCKED,
            Entry::Settings => crate::names::ENTRY_SETTINGS,
        }
    }

    pub fn of(s: &str) -> Option<Entry> {
        [Entry::FirstRun, Entry::LockedCard, Entry::Settings].into_iter().find(|e| e.name() == s)
    }
}

pub struct Secret32(pub [u8; 32]);

impl Drop for Secret32 {
    fn drop(&mut self) {
        for b in self.0.iter_mut() {
            *b = 0;
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

pub struct SecretBytes(pub Vec<u8>);

impl Drop for SecretBytes {
    fn drop(&mut self) {
        for b in self.0.iter_mut() {
            *b = 0;
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

pub trait Port: Send + Sync {
    fn open_data(&self, data: &Path) -> Result<(), Value>;
    fn machine_proxy(&self) -> galeed_chain::body::Choice {
        galeed_chain::body::Choice::System
    }
    fn data(&self) -> Option<PathBuf>;
    fn holds_vault(&self, dir: &Path) -> bool;
    fn pen(&self, ledger: &Path, account: &str) -> Option<Value>;
    fn took_over(&self, data: &Path, account: &str) -> Result<(), Value> {
        let _ = (data, account);
        Ok(())
    }
    fn may_hand(&self, data: &Path, account: &str) -> Option<Value> {
        let _ = (data, account);
        None
    }
    fn checked_read(&self, machine: &Path, file: &str) -> Option<Vec<u8>> {
        use galeed_send::checked::Room as _;
        galeed_send::checked::Sealed(machine.to_path_buf()).read(file)
    }
    fn checked_put(&self, machine: &Path, file: &str, plain: &[u8]) -> Result<(), String> {
        use galeed_send::checked::Room as _;
        galeed_send::checked::Sealed(machine.to_path_buf()).put(file, plain).map_err(|t| format!("{t:?}"))
    }
    fn mark_behind(&self, data: &Path, account: &str, missing: Option<usize>) {
        let _ = (data, account, missing);
    }
    fn proven(&self, ledger: &Path, account: &str) -> Option<std::collections::BTreeSet<String>> {
        let _ = (ledger, account);
        None
    }
    fn landed(&self, ledger: &Path, account: &str) -> Option<std::collections::BTreeSet<String>> {
        let _ = (ledger, account);
        None
    }

    fn head(&self) -> Result<Head, Value>;
    fn unlock(&self, passcode: &[u8]) -> Result<(), Value>;
    fn unlock_credential(&self, now: u64, pass: Option<&str>) -> Result<(), Value>;
    fn is_open(&self) -> bool;
    fn lock(&self);
    fn passcode_rule(&self, passcode: &[u8]) -> Option<&'static str>;
    fn init(&self, passcode: &[u8], entropy: &[u8], seat: &'static str, label: &str, created: u64) -> Result<String, Value>;
    fn change_passcode(&self, old: &[u8], new: &[u8]) -> Result<(), Value>;
    fn recover(&self, secret: &[u8], new: &[u8]) -> Result<(), Value>;

    fn identities(&self) -> Result<Vec<Ident>, Value>;
    fn key(&self, address: &str) -> Result<Secret32, Value>;
    fn own_key(&self, address: &str) -> Result<Secret32, Value> {
        self.key(address)
    }
    fn receiving(&self, address: &str, make: bool) -> Result<galeed::cryptox::AgeIdentity, Value> {
        let _ = (address, make);
        Err(refused(NO_DESK))
    }
    fn add_existing(&self, secret: &[u8; 32], seat: &'static str, label: &str, created: u64) -> Result<String, Value>;
    fn add_words(&self, entropy: &[u8], seat: &'static str, label: &str, created: u64) -> Result<String, Value>;
    fn add_existing_on(&self, secret: &[u8; 32], seat: &'static str, label: &str, created: u64, root: &Root) -> Result<String, Value> {
        let _ = (secret, seat, label, created, root);
        Err(refused(NO_DESK))
    }
    fn add_words_on(&self, entropy: &[u8], seat: &'static str, label: &str, created: u64, root: &Root) -> Result<String, Value> {
        let _ = (entropy, seat, label, created, root);
        Err(refused(NO_DESK))
    }
    fn remove(&self, address: &str) -> Result<(Ident, bool), Value>;
    fn mark_retired(&self, address: &str, to: &str) -> Result<Ident, Value>;
    fn hold_writer(&self, at: &std::path::Path, keep: bool) -> Result<(), Value>;
    fn export_key(&self, address: &str, password: &[u8]) -> Result<Vec<u8>, Value>;
    fn key_backed_up(&self, address: &str, at: &Path) -> Result<(), Value> {
        let _ = (address, at);
        Ok(())
    }
    fn read_key_file(&self, file: &[u8], password: &[u8]) -> Result<Secret32, Value>;
    fn words_entropy(&self, words: &str) -> Result<SecretBytes, Value>;
    fn words_of(&self, entropy: &[u8]) -> Option<String>;

    fn backup(&self, password: &[u8], dir: &Path, now: u64) -> Result<(PathBuf, Vec<String>), Value>;

    fn swap_account(&self, data: &Path, addr: &str, land: &mut dyn FnMut() -> Result<(), String>) -> Result<String, Value> {
        let _ = (data, addr, land);
        Err(refused(NO_DESK))
    }

}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) -> bool {
    PORT.set(p).is_ok()
}

struct Absent;

impl Port for Absent {
    fn open_data(&self, _: &Path) -> Result<(), Value> {
        Err(refused(NO_DESK))
    }
    fn data(&self) -> Option<PathBuf> {
        None
    }
    fn holds_vault(&self, _: &Path) -> bool {
        false
    }
    fn pen(&self, _: &Path, _: &str) -> Option<Value> {
        None
    }
    fn head(&self) -> Result<Head, Value> {
        Err(refused(NO_DESK))
    }
    fn unlock(&self, _: &[u8]) -> Result<(), Value> {
        Err(refused(NO_DESK))
    }
    fn unlock_credential(&self, _: u64, _: Option<&str>) -> Result<(), Value> {
        Err(refused(NO_DESK))
    }
    fn is_open(&self) -> bool {
        false
    }
    fn lock(&self) {}
    fn passcode_rule(&self, _: &[u8]) -> Option<&'static str> {
        Some(NO_DESK)
    }
    fn init(&self, _: &[u8], _: &[u8], _: &'static str, _: &str, _: u64) -> Result<String, Value> {
        Err(refused(NO_DESK))
    }
    fn change_passcode(&self, _: &[u8], _: &[u8]) -> Result<(), Value> {
        Err(refused(NO_DESK))
    }
    fn recover(&self, _: &[u8], _: &[u8]) -> Result<(), Value> {
        Err(refused(NO_DESK))
    }
    fn identities(&self) -> Result<Vec<Ident>, Value> {
        Err(refused(NO_DESK))
    }
    fn key(&self, _: &str) -> Result<Secret32, Value> {
        Err(refused(NO_DESK))
    }
    fn add_existing(&self, _: &[u8; 32], _: &'static str, _: &str, _: u64) -> Result<String, Value> {
        Err(refused(NO_DESK))
    }
    fn add_words(&self, _: &[u8], _: &'static str, _: &str, _: u64) -> Result<String, Value> {
        Err(refused(NO_DESK))
    }
    fn remove(&self, _: &str) -> Result<(Ident, bool), Value> {
        Err(refused(NO_DESK))
    }
    fn mark_retired(&self, _: &str, _: &str) -> Result<Ident, Value> {
        Err(refused(NO_DESK))
    }
    fn hold_writer(&self, _: &std::path::Path, _: bool) -> Result<(), Value> {
        Ok(())
    }
    fn export_key(&self, _: &str, _: &[u8]) -> Result<Vec<u8>, Value> {
        Err(refused(NO_DESK))
    }
    fn read_key_file(&self, _: &[u8], _: &[u8]) -> Result<Secret32, Value> {
        Err(refused(NO_DESK))
    }
    fn words_entropy(&self, _: &str) -> Result<SecretBytes, Value> {
        Err(refused(NO_DESK))
    }
    fn words_of(&self, _: &[u8]) -> Option<String> {
        None
    }
    fn backup(&self, _: &[u8], _: &Path, _: u64) -> Result<(PathBuf, Vec<String>), Value> {
        Err(refused(NO_DESK))
    }
}

pub fn port() -> &'static dyn Port {
    match PORT.get() {
        Some(p) => *p,
        None => &Absent,
    }
}

pub fn refused(reason: &str) -> Value {
    Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("reason".to_string(), Value::Str(reason.to_string()))])
}
