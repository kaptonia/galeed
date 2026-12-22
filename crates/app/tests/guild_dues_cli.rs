use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const ME: &str = "0x00000000000000000000000000000000000000b1";
const GUILD: &str = "0x1111111111111111111111111111111111111111";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-r2213-{tag}-{}", std::process::id()));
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
    if let Ok(d) = std::env::var("T137_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

fn mainnet_node() -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut st = st;
                let mut raw = Vec::new();
                let mut buf = [0u8; 8192];
                let body = loop {
                    match st.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_string();
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break raw[i + 4..i + 4 + len].to_vec();
                    }
                };
                let one = |q: &Value| {
                    let id = q.get("id").map(json::canonical_text).unwrap_or_else(|| "1".into());
                    let result = match q.get("method").and_then(Value::as_str).unwrap_or_default() {
                        "eth_chainId" => "\"0x1\"".to_string(),
                        "eth_blockNumber" => "\"0x1500000\"".to_string(),
                        "eth_getBlockByNumber" => format!("{{\"number\":\"0x1500000\",\"timestamp\":\"0x6a000000\",\"hash\":\"0x{}\"}}", "ab".repeat(32)),
                        "eth_getLogs" => "[]".to_string(),
                        "eth_getCode" => "\"0x\"".to_string(),
                        _ => "null".to_string(),
                    };
                    format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{result}}}")
                };
                let answer = match json::read_open(&body) {
                    Some(Value::Arr(qs)) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
                    Some(q) => one(&q),
                    None => String::new(),
                };
                let _ = st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes());
            });
        }
    });
    url
}

#[test]
fn guild_dues_on_mainnet_relays_the_undeployed_registry_by_its_name() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let Some(bare) = galeed_cli::chain::ROWS.iter().find(|p| !p.registry_deployed) else {
        return;
    };
    let chain = bare.id.to_string();
    let root = scratch("t103");
    let d = root.join("d").to_str().unwrap().to_string();
    let node = mainnet_node();
    let (c, v, mut raw) = run(&root, &["endpoints-set", "--data", &d, "--root", ME, "--chain", &chain, "--rpc", &node]);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{raw}");
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let guild = format!("galeed:guild:{chain}:{GUILD}");
    let (c, v, out) = run(&root, &["guild-dues", "--data", &d, "--root", ME, "--guild", &guild, "--registry", &reg, "--rpc", &node]);
    raw.push_str(&out);
    walk("t103-guild-dues-mainnet", &raw);
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    assert_eq!((c, s("reason"), s("token"), s("detail")), (1, Some("E_DESK_RULE".into()), Some(galeed_chain::logs::UNDEPLOYED.into()), Some(chain.clone())), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}
