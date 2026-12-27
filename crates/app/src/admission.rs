use galeed::json::{self, Value};
use galeed_chain::endpoints::Endpoints;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_cli::v4;
use galeed_roster as ro;
use std::path::{Path, PathBuf};


pub const DIR: &str = galeed_store::places::fixed::ADMISSION;
pub const ROSTER_MEMBER: &str = "admissionReviews";
pub const STALE: &str = "admission-stale";
pub const FOREIGN: &str = "admission-ledger-foreign";
pub const NOT_AUDITED: &str = "admission-not-audited";
pub const DOC_UNREAD: &str = "admission-doc-unread";
pub const REFUSALS: [&str; 4] = [STALE, FOREIGN, NOT_AUDITED, DOC_UNREAD];

pub mod key {
    pub const CANDIDATE: &str = "candidate";
    pub const LINEAGE: &str = "lineage";
    pub const FINAL: &str = "final";
    pub const TRAIL: &str = "trail";
    pub const ATTEMPTS: &str = "attempts";
    pub const KEYS: &str = "keys";
    pub const PENDING: &str = "pending";
    pub const CODE_NOW: &str = "codeNow";
    pub const HAS_CODE: &str = "hasCode";
    pub const ADDRESS: &str = "address";
    pub const VOID: &str = "void";
    pub const FROM_BLOCK: &str = "fromBlock";
    pub const TO_BLOCK: &str = "toBlock";
    pub const HASHES: &str = "hashes";
    pub const POINTER: &str = "pointer";
    pub const SOURCE: &str = "source";
    pub const BASIS: &str = "basis";
    pub const DECLARED: &str = "declared";
    pub const DIFF: &str = "diffs";
    pub const LABEL: &str = "label";
    pub const REPORT: &str = "report";
    pub const AMANAH: &str = "amanahHistory";
    pub const VENUES: &str = "venues";
    pub const LAPSES: &str = "lapses";
    pub const SEATS: &str = "seats";
    pub const CONCLUSION: &str = "conclusion";
    pub const GUILD: &str = "guild";
    pub const AT: &str = "at";
    pub const VERSION: &str = "version";
    pub const TEXT: &str = "textSha256";
    pub const TRACK: &str = "track";
    pub const CHAIN: &str = "chainId";
    pub const BLOCK: &str = "blockNumber";
    pub const LOG_INDEX: &str = "logIndex";
    pub const TO: &str = "to";
}

