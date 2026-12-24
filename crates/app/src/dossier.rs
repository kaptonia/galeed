use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub const BODY_DOSSIER: &str = "dossierHash";
pub mod bundle {
    pub const CASE_ID: &str = "caseId";
    pub const SEAT: &str = "seat";
    pub const EVIDENCE: &str = "evidence";
    pub const DRAFT_SHA256: &str = "draftSha256";
    pub const NOTES: &str = "notes";
    pub const TIMELINE: &str = "timeline";
    pub const AT: &str = "at";
    pub const WHAT: &str = "what";
}

pub const RETENTION_DAYS: &str = "retentionDays";
pub const RETENTION_IMMEDIATE: &str = "retentionImmediate";
pub const DAY_SECONDS: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCheck {
    pub name: String,
    pub kit: bool,
    pub produced: bool,
    pub sha256: Option<String>,
}

pub fn disk_path(name: &str) -> Option<String> {
    galeed_store::places::package_rel(name).then(|| name.to_string())
}


pub fn dossier_name(name: &str) -> Option<String> {
    disk_path(name)?;
    let flat = escaped(name);
    let flat = if flat == crate::verdict::MANIFEST_FILE { format!("%{:02X}{}", flat.as_bytes()[0], &flat[1..]) } else { flat };
    Some(if flat.len() <= DOSSIER_NAME_CAP { flat } else { format!("%h-{}", galeed::hexform::encode(&galeed::cryptox::sha256(name.as_bytes())).trim_start_matches("0x")) })
}

fn escaped(name: &str) -> String {
    name.replace('%', "%25").replace('/', "%2F")
}


const DOSSIER_NAME_CAP: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Pack,
    Dossier,
}

impl Layout {
    pub fn place(self, name: &str) -> Option<String> {
        match self {
            Layout::Pack => disk_path(name),
            Layout::Dossier => dossier_name(name),
        }
    }
}

pub fn kit_prefix() -> Option<String> {
    galeed::literals::by_use(galeed::literals::USE_KIT_PREFIX)
}

pub fn is_kit(name: &str) -> bool {
    kit_prefix().is_some_and(|p| name.starts_with(p.as_str()))
}

const SOURCES_FILE: &str = galeed_store::places::fixed::PACK_SOURCES;
const SOURCE_FROM: &str = "from";

fn sources_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(SOURCES_FILE))
}

pub fn record_source(data: &Path, addr: &str, case_id: &str, manifest: &str, from: &Path) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = sources_path(data, addr).ok_or_else(|| addr.to_string())?;
    let mut rows: Vec<Value> = match crate::kept::load(Some(&path))? {
        Some(v) => match v.get(ROWS_KEY) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    };
    rows.retain(|r| !(r.get(BOOK_CASE).and_then(Value::as_str) == Some(case_id) && r.get(BOOK_MANIFEST).and_then(Value::as_str) == Some(manifest)));
    rows.push(Value::Obj(vec![
        (BOOK_CASE.to_string(), Value::Str(case_id.to_string())),
        (SOURCE_FROM.to_string(), Value::Str(from.display().to_string())),
        (BOOK_MANIFEST.to_string(), Value::Str(manifest.to_string())),
    ]));
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(ROWS_KEY.to_string(), Value::Arr(rows))]))
}

pub fn kit_source(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Option<Result<PathBuf, PathBuf>> {
    let v = crate::kept::load(sources_path(data, addr).as_deref()).ok()??;
    let Some(Value::Arr(rows)) = v.get(ROWS_KEY) else { return None };
    let from = rows.iter().find(|r| r.get(BOOK_CASE).and_then(Value::as_str) == Some(case_id) && r.get(BOOK_MANIFEST).and_then(Value::as_str) == Some(manifest))?.get(SOURCE_FROM)?.as_str()?;
    let dir = Path::new(from).join(disk_path(kit_prefix()?.trim_end_matches('/'))?);
    Some(if dir.join(galeed_cli::zikaron::kit_manifest()).is_file() { Ok(dir) } else { Err(dir) })
}

pub fn files_produced(files: &[galeed_evidence::FileItem], at: &Path, layout: Layout) -> Vec<FileCheck> {
    files
        .iter()
        .map(|f| {
            let read = layout.place(f.name()).and_then(|rel| galeed_store::local::read(&at.join(rel)).ok());
            let sha256 = read.as_ref().map(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b)));
            let produced = read.as_ref().zip(sha256.as_ref()).is_some_and(|(b, h)| b.len() as u64 == f.bytes() && *h == f.sha256().to_ascii_lowercase());
            FileCheck { name: f.name().to_string(), kit: is_kit(f.name()), produced, sha256 }
        })
        .collect()
}


