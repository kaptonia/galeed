use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub(super) const BIN: &str = env!("CARGO_BIN_EXE_galeed");
pub(super) const HEAD: u64 = galeed_cli::chain::SEPOLIA_FROM_BLOCK + 173_933;
pub(super) fn code() -> &'static str {
    static CODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CODE.get_or_init(|| {
        let want = app::publish::registry_code_hash().to_ascii_lowercase();
        let tape = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/anchor-registry.replay.json");
        let tape = std::fs::read_to_string(&tape).expect("the recording reads");
        let found = tape.split("\"result\":\"").skip(1).filter_map(|rest| rest.split('"').next()).find(|c| c.len() > 2 && galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(c).unwrap_or_default())) == want).map(str::to_string);
        found.expect("the recording holds the canonical registry code")
    })
}

pub(super) fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-r2214-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub(super) fn run(root: &Path, args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(BIN).args(args).current_dir(root).env(galeed_os::HOME_VAR, root).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2").output().unwrap();
    let raw = format!("$ galeed {}\nexit {}\n{}{}\n", args.join(" "), out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), json::read_open(&out.stdout).unwrap_or(Value::Null), raw)
}

pub(super) fn walk(name: &str, text: &str) {
    if let Ok(d) = std::env::var("T193_WALK").or_else(|_| std::env::var("T194_WALK")) {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Limited,
    Range30k,
    Range50k,
    Whole,
    Free10,
    Echo10k,
    Stalled,
    LogsLimited,
    LogsLast,
    Pruned50k,
    OtherChain,
    CodeRefused,
    NoCode,
    OtherCode,
}

pub(super) struct Heard {
    pub(super) asked: Mutex<Vec<(String, String, String)>>,
    pub(super) sent: Mutex<Vec<String>>,
    pub(super) head: u64,
}

impl Default for Heard {
    fn default() -> Heard {
        Heard::at(HEAD)
    }
}

impl Heard {
    pub(super) fn at(head: u64) -> Heard {
        Heard { asked: Mutex::default(), sent: Mutex::default(), head }
    }
    pub(super) fn log_spans(&self, node: &str) -> Vec<u64> {
        self.asked.lock().unwrap().iter().filter(|(n, m, _)| n == node && m == "eth_getLogs").map(|(_, _, p)| span(&json::read_open(p.as_bytes()).unwrap_or(Value::Null), self.head).unwrap_or(0)).collect()
    }
    fn wait_for(&self, nodes: &[&str]) {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(1_400);
        while std::time::Instant::now() < until && !nodes.iter().all(|n| self.asked.lock().unwrap().iter().any(|(a, _, _)| a == n)) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    pub(super) fn text(&self) -> String {
        self.asked.lock().unwrap().iter().map(|(n, m, p)| format!("{n} {m} {p}\n")).collect()
    }
}

fn qty(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_str).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
}

fn span(params: &Value, head: u64) -> Option<u64> {
    let f = params.as_arr()?.first()?;
    let from = qty(f.get("fromBlock"))?;
    let to = match f.get("toBlock").and_then(Value::as_str) {
        Some("latest") | None => head,
        _ => qty(f.get("toBlock"))?,
    };
    Some(to.saturating_sub(from) + 1)
}

fn block(n: u64, head: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let t = now.saturating_sub((head - n.min(head)) * 12);
    let h = |x: u64| galeed::hexform::encode(&galeed::cryptox::keccak256(&x.to_be_bytes()));
    format!(
        "{{\"number\":\"0x{n:x}\",\"hash\":\"{}\",\"parentHash\":\"{}\",\"timestamp\":\"0x{t:x}\",\"baseFeePerGas\":\"0x3b9aca00\",\"gasLimit\":\"0x1c9c380\",\"gasUsed\":\"0x0\",\"miner\":\"0x0000000000000000000000000000000000000000\",\"stateRoot\":\"0x{z}\",\"receiptsRoot\":\"0x{z}\",\"transactionsRoot\":\"0x{z}\",\"logsBloom\":\"0x{b}\",\"transactions\":[]}}",
        h(n),
        h(n.saturating_sub(1)),
        z = "00".repeat(32),
        b = "00".repeat(256)
    )
}

fn answer(name: &str, kind: Kind, heard: &Heard, method: &str, params: &Value) -> Result<String, String> {
    if kind == Kind::Limited {
        return Err("{\"code\":-32005,\"message\":\"rate limit exceeded\"}".into());
    }
    if kind == Kind::CodeRefused && method == "eth_getCode" {
        return Err("{\"code\":-32603,\"message\":\"internal server fault\"}".into());
    }
    if kind == Kind::LogsLimited && method == "eth_getLogs" {
        return Err("{\"code\":-32005,\"message\":\"rate limit exceeded\"}".into());
    }
    if kind == Kind::LogsLast && method == "eth_getLogs" {
        heard.wait_for(&["limited", "other"]);
    }
    if kind == Kind::Echo10k && heard.log_spans(name).len() > 200 {
        return Err("{\"code\":429,\"message\":\"Too Many Requests\"}".into());
    }
    if kind == Kind::Free10 && heard.log_spans(name).len() > 3 {
        return Err("{\"code\":429,\"message\":\"Your app has exceeded its compute units per second capacity.\"}".into());
    }
    let head = heard.head;
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let first = params.as_arr().and_then(|a| a.first());
    Ok(match method {
        "eth_chainId" if kind == Kind::OtherChain => "\"0x1\"".into(),
        "eth_chainId" => "\"0xaa36a7\"".into(),
        "eth_blockNumber" => format!("\"0x{head:x}\""),
        "eth_getBlockByNumber" => {
            let n = match first.and_then(Value::as_str) {
                Some(s) if s.starts_with("0x") => qty(first).unwrap_or(head),
                _ => head,
            };
            block(n, head)
        }
        "eth_getBlockByHash" => block(head, head),
        "eth_getCode" => {
            let at = first.and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            match kind {
                Kind::NoCode => "\"0x\"".into(),
                Kind::OtherCode => "\"0x6080604052\"".into(),
                _ if at == reg => format!("\"{}\"", code()),
                _ => "\"0x\"".into(),
            }
        }
        "eth_getLogs" => {
            let f = first.cloned().unwrap_or(Value::Null);
            let has_address = !matches!(f.get("address"), None | Some(Value::Null));
            let width = span(params, head).unwrap_or(0);
            match kind {
                Kind::Range50k if !has_address => return Err("{\"code\":-32701,\"message\":\"Please specify an address in your request or, to remove restrictions, order a dedicated full node here: https://www.allnodes.com/eth/host\"}".into()),
                Kind::Range50k if width > 50_000 => return Err("{\"code\":-32701,\"message\":\"exceed maximum block range: 50000\"}".into()),
                Kind::Pruned50k if width > 50_000 => return Err("{\"code\":-32701,\"message\":\"exceed maximum block range: 50000\"}".into()),
                Kind::Pruned50k if qty(f.get("fromBlock")).unwrap_or(0) < head.saturating_sub(100_000) => return Err("{\"code\":-32000,\"message\":\"pruned history unavailable\"}".into()),
                Kind::Echo10k if width > 10_000 => return Err(format!("{{\"code\":-32602,\"message\":\"range {} exceeds limit of 10000\"}}", width - 1)),
                Kind::Free10 if width > 10 => return Err("{\"code\":-32600,\"message\":\"Under the Free tier plan, you can make eth_getLogs requests with up to a 10 block range. Based on your parameters, this block range should work: [0x0, 0x9]. Upgrade to PAYG for expanded block range.\"}".into()),
                Kind::Range30k if width > 30_000 => return Err(format!("{{\"code\":-32012,\"message\":\"getLogs request exceeded max allowed range\",\"data\":{{\"code\":\"ErrGetLogsExceededMaxAllowedRange\",\"message\":\"getLogs request exceeded max allowed range\",\"details\":{{\"maxAllowedRange\":30000,\"requestRange\":{width}}}}}}}")),
                _ => "[]".into(),
            }
        }
        "eth_getTransactionCount" => "\"0x0\"".into(),
        "eth_getBalance" => "\"0x56bc75e2d63100000\"".into(),
        "eth_estimateGas" => "\"0x30d40\"".into(),
        "eth_gasPrice" | "eth_maxPriorityFeePerGas" => "\"0x3b9aca00\"".into(),
        "eth_feeHistory" => format!("{{\"oldestBlock\":\"0x{:x}\",\"baseFeePerGas\":[\"0x3b9aca00\",\"0x3b9aca00\"],\"gasUsedRatio\":[0.5],\"reward\":[[\"0x3b9aca00\"]]}}", head),
        "eth_sendRawTransaction" => {
            let raw = first.and_then(Value::as_str).unwrap_or_default().to_string();
            let bytes = galeed::hexform::decode(&raw).unwrap_or_default();
            heard.sent.lock().unwrap().push(raw);
            format!("\"{}\"", galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes)))
        }
        "eth_getTransactionReceipt" | "eth_getTransactionByHash" => {
            let h = first.and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let known = heard.sent.lock().unwrap().iter().any(|r| galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(r).unwrap_or_default())).eq_ignore_ascii_case(&h));
            if !known {
                "null".into()
            } else if method == "eth_getTransactionReceipt" {
                format!("{{\"status\":\"0x1\",\"blockNumber\":\"0x{head:x}\",\"blockHash\":\"{}\",\"transactionHash\":\"{h}\",\"transactionIndex\":\"0x0\",\"logs\":[],\"gasUsed\":\"0x30d40\",\"cumulativeGasUsed\":\"0x30d40\",\"effectiveGasPrice\":\"0x3b9aca00\",\"type\":\"0x2\"}}", galeed::hexform::encode(&galeed::cryptox::keccak256(&head.to_be_bytes())))
            } else {
                "null".into()
            }
        }
        _ => return Err("{\"code\":-32601,\"message\":\"the method does not exist\"}".into()),
    })
}