#[derive(Clone, Debug, Default)]
pub struct Case {
    pub candidate: String,
    pub logs: Option<ro::Logs>,
    pub lineage: Option<Value>,
    pub keys: Vec<String>,
    pub code_now: Vec<(String, Option<bool>)>,
    pub docs: Vec<Value>,
    pub ledger: Option<(Vec<Vec<u8>>, String)>,
    pub basis: Option<Value>,
    pub declared: Option<Value>,
    pub report: Option<Value>,
    pub lapses: Option<v4::MemberSeats>,
    pub conclusion: String,
    pub file: Option<Value>,
    pub hash: Option<String>,
    pub says: Option<String>,
    pub latest: Option<u64>,
    pub resolved: String,
    pub registry: String,
    pub asked: Vec<String>,
    pub no_ledger: bool,
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(m: Vec<(&str, Value)>) -> Value {
    let mut m: Vec<(String, Value)> = m.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

fn strs(v: &[String]) -> Value {
    Value::Arr(v.iter().map(|x| s(x)).collect())
}

fn canon(a: &str) -> String {
    crate::amanah::canon_addr(a)
}

pub fn resolve_on(net: &Net, eps: &Endpoints, chain: u64, registry: &str, candidate: &str) -> Result<(ro::Logs, Value), String> {
    let candidate = canon(candidate);
    let (logs, _) = v4::identity_logs(net, eps, chain, &canon(registry), 0, std::slice::from_ref(&candidate)).map_err(|face| crate::publish::says_of(&face))?;
    galeed::marks::mark(galeed::marks::Feature::G8);
    Ok((logs.clone(), lineage_face(&logs, &candidate)))
}

pub fn lineage_face(logs: &ro::Logs, candidate: &str) -> Value {
    let attempt = |a: &ro::Attempt| obj(vec![(key::BLOCK, Value::Int(a.block_number)), (key::LOG_INDEX, Value::Int(a.log_index)), (key::TO, s(&a.to))]);
    let book = ro::Book::of(logs);
    let id = book.identity(candidate);
    let pending = book.pending(&id.final_addr).map(|d| d.to.clone());
    obj(vec![
        (key::ATTEMPTS, Value::Arr(id.attempts.iter().map(attempt).collect())),
        (key::CANDIDATE, s(candidate)),
        (key::FINAL, s(&id.final_addr)),
        (key::KEYS, strs(&book.record_keys(candidate))),
        (key::PENDING, pending.map_or(Value::Null, Value::Str)),
        (key::TRAIL, strs(&id.trail)),
    ])
}

pub fn lineage_keys(lineage: &Value, ledger_lineage: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |a: &str| {
        let a = canon(a);
        if galeed::hexform::is_hex20(&a) && !out.contains(&a) {
            out.push(a);
        }
    };
    for k in [key::CANDIDATE, key::FINAL] {
        if let Some(a) = lineage.get(k).and_then(Value::as_str) {
            push(a);
        }
    }
    for k in [key::TRAIL, key::KEYS] {
        if let Some(Value::Arr(t)) = lineage.get(k) {
            for a in t.iter().filter_map(Value::as_str) {
                push(a);
            }
        }
    }
    for a in ledger_lineage {
        push(a);
    }
    out.sort();
    out
}


pub fn seen(c: &Case) -> Option<crate::roster::Seen> {
    let l = c.lineage.as_ref()?;
    let text = |k: &str| l.get(k).and_then(Value::as_str).map(str::to_string);
    let trail = match l.get(key::TRAIL) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let final_addr = text(key::FINAL).unwrap_or_else(|| c.candidate.clone());
    let code = galeed_cli::v4::code_state(c.code_now.iter().find(|(k, _)| k.eq_ignore_ascii_case(&final_addr)).map(|(_, h)| *h));
    let pending = text(key::PENDING);
    let attempts = match l.get(key::ATTEMPTS) {
        Some(Value::Arr(a)) => a.len().saturating_sub(usize::from(pending.is_some())),
        _ => 0,
    };
    let keys = match l.get(key::KEYS) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    Some(crate::roster::Seen { listed: crate::roster::written_address(&c.candidate), final_addr, trail, pending, attempts, keys, code })
}

pub fn code_now(net: &Net, eps: &Endpoints, chain: u64, keys: &[String]) -> Vec<(String, Option<bool>)> {
    keys.iter().map(|k| (k.clone(), v4::code_at(net, eps, chain, k).ok())).collect()
}

pub fn void_rows(report: &Value, code_now: &[(String, Option<bool>)]) -> Vec<Value> {
    let _ = code_now;
    group_rows(report.get(key::VOID))
}


fn group_rows(rows: Option<&Value>) -> Vec<Value> {
    let mut by: Vec<(String, u64, u64, Vec<String>)> = Vec::new();
    if let Some(Value::Arr(a)) = rows {
        for r in a {
            let sender = r.get("sender").and_then(Value::as_str).map(canon).unwrap_or_default();
            let block = match r.get(key::BLOCK) {
                Some(Value::Int(b)) => *b,
                _ => 0,
            };
            let hash = r.get("hash").and_then(Value::as_str).unwrap_or_default().to_string();
            match by.iter_mut().find(|(w, ..)| *w == sender) {
                Some((_, lo, hi, hs)) => {
                    *lo = (*lo).min(block);
                    *hi = (*hi).max(block);
                    hs.push(hash);
                }
                None => by.push((sender, block, block, vec![hash])),
            }
        }
    }
    by.into_iter().map(|(w, lo, hi, hs)| obj(vec![(key::ADDRESS, s(&w)), (key::FROM_BLOCK, Value::Int(lo)), (key::HASHES, strs(&hs)), (key::TO_BLOCK, Value::Int(hi))])).collect()
}

pub fn docs_of(logs: &ro::Logs, keys: &[String]) -> Result<Vec<Value>, String> {
    let mut pubs: Vec<&ro::Publication> = logs.publications.iter().filter(|p| keys.contains(&canon(&p.emitter))).collect();
    pubs.sort_by_key(|p| (p.block_number, p.log_index));
    let mut docs = Vec::new();
    let mut latest_reads = true;
    for p in pubs.into_iter().filter(|p| ro::of_kind(p, ro::Kind::Judge)) {
        match galeed_cli::logs::published(p).map(|(_, _, v)| v).filter(|v| v.get(n::J_KIND).and_then(Value::as_str) == Some(n::KIND_JUDGE_DOC)) {
            Some(v) => {
                docs.push(v);
                latest_reads = true;
            }
            None => latest_reads = false,
        }
    }
    if latest_reads {
        Ok(docs)
    } else {
        Err(DOC_UNREAD.to_string())
    }
}

pub fn basis_diffs(used: &Value, declared: Option<&Value>) -> Vec<Value> {
    let segments = |b: Option<&Value>| -> Vec<Value> {
        match b.and_then(|x| x.get(galeed::audit::BASIS_CHAINS)) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        }
    };
    let (u, d) = (segments(Some(used)), segments(declared));
    let chain = |seg: &Value| seg.get(key::CHAIN).cloned().unwrap_or(Value::Null);
    let mut rows: Vec<(Value, Vec<u8>, Value)> = u
        .iter()
        .filter(|seg| !d.contains(seg))
        .map(|seg| (chain(seg), galeed::json::canonical_text(seg).into_bytes(), obj(vec![(key::CHAIN, chain(seg)), (key::DECLARED, Value::Null), (key::BASIS, seg.clone())])))
        .chain(d.iter().filter(|seg| !u.contains(seg)).map(|seg| (chain(seg), galeed::json::canonical_text(seg).into_bytes(), obj(vec![(key::CHAIN, chain(seg)), (key::DECLARED, seg.clone()), (key::BASIS, Value::Null)]))))
        .collect();
    rows.sort_by(|a, b| {
        let id = |v: &Value| match v {
            Value::Int(n) => *n,
            _ => u64::MAX,
        };
        (id(&a.0), &a.1).cmp(&(id(&b.0), &b.1))
    });
    rows.into_iter().map(|(_, _, row)| row).collect()
}

pub fn amanah_history(ledger: &[Vec<u8>]) -> (Vec<Value>, Value) {
    let entries: Vec<Value> = ledger.iter().filter_map(|b| galeed::envelope::accept(b).ok()).filter_map(|e| e.body_of_type(galeed::body::AMANAH).cloned()).collect();
    let rows = entries
        .iter()
        .map(|b| {
            obj(vec![
                (key::TEXT, b.get(n::B_TEXT_SHA256).cloned().unwrap_or(Value::Null)),
                (key::TRACK, b.get(n::B_TRACK).and_then(|t| t.get(n::T_KIND)).cloned().unwrap_or_else(|| s(n::TRACK_PERSONAL))),
                (key::VERSION, b.get(n::B_VERSION).cloned().unwrap_or(Value::Null)),
            ])
        })
        .collect();
    let latest = entries.iter().rev().find(|b| galeed_cli::v3::track_of(b) == n::TRACK_PERSONAL).cloned().unwrap_or(Value::Null);
    let venues = obj(vec![
        (crate::amanah::member::VENUES, latest.get(crate::amanah::member::VENUES).cloned().unwrap_or(Value::Arr(Vec::new()))),
        (crate::amanah::member::STANDARDS, latest.get(crate::amanah::member::STANDARDS).cloned().unwrap_or(Value::Arr(Vec::new()))),
    ]);
    (rows, venues)
}

pub fn review_file(c: &Case, guild: &str, at: u64) -> Value {
    let (history, venues) = c.ledger.as_ref().map(|(d, _)| amanah_history(d)).unwrap_or((Vec::new(), Value::Null));
    let codes = Value::Arr(c.code_now.iter().map(|(k, h)| obj(vec![(key::ADDRESS, s(k)), (key::HAS_CODE, h.map_or(Value::Null, Value::Bool))])).collect());
    let report = c.report.clone().unwrap_or(Value::Null);
    let face = obj(vec![
        (key::AMANAH, Value::Arr(history)),
        (key::AT, Value::Int(at)),
        (key::BASIS, c.basis.clone().unwrap_or(Value::Null)),
        (key::CANDIDATE, s(&c.candidate)),
        (key::CODE_NOW, codes),
        (key::CONCLUSION, s(&c.conclusion)),
        (key::DECLARED, c.declared.clone().unwrap_or(Value::Null)),
        (key::DIFF, Value::Arr(c.basis.as_ref().map(|b| basis_diffs(b, c.declared.as_ref())).unwrap_or_default())),
        (key::GUILD, s(&canon(guild))),
        (key::KEYS, strs(&c.keys)),
        (key::LABEL, report.get(key::LABEL).cloned().unwrap_or(Value::Null)),
        (key::LAPSES, c.lapses.map_or(Value::Null, |x| Value::Int(x.lapses))),
        (key::REPORT, report.clone()),
        (key::SEATS, c.lapses.map_or(Value::Null, |x| Value::Int(x.seats))),
        (key::SOURCE, c.ledger.as_ref().map_or(Value::Null, |(_, root)| s(root))),
        (key::LINEAGE, c.lineage.clone().unwrap_or(Value::Null)),
        (key::VENUES, venues),
        (key::VOID, Value::Arr(void_rows(&report, &c.code_now))),
    ]);
    c.lapses.into_iter().flat_map(v4::MemberSeats::quotes).fold(face, |f, (k, n)| galeed_cli::cmd::with(f, k, Value::Int(n)))
}

pub fn review_hash(file: &Value) -> String {
    json::canonical(file).map_or_else(|t| t.name().to_string(), |b| galeed::hexform::encode(&galeed::cryptox::sha256(&b)))
}


fn review_path(data: &Path, guild: &str, candidate: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &canon(guild)).map(|p| p.join(DIR).join(crate::roster::leaf(&canon(candidate))))
}

