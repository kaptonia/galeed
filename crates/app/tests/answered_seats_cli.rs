use galeed::json::{self, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const CHAIN: u64 = galeed_cli::names::SEPOLIA;
const HEAD: u64 = 12_600_000;
const FROM: u64 = 12_599_000;
const FORGED: &str = "0x00000000000000000000000000000000000000f1";
const REAL: &str = "0x00000000000000000000000000000000000000a1";
const SILENT: &str = "0x00000000000000000000000000000000000000c1";
const OTHER: &str = "0x00000000000000000000000000000000000000d1";
const GARBLED: &str = "0x00000000000000000000000000000000000000e1";
const TOKEN: &str = "0x00000000000000000000000000000000000000cc";
const STANDARD: &str = "0x363d3d373d3d3d363d73aabe2b547b555d08c26ad09cec4d9436bd5c2f805af43d82803e903d91602b57fd5bf3";

fn hash_of(code: &str) -> String {
    galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(code).unwrap()))
}

fn word(n: u64) -> String {
    format!("{n:064x}")
}

fn word_a(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

struct Chain {
    judge: String,
    emitters: Vec<&'static str>,
    asked: Mutex<Vec<(String, String)>>,
    sent: Mutex<usize>,
}

fn case_of(at: &str) -> String {
    format!("0x{}", at.trim_start_matches("0x").chars().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect::<String>().repeat(32))
}

fn seat_answer(judge: &str) -> String {
    let mut w = vec![word(32), word_a(judge), "11".repeat(32), "22".repeat(32), "33".repeat(32)];
    w.extend([1_797_000_000u64, 1_999_999_999, 0, 0, 3, 0, 2].map(word));
    w.push(word_a(TOKEN));
    w.extend([5_000u64, 0, 0, 16 * 32, 2].map(word));
    w.extend([word_a("0x00000000000000000000000000000000000000b1"), word_a("0x00000000000000000000000000000000000000b2")]);
    format!("0x{}", w.concat())
}

fn seated_log(c: &Chain, at: &str, i: usize) -> String {
    let t0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::SEATED));
    let data = if at == GARBLED { "0x00".to_string() } else { format!("0x{}", word(0)) };
    format!(r#"{{"address":"{at}","blockHash":"0x{}","blockNumber":"0x{:x}","data":"{data}","logIndex":"0x{i:x}","removed":false,"topics":["{t0}","0x{}","{}"],"transactionHash":"0x{}","transactionIndex":"0x0"}}"#, "bb".repeat(32), FROM + 10 + i as u64, word_a(&c.judge), case_of(at), format!("{:02x}", 0x90 + i).repeat(32))
}

