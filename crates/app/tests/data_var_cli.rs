use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const HEAD: u64 = 9_000_000;
const KEY: &str = "5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d";

fn room(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gd-datavar-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a room");
    d
}

fn entries(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p.clone());
            }
            out.push(p);
        }
    }
    out
}

fn key_file(at: &Path) -> String {
    let kf = at.join("judge.key");
    {
        use std::io::Write;
        galeed_os::open_owner_only(&kf).and_then(|mut f| f.write_all(KEY.as_bytes())).expect("the key file, owner only");
    }
    kf.display().to_string()
}

fn sender() -> String {
    let k = <[u8; 32]>::try_from(galeed::hexform::decode(&format!("0x{KEY}")).expect("hex")).expect("32 bytes");
    galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(&k).expect("a key").address()).to_ascii_lowercase()
}

fn block(n: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("now").as_secs();
    let h = |x: u64| galeed::hexform::encode(&galeed::cryptox::keccak256(&x.to_be_bytes()));
    format!(
        "{{\"number\":\"0x{n:x}\",\"hash\":\"{}\",\"parentHash\":\"{}\",\"timestamp\":\"0x{now:x}\",\"baseFeePerGas\":\"0x3b9aca00\",\"gasLimit\":\"0x1c9c380\",\"gasUsed\":\"0x0\",\"miner\":\"0x0000000000000000000000000000000000000000\",\"stateRoot\":\"0x{z}\",\"receiptsRoot\":\"0x{z}\",\"transactionsRoot\":\"0x{z}\",\"logsBloom\":\"0x{b}\",\"transactions\":[]}}",
        h(n),
        h(n.saturating_sub(1)),
        z = "00".repeat(32),
        b = "00".repeat(256)
    )
}

#[derive(Default)]
struct Node {
    sent: Mutex<Vec<String>>,
}

fn answer(node: &Node, method: &str, params: &Value) -> Result<String, String> {
    let first = params.as_arr().and_then(|a| a.first());
    Ok(match method {
        "eth_chainId" => "\"0xaa36a7\"".into(),
        "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
        "eth_getBlockByNumber" | "eth_getBlockByHash" => block(HEAD),
        "eth_getCode" => {
            let at = first.and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            if at == sender() { format!("\"0xef0100{}\"", "77".repeat(20)) } else { "\"0x\"".into() }
        }
        "eth_getLogs" => "[]".into(),
        "eth_getTransactionCount" => "\"0x0\"".into(),
        "eth_getBalance" => "\"0x56bc75e2d63100000\"".into(),
        "eth_estimateGas" => "\"0x30d40\"".into(),
        "eth_gasPrice" | "eth_maxPriorityFeePerGas" => "\"0x3b9aca00\"".into(),
        "eth_feeHistory" => format!("{{\"oldestBlock\":\"0x{HEAD:x}\",\"baseFeePerGas\":[\"0x3b9aca00\",\"0x3b9aca00\"],\"gasUsedRatio\":[0.5],\"reward\":[[\"0x3b9aca00\"]]}}"),
        "eth_sendRawTransaction" => {
            let raw = first.and_then(Value::as_str).unwrap_or_default().to_string();
            let hash = galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(&raw).unwrap_or_default()));
            node.sent.lock().expect("sent").push(raw);
            format!("\"{hash}\"")
        }
        "eth_getTransactionReceipt" => {
            let h = first.and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let known = node.sent.lock().expect("sent").iter().any(|r| galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(r).unwrap_or_default())).eq_ignore_ascii_case(&h));
            if known {
                format!("{{\"status\":\"0x1\",\"blockNumber\":\"0x{HEAD:x}\",\"blockHash\":\"{}\",\"transactionHash\":\"{h}\",\"transactionIndex\":\"0x0\",\"logs\":[],\"gasUsed\":\"0x30d40\",\"cumulativeGasUsed\":\"0x30d40\",\"effectiveGasPrice\":\"0x3b9aca00\",\"type\":\"0x4\"}}", galeed::hexform::encode(&galeed::cryptox::keccak256(&HEAD.to_be_bytes())))
            } else {
                "null".into()
            }
        }
        "eth_getTransactionByHash" => "null".into(),
        _ => return Err("{\"code\":-32601,\"message\":\"the method does not exist\"}".into()),
    })
}