pub fn write_review(data: &Path, guild: &str, file: &Value) -> Result<String, String> {
    let candidate = file.get(key::CANDIDATE).and_then(Value::as_str).unwrap_or_default();
    let path = review_path(data, guild, candidate).ok_or_else(|| guild.to_string())?;
    if let Some(parent) = path.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    galeed_store::local::write(&path, &json::canonical(file).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())?;
    galeed::marks::mark(galeed::marks::Feature::G8);
    Ok(review_hash(file))
}

pub fn carry(draft: &mut crate::roster::Draft, c: &Case) -> Result<(), String> {
    let (Some(file), Some(hash)) = (&c.file, &c.hash) else { return Err(STALE.to_string()) };
    let candidate = file.get(key::CANDIDATE).and_then(Value::as_str).ok_or_else(|| STALE.to_string())?;
    carry_review(draft, candidate, hash);
    Ok(())
}

pub fn carry_review(draft: &mut crate::roster::Draft, candidate: &str, hash: &str) {
    let mut table: Vec<(String, Value)> = match draft.carried.iter().find(|(k, _)| k == ROSTER_MEMBER).map(|(_, v)| v.clone()) {
        Some(Value::Obj(m)) => m,
        _ => Vec::new(),
    };
    table.retain(|(k, _)| *k != canon(candidate));
    table.push((canon(candidate), s(hash)));
    table.sort_by(|a, b| a.0.cmp(&b.0));
    draft.carried.retain(|(k, _)| k != ROSTER_MEMBER);
    draft.carried.push((ROSTER_MEMBER.to_string(), Value::Obj(table)));
    galeed::marks::mark(galeed::marks::Feature::G8);
}

