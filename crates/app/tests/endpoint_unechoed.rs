use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const ROOT: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
const SECRET: &str = "S3CRETk3y";

struct Ran {
    code: i32,
    out: Vec<u8>,
    err: String,
}

fn run(args: &[&str]) -> Ran {
    let home = own_home();
    let mut c = Command::new(BIN);
    c.args(args).current_dir(&home).env(galeed_os::HOME_VAR, &home);
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        c.env_remove(k);
    }
    let o = c.output().expect("galeed runs");
    Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: String::from_utf8_lossy(&o.stderr).to_string() }
}

fn own_home() -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("galeed-cli-home-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a home");
    lay(&d.join("basis.json"), br#"{"chains":[]}"#);
    d
}

fn lay(p: &Path, bytes: &[u8]) {
    use std::io::Write;
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    o.open(p).expect("the file").write_all(bytes).expect("its bytes");
}

fn audit(values: &[&str]) -> Ran {
    let mut args = vec!["audit", "--data", "~/data", "--root", ROOT, "--basis", "basis.json"];
    for v in values {
        args.extend(["--rpc", v]);
    }
    run(&args)
}

fn anchor(value: &str) -> Ran {
    audit(&[value])
}

fn anchor_over_a_ledger(value: &str) -> Ran {
    let home = own_home();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let key = home.join("judge.key");
    {
        use std::io::Write;
        let mut o = galeed_os::Options::new();
        o.write(true).create_new(true);
        galeed_os::owner_only(&mut o).open(&key).expect("the key file").write_all(&std::fs::read(from.join("judge.key")).expect("the key")).expect("its bytes");
    }
    std::fs::copy(from.join("statement.md"), home.join("statement.md")).expect("the statement");
    let made = Command::new(BIN).args(["init", "--data", "~/data", "--key-file", "judge.key", "--statement", "statement.md"]).current_dir(&home).env(galeed_os::HOME_VAR, &home).output().expect("runs");
    assert_eq!(made.status.code(), Some(0), "{}", String::from_utf8_lossy(&made.stderr));
    lay(&home.join("chain.json"), br#"{"chains":[{"chainId":31337,"fromBlock":0,"registries":["0x5fbdb2315678afecb367f032d93f642f64180aa3"],"senders":[],"toBlock":4}]}"#);
    let mut c = Command::new(BIN);
    c.args(["audit", "--data", "~/data", "--root", ROOT, "--basis", "chain.json", "--rpc", value]).current_dir(&home).env(galeed_os::HOME_VAR, &home);
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        c.env_remove(k);
    }
    let o = c.output().expect("galeed runs");
    Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: String::from_utf8_lossy(&o.stderr).to_string() }
}

fn refused(r: &Ran, first: &str, second: &str) {
    let lines: Vec<&str> = r.err.lines().collect();
    assert_eq!((r.code, lines.as_slice()), (2, [first, second].as_slice()), "{}", r.err);
    assert!(r.out.is_empty(), "stdout: {}", String::from_utf8_lossy(&r.out));
    assert!(!r.err.contains(SECRET), "the key is echoed: {}", r.err);
}

const SHAPE: &str = "not an endpoint address";
const NOT_INT: &str = "an endpoint is an http:// or https:// address";
const SCHEME: &str = "an endpoint is an http:// or https:// address";
const PORT: &str = "an endpoint's port must be a whole number from 0 to 65535";
const ADDRESS: &str = "not an endpoint address";

