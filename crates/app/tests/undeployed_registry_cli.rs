use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const ME: &str = "0x00000000000000000000000000000000000000b1";
const ENTRY: &str = "0x0e1d1866c82d472f5a43e500c779a0113bffca2da6d751efd7f569fed3d97932";
const CODE: &str = "0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-r2211-{tag}-{}", std::process::id()));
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
    if let Ok(d) = std::env::var("T141_WALK") {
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

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn mainnet_dir(tag: &str) -> (PathBuf, String, String, String) {
    home_dir(tag, "1")
}

fn home_dir(tag: &str, chain: &str) -> (PathBuf, String, String, String) {
    let root = scratch(tag);
    let d = root.join("d").to_str().unwrap().to_string();
    let key = root.join("judge.key");
    {
        use std::io::Write;
        let mut o = galeed_os::Options::new();
        o.write(true).create_new(true);
        let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/judge.key")).unwrap();
        galeed_os::owner_only(&mut o).open(&key).unwrap().write_all(&bytes).unwrap();
    }
    let (c, v, out) = run(&root, &["endpoints-set", "--data", &d, "--root", ME, "--chain", chain, "--rpc", "http://127.0.0.1:9"]);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{out}");
    (root, d, key.to_str().unwrap().to_string(), out)
}

fn checksummed(a: &str) -> String {
    let lower = a.trim_start_matches("0x").to_ascii_lowercase();
    let h = galeed::cryptox::keccak256(lower.as_bytes());
    let mut out = String::from("0x");
    for (i, ch) in lower.chars().enumerate() {
        let nib = (h[i / 2] >> if i % 2 == 0 { 4 } else { 0 }) & 0xf;
        out.push(if ch.is_ascii_alphabetic() && nib >= 8 { ch.to_ascii_uppercase() } else { ch });
    }
    out
}

#[test]
fn an_undeployed_registry_is_refused_by_its_name_before_any_node_is_asked() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let Some(bare) = galeed_cli::chain::ROWS.iter().find(|p| !p.registry_deployed) else {
        return;
    };
    let chain = bare.id.to_string();
    let (root, d, key, mut raw) = home_dir("t106", &chain);
    let reg_lower = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let reg = reg_lower.as_str();
    let exits: [(&str, Vec<&str>); 3] = [
        ("anchor", vec!["anchor", "--entry", ENTRY, "--registry", reg, "--code-hash", CODE, "--data", &d, "--root", ME, "--key-file", &key]),
        ("export-bundle", vec!["export-bundle", "--data", &d, "--root", ME, "--out", "o.json", "--registry", reg]),
        ("judgment-export", vec!["judgment-export", "--entry", ENTRY, "--data", &d, "--root", ME, "--registry", reg]),
    ];
    for (name, args) in exits {
        let (node, asked) = counting_node();
        let mut a = args.clone();
        a.extend(["--rpc", node.as_str()]);
        let (c, v, out) = run(&root, &a);
        let n = asked.load(Ordering::SeqCst);
        raw.push_str(&format!("{out}node connections: {n}\n\n"));
        let scan = v.get("scan").cloned().unwrap_or(Value::Null);
        assert_eq!((c, s(&v, "reason"), s(&v, "token"), s(&v, "why"), s(&scan, "reason"), n), (1, Some("E_GATE_REFUSED"), Some("chain-unreadable"), Some("scan-refused"), Some(galeed_chain::logs::UNDEPLOYED), 0), "{name}: {out}");
    }
    let (node, asked) = counting_node();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", ME, "--registry", reg, "--rpc", &node]);
    let n = asked.load(Ordering::SeqCst);
    raw.push_str(&format!("{out}node connections: {n}\n\n"));
    let scan = v.get("scan").cloned().unwrap_or(Value::Null);
    assert_eq!((c, s(&v, "reason"), s(&scan, "reason"), n), (4, Some("E_SCAN"), Some(galeed_chain::logs::UNDEPLOYED), 0), "audit: {out}");
    let (node, asked) = counting_node();
    let (c, v, out) = run(&root, &["papers-service-of", "--address", ME, "--registry", reg, "--chain", &chain, "--rpc", &node]);
    raw.push_str(&format!("{out}node connections: {}\n\n", asked.load(Ordering::SeqCst)));
    assert_eq!((c, s(&v, "reason"), s(&v, "token")), (1, Some("E_DESK_RULE"), Some(galeed_chain::logs::UNDEPLOYED)), "papers-service-of: {out}");
    walk("t106-mainnet-registry", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_address_flag_has_one_gate_whatever_its_case() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, d, key, mut raw) = mainnet_dir("t107");
    let lower = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let mixed = checksummed(&lower);
    assert_ne!(mixed, lower, "the test's address has letters to case");
    let mut answers = Vec::new();
    for reg in [lower.as_str(), mixed.as_str()] {
        let (c1, v1, o1) = run(&root, &["anchor", "--entry", ENTRY, "--registry", reg, "--code-hash", CODE, "--data", &d, "--root", ME, "--key-file", &key, "--rpc", "http://127.0.0.1:9"]);
        let (c2, v2, o2) = run(&root, &["kit-fetch", "--tx", ENTRY, "--entry", ENTRY, "--registry", reg, "--data", &d, "--root", ME, "--rpc", "http://127.0.0.1:9"]);
        raw.push_str(&o1);
        raw.push_str(&o2);
        assert!(!o1.contains("E_ARGS") && !o2.contains("E_ARGS"), "{reg}: {o1}{o2}");
        answers.push(((c1, v1), (c2, v2)));
    }
    assert_eq!(answers[0], answers[1], "the mixed-case address answers as the lowercase one: {raw}");
    walk("t107-address-case", &raw);
    let _ = std::fs::remove_dir_all(&root);
}
