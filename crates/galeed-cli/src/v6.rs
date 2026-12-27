use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::keysource;
use crate::names as n;
use crate::vault_own::{self, Ident};
use galeed::cryptox;
use galeed::json::Value;

pub(crate) const STATUS: Spec = Spec { single: &[n::O_DATA, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };

pub(crate) const BUILD: Spec = Spec { single: &[n::O_PASSCODE_FILE, n::O_MNEMONIC_FILE, n::O_MNEMONIC_OUT, n::O_LABEL, n::O_NAME, n::O_STATEMENT], multi: &[], dirs: &[], switches: &[] };

pub(crate) fn build(o: &Opts) -> Verb {
    crate::app_own::by_app(n::VAULT_INIT, o)
}

pub(crate) const BACKUP: Spec = Spec { single: &[n::O_DATA, n::O_BACKUP_PASSWORD_FILE, n::O_DIR, n::O_NOW, n::O_VAULT], multi: &[], dirs: &[n::O_DIR], switches: &[] };

pub(crate) fn seat_of(o: &Opts) -> Result<Result<&'static str, Value>, Misuse> {
    let given = cmd::text(o.req(n::O_SEAT)?)?;
    Ok(galeed::literals::SEATS.into_iter().find(|s| *s == given).ok_or_else(|| cmd::refused(crate::codes::Reason::Seat, vec![(n::K_SEAT, cmd::s(given))])))
}

pub(crate) fn label_of(o: &Opts) -> Result<String, Misuse> {
    Ok(o.get(n::O_LABEL).map(|l| cmd::text(l)).transpose()?.unwrap_or_default().to_string())
}

pub(crate) fn created_of(o: &Opts) -> Result<u64, Misuse> {
    o.get(n::O_NOW).map(|a| cmd::int(a)).transpose().map(|x| x.unwrap_or(0))
}

pub(crate) fn words_in(m: &std::ffi::OsStr) -> Result<Result<vault_own::SecretBytes, Value>, Misuse> {
    let raw = cmd::secret_file(m)?;
    let text = String::from_utf8_lossy(cryptox::file_secret(&raw)).into_owned();
    Ok(vault_own::port().words_entropy(&text))
}

fn shown_count(v: &vault_own::Head) -> (bool, u64) {
    (v.locked, v.wrong_count)
}


pub(crate) fn status(o: &Opts) -> Verb {
    let data = cmd::path(o.req(n::O_DATA)?)?;
    let head = match keysource::read_head(&data) {
        Ok(v) => v,
        Err(refusal) => return Ok(refusal),
    };
    let unlocked = keysource::unlock(&data);
    if let (Some(_), Err(refusal)) = (crate::sealed::passcode(), &unlocked) {
        return Ok(refusal.clone());
    }
    let listed = unlocked.ok().and_then(|()| vault_own::port().identities().ok());
    let head = keysource::read_head(&data).unwrap_or(head);
    let (locked, wrong) = shown_count(&head);
    let mut m = vec![(n::K_LOCKED, Value::Bool(locked)), (n::K_OK, Value::Bool(true)), (n::K_WRONG_COUNT, Value::Int(wrong))];
    if let Some(v) = listed {
        m.push((n::K_IDENTITIES, table_face(&v)));
    }
    Ok(cmd::obj(m))
}

fn table_face(v: &[Ident]) -> Value {
    Value::Arr(
        v.iter()
            .map(|i| {
                cmd::obj(vec![
                    (n::K_ADDRESS, cmd::s(&i.address)),
                    (n::K_CREATED, Value::Int(i.created)),
                    (n::K_KIND, cmd::s(i.kind)),
                    (n::K_LABEL, cmd::s(&i.label)),
                    (n::K_PRIMARY, Value::Bool(i.primary)),
                    (n::K_SEAT, cmd::s(i.seat)),
                    (n::K_KEY_RETIRED, Value::Bool(i.retired)),
                ])
            })
            .collect(),
    )
}

pub const BACKUP_PASSWORD_MIN: usize = 8;

pub(crate) fn backup(o: &Opts) -> Verb {
    let data = cmd::path(o.req(n::O_DATA)?)?;
    let dir = cmd::path(o.req(n::O_DIR)?)?;
    let now = cmd::int(o.req(n::O_NOW)?)?;
    let raw = cmd::secret_file(o.req(n::O_BACKUP_PASSWORD_FILE)?)?;
    let password = vault_own::SecretBytes(cryptox::file_secret(&raw).to_vec());
    if String::from_utf8_lossy(&password.0).chars().count() < BACKUP_PASSWORD_MIN {
        return Ok(cmd::refused(crate::codes::Reason::BackupPasswordShort, vec![]));
    }
    if let Err(refusal) = keysource::unlock(&data) {
        return Ok(refusal);
    }
    Ok(match vault_own::port().backup(&password.0, &dir, now) {
        Err(refusal) => refusal,
        Ok((path, copies)) => cmd::obj(vec![
            (n::K_AT, Value::Int(now)),
            (n::K_COPIES, Value::Arr(copies.iter().map(|c| cmd::s(c)).collect())),
            (n::K_FILE, cmd::s(&path.to_string_lossy())),
            (n::K_OK, Value::Bool(true)),
        ]),
    })
}
