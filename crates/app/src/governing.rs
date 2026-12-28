use crate::received::Unplaced;
use galeed::json::Value;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub manifest: String,
    pub name: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Governing {
    pub seat: u64,
    pub terms_hash: String,
    pub file: Option<(String, String)>,
}

impl Governing {
    pub fn face(&self) -> Value {
        let mut m = vec![(K_TERMS_HASH.to_string(), Value::Str(self.terms_hash.clone())), (K_RECEIVED.to_string(), Value::Bool(self.file.is_some()))];
        if let Some((manifest, name)) = &self.file {
            m.push((K_FILE.to_string(), Value::Str(name.clone())));
            m.push((K_MANIFEST.to_string(), Value::Str(manifest.clone())));
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }
}

pub const K_TERMS_HASH: &str = galeed_venue::seat::field::TERMS_HASH;
pub const K_FILE: &str = "file";
pub const K_RECEIVED: &str = "received";
pub const K_MANIFEST: &str = "manifest";
pub const K_GOVERNING: &str = "governing";
pub const K_GOVERNING_SEAT: &str = "governingSeat";
pub const K_SHA256: &str = "sha256";

fn same(terms: &str, sha256: &str) -> bool {
    galeed_cli::v3::terms_match(sha256, terms)
}

pub fn matched(seats: &[(u64, String)], files: &[Landed]) -> Vec<Governing> {
    seats
        .iter()
        .map(|(seat, terms)| Governing { seat: *seat, terms_hash: terms.clone(), file: files.iter().find(|f| same(terms, &f.sha256)).map(|f| (f.manifest.clone(), f.name.clone())) })
        .collect()
}




pub fn venue_of(subject: &Value, case_id: &str) -> Option<String> {
    let evm = subject.get("kind").and_then(Value::as_str) == Some(galeed::body::KIND_EVM);
    let this_case = subject.get("id").and_then(Value::as_str).is_some_and(|id| id.eq_ignore_ascii_case(case_id));
    (evm && this_case).then(|| subject.get("contract").and_then(Value::as_str).map(str::to_ascii_lowercase)).flatten()
}

fn manifests_of(data: &Path, addr: &str, case_id: &str) -> Vec<String> {
    let mut rows: Vec<(String, u64)> = crate::dossier::registered(data, addr).into_iter().filter(|(c, _, _)| c.eq_ignore_ascii_case(case_id)).map(|(_, m, at)| (m, at)).collect();
    rows.sort_by_key(|r| r.1);
    rows.into_iter().map(|(m, _)| m).collect()
}

pub fn landed(data: &Path, addr: &str, venue: &str, case_id: &str) -> Vec<Landed> {
    let mut out = Vec::new();
    for manifest in manifests_of(data, addr, case_id) {
        let Some(dir) = crate::dossier::unpacked_at(data, addr, case_id, &manifest) else { continue };
        let Some(m) = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()) else { continue };
        if !venue_of(&m.subject_ref, case_id).is_some_and(|v| v.eq_ignore_ascii_case(venue)) {
            continue;
        }
        for f in crate::dossier::files_produced(&m.files, &dir, crate::dossier::Layout::Dossier) {
            if let (true, Some(sha256)) = (f.produced, f.sha256) {
                out.push(Landed { manifest: manifest.clone(), name: f.name, sha256 });
            }
        }
    }
    out
}

pub fn of_case(data: &Path, addr: &str, venue: &str, case_id: &str, seats: &[(u64, String)]) -> Vec<Governing> {
    matched(seats, &landed(data, addr, venue, case_id))
}

pub fn received_at(data: &Path, addr: &str, venue: &str, case_id: &str, seat: u64, terms_hash: &str) -> bool {
    received(&of_case(data, addr, venue, case_id, &[(seat, terms_hash.to_ascii_lowercase())]), seat)
}

pub fn seats_of(seats: &[crate::watch::Seat], venue: &str, case_id: &str) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = seats.iter().filter(|s| s.at.eq_ignore_ascii_case(venue) && s.case_id.eq_ignore_ascii_case(case_id)).map(|s| (s.seat, s.terms_hash().to_ascii_lowercase())).collect();
    out.sort();
    out.dedup();
    out
}

pub fn seat_for(g: &[Governing], manifest: &str, name: &str) -> Option<u64> {
    g.iter().find(|x| x.file.as_ref().is_some_and(|(m, n)| m.eq_ignore_ascii_case(manifest) && n == name)).map(|x| x.seat)
}

pub fn seat_by_sha(g: &[Governing], sha256: &str) -> Option<u64> {
    g.iter().find(|x| same(&x.terms_hash, sha256)).map(|x| x.seat)
}

pub fn received(g: &[Governing], seat: u64) -> bool {
    g.iter().any(|x| x.seat == seat && x.file.is_some())
}

pub fn chain_seats(data: &Path, key: &str) -> Vec<crate::watch::Seat> {
    let mut s = crate::state::Shell::new(data.to_path_buf());
    s.reader.inline = true;
    s.seat = crate::roles::Role::Judge.as_str();
    s.pinned = true;
    s.work_as(key);
    s.read_ledger();
    crate::deskcore::cases::read_chain(&mut s);
    s.seats
}

pub fn of_pack(data: &Path, addr: &str, seats: &[crate::watch::Seat], case_id: &str, manifest: &str) -> Vec<Governing> {
    let venue = crate::dossier::unpacked_at(data, addr, case_id, manifest)
        .and_then(|dir| galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok())
        .and_then(|raw| galeed_evidence::check(&raw).ok())
        .and_then(|m| venue_of(&m.subject_ref, case_id));
    match venue {
        Some(v) => of_case(data, addr, &v, case_id, &seats_of(seats, &v, case_id)),
        None => Vec::new(),
    }
}

