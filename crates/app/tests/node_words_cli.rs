use galeed::json::{self, Value};
use galeed_cli::verbs;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[path = "common/sealed_machine.rs"]
mod sealed_machine;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const KEY: &str = "0x0000000000000000000000000000000000000000000000000000000000000002";
const MARK: &str = "x81-busy";
const SPOKEN: &str = "节点忙 · x81-busy → 请稍后再试 😀";

struct Stand {
    url: String,
    asked: Arc<AtomicUsize>,
}

fn request(s: &mut std::net::TcpStream) -> Option<String> {
    use std::io::{BufRead, Read};
    let mut r = std::io::BufReader::new(s);
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim().to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("content-length:") {
            len = n.trim().parse().ok()?;
        }
    }
    let mut b = vec![0u8; len];
    r.read_exact(&mut b).ok()?;
    String::from_utf8(b).ok()
}

fn stand(chain: u64, knows_the_head: bool) -> Stand {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let count = count.clone();
            std::thread::spawn(move || {
                let Some(body) = request(&mut s) else { return };
                let one = |r: &Value| {
                    let id = r.get("id").map(json::canonical_text).unwrap_or_else(|| "1".into());
                    if r.get("method").and_then(Value::as_str) == Some("eth_chainId") {
                        return format!(r#"{{"jsonrpc":"2.0","id":{id},"result":"0x{chain:x}"}}"#);
                    }
                    if knows_the_head {
                        let block = format!(r#"{{"baseFeePerGas":"0x7","hash":"0x{}","number":"0x10","timestamp":"0x6b49d200","transactions":[]}}"#, "9c".repeat(32));
                        match r.get("method").and_then(Value::as_str) {
                            Some("eth_blockNumber") => return format!(r#"{{"jsonrpc":"2.0","id":{id},"result":"0x10"}}"#),
                            Some("eth_getBlockByNumber") => return format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{block}}}"#),
                            _ => {}
                        }
                    }
                    count.fetch_add(1, Ordering::SeqCst);
                    format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32000,"message":"{SPOKEN}"}}}}"#)
                };
                let answer = match json::parse(body.as_bytes()).unwrap_or(Value::Null) {
                    Value::Arr(a) => format!("[{}]", a.iter().map(one).collect::<Vec<_>>().join(",")),
                    r => one(&r),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes());
            });
        }
    });
    Stand { url, asked }
}

fn unheard() -> String {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    drop(l);
    url
}

struct Bench {
    root: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("gd-spoken-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Bench { root }
    }

    fn at(&self, name: &str) -> String {
        self.root.join(name).display().to_string()
    }

    fn file(&self, name: &str, text: &str) -> String {
        let mut o = galeed_os::Options::new();
        o.write(true).create(true).truncate(true);
        galeed_os::owner_only(&mut o).open(&self.root.join(name)).unwrap().write_all(text.as_bytes()).unwrap();
        self.at(name)
    }

    fn run(&self, args: &[String]) -> (i32, Vec<u8>, String) {
        let mut cmd = std::process::Command::new(BIN);
        cmd.args(args).current_dir(&self.root).env(galeed_os::HOME_VAR, &self.root).env("LANG", "zh_CN.UTF-8").stdin(std::process::Stdio::null());
        sealed_machine::with_pass(&mut cmd, &self.root, args);
        let out = cmd.output().unwrap();
        (out.status.code().unwrap_or(-1), out.stdout, String::from_utf8_lossy(&out.stderr).to_string())
    }
}

fn outside(v: &Value, at: &str, prose: bool, into: &mut Vec<String>) {
    match v {
        Value::Str(s) if !prose && !json::is_skeleton(s) => into.push(format!("{at}={s}")),
        Value::Arr(a) => a.iter().for_each(|x| outside(x, at, prose, into)),
        Value::Obj(m) => m.iter().for_each(|(k, x)| outside(x, &format!("{at}.{k}"), prose || k.ends_with("_md"), into)),
        _ => {}
    }
}