pub(super) fn node(name: &'static str, kind: Kind, heard: Arc<Heard>) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let heard = heard.clone();
            std::thread::spawn(move || {
                let mut st = st;
                let mut raw = Vec::new();
                let mut buf = [0u8; 16384];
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
                    let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                    let params = q.get("params").cloned().unwrap_or(Value::Arr(Vec::new()));
                    heard.asked.lock().unwrap().push((name.to_string(), method.clone(), json::canonical_text(&params)));
                    match answer(name, kind, &heard, &method, &params) {
                        Ok(r) => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{r}}}"),
                        Err(e) => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{e}}}"),
                    }
                };
                if kind == Kind::Stalled && String::from_utf8_lossy(&body).contains("eth_getLogs") {
                    let qs = match json::read_open(&body) {
                        Some(Value::Arr(qs)) => qs,
                        Some(q) => vec![q],
                        None => Vec::new(),
                    };
                    for q in &qs {
                        heard.asked.lock().unwrap().push((name.to_string(), q.get("method").and_then(Value::as_str).unwrap_or_default().to_string(), json::canonical_text(&q.get("params").cloned().unwrap_or(Value::Arr(Vec::new())))));
                    }
                    let half = format!("{{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":[{}", "{\"address\":\"0x00\"},".repeat(64));
                    let _ = st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{half}", half.len() * 2).as_bytes());
                    let _ = st.flush();
                    std::thread::sleep(std::time::Duration::from_secs(120));
                    return;
                }
                let out = match json::read_open(&body) {
                    Some(Value::Arr(qs)) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
                    Some(q) => one(&q),
                    None => String::new(),
                };
                let _ = st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

pub(super) fn begun(tag: &str) -> (PathBuf, String, String, String, String, String) {
    let root = scratch(tag);
    let kf = root.join("judge.key");
    let hex = "51".repeat(32);
    {
        use std::io::Write;
        galeed_os::open_owner_only(&kf).and_then(|mut f| f.write_all(hex.as_bytes())).expect("the key file, owner only");
    }
    let me = galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(&<[u8; 32]>::try_from(galeed::hexform::decode(&format!("0x{hex}")).unwrap()).unwrap()).unwrap().address());
    let st = root.join("statement.md");
    std::fs::write(&st, "A seat.\n").unwrap();
    let d = root.join("data").to_string_lossy().to_string();
    let kf = kf.to_string_lossy().to_string();
    let (c, v, raw) = run(&root, &["init", "--data", &d, "--key-file", &kf, "--statement", &st.to_string_lossy()]);
    assert_eq!(c, 0, "{raw}");
    let id = v.get("entry_id").and_then(Value::as_str).unwrap_or_default().to_string();
    assert!(!id.is_empty(), "{raw}");
    (root, kf, me, d, id, raw)
}

pub(super) fn code_hash() -> String {
    galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(code()).unwrap()))
}

