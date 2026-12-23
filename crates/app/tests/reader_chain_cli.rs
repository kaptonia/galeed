use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const JUDGE: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
const GUILD: &str = "0x1111111111111111111111111111111111111111";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-r2210-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("d")).unwrap();
    d
}

fn run(root: &Path, args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(BIN).args(args).current_dir(root).env(galeed_os::HOME_VAR, root).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2").output().unwrap();
    let raw = format!("$ galeed {}\nexit {}\n{}{}\n", args.join(" "), out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), json::read_open(&out.stdout).unwrap_or(Value::Null), raw)
}

fn walk(name: &str, text: &str) {
    if let Ok(d) = std::env::var("T143_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

fn counting_node() -> (String, Arc<AtomicUsize>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://127.0.0.1:{}/", l.local_addr().unwrap().port());
    let n = Arc::new(AtomicUsize::new(0));
    let seen = n.clone();
    std::thread::spawn(move || {
        while let Ok((mut s, _)) = l.accept() {
            seen.fetch_add(1, Ordering::SeqCst);
            let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(300)));
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (url, n)
}

fn token(v: &Value) -> Option<&str> {
    v.get("token").and_then(Value::as_str)
}

#[test]
fn a_reader_with_no_working_directory_reads_the_chain_it_says() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let sepolia = galeed_cli::names::SEPOLIA.to_string();
    let pointer = |c: &str| format!("galeed:guild:{c}:{GUILD}");
    let root = scratch("reader");
    let mut raw = String::new();
    for verb in ["payout-verify", "referral-list", "dues-list"] {
        let extra: Vec<&str> = if verb == "payout-verify" { vec!["--contract", "0x2222222222222222222222222222222222222222"] } else { vec![] };
        let forms: [(&str, Vec<String>); 5] = [
            ("chain", vec!["--chain".into(), sepolia.clone(), "--issuer".into(), JUDGE.into()]),
            ("pointer", vec!["--issuer".into(), pointer(&sepolia)]),
            ("disagree", vec!["--chain".into(), "1".into(), "--issuer".into(), pointer(&sepolia)]),
            ("none", vec!["--issuer".into(), JUDGE.into()]),
            ("mainnet-pointer", vec!["--issuer".into(), pointer("1")]),
        ];
        for (form, flags) in forms {
            let (node, asked) = counting_node();
            let mut args: Vec<&str> = vec![verb];
            args.extend(flags.iter().map(String::as_str));
            args.extend(extra.iter().copied());
            args.extend(["--rpc", node.as_str()]);
            let (c, v, out) = run(&root, &args);
            let n = asked.load(Ordering::SeqCst);
            raw.push_str(&format!("## {verb} · {form}\n{out}node connections: {n}\n\n"));
            match form {
                "chain" | "pointer" => {
                    assert!(n > 0, "{verb} {form}: the said chain (Sepolia) is asked: {out}");
                    assert!(!matches!(token(&v), Some("chain-unset" | "network-fixed" | "registry-undeployed")), "{verb} {form}: read on the chain said: {out}");
                }
                "disagree" => assert_eq!((c, token(&v), n), (1, Some(galeed_cli::chain::R_NETWORK_FIXED), 0), "{verb} {form}: {out}"),
                "none" => assert_eq!((c, token(&v), n), (1, Some(galeed_cli::chain::R_CHAIN_UNSET), 0), "{verb} {form}: never the first row: {out}"),
                _ => assert!(n > 0 && token(&v) != Some(galeed_chain::logs::UNDEPLOYED), "{verb} {form}: the pointer's chain (mainnet) is asked: {out}"),
            }
        }
    }
    walk("t107-readers-four-forms", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_network_gate_judges_the_chain_of_the_account_the_verb_acts_as() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let root = scratch("gate");
    let d = root.join("d");
    let d_s = d.to_str().unwrap().to_string();
    let key = root.join("judge.key");
    {
        use std::io::Write;
        let mut o = galeed_os::Options::new();
        o.write(true).create_new(true);
        let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/judge.key")).unwrap();
        galeed_os::owner_only(&mut o).open(&key).unwrap().write_all(&bytes).unwrap();
    }
    let key_s = key.to_str().unwrap().to_string();
    let sepolia = galeed_cli::names::SEPOLIA.to_string();
    let mut raw = String::new();
    let (c, v, out) = run(&root, &["endpoints-set", "--data", &d_s, "--root", JUDGE, "--chain", &sepolia, "--rpc", "http://127.0.0.1:9"]);
    raw.push_str(&out);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{out}");
    let start = galeed_cli::chain::SEPOLIA_FROM_BLOCK.to_string();
    let (_, v, out) = run(&root, &["amanah-publish", "--data", &d_s, "--key-file", &key_s, "--start-block", &start, "--rpc", "http://127.0.0.1:9"]);
    raw.push_str(&out);
    assert_ne!(token(&v), Some(galeed_cli::chain::R_NETWORK_FIXED), "Sepolia's own start on a directory that said Sepolia: {out}");
    let (c, v, out) = run(&root, &["amanah-publish", "--data", &d_s, "--key-file", &key_s, "--start-block", "0", "--rpc", "http://127.0.0.1:9"]);
    raw.push_str(&out);
    assert_eq!((c, token(&v)), (1, Some(galeed_cli::chain::R_NETWORK_FIXED)), "mainnet's start on a Sepolia directory: {out}");
    walk("t108-gate-acting-account", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_guilds_figures_are_read_on_the_chain_its_pointer_says() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let root = scratch("guild");
    let d = root.join("d");
    let d_s = d.to_str().unwrap().to_string();
    let (node, asked) = counting_node();
    let pointer = format!("galeed:guild:{}:{GUILD}", galeed_cli::names::SEPOLIA);
    let (_, v, out) = run(&root, &["guild-dues", "--data", &d_s, "--root", JUDGE, "--guild", &pointer, "--registry", galeed_cli::chain::REGISTRY, "--rpc", &node]);
    let n = asked.load(Ordering::SeqCst);
    walk("t107-guild-dues-pointer", &format!("{out}node connections: {n}\n"));
    assert!(n > 0 && token(&v) != Some(galeed_chain::logs::UNDEPLOYED) && token(&v) != Some(galeed_cli::chain::R_CHAIN_UNSET), "read on Sepolia, the pointer's chain: {out}");
    let src = include_str!("../src/cli_app.rs");
    assert!(src.contains("match node_line_on(o, chain) { Ok(w) => Some(w), Err(v) => return v }"), "token-add reads on its row's chain");
    assert!(!src.contains("fn flag_line("), "no reader falls to the first row by the bare flags");
    let _ = std::fs::remove_dir_all(&root);
}
