use crate::cmd::{self, Misuse, Opts};
use crate::names as n;
use galeed::cryptox::{self, Privkey};
use galeed::json::Value;
use crate::vault_own::{self, Ident};
use std::path::PathBuf;

pub struct Held {
    pub key: Privkey,
    secret: vault_own::Secret32,
    pub address: String,
    pub seat: &'static str,
    pub retired: bool,
    pub from_vault: bool,
}

impl Held {
    pub fn key_again(&self) -> Option<Privkey> {
        Privkey::from_bytes(&self.secret.0)
    }

    pub fn deny_retired(&self) -> Option<Value> {
        galeed::marks::mark(galeed::marks::Feature::V1);
        self.retired.then(|| cmd::refused(crate::codes::Reason::KeyRetired, vec![(n::K_ADDRESS, cmd::s(&self.address))]))
    }


    pub fn face(&self) -> Value {
        cmd::obj(vec![
            (n::K_ADDRESS, cmd::s(&self.address)),
            (n::K_FROM_VAULT, Value::Bool(self.from_vault)),
            (n::K_SEAT, cmd::s(self.seat)),
            (n::K_KEY_RETIRED, Value::Bool(self.retired)),
        ])
    }
}

fn seat_named(s: &str) -> Option<&'static str> {
    galeed::literals::SEATS.into_iter().find(|x| *x == s)
}

pub fn passcode_of(o: &Opts, name: &'static str) -> Result<Result<Vec<u8>, Value>, Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    let raw = cmd::secret_file(o.req(name)?)?;
    let p = cryptox::file_secret(&raw).to_vec();
    Ok(if p.is_empty() { Err(cmd::refused(crate::codes::Reason::PasscodeEmpty, vec![])) } else { Ok(p) })
}

pub struct VaultAt {
    pub data: PathBuf,
    pub address: String,
}

pub enum Source {
    Bare(PathBuf),
    Vault(VaultAt),
}

pub fn which(o: &Opts) -> Result<Source, Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    match (o.get(n::O_KEY), o.get(n::O_VAULT)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[n::O_KEY, n::O_VAULT], crate::out::Said::OneOf)),
        (_, Some(v)) => Ok(Source::Vault(VaultAt { data: cmd::path(v)?, address: cmd::address(o.req(n::O_AS)?)? })),
        (_, None) => Ok(Source::Bare(cmd::path(o.req(n::O_KEY)?)?)),
    }
}


pub fn open_data(o: &Opts) -> Result<Option<Value>, Misuse> {
    let vault = o.get(n::O_VAULT).map(|v| cmd::path(v)).transpose()?;
    let data = o.get(n::O_DATA).map(|d| cmd::path(d)).transpose()?;
    let Some(at) = vault.as_ref().or(data.as_ref()) else { return Ok(None) };
    if let Err(refusal) = vault_own::port().open_data(at) {
        return Ok(Some(refusal));
    }
    if o.get(n::O_PROXY).is_none() {
        galeed_chain::body::read_choice(machine_route);
    }
    match data.filter(|d| vault.is_some() && vault_own::port().holds_vault(d)) {
        Some(d) => Ok(vault_own::port().open_data(&d).err()),
        None => Ok(None),
    }
}

fn machine_route() -> galeed_chain::body::Choice {
    vault_own::port().machine_proxy()
}

pub fn read_head(data: &std::path::Path) -> Result<vault_own::Head, Value> {
    vault_own::port().open_data(data)?;
    vault_own::port().head()
}

pub fn opened(data: &std::path::Path) -> bool {
    let p = vault_own::port();
    p.is_open() && p.data().zip(std::fs::canonicalize(data).ok()).is_some_and(|(a, b)| std::fs::canonicalize(a).ok() == Some(b))
}

pub fn opened_root() -> Option<PathBuf> {
    let p = vault_own::port();
    p.is_open().then(|| p.data()).flatten()
}

pub fn lock(data: &std::path::Path) {
    if opened(data) {
        vault_own::port().lock();
    }
}

static HELD: std::sync::Mutex<Option<(PathBuf, Value)>> = std::sync::Mutex::new(None);

fn same_place(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b || std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(x, y)| x == y)
}