pub fn all_produced(rows: &[FileCheck]) -> bool {
    !rows.is_empty() && rows.iter().all(|r| r.produced)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub at: u64,
    pub what: String,
}

pub fn assemble(case_id: &str, seat: u64, evidence: &[String], draft_md: &str, notes: &[String], timeline: &[Moment]) -> Result<Vec<u8>, galeed::token::Token> {
    let mut line = timeline.to_vec();
    line.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.what.cmp(&b.what)));
    json::canonical(&Value::Obj(vec![
        (bundle::CASE_ID.to_string(), Value::Str(case_id.to_string())),
        (bundle::DRAFT_SHA256.to_string(), Value::Str(galeed::hexform::encode(&galeed::cryptox::sha256(draft_md.as_bytes())))),
        (bundle::EVIDENCE.to_string(), Value::Arr(evidence.iter().map(|m| Value::Str(m.clone())).collect())),
        (bundle::NOTES.to_string(), Value::Arr(notes.iter().map(|n| Value::Str(n.clone())).collect())),
        (bundle::SEAT.to_string(), Value::Int(seat)),
        (
            bundle::TIMELINE.to_string(),
            Value::Arr(line.iter().map(|m| Value::Obj(vec![(bundle::AT.to_string(), Value::Int(m.at)), (bundle::WHAT.to_string(), Value::Str(m.what.clone()))])).collect()),
        ),
    ]))
}


pub fn dispatch_papers(data: &Path, addr: &str, rows: &[crate::ledger::Row], case_id: &str) -> (Vec<String>, Vec<Moment>) {
    let mut notes = Vec::new();
    let mut line = Vec::new();
    for r in rows.iter().filter(|r| r.kind == galeed_papers::literals::DISPATCH) {
        let [_s, _t, _j, _q, _p, k_body, _g] = galeed::envelope::KEYS;
        let Some(body) = galeed::json::read_open(&r.bytes).as_ref().and_then(|v| v.get(k_body).cloned()) else { continue };
        let here = body.get(galeed_cli::names::B_SUBJECT_REF).and_then(|x| x.get(galeed_cli::names::B_ID)).and_then(Value::as_str).unwrap_or_default();
        if !here.eq_ignore_ascii_case(case_id) {
            continue;
        }
        let Some(note) = body.get(NOTE_HASH).and_then(Value::as_str) else { continue };
        notes.push(note.to_string());
        for (k, at) in note_moments(data, addr, note) {
            line.push(Moment { at, what: format!("{k}{}{note}", crate::lang::DETAIL_JOIN) });
        }
    }
    (notes, line)
}

pub fn note_doc(data: &Path, addr: &str, note_hash: &str) -> Option<Value> {
    note_bytes(data, addr, note_hash).as_deref().and_then(galeed::json::read_open)
}

