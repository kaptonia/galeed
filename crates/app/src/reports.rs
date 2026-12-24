use galeed_glue::landing;
use galeed::hexform;
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::REPORTS;
pub use galeed_store::places::BUNDLE_MANIFEST as PACK_MANIFEST;
pub const REPORT_FILE: &str = "report.json";
pub const EVIDENCE_FILE: &str = "evidence-manifest.json";
pub const CIPHER_SUFFIX: &str = ".age";
const CIPHER_TYPE: &str = "application/age";
const PLAIN_TYPE: &str = "application/octet-stream";
const JSON_TYPE: &str = "application/json";

pub mod key {
    pub const BODY: &str = "body";
    pub const NOTE_MD: &str = "note_md";
    pub const ITEMS: &str = "items";
    pub const RECIPIENT: &str = "recipient";
    pub const ROWS: &str = "rows";
    pub const NOTE_HASH: &str = "noteHash";
    pub const REPORT: &str = "report";
    pub const PACK: &str = "pack";
    pub const EVIDENCE: &str = "evidence";
    pub const AT: &str = "at";
}

pub const R_NO_BODY: &str = "report-body-unreadable";
pub const R_GATE: &str = "report-gate-not-green";
pub const R_NO_BINDING: &str = "no-binding";
pub const R_RECIPIENT_FORM: &str = "report-recipient-form";
pub const R_RECIPIENT_MODULUS: &str = "report-recipient-modulus";
pub const R_RECIPIENT_SMALL_ORDER: &str = "report-recipient-small-order";
pub const R_NOT_EVM_CASE: &str = "report-case-not-on-chain";
pub const R_NOT_SIGNED: &str = "report-not-signed";
pub const R_DIR_IN_ZIKARON: &str = "report-dir-in-zikaron";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub body: PathBuf,
    pub note_md: String,
    pub items: Vec<(String, String)>,
    pub recipient: Option<String>,
}

