use galeed::json::{self, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[path = "common/sealed_machine.rs"]
mod sealed_machine;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const ROOT: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
const KEY_HEX: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";

struct Ran {
    code: i32,
    out: Vec<u8>,
    err: String,
}

impl Ran {
    fn first(&self) -> &str {
        self.err.lines().next().unwrap_or("")
    }
    fn second(&self) -> &str {
        self.err.lines().nth(1).unwrap_or("")
    }
    fn json(&self) -> Value {
        json::read_open(&self.out).unwrap_or_else(|| panic!("stdout 不是 JSON:{}", String::from_utf8_lossy(&self.out)))
    }
}

fn scratch(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("galeed-skel-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("in")).unwrap();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    for name in ["statement.md", "basis.json"] {
        std::fs::copy(from.join(name), d.join("in").join(name)).unwrap();
    }
    lay(&d.join("in/judge.key"), &std::fs::read(from.join("judge.key")).unwrap(), Reach::Owner);
    lay(&d.join("in/passcode.txt"), &std::fs::read(from.join("passcode.txt")).unwrap(), Reach::Owner);
    d
}

#[derive(Clone, Copy)]
enum Reach {
    Owner,
    OwnerReadOnly,
    #[cfg(unix)]
    Everyone,
}

fn lay(p: &Path, bytes: &[u8], reach: Reach) {
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    galeed_os::owner_only(&mut o).open(p).unwrap().write_all(bytes).unwrap();
    match reach {
        Reach::Owner => {}
        #[cfg(unix)]
        #[cfg(unix)]
        Reach::Everyone => galeed_os::open_to_others(p, false).unwrap(),
        Reach::OwnerReadOnly => {
            let mut perms = std::fs::metadata(p).unwrap().permissions();
            perms.set_readonly(true);
            std::fs::set_permissions(p, perms).unwrap();
        }
    }
}

fn run_in(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let mut c = Command::new(BIN);
    c.args(args).current_dir(dir).env(galeed_os::HOME_VAR, dir);
    sealed_machine::with_pass(&mut c, dir, args);
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        c.env_remove(k);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("galeed 起得来");
    Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: String::from_utf8_lossy(&o.stderr).to_string() }
}

fn run(args: &[&str]) -> Ran {
    run_in(&scratch("run"), args, &[])
}

fn quiet_node() -> (String, Arc<AtomicUsize>) {
    node_with(Value::Arr(vec![]))
}

fn node_with(logs: Value) -> (String, Arc<AtomicUsize>) {
    node_answering(move |method, _| match method {
        "eth_chainId" => Value::Str("0x7a69".into()),
        "eth_blockNumber" => Value::Str("0x4".into()),
        "eth_getLogs" => logs.clone(),
        _ => Value::Null,
    })
}

fn node_replaying(rows: Vec<Value>) -> (String, Arc<AtomicUsize>) {
    node_answering(move |method, params| {
        let of_method: Vec<&Value> = rows.iter().filter(|r| r.get("method").and_then(Value::as_str) == Some(method)).collect();
        let exact = of_method.iter().find(|r| r.get("params").map(json::canonical_text) == params.map(json::canonical_text));
        match (exact, of_method.as_slice()) {
            (Some(r), _) | (None, [r]) => r.get("result").cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    })
}

fn node_answering(result_of: impl Fn(&str, Option<&Value>) -> Value + Send + Sync + 'static) -> (String, Arc<AtomicUsize>) {
    let result_of = Arc::new(result_of);
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let n = Arc::new(AtomicUsize::new(0));
    let c = n.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            c.fetch_add(1, Ordering::SeqCst);
            let result_of = result_of.clone();
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let Ok(k) = s.read(&mut chunk) else { return };
                    if k == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..k]);
                    let text = String::from_utf8_lossy(&buf).to_string();
                    let Some(head_end) = text.find("\r\n\r\n") else { continue };
                    let len = text[..head_end].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if buf.len() < head_end + 4 + len {
                        continue;
                    }
                    let body = json::read_open(&buf[head_end + 4..head_end + 4 + len]);
                    let answer = |q: &Value| -> Value {
                        let id = q.get("id").cloned().unwrap_or(Value::Null);
                        let result = result_of(q.get("method").and_then(Value::as_str).unwrap_or(""), q.get("params"));
                        Value::Obj(vec![("id".into(), id), ("jsonrpc".into(), Value::Str("2.0".into())), ("result".into(), result)])
                    };
                    let out = match body {
                        Some(Value::Arr(qs)) => Value::Arr(qs.iter().map(answer).collect()),
                        Some(q) => answer(&q),
                        None => Value::Null,
                    };
                    let bytes = json::canonical_text(&out);
                    let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{bytes}", bytes.len());
                    return;
                }
            });
        }
    });
    (url, n)
}