pub fn case_verifiers(data: &Path, addr: &str, rows: &[crate::ledger::Row], case_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for note in dispatch_papers(data, addr, rows, case_id).0 {
        let Some(v) = note_doc(data, addr, &note).and_then(|d| d.get(galeed_cli::names::D_VERIFIER).and_then(Value::as_str).map(crate::amanah::canon_addr)) else { continue };
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

fn note_moments(data: &Path, addr: &str, note_hash: &str) -> Vec<(&'static str, u64)> {
    let Some(doc) = note_doc(data, addr, note_hash) else { return Vec::new() };
    [galeed_cli::names::D_ISSUED, galeed_cli::names::D_DEADLINE]
        .into_iter()
        .filter_map(|k| match doc.get(k) {
            Some(Value::Int(x)) => Some((k, *x)),
            _ => None,
        })
        .collect()
}


pub const NOTE_HASH: &str = galeed_cli::names::D_NOTE_HASH;

pub fn bundle_hash(bytes: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(bytes))
}

pub fn due_on(body: &Value, anchored_at: u64) -> Option<u64> {
    if body.get(RETENTION_IMMEDIATE) == Some(&Value::Bool(true)) {
        return Some(anchored_at);
    }
    match body.get(RETENTION_DAYS) {
        Some(Value::Int(d)) => Some(anchored_at.saturating_add(d.saturating_mul(DAY_SECONDS))),
        _ => None,
    }
}


pub fn rule_of(body: &Value) -> String {
    if body.get(RETENTION_IMMEDIATE) == Some(&Value::Bool(true)) {
        return "immediate".to_string();
    }
    match body.get(RETENTION_DAYS) {
        Some(Value::Int(d)) => format!("days:{d}"),
        _ => "none".to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub case_id: String,
    pub manifest: String,
    pub at: PathBuf,
    pub due: u64,
}

const BOOK_FILE: &str = galeed_store::places::fixed::DOSSIER_BOOK;
const BOOK_CASE: &str = "case";
const BOOK_MANIFEST: &str = "manifest";
const BOOK_AT: &str = "at";
const BOOK_CURRENT: &str = "current";

pub fn keep_current(data: &Path, addr: &str, case_id: &str, manifest: &str, current: &[(String, String)]) -> Result<(), String> {
    change_book(data, addr, |rows| {
        if let Some(Value::Obj(m)) = rows.iter_mut().find(|r| row_is(r, case_id, manifest)) {
            put(m, BOOK_CURRENT, current_of(current));
        }
    })
}

fn current_of(current: &[(String, String)]) -> Value {
    let mut by_note: Vec<(String, Value)> = current.iter().map(|(n, c)| (n.to_ascii_lowercase(), Value::Str(c.to_ascii_lowercase()))).collect();
    by_note.sort_by(|a, b| a.0.cmp(&b.0));
    by_note.dedup_by(|a, b| a.0 == b.0);
    Value::Obj(by_note)
}

fn row_is(r: &Value, case_id: &str, manifest: &str) -> bool {
    r.get(BOOK_CASE).and_then(Value::as_str) == Some(case_id) && r.get(BOOK_MANIFEST).and_then(Value::as_str) == Some(manifest)
}

fn put(m: &mut Vec<(String, Value)>, key: &str, v: Value) {
    m.retain(|(k, _)| k != key);
    m.push((key.to_string(), v));
    m.sort_by(|a, b| a.0.cmp(&b.0));
}

const BOOK_TRIES: usize = 24;

pub fn change_book(data: &Path, addr: &str, mut f: impl FnMut(&mut Vec<Value>)) -> Result<(), String> {
    let path = book_path(data, addr).ok_or_else(|| addr.to_string())?;
    if let Some(parent) = path.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut rest = 1u64;
    for _ in 0..BOOK_TRIES {
        let seen = galeed_store::local::read_opt(&path).map_err(|e| crate::kept::said_of(&e))?;
        let mut top: Vec<(String, Value)> = match seen.as_deref().map(json::read_open) {
            None => Vec::new(),
            Some(Some(Value::Obj(m))) => m,
            Some(_) => return Err(crate::kept::UNREADABLE.to_string()),
        };
        let mut rows = match top.iter().find(|(k, _)| k == ROWS_KEY) {
            Some((_, Value::Arr(a))) => a.clone(),
            _ => Vec::new(),
        };
        f(&mut rows);
        put(&mut top, ROWS_KEY, Value::Arr(rows));
        let bytes = json::canonical(&Value::Obj(top)).map_err(|t| t.name().to_string())?;
        match galeed_store::local::write_onto(&path, seen.as_deref(), &bytes) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::AlreadyExists) => {
                std::thread::sleep(std::time::Duration::from_millis(rest));
                rest = (rest * 2).min(64);
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(crate::kept::UNREADABLE.to_string())
}

pub fn currents_kept(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Vec<(String, String)> {
    let Ok(Some(v)) = crate::kept::load(book_path(data, addr).as_deref()) else { return Vec::new() };
    let Some(Value::Arr(rows)) = v.get(ROWS_KEY) else { return Vec::new() };
    match rows.iter().find(|r| r.get(BOOK_CASE).and_then(Value::as_str) == Some(case_id) && r.get(BOOK_MANIFEST).and_then(Value::as_str) == Some(manifest)).and_then(|r| r.get(BOOK_CURRENT)) {
        Some(Value::Obj(m)) => m.iter().filter_map(|(n, c)| c.as_str().map(|c| (n.clone(), c.to_string()))).collect(),
        _ => Vec::new(),
    }
}

pub fn current_kept(data: &Path, addr: &str, case_id: &str, manifest: &str, note_hash: &str) -> Option<String> {
    currents_kept(data, addr, case_id, manifest).into_iter().find(|(n, _)| n.eq_ignore_ascii_case(note_hash)).map(|(_, c)| c)
}

pub fn note_bytes(data: &Path, addr: &str, note_hash: &str) -> Option<Vec<u8>> {
    galeed_store::local::read(&galeed_cli::papers::note_path(data, addr, note_hash)?).ok()
}

fn book_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(BOOK_FILE))
}

pub fn writes(data: &Path, addr: &str) -> u64 {
    book_path(data, addr).map_or(0, |p| crate::kept::writes_of(&p))
}

pub fn registered(data: &Path, addr: &str) -> Vec<(String, String, u64)> {
    let Ok(Some(v)) = crate::kept::load(book_path(data, addr).as_deref()) else { return Vec::new() };
    let Some(Value::Arr(rows)) = v.get(ROWS_KEY) else { return Vec::new() };
    rows.iter()
        .filter_map(|r| {
            let at = match r.get(BOOK_AT) {
                Some(Value::Int(n)) => *n,
                _ => return None,
            };
            Some((r.get(BOOK_CASE)?.as_str()?.to_string(), r.get(BOOK_MANIFEST)?.as_str()?.to_string(), at))
        })
        .collect()
}

fn book_row(case_id: &str, manifest: &str, at: u64) -> Value {
    Value::Obj(vec![(BOOK_AT.to_string(), Value::Int(at)), (BOOK_CASE.to_string(), Value::Str(case_id.to_string())), (BOOK_MANIFEST.to_string(), Value::Str(manifest.to_string()))])
}

fn registers(rows: &mut Vec<Value>, row: Value) {
    rows.push(row);
}


pub fn register(data: &Path, addr: &str, case_id: &str, manifest: &str, at: u64) -> Result<(), String> {
    change_book(data, addr, |rows| {
        rows.retain(|r| !row_is(r, case_id, manifest));
        registers(rows, book_row(case_id, manifest, at));
    })
}

const BOOK_BY: &str = "by";
const BOOK_REFUSED: &str = "refused";

pub fn refused(data: &Path, addr: &str, case_id: &str, manifest: &str, said: &str) -> Result<(), String> {
    change_book(data, addr, |rows| {
        if let Some(Value::Obj(m)) = rows.iter_mut().find(|r| row_is(r, case_id, manifest)) {
            put(m, BOOK_REFUSED, Value::Str(said.to_string()));
        }
    })
}

pub fn unregister(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Result<bool, String> {
    let mut gone = false;
    change_book(data, addr, |rows| {
        let before = rows.len();
        rows.retain(|r| !row_is(r, case_id, manifest));
        gone = rows.len() < before;
    })?;
    Ok(gone)
}

pub fn landed(data: &Path, addr: &str, case_id: &str, manifest: &str, by: Option<&str>, at: u64) -> Result<(), String> {
    change_book(data, addr, |rows| {
        let was = rows.iter().position(|r| row_is(r, case_id, manifest)).map(|i| rows.remove(i));
        let kept = |k: &str| was.as_ref().and_then(|w| w.get(k)).cloned();
        let mut row = book_row(case_id, manifest, at);
        if let Value::Obj(m) = &mut row {
            if let Some(c) = kept(BOOK_CURRENT).filter(|c| matches!(c, Value::Obj(x) if !x.is_empty())) {
                put(m, BOOK_CURRENT, c);
            }
            if let Some(b) = by.map(|b| Value::Str(b.to_ascii_lowercase())).or_else(|| kept(BOOK_BY)) {
                put(m, BOOK_BY, b);
            }
        }
        registers(rows, row);
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    pub case: String,
    pub manifest: String,
    pub at: u64,
    pub by: Option<String>,
    pub refused: Option<String>,
}

pub fn registered_by(data: &Path, addr: &str) -> Vec<Registered> {
    let Ok(Some(v)) = crate::kept::load(book_path(data, addr).as_deref()) else { return Vec::new() };
    let Some(Value::Arr(rows)) = v.get(ROWS_KEY) else { return Vec::new() };
    rows.iter()
        .filter_map(|r| {
            let at = match r.get(BOOK_AT) {
                Some(Value::Int(n)) => *n,
                _ => return None,
            };
            Some(Registered { case: r.get(BOOK_CASE)?.as_str()?.to_string(), manifest: r.get(BOOK_MANIFEST)?.as_str()?.to_string(), at, by: r.get(BOOK_BY).and_then(Value::as_str).map(str::to_string), refused: r.get(BOOK_REFUSED).and_then(Value::as_str).map(str::to_string) })
        })
        .collect()
}

pub fn holdings(data: &Path, addr: &str, rows: &[crate::ledger::Row]) -> Vec<Held> {
    let body = rows
        .iter()
        .filter(|r| r.kind == galeed::body::AMANAH)
        .max_by_key(|r| r.seq)
        .and_then(|r| galeed::json::read_open(&r.bytes))
        .and_then(|v| v.get(galeed::envelope::KEY_BODY).cloned())
        .unwrap_or(Value::Null);
    let mut out = Vec::new();
    for (case_id, manifest, at) in registered(data, addr) {
        let Some(pack_dir) = crate::verdict::pack_dir(data, addr, &case_id, &manifest) else { continue };
        if !galeed_store::local::is_file(&pack_dir.join(galeed_store::places::BUNDLE_MANIFEST)) {
            continue;
        }
        if let Some(due) = due_on(&body, at) {
            out.push(Held { case_id, manifest, at: pack_dir, due });
        }
    }
    out.sort_by_key(|h| h.due);
    out
}

pub fn rule_now(rows: &[crate::ledger::Row]) -> String {
    rows.iter()
        .filter(|r| r.kind == galeed::body::AMANAH)
        .max_by_key(|r| r.seq)
        .and_then(|r| galeed::json::read_open(&r.bytes))
        .and_then(|v| v.get(galeed::envelope::KEY_BODY).cloned())
        .map_or_else(|| "none".to_string(), |b| rule_of(&b))
}

pub fn queue(held: &[Held], now: u64) -> Vec<Held> {
    held.iter().filter(|h| h.due <= now).cloned().collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destroyed {
    pub case_id: String,
    pub manifest: String,
    pub copies: usize,
    pub at: u64,
}

const DESTROYED_FILE: &str = galeed_store::places::fixed::DESTROYED;
const ROWS_KEY: &str = "rows";

fn destroyed_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(DESTROYED_FILE))
}

pub fn record(data: &Path, addr: &str, done: &[Destroyed]) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = destroyed_path(data, addr).ok_or_else(|| addr.to_string())?;
    let mut rows: Vec<Value> = match crate::kept::load(Some(&path))? {
        Some(v) => match v.get(ROWS_KEY) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    };
    rows.extend(done.iter().map(record_value));
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(ROWS_KEY.to_string(), Value::Arr(rows))]))
}