#[test]
fn anchor_on_bounded_nodes_cuts_the_duplicate_check_and_sends() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, id, mut raw) = begun("anchor");
    let heard = Arc::new(Heard::default());
    let (limited, r30, r50) = (node("limited", Kind::Limited, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("r50k", Kind::Range50k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &limited, "--rpc", &r30, "--rpc", &r50]);
    raw.push_str(&out);
    raw.push_str(&format!("---- asked ----\n{}", heard.text()));
    walk("t146-anchor-bounded-nodes", &raw);
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    assert_ne!(s("token"), "chain-read", "{out}");
    let bytes = genesis_bytes(&d, &id);
    assert!(heard.sent.lock().unwrap().iter().any(|r| r.to_ascii_lowercase().contains(&bytes)), "the anchor was sent carrying the entry: {out}");
    read_by_one_within_its_bound(&heard, &[("r30k", 30_000), ("r50k", 50_000)], HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1, &out);
    asked_whole_only(&heard, "limited", HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1, &out);
    assert!(landed(c, &v), "on chain, short only of the proof these nodes serve no block receipts for: {out}");
    let _ = std::fs::remove_dir_all(&root);
}

pub(super) fn landed(c: i32, v: &Value) -> bool {
    let word = |k: &str| v.get(k).and_then(Value::as_str);
    (c == 0 && v.get("ok") == Some(&Value::Bool(true))) || (c == 3 && word("reason") == Some("E_ANCHOR_UNCAPTURED") && word("txHash").is_some_and(|t| t.len() == 66) && galeed::json::canonical_text(v).contains("block-receipts"))
}

