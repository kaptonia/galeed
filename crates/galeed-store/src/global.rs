use crate::places;
use galeed::json::{self, Value};
use std::path::Path;

pub const FORMAT_VERSION: u64 = 1;

pub const LAST_EXPORT: &str = "last_export";
pub const EXPORT_AT: &str = "at";
pub const EXPORT_DIR: &str = "dir";
pub const BACKUPS: &str = "backups";
pub const TOKENS: &str = "tokens";
pub const TOKEN_CHAIN: &str = "chainId";
pub const TOKEN_ADDRESS: &str = "address";
pub const TOKEN_LABEL: &str = "label";
pub const TOKEN_DECIMALS: &str = "decimals";
pub const TOKEN_DECIMALS_SOURCE: &str = "decimalsSource";
pub const TOKEN_DECIMALS_SOURCING: &str = "decimalsSourcing";
pub const DECIMALS_CHAIN: &str = "chain";
pub const DECIMALS_MANUAL: &str = "manual";
pub const DECIMALS_FACTORY: &str = "factory";
pub const DECIMALS_PENDING: &str = "pending";
pub const DECIMALS_SOURCES: [&str; 4] = [DECIMALS_CHAIN, DECIMALS_MANUAL, DECIMALS_FACTORY, DECIMALS_PENDING];
pub const SOURCING_SINGLE: &str = "single-source";
pub const DECIMALS_MAX: u8 = 77;
pub const BACKUP_AT: &str = "at";
pub const BACKUP_WHERE: &str = "where";
pub const BACKUP_COPIES: &str = "copies";
pub const BACKUP_MARK: &str = "mark";
pub const BACKUP_FILES: &str = "files";
pub const BACKUP_FILE_NAME: &str = "name";
pub const BACKUP_FILE_SHA256: &str = "sha256";
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlobalError {
    Absent,
    BadVersion(Option<u64>),
    BadMember(String),
    Io(String),
}

impl GlobalError {
    pub fn kind(&self) -> &'static str {
        match self {
            GlobalError::Absent => "settings-absent",
            GlobalError::BadVersion(_) => "settings-bad-version",
            GlobalError::BadMember(_) => "settings-bad-member",
            GlobalError::Io(_) => "io",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("error".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            GlobalError::BadVersion(found) => m.push(("found".to_string(), found.map_or(Value::Null, Value::Int))),
            GlobalError::BadMember(k) => m.push(("member".to_string(), Value::Str(k.clone()))),
            _ => {}
        }
        Value::Obj(m)
    }
}