pub fn destroy_and_record(data: &Path, addr: &str, items: &[Held], now: u64) -> Result<(Vec<Destroyed>, Vec<String>), String> {
    crate::kept::load(destroyed_path(data, addr).as_deref())?;
    let (done, failed) = destroy(items, now);
    record(data, addr, &done).map_err(|e| format!("{UNRECORDED}{e}"))?;
    Ok((done, failed))
}

pub const UNRECORDED: &str = "destroyed-unrecorded:";

pub fn records(data: &Path, addr: &str) -> Result<Vec<Destroyed>, String> {
    let Some(v) = crate::kept::load(destroyed_path(data, addr).as_deref())? else { return Ok(Vec::new()) };
    Ok(match v.get(ROWS_KEY) {
        Some(Value::Arr(a)) => a.iter().filter_map(record_of).collect(),
        _ => Vec::new(),
    })
}

pub fn destroy(items: &[Held], now: u64) -> (Vec<Destroyed>, Vec<String>) {
    let mut done = Vec::new();
    let mut failed = Vec::new();
    for h in items {
        let copies = count_files(&h.at);
        match galeed_store::local::remove_dir_all(&h.at) {
            Ok(()) => done.push(Destroyed { case_id: h.case_id.clone(), manifest: h.manifest.clone(), copies, at: now }),
            Err(e) => failed.push(format!("{}{}{e}", h.manifest, crate::lang::DETAIL_JOIN)),
        }
    }
    (done, failed)
}