impl Draft {
    pub fn of(v: &Value, base: &Path) -> Option<Draft> {
        let body = v.get(key::BODY).and_then(Value::as_str)?;
        let items = match v.get(key::ITEMS) {
            Some(Value::Obj(m)) => m.iter().filter_map(|(k, x)| x.as_str().map(|s| (k.clone(), s.to_string()))).collect(),
            _ => Vec::new(),
        };
        Some(Draft {
            body: base.join(body),
            note_md: v.get(key::NOTE_MD).and_then(Value::as_str).unwrap_or_default().to_string(),
            items,
            recipient: v.get(key::RECIPIENT).and_then(Value::as_str).map(str::to_string),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kit {
    None,
    Listed(String),
    Dir(PathBuf),
}

pub const KIT_LINK_FILE: &str = "zikaron-kit.link";

pub fn kit_link(kit: &Kit, settings_dir: Option<&str>) -> Option<String> {
    let Kit::Listed(id) = kit else { return None };
    let found = galeed_cli::zikaron::find(&crate::platform::desk::app_data_place(), settings_dir);
    galeed_cli::zikaron::kits(&found)
        .into_iter()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .and_then(|r| r.get("link").and_then(Value::as_str).map(str::to_string))
        .filter(|l| !l.trim().is_empty())
}

pub fn kit_dir(data: &Path, kit: &Kit, settings_dir: Option<&str>) -> Option<PathBuf> {
    let _ = data;
    match kit {
        Kit::None => None,
        Kit::Dir(d) => Some(d.clone()),
        Kit::Listed(id) => galeed_cli::zikaron::kit_row(&galeed_cli::zikaron::find(&crate::platform::desk::app_data_place(), settings_dir), id).and_then(|r| galeed_cli::zikaron::kit_dir(&r)),
    }
}


fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let t = e.file_type()?;
        if t.is_symlink() {
            continue;
        }
        if t.is_dir() {
            walk(root, &e.path(), out)?;
        } else if let Ok(rel) = e.path().strip_prefix(root) {
            out.push(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
        }
    }
    Ok(())
}

pub fn kit_items(at: &Path) -> Result<Vec<(galeed_evidence::FileItem, Vec<u8>)>, String> {
    let folder = galeed_cli::zikaron::kit_folder(at)?;
    let dir = folder.dir.as_path();
    let prefix = crate::dossier::kit_prefix().unwrap_or_default();
    let mut rels = Vec::new();
    walk(dir, dir, &mut rels).map_err(|e| e.to_string())?;
    rels.retain(|rel| !rel.split('/').any(|seg| galeed_evidence::JUNK_SEGMENTS.contains(&seg)));
    rels.sort();
    rels.into_iter()
        .map(|rel| {
            let bytes = std::fs::read(dir.join(&rel)).map_err(|e| e.to_string())?;
            let item = galeed_evidence::FileItem::listed(&format!("{prefix}{rel}"), &bytes, PLAIN_TYPE).map_err(|u| u.name().to_string())?;
            Ok((item, bytes))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub items: Vec<(String, String, bool)>,
    pub pair: String,
    pub recipient: Option<String>,
    pub recipient_ok: bool,
    pub recipient_refused: Option<&'static str>,
    pub candidates: Vec<String>,
    pub pick: Value,
    pub late: bool,
}

impl Gate {
    pub fn items_ok(&self) -> bool {
        self.items.iter().all(|(_, _, ok)| *ok)
    }
    pub fn pair_ok(&self) -> bool {
        self.pair == galeed_papers::pair::Verdict::Paired.name()
    }
}

pub fn all_green(g: &Gate) -> bool {
    g.pair_ok() && g.recipient_ok
}


pub struct Built {
    pub gate: Gate,
    pub evidence: Vec<u8>,
    pub files: Vec<(galeed_evidence::FileItem, Vec<u8>)>,
    pub extra: Vec<(galeed_evidence::FileItem, Vec<u8>)>,
    pub report: Vec<u8>,
    pub pack: Vec<u8>,
}

impl Built {
    pub fn pack_hash(&self) -> String {
        hexform::encode(&galeed::cryptox::sha256(&self.pack))
    }

    pub fn evidence_digest(&self) -> String {
        hexform::encode(&galeed::cryptox::sha256(&self.evidence))
    }
}

pub const fn recipient_refusal(r: galeed_evidence::Refused) -> &'static str {
    match r {
        galeed_evidence::Refused::RecipientForm => R_RECIPIENT_FORM,
        galeed_evidence::Refused::Modulus => R_RECIPIENT_MODULUS,
        galeed_evidence::Refused::SmallOrder => R_RECIPIENT_SMALL_ORDER,
        galeed_evidence::Refused::AgeRecipient | galeed_evidence::Refused::AgeEncrypt => r.name(),
    }
}

struct Picked {
    binding: Option<galeed_evidence::Binding>,
    ok: bool,
    refused: Option<&'static str>,
    candidates: Vec<String>,
    face: Value,
}

fn recipient_of(note: &crate::inbox::Note, chosen: Option<&str>) -> Picked {
    let p = match note.audit.as_ref().and_then(galeed::audit::read_input) {
        Some(input) => galeed_evidence::pick_of(&input),
        None => galeed_evidence::Pick::Unread,
    };
    let mut face = galeed_evidence::answer::pick(&p);
    if let (galeed_evidence::Pick::Candidates { holes, .. }, Value::Obj(m)) = (&p, &mut face) {
        if !holes.is_empty() {
            m.push((PICK_HOLES.to_string(), Value::Arr(holes.iter().map(|h| Value::Str(hole_words(h))).collect())));
        }
    }
    let refused = |r: &str| galeed_evidence::usable(r).err().map(recipient_refusal);
    match p {
        galeed_evidence::Pick::One(b) => {
            let refused = refused(b.recipient());
            let ok = refused.is_none() && chosen.is_none_or(|c| c == b.recipient());
            Picked { binding: Some(b), ok, refused, candidates: Vec::new(), face }
        }
        galeed_evidence::Pick::Candidates { list, .. } => {
            let candidates: Vec<String> = list.iter().map(|b| b.recipient().to_string()).collect();
            match chosen.and_then(|c| list.into_iter().find(|b| b.recipient() == c)) {
                Some(b) => {
                    let refused = refused(b.recipient());
                    Picked { binding: Some(b), ok: refused.is_none(), refused, candidates, face }
                }
                None => Picked { binding: None, ok: false, refused: None, candidates, face },
            }
        }
        galeed_evidence::Pick::None | galeed_evidence::Pick::Unread => Picked { binding: None, ok: false, refused: None, candidates: Vec::new(), face },
    }
}

pub const PICK_HOLES: &str = "holes";

pub fn hole_words(h: &galeed_evidence::Hole) -> String {
    match h {
        galeed_evidence::Hole::Positions { expected, actual } => crate::lang::filln(crate::lang::Key::PickHolePositions, &[&expected.to_string(), &actual.saturating_sub(1).to_string()]),
        galeed_evidence::Hole::Missing(hash) => crate::lang::fill1(crate::lang::Key::PickHoleMissing, hash),
        galeed_evidence::Hole::Unproven(hash) => crate::lang::fill1(crate::lang::Key::PickHoleUnproven, hash),
    }
}


pub fn build(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, draft: &Draft, kit: &Kit, settings_dir: Option<&str>, now: u64) -> Result<Built, Value> {
    let named = |r: &str| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r.to_string()))]);
    let note = crate::inbox::find(data, verifier, note_hash).map_err(|r| named(&r))?;
    let body = std::fs::read(&draft.body).map_err(|_| named(R_NO_BODY))?;
    let Picked { binding, ok: recipient_ok, refused: recipient_refused, candidates, face: pick } = recipient_of(&note, draft.recipient.as_deref());
    let recipient = binding.as_ref().map(|b| b.recipient().to_string());
    let body_name = draft.body.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| key::BODY.to_string());
    let mut plain = vec![(body_name, PLAIN_TYPE.to_string(), body)];
    if let Some(dir) = kit_dir(data, kit, settings_dir) {
        plain.extend(kit_items(&dir).map_err(|r| named(&r))?.into_iter().map(|(f, bytes)| (f.name().to_string(), PLAIN_TYPE.to_string(), bytes)));
    }
    let mut listing: Vec<galeed_evidence::FileItem> = Vec::new();
    let mut files: Vec<(galeed_evidence::FileItem, Vec<u8>)> = Vec::new();
    for (name, media, bytes) in &plain {
        match binding.as_ref().filter(|_| recipient_ok) {
            Some(b) => {
                let sealed = galeed_evidence::seal(b, name, media, bytes).map_err(|u| named(u.name()))?;
                files.push((galeed_evidence::FileItem::listed(&format!("{name}{CIPHER_SUFFIX}"), &sealed.ciphertext, CIPHER_TYPE).map_err(|u| named(u.name()))?, sealed.ciphertext));
                listing.push(sealed.item);
            }
            None => listing.push(galeed_evidence::FileItem::listed(name, bytes, media).map_err(|u| named(u.name()))?),
        }
    }
    let evidence = galeed_evidence::build(&galeed_evidence::Manifest {
        subject_ref: note.case.clone(),
        party: verifier.to_string(),
        files: listing.clone(),
        note_md: (!draft.note_md.is_empty()).then(|| draft.note_md.clone()),
    })
    .map_err(|t| named(t.name()))?;
    let digest = manifest_digest(&evidence).map_err(|f| named(f.name()))?;
    let required = crate::protocols::find(data, verifier, &note.protocol).map_err(|r| named(&r))?.items;
    let items: Vec<(String, String, bool)> = required
        .iter()
        .map(|it| {
            let to = draft.items.iter().find(|(k, _)| k == it).map(|(_, v)| v.clone()).unwrap_or_default();
            let ok = !to.is_empty() && listing.iter().any(|f| f.name() == to);
            (it.clone(), to, ok)
        })
        .collect();
    let report = galeed_cli::papers::report_doc(key, &hexform::encode(&key.address()), &note.bytes, &note.protocol, &hexform::encode(&digest), now, &draft.note_md)?;
    let current = match crate::moves::own_current_here(data, verifier) {
        galeed_papers::current::Current::Unresolved => galeed_papers::current::Current::Key(hexform::encode(&key.address())),
        known => known,
    };
    let pair = galeed_papers::pair::pair(&note.bytes, &report, &current).name().to_string();
    let gate = Gate { items, pair, recipient, recipient_ok, recipient_refused, candidates, pick, late: now > note.deadline };
    let listed = |name: &str, bytes: &[u8], media: &str| galeed_evidence::FileItem::listed(name, bytes, media).map_err(|u| named(u.name()));
    let mut pack_files = vec![listed(REPORT_FILE, &report, JSON_TYPE)?, listed(EVIDENCE_FILE, &evidence, JSON_TYPE)?];
    pack_files.extend(files.iter().map(|(f, _)| f.clone()));
    let extra: Vec<(galeed_evidence::FileItem, Vec<u8>)> = match kit_link(kit, settings_dir) {
        Some(l) => vec![(listed(KIT_LINK_FILE, l.as_bytes(), PLAIN_TYPE)?, l.into_bytes())],
        None => Vec::new(),
    };
    pack_files.extend(extra.iter().map(|(f, _)| f.clone()));
    let pack = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: note.case.clone(), party: verifier.to_string(), files: pack_files, note_md: None }).map_err(|t| named(t.name()))?;
    galeed::marks::mark(galeed::marks::Feature::R4);
    Ok(Built { gate, evidence, files, extra, report, pack })
}