fn answer(c: &Chain, method: &str, params: &Value) -> Result<String, String> {
    let first = params.as_arr().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    let block = |n: u64| format!(r#"{{"number":"0x{n:x}","hash":"0x{n:064x}","parentHash":"0x{:064x}","timestamp":"0x6b1d0000","baseFeePerGas":"0x3b9aca00","gasLimit":"0x1c9c380","gasUsed":"0x0","transactions":[]}}"#, n - 1);
    Ok(match method {
        "eth_chainId" => format!("\"0x{CHAIN:x}\""),
        "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
        "eth_getBlockByNumber" | "eth_getBlockByHash" => block(first.as_str().and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(HEAD)),
        "eth_getCode" => match first.as_str().unwrap_or_default().to_ascii_lowercase().as_str() {
            FORGED | REAL | SILENT => format!("\"{STANDARD}\""),
            OTHER | GARBLED => "\"0x6001\"".into(),
            _ => "\"0x\"".into(),
        },
        "eth_getLogs" => {
            let seated = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::SEATED));
            let asked = json::canonical_text(&first);
            if asked.contains(&seated) && asked.contains(&word_a(&c.judge)) { format!("[{}]", c.emitters.iter().enumerate().map(|(i, at)| seated_log(c, at, i)).collect::<Vec<_>>().join(",")) } else { "[]".into() }
        }
        "eth_call" => {
            let to = first.get("to").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let data = first.get("data").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let seat_of = galeed::hexform::encode(&galeed_venue::abi::call_words(galeed_venue::abi::SEAT_OF, &[]));
            match (to.as_str(), data.starts_with(&seat_of)) {
                (REAL, true) => format!("\"{}\"", seat_answer(&c.judge)),
                (SILENT, true) => return Err(r#"{"code":-32603,"message":"internal server fault"}"#.into()),
                _ => return Err(r#"{"code":3,"message":"execution reverted","data":"0x29e8fbc5"}"#.into()),
            }
        }
        "eth_getTransactionCount" => "\"0x0\"".into(),
        "eth_getBalance" => "\"0x56bc75e2d63100000\"".into(),
        "eth_estimateGas" => "\"0x30d40\"".into(),
        "eth_gasPrice" | "eth_maxPriorityFeePerGas" => "\"0x3b9aca00\"".into(),
        "eth_sendRawTransaction" => {
            *c.sent.lock().unwrap() += 1;
            format!("\"0x{}\"", "77".repeat(32))
        }
        "eth_getTransactionReceipt" | "eth_getTransactionByHash" => "null".into(),
        _ => return Err(r#"{"code":-32601,"message":"the method does not exist"}"#.into()),
    })
}

fn node(c: Arc<Chain>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/", l.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for mut st in l.incoming().flatten() {
            let c = c.clone();
            std::thread::spawn(move || {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 65536]);
                let body = loop {
                    match st.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
                    let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break raw[i + 4..i + 4 + len].to_vec();
                    }
                };
                let one = |q: &Value| {
                    let id = q.get("id").map(json::canonical_text).unwrap_or_else(|| "1".into());
                    let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                    let params = q.get("params").cloned().unwrap_or(Value::Arr(Vec::new()));
                    c.asked.lock().unwrap().push((method.clone(), json::canonical_text(&params).to_ascii_lowercase()));
                    match answer(&c, &method, &params) {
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
    url
}

struct Bench {
    root: PathBuf,
    data: String,
    key: String,
    entry: String,
    chain: Arc<Chain>,
    nodes: [String; 2],
}

impl Bench {
    fn new(tag: &str, emitters: &[&'static str]) -> Bench {
        let root = std::env::temp_dir().join(format!("galeed-t200-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let secret = [0x53u8; 32];
        let key = root.join("judge.key");
        galeed_os::open_owner_only(&key).and_then(|mut f| f.write_all("53".repeat(32).as_bytes())).expect("the key file");
        std::fs::write(root.join("statement.md"), "A seat.\n").unwrap();
        let judge = galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(&secret).unwrap().address());
        let chain = Arc::new(Chain { judge: judge.clone(), emitters: emitters.to_vec(), asked: Mutex::default(), sent: Mutex::default() });
        let nodes = [node(chain.clone()), node(chain.clone())];
        let mut b = Bench { data: root.join("data").display().to_string(), key: key.display().to_string(), entry: String::new(), root, chain, nodes };
        let (c, v, raw) = b.run(&["init", "--statement", "statement.md", "--key-file", &b.key.clone()]);
        assert_eq!(c, 0, "{raw}");
        assert!(v.get("entry_id").is_some(), "{raw}");
        let (c, _, raw) = b.asks(&["endpoints-set", "--root", &judge]);
        assert_eq!(c, 0, "{raw}");
        let dir = galeed_store::places::ledger_dir(Path::new(&b.data), &judge).expect("its ledger");
        let p = app::amanah::kinds::presets().first().expect("the shipped preset");
        let mut q = app::amanah::Quote::blank(&app::amanah::quote_key(CHAIN, &hash_of(STANDARD), Some(TOKEN)), &p.quote_type);
        q.cells[0] = TOKEN.to_string();
        let item = app::amanah::Item { chain_id: CHAIN, code_hash: hash_of(STANDARD), from_block: FROM, standard: true, ..Default::default() };
        let body = app::amanah::Draft { version: 1, text_md: "terms".into(), items: vec![item], quotes: vec![q], ..Default::default() }.body();
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: galeed::cryptox::Privkey::from_bytes(&secret).unwrap(), root: judge, dir: dir.clone(), entry_type: galeed::body::AMANAH, body });
        let id = minted.get("entry_id").and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(!id.is_empty(), "{minted:?}");
        b.entry = dir.join(galeed_store::places::entry_file(&id).unwrap()).display().to_string();
        b
    }

    fn run(&self, args: &[&str]) -> (i32, Value, String) {
        let kept: &[&str] = if args.first() == Some(&"venue-discover") { &[] } else { &["--data", &self.data] };
        let out = Command::new(BIN).args(args).args(kept).current_dir(&self.root).env(galeed_os::HOME_VAR, &self.root).env(galeed_net::LOOPBACK_ONLY_VAR, "1").env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2").output().expect("runs");
        let raw = format!("$ galeed {}\nexit {:?}\n{}{}", args.join(" "), out.status.code(), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap_or(-1), json::read_open(&out.stdout).unwrap_or(Value::Null), raw)
    }

    fn asks(&self, args: &[&str]) -> (i32, Value, String) {
        let chain = CHAIN.to_string();
        let mut all = args.to_vec();
        all.extend(["--chain", &chain, "--rpc", &self.nodes[0], "--rpc", &self.nodes[1]]);
        self.run(&all)
    }

    fn asked_of(&self, at: &str, what: &str) -> usize {
        let selector = galeed::hexform::encode(&galeed_venue::abi::call_words(what, &[]));
        self.chain.asked.lock().unwrap().iter().filter(|(m, p)| m == "eth_call" && p.contains(at) && p.contains(&selector)).count()
    }

    fn sent(&self) -> usize {
        *self.chain.sent.lock().unwrap()
    }

    fn done(self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn contracts(rows: Option<&Value>) -> Vec<String> {
    rows.and_then(Value::as_arr).into_iter().flatten().filter_map(|r| r.get("contract").and_then(Value::as_str).map(str::to_string)).collect()
}

#[test]
fn a_forged_seat_no_longer_stops_the_command_that_accepts_by_itself() {
    for (tag, first) in [("auto-forged", FORGED), ("auto-garbled", GARBLED), ("auto-other", OTHER)] {
        let b = Bench::new(tag, &[first, REAL]);
        let (c, v, raw) = b.asks(&["venue-accept-auto", "--key-file", &b.key, "--amanah", &b.entry]);
        assert_eq!((c, contracts(v.get("decisions"))), (0, vec![REAL.to_string()]), "{tag} · victim: a judge whose automatic acceptance anyone stops for the price of one log: {raw}");
        assert_eq!(b.sent(), 0, "{raw}");
        b.done();
    }
}

#[test]
fn a_seat_not_read_is_named_as_owed_and_the_others_are_still_decided() {
    let b = Bench::new("auto-unread", &[SILENT, REAL]);
    let (c, v, raw) = b.asks(&["venue-accept-auto", "--key-file", &b.key, "--amanah", &b.entry]);
    let rows: Vec<(String, String)> = v.get("decisions").and_then(Value::as_arr).into_iter().flatten().map(|r| (r.get("contract").and_then(Value::as_str).unwrap_or_default().to_string(), r.get("decision").and_then(Value::as_str).unwrap_or_default().to_string())).collect();
    assert_eq!(rows.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(), [SILENT, REAL], "{raw}");
    assert_eq!(rows[0].1, "seat-unread", "victim: a judge told every offer was seen to while one could not be read: {raw}");
    assert_eq!((c, v.get("ok"), v.get("reason").and_then(Value::as_str)), (4, Some(&Value::Bool(false)), Some("E_VENUE_READ")), "{raw}");
    assert!(v.get("detail").map(json::canonical_text).is_some_and(|d| d.contains(&case_of(SILENT))) || raw.contains(&case_of(SILENT)), "{raw}");
    b.done();
}

#[test]
fn what_is_discovered_is_only_the_seats_that_answer() {
    let b = Bench::new("discover", &[FORGED, REAL, OTHER, GARBLED]);
    let ask = |b: &Bench| b.asks(&["venue-discover", "--judge", &b.chain.judge, "--from-block", &FROM.to_string(), "--code-hash", &hash_of(STANDARD)]);
    let found = |v: &Value| v.get("rows").and_then(Value::as_arr).and_then(|r| r.first()).and_then(|r| r.get("discovered")).cloned().unwrap_or(Value::Null);
    let (c, v, raw) = ask(&b);
    assert_eq!((c, contracts(found(&v).get("rows"))), (0, vec![REAL.to_string()]), "victim: one whose script takes on cases no contract holds: {raw}");
    b.done();
    let b = Bench::new("discover-unread", &[SILENT, REAL]);
    let (c, v, raw) = ask(&b);
    assert_eq!((contracts(found(&v).get("rows")), contracts(found(&v).get("unread"))), (vec![REAL.to_string()], vec![SILENT.to_string()]), "{raw}");
    assert_eq!((c, v.get("reason").and_then(Value::as_str)), (4, Some("E_VENUE_READ")), "a seat not read is said, not left out: {raw}");
    b.done();
}

#[test]
fn withdrawing_from_all_never_turns_to_an_account_that_holds_no_seat() {
    let b = Bench::new("withdraw-all", &[FORGED, REAL, OTHER, GARBLED]);
    let (_, v, raw) = b.asks(&["venue-withdraw", "--all", "on", "--key-file", &b.key, "--token", TOKEN, "--code-hash", &hash_of(STANDARD), "--from-block", &FROM.to_string()]);
    assert_eq!(contracts(v.get("rows")), [REAL], "victim: a judge who pays for a withdrawal from an account of someone's own writing: {raw}");
    assert_eq!((b.asked_of(FORGED, galeed_venue::abi::ACCOUNT_OF), b.sent()), (0, 0), "its figures are not even asked: {raw}");
    b.done();
}