fn fresh(c: &Case) -> Result<(), String> {
    if c.resolved.is_empty() || c.resolved != canon(&c.candidate) {
        return Err(STALE.to_string());
    }
    Ok(())
}

pub fn step_resolve(c: &mut Case, line: &crate::publish::Line, chain: u64, registry: &str) -> Result<(), String> {
    let (net, eps) = line.open(chain)?;
    step_resolve_on(c, &net, &eps, chain, registry)
}

pub fn step_resolve_on(c: &mut Case, net: &Net, eps: &Endpoints, chain: u64, registry: &str) -> Result<(), String> {
    let (net, eps) = (net, eps.clone());
    *c = Case { candidate: c.candidate.clone(), conclusion: c.conclusion.clone(), ..Case::default() };
    let (logs, face) = resolve_on(net, &eps, chain, registry, &c.candidate)?;
    resolved_into(c, registry, logs, face, |keys| code_now(net, &eps, chain, keys))
}

pub fn step_resolve_with(c: &mut Case, net: &Net, eps: &Endpoints, chain: u64, registry: &str, logs: &ro::Logs) -> Result<(), String> {
    *c = Case { candidate: c.candidate.clone(), conclusion: c.conclusion.clone(), ..Case::default() };
    let candidate = canon(&c.candidate);
    galeed::marks::mark(galeed::marks::Feature::G8);
    let face = lineage_face(logs, &candidate);
    resolved_into(c, registry, logs.clone(), face, |keys| code_now(net, eps, chain, keys))
}

