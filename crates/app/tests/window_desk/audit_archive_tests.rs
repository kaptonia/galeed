use super::*;

#[test]
fn a_judges_archive_is_known_by_its_content() {
    let (_turn, _) = crate::desk_port::bench::empty();
    use galeed_store::places::{BUNDLE_MANIFEST, LEDGER};
    let root = std::env::temp_dir().join(format!("gd-t139-archive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let archive = root.join("judge-archive");
    std::fs::create_dir_all(archive.join(LEDGER)).unwrap();
    let who = "0x00000000000000000000000000000000000000a1";
    std::fs::write(archive.join(BUNDLE_MANIFEST), format!("{{\"files\":[],\"identity\":\"{who}\"}}")).unwrap();
    let want = Some(Archive { root: archive.clone(), identity: who.to_string() });
    assert_eq!(archive_of(&archive), Ok(want.clone()), "the archive's folder");
    assert_eq!(archive_of(&archive.join(LEDGER)), Ok(want.clone()), "its ledger room");
    assert_eq!(archive_of(&archive.join(BUNDLE_MANIFEST)), Ok(want), "its manifest");
    let input = root.join("audit-input.json");
    std::fs::write(&input, "{\"anchored\":[]}").unwrap();
    assert_eq!(archive_of(&input), Ok(None), "an audit input file stays one");
    let plain = root.join("some-folder");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(archive_of(&plain), Err(R_ARCHIVE_MANIFEST.to_string()));
    assert_eq!(crate::desk_fault::Fault::of(R_ARCHIVE_MANIFEST).human(), "这不是判官的归档:清单读不了");
    std::fs::remove_dir_all(archive.join(LEDGER)).unwrap();
    assert_eq!(archive_of(&archive), Err(R_ARCHIVE_NO_LEDGER.to_string()));
    assert_eq!(crate::desk_fault::Fault::of(R_ARCHIVE_NO_LEDGER).human(), "这份归档里没有账本");
    let _ = std::fs::remove_dir_all(&root);
}
