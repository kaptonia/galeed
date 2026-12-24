use super::send_gates::{node, Node, Reply};
use std::process::Command;

const CHAIN: u64 = 11_155_111;

fn row() -> galeed_chain::deploy::Row {
    *galeed_chain::deploy::ROWS.iter().find(|r| r.chain_id == CHAIN).expect("the preset row")
}

fn sepolia(head: u64) -> Node {
    node(move |method, _| {
        Reply::Result(match method {
            "eth_chainId" => format!("\"0x{CHAIN:x}\""),
            "eth_blockNumber" => format!("\"0x{head:x}\""),
            "eth_getBlockByNumber" => format!("{{\"hash\":\"0x{head:064x}\",\"number\":\"0x{head:x}\",\"timestamp\":\"0x6d0f3a00\",\"baseFeePerGas\":\"0x1\"}}"),
            "eth_getLogs" => "[]".into(),
            "eth_getCode" => "\"0x\"".into(),
            _ => "null".into(),
        })
    })
}

fn beside(url: &str) -> String {
    url.replace("127.0.0.1", "localhost")
}

fn starts(n: &Node) -> Vec<u64> {
    n.asked("eth_getLogs")
        .iter()
        .flat_map(|b| b.split("\"fromBlock\":\"0x").skip(1).filter_map(|r| r.split('"').next().and_then(|h| u64::from_str_radix(h, 16).ok())).collect::<Vec<_>>())
        .collect()
}

fn fetched(at: &std::path::Path, url: &str, from: u64, asks: &std::path::Path) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_galeed"))
        .args(["roster-fetch", "--chain", &CHAIN.to_string(), "--registry", row().registry, "--from-block", &from.to_string(), "--who", &format!("0x{}", "22".repeat(20)), "--rpc", url, "--rpc", &beside(url)])
        .current_dir(at)
        .env(galeed_os::HOME_VAR, at.join("user"))
        .env("LANG", "en_US.UTF-8")
        .env(galeed_cli::names::ASKS_OUT, asks)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("galeed runs");
    (out.status.code(), String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string())
}

#[test]
fn a_roster_read_on_the_preset_registry_asks_no_logs_before_its_deployment_block() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let at = std::env::temp_dir().join(format!("gl-log-floor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(at.join("user")).expect("a scratch folder");
    let deployed = row().from_block;
    let head = deployed + 300;
    let mut said = Vec::new();
    for from in [0, 1, deployed] {
        let n = sepolia(head);
        let asks = at.join(format!("asks-{from}.jsonl"));
        let (code, out, err) = fetched(&at, &n.url, from, &asks);
        let asked = starts(&n);
        assert!(!asked.is_empty(), "start {from}: the registry's logs were asked: {code:?} {out} {err}");
        assert!(asked.iter().all(|s| *s >= deployed), "start {from}: no log question before block {deployed}: {asked:?}");
        let rows: Vec<galeed::json::Value> = std::fs::read_to_string(&asks).unwrap_or_default().lines().filter_map(|l| galeed::json::parse(l.as_bytes()).ok()).collect();
        let written: Vec<(u64, String)> = rows.iter().filter(|r| r.get("method").and_then(galeed::json::Value::as_str) == Some("eth_getLogs")).filter_map(|r| Some((r.get("from").and_then(galeed::json::Value::as_int)?, r.get("lane").and_then(galeed::json::Value::as_str)?.to_string()))).collect();
        assert!(!written.is_empty() && written.iter().all(|(f, lane)| *f >= deployed && lane == "node"), "start {from}: the asks file says each log question from block {deployed} on, on the node lane: {written:?}");
        said.push((code, out));
    }
    assert!(said.iter().all(|s| *s == said[2]), "the same answer as read from the deployment block: {said:?}");
    let _ = std::fs::remove_dir_all(&at);
}

fn mcp_fetch(at: &std::path::Path, public: &str, index: Option<&str>, asks: &std::path::Path) -> String {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_galeed"));
    c.arg("mcp");
    if let Some(i) = index {
        c.args(["--log-index", &format!("{CHAIN}={i}")]);
    }
    let mut child = c
        .current_dir(at)
        .env(galeed_os::HOME_VAR, at.join("user"))
        .env("LANG", "en_US.UTF-8")
        .env(galeed_cli::names::ASKS_OUT, asks)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("galeed mcp starts");
    let mut input = child.stdin.take().expect("stdin");
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"roster-fetch","arguments":{{"chain":"{CHAIN}","registry":"{}","from-block":"0","who":["0x{}"],"rpc":["{public}","{}"]}}}}}}"#,
        row().registry,
        "22".repeat(20),
        beside(public)
    );
    for line in [r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#, call.as_str()] {
        input.write_all(line.as_bytes()).and_then(|_| input.write_all(b"\n")).expect("a line goes in");
    }
    drop(input);
    let out = child.wait_with_output().expect("galeed mcp ends");
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn a_log_index_given_to_mcp_is_asked_by_the_reading_tool_it_starts() {
    let at = std::env::temp_dir().join(format!("gl-log-floor-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(at.join("user")).expect("a scratch folder");
    let head = row().from_block + 300;
    for given in [true, false] {
        let (public, index) = (sepolia(head), sepolia(head));
        let asks = at.join(format!("asks-{given}.jsonl"));
        let said = mcp_fetch(&at, &public.url, given.then_some(index.url.as_str()), &asks);
        let lanes: Vec<String> = std::fs::read_to_string(&asks).unwrap_or_default().lines().filter_map(|l| galeed::json::parse(l.as_bytes()).ok()).filter_map(|r| r.get("lane").and_then(galeed::json::Value::as_str).map(str::to_string)).collect();
        if given {
            assert!(!index.asked("eth_getLogs").is_empty(), "victim: one who started mcp with a log index, whose reading tool asked only the public node: {said}");
            assert!(lanes.iter().any(|l| l == "index"), "the tool's asks file has an index line: {lanes:?}");
        } else {
            assert!(index.asked("eth_getLogs").is_empty() && !lanes.iter().any(|l| l == "index"), "no log index given, none asked: {lanes:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&at);
}
