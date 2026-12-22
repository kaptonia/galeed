use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const KEY: &str = "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";
const ROOT: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";

struct Ran {
    code: i32,
    out: Vec<u8>,
    err: String,
}

fn run(args: &[&str], env: &[(&str, &str)]) -> Ran {
    let mut c = Command::new(BIN);
    c.args(args).env(galeed_os::HOME_VAR, own_home());
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        c.env_remove(k);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("galeed runs");
    Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: String::from_utf8_lossy(&o.stderr).to_string() }
}

fn own_home() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    std::env::temp_dir().join(format!("gl-cli-home-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)))
}

fn first_line(r: &Ran) -> &str {
    r.err.lines().next().unwrap_or("")
}

#[test]
fn the_lines_for_people_follow_the_systems_language() {
    let args = ["contract", "--basis", "b.json"];
    for (env, zh) in [
        (vec![], false),
        (vec![("LANG", "zh_CN.UTF-8")], true),
        (vec![("LANG", "en_US.UTF-8")], false),
        (vec![("LANG", "C")], false),
        (vec![("LANG", "en_US.UTF-8"), ("LC_ALL", "zh_TW.UTF-8")], true),
        (vec![("LC_MESSAGES", "zh_CN"), ("LANG", "en_US")], true),
        (vec![("LANGUAGE", "zh_CN:en")], true),
        (vec![("LANG", "")], false),
    ] {
        let r = run(&args, &env);
        let second = r.err.lines().nth(1).unwrap_or("");
        assert_eq!((r.code, first_line(&r)), (2, "E_ARGS --basis"), "{env:?}");
        assert_eq!(second == "不在此动词的选项列表中", zh, "{env:?}: {second}");
        assert_eq!(second == "not among this verb's flags", !zh, "{env:?}: {second}");
    }
}

#[test]
fn a_word_that_may_be_anything_is_never_echoed() {
    let secret = "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";
    let r = run(&["show", secret], &[]);
    assert_eq!((r.code, first_line(&r)), (2, "E_ARGS #2 (66 bytes)"));
    assert!(!r.err.contains(&secret[2..]), "{}", r.err);
    let r = run(&["show", "--ledger", "x", secret], &[]);
    assert_eq!(first_line(&r), "E_ARGS #4 (66 bytes)");
    let r = run(&[secret], &[]);
    assert_eq!((r.code, first_line(&r)), (2, "E_ARGS #1 (66 bytes)"));
    assert!(!r.err.contains(&secret[2..]));
    #[cfg(unix)]
    {
        // SAFETY: on unix an OS string's encoded bytes are any bytes at all.
        let not_text = unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b"\xffsecret") };
        let o = Command::new(BIN).arg("show").arg(not_text).env(galeed_os::HOME_VAR, own_home()).output().expect("runs");
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        assert_eq!((o.status.code(), err.lines().next()), (Some(2), Some("E_ARGS #2 (7 bytes)")));
        assert!(!err.contains("secret"), "{err}");
    }
}

#[test]
fn a_number_past_the_ceiling_and_a_bad_port_are_said_as_that() {
    let en = [("LANG", "en_US.UTF-8")];
    let ceiling = "not a whole number (decimal, no leading zeros, at most 9007199254740991)";
    for value in ["9007199254740992", "18446744073709551615", "18446744073709551616"] {
        let r = run(&["audit", "--data", "~/data", "--root", ROOT, "--basis", "b.json", "--rpc", "http://127.0.0.1:1/", "--start-block", value], &en);
        assert_eq!((r.code, first_line(&r), r.err.lines().nth(1).unwrap_or("")), (2, "E_ARGS --start-block", ceiling), "{value}: {}", r.err);
    }
    for (url, said) in [("https://h:65536", "an endpoint's port must be a whole number from 0 to 65535"), ("https://h:", "an endpoint's port must be a whole number from 0 to 65535"), ("wss://h", "an endpoint is an http:// or https:// address")] {
        let r = run(&["audit", "--data", "~/data", "--root", ROOT, "--basis", "b.json", "--rpc", url], &en);
        assert_eq!((r.code, r.err.lines().nth(1).unwrap_or("")), (2, said), "{url}");
    }
}

#[test]
fn no_misuse_line_echoes_a_word_the_person_typed() {
    let secret = &KEY[2..];
    let key_eq = format!("--key={KEY}");
    let nosuch_eq = format!("--nosuch={KEY}");
    let hash_bad = format!("0x{secret}zz");
    let path = format!("/nowhere/{secret}");
    let entry_bad = format!("0x{secret}0");
    let cases: Vec<(Vec<&str>, String, &str)> = vec![
        (vec!["anchor", &key_eq], format!("E_ARGS #2 ({} bytes)", key_eq.len()), "this flag needs a value"),
        (vec!["anchor", &key_eq, "x"], format!("E_ARGS #2 ({} bytes)", key_eq.len()), "not among this verb's flags"),
        (vec!["annotation", &key_eq, "x"], format!("E_ARGS #2 ({} bytes)", key_eq.len()), "not among this verb's flags"),
        (vec!["annotation", &nosuch_eq, "x"], format!("E_ARGS #2 ({} bytes)", nosuch_eq.len()), "not among this verb's flags"),
        (vec!["annotation", "--nosuch", KEY], "E_ARGS #2 (8 bytes)".to_string(), "not among this verb's flags"),
        (vec!["contract", "--key", KEY], "E_ARGS --key".to_string(), "not among this verb's flags"),
        (vec!["venue-check", "--contract", &hash_bad, "--code-hash", &entry_bad, "--rpc", "http://127.0.0.1:1/"], "E_ARGS --contract".to_string(), "not 0x and 40 hex digits"),
        (vec!["venue-check", "--contract", "0x5fbdb2315678afecb367f032d93f642f64180aa3", "--code-hash", &entry_bad, "--rpc", "http://127.0.0.1:1/"], "E_ARGS --code-hash".to_string(), "not 0x and 64 hex digits"),
        (vec!["papers-note-check", "--note", &path], "E_UNREADABLE --note".to_string(), "cannot be read"),
        (vec!["annotation", secret], format!("E_ARGS #2 ({} bytes)", secret.len()), "not in the form --name"),
        (vec![secret], format!("E_ARGS #1 ({} bytes)", secret.len()), "not a verb"),
    ];
    for (args, first, second) in cases {
        let r = run(&args, &[]);
        assert_eq!((r.code, r.out.is_empty()), (2, true), "{args:?}: misuse, nothing on stdout: {}", r.err);
        assert_eq!(first_line(&r), first, "{args:?}: {}", r.err);
        assert!(r.err.lines().nth(1).is_some_and(|l| l.starts_with(second)), "{args:?}: {}", r.err);
        assert!(!r.err.contains(secret), "{args:?}: the word typed is said: {}", r.err);
    }
}