fn count_files(at: &Path) -> usize {
    let Ok(rd) = galeed_store::local::list(at) else { return 0 };
    rd.into_iter().filter(|c| !c.raw).map(|c| if c.dir { count_files(&at.join(&c.name)) } else { 1 }).sum()
}

pub fn placed(data: &Path, addr: &str) -> Vec<(String, String)> {
    let Some(root) = galeed_store::places::papers_dir(data, addr).map(|p| p.join(crate::verdict::DOSSIER_DIR)) else { return Vec::new() };
    let dirs = |at: &Path| galeed_store::local::list(at).map(|l| l.into_iter().filter(|c| c.dir && !c.raw).map(|c| c.name).collect::<Vec<_>>()).unwrap_or_default();
    let mut out = Vec::new();
    for case in dirs(&root) {
        for manifest in dirs(&root.join(&case)) {
            if unpacked_at(data, addr, &case, &manifest).is_some() {
                out.push((case.clone(), manifest));
            }
        }
    }
    out
}

pub fn case_files(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Vec<FileCheck> {
    let Some(dir) = unpacked_at(data, addr, case_id, manifest) else { return Vec::new() };
    match galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()) {
        Some(m) => files_produced(&m.files, &dir, Layout::Dossier),
        None => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Located {
    Here,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlocated {
    Unopened,
    NoKit,
    Short,
}

impl Unlocated {
    pub fn sentence(self) -> crate::lang::Key {
        match self {
            Unlocated::Unopened => crate::lang::Key::KitUnopened,
            Unlocated::NoKit => crate::lang::Key::KitNone,
            Unlocated::Short => crate::lang::Key::KitShort,
        }
    }
}

pub fn locate(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Result<Located, Unlocated> {
    if unpacked_at(data, addr, case_id, manifest).is_none() {
        return Err(Unlocated::Unopened);
    }
    let listed = case_files(data, addr, case_id, manifest);
    let rows = if listed.iter().any(|r| r.kit) { listed } else { crate::verdict::committed_files(data, addr, case_id, manifest) };
    let kit: Vec<FileCheck> = rows.into_iter().filter(|r| r.kit).collect();
    if kit.is_empty() {
        return Err(Unlocated::NoKit);
    }
    if !kit.iter().all(|r| r.produced) {
        return Err(Unlocated::Short);
    }
    Ok(if matches!(kit_source(data, addr, case_id, manifest), Some(Err(_))) { Located::Gone } else { Located::Here })
}

pub fn unpacked_at(data: &Path, addr: &str, case_id: &str, manifest: &str) -> Option<PathBuf> {
    crate::verdict::pack_dir(data, addr, case_id, manifest).filter(|d| galeed_store::local::is_file(&d.join(crate::verdict::MANIFEST_FILE)))
}

pub fn record_of(v: &Value) -> Option<Destroyed> {
    let int = |k: &str| match v.get(k) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    Some(Destroyed {
        case_id: v.get(bundle::CASE_ID).and_then(Value::as_str)?.to_string(),
        manifest: v.get("manifest").and_then(Value::as_str)?.to_string(),
        copies: int("copies")? as usize,
        at: int(bundle::AT)?,
    })
}

pub fn record_value(d: &Destroyed) -> Value {
    Value::Obj(vec![
        (bundle::AT.to_string(), Value::Int(d.at)),
        (bundle::CASE_ID.to_string(), Value::Str(d.case_id.clone())),
        ("copies".to_string(), Value::Int(d.copies as u64)),
        ("manifest".to_string(), Value::Str(d.manifest.clone())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, bytes: &[u8]) -> galeed_evidence::FileItem {
        galeed_evidence::FileItem::listed(name, bytes, "application/octet-stream").unwrap()
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-dossier-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_disclosure_prefix_changes_the_label_and_nothing_else() {
        let d = tmp("kit");
        let prefix = kit_prefix().expect("登记簿里读得出披露包那一枚前缀");
        std::fs::create_dir_all(d.join(format!("{prefix}case-42"))).unwrap();
        std::fs::write(d.join(format!("{prefix}case-42/disclosure.zip")), b"kit-bytes").unwrap();
        std::fs::write(d.join(format!("{prefix}manifest.json")), b"kit-manifest").unwrap();
        std::fs::write(d.join("manifest.json"), b"pack-manifest").unwrap();
        std::fs::create_dir_all(d.join("case-42")).unwrap();
        std::fs::write(d.join("case-42/disclosure.zip"), b"kit-bytes").unwrap();
        std::fs::write(d.join("photo.jpg"), b"plain-bytes").unwrap();
        let with = vec![item(&format!("{prefix}case-42/disclosure.zip"), b"kit-bytes"), item("photo.jpg", b"plain-bytes"), item(&format!("{prefix}manifest.json"), b"kit-manifest")];
        let without = vec![item("case-42/disclosure.zip", b"kit-bytes"), item("photo.jpg", b"plain-bytes")];
        let a = files_produced(&with, &d, Layout::Pack);
        let b = files_produced(&without, &d, Layout::Pack);
        assert!(all_produced(&a) && all_produced(&b), "字节相符即逐项都成;包内的 MANIFEST 不与报告包那一份撞");
        assert!(a[0].kit && !b[0].kit, "前缀只在标签那一位上留痕");
        std::fs::write(d.join(format!("{prefix}case-42/disclosure.zip")), b"kit-byteS").unwrap();
        let a = files_produced(&with, &d, Layout::Pack);
        assert!(!a[0].produced, "披露包不是免核牌");
        assert!(a[1].produced && a[2].produced, "另一项不受牵连");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_bundle_is_canonical_whatever_order_the_timeline_came_in() {
        let one = vec![Moment { at: 20, what: "b".into() }, Moment { at: 10, what: "a".into() }];
        let two = vec![Moment { at: 10, what: "a".into() }, Moment { at: 20, what: "b".into() }];
        let a = assemble("0xc", 0, &["0x11".into()], "正文", &["0xn".into()], &one).unwrap();
        let b = assemble("0xc", 0, &["0x11".into()], "正文", &["0xn".into()], &two).unwrap();
        assert_eq!(a, b, "同一批料出同一份字节");
        assert_eq!(bundle_hash(&a), bundle_hash(&b));
        assert_ne!(bundle_hash(&a), bundle_hash(&assemble("0xc", 0, &["0x11".into()], "另一篇", &["0xn".into()], &one).unwrap()));
    }

    #[test]
    fn a_covenant_that_says_nothing_registers_nothing() {
        let none = Value::Obj(vec![]);
        assert_eq!(due_on(&none, 1_000), None, "约法没说即不登记");
        let days = Value::Obj(vec![(RETENTION_DAYS.to_string(), Value::Int(2))]);
        assert_eq!(due_on(&days, 1_000), Some(1_000 + 2 * DAY_SECONDS));
        let now = Value::Obj(vec![(RETENTION_IMMEDIATE.to_string(), Value::Bool(true))]);
        assert_eq!(due_on(&now, 1_000), Some(1_000), "即毁即落锚那一刻到期");
    }

    #[test]
    fn the_queue_takes_today_and_leaves_tomorrow_and_destroying_keeps_the_manifest() {
        let d = tmp("destroy");
        let one = d.join("case-1");
        std::fs::create_dir_all(one.join("inner")).unwrap();
        std::fs::write(one.join("a.bin"), b"a").unwrap();
        std::fs::write(one.join("inner/b.bin"), b"b").unwrap();
        let held = vec![
            Held { case_id: "0xc1".into(), manifest: "0xm1".into(), at: one.clone(), due: 100 },
            Held { case_id: "0xc2".into(), manifest: "0xm2".into(), at: d.join("case-2"), due: 101 },
        ];
        assert_eq!(queue(&held, 100).len(), 1, "到期日当天即到期,明天那一件不进");
        let (done, failed) = destroy(&queue(&held, 100), 100);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].copies, 2, "毁了两份副本");
        assert_eq!(done[0].manifest, "0xm1", "清单与哈希留在记录里");
        assert!(failed.is_empty());
        assert!(!one.exists(), "副本真毁了");
        let (_, failed) = destroy(&[Held { case_id: "0xc3".into(), manifest: "0xm3".into(), at: d.join("no-such"), due: 0 }], 100);
        assert_eq!(failed.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_keeping_clock_starts_at_the_registered_moment_and_a_rewrite_leaves_it() {
        const ADDR: &str = "0x00000000000000000000000000000000000000a9";
        let d = tmp("book");
        crate::archive::bed(&d, ADDR).unwrap();
        register(&d, ADDR, "0xc1", "0xm1", 1_000).unwrap();
        assert_eq!(registered(&d, ADDR), vec![("0xc1".to_string(), "0xm1".to_string(), 1_000)]);
        register(&d, ADDR, "0xc1", "0xm1", 2_000).unwrap();
        assert_eq!(registered(&d, ADDR), vec![("0xc1".to_string(), "0xm1".to_string(), 2_000)]);
        let pack = crate::verdict::pack_dir(&d, ADDR, "0xc1", "0xm1").unwrap();
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join(galeed_store::places::BUNDLE_MANIFEST), b"{}").unwrap();
        assert_eq!(registered(&d, ADDR)[0].2, 2_000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_pack_keeps_a_current_key_for_each_note_its_reports_cite() {
        const ADDR: &str = "0x00000000000000000000000000000000000000a9";
        let d = tmp("currents");
        crate::archive::bed(&d, ADDR).unwrap();
        register(&d, ADDR, "0xc1", "0xm1", 1_000).unwrap();
        let (v0, v1) = ("0x00000000000000000000000000000000000000b0", "0x00000000000000000000000000000000000000b1");
        keep_current(&d, ADDR, "0xc1", "0xm1", &[("0xn1".to_string(), v1.to_string()), ("0xn0".to_string(), v0.to_string())]).unwrap();
        assert_eq!(current_kept(&d, ADDR, "0xc1", "0xm1", "0xn0").as_deref(), Some(v0));
        assert_eq!(current_kept(&d, ADDR, "0xc1", "0xm1", "0xN1").as_deref(), Some(v1), "派遣书哈希不分大小写");
        assert_eq!(current_kept(&d, ADDR, "0xc1", "0xm1", "0xn2"), None, "没读过的那张不答");
        assert_eq!(registered(&d, ADDR), vec![("0xc1".to_string(), "0xm1".to_string(), 1_000)], "登记那一行照旧");
        let _ = std::fs::remove_dir_all(&d);
    }
}
