#![forbid(unsafe_code)]

pub mod answer;
pub mod harness;

use galeed::audit::{self, Input};
use galeed::body;
use galeed::cryptox;
use galeed::envelope;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed::token::Token;
use std::collections::BTreeSet;

pub const SPEC: &str = "courtevidence/1";

pub mod key {
    pub const SPEC: &str = "spec";
    pub const SUBJECT: &str = "subjectRef";
    pub const PARTY: &str = "party";
    pub const FILES: &str = "files";
    pub const NOTE: &str = "note_md";
    pub const NAME: &str = "name";
    pub const SHA256: &str = "sha256";
    pub const BYTES: &str = "bytes";
    pub const MEDIA_TYPE: &str = "mediaType";
    pub const ZIKARON: &str = "zikaron";
    pub const ROOT: &str = "root";
    pub const CHAIN_ID: &str = "chainId";
    pub const TX: &str = "tx";
    pub const ENTRY: &str = "entry";
    pub const SEQ: &str = "seq";
    pub const RECIPIENT: &str = "recipient";
    pub const EFFECTIVE: &str = "effective";
    pub const ENTRY_ID: &str = "entry_id";
    pub const POSITION: &str = "position";
    pub const HARD: &str = "hard";
    pub const FINDINGS: &str = "findings";
    pub const EXCLUDED: &str = "excluded";
    pub const MALFORMED: &str = "malformed";
    pub const MISSING: &str = "missing";
    pub const UNPROVEN: &str = "unproven";
    pub const ANCHORED: &str = "anchored";
    pub const HASH: &str = "hash";
    pub const EXPECTED: &str = "expected";
    pub const ACTUAL: &str = "actual";
}