pub fn gate_refusal(gate: &Gate) -> Option<&'static str> {
    if all_green(gate) {
        return None;
    }
    if gate.pick.get("pick").and_then(Value::as_str) == Some(galeed_evidence::Pick::NONE) {
        return Some(R_NO_BINDING);
    }
    Some(named_refusal(gate))
}

fn named_refusal(gate: &Gate) -> &'static str {
    gate.recipient_refused.unwrap_or(R_GATE)
}


#[allow(clippy::too_many_arguments)]
pub fn sign_pack(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, draft: &Draft, kit: &Kit, settings_dir: Option<&str>, now: u64, dir: Option<&Path>) -> Result<(PathBuf, Built), Value> {
    let built = build(data, verifier, key, note_hash, draft, kit, settings_dir, now)?;
    if let Some(name) = gate_refusal(&built.gate) {
        return Err(Value::Obj(vec![("gate".to_string(), gate_face(&built.gate)), ("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(name.to_string()))]));
    }
    let named = |r: String| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r))]);
    let at = crate::actions::export_dir(data, dir).join(pack_dir_name(&built.pack_hash()));
    if let galeed_cli::zikaron::Found::At { dir: z, .. } = galeed_cli::zikaron::find(&crate::platform::desk::app_data_place(), settings_dir) {
        if in_machine_dir(&at, &z) {
            return Err(named(R_DIR_IN_ZIKARON.to_string()));
        }
    }
    write_pack(&at, &built).map_err(|t| named(t.refusal().to_string()))?;
    let path = book_path(data, verifier).ok_or_else(|| named(verifier.to_string()))?;
    let turn = crate::kept::changing();
    let mut rows = rows_of(data, verifier).map_err(|r| named(r))?;
    rows.push(Value::Obj(vec![
        (key::AT.to_string(), Value::Int(now)),
        (key::EVIDENCE.to_string(), Value::Str(built.evidence_digest())),
        (key::NOTE_HASH.to_string(), Value::Str(note_hash.to_ascii_lowercase())),
        (key::PACK.to_string(), Value::Str(built.pack_hash())),
        (key::REPORT.to_string(), Value::Str(hexform::encode(&built.report))),
    ]));
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))])).map_err(named)?;
    galeed::marks::mark(galeed::marks::Feature::R4);
    Ok((at, built))
}

