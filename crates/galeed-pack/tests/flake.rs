use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn after<'a>(text: &'a str, flag: &str) -> Vec<&'a str> {
    text.split(flag).skip(1).filter_map(|r| r.split_whitespace().next()).map(|v| v.trim_matches(['"', '\\'])).collect()
}

#[test]
fn the_nix_package_is_made_from_this_tree_under_its_own_version_with_the_licences_the_linux_packages_carry() {
    let flake = read("flake.nix");
    let words = flake.split(|c: char| c.is_whitespace() || "\";()".contains(c)).filter(|w| !w.is_empty());
    let named: Vec<&str> = words.filter_map(|w| w.strip_prefix("./").or_else(|| (w.starts_with("packaging/") || w.starts_with("crates/")).then_some(w))).collect();
    assert!(named.len() >= 8, "{named:?}");
    for n in named {
        let at = n.split('*').next().unwrap_or(n);
        assert!(root().join(at).exists(), "victim: a Linux user whose install stops at {n}, which the tree no longer holds");
    }
    assert!(flake.contains("builtins.readFile ./crates/app/Cargo.toml") && flake.contains("fileContents ./crates/galeed-os/small-version") && !flake.contains("version = \""), "the version is read where every other package reads it");
    let build = read("packaging/linux/build.sh");
    assert!(build.contains("--features app/system-notifier") && flake.contains("\"app/system-notifier\""), "built with what the Linux packages are built with");
    assert_eq!((after(&flake, "--with "), after(&flake, "--root ")), (after(&build, "--with "), after(&build, "--root ")), "the same notices");
    for doc in ["share/doc/galeed-desk/copyright", "share/doc/galeed-desk/THIRD-PARTY-LICENSES.txt"] {
        assert!(flake.contains(&format!("$out/{doc}")) && build.contains(&format!("/usr/{doc}")), "{doc}");
    }
    for p in after(&flake, "\"-p\"") {
        assert!(root().join("crates").join(p).join("Cargo.toml").exists(), "{p}");
    }
}

#[test]
fn the_nix_check_reads_only_pins_the_step_from_outside_and_holds_nothing_back() {
    let w = read(".github/workflows/test.yml");
    let job = w.split("\n  nix:\n").nth(1).and_then(|r| r.split("\n  one:\n").next()).expect("the nix job");
    assert!(job.contains("continue-on-error: true") && job.contains("permissions:\n      contents: read") && job.contains("inputs.cell == 'nix'") && job.contains("run: nix build -L"), "{job}");
    let pin = job.lines().find_map(|l| l.trim().strip_prefix("- uses: cachix/install-nix-action@")).expect("the step that installs Nix");
    assert!(pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()), "victim: this repository, when a tag of someone else's action is moved: {pin}");
}
