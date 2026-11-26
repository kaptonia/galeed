use crate::fault::{Fault, Known};
use crate::home::{Home, Slot};
use galeed::json::{self, Value};

pub const ANCHORED_FILE: &str = galeed_seal::lastaudit::FILE;

pub const STALE_SECS: u64 = 24 * 3600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anchored {
    pub rows: Vec<(String, (u64, String))>,
    pub at: u64,
    pub whole: bool,
}

impl Anchored {
    pub fn has(&self, id: &str) -> bool {
        self.rows.iter().any(|(x, _)| x.eq_ignore_ascii_case(id))
    }
}


pub fn stale(at: u64, now: u64) -> bool {
    now < at || now - at > STALE_SECS
}

fn str_of(v: &Value, k: &str) -> Option<String> {
    match v {
        Value::Obj(m) => m.iter().find(|(x, _)| x == k).and_then(|(_, v)| match v {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        }),
        _ => None,
    }
}

fn int_of(v: &Value, k: &str) -> Option<u64> {
    match v {
        Value::Obj(m) => m.iter().find(|(x, _)| x == k).and_then(|(_, v)| match v {
            Value::Int(n) => Some(*n),
            _ => None,
        }),
        _ => None,
    }
}

fn arr_of<'a>(v: &'a Value, k: &str) -> Option<&'a Vec<Value>> {
    match v {
        Value::Obj(m) => m.iter().find(|(x, _)| x == k).and_then(|(_, v)| match v {
            Value::Arr(a) => Some(a),
            _ => None,
        }),
        _ => None,
    }
}

pub fn save_anchored(home: &Home, rows: &[(String, (u64, String))], at: u64, whole: bool) -> Result<(), Fault> {
    let arr: Vec<Value> = rows
        .iter()
        .map(|(id, (chain, tx))| {
            Value::Obj(vec![
                ("chain".to_string(), Value::Int(*chain)),
                ("id".to_string(), Value::Str(id.clone())),
                ("tx".to_string(), Value::Str(tx.clone())),
            ])
        })
        .collect();
    let v = Value::Obj(vec![("anchored".to_string(), Value::Arr(arr)), ("at".to_string(), Value::Int(at)), ("whole".to_string(), Value::Bool(whole))]);
    crate::local::put(&home.dir(Slot::Settings), ANCHORED_FILE, crate::local::Doc::LastAudit, &json::canon_bytes(&v))
}

pub fn load_anchored(home: &Home) -> Result<Option<Anchored>, Fault> {
    let p = home.dir(Slot::Settings).join(ANCHORED_FILE);
    let Some(bytes) = crate::local::read(&p, crate::local::Doc::LastAudit)? else { return Ok(None) };
    let v = json::parse(&bytes).map_err(|t| Fault::known(Known::SettingsShape, format!("{}: {t:?}", p.display())))?;
    let (Some(rows), Some(at)) = (arr_of(&v, "anchored"), int_of(&v, "at")) else {
        return Err(Fault::known(Known::SettingsShape, p.display().to_string()));
    };
    let mut out = Vec::new();
    for r in rows {
        let (Some(id), Some(chain), Some(tx)) = (str_of(r, "id"), int_of(r, "chain"), str_of(r, "tx")) else {
            return Err(Fault::known(Known::SettingsShape, p.display().to_string()));
        };
        out.push((id, (chain, tx)));
    }
    let whole = match &v {
        Value::Obj(m) => m.iter().any(|(k, x)| k == "whole" && *x == Value::Bool(true)),
        _ => false,
    };
    Ok(Some(Anchored { rows: out, at, whole }))
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
