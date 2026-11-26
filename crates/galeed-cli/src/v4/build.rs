use super::*;

pub struct Built {
    pub bytes: Vec<u8>,
    pub hash: [u8; 32],
    pub faults: Vec<ro::DecodeError>,
    pub reread: Option<ro::Roster>,
    pub doc: Value,
}

pub(super) fn decode_doc(doc: &Value, guild: &str) -> (Vec<u8>, [u8; 32], Result<ro::Roster, ro::DecodeError>) {
    let (bytes, written) = match json::canonical(doc) {
        Ok(b) => (b, true),
        Err(_) => (Vec::new(), false),
    };
    let hash = cryptox::keccak256(&bytes);
    let p = ro::Publication::of(guild, 0, 0, &bytes);
    let decoded = match ro::decode(&p) {
        _ if !written => Err(ro::DecodeError::Json),
        Ok(ro::Doc::Roster(r)) => Ok(r),
        Ok(_) => Err(ro::DecodeError::Kind),
        Err(e) => Err(e),
    };
    (bytes, hash, decoded)
}
pub(super) fn optional_member(e: ro::DecodeError) -> Option<&'static str> {
    match e {
        ro::DecodeError::RosterBench => Some(ro::key::BENCH),
        _ => None,
    }
}

pub fn built_of(doc: &Value, guild: &str) -> Built {
    let (bytes, hash, first) = decode_doc(doc, guild);
    let mut faults = Vec::new();
    let mut current = doc.clone();
    let mut answer = first;
    let reread = loop {
        match answer {
            Ok(r) => break Some(r),
            Err(e) => {
                faults.push(e);
                match (optional_member(e), &mut current) {
                    (Some(k), Value::Obj(m)) if !faults[..faults.len() - 1].contains(&e) => {
                        m.retain(|(name, _)| name != k);
                        answer = decode_doc(&current, guild).2;
                    }
                    _ => break None,
                }
            }
        }
    };
    Built { bytes, hash, faults, reread, doc: doc.clone() }
}

pub(super) fn check_of_token(e: ro::DecodeError) -> Option<&'static str> {
    match e {
        ro::DecodeError::RosterGuild => Some(n::K_GUILD),
        ro::DecodeError::RosterChain => Some(n::RD_CHAIN_ID),
        ro::DecodeError::RosterJudges => Some(n::K_JUDGES),
        ro::DecodeError::RosterBench => Some(n::K_BENCH),
        _ => None,
    }
}

pub(super) const CHECKS: [&str; 5] = [n::R_ROUNDTRIP, n::K_GUILD, n::RD_CHAIN_ID, n::K_JUDGES, n::K_BENCH];

pub(super) fn build_checks(b: &Built, guild: &str, chain: u64) -> Vec<(&'static str, Value)> {
    checks_face(b, guild, chain)
}

fn unique_judges(r: &ro::Roster) -> bool {
    let mut j = r.judges.clone();
    j.sort();
    j.dedup();
    j.len() == r.judges.len()
}


pub(super) fn checks_face(b: &Built, guild: &str, chain: u64) -> Vec<(&'static str, Value)> {
    let failed: Vec<&str> = b.faults.iter().filter_map(|e| check_of_token(*e)).collect();
    let judged = |r: &ro::Roster, k: &str| -> bool {
        match k {
            n::K_GUILD => r.guild == guild,
            n::RD_CHAIN_ID => r.chain_id == chain,
            n::K_JUDGES => unique_judges(r),
            _ => true,
        }
    };
    CHECKS
        .iter()
        .map(|k| {
            let v = if *k == n::R_ROUNDTRIP {
                Value::Bool(b.faults.is_empty())
            } else if failed.contains(k) {
                Value::Bool(false)
            } else {
                b.reread.as_ref().map_or(Value::Null, |r| Value::Bool(judged(r, k)))
            };
            (*k, v)
        })
        .collect()
}

pub(super) fn checks_ok(checks: &[(&str, Value)]) -> bool {
    checks.iter().all(|(_, v)| *v == Value::Bool(true))
}

