#[test]
fn a_test_that_set_no_data_place_fails_at_its_first_read_and_names_what_to_set() {
    if std::env::var_os(galeed_os::DATA_VAR).is_some() {
        return;
    }
    for read in [|| drop(app::home::machine_at()), || drop(app::home::user_home()), || drop(app::home::pointer_path())] {
        let said = std::panic::catch_unwind(read).expect_err("victim: whoever's real home a test run by hand would read and write to");
        let words = said.downcast_ref::<String>().cloned().or_else(|| said.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        assert!(words.contains("app::places::set"), "{words}");
    }
    let mine = std::env::temp_dir().join(format!("gl-unplaced-{}", std::process::id()));
    assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(mine.clone()), user_home: None }), "set after the failed reads: nothing was pinned");
    assert_eq!(app::home::machine_at().map(|(p, _)| p).ok(), Some(mine));
}

const SWITCH: &str = "tests-name-a-place";

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn only_what_a_test_build_turns_on_can_refuse_a_place_not_set() {
    let mut turned_on = Vec::new();
    for entry in std::fs::read_dir(repo().join("crates")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(entry.path().join("Cargo.toml")) else { continue };
        let mut table = String::new();
        for l in text.lines().map(str::trim) {
            if l.starts_with('[') {
                table = l.to_string();
            }
            if !l.contains(SWITCH) || (name == "app" && table == "[features]" && l == format!("{SWITCH} = []")) {
                continue;
            }
            assert_eq!(table, "[dev-dependencies]", "victim: whoever opens a product that refuses its own place: crates/{name}/Cargo.toml: {l}");
            turned_on.push(name.clone());
        }
    }
    turned_on.sort();
    let read_it: Vec<&str> = ["app", "galeed-desk-drive"].into_iter().filter(|c| repo().join("crates").join(c).is_dir()).collect();
    assert_eq!(turned_on, read_it, "the crates whose tests read the place in their own process");
    let mut asks = vec![repo().join("packaging/macos/build.sh"), repo().join("packaging/linux/build.sh"), repo().join("packaging/linux/cross-build.sh"), repo().join("crates/galeed-pack/src/windows.rs")];
    asks.extend(std::fs::read_dir(repo().join(".github/workflows")).unwrap().flatten().map(|e| e.path()));
    for p in asks {
        assert!(!std::fs::read_to_string(&p).unwrap().contains(SWITCH), "{} turns it on", p.display());
    }
    let port = std::fs::read_to_string(repo().join("crates/app/src/desk_port.rs")).unwrap();
    let product = format!("#[cfg(not(feature = \"{SWITCH}\"))]\npub fn unplaced() -> crate::places::Places {{\n    crate::places::Places::product()\n}}\n");
    assert!(port.contains(&product), "built without it, a place not set is the product's own");
    for part in ["fn a_test_program(", "pub fn unplaced() -> crate::places::Places {\n    if "] {
        let before = port.split(part).next().filter(|b| b.len() < port.len()).unwrap_or_else(|| panic!("{part}"));
        assert!(before.ends_with(&format!("#[cfg(feature = \"{SWITCH}\")]\n")), "{part}: only in a test build");
    }
}
