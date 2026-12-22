use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const SCRIPTS: [&str; 3] = ["packaging/linux/build.sh", "packaging/linux/cross-build.sh", "packaging/macos/build.sh"];

#[test]
fn the_path_mappings_are_spelled_in_one_place() {
    let mut spelled = Vec::new();
    for dir in ["packaging/linux", "packaging/macos", ".github/workflows"] {
        for e in std::fs::read_dir(root().join(dir)).expect("folder").flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            if text.contains("--remap-path-prefix") {
                spelled.push(e.path().display().to_string());
            }
        }
    }
    assert!(spelled.is_empty(), "path mappings spelled outside the one table: {spelled:?}");
    for s in SCRIPTS {
        assert!(read(s).contains("rustflags --target-dir"), "{s} takes the flags from the one table");
    }
    assert!(read(".github/workflows/test.yml").contains("galeed-pack rustflags --target-dir"), "the CI step too");
}

#[test]
fn the_appimage_is_made_of_the_pinned_runtime_only() {
    for s in ["packaging/linux/build.sh", "packaging/linux/cross-build.sh"] {
        let text = read(s);
        let code: String = text.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
        assert!(!code.contains("appimagetool"), "{s} runs no appimagetool");
        assert!(code.contains("appimage-runtime \"$RUNTIME\" --arch"), "{s} checks the runtime against its architecture's pin");
        assert!(code.contains("mksquashfs") && code.contains("cat \"$RUNTIME\" \"$WORK/image.squashfs\""), "{s} lays the image after the runtime");
    }
}

#[test]
fn every_package_is_named_by_the_version_the_packaging_tool_says() {
    let manifest = read("crates/app/Cargo.toml");
    let three = manifest.lines().find_map(|l| l.strip_prefix("version = \"").and_then(|r| r.strip_suffix('"'))).expect("a version");
    let small = read("crates/galeed-os/small-version");
    let whole = if small.trim() == "0" { three.to_string() } else { format!("{three}.{}", small.trim()) };
    assert_eq!(galeed_pack::windows::version(&root()), Ok(whole.clone()));
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_galeed-pack")).arg("version").output().expect("the packaging tool starts");
    assert_eq!((said.status.code(), String::from_utf8_lossy(&said.stdout).into_owned()), (Some(0), format!("{whole}\n")));
    for s in SCRIPTS.iter().chain(&["packaging/linux/build-server.sh"]) {
        let text = read(s);
        let code: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with('#')).collect();
        let at = |w: &str| code.iter().position(|l| l.contains(w));
        let said = at("VERSION=\"$(\"$PACK\" version)\"").unwrap_or_else(|| panic!("{s} asks the packaging tool for the version"));
        assert!(at("cargo build --release --locked -p galeed-pack").is_some_and(|b| b < said), "{s} builds the tool before it asks");
        assert_eq!(code.iter().position(|l| l.contains("$VERSION") || l.contains("${VERSION}")).filter(|u| *u < said), None, "{s} uses the version only once it is said");
        assert_eq!(code.iter().filter(|l| l.contains("VERSION=")).count(), 1, "{s} takes the version from nowhere else");
    }
}

fn sources(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn no_program_says_its_manifests_three_numbers_for_its_version() {
    let mut files = Vec::new();
    for e in std::fs::read_dir(root().join("crates")).expect("crates").flatten() {
        let build = e.path().join("build.rs");
        files.extend(build.is_file().then_some(build));
        let src = e.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut asked = 0;
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        asked += shipped.matches("CARGO_PKG_VERSION").count();
        assert_eq!(shipped.matches("CARGO_PKG_VERSION").count(), shipped.matches("version::of(env!(\"CARGO_PKG_VERSION\"))").count(), "{}: the small number is left out", f.display());
    }
    assert!(asked >= 2, "the window's and the command line's version are read");
}

#[test]
fn the_deb_is_summed_before_the_appimage_is_tried() {
    let text = read("packaging/linux/build.sh");
    let deb_sum = text.find("sha256sum \"$(basename \"$DEB\")\" >").expect("the .deb summed on its own");
    let deb = text.find("dpkg-deb --root-owner-group --build").expect("the .deb is built");
    let runtime = text.find("appimage-runtime \"$RUNTIME\" --arch").expect("the runtime is checked");
    assert!(deb < deb_sum && deb_sum < runtime, "summed after it is built and before the AppImage step");
    assert!(text.contains("set -euo pipefail"), "a refused step stops the build non-zero");
}

fn jobs(workflow: &str) -> Vec<(String, String)> {
    let body = workflow.split("\njobs:\n").nth(1).expect("the workflow has jobs");
    let mut v: Vec<(String, String)> = Vec::new();
    for line in body.lines() {
        match line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')).filter(|l| !l.starts_with(' ')) {
            Some(name) => v.push((name.to_string(), String::new())),
            None => {
                if let Some((_, b)) = v.last_mut() {
                    b.push_str(line);
                    b.push('\n');
                }
            }
        }
    }
    v
}

#[test]
fn the_workflow_tests_a_named_test_by_hand_and_whole_cells_otherwise() {
    let w = read(".github/workflows/test.yml");
    let jobs = jobs(&w);
    let job = |n: &str| jobs.iter().find(|(k, _)| k == n).map(|(_, b)| b.as_str()).unwrap_or_else(|| panic!("no job {n}"));
    assert!(w.contains("  workflow_dispatch:\n") && w.contains("options: [macos, linux, windows]"), "started by hand with a cell of three");
    for n in ["test"] {
        assert!(job(n).contains("if: github.event_name != 'workflow_dispatch'"), "{n} runs on push and pull request, not by hand");
    }
    let one = job("one");
    assert!(one.contains("if: github.event_name == 'workflow_dispatch'"), "one runs only by hand");
    assert_eq!(jobs.len(), 2, "two jobs: test, one");
    let cells: Vec<(&str, &str)> = job("test").lines().filter_map(|l| l.trim().strip_prefix("- name: ")).zip(job("test").lines().filter_map(|l| l.trim().strip_prefix("os: "))).collect();
    assert_eq!(cells.len(), 3, "three cells");
    let runs_on = one.lines().find_map(|l| l.trim().strip_prefix("runs-on: ")).expect("one names its image");
    for (cell, os) in &cells {
        assert!(runs_on.contains(&format!("'{os}'")), "one runs {cell} on the cell's own image {os}");
    }
    for (cell, os) in &cells[..2] {
        assert!(runs_on.contains(&format!("inputs.cell == '{cell}' && '{os}'")), "one picks {os} for {cell}");
    }
    let only: Vec<&str> = w.lines().filter(|l| l.contains("inputs.only")).collect();
    assert_eq!(only, ["          ONLY: ${{ inputs.only }}"], "the arguments reach the shell only through the environment");
    assert!(one.contains("cargo test --locked --release \"${only[@]}\""), "one tests as the cells test, with the arguments as given");
}