#[test]
fn a_url_without_a_chain_id_is_named_by_place_and_length() {
    let v = format!("wss://node.example/v3/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), SCHEME);
}

#[test]
fn an_empty_value_is_named_by_place_and_length() {
    refused(&anchor(""), "E_ARGS #9 (0 bytes)", SCHEME);
}

#[test]
fn an_empty_chain_id_is_named_by_place_and_length() {
    let v = format!("=https://node.example/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), NOT_INT);
}

#[test]
fn a_url_with_an_equals_in_its_query_is_not_said_in_part() {
    let v = format!("wss://node.example/?apikey={SECRET}");
    let r = anchor(&v);
    refused(&r, &format!("E_ARGS #9 ({} bytes)", v.len()), NOT_INT);
    assert!(!r.err.contains("node.example"), "{}", r.err);
}

#[test]
fn a_chain_id_past_64_bits_is_named_by_place_and_length() {
    let v = format!("18446744073709551616=https://node.example/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), NOT_INT);
}

#[test]
fn a_negative_chain_id_is_named_by_place_and_length() {
    let v = format!("-1=https://node.example/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), NOT_INT);
}

#[test]
fn a_chain_id_with_no_address_says_the_chain_id() {
    refused(&anchor("31337="), "E_ARGS #9 (31337= + 0 bytes)", SCHEME);
}

#[test]
fn a_chain_id_with_only_white_space_after_says_the_chain_id_and_that_length() {
    refused(&anchor("31337=   "), "E_ARGS #9 (31337= + 3 bytes)", SCHEME);
}

#[test]
fn a_scheme_out_of_the_set_says_the_chain_id_and_the_length_after() {
    let after = format!("wss://node.example/{SECRET}");
    refused(&anchor(&format!("1={after}")), &format!("E_ARGS #9 (1= + {} bytes)", after.len()), SCHEME);
}

#[test]
fn a_port_past_16_bits_is_named_by_place_and_length() {
    let v = format!("https://node.example:65536/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), PORT);
}

#[test]
fn an_empty_port_is_named_by_place_and_length() {
    let v = format!("https://node.example:/{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), PORT);
}

#[test]
fn a_user_and_password_in_the_address_are_never_echoed() {
    let v = format!("https://user:{SECRET}@node.example/");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), ADDRESS);
}

#[test]
fn white_space_inside_the_address_is_named_by_place_and_length() {
    let v = format!("https://node.example/a {SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), SHAPE);
}

#[test]
fn a_line_end_inside_the_address_keeps_the_first_line_whole() {
    let v = format!("https://node.example/\n{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), SHAPE);
}

#[test]
fn a_tab_inside_the_address_is_named_by_place_and_length() {
    let v = format!("https://node.example/\t{SECRET}");
    refused(&anchor(&v), &format!("E_ARGS #9 ({} bytes)", v.len()), SHAPE);
}

#[test]
fn the_chain_id_is_said_as_read() {
    refused(&anchor(" +01=wss://h"), "E_ARGS #9 (1= + 7 bytes)", SCHEME);
    refused(&anchor(" +01=wss://h\t"), "E_ARGS #9 (1= + 8 bytes)", SCHEME);
}

#[test]
fn white_space_at_either_end_reads() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().expect("addr").port();
    let r = anchor_over_a_ledger(&format!(" \thttp://127.0.0.1:{port}/\n "));
    assert_eq!(r.code, 4, "{}", r.err);
}

#[test]
fn scan_names_the_place_and_asks_no_node_before_judging_every_value() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let good = format!("http://{}/", l.local_addr().expect("addr"));
    let asked = Arc::new(AtomicUsize::new(0));
    let a = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            a.fetch_add(1, Ordering::SeqCst);
            drop(s);
        }
    });
    let after = format!("wss://node.example/{SECRET}");
    let r = audit(&[&good, &format!("31337={after}")]);
    refused(&r, &format!("E_ARGS #11 (31337= + {} bytes)", after.len()), SCHEME);
    assert_eq!(asked.load(Ordering::SeqCst), 0, "no node asked");
}

#[test]
fn two_good_values_for_anchor_name_the_flag() {
    refused(&audit(&["http://127.0.0.1:1/", "http://127.0.0.1:1"]), "E_ARGS --rpc", "the same endpoint is given twice");
}

#[test]
fn a_value_that_reads_is_not_misuse() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().expect("addr").port();
    let r = anchor_over_a_ledger(&format!("http://127.0.0.1:{port}/"));
    assert_eq!(r.code, 4, "{}", r.err);
}

#[test]
fn a_key_in_a_node_address_is_never_said() {
    let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = dead.local_addr().expect("addr").port();
    drop(dead);
    for value in [format!("http://127.0.0.1:{port}/v3/{SECRET}"), format!("http://127.0.0.1:{port}/rpc?apikey={SECRET}")] {
        let r = anchor_over_a_ledger(&value);
        let out = String::from_utf8_lossy(&r.out).to_string();
        assert_eq!(r.code, 4, "{value}: {out} {}", r.err);
        assert!(out.contains("E_SCAN"), "{out}");
        assert!(!out.contains(SECRET) && !r.err.contains(SECRET), "the key is said: {out} {}", r.err);
    }
    let value = format!("http://door:{SECRET}@127.0.0.1:{port}/rpc");
    let r = anchor_over_a_ledger(&value);
    let out = String::from_utf8_lossy(&r.out).to_string();
    assert!(r.code != 0, "{value}: {out} {}", r.err);
    assert!(!out.contains(SECRET) && !r.err.contains(SECRET), "the key is said: {out} {}", r.err);
}
