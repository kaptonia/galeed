use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const ME: &str = "0x00000000000000000000000000000000000000b1";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-r2208-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("d")).unwrap();
    d
}

fn run(root: &Path, args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(BIN).args(args).current_dir(root).env(galeed_os::HOME_VAR, root).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2").output().unwrap();
    let raw = format!("$ galeed {}\nexit {}\n{}{}", args.join(" "), out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), json::read_open(&out.stdout).unwrap_or(Value::Null), raw)
}

fn walk(name: &str, text: &str) {
    if let Ok(d) = std::env::var("T145_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

fn counting_node() -> (String, Arc<AtomicUsize>) {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://127.0.0.1:{}/", l.local_addr().unwrap().port());
    let n = Arc::new(AtomicUsize::new(0));
    let seen = n.clone();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        while let Ok((s, _)) = l.accept() {
            seen.fetch_add(1, Ordering::SeqCst);
            held.push(s);
        }
    });
    (url, n)
}

fn token(v: &Value) -> Option<&str> {
    v.get("token").and_then(Value::as_str)
}

#[test]
fn a_working_directory_gets_the_sample_registry_only_on_the_chain_it_said() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let sepolia = galeed_cli::chain::ROWS[1].id;
    let mut raw = String::new();
    let said = scratch("said");
    let d = said.join("d");
    let (c, v, out) = run(&said, &["endpoints-set", "--data", d.to_str().unwrap(), "--root", ME, "--chain", &sepolia.to_string(), "--rpc", "http://127.0.0.1:9"]);
    raw.push_str(&out);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{out}");
    assert_eq!(galeed_cli::chain::workdir_chain(&d, ME), Some(sepolia), "the directory said its chain");
    let got = app::endpoints::registry_read(&d, ME);
    raw.push_str(&format!("registry_read(said) = {got:?}\n"));
    assert_eq!(got, Ok(Some((sepolia, app::amanah::canon_addr(app::endpoints::SAMPLE_REGISTRY)))), "the sample on the chain it said");
    let unsaid = scratch("unsaid");
    let d = unsaid.join("d");
    app::archive::bed(&d, ME).expect("the seat's room, as the window beds it");
    assert!(app::endpoints::seed(&d, ME), "the factory sample laid");
    assert_eq!(galeed_cli::chain::workdir_chain(&d, ME), None, "the sample says no chain");
    let got = app::endpoints::registry_read(&d, ME);
    raw.push_str(&format!("registry_read(factory sample) = {got:?}\nhome_chain(factory sample) = {:?}\n", app::endpoints::home_chain(&d, ME)));
    assert_eq!(got, Ok(None), "no chain said: no registry, never the first row's");
    let (c, v, out) = run(&unsaid, &["registry-save", "--data", d.to_str().unwrap(), "--root", ME, "--registry", galeed_cli::chain::REGISTRY]);
    raw.push_str(&out);
    assert_eq!((c, token(&v)), (1, Some(galeed_cli::chain::R_CHAIN_UNSET)), "{out}");
    walk("t109-1-sample-registry", &raw);
    let _ = std::fs::remove_dir_all(&said);
    let _ = std::fs::remove_dir_all(&unsaid);
}

#[test]
fn a_registry_on_a_chain_where_it_is_not_deployed_is_refused_unasked() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let Some(mainnet) = galeed_cli::chain::ROWS.iter().find(|p| !p.registry_deployed) else {
        return;
    };
    let (node, asked) = counting_node();
    let root = scratch("undeployed");
    let d = root.join("d");
    let (c, v, out) = run(&root, &["registry-save", "--data", d.to_str().unwrap(), "--root", ME, "--chain", &mainnet.id.to_string(), "--registry", galeed_cli::chain::REGISTRY, "--rpc", &node]);
    let n = asked.load(Ordering::SeqCst);
    walk("t109-2-registry-undeployed", &format!("{out}node connections: {n}\n"));
    assert_eq!((c, token(&v)), (1, Some(galeed_chain::logs::UNDEPLOYED)), "{out}");
    assert_eq!(n, 0, "no node asked: {out}");
    assert!(app::endpoints::registry_read(&d, ME).map(|r| r.map(|(_, a)| a)) != Ok(Some(galeed_cli::chain::REGISTRY.to_ascii_lowercase())), "nothing kept");
    let _ = std::fs::remove_dir_all(&root);
}
