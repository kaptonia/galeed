use crate::identity::BedError;
use crate::places;
use galeed::hexform;
use galeed::json::Value;
use std::path::Path;

pub const RETIRED_LABEL: &str = "label";
pub const PAYOUT: &str = "payout";
pub const ZIKARON_DIR: &str = "zikaronDir";
pub const ROUTER: &str = "router";
pub const RETIRED_ACCEPTED_TOKENS: &str = "acceptedTokens";
pub const RETIRED_DEFAULT_TOKEN: &str = "defaultToken";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub payout: Option<String>,
    pub zikaron_dir: Option<String>,
    pub router: Option<String>,
}

fn address_or_null(v: Option<&Value>, name: &'static str) -> Result<Option<String>, BedError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Str(s)) if hexform::is_hex20(s) => Ok(Some(s.clone())),
        Some(_) => Err(BedError::BadSettings(name)),
    }
}

pub fn view(v: &Value) -> Result<Settings, BedError> {
    if v.as_obj().is_none() {
        return Err(BedError::BadSettings(places::SETTINGS));
    }
    let payout = address_or_null(v.get(PAYOUT), PAYOUT)?;
    let zikaron_dir = match v.get(ZIKARON_DIR) {
        None | Some(Value::Null) => None,
        Some(Value::Str(d)) => Some(d.trim().to_string()).filter(|d| !d.is_empty()),
        Some(_) => return Err(BedError::BadSettings(ZIKARON_DIR)),
    };
    let router = address_or_null(v.get(ROUTER), ROUTER)?;
    Ok(Settings { payout, zikaron_dir, router })
}

fn addr_value(a: &Option<String>) -> Value {
    a.as_ref().map_or(Value::Null, |s| Value::Str(s.clone()))
}

pub fn face(s: &Settings) -> Value {
    Value::Obj(vec![
        (PAYOUT.to_string(), addr_value(&s.payout)),
        (ROUTER.to_string(), addr_value(&s.router)),
        (ZIKARON_DIR.to_string(), s.zikaron_dir.as_ref().map_or(Value::Null, |d| Value::Str(d.clone()))),
    ])
}

pub fn read(root: &Path, addr: &str) -> Result<Settings, BedError> {
    view(&crate::identity::read_settings(root, addr)?)
}

pub fn write(root: &Path, addr: &str, given: &Value) -> Result<Settings, BedError> {
    let _turn = crate::local::changing();
    let current = crate::identity::read_settings(root, addr)?;
    let s = view(given)?;
    let Value::Obj(mut members) = current else { return Err(BedError::BadSettings(places::SETTINGS)) };
    members.retain(|(k, _)| ![RETIRED_LABEL, PAYOUT, RETIRED_ACCEPTED_TOKENS, RETIRED_DEFAULT_TOKEN, ZIKARON_DIR, ROUTER].contains(&k.as_str()));
    if let Value::Obj(kept) = face(&s) {
        members.extend(kept);
    }
    let path = places::settings_path(root, addr).ok_or_else(|| BedError::BadAddr(addr.to_string()))?;
    let bytes = galeed::json::canonical(&Value::Obj(members)).map_err(|t| BedError::Io(t.name().to_string()))?;
    crate::local::write(&path, &bytes).map_err(|e| BedError::Io(e.to_string()))?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_keys_read_as_defaults_and_malformed_keys_are_refused() {
        assert!(matches!(view(&Value::Int(5)), Err(BedError::BadSettings(_))), "不是对象即形不合");
        assert!(!places::is_tmp_file(".gst-tmp-settings.json.part"), "由名派生的旧临时形不再是本箱的");
        let old = galeed::json::read_open(br#"{"formatVersion":1}"#).unwrap();
        let s = view(&old).unwrap();
        assert_eq!(s.payout, None);
        assert!(view(&galeed::json::read_open(br#"{"label":"old name"}"#).unwrap()).is_ok());
        let retired = galeed::json::read_open(br#"{"acceptedTokens":{"mode":"one","tokens":["0x1111111111111111111111111111111111111111"]}}"#).unwrap();
        assert!(view(&retired).is_ok());
        assert!(view(&galeed::json::read_open(br#"{"defaultToken":7}"#).unwrap()).is_ok());
        for bad in [r#"{"payout":"0xABC"}"#] {
            assert!(view(&galeed::json::read_open(bad.as_bytes()).unwrap()).is_err(), "{bad}");
        }
        let template = galeed::json::read_open(crate::identity::SETTINGS_TEMPLATE).unwrap();
        assert_eq!(face(&view(&template).unwrap()), face(&Settings { payout: None, zikaron_dir: None, router: None }), "模板里的两键就是默认");
        assert!([RETIRED_ACCEPTED_TOKENS, RETIRED_LABEL, RETIRED_DEFAULT_TOKEN].iter().all(|k| template.get(k).is_none()), "模板里没有退役的格");
    }
}