fn counting_node() -> (String, Arc<AtomicUsize>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let n = Arc::new(AtomicUsize::new(0));
    let c = n.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            c.fetch_add(1, Ordering::SeqCst);
            drop(s);
        }
    });
    (url, n)
}

fn init(dir: &Path) {
    let r = run_in(dir, &["init", "--data", "~/data", "--key-file", "in/judge.key", "--statement", "in/statement.md"], &[]);
    assert_eq!(r.code, 0, "建账:{} {}", String::from_utf8_lossy(&r.out), r.err);
}





#[test]
fn a_partial_reading_exits_three_and_is_never_folded_into_a_yes_or_a_no() {
    let d = scratch("partial");
    init(&d);
    use galeed_anchor::tx::{self, Call, Plan};
    let hex = |b: &[u8]| galeed::hexform::encode(b);
    let unhex = |s: &str| galeed::hexform::decode_digits(s[2..].as_bytes()).unwrap();
    let key = galeed::cryptox::Privkey::from_bytes(&unhex(KEY_HEX).try_into().unwrap()).unwrap();
    let registry: [u8; 20] = unhex("0x5fbdb2315678afecb367f032d93f642f64180aa3").try_into().unwrap();
    let stray_entry = b"stray".to_vec();
    let stray = galeed::cryptox::sha256(&stray_entry);
    let plan = Plan { chain_id: 31337, nonce: 0, gas_limit: 0xbeef, max_fee: 0x6fcfc8c5, max_priority: 1 };
    let call = Call::Anchor { registry, entries: vec![stray_entry] };
    let signed = tx::sign_and_encode(&key, &plan, &call).expect("signed");
    let (to, data) = call.to_and_data(&signed.sender);
    assert_eq!(signed.raw[0], 2, "the family's EIP-1559 envelope");
    let fields = match galeed::rlp::decode(&signed.raw[1..]) {
        Some(galeed::rlp::Rlp::List(f)) => f,
        _ => panic!("签出的交易解不开"),
    };
    let field = |i: usize| match &fields[i] {
        galeed::rlp::Rlp::Bytes(b) if b.is_empty() => "0x0".to_string(),
        galeed::rlp::Rlp::Bytes(b) => format!("0x{}", hex(b)[2..].trim_start_matches('0')),
        _ => panic!("交易字段不是字节"),
    };
    let tx_hash = hex(&signed.tx_hash);
    let sender = hex(&signed.sender);
    assert_eq!(sender, ROOT);
    let block = "0x6";
    let log = format!(
        r#"{{"address":"{reg}","blockHash":"0x{bh}","blockNumber":"{block}","data":"0x","logIndex":"0x0","removed":false,"topics":["{t0}","0x{pad}{s}","{h}"],"transactionHash":"{tx_hash}","transactionIndex":"0x0"}}"#,
        reg = hex(&registry), bh = "a9".repeat(32), t0 = hex(&galeed::cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes())), pad = "00".repeat(12), s = &sender[2..], h = hex(&stray),
    );
    let txv = format!(
        r#"{{"accessList":[],"blockHash":"0x{bh}","blockNumber":"{block}","chainId":"0x7a69","from":"{sender}","gas":"{gas}","hash":"{tx_hash}","input":"{input}","maxFeePerGas":"{fee}","maxPriorityFeePerGas":"{prio}","nonce":"{nonce}","r":"{r}","s":"{s}","to":"{to}","transactionIndex":"0x0","type":"0x2","v":"{v}","value":"0x0","yParity":"{v}"}}"#,
        bh = "a9".repeat(32), nonce = field(1), prio = field(2), fee = field(3), gas = field(4), input = hex(&data), to = hex(&to), v = field(9), r = field(10), s = field(11),
    );
    let receipt = format!(
        r#"{{"blockHash":"0x{bh}","blockNumber":"{block}","contractAddress":null,"cumulativeGasUsed":"0x5ac1","from":"{sender}","gasUsed":"0x5ac1","logs":[{log}],"status":"0x1","to":"{to}","transactionHash":"{tx_hash}","transactionIndex":"0x0","type":"0x2"}}"#,
        bh = "a9".repeat(32), to = hex(&to),
    );
    let fixture: Value = json::read_open(include_bytes!("../../galeed-scan/testdata/registry-anchor.json")).unwrap();
    let recorded = match fixture.get("rpc").and_then(|r| r.get("31337")) {
        Some(Value::Arr(a)) => a.clone(),
        _ => panic!("录档无 31337"),
    };
    let row = |method: &str, result: &str| json::read_open(format!(r#"{{"method":"{method}","result":{result}}}"#).as_bytes()).unwrap();
    let mut answers: Vec<Value> = recorded.into_iter().filter(|r| matches!(r.get("method").and_then(Value::as_str), Some("eth_chainId" | "eth_getBlockByNumber"))).collect();
    answers.push(row("eth_getLogs", &format!("[{log}]")));
    answers.push(row("eth_getTransactionByHash", &txv));
    answers.push(row("eth_getTransactionReceipt", &receipt));
    answers.push(row("eth_getCode", r#""0x""#));
    answers.push(row("eth_blockNumber", r#""0x8""#));
    let basis = format!(r#"{{"chains":[{{"chainId":31337,"fromBlock":0,"registries":["{}"],"senders":["{sender}"],"toBlock":6}}]}}"#, hex(&registry));
    std::fs::write(d.join("basis-stray.json"), basis).unwrap();
    let (a, _) = node_replaying(answers.clone());
    let (b, _) = node_replaying(answers);
    let r = run_in(&d, &["audit", "--data", "~/data", "--root", ROOT, "--basis", "basis-stray.json", "--rpc", &a, "--rpc", &b], &[]);
    assert_ne!(r.code, 2, "{}", r.err);
    let v = r.json();
    assert_eq!(v.get("reason").and_then(Value::as_str), Some("E_GAPS"), "{v:?} {}", r.err);
    assert_eq!(r.code, 3, "部分即 3:{v:?}");
    assert_eq!(v.get("ok"), Some(&Value::Bool(false)));
}

#[test]
fn a_world_that_cannot_answer_exits_four_not_one() {
    let d = scratch("unanswered");
    init(&d);
    let (dead, _) = counting_node();
    let r = run_in(&d, &["audit", "--data", "~/data", "--root", ROOT, "--basis", "in/basis.json", "--rpc", &dead], &[]);
    let v = r.json();
    assert_eq!((r.code, v.get("reason").and_then(Value::as_str)), (4, Some("E_SCAN")), "{v:?}");
}

#[test]
fn an_audit_that_finds_everything_answers_and_exits_zero() {
    let d = scratch("complete");
    init(&d);
    std::fs::write(d.join("empty.json"), r#"{"chains":[]}"#).unwrap();
    let (a, _) = quiet_node();
    let r = run_in(&d, &["audit", "--data", "~/data", "--root", ROOT, "--basis", "empty.json", "--rpc", &a], &[]);
    assert_eq!(r.code, 0, "{} {}", String::from_utf8_lossy(&r.out), r.err);
}

#[test]
fn every_refusal_code_names_its_exit_and_the_misuse_codes_answer_nothing() {
    use galeed::audit;
    use galeed_cli::codes::reason_of;
    let exit = |l: &str| reason_of(&format!("E_{l}")).map(|r| r.exit());
    assert_eq!(exit(audit::LABEL_COMPLETE), None);
    assert_eq!(exit(audit::LABEL_GAPS), Some(galeed_cli::codes::Exit::Partial));
    assert_eq!(exit(audit::LABEL_UNPROVEN), Some(galeed_cli::codes::Exit::Partial));
    assert_eq!(exit(audit::LABEL_BROKEN_CHAIN), Some(galeed_cli::codes::Exit::Denied));
    use galeed_cli::codes::{Exit, Reason};
    for r in Reason::ALL {
        assert!(r.as_str().starts_with("E_"), "{r:?}");
        let misuse_only = matches!(r, Reason::Args | Reason::Unreadable | Reason::Key | Reason::OtherChain);
        assert_eq!(r.exit() == Exit::Misuse, misuse_only, "{r:?}");
    }
}

fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../galeed-cli/src");
    let mut out = Vec::new();
    let mut stack = vec![src.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push((p.strip_prefix(&src).unwrap().to_string_lossy().to_string(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out
}

fn code_only(s: &str) -> String {
    let s = s.split("#[cfg(test)]").next().unwrap_or(s);
    s.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}


#[test]
fn the_retired_refusal_key_is_spelled_nowhere_in_the_command_line() {
    for (name, text) in sources() {
        let code = code_only(&text);
        assert!(!code.contains("answer::REFUSED") && !code.contains("\"refused\""), "{name}:旧形 refused 不再出现");
    }
}


#[test]
fn a_refusal_reason_comes_only_from_the_closed_table() {
    for (name, text) in sources() {
        if name == "codes.rs" || name == "codes_own.rs" {
            continue;
        }
        let code = code_only(&text);
        for (i, _) in code.match_indices("K_REASON,") {
            let tail = &code[i..(i + 120).min(code.len())];
            assert!(tail.contains("as_str()") || tail.contains("cmd::s(code)"), "{name}:reason 只由闭表的码写:{tail}");
        }
    }
}

#[test]
fn a_misuse_names_its_subject_on_the_first_line_and_its_meaning_on_the_second() {
    let r = run(&["init", "--data"]);
    assert_eq!((r.first(), r.second()), ("E_ARGS --data", "this flag needs a value"));
    let r = run(&["init", "--key-file", "k.key", "--data", "a", "--data", "b", "--statement", "s.md"]);
    assert_eq!((r.first(), r.second()), ("E_ARGS --data", "given more than once"));
    let r = run(&["papers-note-check"]);
    assert_eq!((r.first(), r.second()), ("E_ARGS --note", "this flag is missing"));
    let r = run(&[]);
    assert_eq!(r.first(), format!("E_ARGS {}", galeed_cli::names::BINARY));
}




#[test]
fn a_switch_takes_on_or_off_and_its_old_bare_form_is_a_misuse() {
    let r = run(&["papers-resolve-bench", "--no-pointer"]);
    assert_eq!((r.code, r.first(), r.second()), (2, "E_ARGS --no-pointer", "this flag needs a value"));
    let r = run(&["papers-resolve-bench", "--logs", "l.json", "--no-pointer", "yes"]);
    assert_eq!((r.code, r.first(), r.second()), (2, "E_ARGS --no-pointer", "takes on or off"));
}


fn key_file(dir: &Path, name: &str, bytes: &[u8], reach: Reach) -> String {
    lay(&dir.join(name), bytes, reach);
    name.to_string()
}

#[test]
fn a_key_file_only_its_owner_can_read_gives_the_key() {
    for reach in [Reach::Owner, Reach::OwnerReadOnly] {
        let d = scratch("key-ok");
        let k = key_file(&d, "k.key", format!("{KEY_HEX}\n").as_bytes(), reach);
        std::fs::write(d.join("s.md"), "statement").unwrap();
        let r = run_in(&d, &["init", "--data", "~/data", "--key-file", &k, "--statement", "s.md"], &[]);
        assert_eq!(r.code, 0, "{}", r.err);
    }
}

#[test]
#[cfg(unix)]
fn every_other_key_file_is_a_misuse_by_name() {
    let d = scratch("key-bad");
    std::fs::write(d.join("s.md"), "statement").unwrap();
    let open = key_file(&d, "open.key", format!("{KEY_HEX}\n").as_bytes(), Reach::Everyone);
    let at_cap = key_file(&d, "cap.key", &vec![b'a'; 4096], Reach::Owner);
    let over = key_file(&d, "over.key", &vec![b'a'; 4097], Reach::Owner);
    for (k, first, second) in [
        (open.as_str(), "E_KEY #5 (8 bytes)", "other accounts can read this file"),
        ("absent.key", "E_UNREADABLE #5 (10 bytes)", "cannot be read"),
        (at_cap.as_str(), "E_KEY #5 (7 bytes)", "not a key"),
        (over.as_str(), "E_KEY #5 (8 bytes)", "over the cap"),
    ] {
        let r = run_in(&d, &["init", "--data", "~/data", "--key-file", k, "--statement", "s.md"], &[]);
        assert_eq!((r.code, r.out.is_empty(), r.first()), (2, true, first), "{k}: {}", r.err);
        assert!(r.second().starts_with(second), "{k}: {}", r.err);
    }
    assert!(!d.join("data").exists(), "误用不落一字");
}






#[test]
fn flags_that_go_together_are_judged_before_any_node() {
    let d = scratch("together");
    let registry = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    init(&d);
    let (node, asked) = counting_node();
    let this = galeed_cli::chain::first().id.to_string();
    let r = run_in(&d, &["anchor", "--data", "~/data", "--key-file", "in/judge.key", "--chain", &this, "--rpc", &node, "--entry", &format!("0x{}", "11".repeat(32)), "--registry", &registry], &[]);
    assert_eq!((r.code, r.out.is_empty(), r.first()), (2, true, "E_ARGS --registry --code-hash"), "{}", r.err);
    assert_eq!(r.second(), "these flags go together or not at all");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "一个节点也不问");
}

#[test]
fn a_chain_the_table_does_not_list_is_refused_by_name_before_any_node() {
    let d = scratch("other-chain");
    let registry = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    init(&d);
    for other in ["5", "31337"] {
        let (node, asked) = counting_node();
        let r = run_in(&d, &["anchor", "--data", "~/data", "--key-file", "in/judge.key", "--chain", other, "--rpc", &node, "--entry", &format!("0x{}", "11".repeat(32)), "--registry", &registry, "--code-hash", &format!("0x{}", "22".repeat(32))], &[]);
        assert_eq!((r.code, r.out.is_empty(), r.first()), (2, true, "E_OTHER_CHAIN --chain"), "{}", r.err);
        assert_eq!(r.second(), "a chain this version's table does not list", "the table's own sentence");
        assert_eq!(asked.load(Ordering::SeqCst), 0, "一个节点也不问");
    }
}

#[test]
fn a_run_over_recordings_takes_no_recording_of_its_own() {
    let d = scratch("replay");
    init(&d);
    let (node, _) = counting_node();
    let r = run_in(&d, &["audit", "--data", "~/data", "--root", ROOT, "--basis", "in/basis.json", "--rpc", &node, "--replay", "in/basis.json", "--record", "rec.json"], &[]);
    assert_eq!((r.code, r.out.is_empty(), r.first(), r.second()), (2, true, "E_ARGS --record --replay", "a recording is made over real endpoints only"), "{}", r.err);
    assert!(!d.join("rec.json").exists());
}


#[test]
fn a_number_past_the_ceiling_is_said_as_that() {
    let d = scratch("ceiling");
    for value in ["9007199254740992", "18446744073709551615", "18446744073709551616", "-1", "01"] {
        let r = run_in(&d, &["vault-backup", "--data", "~/v", "--backup-password-file", "in/passcode.txt", "--dir", "~/w", "--now", value], &[]);
        assert_eq!((r.code, r.first(), r.second()), (2, "E_ARGS --now", "not a whole number (decimal, no leading zeros, at most 9007199254740991)"), "{value}: {}", r.err);
    }
    assert!(!d.join("v").exists() && !d.join("w").exists(), "误用不落一字");
}







#[test]
fn the_contract_lists_every_flag_the_code_knows() {
    let c = run(&["contract"]).json();
    let text = galeed::json::canonical_text(&c);
    let names = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../galeed-cli/src/names.rs")).unwrap();
    let mut missing = Vec::new();
    for line in names.lines().filter(|l| l.starts_with("pub const O_")) {
        let Some(flag) = line.split('"').nth(1) else { continue };
        if !text.contains(&format!("\"{flag}\"")) {
            missing.push(flag.to_string());
        }
    }
    assert!(missing.is_empty(), "名表里有、契约里没有的旗:{missing:?}");
}


#[test]
fn the_reason_table_and_the_said_table_have_no_twin_spellings() {
    use galeed_cli::codes::Reason;
    use galeed_cli::out::Said;
    let mut codes: Vec<&str> = Reason::ALL.iter().map(|r| r.as_str()).collect();
    let mut words: Vec<&str> = Reason::ALL.iter().map(|r| r.word()).collect();
    let mut zh: Vec<&str> = Said::ALL.iter().map(|s| s.words().0).collect();
    let mut en: Vec<&str> = Said::ALL.iter().map(|s| s.words().1).collect();
    for (what, t) in [("code", &mut codes), ("word", &mut words), ("zh", &mut zh), ("en", &mut en)] {
        let n = t.len();
        t.sort();
        t.dedup();
        assert_eq!(t.len(), n, "{what} 有同拼");
    }
}

#[test]
fn a_word_not_among_the_arguments_is_named_by_its_length_alone() {
    let d = scratch("unplaced");
    std::fs::write(d.join("s.md"), "statement").unwrap();
    let r = run_in(&d, &["init", "--data", "~/data", "--key-file", "~/nowhere.key", "--statement", "s.md"], &[]);
    let expanded = d.join("nowhere.key").display().to_string();
    assert_eq!((r.code, r.out.is_empty(), r.first(), r.second()), (2, true, format!("E_UNREADABLE ({} bytes)", expanded.len()).as_str(), "cannot be read"), "{}", r.err);
    assert!(!r.err.contains("nowhere"));
}

#[test]
#[cfg(unix)]
fn every_file_holding_a_secret_is_read_under_one_gate() {
    let d = scratch("secret-files");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let words = std::fs::read(from.join("mnemonic-anvil.txt")).unwrap();
    lay(&d.join("in/words-open.txt"), &words, Reach::Everyone);
    lay(&d.join("in/words.txt"), &words, Reach::Owner);
    sealed_machine::sealed_machine(&d.join("vault"), sealed_machine::WORDS, &["judge"], 1);
    let open = run_in(&d, &["key-import", "--data", "~/vault", "--seat", "guild", "--mnemonic-file", "in/words-open.txt", "--label", "g", "--now", "1"], &[]);
    assert_eq!((open.code, open.out.is_empty()), (2, true), "{}", open.err);
    assert_eq!(open.second(), "other accounts can read this file (it must be readable by its owner only)");
    let made = run_in(&d, &["key-import", "--data", "~/vault", "--seat", "guild", "--mnemonic-file", "in/words.txt", "--label", "g", "--now", "1"], &[]);
    assert_eq!(made.code, 0, "{}", made.err);

    std::fs::create_dir_all(d.join("backups")).unwrap();
    lay(&d.join("in/bp-open.txt"), b"a backup password long enough", Reach::Everyone);
    lay(&d.join("in/bp.txt"), b"a backup password long enough", Reach::Owner);
    let backup = |pw: &str| run_in(&d, &["vault-backup", "--data", "~/vault", "--backup-password-file", pw, "--dir", "~/backups", "--now", "2"], &[]);
    let open = backup("in/bp-open.txt");
    assert_eq!((open.code, open.out.is_empty()), (2, true), "{}", open.err);
    assert_eq!(backup("in/bp.txt").code, 0);

    std::fs::write(d.join("in/k.json"), "{}").unwrap();
    lay(&d.join("in/kp-open.txt"), b"keystore passphrase", Reach::Everyone);
    let r = run_in(&d, &["key-import", "--data", "~/vault", "--seat", "verifier", "--keystore", "in/k.json", "--keystore-passphrase-file", "in/kp-open.txt", "--label", "v", "--now", "3"], &[]);
    assert_eq!((r.code, r.out.is_empty()), (2, true), "{}", r.err);
    assert_eq!(r.second(), "other accounts can read this file (it must be readable by its owner only)");
}