pub fn resign_moved(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line) -> Value {
    let _ = line;
    let named = |r: String| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r))]);
    let me = hexform::encode(&key.address());
    let Some(path) = book_path(data, verifier) else { return named(verifier.to_string()) };
    let turn = crate::kept::changing();
    let mut rows = match rows_of(data, verifier) {
        Ok(r) => r,
        Err(e) => return named(e),
    };
    let mut latest: Vec<(String, Value)> = Vec::new();
    for r in &rows {
        if let Some(n) = r.get(key::NOTE_HASH).and_then(Value::as_str) {
            latest.retain(|(k, _)| !k.eq_ignore_ascii_case(n));
            latest.push((n.to_ascii_lowercase(), r.clone()));
        }
    }
    let mut out = Vec::new();
    for (note_hash, row) in latest {
        let report = row.get(key::REPORT).and_then(Value::as_str).map(hexform::decode_form).and_then(|b| json::read_open(&b));
        let Some(report) = report else { continue };
        let text = |k: &str| report.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        if text(galeed_cli::names::D_VERIFIER).eq_ignore_ascii_case(&me) {
            continue;
        }
        let at = match report.get(galeed_cli::names::D_AT) {
            Some(Value::Int(i)) => *i,
            _ => 0,
        };
        let face = crate::inbox::find(data, verifier, &note_hash).map_err(|r| named(r)).and_then(|note| galeed_cli::papers::report_doc(key, &me, &note.bytes, &text(galeed_cli::names::D_PROTOCOL), &text(galeed_cli::names::D_MANIFEST), at, &text(galeed_cli::names::D_NOTE_MD)));
        match face {
            Ok(bytes) => {
                let mut fresh = row.clone();
                if let Value::Obj(m) = &mut fresh {
                    m.retain(|(k, _)| k != key::REPORT);
                    m.push((key::REPORT.to_string(), Value::Str(hexform::encode(&bytes))));
                    m.sort_by(|a, b| a.0.cmp(&b.0));
                }
                rows.push(fresh);
                out.push(Value::Obj(vec![(key::NOTE_HASH.to_string(), Value::Str(note_hash)), (key::REPORT.to_string(), Value::Str(hexform::encode(&galeed_papers::doc::doc_id(&bytes))))]));
            }
            Err(f) => out.push(Value::Obj(vec![(key::NOTE_HASH.to_string(), Value::Str(note_hash)), ("refused".to_string(), f)])),
        }
    }
    if out.is_empty() {
        return Value::Arr(out);
    }
    if let Err(e) = crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))])) {
        return named(e);
    }
    galeed::marks::mark(galeed::marks::Feature::R4);
    Value::Arr(out)
}