pub fn file_face(name: &str, sha256: Option<&str>, g: &[Governing], manifest: &str) -> Value {
    let mut m = vec![(K_NAME.to_string(), Value::Str(name.to_string())), (K_SHA256.to_string(), sha256.map_or(Value::Null, |h| Value::Str(h.to_string())))];
    if let Some(seat) = seat_for(g, manifest, name) {
        m.push((K_GOVERNING_SEAT.to_string(), Value::Int(seat)));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub const K_NAME: &str = "name";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub manifest: String,
    pub files: Vec<crate::dossier::FileCheck>,
}

pub fn case_packs(data: &Path, addr: &str, venue: &str, case_id: &str) -> Vec<Pack> {
    let mut out = Vec::new();
    for manifest in manifests_of(data, addr, case_id) {
        let Some(dir) = crate::dossier::unpacked_at(data, addr, case_id, &manifest) else { continue };
        let Some(m) = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()) else { continue };
        if venue_of(&m.subject_ref, case_id).is_some_and(|v| v.eq_ignore_ascii_case(venue)) {
            out.push(Pack { files: crate::dossier::files_produced(&m.files, &dir, crate::dossier::Layout::Dossier), manifest });
        }
    }
    out
}

pub const R_BENT: &str = "reader.bent";
pub const R_NOT_TEXT: &str = "reader.not-text";
pub const R_GONE: &str = "reader.gone";
pub const R_NO_SEAT: &str = "reader.no-seat";
pub const R_EXISTS: &str = "reader.exists";
pub const R_UNSAVED: &str = "reader.unsaved";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Markdown(String),
    Text(String),
    Elsewhere,
}

const MARKDOWN: [&str; 2] = ["md", "markdown"];
const TEXT: [&str; 1] = ["txt"];

pub fn shown_as(name: &str, bytes: Vec<u8>) -> Result<Opened, &'static str> {
    let ext = Path::new(name).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    let text = || String::from_utf8(bytes.clone()).map_err(|_| R_NOT_TEXT);
    if MARKDOWN.contains(&ext.as_str()) {
        return text().map(Opened::Markdown);
    }
    if TEXT.contains(&ext.as_str()) {
        return text().map(Opened::Text);
    }
    Ok(Opened::Elsewhere)
}

fn verified(data: &Path, addr: &str, case_id: &str, manifest: &str, name: &str) -> Result<Vec<u8>, &'static str> {
    let dir = crate::dossier::unpacked_at(data, addr, case_id, manifest).ok_or(R_GONE)?;
    let m = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()).ok_or(R_GONE)?;
    let item = m.files.iter().find(|f| f.name() == name).ok_or(R_GONE)?;
    let bytes = galeed_store::local::read(&dir.join(crate::dossier::dossier_name(name).ok_or(R_GONE)?)).map_err(|_| R_GONE)?;
    if !terms_match(&galeed_cli::v3::terms_digest(&bytes), item.sha256()) || bytes.len() as u64 != item.bytes() {
        return Err(R_BENT);
    }
    Ok(bytes)
}

pub fn open_file(data: &Path, addr: &str, case_id: &str, manifest: &str, name: &str) -> Result<Opened, &'static str> {
    shown_as(name, verified(data, addr, case_id, manifest, name)?)
}

pub fn save_to(dir: &Path, name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, &'static str> {
    let rel = crate::dossier::disk_path(name).ok_or(R_UNSAVED)?;
    if !galeed_store::local::is_dir(dir) {
        return Err(R_UNSAVED);
    }
    let at = dir.join(&rel);
    if let Some(up) = at.parent() {
        galeed_store::local::create_dir_all(up).map_err(|_| R_UNSAVED)?;
    }
    match crate::received::place(&at, bytes) {
        Ok(()) => Ok(at),
        Err(Unplaced::Exists) => Err(R_EXISTS),
        Err(Unplaced::Unwritten(_)) => Err(R_UNSAVED),
        Err(Unplaced::Unmarked(_)) => Err(crate::received::E_UNMARKED),
    }
}

pub fn save_file(data: &Path, addr: &str, case_id: &str, manifest: &str, name: &str, dir: &Path) -> Result<std::path::PathBuf, &'static str> {
    save_to(dir, name, &verified(data, addr, case_id, manifest, name)?)
}

fn terms_match(got: &str, want: &str) -> bool {
    galeed_cli::v3::terms_match(got, want)
}

pub fn check_file(bytes: &[u8], seats: &[(u64, String)]) -> Result<u64, String> {
    let got = galeed_cli::v3::terms_digest(bytes);
    seats.iter().find(|(_, t)| terms_match(&got, t)).map(|(s, _)| *s).ok_or_else(|| crate::lang::with_detail(R_NO_SEAT, got))
}


#[derive(Clone, Debug)]
pub struct Asked {
    pub at: (String, String),
    pub seats: Vec<(u64, String)>,
}

#[derive(Clone, Debug)]
pub struct Checked {
    pub at: (String, String),
    pub path: String,
    pub got: Result<(u64, Result<Opened, String>), String>,
}

pub fn check_path(path: &str, seats: &[(u64, String)]) -> Result<(u64, Result<Opened, String>), String> {
    let bytes = std::fs::read(path).map_err(|_| R_GONE.to_string())?;
    let seat = check_file(&bytes, seats)?;
    Ok((seat, shown_as(path, bytes).map_err(str::to_string)))
}

#[cfg(test)]
#[path = "../tests/window_desk/governing_tests.rs"]
mod tests;
