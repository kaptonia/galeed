#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const KEY: &str = "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";
const ORDER: &str = "0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141";

fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(BIN).args(args).current_dir(dir).env(galeed_os::HOME_VAR, dir).env("LANG", "en_US.UTF-8").output().expect("runs");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("gl-cli-key-file-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a scratch place");
    key_file(&p, "s.md", b"statement", Reach::Owner);
    p
}

#[derive(Clone, Copy)]
enum Reach {
    Owner,
    Group,
    Everyone,
}

fn key_file(dir: &Path, name: &str, bytes: &[u8], reach: Reach) -> String {
    use std::io::Write;
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    galeed_os::owner_only(&mut o).open(&p).expect("the file").write_all(bytes).expect("its bytes");
    match reach {
        Reach::Owner => {}
        Reach::Group => galeed_os::open_to_others(&p, true).expect("its group reads it"),
        Reach::Everyone => galeed_os::open_to_others(&p, false).expect("everyone reads it"),
    }
    name.to_string()
}

#[test]
fn a_key_file_gives_the_key_the_command_line_gives() {
    let w = scratch("same");
    let mut ids = Vec::new();
    for (form, bytes) in [
        ("asWritten", KEY.to_string().into_bytes()),
        ("lineEnd", format!("{KEY}\n").into_bytes()),
        ("crlf", format!("{KEY}\r\n").into_bytes()),
        ("whiteSpaceAround", format!("  \t{KEY} \n\n").into_bytes()),
        ("withoutPrefix", KEY.trim_start_matches("0x").as_bytes().to_vec()),
    ] {
        let ledger = format!("~/b-{form}");
        let f = key_file(&w, &format!("{form}.key"), &bytes, Reach::Owner);
        let (code, by_file, err) = run(&w, &["init", "--data", &ledger, "--key-file", &f, "--statement", "s.md"]);
        assert_eq!(code, 0, "{form}: {err}");
        let id = |out: &str| galeed::json::read_open(out.as_bytes()).and_then(|v| v.get("entry_id").and_then(|x| x.as_str().map(str::to_string)));
        ids.push(id(&by_file));
    }
    assert!(ids[0].is_some());
    assert!(ids.iter().all(|i| *i == ids[0]), "the same entry in every spelling: {ids:?}");
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn every_other_form_is_misuse_by_name() {
    let w = scratch("misuse");
    let good = key_file(&w, "good.key", KEY.as_bytes(), Reach::Owner);
    let open = key_file(&w, "open.key", KEY.as_bytes(), Reach::Everyone);
    let group = key_file(&w, "group.key", KEY.as_bytes(), Reach::Group);
    let not_hex = key_file(&w, "not-hex.key", b"0xzz", Reach::Owner);
    let empty = key_file(&w, "empty.key", b"", Reach::Owner);
    let long = key_file(&w, "long.key", &[b'a'; 4097], Reach::Owner);
    let not_text = key_file(&w, "not-text.key", &[0xff, 0xfe, 0x00], Reach::Owner);
    let bom = key_file(&w, "bom.key", format!("\u{feff}{KEY}").as_bytes(), Reach::Owner);
    let zero = key_file(&w, "zero.key", format!("0x{}", "0".repeat(64)).as_bytes(), Reach::Owner);
    let order = key_file(&w, "order.key", ORDER.as_bytes(), Reach::Owner);
    std::fs::create_dir_all(w.join("a-directory")).expect("a directory");
    let dir = w.join("a-directory").display().to_string();
    let nowhere = w.join("nowhere.key").display().to_string();
    let init = |extra: &[&str]| {
        let mut a = vec!["init", "--data", "~/x", "--statement", "s.md"];
        a.extend_from_slice(extra);
        run(&w, &a)
    };
    let placed = |p: &str| format!("#7 ({} bytes)", p.len());
    for (form, extra, head, said) in [
        ("both", vec!["--key-file", good.as_str(), "--vault", "~/v"], "E_ARGS --key-file --vault".to_string(), "exactly one of these flags"),
        ("neither", vec![], "E_ARGS --key-file --vault".to_string(), "exactly one of these flags"),
        ("notThere", vec!["--key-file", nowhere.as_str()], format!("E_UNREADABLE {}", placed(&nowhere)), ""),
        ("aDirectory", vec!["--key-file", dir.as_str()], format!("E_UNREADABLE {}", placed(&dir)), ""),
        ("readableByOthers", vec!["--key-file", open.as_str()], format!("E_KEY {}", placed(&open)), "other accounts can read this file"),
        ("readableByTheGroup", vec!["--key-file", group.as_str()], format!("E_KEY {}", placed(&group)), "other accounts can read this file"),
        ("notHex", vec!["--key-file", not_hex.as_str()], format!("E_KEY {}", placed(&not_hex)), "not a key"),
        ("empty", vec!["--key-file", empty.as_str()], format!("E_KEY {}", placed(&empty)), "not a key"),
        ("pastTheCap", vec!["--key-file", long.as_str()], format!("E_KEY {}", placed(&long)), "over the cap"),
        ("notText", vec!["--key-file", not_text.as_str()], format!("E_KEY {}", placed(&not_text)), "not a key"),
        ("aByteOrderMark", vec!["--key-file", bom.as_str()], format!("E_KEY {}", placed(&bom)), "not a key"),
        ("zero", vec!["--key-file", zero.as_str()], format!("E_KEY {}", placed(&zero)), "not a key"),
        ("theOrder", vec!["--key-file", order.as_str()], format!("E_KEY {}", placed(&order)), "not a key"),
    ] {
        let (code, out, err) = init(&extra);
        assert_eq!((code, out.is_empty()), (2, true), "{form}: misuse, nothing on stdout: {err}");
        assert!(err.starts_with(&head), "{form}: named: {err}");
        assert!(err.contains(said), "{form}: {err}");
        assert!(!err.contains(&KEY[2..]), "{form}: the key is never echoed");
    }
    assert!(!w.join("x").exists(), "nothing written by any of them");
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn every_verb_that_takes_the_key_takes_the_key_file() {
    let w = scratch("verbs");
    let open = key_file(&w, "open.key", KEY.as_bytes(), Reach::Everyone);
    let takes: Vec<&str> = galeed_cli::verbs::VERBS.iter().copied().filter(|v| galeed_cli::verbs::accepts(v, false).is_some_and(|f| f.contains(&galeed_cli::args::KEY_FILE))).collect();
    assert!(takes.len() > 30, "the verbs that take a key: {takes:?}");
    for verb in &takes {
        let (_, _, err) = run(&w, &[verb, "--key-file", &open]);
        assert!(!err.contains("not among this verb's flags"), "{verb}: takes --key-file: {err}");
    }
    for verb in galeed_cli::verbs::VERBS.iter().filter(|v| !takes.contains(v)) {
        let (code, _, err) = run(&w, &[verb, "--key-file", &open]);
        assert_eq!(code, 2, "{verb}");
        assert!(err.starts_with("E_ARGS --key-file") && err.contains("not among this verb's flags"), "{verb}: a verb without a key does not take it: {err}");
    }
    let _ = std::fs::remove_dir_all(&w);
}
