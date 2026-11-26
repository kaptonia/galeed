use super::*;

pub fn reckoned(judges: &[ro::Row]) -> Vec<(&ro::Row, &ro::Identity)> {
    reckoning(judges).0
}

pub fn reckoning(judges: &[ro::Row]) -> (Vec<(&ro::Row, &ro::Identity)>, Vec<Value>) {
    let mut out: Vec<(&ro::Row, &ro::Identity)> = Vec::new();
    let mut excluded = Vec::new();
    for row in judges {
        let id = &row.walk;
        if out.iter().any(|(_, seen)| seen.final_addr == id.final_addr) {
            excluded.push(cmd::obj(vec![(n::R_FINAL, cmd::s(&id.final_addr)), (n::R_LISTED, cmd::s(&row.listed)), (n::K_WHY, cmd::s(n::EXCLUDE_SAME_FINAL))]));
        } else {
            out.push((row, id));
        }
    }
    (out, excluded)
}


pub(super) fn member_body(pile: &[Vec<u8>], given: Option<&Value>) -> Value {
    if let Some(b) = given {
        return b.clone();
    }
    pile.iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let seq = match e.value.get(envelope::KEYS[3]) {
                Some(Value::Int(x)) => *x,
                _ => 0,
            };
            e.body_of_type(galeed::body::AMANAH).cloned().map(|b| (seq, b))
        })
        .filter(|(_, b)| crate::v3::track_of(b) == n::TRACK_PERSONAL)
        .max_by_key(|(seq, _)| *seq)
        .map(|(_, b)| b)
        .unwrap_or(Value::Null)
}



#[cfg(test)]
mod reckoned_tests {
    use super::*;

    fn row(listed: &str, walked_to: &str) -> ro::Row {
        let walk = ro::Identity { final_addr: walked_to.to_string(), trail: Vec::new(), attempts: Vec::new() };
        ro::Row { listed: listed.to_string(), walk, keys: vec![listed.to_string()], named: None }
    }

    #[test]
    fn two_rows_walking_to_one_final_address_are_reckoned_once() {
        let (old, new, other) = ("0x".to_string() + &"1".repeat(40), "0x".to_string() + &"2".repeat(40), "0x".to_string() + &"3".repeat(40));
        let judges = vec![row(&old, &new), row(&new, &new), row(&other, &other), row(&other, &other)];
        let got: Vec<(String, String)> = reckoned(&judges).into_iter().map(|(r, id)| (r.listed.clone(), id.final_addr.clone())).collect();
        assert_eq!(got, vec![(old.clone(), new.clone()), (other.clone(), other.clone())]);
        let (_, excluded) = reckoning(&judges);
        let why: Vec<(String, String)> = excluded.iter().map(|x| (str_at(x, n::R_LISTED).unwrap_or_default().to_string(), str_at(x, n::K_WHY).unwrap_or_default().to_string())).collect();
        assert_eq!(why, vec![(new.clone(), n::EXCLUDE_SAME_FINAL.to_string()), (other.clone(), n::EXCLUDE_SAME_FINAL.to_string())]);
    }
}

pub fn member_set(logs: &ro::Logs, chain: u64, guild: &str) -> Result<(Vec<String>, Vec<Value>), String> {
    let g = ro::guild_of(logs, chain, &lower(guild)).map_err(|e| e.name().to_string())?;
    let (rows, excluded) = reckoning(&g.judges);
    Ok((rows.iter().map(|(_, id)| id.final_addr.clone()).collect(), excluded))
}

pub fn roster_logs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str, from: u64) -> Result<ro::Logs, Value> {
    let (mut logs, _) = identity_logs(net, eps, chain, registry, from, &[lower(guild)])?;
    let listed: Vec<String> = ro::guild_of(&logs, chain, &lower(guild)).map(|g| g.judges.iter().map(|r| lower(&r.listed)).collect()).unwrap_or_default();
    let (more, _) = identity_logs(net, eps, chain, registry, from, &listed)?;
    merge(&mut logs, more);
    Ok(logs)
}
