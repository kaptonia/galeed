#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const KEY: &str = "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";

struct Ran {
    code: i32,
    out: Vec<u8>,
    err: Vec<u8>,
}

impl Ran {
    fn line(&self, n: usize) -> String {
        String::from_utf8_lossy(&self.err).lines().nth(n).unwrap_or("").to_string()
    }
}

fn run(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let mut c = Command::new(BIN);
    c.args(args).current_dir(dir).env(galeed_os::HOME_VAR, dir);
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        c.env_remove(k);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("galeed runs");
    Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: o.stderr }
}

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("gl-cli-gaps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a scratch place");
    key_file(&p, "s.md", b"statement", false);
    p
}

const EN: [(&str, &str); 1] = [("LANG", "en_US.UTF-8")];

#[test]
fn the_language_is_the_first_variable_set_and_not_empty() {
    let w = scratch("d4");
    let args = ["contract", "--basis", "b.json"];
    for (env, second) in [
        (vec![("LANG", "en_US.UTF-8"), ("LANGUAGE", "zh_CN:en")], "not among this verb's flags"),
        (vec![("LC_ALL", ""), ("LANG", "zh_CN.UTF-8")], "不在此动词的选项列表中"),
    ] {
        let r = run(&w, &args, &env);
        assert_eq!((r.code, r.line(0).as_str(), r.line(1).as_str()), (2, "E_ARGS --basis", second), "{env:?}");
    }
    let _ = std::fs::remove_dir_all(&w);
}

fn key_file(dir: &Path, name: &str, bytes: &[u8], open: bool) -> String {
    use std::io::Write;
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    galeed_os::owner_only(&mut o).open(&p).expect("the file").write_all(bytes).expect("its bytes");
    if open {
        galeed_os::open_to_others(&p, false).expect("everyone reads it (0644)");
    }
    name.to_string()
}

#[test]
fn a_key_file_that_is_not_a_key_is_said_without_its_contents() {
    let w = scratch("s1-hex");
    let bom = format!("\u{feff}{KEY}").into_bytes();
    for (form, bytes, telltale) in [
        ("notHex", b"0xzzqq".to_vec(), b"zzqq".to_vec()),
        ("empty", Vec::new(), Vec::new()),
        ("pastTheCap", vec![b'a'; 4097], vec![b'a'; 8]),
        ("notText", vec![0xff, 0xfe, 0x00, b's', b'e', b'c'], vec![0xff, 0xfe]),
        ("aByteOrderMark", bom.clone(), KEY[2..].as_bytes().to_vec()),
    ] {
        let f = key_file(&w, &format!("{form}.key"), &bytes, false);
        let r = run(&w, &["init", "--data", "~/x", "--key-file", &f, "--statement", "s.md"], &EN);
        let said = if form == "pastTheCap" { "over the cap" } else { "not a key" };
        assert_eq!((r.code, r.out.is_empty(), r.line(0)), (2, true, format!("E_KEY #5 ({} bytes)", f.len())), "{form}");
        assert!(r.line(1).starts_with(said), "{form}: {}", r.line(1));
        if !telltale.is_empty() {
            assert!(!r.err.windows(telltale.len()).any(|x| x == telltale.as_slice()), "{form}: the file's contents are never said");
        }
        assert!(!r.err.windows(3).any(|x| x == "\u{feff}".as_bytes()), "{form}: no byte order mark said");
    }
    assert!(!w.join("x").exists(), "nothing written");
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn a_key_file_others_can_read_is_said_by_its_path_for_init_and_annotate() {
    let w = scratch("s1-open");
    let open = key_file(&w, "open.key", KEY.as_bytes(), true);
    for (verb, args) in [
        ("init", vec!["init", "--data", "~/x", "--key-file", open.as_str(), "--statement", "s.md"]),
        ("annotation", vec!["annotation", "--data", "~/x", "--key-file", open.as_str(), "--note-md", "s.md"]),
    ] {
        let r = run(&w, &args, &EN);
        assert_eq!((r.code, r.out.is_empty(), r.line(0)), (2, true, format!("E_KEY #5 ({} bytes)", open.len())), "{verb}");
        assert!(r.line(1).starts_with("other accounts can read this file"), "{verb}: {}", r.line(1));
        assert!(!String::from_utf8_lossy(&r.err).contains(&KEY[2..]), "{verb}: the key is never said");
    }
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn audit_out_into_an_unwritable_folder_says_the_systems_words() {
    let w = scratch("p5-audit");
    let k = key_file(&w, "k.key", KEY.as_bytes(), false);
    assert_eq!(run(&w, &["init", "--data", "~/b", "--key-file", &k, "--statement", "s.md"], &[]).code, 0);
    std::fs::write(w.join("b.json"), br#"{"chains":[]}"#).expect("a basis");
    let locked = w.join("locked");
    std::fs::create_dir_all(&locked).expect("a folder");
    let shut = |on: bool| {
        let mut p = std::fs::metadata(&locked).expect("the folder").permissions();
        p.set_readonly(on);
        std::fs::set_permissions(&locked, p).expect("its permissions");
    };
    shut(true);
    let r = run(&w, &["audit", "--data", "~/b", "--root", "0x70997970c51812dc3a010c7d01b50e0d17dc79c8", "--basis", "b.json", "--rpc", "http://127.0.0.1:1/", "--input-out", "locked/input.json"], &EN);
    shut(false);
    assert_eq!((r.code, r.out.is_empty(), r.line(0), r.line(1)), (2, true, "E_ARGS --input-out".to_string(), "cannot be written".to_string()));
    assert!(!locked.join("input.json").exists());
    let _ = std::fs::remove_dir_all(&w);
}
