use galeed_glue::landing;
use galeed_store::identity::{bed, BedError};
use galeed_store::local;
use galeed_store::places;
use galeed_store::{Stored, Trouble};
use galeed::cryptox;
use galeed::hexform;
use galeed::json::{self, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const KEY_IDENTITY: &str = "identity";
pub const KEY_FILES: &str = "files";
pub const KEY_PATH: &str = "path";
pub const KEY_SHA256: &str = "sha256";
pub const KEY_BYTES: &str = "bytes";
pub const R_CLASHES: &str = "retrieve-clashes";
pub const DEPTH_MAX: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BundleError {
    BadAddr(String),
    Symlink(String),
    TooDeep(String),
    Unclean(String),
    Manifest(String),
    Identity { said: String, want: String },
    Missing(String),
    Extra(String),
    Mismatch(String),
    Bed(BedError),
    Append(Trouble),
    Occupied(String),
    Clashes(Vec<String>),
    Swap(Value),
    Io(String),
    IoAt { file: String, said: String },
}

impl BundleError {
    pub fn kind(&self) -> &'static str {
        match self {
            BundleError::BadAddr(_) => "bad-addr",
            BundleError::Symlink(_) => "symlink",
            BundleError::TooDeep(_) => "too-deep",
            BundleError::Unclean(_) => "unclean",
            BundleError::Manifest(_) => "manifest",
            BundleError::Identity { .. } => "identity",
            BundleError::Missing(_) => "missing",
            BundleError::Extra(_) => "extra",
            BundleError::Mismatch(_) => "mismatch",
            BundleError::Bed(_) => "bed",
            BundleError::Append(_) => "append",
            BundleError::Occupied(_) => galeed_glue::pack::R_OCCUPIED,
            BundleError::Clashes(_) => R_CLASHES,
            BundleError::Swap(_) => "swap",
            BundleError::Io(_) | BundleError::IoAt { .. } => "io",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("error".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            BundleError::BadAddr(s)
            | BundleError::Symlink(s)
            | BundleError::TooDeep(s)
            | BundleError::Unclean(s)
            | BundleError::Manifest(s)
            | BundleError::Missing(s)
            | BundleError::Extra(s)
            | BundleError::Mismatch(s)
            | BundleError::Occupied(s)
            | BundleError::Io(s) => m.push(("at".to_string(), Value::Str(s.clone()))),
            BundleError::Identity { said, want } => {
                m.push(("said".to_string(), Value::Str(said.clone())));
                m.push(("want".to_string(), Value::Str(want.clone())));
            }
            BundleError::Bed(e) => m.push(("why".to_string(), e.face())),
            BundleError::Append(e) => m.push(("why".to_string(), e.face())),
            BundleError::Clashes(ids) => {
                m.push(("count".to_string(), Value::Int(ids.len() as u64)));
                m.push(("names".to_string(), Value::Arr(ids.iter().map(|i| Value::Str(i.clone())).collect())));
            }
            BundleError::Swap(why) => m.push(("why".to_string(), why.clone())),
            BundleError::IoAt { file, said } => {
                m.push(("at".to_string(), Value::Str(said.clone())));
                m.push(("file".to_string(), Value::Str(file.clone())));
            }
        }
        Value::Obj(m)
    }
}

fn io_at<E: std::fmt::Display>(file: &str, e: E) -> BundleError {
    BundleError::IoAt { file: file.to_string(), said: e.to_string() }
}

fn io<E: std::fmt::Display>(e: E) -> BundleError {
    BundleError::Io(e.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HalfWritten {
    Named,
    LeftOut,
}

pub fn walk(root: &Path) -> Result<Vec<(String, PathBuf)>, BundleError> {
    walk_as(root, HalfWritten::Named)
}

fn walk_as(root: &Path, half: HalfWritten) -> Result<Vec<(String, PathBuf)>, BundleError> {
    let mut out = Vec::new();
    walk_into(root, root, 0, half, &mut out)?;
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn walk_into(root: &Path, dir: &Path, depth: usize, half: HalfWritten, out: &mut Vec<(String, PathBuf)>) -> Result<(), BundleError> {
    if depth > DEPTH_MAX {
        return Err(BundleError::TooDeep(rel_of(root, dir)));
    }
    for c in local::list(dir).map_err(io)? {
        let p = dir.join(&c.name);
        if c.raw && std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(BundleError::Symlink(rel_of(root, &p)));
        }
        if half == HalfWritten::LeftOut && !c.dir && places::is_tmp_file(&c.name) {
            continue;
        }
        if c.raw {
            if places::is_tmp_file(&c.name) {
                return Err(BundleError::Unclean(rel_of(root, &p)));
            }
            continue;
        }
        if c.dir {
            walk_into(root, &p, depth + 1, half, out)?;
        } else {
            out.push((rel_of(root, &p), p));
        }
    }
    Ok(())
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")
}

fn digest(b: &[u8]) -> String {
    hexform::encode(&cryptox::sha256(b))
}

pub fn manifest_bytes(addr: &str, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, galeed::token::Token> {
    let items = files
        .iter()
        .map(|(rel, b)| {
            Value::Obj(vec![
                (KEY_BYTES.to_string(), Value::Int(b.len() as u64)),
                (KEY_PATH.to_string(), Value::Str(rel.clone())),
                (KEY_SHA256.to_string(), Value::Str(digest(b))),
            ])
        })
        .collect();
    json::canonical(&Value::Obj(vec![
        (KEY_FILES.to_string(), Value::Arr(items)),
        (places::KEY_FORMAT_VERSION.to_string(), Value::Int(places::FORMAT_VERSION)),
        (KEY_IDENTITY.to_string(), Value::Str(addr.to_string())),
    ]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub manifest: String,
    pub files: usize,
    pub bytes: usize,
}

impl Exported {
    pub fn face(&self) -> Value {
        Value::Obj(vec![
            ("manifest".to_string(), Value::Str(self.manifest.clone())),
            ("files".to_string(), Value::Int(self.files as u64)),
            ("bytes".to_string(), Value::Int(self.bytes as u64)),
        ])
    }
}

fn carried_name(rel: &str) -> String {
    rel.to_string()
}


fn carried_files(root: &Path, addr: &str, idd: &Path) -> Result<Vec<(String, PathBuf)>, BundleError> {
    let mut out = Vec::new();
    for (dir, rel, half) in [(places::ledger_dir(root, addr), places::LEDGER, HalfWritten::Named), (places::papers_dir(root, addr), places::PAPERS, HalfWritten::LeftOut)] {
        let Some(dir) = dir.filter(|d| local::is_dir(d)) else { continue };
        for (r, p) in walk_as(&dir, half)? {
            out.push((format!("{rel}/{r}"), p));
        }
    }
    if local::root_of(idd).is_none() {
        let set = idd.join(places::SETTINGS);
        if local::is_file(&set) {
            out.push((places::SETTINGS.to_string(), set));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn received(rel: &str) -> bool {
    let mut at = rel.split('/');
    (at.next(), at.next()) == (Some(places::PAPERS), Some(places::DOSSIER))
}

pub fn export(root: &Path, addr: &str, out: &Path) -> Result<Exported, BundleError> {
    let Some(idd) = places::identity_dir(root, addr) else {
        return Err(BundleError::BadAddr(addr.to_string()));
    };
    let files = carried_files(root, addr, &idd)?;
    let mut carried: Vec<(String, Vec<u8>)> = Vec::new();
    for (rel, p) in &files {
        if rel.rsplit('/').next().is_some_and(places::is_tmp_file) {
            return Err(BundleError::Unclean(rel.clone()));
        }
        if rel.rsplit('/').next() == Some(places::fixed::EXIT_STATE) {
            continue;
        }
        if rel.rsplit('/').next().is_some_and(places::is_sidecar) {
            continue;
        }
        let name = carried_name(rel);
        if !places::package_rel(&name) {
            return Err(BundleError::Manifest(format!("path:{name}")));
        }
        carried.push((name, local::read(p).map_err(|e| io_at(rel, e))?));
    }
    let man = manifest_bytes(addr, &carried).map_err(|t| BundleError::Manifest(t.name().to_string()))?;
    let land = |t: landing::Trouble| match t {
        landing::Trouble::Occupied(p) => BundleError::Occupied(p),
        other => BundleError::Io(format!("{} {}", other.subject(), other.said().unwrap_or_default())),
    };
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(io)?;
    }
    let staged = landing::staging_beside(out).map_err(land)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let laid = (|| -> Result<(), landing::Trouble> {
        landing::mkdir(&staged)?;
        for (rel, bytes) in &carried {
            let dst = staged.join(rel);
            if let Some(parent) = dst.parent() {
                landing::mkdir(parent)?;
            }
            landing::put(&dst, bytes)?;
            if received(rel) {
                galeed_os::from_outside(&dst, now).map_err(|e| landing::Trouble::Io(dst.display().to_string(), e.to_string()))?;
            }
        }
        landing::put(&staged.join(places::BUNDLE_MANIFEST), &man)?;
        landing::land_tree(out, &staged)
    })();
    if let Err(t) = laid {
        let _ = fs::remove_dir_all(&staged);
        return Err(land(t));
    }
    Ok(Exported { manifest: digest(&man), files: carried.len(), bytes: carried.iter().map(|(_, b)| b.len()).sum() })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub manifest: String,
    pub entries: usize,
    pub others: usize,
    pub idempotent: usize,
    pub aside: Option<String>,
}

impl Imported {
    pub fn face(&self) -> Value {
        Value::Obj(vec![
            ("manifest".to_string(), Value::Str(self.manifest.clone())),
            ("entries".to_string(), Value::Int(self.entries as u64)),
            ("others".to_string(), Value::Int(self.others as u64)),
            ("idempotent".to_string(), Value::Int(self.idempotent as u64)),
            ("aside".to_string(), self.aside.clone().map_or(Value::Null, Value::Str)),
        ])
    }
}

fn read_manifest(bundle: &Path, addr: &str) -> Result<(Vec<(String, String, usize)>, String), BundleError> {
    let raw = local::read(&bundle.join(places::BUNDLE_MANIFEST)).map_err(|_| BundleError::Manifest("absent".into()))?;
    manifest_of(&raw, addr)
}

fn manifest_of(raw: &[u8], addr: &str) -> Result<(Vec<(String, String, usize)>, String), BundleError> {
    let v = json::read_open(raw).ok_or_else(|| BundleError::Manifest("json".into()))?;
    match v.get(places::KEY_FORMAT_VERSION) {
        Some(Value::Int(n)) if *n == places::FORMAT_VERSION => {}
        Some(Value::Int(n)) => return Err(BundleError::Manifest(format!("format-version:{n}"))),
        _ => return Err(BundleError::Manifest("format-version:absent".into())),
    }
    let said = v.get(KEY_IDENTITY).and_then(Value::as_str).ok_or_else(|| BundleError::Manifest(KEY_IDENTITY.into()))?;
    if said != addr {
        return Err(BundleError::Identity { said: said.to_string(), want: addr.to_string() });
    }
    let Some(Value::Arr(items)) = v.get(KEY_FILES) else {
        return Err(BundleError::Manifest(KEY_FILES.into()));
    };
    let mut out = Vec::new();
    for it in items {
        let (Some(p), Some(s), Some(Value::Int(n))) =
            (it.get(KEY_PATH).and_then(Value::as_str), it.get(KEY_SHA256).and_then(Value::as_str), it.get(KEY_BYTES))
        else {
            return Err(BundleError::Manifest(KEY_FILES.into()));
        };
        if !places::package_rel(p) {
            return Err(BundleError::Manifest(format!("path:{p}")));
        }
        out.push((p.to_string(), s.to_string(), *n as usize));
    }
    Ok((out, digest(raw)))
}

pub fn read_bundle(bundle: &Path, addr: &str) -> Result<(Vec<(String, Vec<u8>)>, String), BundleError> {
    let (listed, manifest) = read_manifest(bundle, addr)?;
    let present: Vec<(String, PathBuf)> = walk(bundle)?
        .into_iter()
        .filter(|(rel, _)| rel != places::BUNDLE_MANIFEST && rel != galeed_glue::names::HANDOFF_NOTE && !rel.rsplit('/').next().is_some_and(places::is_sidecar))
        .collect();
    for (rel, _) in &present {
        if !listed.iter().any(|(p, _, _)| p == rel) {
            return Err(BundleError::Extra(rel.clone()));
        }
    }
    let mut bytes: Vec<(String, Vec<u8>)> = Vec::new();
    for (rel, want_sha, want_len) in &listed {
        let Some((_, p)) = present.iter().find(|(r, _)| r == rel) else {
            return Err(BundleError::Missing(rel.clone()));
        };
        let b = local::read(p).map_err(|e| io_at(rel, e))?;
        if b.len() != *want_len || digest(&b) != *want_sha {
            return Err(BundleError::Mismatch(rel.clone()));
        }
        bytes.push((rel.clone(), b));
    }
    Ok((bytes, manifest))
}

pub fn check_held(manifest: &[u8], addr: &str, get: &mut dyn FnMut(&str) -> Result<Vec<u8>, BundleError>) -> Result<(Vec<(String, Vec<u8>)>, String), BundleError> {
    let (listed, digest_of_manifest) = manifest_of(manifest, addr)?;
    let mut bytes: Vec<(String, Vec<u8>)> = Vec::new();
    for (rel, want_sha, want_len) in &listed {
        let b = get(rel)?;
        if b.len() != *want_len || digest(&b) != *want_sha {
            return Err(BundleError::Mismatch(rel.clone()));
        }
        bytes.push((rel.clone(), b));
    }
    Ok((bytes, digest_of_manifest))
}

pub fn import(bundle: &Path, root: &Path, addr: &str) -> Result<Imported, BundleError> {
    if places::identity_dir(root, addr).is_none() {
        return Err(BundleError::BadAddr(addr.to_string()));
    }
    let (bytes, manifest) = read_bundle(bundle, addr)?;
    place_checked(root, addr, &bytes, manifest, false)
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landing {
    Fresh,
    Within,
    Outside(Vec<String>),
}

pub fn landing(root: &Path, addr: &str, bytes: &[(String, Vec<u8>)]) -> Result<Landing, BundleError> {
    let here = entries_here(root, addr).map_err(io)?;
    if here.is_empty() {
        return Ok(Landing::Fresh);
    }
    let carried: Vec<String> = bytes.iter().filter_map(|(rel, _)| entry_of(rel)).collect();
    let outside: Vec<String> = here.into_iter().filter(|id| !carried.contains(id)).collect();
    Ok(if outside.is_empty() { Landing::Within } else { Landing::Outside(outside) })
}


fn entry_of(rel: &str) -> Option<String> {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let rest = rel.strip_prefix(&places::ledger_prefix())?;
    let id = places::entry_id_of(name)?;
    (!rest.contains('/')).then_some(id)
}

fn entries_here(root: &Path, addr: &str) -> std::io::Result<Vec<String>> {
    let Some(led) = places::ledger_dir(root, addr) else { return Ok(Vec::new()) };
    match local::list(&led) {
        Ok(rd) => Ok(rd.into_iter().filter(|c| !c.raw).filter_map(|c| places::entry_id_of(&c.name)).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

fn target(idd: &Path, rel: &str) -> PathBuf {
    if rel == places::SETTINGS && local::root_of(idd).is_some() {
        return idd.join(places::PAPERS).join(places::SETTINGS);
    }
    idd.join(rel)
}

fn over_place(rel: &str) -> bool {
    let _ = rel;
    true
}


pub fn place_checked(root: &Path, addr: &str, bytes: &[(String, Vec<u8>)], manifest: String, replace: bool) -> Result<Imported, BundleError> {
    if places::identity_dir(root, addr).is_none() {
        return Err(BundleError::BadAddr(addr.to_string()));
    }
    match landing(root, addr, bytes)? {
        Landing::Fresh => land_whole(root, addr, bytes, manifest),
        Landing::Outside(ids) if !replace => Err(BundleError::Clashes(ids)),
        Landing::Within | Landing::Outside(_) => {
            let mut got: Option<Result<Imported, BundleError>> = None;
            let mut land = || {
                let r = land_whole(root, addr, bytes, manifest.clone());
                let said = r.as_ref().err().map(|e| e.kind().to_string());
                got = Some(r);
                said.map_or(Ok(()), Err)
            };
            match crate::vault_own::port().swap_account(root, addr, &mut land) {
                Ok(aside) => {
                    let mut i = got.unwrap_or_else(|| Err(BundleError::Io("not-landed".into())))?;
                    i.aside = Some(aside);
                    Ok(i)
                }
                Err(why) => match got {
                    Some(Err(e)) => Err(e),
                    _ => Err(BundleError::Swap(why)),
                },
            }
        }
    }
}

fn land_whole(root: &Path, addr: &str, bytes: &[(String, Vec<u8>)], manifest: String) -> Result<Imported, BundleError> {
    bed(root, addr).map_err(BundleError::Bed)?;
    let idd = places::identity_dir(root, addr).ok_or_else(|| BundleError::BadAddr(addr.to_string()))?;
    let led = places::ledger_dir(root, addr).ok_or_else(|| BundleError::BadAddr(addr.to_string()))?;
    let mut out = Imported { manifest, entries: 0, others: 0, idempotent: 0, aside: None };
    for (rel, b) in bytes {
        if let Some(id) = entry_of(rel) {
            let name = places::entry_name(&id).ok_or_else(|| BundleError::Mismatch(rel.clone()))?;
            match local::append(&led, &name, b).map_err(BundleError::Append)? {
                Stored::Written => out.entries += 1,
                Stored::AlreadyThere => out.idempotent += 1,
            }
            continue;
        }
        let dst = target(&idd, rel);
        if let Some(parent) = dst.parent() {
            local::create_dir_all(parent).map_err(io)?;
        }
        match local::read_opt(&dst).map_err(io)? {
            Some(old) if old == *b => out.idempotent += 1,
            Some(_) if !over_place(rel) => out.idempotent += 1,
            _ => {
                local::write(&dst, b).map_err(io)?;
                out.others += 1;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-store-bundle-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn outdir(name: &str) -> PathBuf {
        let d = tmpdir(name);
        fs::remove_dir(&d).unwrap();
        d
    }
    const A: &str = "0x1111111111111111111111111111111111111111";
    fn id(n: u8) -> String {
        format!("0x{}", format!("{n:02x}").repeat(32))
    }

    fn make(root: &Path) {
        bed(root, A).unwrap();
        let led = places::ledger_dir(root, A).unwrap();
        local::append(&led, &places::entry_name(&id(1)).unwrap(), b"one").unwrap();
        local::append(&led, &places::entry_name(&id(2)).unwrap(), b"two").unwrap();
        fs::write(places::papers_dir(root, A).unwrap().join("pass.txt"), b"paper").unwrap();
    }

    #[test]
    fn files_the_other_side_sent_leave_in_an_archive_marked_as_coming_from_outside() {
        let (root, out) = (tmpdir("mark-src"), outdir("mark-out"));
        make(&root);
        let of = places::papers_dir(&root, A).unwrap().join(places::DOSSIER).join(id(7));
        fs::create_dir_all(&of).unwrap();
        fs::write(of.join("contract.command"), b"#!/bin/sh").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(of.join("contract.command"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        export(&root, A, &out).unwrap();
        let sent = out.join(places::PAPERS).join(places::DOSSIER).join(id(7)).join("contract.command");
        assert!(galeed_os::is_from_outside(&sent).unwrap(), "victim: a judge who opens a program the other side sent, straight from the archive");
        #[cfg(target_os = "macos")]
        assert!(!galeed_os::is_from_outside(&out.join(places::PAPERS).join("pass.txt")).unwrap(), "his own papers are his own");
        assert_eq!(fs::read(&sent).unwrap(), b"#!/bin/sh");
    }

    #[test]
    fn what_was_verified_is_what_lands_even_if_the_source_is_swapped() {
        let (root, out, live) = (tmpdir("swap-src"), outdir("swap-out"), tmpdir("swap-live"));
        make(&root);
        export(&root, A, &out).unwrap();
        let (carried, manifest) = read_bundle(&out, A).unwrap();
        let other = tmpdir("swap-other");
        bed(&other, A).unwrap();
        local::append(&places::ledger_dir(&other, A).unwrap(), &places::entry_name(&id(1)).unwrap(), b"SWAPPED").unwrap();
        fs::remove_dir_all(&out).unwrap();
        export(&other, A, &out).unwrap();
        assert!(read_bundle(&out, A).is_ok(), "换上去那一份自己是自洽的(重读一次核得过)");
        bed(&live, A).unwrap();
        place_checked(&live, A, &carried, manifest, false).unwrap();
        let landed = fs::read(places::ledger_dir(&live, A).unwrap().join(places::entry_file(&id(1)).unwrap())).unwrap();
        assert_eq!(landed, b"one", "落盘的是验过的那一份字节,不是换上去的那一份");
        for d in [&root, &out, &live, &other] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_bundle_that_conflicts_lands_nothing_at_all() {
        let (root, out, live) = (tmpdir("atomic-src"), outdir("atomic-out"), tmpdir("atomic-live"));
        bed(&root, A).unwrap();
        let led = places::ledger_dir(&root, A).unwrap();
        for n in 1..=6u8 {
            local::append(&led, &places::entry_name(&id(n)).unwrap(), format!("entry {n}").as_bytes()).unwrap();
        }
        export(&root, A, &out).unwrap();
        bed(&live, A).unwrap();
        let live_led = places::ledger_dir(&live, A).unwrap();
        local::append(&live_led, &places::entry_name(&id(9)).unwrap(), b"a different sixth").unwrap();
        let before: Vec<String> = fs::read_dir(&live_led).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();

        let e = import(&out, &live, A).unwrap_err();
        assert_eq!(e, BundleError::Clashes(vec![id(9)]), "本机有包外条目即具名拒,点出那一条");
        assert_eq!(e.kind(), R_CLASHES);
        let after: Vec<String> = fs::read_dir(&live_led).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(before.len(), after.len(), "拒的那一趟现役账本一条也没多:{before:?} → {after:?}");
        for d in [&root, &out, &live] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn an_export_writes_no_bundle_its_own_import_refuses() {
        let (root, out, back) = (tmpdir("names-src"), outdir("names-out"), tmpdir("names-back"));
        make(&root);
        let papers = places::papers_dir(&root, A).unwrap();
        fs::write(papers.join(".DS_Store"), b"finder").unwrap();
        export(&root, A, &out).unwrap();
        import(&out, &back, A).expect("系统留下的档不随包走,包自己导得回");
        fs::write(papers.join(".notes.md"), b"hidden").unwrap();
        let _ = fs::remove_dir_all(&out);
        let e = export(&root, A, &out).unwrap_err();
        assert!(matches!(&e, BundleError::Manifest(m) if m.ends_with("papers/.notes.md")), "{e:?}");
        assert!(!out.join(places::BUNDLE_MANIFEST).exists(), "拒在写包之前");
        for d in [root, out, back] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_bundle_round_trips_byte_for_byte() {
        let (root, out, back) = (tmpdir("rt-src"), outdir("rt-out"), tmpdir("rt-back"));
        make(&root);
        let e = export(&root, A, &out).unwrap();
        assert_eq!(e.files, 5, "两条条目、papers 版本标识一份、设置一份、papers 一份");
        let i = import(&out, &back, A).unwrap();
        assert_eq!(i.manifest, e.manifest, "两侧现算的清单哈希同一");
        assert_eq!(i.entries, 2);
        let (a, b) = (walk(&places::identity_dir(&root, A).unwrap()).unwrap(), walk(&places::identity_dir(&back, A).unwrap()).unwrap());
        assert_eq!(a.len(), b.len());
        for ((ra, pa), (rb, pb)) in a.iter().zip(b.iter()) {
            assert_eq!(ra, rb);
            assert_eq!(fs::read(pa).unwrap(), fs::read(pb).unwrap(), "{ra} 往返字节相同");
        }
        let before = walk(&places::identity_dir(&back, A).unwrap()).unwrap().len();
        let again = import(&out, &back, A).unwrap_err();
        assert_eq!(again.kind(), "swap", "{again:?}");
        assert_eq!(walk(&places::identity_dir(&back, A).unwrap()).unwrap().len(), before);
        for d in [root, out, back] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn every_part_of_a_tampered_bundle_is_refused_by_name() {
        let (root, out) = (tmpdir("tamper-src"), outdir("tamper-out"));
        make(&root);
        export(&root, A, &out).unwrap();
        let back = tmpdir("tamper-back");
        let entry = format!("{}/{}", places::LEDGER, places::entry_file(&id(1)).unwrap());
        fs::write(out.join(&entry), b"ONE").unwrap();
        assert_eq!(import(&out, &back, A).unwrap_err(), BundleError::Mismatch(entry.clone()));
        fs::write(out.join(&entry), b"one").unwrap();
        fs::write(out.join("stowaway.txt"), b"hi").unwrap();
        assert_eq!(import(&out, &back, A).unwrap_err().kind(), "extra");
        fs::remove_file(out.join("stowaway.txt")).unwrap();
        fs::remove_file(out.join(&entry)).unwrap();
        assert_eq!(import(&out, &back, A).unwrap_err(), BundleError::Missing(entry));
        let b = "0x2222222222222222222222222222222222222222";
        assert_eq!(import(&out, &back, b).unwrap_err().kind(), "identity", "别人的束进不了我的目录");
        for d in [root, out, back] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_in_the_layout_is_named_and_never_followed() {
        let (root, out) = (tmpdir("link-src"), tmpdir("link-out"));
        make(&root);
        let led = places::ledger_dir(&root, A).unwrap();
        std::os::unix::fs::symlink(led.join(places::entry_file(&id(1)).unwrap()), led.join(places::entry_file(&id(3)).unwrap())).unwrap();
        let e = export(&root, A, &out).unwrap_err();
        assert_eq!(e.kind(), "symlink", "外来布局具名拒,不跟着走出去");
        for d in [root, out] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_half_written_ledger_is_named_before_it_is_exported() {
        let (root, out) = (tmpdir("unclean-src"), tmpdir("unclean-out"));
        make(&root);
        let tmp = places::random_tmp(Path::new("x")).unwrap().file_name().unwrap().to_string_lossy().into_owned();
        fs::write(places::ledger_dir(&root, A).unwrap().join(&tmp), b"half").unwrap();
        assert_eq!(export(&root, A, &out).unwrap_err(), BundleError::Unclean(format!("{}/{tmp}", places::LEDGER)));
        for d in [root, out] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_half_written_paper_stays_out_of_the_bundle_and_never_stops_it() {
        let (root, clean, out, back) = (tmpdir("half-src"), outdir("half-clean"), outdir("half-out"), tmpdir("half-back"));
        make(&root);
        let post = places::papers_dir(&root, A).unwrap().join("case-post").join("post").join("post-self");
        fs::create_dir_all(&post).unwrap();
        fs::write(post.join("seen"), b"[]").unwrap();
        let whole = export(&root, A, &clean).unwrap();
        let half = |at: &Path| fs::write(places::random_tmp(at).unwrap(), b"half").unwrap();
        half(&post);
        half(&places::papers_dir(&root, A).unwrap());
        let got = export(&root, A, &out).expect("victim: a judge whose case messages were cut off while being written, who can never hand his evidence over again");
        assert_eq!(got, whole, "the bundle is the one made without them");
        let bytes = |d: &Path| walk(d).unwrap().into_iter().map(|(rel, p)| (rel, fs::read(p).unwrap())).collect::<Vec<_>>();
        assert_eq!(bytes(&out), bytes(&clean));
        import(&out, &back, A).expect("and it comes in on another machine");
        #[cfg(unix)]
        {
            let _ = fs::remove_dir_all(&out);
            std::os::unix::fs::symlink(post.join("seen"), places::random_tmp(&post).unwrap()).unwrap();
            assert_eq!(export(&root, A, &out).unwrap_err().kind(), "symlink", "a link by such a name is still a link");
        }
        for d in [root, clean, out, back] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_new_machine_takes_the_bundled_settings_over_an_untouched_template() {
        let (root, out, fresh, touched) = (tmpdir("nm-src"), outdir("nm-out"), tmpdir("nm-fresh"), tmpdir("nm-touched"));
        make(&root);
        let set = places::settings_path(&root, A).unwrap();
        let labelled = |l: &str| format!("{{\"formatVersion\":1,\"label\":\"{l}\"}}").into_bytes();
        local::write(&set, &labelled("judge")).unwrap();
        export(&root, A, &out).unwrap();
        bed(&fresh, A).unwrap();
        local::write(&places::settings_path(&fresh, A).unwrap(), &labelled("")).unwrap();
        import(&out, &fresh, A).unwrap();
        assert_eq!(local::read_opt(&places::settings_path(&fresh, A).unwrap()).unwrap().unwrap(), labelled("judge"));
        make(&touched);
        local::write(&places::settings_path(&touched, A).unwrap(), &labelled("other")).unwrap();
        let got = import(&out, &touched, A);
        assert!(matches!(&got, Err(BundleError::Swap(_))), "{got:?}");
        for d in [root, out, fresh, touched] {
            let _ = fs::remove_dir_all(d);
        }
    }
}
