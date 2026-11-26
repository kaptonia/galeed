use std::path::Path;

#[test]
fn every_titled_block_of_a_desk_page_goes_through_the_one_desk_section() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
    let mut direct = Vec::new();
    let mut read = 0;
    for e in std::fs::read_dir(&dir).expect("the window folder").flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("desk_") || !name.ends_with(".rs") || name == "desk_common.rs" {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(e.path()).expect("a desk page");
        for (i, l) in text.lines().enumerate() {
            if !l.trim_start().starts_with("//") && l.contains("card::section(") {
                direct.push(format!("{name}:{}", i + 1));
            }
        }
    }
    assert!(read > 20, "the desk pages were read ({read})");
    assert!(direct.is_empty(), "desk pages calling the library's section directly: {direct:?}");
}