const REQUIRED: [&str; 4] = [key::SPEC, key::SUBJECT, key::PARTY, key::FILES];
const FILE_MEMBERS: [&str; 4] = [key::NAME, key::SHA256, key::BYTES, key::MEDIA_TYPE];
const ZIKARON_MEMBERS: [&str; 4] = [key::ROOT, key::CHAIN_ID, key::TX, key::ENTRY];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zikaron {
    pub root: String,
    pub chain_id: u64,
    pub tx: String,
    pub entry: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileItem {
    name: String,
    sha256: String,
    bytes: u64,
    media_type: String,
    zikaron: Option<Zikaron>,
}

impl FileItem {
    pub fn listed(name: &str, bytes: &[u8], media_type: &str) -> Result<FileItem, Unlisted> {
        file_name(name)?;
        if media_type.is_empty() || !json::is_skeleton(media_type) {
            return Err(Unlisted::MediaType);
        }
        Ok(FileItem { name: name.to_string(), sha256: hexform::encode(&cryptox::sha256(bytes)), bytes: bytes.len() as u64, media_type: media_type.to_string(), zikaron: None })
    }

    pub fn with_zikaron(mut self, z: Zikaron) -> FileItem {
        self.zikaron = Some(z);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    pub fn media_type(&self) -> &str {
        &self.media_type
    }
    pub fn zikaron(&self) -> Option<&Zikaron> {
        self.zikaron.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub subject_ref: Value,
    pub party: String,
    pub files: Vec<FileItem>,
    pub note_md: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlisted {
    NameEmpty,
    NameCharset,
    NamePath,
    NameJunk,
    MediaType,
}

impl Unlisted {
    pub const fn name(self) -> &'static str {
        match self {
            Unlisted::NameEmpty => "file-name-empty",
            Unlisted::NameCharset => "file-name-charset",
            Unlisted::NamePath => "file-name-path",
            Unlisted::NameJunk => "file-name-junk",
            Unlisted::MediaType => "file-media-type",
        }
    }
}

pub const JUNK_SEGMENTS: [&str; 1] = [".DS_Store"];

pub fn file_name(name: &str) -> Result<(), Unlisted> {
    if name.is_empty() {
        return Err(Unlisted::NameEmpty);
    }
    if !json::is_skeleton(name) {
        return Err(Unlisted::NameCharset);
    }
    if name.contains(['\\', ':']) || name.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..") {
        return Err(Unlisted::NamePath);
    }
    if name.split('/').any(|seg| JUNK_SEGMENTS.contains(&seg)) {
        return Err(Unlisted::NameJunk);
    }
    Ok(())
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Canonical(Token),
    Manifest,
    Missing,
    Closed,
    Spec,
    Subject,
    Party,
    Files,
    Note,
    File(usize),
    FileMissing(usize),
    FileClosed(usize),
    FileName(usize),
    FileSha256(usize),
    FileBytes(usize),
    FileMediaType(usize),
    FileZikaron(usize),
}

impl Fault {
    pub const fn name(&self) -> &'static str {
        match self {
            Fault::Canonical(t) => t.name(),
            Fault::Manifest => "E_MANIFEST",
            Fault::Missing => "E_MANIFEST_MISSING",
            Fault::Closed => "E_MANIFEST_CLOSED",
            Fault::Spec => "E_MANIFEST_SPEC",
            Fault::Subject => "E_MANIFEST_SUBJECT",
            Fault::Party => "E_MANIFEST_PARTY",
            Fault::Files => "E_MANIFEST_FILES",
            Fault::Note => "E_MANIFEST_NOTE",
            Fault::File(_) => "E_FILE",
            Fault::FileMissing(_) => "E_FILE_MISSING",
            Fault::FileClosed(_) => "E_FILE_CLOSED",
            Fault::FileName(_) => "E_FILE_NAME",
            Fault::FileSha256(_) => "E_FILE_SHA256",
            Fault::FileBytes(_) => "E_FILE_BYTES",
            Fault::FileMediaType(_) => "E_FILE_MEDIATYPE",
            Fault::FileZikaron(_) => "E_FILE_ZIKARON",
        }
    }

    pub const fn index(&self) -> Option<usize> {
        match self {
            Fault::File(i) | Fault::FileMissing(i) | Fault::FileClosed(i) | Fault::FileName(i) | Fault::FileSha256(i) | Fault::FileBytes(i) | Fault::FileMediaType(i) | Fault::FileZikaron(i) => Some(*i),
            _ => None,
        }
    }
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn zikaron_value(z: &Zikaron) -> Value {
    Value::Obj(vec![(key::CHAIN_ID.into(), Value::Int(z.chain_id)), (key::ENTRY.into(), s(&z.entry)), (key::ROOT.into(), s(&z.root)), (key::TX.into(), s(&z.tx))])
}

pub fn build(m: &Manifest) -> Result<Vec<u8>, galeed::token::Token> {
    let files: Vec<Value> = m
        .files
        .iter()
        .map(|f| {
            let mut item = vec![(key::NAME.into(), s(&f.name)), (key::SHA256.into(), s(&f.sha256)), (key::BYTES.into(), Value::Int(f.bytes)), (key::MEDIA_TYPE.into(), s(&f.media_type))];
            if let Some(z) = &f.zikaron {
                item.push((key::ZIKARON.into(), zikaron_value(z)));
            }
            Value::Obj(item)
        })
        .collect();
    let mut members = vec![(key::SPEC.to_string(), s(SPEC)), (key::SUBJECT.to_string(), m.subject_ref.clone()), (key::PARTY.to_string(), s(&m.party)), (key::FILES.to_string(), Value::Arr(files))];
    if let Some(n) = &m.note_md {
        members.push((key::NOTE.to_string(), s(n)));
    }
    json::canonical(&Value::Obj(members))
}

fn lower_hex_bytes(v: &Value) -> bool {
    v.as_str().and_then(|t| t.strip_prefix("0x")).is_some_and(|d| d.len() % 2 == 0 && d.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn zikaron_form(v: &Value) -> Option<Zikaron> {
    let m = v.as_obj()?;
    if m.len() != ZIKARON_MEMBERS.len() || ZIKARON_MEMBERS.iter().any(|k| v.get(k).is_none()) {
        return None;
    }
    let Some(Value::Int(chain_id)) = v.get(key::CHAIN_ID) else { return None };
    let root = v.get(key::ROOT).filter(|x| body::is_hex20(x))?.as_str()?.to_string();
    let tx = v.get(key::TX).filter(|x| body::is_hex32(x))?.as_str()?.to_string();
    let entry = v.get(key::ENTRY).filter(|x| lower_hex_bytes(x))?.as_str()?.to_string();
    Some(Zikaron { root, chain_id: *chain_id, tx, entry })
}


fn file_item(i: usize, v: &Value) -> Result<FileItem, Fault> {
    let m = v.as_obj().ok_or(Fault::File(i))?;
    if FILE_MEMBERS.iter().any(|k| v.get(k).is_none()) {
        return Err(Fault::FileMissing(i));
    }
    if m.iter().any(|(k, _)| !FILE_MEMBERS.contains(&k.as_str()) && k != key::ZIKARON) {
        return Err(Fault::FileClosed(i));
    }
    let name = v.get(key::NAME).filter(|x| body::is_skeleton_nonempty(x)).and_then(Value::as_str).ok_or(Fault::FileName(i))?;
    let sha256 = v.get(key::SHA256).filter(|x| body::is_hex32(x)).and_then(Value::as_str).ok_or(Fault::FileSha256(i))?;
    let Some(Value::Int(bytes)) = v.get(key::BYTES) else { return Err(Fault::FileBytes(i)) };
    let media_type = v.get(key::MEDIA_TYPE).filter(|x| body::is_skeleton_nonempty(x)).and_then(Value::as_str).ok_or(Fault::FileMediaType(i))?;
    let zikaron = match v.get(key::ZIKARON) {
        None => None,
        Some(z) => Some(zikaron_form(z).ok_or(Fault::FileZikaron(i))?),
    };
    Ok(FileItem { name: name.to_string(), sha256: sha256.to_string(), bytes: *bytes, media_type: media_type.to_string(), zikaron })
}

pub fn check(b: &[u8]) -> Result<Manifest, Fault> {
    let (v, items) = manifest_root(b)?;
    let files = items.iter().enumerate().map(|(i, x)| file_item(i, x)).collect::<Result<Vec<_>, _>>()?;
    manifest_rest(&v, files)
}


fn manifest_root(b: &[u8]) -> Result<(Value, Vec<Value>), Fault> {
    let v = json::accept(b).map_err(Fault::Canonical)?;
    let m = v.as_obj().ok_or(Fault::Manifest)?;
    if REQUIRED.iter().any(|k| v.get(k).is_none()) {
        return Err(Fault::Missing);
    }
    if m.len() != REQUIRED.len() + usize::from(v.get(key::NOTE).is_some()) {
        return Err(Fault::Closed);
    }
    if v.get(key::SPEC).and_then(Value::as_str) != Some(SPEC) {
        return Err(Fault::Spec);
    }
    if !v.get(key::SUBJECT).is_some_and(body::subject_ref) {
        return Err(Fault::Subject);
    }
    if !v.get(key::PARTY).is_some_and(body::is_hex20) {
        return Err(Fault::Party);
    }
    let Some(Value::Arr(items)) = v.get(key::FILES) else { return Err(Fault::Files) };
    let items = items.clone();
    Ok((v, items))
}

fn manifest_rest(v: &Value, files: Vec<FileItem>) -> Result<Manifest, Fault> {
    let note_md = match v.get(key::NOTE) {
        None => None,
        Some(Value::Str(n)) => Some(n.clone()),
        Some(_) => return Err(Fault::Note),
    };
    let subject_ref = v.get(key::SUBJECT).cloned().unwrap_or(Value::Null);
    let party = v.get(key::PARTY).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(Manifest { subject_ref, party, files, note_md })
}

pub fn digest(b: &[u8]) -> Result<[u8; 32], Fault> {
    check(b)?;
    Ok(cryptox::sha256(b))
}

pub fn file_view(b: &[u8]) -> (u64, [u8; 32]) {
    (b.len() as u64, cryptox::sha256(b))
}

const HRP: &str = "age";
const BECH32_ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
pub const RECIPIENT_LEN: usize = 62;

fn polymod(values: impl Iterator<Item = u8>) -> u32 {
    const GEN: [u32; 5] = [0x3b6a_57b2, 0x2650_8e6d, 0x1ea1_19fa, 0x3d42_33dd, 0x2a14_62b3];
    let mut chk: u32 = 1;
    for v in values {
        let top = chk >> 25;
        chk = ((chk & 0x01ff_ffff) << 5) ^ u32::from(v);
        for (i, g) in GEN.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                chk ^= g;
            }
        }
    }
    chk
}

pub fn recipient_key(r: &str) -> Option<[u8; 32]> {
    let b = r.as_bytes();
    if b.len() != RECIPIENT_LEN || !b.iter().all(|c| *c <= 0x7e) || !r.starts_with("age1") {
        return None;
    }
    let groups: Vec<u8> = b[HRP.len() + 1..].iter().map(|c| BECH32_ALPHABET.iter().position(|a| a == c).map(|p| p as u8)).collect::<Option<_>>()?;
    let expand = HRP.bytes().map(|c| c >> 5).chain(std::iter::once(0)).chain(HRP.bytes().map(|c| c & 31));
    if polymod(expand.chain(groups.iter().copied())) != 1 {
        return None;
    }
    key_bytes(&groups)
}


fn key_bytes(groups: &[u8]) -> Option<[u8; 32]> {
    let mut acc: u32 = 0;
    let mut bits = 0;
    let mut out = Vec::with_capacity(32);
    for g in &groups[..52] {
        acc = (acc << 5) | u32::from(*g);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (bits == 4 && acc == 0).then(|| out.try_into().ok()).flatten()
}

pub fn recipient_form(r: &str) -> bool {
    recipient_key(r).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    seq: u64,
    entry_id: String,
    recipient: String,
    effective: u64,
    recipient_form: bool,
}

impl Binding {
    pub fn seq(&self) -> u64 {
        self.seq
    }
    pub fn entry_id(&self) -> &str {
        &self.entry_id
    }
    pub fn recipient(&self) -> &str {
        &self.recipient
    }
    pub fn effective(&self) -> u64 {
        self.effective
    }
    pub fn recipient_form(&self) -> bool {
        self.recipient_form
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Fork,
    Gap,
    Broken,
}

impl Reason {
    pub const fn name(self) -> &'static str {
        match self {
            Reason::Fork => "fork",
            Reason::Gap => "gap",
            Reason::Broken => "broken",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hole {
    Positions { expected: u64, actual: u64 },
    Missing(String),
    Unproven(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    One(Binding),
    Candidates { reason: Reason, list: Vec<Binding>, holes: Vec<Hole> },
    None,
    Unread,
}

impl Pick {
    pub const ONE: &'static str = "one";
    pub const CANDIDATES: &'static str = "candidates";
    pub const NONE: &'static str = "none";
    pub const UNREAD: &'static str = "unread";

    pub const fn name(&self) -> &'static str {
        match self {
            Pick::One(_) => Pick::ONE,
            Pick::Candidates { .. } => Pick::CANDIDATES,
            Pick::None => Pick::NONE,
            Pick::Unread => Pick::UNREAD,
        }
    }
}

fn int(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

fn rows<'a>(report: &'a Value, k: &str) -> &'a [Value] {
    match report.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn column(report: &Value, list: &str, k: &str) -> BTreeSet<String> {
    rows(report, list).iter().filter_map(|r| r.get(k).and_then(Value::as_str)).map(str::to_string).collect()
}

fn bindings(input: &Input, report: &Value) -> Vec<Binding> {
    let anchored = column(report, key::ANCHORED, key::ENTRY_ID);
    let mut out = Vec::new();
    for b in audit::carried(input) {
        let Ok(e) = envelope::accept(b) else { continue };
        let entry_id = hexform::encode(&e.entry_id);
        if !anchored.contains(&entry_id) || e.value.get("entryType").and_then(Value::as_str) != Some(body::KEYBINDING) {
            continue;
        }
        let bd = e.value.get("body");
        let recipient = bd.and_then(|x| x.get(key::RECIPIENT)).and_then(Value::as_str).unwrap_or_default().to_string();
        out.push(Binding {
            seq: int(e.value.get(key::SEQ)).unwrap_or_default(),
            entry_id,
            recipient_form: recipient_form(&recipient),
            recipient,
            effective: int(bd.and_then(|x| x.get(key::EFFECTIVE))).unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| b.seq.cmp(&a.seq).then_with(|| a.entry_id.as_bytes().cmp(b.entry_id.as_bytes())));
    out
}

pub fn holes(report: &Value) -> Vec<Hole> {
    let mut read = column(report, key::ANCHORED, key::ENTRY_ID);
    read.extend(column(report, key::MALFORMED, key::ENTRY_ID));
    read.extend(column(report, key::EXCLUDED, key::ENTRY_ID));
    let mut out: Vec<Hole> = rows(report, key::FINDINGS)
        .iter()
        .filter(|f| f.get(key::NAME).and_then(Value::as_str) == Some(audit::SEQ_GAP))
        .map(|f| Hole::Positions { expected: int(f.get(key::EXPECTED)).unwrap_or_default(), actual: int(f.get(key::ACTUAL)).unwrap_or_default() })
        .collect();
    out.extend(column(report, key::MISSING, key::HASH).into_iter().filter(|h| !read.contains(h)).map(Hole::Missing));
    out.extend(column(report, key::UNPROVEN, key::HASH).into_iter().filter(|h| !read.contains(h)).map(Hole::Unproven));
    out
}


pub fn pick(input: &Value) -> Pick {
    match audit::read_input(input) {
        Some(i) => pick_of(&i),
        None => Pick::Unread,
    }
}

pub fn pick_of(input: &Input) -> Pick {
    let report = audit::audit(input);
    let mut list = bindings(input, &report);
    let Some(top) = list.first().map(|b| b.seq) else { return Pick::None };
    let findings = rows(&report, key::FINDINGS);
    let named = |n: &'static str| findings.iter().filter(move |f| f.get(key::NAME).and_then(Value::as_str) == Some(n));
    if named(audit::EQUIVOCATION).any(|f| int(f.get(key::POSITION)) == Some(top)) {
        return Pick::Candidates { reason: Reason::Fork, list, holes: Vec::new() };
    }
    let gap = holes(&report);
    if !gap.is_empty() {
        return Pick::Candidates { reason: Reason::Gap, list, holes: gap };
    }
    if findings.iter().any(|f| matches!(f.get(key::HARD), Some(Value::Bool(true)))) {
        return Pick::Candidates { reason: Reason::Broken, list, holes: Vec::new() };
    }
    Pick::One(list.remove(0))
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    RecipientForm,
    SmallOrder,
}

impl Refused {
    pub const fn name(self) -> &'static str {
        match self {
            Refused::RecipientForm => "recipient-form",
            Refused::SmallOrder => "small-order",
        }
    }
}

const SMALL_ORDER: [[u8; 32]; 7] = [
    [0; 32],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0xe0, 0xeb, 0x7a, 0x7c, 0x3b, 0x41, 0xb8, 0xae, 0x16, 0x56, 0xe3, 0xfa, 0xf1, 0x9f, 0xc4, 0x6a, 0xda, 0x09, 0x8d, 0xeb, 0x9c, 0x32, 0xb1, 0xfd, 0x86, 0x62, 0x05, 0x16, 0x5f, 0x49, 0xb8, 0x00],
    [0x5f, 0x9c, 0x95, 0xbc, 0xa3, 0x50, 0x8c, 0x24, 0xb1, 0xd0, 0xb1, 0x55, 0x9c, 0x83, 0xef, 0x5b, 0x04, 0x44, 0x5c, 0xc4, 0x58, 0x1c, 0x8e, 0x86, 0xd8, 0x22, 0x4e, 0xdd, 0xd0, 0x9f, 0x11, 0x57],
    [0xec, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
    [0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
    [0xee, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
];

fn small_order(key: &[u8; 32]) -> bool {
    let mut k = *key;
    k[31] &= 0x7f;
    SMALL_ORDER.contains(&k)
}

pub fn usable(recipient: &str) -> Result<[u8; 32], Refused> {
    let key = recipient_key(recipient).ok_or(Refused::RecipientForm)?;
    if small_order(&key) {
        return Err(Refused::SmallOrder);
    }
    Ok(key)
}


pub(crate) fn encrypt_to(recipient: &str, plaintext: &[u8]) -> Result<Vec<u8>, Refused> {
    usable(recipient)?;
    cryptox::age_encrypt(recipient, plaintext).ok_or(Refused::RecipientForm)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsealed {
    Recipient(Refused),
    Listing(Unlisted),
}

impl Unsealed {
    pub const fn name(self) -> &'static str {
        match self {
            Unsealed::Recipient(r) => r.name(),
            Unsealed::Listing(u) => u.name(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub item: FileItem,
    pub ciphertext: Vec<u8>,
}

pub fn seal(to: &Binding, name: &str, media_type: &str, plaintext: &[u8]) -> Result<Sealed, Unsealed> {
    let item = FileItem::listed(name, plaintext, media_type).map_err(Unsealed::Listing)?;
    let ciphertext = encrypt_to(&to.recipient, plaintext).map_err(Unsealed::Recipient)?;
    Ok(Sealed { item, ciphertext })
}

pub fn decrypt(identity: &cryptox::AgeIdentity, ciphertext: &[u8]) -> Option<Vec<u8>> {
    cryptox::age_decrypt(identity, ciphertext)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject() -> Value {
        Value::Obj(vec![("kind".into(), s("hash")), ("sha256".into(), s(&format!("0x{}", "1".repeat(64))))])
    }

    fn party() -> String {
        format!("0x{}", "a".repeat(40))
    }

    #[test]
    fn manifest_order_index_and_the_zikaron_member() {
        let a = FileItem::listed("a.pdf", b"one", "application/pdf").unwrap();
        let z = Zikaron { root: party(), chain_id: 0, tx: format!("0x{}", "3".repeat(64)), entry: "0x".into() };
        let m = Manifest { subject_ref: subject(), party: party(), files: vec![a.clone(), a.clone().with_zikaron(z.clone())], note_md: Some("附注".into()) };
        let b = build(&m).unwrap();
        assert_eq!(check(&b), Ok(m.clone()), "第五员在场照收,`0x` 是空字节");
        assert_eq!(digest(&b).unwrap(), cryptox::sha256(&b));
        let bad = String::from_utf8(b.clone()).unwrap().replacen(r#""entry":"0x""#, r#""entry":"0X""#, 1);
        let f = check(bad.as_bytes()).unwrap_err();
        assert_eq!((f.name(), f.index()), ("E_FILE_ZIKARON", Some(1)), "第五员形外,携序号");
        let extra = String::from_utf8(b).unwrap().replacen(r#""entry":"0x","#, r#""entry":"0x","note_md":"x","#, 1);
        let f = check(extra.as_bytes()).unwrap_err();
        assert_eq!((f.name(), f.index()), ("E_FILE_ZIKARON", Some(1)), "_md 键在封闭表里照该表拒,不报字符集");
        assert_eq!(check(b"{\"spec\":\"courtevidence/1\"}").unwrap_err().name(), "E_MANIFEST_MISSING");
        assert_eq!(check(b" {}").unwrap_err().name(), "E_NOT_CANONICAL");
    }

    #[test]
    fn a_file_is_listed_by_its_plaintext_under_a_name_every_recipient_can_unpack() {
        let f = FileItem::listed("photos/door-1.jpg", b"bytes", "image/jpeg").unwrap();
        assert_eq!((f.sha256(), f.bytes()), (hexform::encode(&cryptox::sha256(b"bytes")).as_str(), 5));
        assert_eq!(FileItem::listed("现场照片.jpg", b"x", "image/jpeg"), Err(Unlisted::NameCharset), "中文名加文件时当场拒,不留到整份清单末步");
        assert_eq!(file_name("a\\b"), Err(Unlisted::NamePath));
        assert_eq!(file_name("C:x"), Err(Unlisted::NamePath));
        assert_eq!(file_name("/abs"), Err(Unlisted::NamePath));
        assert_eq!(file_name("a/../b"), Err(Unlisted::NamePath));
        assert_eq!(file_name("dir/.DS_Store"), Err(Unlisted::NameJunk));
        assert_eq!(file_name(""), Err(Unlisted::NameEmpty));
        assert_eq!(file_name("a b.txt"), Ok(()), "空格在 skeleton 之内");
    }

    #[test]
    fn recipient_form_and_age() {
        let id = cryptox::AgeIdentity::generate();
        let r = id.recipient();
        assert!(recipient_form(&r));
        assert!(!recipient_form(&r.to_ascii_uppercase()), "大写不收");
        let mut flipped = r.clone().into_bytes();
        flipped[10] = if flipped[10] == b'q' { b'p' } else { b'q' };
        assert!(!recipient_form(std::str::from_utf8(&flipped).unwrap()), "校验和");
        let ct = encrypt_to(&r, b"findings").unwrap();
        assert_eq!(decrypt(&id, &ct), Some(b"findings".to_vec()));
        assert_eq!(decrypt(&cryptox::AgeIdentity::generate(), &ct), None);
        assert_eq!(encrypt_to("not-a-recipient", b"x"), Err(Refused::RecipientForm));
        let data = "q".repeat(52);
        let zero = format!("age1{data}{}", checksum_for(&data));
        assert!(recipient_form(&zero), "全零钥成形");
        assert_eq!(usable(&zero), Err(Refused::SmallOrder), "小阶点响亮地拒,不中止");
        assert_eq!(encrypt_to(&zero, b"x"), Err(Refused::SmallOrder));
    }

    mod fixtures {
        use galeed::cryptox::Privkey;
        use galeed::hexform;
        use galeed::json::{self, Value};

        pub fn key(n: u8) -> Privkey {
            let mut k = [0u8; 32];
            k[31] = n;
            Privkey::from_bytes(&k).unwrap()
        }
        pub fn addr(k: &Privkey) -> String {
            hexform::encode(&k.address())
        }
        pub fn entry(k: &Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: &str) -> Vec<u8> {
            let mut six = vec![
                ("body".to_string(), json::read(body.as_bytes()).unwrap()),
                ("entryType".to_string(), Value::Str(entry_type.into())),
                ("judge".to_string(), Value::Str(addr(k))),
                ("prev".to_string(), prev.map_or(Value::Null, |p| Value::Str(p.into()))),
                ("seq".to_string(), Value::Int(seq)),
                ("spec".to_string(), Value::Str(galeed::LAW.into())),
            ];
            let signed = galeed::sign::sign_as(k, &json::canonical(&Value::Obj(six.clone())).unwrap(), galeed::literals::SEAT_JUDGE, galeed::LAW).unwrap();
            six.push(("sig".to_string(), Value::Str(hexform::encode(&signed.sig))));
            json::canonical(&Value::Obj(six)).unwrap()
        }
        pub fn id(b: &[u8]) -> String {
            hexform::encode(&galeed::cryptox::sha256(b))
        }
        pub fn record(n: u64, sender: &str, verdict: &str, hash: &str, carried: Option<&[u8]>) -> String {
            let entry = carried.map(|b| format!(r#","entry":"{}""#, hexform::encode(b))).unwrap_or_default();
            format!(r#"{{"chainId":1,"blockNumber":{n},"blockTimestamp":{n},"tx":"0x{n:064x}","sender":"{sender}","hash":"{hash}","verdict":"{verdict}"{entry}}}"#)
        }
        pub fn input(root: &str, records: &[String], senders: &[String]) -> Value {
            let mut s: Vec<String> = senders.to_vec();
            s.sort();
            s.dedup();
            let senders = s.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(",");
            let text = format!(r#"{{"root":"{root}","anchors":[{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":100,"registries":[],"senders":[{senders}]}}]}}}}"#, records.join(","));
            json::read_open(text.as_bytes()).unwrap()
        }
    }

    #[test]
    fn the_pick_reads_the_scan_and_names_its_holes() {
        use fixtures::*;
        let (k, n) = (key(1), key(2));
        let (j, jn) = (addr(&k), addr(&n));
        let first = cryptox::AgeIdentity::generate().recipient();
        let g = entry(&k, 0, None, "genesis", r#"{"statement_md":""}"#);
        let b1 = entry(&k, 1, Some(&id(&g)), "keybinding", &format!(r#"{{"effective":1,"recipient":"{first}"}}"#));
        let counted = |n: u64, b: &[u8]| record(n, &j, "counted", &id(b), Some(b));
        assert_eq!(pick(&Value::Null), Pick::Unread, "不是审计输入即 unread");
        let one = pick(&input(&j, &[counted(1, &g), counted(2, &b1)], &[j.clone()]));
        assert!(matches!(&one, Pick::One(b) if b.recipient() == first && b.seq() == 1));
        assert_eq!(pick(&input(&j, &[counted(1, &g)], &[j.clone()])), Pick::None);
        let lost = record(3, &j, "counted", &format!("0x{}", "9".repeat(64)), None);
        let gap = pick(&input(&j, &[counted(1, &g), counted(2, &b1), lost], &[j.clone()]));
        assert!(matches!(&gap, Pick::Candidates { reason: Reason::Gap, holes, .. } if holes == &vec![Hole::Missing(format!("0x{}", "9".repeat(64)))]));
        let b2 = entry(&k, 2, Some(&id(&b1)), "keybinding", &format!(r#"{{"effective":2,"recipient":"{first}"}}"#));
        let void = record(4, &j, "VOID", &id(&b2), Some(&b2));
        assert!(matches!(pick(&input(&j, &[counted(1, &g), counted(2, &b1), void], &[j.clone()])), Pick::One(b) if b.seq() == 1), "只由 VOID 携带的后续绑定不造洞");
        let s = entry(&k, 2, Some(&id(&b1)), "succession", &format!(r#"{{"effective":1,"kind":"keyrotation","statement_md":"","to":"{jn}"}}"#));
        let b3 = entry(&n, 3, Some(&id(&s)), "keybinding", &format!(r#"{{"effective":3,"recipient":"{first}"}}"#));
        let recs = vec![counted(1, &g), counted(2, &b1), counted(3, &s), record(5, &jn, "counted", &id(&b3), Some(&b3))];
        assert!(matches!(pick(&input(&j, &recs, &[j.clone(), jn.clone()])), Pick::One(b) if b.seq() == 3), "以根读,换钥后的新绑定是当前的");
        assert!(matches!(pick(&input(&jn, &recs, &[j.clone(), jn.clone()])), Pick::Candidates { reason: Reason::Gap, .. }), "以当前钥作根:有绑定即 gap");
        assert_eq!(pick(&input(&jn, &[counted(1, &g)], &[j.clone(), jn.clone()])), Pick::None, "以当前钥作根且无绑定即 none");
    }

    #[test]
    fn seal_lists_the_plaintext_and_encrypts_only_to_a_picked_binding() {
        use fixtures::*;
        let k = key(1);
        let j = addr(&k);
        let id_age = cryptox::AgeIdentity::generate();
        let g = entry(&k, 0, None, "genesis", r#"{"statement_md":""}"#);
        let b1 = entry(&k, 1, Some(&id(&g)), "keybinding", &format!(r#"{{"effective":1,"recipient":"{}"}}"#, id_age.recipient()));
        let recs = vec![record(1, &j, "counted", &id(&g), Some(&g)), record(2, &j, "counted", &id(&b1), Some(&b1))];
        let Pick::One(to) = pick(&input(&j, &recs, &[j.clone()])) else { panic!("应挑出一枚") };
        let sealed = seal(&to, "report.txt", "text/plain", b"plain findings").unwrap();
        assert_eq!(sealed.item.sha256(), hexform::encode(&cryptox::sha256(b"plain findings")), "清单登明文摘要");
        assert_eq!(decrypt(&id_age, &sealed.ciphertext), Some(b"plain findings".to_vec()));
        assert_eq!(seal(&to, "报告.txt", "text/plain", b"x"), Err(Unsealed::Listing(Unlisted::NameCharset)));
        let data = "q".repeat(52);
        let zero = format!("age1{data}{}", checksum_for(&data));
        let bz = entry(&k, 2, Some(&id(&b1)), "keybinding", &format!(r#"{{"effective":2,"recipient":"{zero}"}}"#));
        let recs = vec![record(1, &j, "counted", &id(&g), Some(&g)), record(2, &j, "counted", &id(&b1), Some(&b1)), record(3, &j, "counted", &id(&bz), Some(&bz))];
        let Pick::One(to) = pick(&input(&j, &recs, &[j.clone()])) else { panic!("应挑出顶上那一枚") };
        assert!(to.recipient_form(), "形合;用不用得上是 §3.3 的");
        assert_eq!(seal(&to, "report.txt", "text/plain", b"x"), Err(Unsealed::Recipient(Refused::SmallOrder)));
    }

    fn checksum_for(data: &str) -> String {
        let groups: Vec<u8> = data.bytes().map(|c| BECH32_ALPHABET.iter().position(|a| *a == c).unwrap() as u8).collect();
        let expand: Vec<u8> = HRP.bytes().map(|c| c >> 5).chain(std::iter::once(0)).chain(HRP.bytes().map(|c| c & 31)).collect();
        let pm = polymod(expand.into_iter().chain(groups).chain([0u8; 6])) ^ 1;
        (0..6).map(|i| char::from(BECH32_ALPHABET[((pm >> (5 * (5 - i))) & 31) as usize])).collect()
    }
}
