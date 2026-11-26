use galeed::audit::{self, Input, Record, Verdict};
use galeed::json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untested {
    pub hash: String,
    pub bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Structure {
    Clean,
    Broken,
    Prove(BTreeSet<String>),
}

pub fn always(bytes: &[u8]) -> bool {
    audit::signed_of(bytes).is_some_and(|s| s.hands_off || s.seq == 0)
}

pub fn structure(f: &Input, untested: &[Untested]) -> Structure {
    let carrying: Vec<(&str, &[u8])> = untested.iter().filter_map(|u| u.bytes.as_deref().map(|b| (u.hash.as_str(), b))).collect();
    let first: BTreeSet<String> = carrying.iter().filter(|(_, b)| always(b)).map(|(h, _)| h.to_string()).collect();
    if !first.is_empty() {
        return Structure::Prove(first);
    }
    let own = audit::audit(f);
    if audit::broken_chain(&own) {
        return Structure::Broken;
    }
    let lineage = audit::lineage_of(f);
    let ledger: BTreeSet<String> = anchored_ids(&own);
    let mut suspect: BTreeSet<String> = BTreeSet::new();
    let mut added: BTreeMap<String, (&[u8], audit::Signed)> = BTreeMap::new();
    for (hash, b) in &carrying {
        if ledger.contains(*hash) || added.contains_key(*hash) {
            continue;
        }
        match audit::signed_of(b) {
            Some(s) if lineage.contains(&s.judge) => {
                added.insert(hash.to_string(), (b, s));
            }
            _ => {
                suspect.insert(hash.to_string());
            }
        }
    }
    if !suspect.is_empty() {
        return Structure::Prove(suspect);
    }
    if added.is_empty() {
        return Structure::Clean;
    }
    let Some(wide) = widened(f, &added) else { return Structure::Prove(added.keys().cloned().collect()) };
    let report = audit::audit(&wide);
    if !audit::broken_chain(&report) {
        return Structure::Clean;
    }
    let seq_of = |h: &str| added.get(h).map(|(_, s)| s.seq);
    let mut prove: BTreeSet<String> = BTreeSet::new();
    let up_to = |p: u64, prove: &mut BTreeSet<String>| {
        for (h, (_, s)) in &added {
            if s.seq <= p {
                prove.insert(h.clone());
            }
        }
    };
    for f in findings(&report).into_iter().filter(|f| f.hard) {
        match f.name.as_str() {
            audit::EQUIVOCATION | audit::ROOT_MISMATCH => {
                for id in [&f.entry_id, &f.second] {
                    if seq_of(id).is_some() {
                        prove.insert(id.clone());
                    }
                }
            }
            audit::PREV_MISMATCH => {
                for (h, (_, s)) in &added {
                    if s.seq == f.position || s.seq + 1 == f.position {
                        prove.insert(h.clone());
                    }
                }
            }
            audit::AUTHORITY_MISMATCH => up_to(f.position, &mut prove),
            _ => {}
        }
    }
    if prove.is_empty() {
        prove = added.keys().cloned().collect();
    }
    Structure::Prove(prove)
}

pub fn later_on_line(f: &Input, untested: &[Untested], id: &str) -> BTreeSet<String> {
    let lineage = audit::lineage_of(f);
    let own = audit::audit(f);
    let ledger = anchored_ids(&own);
    let mut prev_of: BTreeMap<String, Option<String>> = BTreeMap::new();
    for b in audit::carried(f) {
        let hash = galeed::hexform::encode(&galeed::cryptox::sha256(b));
        if ledger.contains(&hash) {
            prev_of.insert(hash, prev(b));
        }
    }
    for u in untested {
        if let Some(b) = u.bytes.as_deref() {
            if audit::signed_of(b).is_some_and(|s| lineage.contains(&s.judge)) {
                prev_of.insert(u.hash.clone(), prev(b));
            }
        }
    }
    let mut later: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, p) in &prev_of {
        if let Some(p) = p {
            later.entry(p.as_str()).or_default().push(id.as_str());
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut todo: Vec<&str> = vec![id];
    while let Some(at) = todo.pop() {
        if seen.insert(at.to_string()) {
            todo.extend(later.get(at).into_iter().flatten().copied());
        }
    }
    seen
}

fn prev(b: &[u8]) -> Option<String> {
    galeed::envelope::accept(b).ok().and_then(|e| e.value.get(galeed::envelope::KEYS[4]).and_then(Value::as_str).map(str::to_string))
}

fn anchored_ids(report: &Value) -> BTreeSet<String> {
    match report.get("anchored") {
        Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get("entry_id").and_then(Value::as_str).map(str::to_string)).collect(),
        _ => BTreeSet::new(),
    }
}

struct Row {
    name: String,
    position: u64,
    entry_id: String,
    second: String,
    hard: bool,
}

fn findings(report: &Value) -> Vec<Row> {
    let Some(Value::Arr(rows)) = report.get("findings") else { return Vec::new() };
    rows.iter()
        .map(|r| {
            let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            Row {
                name: s("name"),
                position: match r.get("position") {
                    Some(Value::Int(p)) => *p,
                    _ => 0,
                },
                entry_id: s("entry_id"),
                second: s("b"),
                hard: r.get("hard") == Some(&Value::Bool(true)),
            }
        })
        .collect()
}

fn widened(f: &Input, added: &BTreeMap<String, (&[u8], audit::Signed)>) -> Option<Input> {
    let signed: Vec<(u64, Option<audit::Signed>)> = f.anchors.iter().map(|r| (r.block_timestamp, r.entry.as_deref().and_then(audit::signed_of))).collect();
    let retire = audit::retirements_of(signed.iter().map(|(at, s)| (*at, s.as_ref())));
    let chain = f.anchors.first().map_or(0, |r| r.chain_id);
    let mut anchors = f.anchors.clone();
    for (hash, (b, s)) in added {
        if audit::has_retired(&retire, &s.judge, 0, Some(s)) {
            return None;
        }
        let tx = galeed::hexform::encode(&galeed::cryptox::sha256(format!("galeed-scan/fast/{hash}").as_bytes()));
        anchors.push(Record { chain_id: chain, block_number: 0, block_timestamp: 0, tx, sender: s.judge.clone(), hash: hash.clone(), verdict: Verdict::Counted, entry: Some(b.to_vec()) });
    }
    Some(Input { root: f.root.clone(), anchors, basis: f.basis.clone() })
}