pub fn forget_held() {
    *HELD.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

pub fn unlock_held(data: &std::path::Path) {
    if let Err(refusal) = unlock(data) {
        *HELD.lock().unwrap_or_else(|p| p.into_inner()) = Some((data.to_path_buf(), refusal));
    }
}

fn take_held(data: &std::path::Path) -> Option<Value> {
    let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    if held.as_ref().is_some_and(|(at, _)| same_place(at, data)) {
        return held.take().map(|(_, refusal)| refusal);
    }
    None
}

pub fn unlock(data: &std::path::Path) -> Result<(), Value> {
    if let Some(refusal) = take_held(data) {
        return Err(refusal);
    }
    let head = read_head(data)?;
    if let Some(refusal) = deny_locked(&head) {
        return Err(refusal);
    }
    if let Some(pin) = passcode_given() {
        return vault_own::port().unlock(pin.as_bytes());
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    crate::sealed::by_credential(now, |now, pass| Ok(vault_own::port().unlock_credential(now, pass))).unwrap_or_else(|t| Err(crate::sealed::refused(&t).value))
}

pub fn gate_local(o: &cmd::Opts) -> Result<Option<Value>, Misuse> {
    for name in [n::O_DATA, n::O_LEDGER] {
        let Some(given) = o.get(name) else { continue };
        let Some(root) = local_shut(&cmd::path(given)?) else { continue };
        if let Err(refusal) = unlock(&root) {
            return Ok(Some(refusal));
        }
    }
    Ok(None)
}

fn local_shut(given: &std::path::Path) -> Option<PathBuf> {
    galeed_store::local::root_of(given).filter(|root| !opened(root))
}

pub fn local_open_held(given: &std::path::Path) -> bool {
    let Some(root) = local_shut(given) else { return true };
    unlock_held(&root);
    opened(&root)
}

pub fn keep_bare(o: &Opts) {
    if galeed_chain::action::keeper().is_some() {
        return;
    }
    for name in [n::O_DATA, n::O_VAULT, n::O_LEDGER] {
        let Some(given) = o.get(name) else { continue };
        if cmd::path(given).ok().and_then(|p| galeed_store::local::root_of(&p)).is_some() {
            return;
        }
    }
    let Ok(machine) = galeed_send::sent::machine() else { return };
    std::mem::forget(crate::net::bare_facts_in(Some(&machine)));
    galeed_chain::action::keep_in(std::sync::Arc::new(galeed_send::checked::Logs(galeed_send::checked::Plain(machine))));
}

pub fn deny_locked(v: &vault_own::Head) -> Option<Value> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    v.locked.then(|| cmd::refused(crate::codes::Reason::Locked, vec![(n::K_WRONG_COUNT, Value::Int(v.wrong_count))]))
}


pub struct Backup(pub vault_own::Secret32);

impl Backup {
    pub fn secret(&self) -> &[u8] {
        &self.0 .0[..]
    }
}

pub fn read_backup(bytes: &[u8], password: &[u8]) -> Result<Backup, Value> {
    vault_own::port().read_key_file(bytes, password).map(Backup)
}

fn deny_seat(id: &Ident, verb_seat: &str) -> Option<Value> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    (id.seat != verb_seat).then(|| cmd::refused(crate::codes::Reason::Seat, vec![(n::K_ADDRESS, cmd::s(&id.address)), (n::K_SEAT, cmd::s(&id.seat)), (n::K_WANTED, cmd::s(verb_seat))]))
}