pub fn resolve_all_on(net: &Net, eps: &Endpoints, chain: u64, registry: &str, candidates: &[String]) -> Result<ro::Logs, String> {
    let all: Vec<String> = candidates.iter().map(|a| canon(a)).collect();
    v4::identity_logs(net, eps, chain, &canon(registry), 0, &all).map(|(logs, _)| logs).map_err(|face| crate::publish::says_of(&face))
}

pub fn lineage_keys_of(logs: &ro::Logs, candidate: &str) -> Vec<String> {
    lineage_keys(&lineage_face(logs, &canon(candidate)), &[])
}

fn resolved_into(c: &mut Case, registry: &str, logs: ro::Logs, face: Value, code_at: impl FnOnce(&[String]) -> Vec<(String, Option<bool>)>) -> Result<(), String> {
    let keys = lineage_keys(&face, &[]);
    let docs = docs_of(&logs, &keys)?;
    let code_now = code_at(&keys);
    c.resolved = canon(&c.candidate);
    c.registry = canon(registry);
    c.asked = keys.clone();
    c.keys = keys;
    c.code_now = code_now;
    c.docs = docs;
    c.lineage = Some(face);
    c.logs = Some(logs);
    Ok(())
}

pub fn step_audit(c: &mut Case, line: &crate::publish::Line, chain: u64, by: v4::Whole) -> Result<(), String> {
    let (net, eps) = line.open(chain)?;
    step_audit_on(c, &net, &eps, chain, by)
}

pub fn step_audit_on(c: &mut Case, net: &Net, eps: &Endpoints, chain: u64, by: v4::Whole) -> Result<(), String> {
    fresh(c)?;
    (c.ledger, c.basis, c.declared, c.report, c.lapses, c.file, c.hash) = (None, None, None, None, None, None, None);
    let logs = c.logs.clone().unwrap_or_default();
    let listed = canon(&c.candidate);
    let id = ro::resolve_identity(&logs, &listed);
    let m = match v4::member_ledger(net, &logs, chain, &c.registry, &listed, &id, by) {
        Ok(Ok(m)) => m,
        Ok(Err(face)) => return Err(crate::roster::reason_of(&face)),
        Err(e) => return Err(e.text()),
    };
    let lineage: Vec<String> = m.lineage.iter().cloned().collect();
    if !lineage.iter().chain(std::iter::once(&m.root)).any(|k| c.keys.contains(&canon(k))) {
        return Err(FOREIGN.to_string());
    }
    if let Some(l) = &c.lineage {
        let keys = lineage_keys(l, &lineage);
        if keys.iter().any(|k| !c.asked.contains(k)) {
            let (got, _) = v4::registry_logs(net, eps, chain, &c.registry, &keys, 0).map_err(|face| crate::roster::reason_of(&face))?;
            let mut more = c.logs.clone().unwrap_or_default();
            v4::merge(&mut more, got);
            c.docs = docs_of(&more, &keys)?;
            c.logs = Some(more);
            c.asked = keys.clone();
        }
        c.code_now = code_now(net, eps, chain, &keys);
        c.keys = keys;
    }
    c.declared = c.docs.last().and_then(galeed_cli::basisgen::doc_basis);
    let venues: Vec<String> = galeed_cli::basisgen::SeatMaterial::of(&m.root, &m.entries).venues.get(&chain).cloned().unwrap_or_default().into_iter().collect();
    c.lapses = galeed_cli::v4::member_seats(net, eps, chain, &c.keys, &venues, &galeed_cli::v7::versions_of(&m.entries), &logs);
    c.basis = Some(m.basis);
    c.report = Some(m.report);
    c.ledger = Some((m.entries, m.root));
    galeed::marks::mark(galeed::marks::Feature::G8);
    Ok(())
}

