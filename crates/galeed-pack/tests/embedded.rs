use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_third_party_material_built_in_from_the_source_is_listed_with_its_whole_notice_from_one_table() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let host = if cfg!(target_os = "macos") { "aarch64-apple-darwin" } else { "x86_64-unknown-linux-gnu" };
    let text = galeed_pack::notices::make_with(&cargo, &root().join("Cargo.toml"), host, &["app", "galeed-cli"], &[], galeed_pack::notices::Features::Default).expect("notices");
    assert!(!galeed_pack::own::EMBEDDED.is_empty(), "the table names the wordlist");
    let head = text.find(galeed_pack::notices::EMBEDDED_HEAD).expect("victim: one who ships the BIP-39 wordlist with no notice of where it came from");
    for e in galeed_pack::own::EMBEDDED {
        assert!(root().join(e.file).is_file(), "{}: the material is in the source", e.file);
        let notice = std::fs::read_to_string(root().join(e.notice)).expect("its notice file");
        assert!(text[head..].contains(&format!("{} \u{b7} {} \u{b7} {}", e.file, e.from, e.licence)), "{}: a row in the table", e.file);
        assert!(text.contains(notice.trim()), "{}: its whole notice is carried", e.file);
    }
}