pub(super) fn read_by_one_within_its_bound(heard: &Heard, bounded: &[(&str, u64)], whole: u64, out: &str) {
    let read: Vec<(&str, u64)> = bounded.iter().map(|(n, bound)| (*n, heard.log_spans(n).iter().filter(|w| **w <= *bound).sum::<u64>())).collect();
    assert!(read.iter().any(|(_, blocks)| *blocks >= whole), "a node read the whole range in pieces within its bound: {read:?}\n{out}");
    for (n, _) in bounded {
        assert!(heard.log_spans(n).len() as u64 <= 4 * (galeed_chain::action::ASKS_DEFAULT + 2), "{n} asked within the cap on questions: {}\n{out}", heard.log_spans(n).len());
    }
}

pub(super) fn asked_whole_only(heard: &Heard, name: &str, whole: u64, out: &str) {
    let spans = heard.log_spans(name);
    assert!(spans.iter().all(|w| *w >= whole), "{name} was never cut: {spans:?}\n{out}");
}

pub(super) fn genesis_bytes(d: &str, id: &str) -> String {
    let want = id.trim_start_matches("0x").to_ascii_lowercase();
    let mut stack = vec![PathBuf::from(d)];
    while let Some(p) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(b) = std::fs::read(&path) {
                if galeed::hexform::encode(&galeed::cryptox::sha256(&b)).trim_start_matches("0x").eq_ignore_ascii_case(&want) {
                    return galeed::hexform::encode(&b).trim_start_matches("0x").to_ascii_lowercase();
                }
            }
        }
    }
    panic!("entry {id} not found under {d}");
}