pub fn step_entries_fast(c: &mut Case, net: &Net, eps: &Endpoints, chain: u64) -> Result<(), String> {
    fresh(c)?;
    (c.ledger, c.basis, c.declared, c.report, c.lapses, c.file, c.hash) = (None, None, None, None, None, None, None);
    c.no_ledger = false;
    let logs = c.logs.clone().unwrap_or_default();
    let listed = canon(&c.candidate);
    let id = ro::resolve_identity(&logs, &listed);
    let f = match v4::member_fast(net, &logs, chain, &c.registry, &listed, &id, std::rc::Rc::new(|_: &str, _: Option<&[u8]>| false)) {
        Ok(Ok(f)) => f,
        Ok(Err(face)) => {
            c.no_ledger = v4::no_lineage(&face);
            return Err(crate::roster::reason_of(&face));
        }
        Err(e) => return Err(e.text()),
    };
    let lineage: Vec<String> = f.ledger.lineage.iter().cloned().collect();
    if !lineage.iter().chain(std::iter::once(&f.ledger.root)).any(|k| c.keys.contains(&canon(k))) {
        return Err(FOREIGN.to_string());
    }
    if let Some(l) = &c.lineage {
        let keys = lineage_keys(l, &lineage);
        if keys.iter().any(|k| !c.asked.contains(k)) {
            let (got, _) = v4::registry_logs(net, eps, chain, &c.registry, &keys, 0).map_err(|face| crate::roster::reason_of(&face))?;
            let mut more = c.logs.clone().unwrap_or_default();
            v4::merge(&mut more, got);
            c.docs = docs_of(&more, &keys)?;
            c.logs = Some(more);
            c.asked = keys.clone();
        }
        c.code_now = code_now(net, eps, chain, &keys);
        c.keys = keys;
    }
    c.declared = c.docs.last().and_then(galeed_cli::basisgen::doc_basis);
    let seen = f.seen();
    let venues: Vec<String> = galeed_cli::basisgen::SeatMaterial::of(&f.ledger.root, &seen).venues.get(&chain).cloned().unwrap_or_default().into_iter().collect();
    c.lapses = galeed_cli::v4::member_seats(net, eps, chain, &c.keys, &venues, &galeed_cli::v7::versions_of(&seen), &logs);
    c.latest = match v4::member_latest(net, &logs, chain, &c.registry, &listed, &id, &f) {
        Ok(Ok(t)) => t,
        Ok(Err(face)) => return Err(crate::roster::reason_of(&face)),
        Err(e) => return Err(e.text()),
    };
    c.basis = Some(f.ledger.basis);
    c.ledger = Some((seen, f.ledger.root));
    Ok(())
}