fn asked_of_every_verb(tag: &str, knows_the_head: bool) {
    let b = Bench::new(tag);
    let chain = galeed_cli::chain::first().id;
    let (s, gone) = (stand(chain, knows_the_head), unheard());
    let vault = b.at("machine");
    let judge = sealed_machine::sealed_machine(Path::new(&vault), sealed_machine::WORDS, &["judge"], 1_700_000_000).remove(0);
    let (words, none, empty, key) = (b.file("words.md", "words\n"), b.file("none.json", "[]"), b.file("empty.json", "{}"), b.file("key.txt", KEY));
    let logs = b.file("logs.json", r#"{"accessions":[],"declarations":[],"publications":[],"statuses":[]}"#);
    let mnemonic = b.file("mnemonic.txt", sealed_machine::WORDS);
    let outs = AtomicUsize::new(0);
    let text = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (c, first, said) = b.run(&text(&["init", "--statement", &words, "--data", &vault, "--vault", &vault, "--as", &judge]));
    assert_eq!(c, 0, "{said}");
    let genesis = json::read_open(&first).and_then(|v| v.get("entry_id").and_then(Value::as_str).map(str::to_string)).expect("the first entry");
    let (c, out, said) = b.run(&text(&["endpoints-set", "--data", &vault, "--root", &judge, "--chain", &chain.to_string(), "--rpc", &s.url, "--rpc", &gone]));
    assert_eq!(c, 0, "{}{said}", String::from_utf8_lossy(&out));
    let value = |verb: &str, flag: &str| -> String {
        match (verb, flag) {
            (_, "data" | "vault") => vault.clone(),
            (_, "as" | "root") => judge.clone(),
            (_, "chain" | "subject-chain") => chain.to_string(),
            (_, "registry") => galeed::hexform::encode(&galeed_cli::chain::registry_bytes()),
            ("key-new" | "key-import", "seat") => "judge".into(),
            ("papers-note-sign", "case") => empty.clone(),
            ("judgment-export", "entry") => genesis.clone(),
            (_, "case" | "entry" | "hash" | "tx" | "code-hash" | "subject-code-hash" | "subject-id" | "manifest-hash" | "declaration" | "id" | "manifest" | "venue-code-hash") => format!("0x{}", "4a".repeat(32)),
            (_, "key-file") => key.clone(),
            (_, "seat" | "rung" | "index") => "0".into(),
            (_, "from-block" | "start-block") => "1".into(),
            (_, "now" | "from" | "effective" | "at" | "issued") => "1800000000".into(),
            (_, "until" | "deadline") => "1900000000".into(),
            ("complaint-receive" | "complaint-carry" | "admission" | "roster-keep" | "panel-import" | "roster-verify" | "bench-report", "guild") => format!("0x{}", "5b".repeat(20)),
            (_, "guild" | "pointer") => format!("galeed:guild:{chain}:0x{}", "5b".repeat(20)),
            (_, "logs") => logs.clone(),
            ("quote-encode", "values") => none.clone(),
            (_, "mnemonic-file") => mnemonic.clone(),
            ("panel-import", "kind") => "report".into(),
            ("succession", "kind") => "keyrotation".into(),
            (_, "values" | "note" | "receipt" | "pass" | "protocol" | "scope") => empty.clone(),
            (_, "text" | "file" | "statement" | "verdict" | "note-md" | "amanah" | "body" | "draft") => words.clone(),
            (_, "out") => b.at(&format!("out-{}", outs.fetch_add(1, Ordering::SeqCst))),
            (_, "dir") => b.at("dir"),
            (_, "segment") => "1000=90".into(),
            (_, "split") if verb != "split-release" => "on".into(),
            (_, "cap" | "amount" | "version" | "asks") => "1".into(),
            (_, "decimals") => "18".into(),
            (_, "reason") => "lost".into(),
            (_, "category") => "conflict".into(),
            (_, "dues-bps") => "500".into(),
            _ => format!("0x{}", "5b".repeat(20)),
        }
    };
    let rpc = galeed_cli::names::O_RPC;
    let spoken = json::canonical_text(&Value::Str(galeed_cli::outside::ascii(SPOKEN))).trim_matches('"').to_string();
    let (mut heard, mut quiet, mut misused, mut unspoken, mut wrong) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), BTreeSet::new());
    for verb in verbs::VERBS.iter().copied().filter(|v| *v != "mcp" && verbs::accepts(v, false).is_some_and(|f| f.contains(&rpc))) {
        let takes = verbs::accepts(verb, false).unwrap();
        let mut given: Vec<String> = Vec::new();
        for need in verbs::required(verb, false) {
            let flags = need.flags();
            let f = ["vault", "data"].into_iter().find(|f| flags.contains(f)).unwrap_or(flags[0]);
            if f != rpc && !given.iter().any(|g| g == f) {
                given.push(f.to_string());
            }
        }
        for f in ["data", "as", "registry", "chain", "now"] {
            if takes.contains(&f) && !given.iter().any(|g| g == f) && !(f == "data" && given.iter().any(|g| g == "ledger")) && !(f == "as" && given.iter().any(|g| g == "key-file")) {
                given.push(f.to_string());
            }
        }
        let before = s.asked.load(Ordering::SeqCst);
        let (c, out, said) = loop {
            let mut argv = vec![verb.to_string()];
            for f in &given {
                argv.extend([format!("--{f}"), value(verb, f)]);
            }
            if takes.contains(&rpc) {
                argv.extend([format!("--{rpc}"), s.url.clone(), format!("--{rpc}"), gone.clone()]);
            }
            let got = b.run(&argv);
            let lacks = got.2.lines().next().and_then(|l| l.strip_prefix("E_ARGS ")).filter(|_| got.0 == 2).and_then(|l| l.split_whitespace().filter_map(|w| w.strip_prefix("--")).find(|f| !given.iter().any(|g| g == f)).map(str::to_string));
            match lacks {
                Some(f) => given.push(f),
                None => break got,
            }
        };
        let asked = s.asked.load(Ordering::SeqCst) > before;
        let shown = String::from_utf8_lossy(&out).into_owned();
        if !out.is_empty() {
            let mut at = Vec::new();
            outside(&json::read_open(&out).unwrap_or(Value::Null), "", false, &mut at);
            if json::read(&out).is_err() {
                wrong.insert(format!("{verb}: {at:?}"));
            }
        }
        if shown.replace(&spoken, "").contains("\\u{") {
            unspoken.push(format!("{verb}: {shown}"));
        }
        if shown.contains(MARK) || shown.contains("net.connect") {
            heard.push(verb);
        } else {
            quiet.push(format!("{verb} exit {c} asked {asked} {} {}", shown.chars().take(160).collect::<String>(), said.lines().next().unwrap_or_default()));
        }
        if c == 2 {
            misused.push(format!("{verb}: {}", said.lines().filter(|l| !l.starts_with("galeed: rpc-")).collect::<Vec<_>>().join(" / ")));
        }
    }
    println!("### the node's words in {} answers: {heard:?}", heard.len());
    println!("### not in {}:\n{}", quiet.len(), quiet.join("\n"));
    println!("### outside the characters {}:\n{}", wrong.len(), wrong.iter().cloned().collect::<Vec<_>>().join("\n"));
    println!("### misused {}:\n{}", misused.len(), misused.join("\n"));
    assert!(wrong.is_empty(), "victim: a program that reads answers by galeed/1 and gets no reason at all once a node speaks: {wrong:?}");
    assert!(misused.is_empty(), "every verb that reads the chain is given what it needs here: {misused:?}");
    assert!(heard.len() > 10, "the node's words reach the answers this is about: {heard:?}");
    assert!(unspoken.is_empty(), "victim: a program shown code points for what this desk itself had to say: {unspoken:?}");
}

#[test]
fn what_a_node_says_reaches_every_answer_in_characters_a_strict_reader_takes() {
    asked_of_every_verb("silent", false);
}

#[test]
fn and_so_it_does_when_the_node_knows_its_head_and_refuses_the_rest() {
    asked_of_every_verb("head", true);
}