pub(super) fn checks_value(checks: Vec<(&str, Value)>) -> Value {
    Value::Obj(checks.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub(super) fn token_of(b: &Built) -> Value {
    b.faults.first().map_or(Value::Null, |e| cmd::s(e.name()))
}

const ROSTER_TABLE: [&str; 6] = ro::ROSTER_TABLE;

fn element_addr(e: &Value) -> Option<&str> {
    e.as_str().or_else(|| e.get(ro::key::ADDR).and_then(Value::as_str))
}

fn element_back(edited: &Value, base: &[Value]) -> Value {
    let Some(addr) = element_addr(edited) else { return edited.clone() };
    let Some(old) = base.iter().find(|b| element_addr(b) == Some(addr)) else { return edited.clone() };
    match (edited, old) {
        (Value::Str(_), Value::Obj(_)) => old.clone(),
        (Value::Obj(m), Value::Obj(o)) => Value::Obj(m.iter().cloned().chain(o.iter().filter(|(k, _)| !m.iter().any(|(e, _)| e == k)).cloned()).collect()),
        _ => edited.clone(),
    }
}

pub fn carried_back(base: Option<&Value>, edited: &Value) -> Value {
    let (Some(Value::Obj(b)), Value::Obj(e)) = (base, edited) else { return edited.clone() };
    let base_list = |k: &str, of: &[(String, Value)]| match of.iter().find(|(n, _)| n == k).map(|(_, v)| v) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let mut out: Vec<(String, Value)> = Vec::new();
    for (k, v) in e {
        let v = match (k.as_str(), v) {
            (ro::key::JUDGES, Value::Arr(a)) => Value::Arr(a.iter().map(|x| element_back(x, &base_list(ro::key::JUDGES, b))).collect()),
            (ro::key::BENCH, Value::Obj(bench)) => {
                let old = match b.iter().find(|(n, _)| n == ro::key::BENCH).map(|(_, v)| v) {
                    Some(Value::Obj(o)) => o.clone(),
                    _ => Vec::new(),
                };
                let mut m: Vec<(String, Value)> = bench
                    .iter()
                    .map(|(bk, bv)| match (bk.as_str(), bv) {
                        (ro::key::VERIFIERS, Value::Arr(a)) => (bk.clone(), Value::Arr(a.iter().map(|x| element_back(x, &base_list(ro::key::VERIFIERS, &old))).collect())),
                        _ => (bk.clone(), bv.clone()),
                    })
                    .collect();
                m.extend(old.into_iter().filter(|(ok, _)| !bench.iter().any(|(bk, _)| bk == ok)));
                Value::Obj(m)
            }
            _ => v.clone(),
        };
        out.push((k.clone(), v));
    }
    out.extend(b.iter().filter(|(k, _)| !ROSTER_TABLE.contains(&k.as_str()) && !e.iter().any(|(ek, _)| ek == k)).cloned());
    Value::Obj(out)
}


pub(super) fn failing_values(doc: &Value, checks: &[(&'static str, Value)]) -> Value {
    let failed = |k: &str| checks.iter().any(|(c, v)| *c == k && *v == Value::Bool(false));
    let mut m: Vec<(String, Value)> = Vec::new();
    for (cell, member) in [(n::K_GUILD, ro::key::GUILD), (n::RD_CHAIN_ID, ro::key::CHAIN_ID), (n::K_BENCH, ro::key::BENCH)] {
        if failed(cell) {
            m.push((cell.to_string(), doc.get(member).cloned().unwrap_or(Value::Null)));
        }
    }
    if failed(n::K_JUDGES) {
        let elements = match doc.get(ro::key::JUDGES) {
            Some(Value::Arr(a)) => a.clone(),
            other => vec![other.cloned().unwrap_or(Value::Null)],
        };
        let mut seen: Vec<&str> = Vec::new();
        let mut bad: Vec<Value> = Vec::new();
        for e in &elements {
            match element_addr(e).filter(|a| hexform::is_hex20(a)) {
                None => bad.push(e.clone()),
                Some(a) if seen.contains(&a) => bad.push(e.clone()),
                Some(a) => seen.push(a),
            }
        }
        m.push((n::K_JUDGES.to_string(), Value::Arr(bad)));
    }
    Value::Obj(m)
}



pub(crate) fn build(o: &Opts) -> Verb {
    let edited = cmd::read_json(o.req(n::O_DOC)?)?;
    let base = match o.get(n::O_BASE) {
        Some(b) => Some(json::read_open(&cmd::read(b)?).ok_or_else(|| Misuse::flag(n::O_BASE, crate::out::Said::NotJson))?),
        None => None,
    };
    let doc = carried_back(base.as_ref(), &edited);
    let guild = cmd::address(o.req(n::O_GUILD)?)?;
    let chain = cmd::chain(&o)?;
    let b = built_of(&doc, &guild);
    let (face, ok) = build_face(&b, &guild, chain);
    if ok {
        if let Some(out) = o.get(n::O_OUT) {
            cmd::write(out, &cmd::canon(&build_file(&b))?)?;
        }
    }
    Ok(face)
}

pub fn build_face(b: &Built, guild: &str, chain: u64) -> (Value, bool) {
    let checks = build_checks(b, guild, chain);
    let ok = checks_ok(&checks);
    let mut members = vec![
        (n::K_BYTES, Value::Int(b.bytes.len() as u64)),
        (n::K_CHECKS, checks_value(checks.clone())),
        (n::K_OK, Value::Bool(ok)),
        (n::K_TOKEN, token_of(b)),
        (n::K_WORD, cmd::s(&hexform::encode(&b.hash))),
    ];
    if !ok {
        members.push((n::K_VALUES, failing_values(&b.doc, &checks)));
    }
    let face = cmd::obj(members);
    if ok {
        (face, ok)
    } else {
        (cmd::refusing(face, crate::codes::Reason::Entry, None), ok)
    }
}

pub fn build_file(b: &Built) -> Value {
    cmd::obj(vec![(n::K_DOC_BYTES, Value::Str(hexform::encode(&b.bytes))), (n::K_WORD, cmd::s(&hexform::encode(&b.hash)))])
}

pub(super) fn read_build(o: &Opts, guild: &str) -> Result<Built, Misuse> {
    let v = cmd::read_json(o.req(n::O_BUILD)?)?;
    let bytes = str_at(&v, n::K_DOC_BYTES).and_then(deployment::code_bytes).ok_or_else(|| Misuse::flag(n::O_BUILD, crate::out::Said::NotShape))?;
    let doc = json::read_open(&bytes).ok_or_else(|| Misuse::flag(n::O_BUILD, crate::out::Said::NotJson))?;
    Ok(built_of(&doc, guild))
}

#[cfg(test)]
mod build_tests {
    use super::*;

    #[test]
    fn a_refused_build_names_the_values_that_failed() {
        let a = "0x00000000000000000000000000000000000000a1";
        let doc = Value::Obj(vec![
            ("chainId".into(), Value::Int(1)),
            ("judges".into(), Value::Arr(vec![Value::Str(a.into()), Value::Obj(vec![("addr".into(), Value::Str(a.into()))]), Value::Str("0xABC".into())])),
        ]);
        let checks = vec![(n::RD_CHAIN_ID, Value::Bool(false)), (n::K_JUDGES, Value::Bool(false)), (n::K_GUILD, Value::Bool(true))];
        let v = failing_values(&doc, &checks);
        assert_eq!(v.get(n::RD_CHAIN_ID), Some(&Value::Int(1)));
        let judges = json::canonical_text(v.get(n::K_JUDGES).unwrap());
        assert!(judges.contains("\"addr\"") && judges.contains("0xABC"), "重复的对象元素与不合形的那一枚都点名:{judges}");
        assert!(v.get(n::K_GUILD).is_none(), "过了的格不说");
    }
}