pub fn step_file(c: &mut Case, data: &std::path::Path, guild: &str, now: u64) -> Result<(), String> {
    fresh(c)?;
    if c.report.is_none() {
        return Err(NOT_AUDITED.to_string());
    }
    let file = review_file(c, guild, now);
    let hash = write_review(data, guild, &file)?;
    c.file = Some(file);
    c.hash = Some(hash);
    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;

    fn anchor(sender: &str, block: u64, hash: &str) -> Value {
        obj(vec![("sender", s(sender)), (key::BLOCK, Value::Int(block)), ("hash", s(hash))])
    }

    #[test]
    fn the_latest_judge_document_that_does_not_read_lets_no_older_one_stand_in() {
        let (judge, root) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let entry = format!("0x{}", "ee".repeat(32));
        let basis = json::read_open(format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":9,"registries":["{root}"],"senders":["{judge}"]}}]}}"#).as_bytes()).unwrap();
        let doc = galeed_cli::v3::judge_doc(judge, 7, &entry, root, basis, &galeed_cli::v3::Card::default()).unwrap();
        let logs = |later: &[u8]| {
            let mut l = ro::Logs::default();
            l.publications.push(ro::Publication::of(judge, 1, 0, &doc));
            l.publications.push(ro::Publication::of(judge, 2, 0, later));
            l
        };
        let keys = vec![judge.to_string()];
        assert_eq!(docs_of(&logs(b"not json"), &keys), Err(DOC_UNREAD.to_string()), "读不成的一份是各类");
        assert_eq!(docs_of(&logs(br#"{"kind":"galeed.judge/1"}"#), &keys), Err(DOC_UNREAD.to_string()), "判官类而读不成");
        let succ = format!(r#"{{"chainId":1,"from":"{judge}","issued":1,"kind":"galeed.succession/1","to":"{root}"}}"#);
        assert_eq!(docs_of(&logs(succ.as_bytes()), &keys).map(|d| d.len()), Ok(1), "他类不顶,也不挡");
    }

    #[test]
    fn a_refused_resolution_leaves_the_case_unresolved_and_the_audit_stale() {
        let (cand, reg) = ("0x1111111111111111111111111111111111111111", "0x5fbdb2315678afecb367f032d93f642f64180aa3");
        let mut logs = ro::Logs::default();
        logs.publications.push(ro::Publication::of(cand, 2, 0, b"not json"));
        let face = obj(vec![(key::CANDIDATE, s(cand)), (key::FINAL, s(cand))]);
        let mut c = Case { candidate: cand.to_string(), ..Case::default() };
        assert_eq!(resolved_into(&mut c, reg, logs, face, |_| Vec::new()), Err(DOC_UNREAD.to_string()));
        assert!(c.resolved.is_empty() && c.logs.is_none() && c.lineage.is_none(), "拒了即一格不写");
        let dir = std::env::temp_dir().join(format!("galeed-admission-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        std::fs::write(&file, r#"{"rpc":{"rpc-1":[],"rpc-2":[]}}"#).unwrap();
        let args: Vec<std::ffi::OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(std::ffi::OsString::from).collect();
        let (net, eps) = crate::publish::net_with(&args, 1).unwrap();
        assert_eq!(step_audit_on(&mut c, &net, &eps, 1, v4::Whole::Audit), Err(STALE.to_string()), "审计照新案拒");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn void_rows_group_the_judged_anchors_by_sender_and_never_the_whole_key() {
        let k = "0xe1ab8145f7e55dc933d51a18c793f901a3a0b276";
        let j = "0xe57bfe9f44b819898f47bf37e5af72a0783e1141";
        let report = obj(vec![(key::VOID, Value::Arr(vec![anchor(k, 12, "0xaa"), anchor(j, 9, "0xcc"), anchor(&k.to_uppercase().replace("0X", "0x"), 7, "0xbb")]))]);
        let code = vec![(k.to_string(), Some(true)), (j.to_string(), Some(false))];
        let rows = void_rows(&report, &code);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get(key::ADDRESS).and_then(Value::as_str), Some(k));
        assert_eq!(rows[0].get(key::FROM_BLOCK), Some(&Value::Int(7)));
        assert_eq!(rows[0].get(key::TO_BLOCK), Some(&Value::Int(12)));
        assert_eq!(rows[0].get(key::HASHES), Some(&strs(&["0xaa".to_string(), "0xbb".to_string()])));
        assert_eq!(rows[1].get(key::FROM_BLOCK), Some(&Value::Int(9)));
        assert!(void_rows(&obj(vec![(key::VOID, Value::Arr(vec![]))]), &code).is_empty());
    }
}