pub fn pack_dir_name(pack_hash: &str) -> String {
    format!("report-pack-{pack_hash}")
}

pub fn write_pack(at: &Path, b: &Built) -> Result<(), landing::Trouble> {
    if let Some(parent) = at.parent().filter(|p| !p.as_os_str().is_empty()) {
        landing::mkdir(parent)?;
    }
    let staged = landing::staging_beside(at)?;
    let laid = (|| -> Result<(), landing::Trouble> {
        landing::mkdir(&staged)?;
        landing::put_new_from(&staged.join(REPORT_FILE), &mut b.report.as_slice())?;
        landing::put_new_from(&staged.join(EVIDENCE_FILE), &mut b.evidence.as_slice())?;
        for (f, bytes) in b.files.iter().chain(b.extra.iter()) {
            let rel = crate::dossier::disk_path(f.name()).ok_or_else(|| landing::Trouble::Io(f.name().to_string(), galeed_store::places::R_PACKAGE_PATH.to_string()))?;
            let to = staged.join(rel);
            if let Some(p) = to.parent() {
                landing::mkdir(p)?;
            }
            landing::put_new_from(&to, &mut bytes.as_slice())?;
        }
        landing::put_new_from(&staged.join(PACK_MANIFEST), &mut b.pack.as_slice())?;
        landing::land_tree(at, &staged)
    })();
    if laid.is_err() {
        let _ = std::fs::remove_dir_all(&staged);
    }
    laid
}

pub const RECIPIENT_REFUSED: &str = "recipientRefused";

pub fn gate_face(g: &Gate) -> Value {
    let item = |(it, to, ok): &(String, String, bool)| Value::Obj(vec![("item".to_string(), Value::Str(it.clone())), ("ok".to_string(), Value::Bool(*ok)), ("to".to_string(), Value::Str(to.clone()))]);
    let mut face = vec![
        ("candidates".to_string(), Value::Arr(g.candidates.iter().map(|c| Value::Str(c.clone())).collect())),
        ("items".to_string(), Value::Arr(g.items.iter().map(item).collect())),
        ("itemsOk".to_string(), Value::Bool(g.items_ok())),
        ("late".to_string(), Value::Bool(g.late)),
        ("pair".to_string(), Value::Str(g.pair.clone())),
        ("pick".to_string(), g.pick.clone()),
        ("recipient".to_string(), g.recipient.clone().map_or(Value::Null, Value::Str)),
        ("recipientOk".to_string(), Value::Bool(g.recipient_ok)),
    ];
    if let Some(r) = g.recipient_refused {
        face.push((RECIPIENT_REFUSED.to_string(), Value::Str(r.to_string())));
    }
    Value::Obj(face)
}

pub fn export_latest(data: &Path, verifier: &str, note_hash: &str, dir: &Path) -> Result<PathBuf, String> {
    let rows = rows_of(data, verifier)?;
    let latest = rows.iter().rev().find(|r| r.get(key::NOTE_HASH).and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(note_hash.trim())));
    let bytes = latest.and_then(|r| r.get(key::REPORT)).and_then(Value::as_str).map(hexform::decode_form).filter(|b| !b.is_empty()).ok_or_else(|| R_NOT_SIGNED.to_string())?;
    let at = exported_at(dir, note_hash, &bytes);
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}

pub fn exported_at(dir: &Path, note_hash: &str, bytes: &[u8]) -> PathBuf {
    let head = |h: &str| h.trim().trim_start_matches("0x").to_ascii_lowercase().chars().take(12).collect::<String>();
    let plain = dir.join(format!("{EXPORTED_REPORT}-{}{}", head(note_hash), json::FILE_EXT));
    if std::fs::read(&plain).map_or(true, |have| have == bytes) {
        return plain;
    }
    dir.join(format!("{EXPORTED_REPORT}-{}-{}{}", head(note_hash), head(&hexform::encode(&galeed_papers::doc::doc_id(bytes))), json::FILE_EXT))
}

pub const EXPORTED_REPORT: &str = "verifier-report";

fn book_path(data: &Path, verifier: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, verifier).map(|p| p.join(BOOK_FILE))
}

fn rows_of(data: &Path, verifier: &str) -> Result<Vec<Value>, String> {
    Ok(match crate::kept::load(book_path(data, verifier).as_deref())? {
        Some(v) => match v.get(key::ROWS) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    })
}

