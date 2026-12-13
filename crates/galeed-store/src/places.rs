use galeed::hexform;
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: u64 = 1;

pub const IDENTITIES: &str = "identities";
pub const LEDGER: &str = "ledger";
pub const PAPERS: &str = "papers";
pub const SETTINGS: &str = "settings.json";
pub const RECORD: &str = "record.json";
pub const FORMAT: &str = "format.json";
pub const KEY_FORMAT_VERSION: &str = "formatVersion";
pub const ENTRY_EXT: &str = galeed::json::FILE_EXT;
pub const BUNDLE_MANIFEST: &str = "manifest.json";
pub const VAULT: &str = "vault.json";
pub const GLOBAL_SETTINGS: &str = SETTINGS;
pub const WRITERS: &str = "writers";
pub const PENDING_SUFFIX: &str = ".pending";
pub const DOSSIER: &str = "dossier";

pub fn pending_path(root: &Path, addr: &str) -> Option<PathBuf> {
    is_addr(addr).then(|| machine_room(root).join(WRITERS).join(format!("{addr}{PENDING_SUFFIX}{ENTRY_EXT}")))
}

pub fn copy_id(case_id: &str, manifest: &str) -> String {
    format!("{case_id}/{manifest}")
}

pub fn dossier_copies(root: &Path) -> Vec<String> {
    use crate::local;
    let mut out = Vec::new();
    let dossiers: Vec<PathBuf> = match local::seats(root) {
        Some(seats) => seats.iter().filter_map(|a| papers_dir(root, a)).map(|p| p.join(DOSSIER)).collect(),
        None => local::list(&root.join(IDENTITIES)).unwrap_or_default().into_iter().filter(|c| c.dir && !c.raw).map(|id| root.join(IDENTITIES).join(&id.name).join(PAPERS).join(DOSSIER)).collect(),
    };
    for dossier in dossiers {
        for case in local::list(&dossier).unwrap_or_default().into_iter().filter(|c| c.dir && !c.raw) {
            for pack in local::list(&dossier.join(&case.name)).unwrap_or_default().into_iter().filter(|c| c.dir && !c.raw) {
                if local::is_file(&dossier.join(&case.name).join(&pack.name).join(BUNDLE_MANIFEST)) {
                    out.push(copy_id(&case.name, &pack.name));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub mod fixed {
    use super::{DOSSIER, FORMAT, GLOBAL_SETTINGS, IDENTITIES, LEDGER, PAPERS, SETTINGS, VAULT, WRITERS};

    pub const STAGE: &str = ".gst-rekey";
    pub const ASIDE: &str = "aside";
    pub const HELD_SENDS: &str = "held-sends.json";
    pub const HOME_LABEL: &str = "home-label.json";
    pub const PEN_LOCK: &str = "pen.lock";
    pub const KEYS_LOCK: &str = "keys-vault.lock";
    pub const ROOT: [&str; 10] = [VAULT, GLOBAL_SETTINGS, IDENTITIES, WRITERS, STAGE, ASIDE, HELD_SENDS, HOME_LABEL, PEN_LOCK, KEYS_LOCK];

    pub const AMANAH_DRAFT: &str = "amanah-draft.json";
    pub const JUDGE_DOC: &str = "judge-doc.json";
    pub const JUDGE_DOCS: &str = "judge-docs";
    pub const CLAUSE_TEMPLATES: &str = "clause-templates.json";
    pub const VERDICT_DRAFTS: &str = "verdict-drafts";
    pub const VERDICTS: &str = "verdicts.json";
    pub const PRECEDENT_INDEX: &str = "precedent-index.json";
    pub const AUDIT_LAST: &str = "audit-last.json";
    pub const NOTIFIED: &str = "notified.json";
    pub const NOTES: &str = "notes";
    pub const KITS: &str = "kits";
    pub const DESTROYED: &str = "destroyed.json";
    pub const DOSSIER_BOOK: &str = "dossier-book.json";
    pub const EXIT_STATE: &str = "exit-state.json";
    pub const STUDIO_CARD: &str = "studio-card.json";
    pub const GUILD_CARD: &str = "guild-card.json";
    pub const BUNDLES: &str = "bundles";
    pub const PENDING_ANCHORS: &str = "pending-anchors.json";
    pub const ROSTER_DRAFT: &str = "roster-draft.json";
    pub const ROSTER_BOOK: &str = "roster-book.json";
    pub const ROSTER_CALLS: &str = "roster-calls";
    pub const ROSTER_MEMBERS: &str = "roster-members";
    pub const ROSTER_LABELS: &str = "roster-labels.json";
    pub const ROSTER_WATCH: &str = "roster-watch.json";
    pub const COMPLAINTS: &str = "complaints.json";
    pub const ALERT_OPTIONS: &str = "alert-options.json";
    pub const VERIFIER_SUBS: &str = "verifier-subs.json";
    pub const VERIFIER_NOTES: &str = "verifier-notes";
    pub const VERIFIER_REPORTS: &str = "verifier-reports";
    pub const VERIFIER_CLAIMS: &str = "verifier-claims.json";
    pub const VERIFIER_REPORT_READS: &str = "verifier-report-reads.json";
    pub const ENGAGEMENTS: &str = "engagements.json";
    pub const ADMISSION: &str = "admission";
    pub const PULL: &str = "pull";
    pub const SEAT_REPORTS: &str = "seat-reports";
    pub const PROTOCOLS: &str = "protocols.json";
    pub const SUBSCRIPTIONS: &str = "subscriptions.json";
    pub const PASSES: &str = "passes.json";
    pub const INBOX: &str = "inbox.json";
    pub const REPORTS: &str = "reports.json";
    pub const BLOCK_TIMES: &str = "block-times.json";
    pub const PACK_SOURCES: &str = "pack-sources.json";
    pub const BRIDGE_FLOWS: &str = "bridge-flows.json";

    pub const IN_IDENTITY: [&str; 48] = [
        LEDGER, PAPERS, SETTINGS, FORMAT, DOSSIER, DOSSIER_BOOK, EXIT_STATE, AMANAH_DRAFT, JUDGE_DOC, JUDGE_DOCS, CLAUSE_TEMPLATES, VERDICT_DRAFTS, VERDICTS,
        PRECEDENT_INDEX, AUDIT_LAST, NOTIFIED, NOTES, KITS, DESTROYED, STUDIO_CARD, GUILD_CARD, BUNDLES, PENDING_ANCHORS,
        ROSTER_DRAFT, ROSTER_BOOK, ROSTER_CALLS, ROSTER_MEMBERS, ROSTER_LABELS, ROSTER_WATCH, COMPLAINTS,
        ALERT_OPTIONS, VERIFIER_SUBS, VERIFIER_NOTES, VERIFIER_REPORTS, VERIFIER_CLAIMS, VERIFIER_REPORT_READS, ENGAGEMENTS, ADMISSION, PULL,
        SEAT_REPORTS, PROTOCOLS, SUBSCRIPTIONS, PASSES, INBOX, REPORTS, BLOCK_TIMES, PACK_SOURCES, BRIDGE_FLOWS,
    ];

    pub fn at_root(name: &str) -> bool {
        ROOT.contains(&name)
    }

    pub fn in_identity(name: &str) -> bool {
        IN_IDENTITY.contains(&name)
    }
}

pub fn utc_date(secs: u64) -> (i64, u32, u32) {
    civil((secs / 86_400) as i64)
}

pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub const YEAR_MAX: i64 = 1_000_000;

pub fn days_from_civil(y: i64, m: u32, d: u32) -> Option<i64> {
    if !(1..=12).contains(&m) || d == 0 || !(-YEAR_MAX..=YEAR_MAX).contains(&y) {
        return None;
    }
    let (y2, m2) = if m <= 2 { (y - 1, i64::from(m) + 9) } else { (y, i64::from(m) - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * m2 + 2) / 5 + i64::from(d) - 1;
    let days = era * 146_097 + doe - 719_468;
    (civil(days) == (y, m, d)).then_some(days)
}

pub fn is_addr(s: &str) -> bool {
    hexform::is_hex20(s)
}

pub fn is_entry_id(s: &str) -> bool {
    hexform::is_hex32(s)
}

pub fn identity_dir(root: &Path, addr: &str) -> Option<PathBuf> {
    if !is_addr(addr) {
        return None;
    }
    match crate::local::seat_dir(root, addr) {
        Some(sealed) => sealed,
        None => Some(root.join(IDENTITIES).join(addr)),
    }
}
pub fn ledger_dir(root: &Path, addr: &str) -> Option<PathBuf> {
    Some(identity_dir(root, addr)?.join(LEDGER))
}
pub fn papers_dir(root: &Path, addr: &str) -> Option<PathBuf> {
    Some(identity_dir(root, addr)?.join(PAPERS))
}
pub fn settings_path(root: &Path, addr: &str) -> Option<PathBuf> {
    seat_file(root, addr, SETTINGS)
}

pub fn record_path(root: &Path, addr: &str) -> Option<PathBuf> {
    seat_file(root, addr, RECORD)
}

pub fn is_ledger_dir(dir: &Path) -> bool {
    crate::local::is_dir(dir) && crate::local::pile(dir).is_ok_and(|p| !p.items.is_empty())
}

pub fn seat_file(root: &Path, addr: &str, name: &str) -> Option<PathBuf> {
    match crate::local::seat_dir(root, addr) {
        Some(_) => Some(papers_dir(root, addr)?.join(name)),
        None => Some(identity_dir(root, addr)?.join(name)),
    }
}
pub fn vault_path(root: &Path) -> PathBuf {
    root.join(VAULT)
}

pub fn global_settings_path(root: &Path) -> PathBuf {
    machine_room(root).join(GLOBAL_SETTINGS)
}

pub fn machine_room(root: &Path) -> PathBuf {
    match crate::local::machine_room(root) {
        Some(Some(m)) => m,
        _ => root.to_path_buf(),
    }
}

pub fn rewrite(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    rewrite_onto(path, None, bytes)
}

pub fn rewrite_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    rewrite_onto(path, None, bytes)
}

pub fn rewrite_private_staged(path: &Path, bytes: &[u8], before_rename: &mut dyn FnMut()) -> std::io::Result<()> {
    waiting(|| guarded(path, None, bytes, &mut *before_rename))
}

pub fn write_private_new_staged(path: &Path, bytes: &[u8], before_rename: &mut dyn FnMut()) -> std::io::Result<()> {
    guarded(path, Some(None), bytes, before_rename)
}

pub fn rewrite_private_onto(path: &Path, expect: Option<&[u8]>, bytes: &[u8]) -> std::io::Result<()> {
    rewrite_onto(path, Some(expect), bytes)
}

pub fn rewrite_onto(path: &Path, expect: Option<Option<&[u8]>>, bytes: &[u8]) -> std::io::Result<()> {
    match expect {
        Some(_) => guarded(path, expect, bytes, &mut || {}),
        None => waiting(|| guarded(path, None, bytes, &mut || {})),
    }
}

const PLAIN_TRIES: usize = 12;
const PLAIN_REST_MS: u64 = 2;

fn waiting(mut once: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut rest = PLAIN_REST_MS;
    let mut last = std::io::Error::new(std::io::ErrorKind::WouldBlock, "这一份档此刻有别的写者");
    for _ in 0..PLAIN_TRIES {
        match once() {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last = e;
                std::thread::sleep(std::time::Duration::from_millis(rest));
                rest = (rest * 2).min(64);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

fn guarded(path: &Path, expect: Option<Option<&[u8]>>, bytes: &[u8], before_rename: &mut dyn FnMut()) -> std::io::Result<()> {
    use std::io::Write;
    if crate::ticket::is_void() {
        return Err(crate::ticket::void_error(path));
    }
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Some(latch) = galeed_os::lock_dir(dir)? else {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "这一间此刻有别的写者"));
    };
    let out = (|| -> std::io::Result<()> {
        let tmp = random_tmp(dir)?;
        let mut f = galeed_os::open_owner_only(&tmp)?;
        let written = same_as(path, expect).and_then(|()| f.write_all(bytes)).and_then(|()| galeed_os::sync_handle(&f));
        drop(f);
        if written.is_ok() {
            before_rename();
        }
        let to = path.file_name().map_or_else(|| path.to_path_buf(), |n| dir.join(n));
        if let Err(e) = written.and_then(|()| galeed_os::rename_over(&tmp, &to).map_err(|u| u.error)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
    })();
    drop(latch);
    out
}

fn same_as(path: &Path, expect: Option<Option<&[u8]>>) -> std::io::Result<()> {
    let Some(expect) = expect else { return Ok(()) };
    let now = match std::fs::read(path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if now.as_deref() != expect {
        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "档在这一趟里被别人改过"));
    }
    Ok(())
}

pub fn format_path(dir: &Path) -> PathBuf {
    dir.join(FORMAT)
}

pub fn ledger_prefix() -> String {
    format!("{LEDGER}/")
}

pub fn entry_name(entry_id: &str) -> Option<crate::EntryName> {
    is_entry_id(entry_id).then(|| crate::EntryName::parse(&entry_id[2..])).flatten()
}

pub fn entry_file(entry_id: &str) -> Option<String> {
    entry_name(entry_id).map(|n| crate::layout::entry_file_name(&n))
}

pub fn entry_id_of(name: &str) -> Option<String> {
    crate::layout::parse_entry_file(name).map(|n| galeed::hexform::prefixed(n.as_str()))
}

pub const SIDECARS: [&str; 3] = [crate::layout::SYSTEM_SIDE.0, "Thumbs.db", "desktop.ini"];
pub const SIDECAR_PREFIX: &str = crate::layout::SYSTEM_SIDE.1;

pub fn is_sidecar(name: &str) -> bool {
    SIDECARS.contains(&name) || name.starts_with(SIDECAR_PREFIX)
}

pub const R_PACKAGE_PATH: &str = "package-path";

pub fn package_rel(rel: &str) -> bool {
    !rel.is_empty()
        && rel.split('/').all(|seg| {
            let mut c = std::path::Path::new(seg).components();
            !seg.is_empty()
                && !seg.starts_with('.')
                && !seg.contains(['\\', ':', '\0'])
                && matches!((c.next(), c.next()), (Some(std::path::Component::Normal(n)), None) if n == std::ffi::OsStr::new(seg))
        })
}


pub fn is_tmp_file(name: &str) -> bool {
    crate::layout::tmp_shaped(name)
}

pub fn random_tmp(dir: &Path) -> std::io::Result<PathBuf> {
    let b = galeed::cryptox::random_bytes(crate::layout::TMP_NONCE_LEN / 2).map_err(|e| std::io::Error::other(format!("随机源取不到: {e}")))?;
    let hex = hexform::encode(&b);
    Ok(dir.join(crate::layout::tmp_file_name(hex.trim_start_matches("0x"))))
}

pub fn format_bytes() -> Vec<u8> {
    json::canonical(&Value::Obj(vec![(KEY_FORMAT_VERSION.to_string(), Value::Int(FORMAT_VERSION))])).expect("格式版本是常量,在 §3.1 值域内")
}

pub fn format_version_of(b: &[u8]) -> Option<u64> {
    match json::read_open(b)?.get(KEY_FORMAT_VERSION)? {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_name_is_judged_by_its_segments_the_same_on_every_system() {
        for bad in ["x\\..\\..\\y", "..", "a/../b", "/abs", "C:x", "a/C:/b", ".hidden", "a/.x/b", "..x", "a//b", "", "a/b/", "a\0b"] {
            assert!(!package_rel(bad), "{bad:?}");
        }
        for good in ["a", "a/b.json", "identities/0xab/papers/x.md", "zikaron-kit/MANIFEST"] {
            assert!(package_rel(good), "{good:?}");
        }
    }

    #[test]
    fn a_year_past_the_bound_is_not_a_day() {
        assert_eq!(days_from_civil(i64::MAX, 1, 1), None);
        assert_eq!(days_from_civil(i64::MIN, 12, 31), None);
        assert_eq!(days_from_civil(YEAR_MAX + 1, 1, 1), None);
        let far = days_from_civil(YEAR_MAX, 12, 31).unwrap();
        assert_eq!(civil(far), (YEAR_MAX, 12, 31));
        assert!(far.checked_mul(86_400).is_some());
        assert_eq!(days_from_civil(1970, 1, 1), Some(0));
    }

    const A: &str = "0x1111111111111111111111111111111111111111";
    const E: &str = "0x2222222222222222222222222222222222222222222222222222222222222222";

    #[test]
    fn a_bad_address_never_becomes_a_path() {
        let root = Path::new("data");
        assert_eq!(identity_dir(root, A), Some(root.join("identities").join(A)));
        for bad in ["..", "../other", "0X1111111111111111111111111111111111111111", "0x111", "", "0x1111111111111111111111111111111111111G11"] {
            assert!(identity_dir(root, bad).is_none(), "{bad} 不该落成路径");
            assert!(ledger_dir(root, bad).is_none() && papers_dir(root, bad).is_none() && settings_path(root, bad).is_none());
        }
    }

    #[test]
    fn entry_and_tmp_names_are_exact_shapes() {
        assert_eq!(entry_file(E).as_deref(), Some("2222222222222222222222222222222222222222222222222222222222222222.entry"));
        assert_eq!(entry_id_of(&entry_file(E).unwrap()).as_deref(), Some(E));
        assert_eq!(entry_id_of("note.txt"), None);
        assert_eq!(entry_id_of("22.entry"), None);
        let tmp = random_tmp(Path::new("d")).unwrap();
        assert!(is_tmp_file(&tmp.file_name().unwrap().to_string_lossy()));
        assert_ne!(random_tmp(Path::new("d")).unwrap(), tmp, "临时名随机,两写者不共一名");
        for not in [".gls-tmp-", ".gls-tmp-0x22", "gls-tmp-0123456789abcdef", ".gls-tmp-0123456789abcdeg", &format!(".gls-tmp-{}", "A".repeat(16)), &format!(".gst-tmp-{}.part", "a".repeat(64))] {
            assert!(!is_tmp_file(not), "{not} 不是本 crate 的 tmp 形");
        }
        assert!(entry_file("0x22").is_none());
    }

    #[test]
    fn the_ledger_prefix_has_one_home() {
        assert_eq!(ledger_prefix(), "ledger/");
        assert!(ledger_prefix().starts_with(LEDGER));
    }

    #[test]
    fn the_version_marker_round_trips() {
        assert_eq!(format_version_of(&format_bytes()), Some(FORMAT_VERSION));
        assert_eq!(format_version_of(br#"{"formatVersion":9}"#), Some(9));
        assert_eq!(format_version_of(b"{}"), None);
        assert_eq!(format_version_of(b"not json"), None);
    }

    fn probe(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-store-layout-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn tmps_in(d: &Path) -> usize {
        std::fs::read_dir(d).unwrap().flatten().filter(|e| is_tmp_file(&e.file_name().to_string_lossy())).count()
    }

    #[cfg(unix)]
    #[test]
    fn every_small_file_is_private_from_its_first_moment() {
        let d = probe("private");
        for (i, w) in [rewrite as fn(&Path, &[u8]) -> std::io::Result<()>, rewrite_private].into_iter().enumerate() {
            let path = d.join(format!("f{i}.json"));
            w(&path, br#"{"formatVersion":1}"#).unwrap();
            assert!(galeed_os::is_owner_only(&path).unwrap());
        }
        assert_eq!(tmps_in(&d), 0, "临时档换名进位之后不留在盘上");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_plain_path_waits_out_a_passing_writer_and_only_then_names_it() {
        let d = probe("plain-wait");
        let path = d.join(VAULT);
        rewrite_private(&path, br#"{"n":0}"#).unwrap();
        let held = galeed_os::lock_dir(&d).unwrap().expect("闩此刻空着");
        let hand = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            drop(held);
        });
        rewrite_private(&path, br#"{"n":1}"#).unwrap();
        hand.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), br#"{"n":1}"#, "等过去了就照写");
        let _never = galeed_os::lock_dir(&d).unwrap().expect("闩此刻空着");
        let e = rewrite_private(&path, br#"{"n":2}"#).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).unwrap(), br#"{"n":1}"#, "拒的那一趟正档一个字节也没动");
        assert_eq!(tmps_in(&d), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_write_onto_a_changed_file_lands_nothing() {
        let d = probe("onto");
        let path = d.join(VAULT);
        rewrite_private_onto(&path, None, b"one").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        rewrite_private_onto(&path, Some(b"one"), b"two").unwrap();
        let e = rewrite_private_onto(&path, Some(b"one"), b"three").unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(std::fs::read(&path).unwrap(), b"two", "拒的那一次盘上原样不动");
        assert!(rewrite_private_onto(&path, None, b"four").is_err());
        assert_eq!(write_private_new_staged(&path, b"five", &mut || {}).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(tmps_in(&d), 0, "拒的那几趟也不留临时档");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_void_ticket_writes_nothing() {
        use std::sync::atomic::AtomicU64;
        let d = probe("ticket");
        let path = d.join(SETTINGS);
        rewrite(&path, b"before").unwrap();
        let now = std::sync::Arc::new(AtomicU64::new(1));
        crate::ticket::hold(Some((0, now)));
        let e = rewrite(&path, b"after").unwrap_err();
        crate::ticket::hold(None);
        assert!(e.to_string().starts_with(crate::ticket::R_TICKET_VOID), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), b"before");
        assert_eq!(tmps_in(&d), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