fn node() -> (String, Arc<Node>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let n = Arc::new(Node::default());
    let held = n.clone();
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let n = held.clone();
            std::thread::spawn(move || {
                let mut st = st;
                let mut raw = Vec::new();
                let mut buf = [0u8; 16384];
                let body = loop {
                    match st.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(k) => raw.extend_from_slice(&buf[..k]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_string();
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|x| x.trim().parse().ok())).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break raw[i + 4..i + 4 + len].to_vec();
                    }
                };
                let one = |q: &Value| {
                    let id = q.get("id").map(json::canonical_text).unwrap_or_else(|| "1".into());
                    let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                    let params = q.get("params").cloned().unwrap_or(Value::Arr(Vec::new()));
                    match answer(&n, &method, &params) {
                        Ok(r) => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{r}}}"),
                        Err(e) => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{e}}}"),
                    }
                };
                let out = match json::read_open(&body) {
                    Some(Value::Arr(qs)) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
                    Some(q) => one(&q),
                    None => String::new(),
                };
                let _ = st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    (url, n)
}

struct Ran {
    code: i32,
    out: Value,
    err: String,
}

fn clear(cwd: &Path, kf: &str, url: &str, env: impl FnOnce(&mut Command)) -> Ran {
    let mut c = Command::new(BIN);
    c.args(["clear-delegation", "--key-file", kf, "--chain", "11155111", "--rpc", url]).current_dir(cwd).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2");
    env(&mut c);
    let o = c.output().expect("the command line runs");
    Ran { code: o.status.code().unwrap_or(-1), out: json::read_open(&o.stdout).unwrap_or(Value::Null), err: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn held_record(folder: &Path) -> PathBuf {
    let (machine, _) = galeed_os::machine::of(folder).expect("the machine folder");
    galeed_store::places::machine_room(&machine).join(galeed_store::places::fixed::HELD_SENDS)
}

#[test]
fn a_data_folder_named_holds_the_record_of_what_is_sent_and_the_home_is_left_alone() {
    let (h, keys) = (room("named-home"), room("named-keys"));
    let d = room("named").join("not-there-yet");
    let (url, n) = node();
    let kf = key_file(&keys);
    let r = clear(&keys, &kf, &url, |c| {
        c.env(galeed_os::HOME_VAR, &h).env(galeed_os::DATA_VAR, &d);
    });
    assert_eq!((r.code, r.out.get("cleared")), (0, Some(&Value::Bool(true))), "{:?} {}", r.out, r.err);
    assert_eq!(n.sent.lock().expect("sent").len(), 1, "sent");
    assert!(held_record(&d).is_file(), "the record of sends is kept in the named folder, made where it was not: {:?}", entries(&d));
    assert_eq!(entries(&h), Vec::<PathBuf>::new(), "the system's place for this home: not a byte");
    for p in [h, keys, d.parent().expect("a parent").to_path_buf()] {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[test]
fn a_data_folder_not_named_in_full_is_refused_by_name_and_nothing_is_written() {
    let (h, keys) = (room("rel-home"), room("rel-keys"));
    let cwd = room("rel-cwd").join("here");
    std::fs::create_dir_all(&cwd).expect("the current folder");
    let (url, n) = node();
    let kf = key_file(&keys);
    for rel in ["data", "./data", "../data", "~/data"] {
        let r = clear(&cwd, &kf, &url, |c| {
            c.env(galeed_os::HOME_VAR, &h).env(galeed_os::DATA_VAR, rel);
        });
        assert_eq!(r.code, 2, "{rel}: misuse: {}", r.err);
        assert_eq!(r.err.lines().next().unwrap_or_default(), format!("E_ARGS {}", galeed_os::DATA_VAR), "{rel}: the variable named");
        assert!(r.out == Value::Null, "{rel}: nothing on stdout");
        assert_eq!(entries(cwd.parent().expect("a parent")), vec![cwd.clone()], "{rel}: not joined to the current folder or its parent");
        assert_eq!(entries(&h), Vec::<PathBuf>::new(), "{rel}: not the system's place either");
    }
    assert_eq!(n.sent.lock().expect("sent").len(), 0, "nothing signed or sent");
    for p in [h, keys, cwd.parent().expect("a parent").to_path_buf()] {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[test]
fn a_data_folder_named_as_a_file_is_refused_where_it_is_read() {
    let (h, keys) = (room("file-home"), room("file-keys"));
    let f = room("file").join("a-file");
    std::fs::write(&f, b"not a folder").expect("a file");
    let (url, n) = node();
    let kf = key_file(&keys);
    let r = clear(&keys, &kf, &url, |c| {
        c.env(galeed_os::HOME_VAR, &h).env(galeed_os::DATA_VAR, &f);
    });
    assert_eq!((r.code, r.out.get("reason").and_then(Value::as_str), r.out.get("detail").and_then(Value::as_str)), (2, Some("E_UNREADABLE"), Some(f.display().to_string().as_str())), "{:?} {}", r.out, r.err);
    assert_eq!(n.sent.lock().expect("sent").len(), 0, "nothing signed or sent");
    assert_eq!(std::fs::read(&f).expect("the file"), b"not a folder", "the file left as it was");
    assert_eq!(entries(&h), Vec::<PathBuf>::new(), "not the system's place instead");
    for p in [h, keys, f.parent().expect("a parent").to_path_buf()] {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[test]
#[cfg(unix)]
fn a_data_folder_without_write_permission_is_refused_where_it_is_written() {
    use std::os::unix::fs::PermissionsExt;
    let (h, keys) = (room("ro-home"), room("ro-keys"));
    let d = room("ro");
    let (url, n) = node();
    let kf = key_file(&keys);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).expect("read-only");
    let r = clear(&keys, &kf, &url, |c| {
        c.env(galeed_os::HOME_VAR, &h).env(galeed_os::DATA_VAR, &d);
    });
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).expect("back");
    assert_eq!((r.code, r.out.get("reason").and_then(Value::as_str), r.out.get("detail").and_then(Value::as_str)), (2, Some("E_UNREADABLE"), Some(d.display().to_string().as_str())), "{:?} {}", r.out, r.err);
    assert_eq!(n.sent.lock().expect("sent").len(), 0, "nothing signed or sent");
    assert_eq!(entries(&d), Vec::<PathBuf>::new(), "nothing written there");
    assert_eq!(entries(&h), Vec::<PathBuf>::new(), "not the system's place instead");
    for p in [h, keys, d] {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[test]
fn no_home_with_a_data_folder_named_sends_and_keeps_its_record_there() {
    let keys = room("nohome-keys");
    let d = room("nohome");
    let (url, n) = node();
    let kf = key_file(&keys);
    let r = clear(&keys, &kf, &url, |c| {
        c.env_remove(galeed_os::HOME_VAR).env(galeed_os::DATA_VAR, &d);
    });
    assert_eq!((r.code, r.out.get("cleared")), (0, Some(&Value::Bool(true))), "{:?} {}", r.out, r.err);
    assert_eq!(n.sent.lock().expect("sent").len(), 1, "sent: the home is not asked");
    assert!(held_record(&d).is_file(), "kept in the named folder: {:?}", entries(&d));
    for p in [keys, d] {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[test]
fn unset_or_empty_the_data_folder_is_the_homes_as_before() {
    let (h, keys) = (room("unset-home"), room("unset-keys"));
    let (url, n) = node();
    let kf = key_file(&keys);
    for (i, empty) in [false, true].into_iter().enumerate() {
        let r = clear(&keys, &kf, &url, |c| {
            c.env(galeed_os::HOME_VAR, &h);
            if empty {
                c.env(galeed_os::DATA_VAR, "");
            } else {
                c.env_remove(galeed_os::DATA_VAR);
            }
        });
        assert_eq!((r.code, r.out.get("cleared")), (0, Some(&Value::Bool(true))), "empty {empty}: {:?} {}", r.out, r.err);
        assert_eq!(n.sent.lock().expect("sent").len(), i + 1);
        assert!(held_record(&galeed_os::machine::pointer_dir(&h)).is_file(), "empty {empty}: the system's place for this home: {:?}", entries(&h));
    }
    for p in [h, keys] {
        let _ = std::fs::remove_dir_all(p);
    }
}