pub fn signed(data: &Path, verifier: &str) -> Result<Vec<(String, String, u64)>, String> {
    Ok(rows_of(data, verifier)?
        .iter()
        .filter_map(|r| {
            let at = match r.get(key::AT) {
                Some(Value::Int(i)) => *i,
                _ => 0,
            };
            Some((r.get(key::NOTE_HASH).and_then(Value::as_str)?.to_string(), r.get(key::EVIDENCE).and_then(Value::as_str)?.to_string(), at))
        })
        .collect())
}

pub fn case_on_chain(note: &crate::inbox::Note) -> Option<(u64, String, [u8; 32])> {
    let c = &note.case;
    let Some(Value::Int(chain)) = c.get("chainId") else { return None };
    let contract = c.get("contract").and_then(Value::as_str)?.to_string();
    let id: [u8; 32] = hexform::decode_form(c.get("id").and_then(Value::as_str)?).try_into().ok()?;
    Some((*chain, contract, id))
}

pub fn commit(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, line: &crate::publish::Line) -> Value {
    let named = |r: &str| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r.to_string()))]);
    let note = match crate::inbox::find(data, verifier, note_hash) {
        Ok(n) => n,
        Err(r) => return named(&r),
    };
    let book = match signed(data, verifier) {
        Ok(b) => b,
        Err(r) => return named(&r),
    };
    let Some(pack) = signed_pack(book, &note.hash) else { return named(R_NOT_SIGNED) };
    let Some((chain, contract, case)) = case_on_chain(&note) else { return named(R_NOT_EVM_CASE) };
    let manifest: [u8; 32] = match hexform::decode_form(&pack).try_into() {
        Ok(m) => m,
        Err(_) => return named(R_NOT_SIGNED),
    };
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return named(&e),
    };
    galeed::marks::mark(galeed::marks::Feature::R4);
    galeed_cli::v3::commit_if_open(&net, &eps, chain, key, &contract, case, manifest)
}

fn signed_pack(book: Vec<(String, String, u64)>, note_hash: &str) -> Option<String> {
    book.into_iter().rev().find(|(n, _, _)| n.eq_ignore_ascii_case(note_hash)).map(|(_, p, _)| p)
}


fn in_machine_dir(at: &Path, machine: &Path) -> bool {
    let Ok(id) = galeed_os::id_of(machine) else { return false };
    at.ancestors().any(|a| galeed_os::same_file(&id, a))
}


pub fn draft_of_file(path: &Path) -> Option<Draft> {
    let raw = std::fs::read(path).ok()?;
    let v = json::read_open(&raw)?;
    Draft::of(&v, path.parent().unwrap_or(Path::new(".")))
}

#[cfg(test)]
mod tests {
    use super::in_machine_dir;