fn io<E: std::fmt::Display>(e: E) -> GlobalError {
    GlobalError::Io(e.to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastExport {
    pub at: u64,
    pub dir: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupRow {
    pub at: u64,
    pub place: String,
    pub copies: Vec<String>,
    pub mark: u64,
    pub files: Vec<(String, String)>,
}

impl BackupRow {
    pub fn face(&self) -> Value {
        Value::Obj(vec![
            (BACKUP_AT.to_string(), Value::Int(self.at)),
            (BACKUP_COPIES.to_string(), Value::Arr(self.copies.iter().map(|c| Value::Str(c.clone())).collect())),
            (
                BACKUP_FILES.to_string(),
                Value::Arr(self.files.iter().map(|(n, h)| Value::Obj(vec![(BACKUP_FILE_NAME.to_string(), Value::Str(n.clone())), (BACKUP_FILE_SHA256.to_string(), Value::Str(h.clone()))])).collect()),
            ),
            (BACKUP_MARK.to_string(), Value::Int(self.mark)),
            (BACKUP_WHERE.to_string(), Value::Str(self.place.clone())),
        ])
    }

    fn of(v: &Value) -> Option<BackupRow> {
        let int = |k: &str| match v.get(k) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        let copies = match v.get(BACKUP_COPIES) {
            Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?,
            _ => return None,
        };
        let files = match v.get(BACKUP_FILES) {
            None => Vec::new(),
            Some(Value::Arr(a)) => a.iter().map(|x| Some((x.get(BACKUP_FILE_NAME)?.as_str()?.to_string(), x.get(BACKUP_FILE_SHA256)?.as_str()?.to_string()))).collect::<Option<Vec<_>>>()?,
            Some(_) => return None,
        };
        Some(BackupRow { at: int(BACKUP_AT)?, place: v.get(BACKUP_WHERE)?.as_str()?.to_string(), copies, mark: int(BACKUP_MARK)?, files })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Global {
    pub last_export: Option<LastExport>,
    pub backups: Vec<BackupRow>,
    pub tokens: Option<Vec<TokenRow>>,
    pub extra: Vec<(String, Value)>,
}

fn known_member(name: &str) -> bool {
    [places::KEY_FORMAT_VERSION, LAST_EXPORT, BACKUPS, TOKENS].contains(&name)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TokenRow {
    pub chain: u64,
    pub address: String,
    pub label: String,
    pub decimals: Option<u8>,
    pub decimals_source: String,
    pub single_source: bool,
}

impl TokenRow {
    pub fn face(&self) -> Value {
        Value::Obj(vec![
            (TOKEN_ADDRESS.to_string(), Value::Str(self.address.clone())),
            (TOKEN_CHAIN.to_string(), Value::Int(self.chain)),
            (TOKEN_DECIMALS.to_string(), self.decimals.map_or(Value::Null, |d| Value::Int(u64::from(d)))),
            (TOKEN_DECIMALS_SOURCE.to_string(), Value::Str(self.decimals_source.clone())),
        ]
        .into_iter()
        .chain(self.single_source.then(|| (TOKEN_DECIMALS_SOURCING.to_string(), Value::Str(SOURCING_SINGLE.to_string()))))
        .chain(std::iter::once((TOKEN_LABEL.to_string(), Value::Str(self.label.clone()))))
        .collect())
    }
    fn of(v: &Value) -> Option<TokenRow> {
        let Some(Value::Int(chain)) = v.get(TOKEN_CHAIN) else { return None };
        let address = v.get(TOKEN_ADDRESS).and_then(Value::as_str).map(str::to_ascii_lowercase).filter(|a| galeed::hexform::is_hex20(a))?;
        let label = v.get(TOKEN_LABEL).and_then(Value::as_str)?.to_string();
        let decimals = match v.get(TOKEN_DECIMALS) {
            Some(Value::Int(d)) => u8::try_from(*d).ok().filter(|d| *d <= DECIMALS_MAX),
            _ => None,
        };
        let decimals_source = v.get(TOKEN_DECIMALS_SOURCE).and_then(Value::as_str).filter(|s| DECIMALS_SOURCES.contains(s)).unwrap_or_default().to_string();
        let single_source = v.get(TOKEN_DECIMALS_SOURCING).and_then(Value::as_str) == Some(SOURCING_SINGLE);
        Some(TokenRow { chain: *chain, address, label, decimals, decimals_source, single_source })
    }
}

impl Global {
    pub fn fresh() -> Global {
        Global::default()
    }

    pub fn bytes(&self) -> Result<Vec<u8>, galeed::token::Token> {
        let s = |x: &str| Value::Str(x.to_string());
        let mut m: Vec<(String, Value)> = vec![(places::KEY_FORMAT_VERSION.to_string(), Value::Int(FORMAT_VERSION))];
        if !self.backups.is_empty() {
            m.push((BACKUPS.to_string(), Value::Arr(self.backups.iter().map(BackupRow::face).collect())));
        }
        if let Some(t) = &self.tokens {
            m.push((TOKENS.to_string(), Value::Arr(t.iter().map(TokenRow::face).collect())));
        }
        m.push((
            LAST_EXPORT.to_string(),
            self.last_export.as_ref().map_or(Value::Null, |e| Value::Obj(vec![(EXPORT_AT.to_string(), Value::Int(e.at)), (EXPORT_DIR.to_string(), s(&e.dir))])),
        ));
        m.extend(self.extra.iter().filter(|(k, _)| !known_member(k)).cloned());
        json::canonical(&Value::Obj(m))
    }

    pub fn face(&self) -> Value {
        self.bytes().ok().and_then(|b| json::read_open(&b)).unwrap_or(Value::Null)
    }
}

fn text_or_null(v: Option<&Value>, name: &str) -> Result<Option<String>, GlobalError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(GlobalError::BadMember(name.to_string())),
    }
}

pub fn read_bytes(b: &[u8]) -> Result<Global, GlobalError> {
    match places::format_version_of(b) {
        Some(v) if v == FORMAT_VERSION => {}
        found => return Err(GlobalError::BadVersion(found)),
    }
    let v = json::read_open(b).filter(|v| v.as_obj().is_some()).ok_or_else(|| GlobalError::BadMember(places::GLOBAL_SETTINGS.to_string()))?;
    let last_export = match v.get(LAST_EXPORT) {
        None | Some(Value::Null) => None,
        Some(e) if e.as_obj().is_some() => Some(LastExport {
            at: match e.get(EXPORT_AT) {
                Some(Value::Int(n)) => *n,
                _ => return Err(GlobalError::BadMember(format!("{LAST_EXPORT}.{EXPORT_AT}"))),
            },
            dir: text_or_null(e.get(EXPORT_DIR), EXPORT_DIR)?.ok_or_else(|| GlobalError::BadMember(format!("{LAST_EXPORT}.{EXPORT_DIR}")))?,
        }),
        Some(_) => return Err(GlobalError::BadMember(LAST_EXPORT.to_string())),
    };
    let backups = match v.get(BACKUPS) {
        None => Vec::new(),
        Some(Value::Arr(a)) => a.iter().map(BackupRow::of).collect::<Option<Vec<_>>>().ok_or_else(|| GlobalError::BadMember(BACKUPS.to_string()))?,
        Some(_) => return Err(GlobalError::BadMember(BACKUPS.to_string())),
    };
    let tokens = match v.get(TOKENS) {
        None | Some(Value::Null) => None,
        Some(Value::Arr(a)) => Some(a.iter().map(TokenRow::of).collect::<Option<Vec<_>>>().ok_or_else(|| GlobalError::BadMember(TOKENS.to_string()))?),
        Some(_) => return Err(GlobalError::BadMember(TOKENS.to_string())),
    };
    let extra = v.as_obj().map(|m| m.iter().filter(|(k, _)| !known_member(k)).cloned().collect()).unwrap_or_default();
    Ok(Global { last_export, backups, tokens, extra })
}

pub fn read(root: &Path) -> Result<Global, GlobalError> {
    read_seen(root).map(|(g, _)| g)
}

fn read_seen(root: &Path) -> Result<(Global, Vec<u8>), GlobalError> {
    match crate::local::read_seen(&places::global_settings_path(root)) {
        Ok(Some((plain, raw))) => read_bytes(&plain).map(|g| (g, raw)),
        Ok(None) => Err(GlobalError::Absent),
        Err(e) => Err(io(e)),
    }
}

const UPDATE_TRIES: usize = 24;
const RETRY_REST_MS: u64 = 1;
const RETRY_REST_CAP_MS: u64 = 64;

pub fn update<T>(root: &Path, mut f: impl FnMut(&mut Global) -> Result<T, GlobalError>) -> Result<T, GlobalError> {
    let mut rest = RETRY_REST_MS;
    let mut last = GlobalError::Io("改不进去".to_string());
    for _ in 0..UPDATE_TRIES {
        let (mut g, seen) = match read_seen(root) {
            Ok(x) => (x.0, Some(x.1)),
            Err(GlobalError::Absent) => (Global::fresh(), None),
            Err(e) => return Err(e),
        };
        let out = f(&mut g)?;
        let bytes = g.bytes().map_err(|t| GlobalError::BadMember(t.name().to_string()))?;
        read_bytes(&bytes)?;
        std::fs::create_dir_all(root).map_err(io)?;
        match crate::local::write_onto(&places::global_settings_path(root), seen.as_deref(), &bytes) {
            Ok(()) => return Ok(out),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::AlreadyExists) => {
                last = io(e);
                std::thread::sleep(std::time::Duration::from_millis(rest));
                rest = (rest * 2).min(RETRY_REST_CAP_MS);
            }
            Err(e) => return Err(io(e)),
        }
    }
    Err(last)
}

pub fn write(root: &Path, g: &Global) -> Result<(), GlobalError> {
    let bytes = g.bytes().map_err(|t| GlobalError::BadMember(t.name().to_string()))?;
    read_bytes(&bytes)?;
    std::fs::create_dir_all(root).map_err(io)?;
    crate::local::write_private(&places::global_settings_path(root), &bytes).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-store-global-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_global_round_trips_and_lands_at_0600() {
        let root = tmpdir("rt");
        assert_eq!(read(&root).unwrap_err(), GlobalError::Absent);
        let mut g = Global::fresh();
        g.last_export = Some(LastExport { at: 42, dir: "~/Desktop".into() });
        write(&root, &g).unwrap();
        assert_eq!(read(&root).unwrap(), g);
        assert!(galeed_os::is_owner_only(&places::global_settings_path(&root)).unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unknown_member_round_trips() {
        let b = br#"{"formatVersion":1,"language":"zh","active_judge":"0x1111111111111111111111111111111111111111","proxy":"none","newerSetting":{"x":[1,2]}}"#;
        let mut g = read_bytes(b).unwrap();
        assert_eq!(g.extra.len(), 4, "{:?}", g.extra);
        g.last_export = Some(LastExport { at: 7, dir: "~/Desktop".into() });
        let back = read_bytes(&g.bytes().unwrap()).unwrap();
        let sorted = |mut x: Vec<(String, Value)>| {
            x.sort_by(|a, b| a.0.cmp(&b.0));
            x
        };
        assert_eq!((back.last_export.clone(), sorted(back.extra.clone())), (g.last_export.clone(), sorted(g.extra.clone())), "不认得的成员原样带回");
        assert!(read_bytes(br#"{"formatVersion":1,"last_export":7,"newerSetting":1}"#).is_err(), "认得的格坏值照拒");
    }

    #[test]
    fn an_unknown_version_and_a_malformed_member_are_refused_by_name() {
        let text = String::from_utf8(Global::fresh().bytes().unwrap()).unwrap();
        assert_eq!(read_bytes(text.replace("\"formatVersion\":1", "\"formatVersion\":7").as_bytes()), Err(GlobalError::BadVersion(Some(7))));
        assert_eq!(read_bytes(text.replace("\"last_export\":null", "\"last_export\":\"x\"").as_bytes()), Err(GlobalError::BadMember(LAST_EXPORT.into())));
    }
}