pub fn open(o: &Opts, verb_seat: &str) -> Result<Result<Held, Value>, Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    let seat = seat_named(verb_seat).ok_or_else(|| Misuse::flag(n::O_AS, crate::out::Said::NotSeat))?;
    match which(o)? {
        Source::Bare(path) => {
            let secret = vault_own::Secret32(cmd::key_bytes(path.as_os_str())?);
            let key = cmd::key(path.as_os_str())?;
            let address = galeed::hexform::encode(&key.address());
            Ok(Ok(Held { key, secret, address, seat, retired: false, from_vault: false }))
        }
        Source::Vault(at) => {
            if !opened(&at.data) {
                if let Err(refusal) = unlock(&at.data) {
                    return Ok(Err(refusal));
                }
            }
            let id = match vault_own::port().identities() {
                Ok(ids) => match ids.iter().find(|i| i.address == at.address).or_else(|| ids.iter().find(|i| i.current == at.address)).cloned() {
                    Some(id) => id,
                    None => return Ok(Err(cmd::refused(crate::codes::Reason::NoKey, vec![(n::K_ADDRESS, cmd::s(&at.address))]))),
                },
                Err(refusal) => return Ok(Err(refusal)),
            };
            if let Some(refusal) = deny_seat(&id, seat) {
                return Ok(Err(refusal));
            }
            match vault_own::port().key(&id.address) {
                Err(refusal) => Ok(Err(refusal)),
                Ok(secret) => match Privkey::from_bytes(&secret.0) {
                    None => Ok(Err(cmd::refused(crate::codes::Reason::Derive, vec![(n::K_ADDRESS, cmd::s(&id.address))]))),
                    Some(key) => Ok(Ok(Held { key, secret, retired: id.retired_of(&at.address), address: id.address, seat, from_vault: true })),
                },
            }
        }
    }
}

pub fn signing(o: &Opts, verb_seat: &str) -> Result<Result<Held, Value>, Misuse> {
    Ok(open(o, verb_seat)?.and_then(|h| match h.deny_retired() {
        Some(refusal) => Err(refusal),
        None => Ok(h),
    }))
}


pub fn held(o: &Opts, verb_seat: &str) -> Result<Result<Held, Value>, Misuse> {
    open(o, verb_seat)
}

pub fn acting(o: &Opts) -> Option<String> {
    if let Some(a) = [n::O_AS, n::O_ROOT].iter().find_map(|f| o.get(*f)) {
        return Some(a.to_string_lossy().to_ascii_lowercase());
    }
    let key = cmd::key(o.get(n::O_KEY)?).ok()?;
    Some(galeed::hexform::encode(&key.address()))
}

pub fn signer_given(o: &Opts) -> bool {
    o.get(n::O_KEY).is_some() || o.get(n::O_VAULT).is_some()
}

pub const SOURCE_OPTS: [&str; 3] = [n::O_KEY, n::O_VAULT, n::O_AS];

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(args: &[&str]) -> Opts {
        let a: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
        Opts::parse(&a, &crate::v1::ANCHOR).expect("flags of the anchor verb")
    }

    #[test]
    fn both_key_routes_are_refused_by_name_whatever_the_row_says() {
        let both = which(&opts(&["--key-file", "/k", "--vault", "/v", "--as", "0x00000000000000000000000000000000000000aa"])).err().expect("both is misuse");
        assert_eq!(both.said, crate::out::Said::OneOf);
        assert_eq!(both.subject.spelled(), "--key-file --vault");
        assert!(matches!(which(&opts(&["--key-file", "/k"])), Ok(Source::Bare(_))));
        assert!(matches!(which(&opts(&["--vault", "/v", "--as", "0x00000000000000000000000000000000000000aa"])), Ok(Source::Vault(_))));
    }

    #[test]
    fn a_bare_road_keeps_in_the_clear_and_a_kept_run_is_left_as_it_is() {
        struct Sealed;
        impl galeed_chain::settled::Keep for Sealed {
            fn load(&self, _: &str) -> Option<Vec<u8>> {
                None
            }
            fn save(&self, _: &str, _: &[u8]) -> Result<(), galeed_chain::settled::Unkept> {
                Ok(())
            }
        }
        {
            let _run = galeed_chain::action::open(None);
            keep_bare(&opts(&["--key-file", "/k"]));
            assert!(galeed_chain::action::keeper().is_some_and(|k| k.public()), "无家、无凭据:留在明文房间");
        }
        {
            let _run = galeed_chain::action::open(Some(std::sync::Arc::new(Sealed)));
            keep_bare(&opts(&["--key-file", "/k"]));
            assert!(galeed_chain::action::keeper().is_some_and(|k| !k.public()), "凭据开过的一趟照它的房间");
        }
    }
}

fn passcode_given() -> Option<&'static str> {
    crate::sealed::passcode()
}