#[test]
fn anchor_with_a_node_answering_whole_cuts_nothing() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, id, mut raw) = begun("whole");
    let heard = Arc::new(Heard::default());
    let (whole, r30, r50) = (node("whole", Kind::Whole, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("r50k", Kind::Range50k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &whole, "--rpc", &r30, "--rpc", &r50]);
    raw.push_str(&out);
    let counts: Vec<String> = ["whole", "r30k", "r50k"].iter().map(|n| format!("{n}: {:?}", heard.log_spans(n))).collect();
    raw.push_str(&format!("---- log questions (spans) ----\n{}\n---- asked ----\n{}", counts.join("\n"), heard.text()));
    walk("t146-anchor-one-node-whole", &raw);
    assert!(landed(c, &v), "on chain, short only of the proof these nodes serve no block receipts for: {out}");
    for (n, bound) in [("r30k", 30_000), ("r50k", 50_000)] {
        let spans = heard.log_spans(n);
        assert!(!spans.is_empty() && spans.iter().all(|w| *w > bound), "{n} asked whole ranges only: {spans:?}\n{out}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

pub(super) fn anchor_step(v: &Value) -> (bool, String) {
    let steps = v.get("steps").and_then(Value::as_arr).cloned().unwrap_or_default();
    let anchor = steps.iter().find(|s| s.get("step").and_then(Value::as_str) == Some("anchor")).cloned().unwrap_or(Value::Null);
    (anchor.get("ok") == Some(&Value::Bool(true)), anchor.get("says").and_then(Value::as_str).unwrap_or_default().to_string())
}

#[test]
fn amanah_publish_anchors_on_bounded_nodes() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, _, mut raw) = begun("amanah");
    let heard = Arc::new(Heard::default());
    let (limited, r30, r50) = (node("limited", Kind::Limited, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("r50k", Kind::Range50k, heard.clone()));
    let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &limited, "--rpc", &r30, "--rpc", &r50]);
    raw.push_str(&out);
    assert_eq!(c, 0, "{raw}");
    let draft = app::amanah::Draft { version: 1, text_md: "本席审理经声明场所售出之货的争议。\n".into(), anchor_chain_id: 11_155_111, ..app::amanah::Draft::default() };
    let draft_path = root.join("draft.json");
    std::fs::write(&draft_path, galeed::json::canonical(&draft.value()).unwrap()).unwrap();
    let doc_out = root.join("doc.json");
    let (draft_path, doc_out) = (draft_path.to_string_lossy().to_string(), doc_out.to_string_lossy().to_string());
    let args = ["amanah-publish", "--key-file", &kf, "--data", &d, "--draft", &draft_path, "--name", "本席", "--doc-out", &doc_out, "--rpc", &limited, "--rpc", &r30, "--rpc", &r50];
    let (_, first, out1) = run(&root, &args);
    raw.push_str(&out1);
    let (c, v, out) = run(&root, &args);
    raw.push_str(&out);
    raw.push_str(&format!("---- asked ----\n{}", heard.text()));
    walk("t146-amanah-publish-bounded-nodes", &raw);
    let one = anchor_step(&first);
    assert!(one.0 || one.1 == galeed_cli::exit::R_ONE_WITNESS, "the first press went or was told one node's reading: {out1}");
    assert!(one.0 || anchor_step(&v).0, "the anchor step went within two presses (exit {c}): {out}");
    assert!(!heard.sent.lock().unwrap().is_empty(), "{out}");
    read_by_one_within_its_bound(&heard, &[("r30k", 30_000), ("r50k", 50_000)], HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1, &out);
    asked_whole_only(&heard, "limited", HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1, &out);
    let _ = std::fs::remove_dir_all(&root);
}
