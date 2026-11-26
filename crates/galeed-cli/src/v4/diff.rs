use super::*;

pub fn diff_of(new: &Built, logs: &ro::Logs, guild: &str) -> (Value, Option<String>) {
    let standing = logs.candidate_of(guild, ro::Kind::Roster);
    let current = standing.and_then(|p| match ro::decode(p) {
        Ok(ro::Doc::Roster(r)) => Some(r),
        _ => None,
    });
    let new_roster = new.faults.is_empty().then_some(new.reread.as_ref()).flatten();
    (diff_rosters(current.as_ref(), new_roster), standing.map(|p| lower(&p.word)))
}

pub fn diff_rosters(current: Option<&ro::Roster>, new_roster: Option<&ro::Roster>) -> Value {
    let empty: Vec<String> = Vec::new();
    let new_judges = new_roster.map_or(&empty, |r| &r.judges);
    let cur_judges = current.map_or(&empty, |r| &r.judges);
    let added: Vec<String> = new_judges.iter().filter(|j| !cur_judges.contains(j)).cloned().collect();
    let removed: Vec<String> = cur_judges.iter().filter(|j| !new_judges.contains(j)).cloned().collect();
    let field = |f: fn(&ro::Roster) -> Value| -> bool { new_roster.map(f) != current.map(f) };
    let changed: Vec<Value> = [
        (n::K_BENCH, field(|r| r.bench.clone().unwrap_or(Value::Null))),
    ]
    .into_iter()
    .filter(|(_, c)| *c)
    .map(|(k, _)| cmd::s(k))
    .collect();
    cmd::obj(vec![(n::K_ADDED, strs(&added)), (n::K_CHANGED, Value::Arr(changed)), (n::K_REMOVED, strs(&removed))])
}

pub fn receipt_of(new: &Built, diff: &Value, current: &Option<String>) -> Value {
    cmd::obj(vec![
        (n::K_BUILT, cmd::s(&hexform::encode(&new.hash))),
        (n::K_CURRENT, current.clone().map_or(Value::Null, Value::Str)),
        (n::K_DIFF, json::canonical(diff).map_or(Value::Null, |b| cmd::s(&hexform::encode(&cryptox::sha256(&b))))),
    ])
}

pub(crate) fn diff_verb(o: &Opts) -> Verb {
    let guild = cmd::address(o.req(n::O_GUILD)?)?;
    let new = read_build(o, &guild)?;
    let logs = logs::file(o)?;
    let (diff, current) = diff_of(&new, &logs, &guild);
    let receipt = receipt_of(&new, &diff, &current);
    if let Some(out) = o.get(n::O_RECEIPT_OUT) {
        cmd::write(out, &cmd::canon(&receipt)?)?;
    }
    Ok(cmd::obj(vec![(n::K_DIFF, diff), (n::K_RECEIPT, receipt)]))
}

pub(super) fn receipt_matches(given: &Value, now: &Value) -> bool {
    matches!((json::canonical(given), json::canonical(now)), (Ok(a), Ok(b)) if a == b)
}

