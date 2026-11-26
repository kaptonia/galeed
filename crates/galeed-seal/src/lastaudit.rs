use galeed::json::Value;

pub const FILE: &str = "last-audit.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anchored {
    pub rows: Vec<(String, (u64, String))>,
    pub at: u64,
    pub whole: bool,
}

pub fn parse(plain: &[u8]) -> Result<Anchored, String> {
    let v = galeed::json::parse(plain).map_err(|t| format!("{t:?}"))?;
    let (Some(Value::Arr(rows)), Some(Value::Int(at))) = (v.member("anchored"), v.member("at")) else {
        return Err("shape".to_string());
    };
    let mut out = Vec::new();
    for r in rows {
        match (r.member("id"), r.member("chain"), r.member("tx")) {
            (Some(Value::Str(id)), Some(Value::Int(chain)), Some(Value::Str(tx))) => out.push((id.clone(), (*chain, tx.clone()))),
            _ => return Err("row".to_string()),
        }
    }
    let whole = matches!(v.member("whole"), Some(Value::Bool(true)));
    Ok(Anchored { rows: out, at: *at, whole })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desks_last_audit_reads_back_and_an_older_file_without_whole_reads_as_not_whole() {
        let row = r#"{"chain":31337,"id":"ab","tx":"0x01"}"#;
        let now = format!(r#"{{"anchored":[{row}],"at":7,"whole":true}}"#);
        assert_eq!(parse(now.as_bytes()), Ok(Anchored { rows: vec![("ab".into(), (31337, "0x01".into()))], at: 7, whole: true }));
        let older = format!(r#"{{"anchored":[{row}],"at":7}}"#);
        assert_eq!(parse(older.as_bytes()).map(|a| a.whole), Ok(false));
        assert!(parse(br#"{"anchored":[{"id":"ab"}],"at":7}"#).is_err());
        assert!(parse(b"not json").is_err());
    }
}
