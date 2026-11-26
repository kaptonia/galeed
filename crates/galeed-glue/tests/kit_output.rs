use std::path::Path;

#[test]
fn the_crate_leans_on_nothing_but_the_four_bases() {
    let manifest = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("读不出 Cargo.toml");
    let deps = manifest.split("[dependencies]").nth(1).expect("没有 [dependencies]");
    for line in deps.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            break;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("unicode-normalization = ") {
            continue;
        }
        assert!(line.contains("path ="), "第三方依赖:{line}");
    }
}

#[test]
fn every_write_in_this_crate_goes_through_the_one_landing() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for item in std::fs::read_dir(&dir).expect("列不动 src") {
        let e = item.expect("列不动");
        if e.path().extension().and_then(|x| x.to_str()) != Some("rs") {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "landing.rs" {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).expect("读不出");
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for f in ["fs::write(", "fs::rename(", "File::create(", "rename_over("] {
            assert!(!code.contains(f), "{name} 里有一句裸 {f}");
        }
    }
}
