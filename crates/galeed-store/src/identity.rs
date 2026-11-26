use crate::places;
use crate::codes::{Code, Trouble};
use galeed::json::Value;

use std::path::Path;

pub const SETTINGS_TEMPLATE: &[u8] = include_bytes!("../../../settings.template.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BedError {
    BadAddr(String),
    BadVersion { at: String, found: Option<u64> },
    SettingsDiffer,
    Lost { at: String },
    BadSettings(&'static str),
    Io(String),
}

impl BedError {
    pub fn kind(&self) -> &'static str {
        match self {
            BedError::BadAddr(_) => "bad-addr",
            BedError::BadVersion { .. } => "bad-version",
            BedError::SettingsDiffer => "settings-differ",
            BedError::Lost { .. } => "lost",
            BedError::BadSettings(_) => "bad-settings",
            BedError::Io(_) => "io",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("error".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            BedError::BadAddr(a) => m.push(("addr".to_string(), Value::Str(a.clone()))),
            BedError::BadVersion { at, found } => {
                m.push(("at".to_string(), Value::Str(at.clone())));
                m.push(("found".to_string(), found.map_or(Value::Null, Value::Int)));
            }
            BedError::BadSettings(key) => m.push(("key".to_string(), Value::Str((*key).to_string()))),
            BedError::Lost { at } => m.push(("at".to_string(), Value::Str(at.clone()))),
            BedError::Io(said) => m.push(("detail".to_string(), Value::Str(format!("E_IO: {said}")))),
            _ => {}
        }
        Value::Obj(m)
    }
}

fn io<E: std::fmt::Display>(e: E) -> BedError {
    BedError::Io(e.to_string())
}

fn io_at(op: &str, path: &Path, e: std::io::Error) -> BedError {
    BedError::Io(format!("{op} {}: {e}", path.display()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bedding {
    pub made: Vec<String>,
    pub kept: Vec<String>,
}

impl Bedding {
    pub fn face(&self) -> Value {
        let strs = |v: &Vec<String>| Value::Arr(v.iter().map(|s| Value::Str(s.clone())).collect());
        Value::Obj(vec![("made".to_string(), strs(&self.made)), ("kept".to_string(), strs(&self.kept))])
    }
}

fn put(path: &Path, want: &[u8], rel: &str, b: &mut Bedding) -> Result<(), BedError> {
    match crate::local::read_opt(path).map_err(|e| io_at("read", path, e))? {
        Some(old) if old == want => {
            b.kept.push(rel.to_string());
            Ok(())
        }
        Some(old) => {
            if rel == places::SETTINGS {
                return match places::format_version_of(&old) {
                    Some(v) if v == places::FORMAT_VERSION => {
                        b.kept.push(rel.to_string());
                        Ok(())
                    }
                    found => Err(BedError::BadVersion { at: rel.to_string(), found }),
                };
            }
            match places::format_version_of(&old) {
                Some(v) if v == places::FORMAT_VERSION => {
                    b.kept.push(rel.to_string());
                    Ok(())
                }
                found => Err(BedError::BadVersion { at: rel.to_string(), found }),
            }
        }
        None => {
            crate::local::write(path, want).map_err(|e| io_at("write", path, e))?;
            b.made.push(rel.to_string());
            Ok(())
        }
    }
}

pub fn bed(root: &Path, addr: &str) -> Result<Bedding, BedError> {
    galeed::marks::mark(galeed::marks::Feature::A1);
    let (Some(idd), Some(led), Some(pap), Some(set)) = (
        places::identity_dir(root, addr),
        places::ledger_dir(root, addr),
        places::papers_dir(root, addr),
        places::settings_path(root, addr),
    ) else {
        return Err(BedError::BadAddr(addr.to_string()));
    };
    let mut b = Bedding::default();
    let born = crate::local::is_file(&places::format_path(&pap));
    crate::local::create_dir_all(&idd).map_err(|e| io_at("create directory", &idd, e))?;
    for (dir, rel) in [(&led, places::LEDGER), (&pap, places::PAPERS)] {
        if born && !crate::local::is_dir(dir) {
            return Err(BedError::Lost { at: rel.to_string() });
        }
    }
    if !crate::local::is_dir(&led) {
        crate::local::create_dir_all(&led).map_err(|e| io_at("create directory", &led, e))?;
        b.made.push(places::LEDGER.to_string());
    } else {
        b.kept.push(places::LEDGER.to_string());
    }
    let marker = format!("{}/{}", places::PAPERS, places::FORMAT);
    match write_format(&pap) {
        Ok(Marker::Made) => b.made.push(marker),
        Ok(Marker::Kept) => b.kept.push(marker),
        Err(e) if e.names.iter().any(|n| n == places::FORMAT) => {
            let found = crate::local::read(&places::format_path(&pap)).ok().and_then(|b| places::format_version_of(&b));
            return Err(BedError::BadVersion { at: marker, found });
        }
        Err(e) => return Err(io(e)),
    }
    put(&set, SETTINGS_TEMPLATE, places::SETTINGS, &mut b)?;
    Ok(b)
}


pub fn list(root: &Path) -> Vec<String> {
    if let Some(seats) = crate::local::seats(root) {
        return seats;
    }
    let mut out: Vec<String> = match crate::local::list(&root.join(places::IDENTITIES)) {
        Err(_) => return Vec::new(),
        Ok(rd) => rd.into_iter().filter(|c| c.dir && !c.raw).map(|c| c.name).filter(|n| places::is_addr(n)).collect(),
    };
    out.sort();
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    Made,
    Kept,
}

pub(crate) fn write_format(dir: &Path) -> Result<Marker, Trouble> {
    let p = places::format_path(dir);
    let unknown = |found: Option<u64>| Trouble { said: Some(format!("formatVersion {}", found.map_or("absent".to_string(), |v| v.to_string()))), ..Trouble::named(Code::Unreadable, places::FORMAT) };
    match crate::local::read(&p) {
        Ok(old) => match places::format_version_of(&old) {
            Some(v) if v == places::FORMAT_VERSION => Ok(Marker::Kept),
            found => Err(unknown(found)),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            crate::local::create_dir_all(dir).map_err(|e| Trouble::io("create directory", &e))?;
            crate::local::write(&p, &places::format_bytes()).map_err(|e| Trouble::io("write", &e))?;
            Ok(Marker::Made)
        }
        Err(e) => Err(Trouble::unreadable(places::FORMAT, e.to_string())),
    }
}

pub fn account_root(root: &Path, addr: &str, in_lineage: impl Fn(&str) -> bool) -> String {
    list(root).into_iter().find(|name| name != addr && in_lineage(name)).unwrap_or_else(|| addr.to_string())
}


pub fn record_keys(root: &Path, addr: &str) -> Vec<String> {
    let Some(p) = places::record_path(root, addr) else { return Vec::new() };
    let Some(Value::Arr(keys)) = crate::local::read(&p).ok().and_then(|b| galeed::json::read_open(&b)) else { return Vec::new() };
    keys.iter().filter_map(Value::as_str).filter(|k| places::is_addr(k)).map(str::to_string).collect()
}

pub fn keep_record(root: &Path, addr: &str, keys: &[String]) -> Result<(), String> {
    let p = places::record_path(root, addr).ok_or_else(|| addr.to_string())?;
    let bytes = galeed::json::canonical(&Value::Arr(keys.iter().map(|k| Value::Str(k.to_ascii_lowercase())).collect())).map_err(|t| t.name().to_string())?;
    crate::local::write(&p, &bytes).map_err(|e| e.to_string())
}

pub fn read_settings(root: &Path, addr: &str) -> Result<Value, BedError> {
    let Some(p) = places::settings_path(root, addr) else {
        return Err(BedError::BadAddr(addr.to_string()));
    };
    let b = crate::local::read(&p).map_err(io)?;
    match places::format_version_of(&b) {
        Some(v) if v == places::FORMAT_VERSION => {
            galeed::json::read_open(&b).ok_or_else(|| BedError::BadVersion { at: places::SETTINGS.to_string(), found: None })
        }
        found => Err(BedError::BadVersion { at: places::SETTINGS.to_string(), found }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-store-id-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    const A: &str = "0x1111111111111111111111111111111111111111";
    const B: &str = "0x2222222222222222222222222222222222222222";

    #[test]
    fn bedding_is_idempotent_and_two_identities_never_touch() {
        let root = tmpdir("bed");
        let first = bed(&root, A).unwrap();
        assert_eq!(first.made, vec!["ledger", "papers/format.json", "settings.json"]);
        assert!(first.kept.is_empty());
        let again = bed(&root, A).unwrap();
        assert!(again.made.is_empty() && again.kept.len() == 3, "再铺一次什么也不改");
        bed(&root, B).unwrap();
        fs::write(places::ledger_dir(&root, B).unwrap().join("x"), b"b").unwrap();
        assert!(!places::ledger_dir(&root, A).unwrap().join("x").exists(), "身份之间互相隔离");
        assert_eq!(read_settings(&root, A).unwrap().get("formatVersion"), Some(&Value::Int(1)));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bad_address_is_refused_and_an_unknown_version_is_never_upgraded() {
        let root = tmpdir("bed-bad");
        for bad in ["..", "0x11", "0X1111111111111111111111111111111111111111"] {
            assert_eq!(bed(&root, bad).unwrap_err().kind(), "bad-addr");
        }
        bed(&root, A).unwrap();
        let marker = places::format_path(&places::papers_dir(&root, A).unwrap());
        fs::write(&marker, br#"{"formatVersion":9}"#).unwrap();
        let e = bed(&root, A).unwrap_err();
        assert_eq!(e.kind(), "bad-version");
        assert_eq!(fs::read(&marker).unwrap(), br#"{"formatVersion":9}"#, "拒了就不改它");
        assert_eq!(read_settings(&root, "0x11").unwrap_err().kind(), "bad-addr");
        let _ = fs::remove_dir_all(&root);
    }
}