    #[test]
    fn a_place_is_inside_the_machine_directory_by_identity() {
        let root = std::env::temp_dir().join(format!("galeed-reports-machine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (m, other) = (root.join("machine"), root.join("other"));
        std::fs::create_dir_all(m.join("sub")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        assert!(in_machine_dir(&m.join("sub").join("pack-not-made"), &m));
        assert!(in_machine_dir(&root.join("other").join("..").join("machine").join("pack"), &m), "换一种写法仍在里面");
        assert!(!in_machine_dir(&other.join("pack"), &m));
        assert!(!in_machine_dir(&m.join("pack"), &root.join("absent")), "机器目录不在即无可护");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn the_report_written_out_is_the_latest_the_book_holds_for_the_note() {
        let data = std::env::temp_dir().join(format!("gl-t148-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let me = "0x3333333333333333333333333333333333333333";
        let note = "0x".to_string() + &"ab".repeat(32);
        let row = |report: &[u8]| Value::Obj(vec![(key::NOTE_HASH.to_string(), Value::Str(note.clone())), (key::REPORT.to_string(), Value::Str(hexform::encode(report)))]);
        let book = book_path(&data, me).unwrap();
        crate::kept::rewrite(&crate::kept::changing(), &book, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(vec![row(b"{\"old\":1}"), row(b"{\"resigned\":1}")]))])).unwrap();
        let out = data.join("out");
        let at = export_latest(&data, me, &note, &out).expect("取得出");
        assert_eq!(std::fs::read(&at).unwrap(), b"{\"resigned\":1}", "取的是最新那一行");
        assert_eq!(at, exported_at(&out, &note, b"{\"resigned\":1}"), "名由派遣书定");
        assert!(at.file_name().unwrap().to_string_lossy().starts_with(&format!("{EXPORTED_REPORT}-{}", &note[2..14])), "名随派遣书,不随报告字节");
        assert_eq!(export_latest(&data, me, &note, &out).unwrap(), at, "同一份再取即那一份");
        assert_eq!(export_latest(&data, me, &format!("0x{}", "cd".repeat(32)), &out), Err(R_NOT_SIGNED.to_string()), "没签过即具名拒");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_report_written_out_is_named_by_its_note_whatever_key_sealed_it() {
        let base = std::env::temp_dir().join(format!("gl-t149-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let note = "0x".to_string() + &"ef".repeat(32);
        let (one, two) = (base.join("one"), base.join("two"));
        let (a, b) = (b"{\"draw\":1}".to_vec(), b"{\"draw\":2}".to_vec());
        let at_a = exported_at(&one, &note, &a);
        let at_b = exported_at(&two, &note, &b);
        assert_eq!(at_a.file_name(), at_b.file_name(), "两趟各自落处同名");
        std::fs::create_dir_all(&one).unwrap();
        crate::actions::land_export(&at_a, &a).unwrap();
        assert_eq!(exported_at(&one, &note, &a), at_a, "同字节即那一份");
        let beside = exported_at(&one, &note, &b);
        assert_ne!(beside, at_a, "同一落处另有别的字节即落旁边");
        crate::actions::land_export(&beside, &b).expect("不拒");
        assert_eq!(std::fs::read(&at_a).unwrap(), a, "原名那一份不动");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod hole_tests {
    #[test]
    fn each_hole_names_what_to_scan_for() {
        use galeed_evidence::Hole;
        let p = super::hole_words(&Hole::Positions { expected: 3, actual: 6 });
        assert!(p.contains('3') && p.contains('5') && !p.contains('6'), "{p}");
        assert!(super::hole_words(&Hole::Missing("0xmm".into())).contains("0xmm"));
        assert!(super::hole_words(&Hole::Unproven("0xuu".into())).contains("0xuu"));
    }
}

fn manifest_digest(evidence: &[u8]) -> Result<[u8; 32], galeed_evidence::Fault> {
    galeed_evidence::digest(evidence)
}


#[cfg(test)]
mod kit_name_tests {
    #[test]
    fn a_kit_lists_no_bookkeeping_file_and_a_refused_name_is_said() {
        let dir = std::env::temp_dir().join(format!("galeed-kit-junk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"a").unwrap();
        std::fs::write(dir.join(".DS_Store"), b"x").unwrap();
        std::fs::write(dir.join("sub").join(".DS_Store"), b"x").unwrap();
        let items = super::kit_items(&dir).expect("记账文件不列,其余照列");
        let names: Vec<String> = items.iter().map(|(f, _)| f.name().to_string()).collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names[0].ends_with("a.txt"), "{names:?}");
        std::fs::write(dir.join("报告.txt"), b"b").unwrap();
        let refused = super::kit_items(&dir).expect_err("中文名具名拒");
        assert_eq!(refused, galeed_evidence::Unlisted::NameCharset.name());
        assert!(crate::actions::refusal_key(&refused).is_some(), "拒名有窗上的句子");
        #[cfg(unix)]
        {
            std::fs::remove_file(dir.join("报告.txt")).unwrap();
            std::fs::write(dir.join("a\\b.txt"), b"c").unwrap();
            assert_eq!(super::kit_items(&dir).expect_err("反斜杠具名拒"), galeed_evidence::Unlisted::NamePath.name());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_files_of_a_pack_taking_one_name_refuse_the_pack_by_name() {
        use super::{landing, write_pack, Built, Gate, PLAIN_TYPE, REPORT_FILE};
        use galeed::json::Value;
        let base = std::env::temp_dir().join(format!("galeed-pack-clash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let gate = Gate { items: Vec::new(), pair: String::new(), recipient: None, recipient_ok: false, recipient_refused: None, candidates: Vec::new(), pick: Value::Null, late: false };
        let item = |name: &str, bytes: &[u8]| (galeed_evidence::FileItem::listed(name, bytes, PLAIN_TYPE).expect("a listed file"), bytes.to_vec());
        let built = |files: Vec<(galeed_evidence::FileItem, Vec<u8>)>| Built { gate: gate.clone(), evidence: b"{}".to_vec(), files, extra: Vec::new(), report: b"report".to_vec(), pack: b"pack".to_vec() };
        let clash = base.join("clash");
        let got = write_pack(&clash, &built(vec![item(REPORT_FILE, b"evidence named like the report")]));
        assert!(matches!(got, Err(landing::Trouble::Occupied(_))), "refused by name");
        assert!(!clash.exists(), "nothing lands");
        let left: Vec<_> = std::fs::read_dir(&base).unwrap().flatten().collect();
        assert!(left.is_empty(), "no staging left: {left:?}");
        let fine = base.join("fine");
        write_pack(&fine, &built(vec![item("body.md", b"b")])).expect("lands");
        assert_eq!(std::fs::read(fine.join(REPORT_FILE)).unwrap(), b"report");
        assert_eq!(std::fs::read(fine.join("body.md")).unwrap(), b"b");
        let _ = std::fs::remove_dir_all(&base);
    }

}

#[cfg(test)]
mod recipient_tests {
    use super::*;

    fn note_of(case: &str) -> crate::inbox::Note {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance/evidence-corpus2/audits").join(case);
        let audit = json::read_open(&std::fs::read(&at).unwrap());
        assert!(audit.is_some(), "{}", at.display());
        crate::inbox::Note { hash: String::new(), bytes: Vec::new(), judge: String::new(), verifier: String::new(), protocol: String::new(), case: Value::Null, issued: 0, deadline: 0, scope_md: String::new(), audit, abandoned: false, current: None }
    }

    fn gate_of(p: Picked) -> Gate {
        Gate { items: Vec::new(), pair: galeed_papers::pair::Verdict::Paired.name().to_string(), recipient: p.binding.map(|b| b.recipient().to_string()), recipient_ok: p.ok, recipient_refused: p.refused, candidates: p.candidates, pick: p.face, late: false }
    }

    #[test]
    fn a_courtevidence_1_recipient_at_the_top_is_refused_by_its_own_name() {
        let p = recipient_of(&note_of("a057_v1_recipient_at_top.json"), None);
        assert!(p.binding.as_ref().is_some_and(|b| !b.recipient_form()), "the top binding is picked, form-outside, never skipped");
        assert_eq!((p.ok, p.refused), (false, Some(R_RECIPIENT_FORM)));
        let gate = gate_of(p);
        assert!(!all_green(&gate));
        assert_eq!(gate_refusal(&gate), Some(R_RECIPIENT_FORM), "named, not the bare gate refusal");
        assert_eq!(gate_face(&gate).get(RECIPIENT_REFUSED).and_then(Value::as_str), Some(R_RECIPIENT_FORM));
        assert!(crate::actions::refusal_key(R_RECIPIENT_FORM).is_some(), "the name has its sentence");
    }

    #[test]
    fn a_person_choosing_a_form_outside_candidate_is_refused_by_name() {
        let note = note_of("a059_fork_formed_and_v1_recipient.json");
        let unchosen = recipient_of(&note, None);
        assert!(unchosen.binding.is_none() && unchosen.refused.is_none(), "nobody chose: no binding, the bare gate");
        let outside = unchosen.candidates.iter().find(|c| !galeed_evidence::recipient_form(c)).cloned().expect("the fork lists the courtevidence/1 binding");
        let formed = unchosen.candidates.iter().find(|c| galeed_evidence::recipient_form(c)).cloned().expect("and the formed one");
        let p = recipient_of(&note, Some(&outside));
        assert_eq!((p.ok, p.refused), (false, Some(R_RECIPIENT_FORM)));
        assert_eq!(gate_refusal(&gate_of(p)), Some(R_RECIPIENT_FORM));
        let p = recipient_of(&note, Some(&formed));
        assert_eq!(p.refused, galeed_evidence::usable(&formed).err().map(recipient_refusal), "the formed one answers what the predicate answers");
        assert_eq!(p.ok, p.refused.is_none());
    }

    #[test]
    fn each_unusable_recipient_has_its_own_name_and_sentence() {
        use galeed_evidence::Refused;
        let names: Vec<&str> = [Refused::RecipientForm, Refused::Modulus, Refused::SmallOrder].into_iter().map(recipient_refusal).collect();
        assert_eq!(names, vec![R_RECIPIENT_FORM, R_RECIPIENT_MODULUS, R_RECIPIENT_SMALL_ORDER]);
        for n in names {
            assert!(crate::actions::refusal_key(n).is_some(), "{n}");
        }
        let none = Gate { items: Vec::new(), pair: galeed_papers::pair::Verdict::Paired.name().to_string(), recipient: None, recipient_ok: false, recipient_refused: None, candidates: Vec::new(), pick: Value::Null, late: false };
        assert_eq!(gate_refusal(&none), Some(R_GATE));
        assert!(gate_face(&none).get(RECIPIENT_REFUSED).is_none(), "the face grows the member only when refused");
    }
}
