#![cfg(unix)]

use galeed::json::Value;
use galeed_glue::door::{Reply, Request};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");

struct Bench {
    root: PathBuf,
    machine: PathBuf,
    home: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("gdc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (machine, home) = (root.join("m"), root.join("h"));
        for d in [&machine, &home] {
            std::fs::create_dir_all(d).expect("dir");
        }
        let (machine, home) = (std::fs::canonicalize(&machine).expect("machine"), std::fs::canonicalize(&home).expect("home"));
        std::fs::create_dir_all(galeed_os::machine::pointer_dir(&root)).expect("pointer dir");
        std::fs::write(galeed_os::machine::pointer_dir(&root).join(galeed_os::machine::POINTER), format!("{}\n", machine.display())).expect("pointer");
        Bench { root, machine, home }
    }

    fn place(&self) -> PathBuf {
        galeed_glue::door::place(&self.machine, &self.home)
    }

    fn run(&self, args: &[&str], lang: &str) -> (i32, Vec<u8>, String) {
        let mut c = Command::new(BIN);
        c.args(args).env(galeed_os::HOME_VAR, &self.root).env_remove("LC_ALL").env_remove("LC_MESSAGES").env_remove("LANGUAGE").env("LANG", lang);
        let out = galeed_os::spawn(c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()))
            .expect("runs")
            .wait_with_output()
            .expect("waits");
        (out.status.code().unwrap_or(-1), out.stdout, String::from_utf8_lossy(&out.stderr).into_owned())
    }

    fn home(&self) -> &str {
        self.home.to_str().expect("utf-8")
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn desktop(at: &Path, answer: impl Fn(&Request) -> Option<Vec<u8>> + Send + 'static) -> (galeed_os::door::Closer, std::sync::mpsc::Receiver<Request>) {
    let (l, closer) = galeed_os::door::listen(at).expect("the door opens");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(Some(mut s)) = l.accept() {
            let Ok(bytes) = galeed_glue::door::take(&mut s) else { continue };
            let Some(q) = Request::of_bytes(&bytes) else { continue };
            if let Some(r) = answer(&q) {
                let _ = galeed_glue::door::put(&mut s, &r);
            }
            let _ = tx.send(q);
        }
    });
    (closer, rx)
}

fn json(b: &[u8]) -> Value {
    galeed::json::accept(b).unwrap_or_else(|_| panic!("not one value: {}", String::from_utf8_lossy(b)))
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

const EN: &str = "en_US.UTF-8";
const ZH: &str = "zh_CN.UTF-8";

#[test]
fn no_desktop_for_that_home_is_no_answer() {
    let b = Bench::new("none");
    for (lang, line) in [(EN, "The desktop is locked or not open"), (ZH, "桌面锁着或没有打开")] {
        let (code, out, err) = b.run(&["anchor", "--home", b.home()], lang);
        assert_eq!(code, 4, "{err}");
        let v = json(&out);
        assert_eq!((text(&v, "reason"), text(&v, "detail")), ("E_DESKTOP".into(), "NOT_OPEN".into()));
        assert_eq!(err.lines().next(), Some(line), "{lang}");
    }
    assert_eq!(std::fs::read_dir(&b.home).expect("home").count(), 0, "nothing written into the home");
}

#[test]
fn a_home_another_machine_writes_is_answered_by_that_cause_with_what_to_press() {
    let b = Bench::new("other");
    std::fs::write(b.machine.join(galeed_seal::writer::MACHINE_FILE), "a".repeat(32)).expect("this machine's mark");
    let open = b.machine.join("identity").join("judge");
    let mark = galeed_seal::writer::mark_path(&open);
    std::fs::create_dir_all(mark.parent().expect("a folder")).expect("settings");
    let (home, user) = (open.display().to_string(), b.root.display().to_string());
    let said = |given: &str, lang: &str| {
        let (code, out, err) = b.run(&["show", "--home", given], lang);
        (code, text(&json(&out), "reason"), err)
    };
    let window = galeed_seal::writer::open_window(&open).expect("the desktop's window on this home");
    assert!(matches!(window, galeed_seal::writer::Window::Present(_)), "the window itself, not one told another has it");
    for other in ["0".repeat(32), "b".repeat(32)] {
        std::fs::write(&mark, format!("{other}\n")).expect("a mark");
        for (lang, press) in [(EN, "Write from this machine"), (ZH, "改由本机写")] {
            for given in [&home, &user] {
                let (code, reason, err) = said(given, lang);
                assert_eq!((code, reason.as_str()), (1, "E_HOME_OTHER_MACHINE"), "{given}: {err}");
                assert!(err.lines().next().is_some_and(|l| l.contains(press)), "victim: a judge whose data was restored from a whole-machine backup, told to unlock a desktop that is open and unlocked: {err}");
            }
        }
    }
    drop(window);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let (code, reason, err) = loop {
        let got = said(&user, EN);
        if got.0 == 4 || std::time::Instant::now() >= until {
            break got;
        }
    };
    assert_eq!((code, reason.as_str()), (4, "E_DESKTOP"), "no window on any home: not open: {err}");
}

#[test]
fn each_reply_is_answered_by_the_verbs_own_answer() {
    let b = Bench::new("each");
    let note = b.root.join("note.md");
    std::fs::write(&note, "a note").expect("note");
    let note = note.display().to_string();
    let replies: Vec<(&str, Vec<&str>, Reply, i32, &str)> = vec![
        ("annotation", vec!["--subject", "0xs", "--note-md", &note], Reply::Answer { body: galeed::json::read_open(br#"{"entry_id":"0xe1","ok":true,"seq":7}"#).expect("body") }, 0, ""),
        ("annotation", vec!["--subject", "0xs", "--note-md", &note], Reply::Wrote { entry_id: "0xe".into(), ledger: "/l".into(), seq: 7 }, 0, ""),
        ("anchor", vec![], Reply::Anchored { tx: "0xt".into(), block: 9 }, 0, ""),
        ("anchor", vec![], Reply::Reverted { tx: "0xt".into(), status: 0 }, 1, "E_TX_STATUS"),
        ("anchor", vec![], Reply::NotYet { tx: "0xt".into(), waited: 60 }, 4, "E_TX_NOT_YET"),
        ("anchor", vec![], Reply::Unheard { tx: "0xt".into(), detail: "d".into() }, 4, "E_UNREACHABLE"),
        ("anchor", vec![], Reply::Voided { tx: "0xt".into() }, 1, "E_TX_VOID"),
        ("anchor", vec![], Reply::Queued { count: 3 }, 3, "E_QUEUED"),
        ("anchor", vec![], Reply::Beside { reply: Box::new(Reply::OnChain { names: vec!["0xh".into()], tx: "0xt".into(), block: 5 }), held: vec!["0xa".into()], owed: vec!["0xb".into()] }, 1, "E_ON_CHAIN"),
        ("key-export", vec![], Reply::OnDesktop, 1, "E_ON_DESKTOP"),
        ("annotation", vec!["--note-md", &note], Reply::Refused { code: "READ_ONLY".into(), tail: "t".into(), network: false, zh: "只读".into(), en: "read only".into(), own: None, landing: None, next: None }, 1, "E_DESK_RULE"),
        ("init", vec!["--statement", &note], Reply::Refused { code: "ALREADY_ROOTED".into(), tail: "1".into(), network: false, zh: "已有根".into(), en: "rooted".into(), own: None, landing: None, next: None }, 1, "E_ALREADY_ROOTED"),
        ("init", vec!["--statement", &note], Reply::Refused { code: "FORKED_ROOT".into(), tail: "2".into(), network: false, zh: "两根".into(), en: "forked".into(), own: None, landing: None, next: None }, 1, "E_TIP_FORKED"),
        ("init", vec!["--statement", &note], Reply::Refused { code: "OCCUPIED".into(), tail: "3".into(), network: false, zh: "非空".into(), en: "not empty".into(), own: None, landing: None, next: None }, 1, "E_NOT_EMPTY"),
        ("annotation", vec!["--note-md", &note], Reply::Refused { code: "E_KEY_RETIRED".into(), tail: "key-retired".into(), network: false, zh: "钥已退".into(), en: "retired".into(), own: None, landing: None, next: None }, 1, "E_KEY_RETIRED"),
        ("annotation", vec!["--note-md", &note], Reply::Refused { code: "ENTRY_REFUSED".into(), tail: "t".into(), network: false, zh: "拒".into(), en: "refused".into(), own: None, landing: None, next: None }, 1, "E_ENTRY"),
        ("annotation", vec!["--note-md", &note], Reply::Refused { code: "LEDGER".into(), tail: "t".into(), network: false, zh: "账".into(), en: "ledger".into(), own: None, landing: None, next: None }, 1, "E_LEDGER"),
        ("identity-switch", vec!["--id", "0xab"], Reply::Refused { code: "NO_IDENTITY".into(), tail: "0xab".into(), network: false, zh: "无此身份".into(), en: "no identity".into(), own: None, landing: None, next: None }, 1, "E_NO_KEY"),
        ("annotation", vec!["--note-md", &note], Reply::Refused { code: "IN_FLIGHT".into(), tail: "t".into(), network: false, zh: "在跑".into(), en: "in flight".into(), own: None, landing: None, next: None }, 1, "E_IN_FLIGHT"),
        ("anchor", vec![], Reply::Refused { code: "OUTCOME_LOST".into(), tail: "t".into(), network: false, zh: "丢了".into(), en: "lost".into(), own: None, landing: None, next: None }, 4, "E_OUTCOME_LOST"),
        ("anchor", vec![], Reply::Refused { code: "LOCKED".into(), tail: "t".into(), network: false, zh: "锁".into(), en: "locked".into(), own: None, landing: None, next: None }, 4, "E_DESK_LOCKED"),
        ("anchor", vec![], Reply::Refused { code: "UNREACHABLE".into(), tail: "t".into(), network: true, zh: "连不上".into(), en: "unreachable".into(), own: None, landing: None, next: None }, 4, "E_SEND_REFUSED"),
        ("anchor", vec![], Reply::Refused { code: "QUEUE_EMPTY".into(), tail: "t".into(), network: false, zh: "队列空".into(), en: "queue empty".into(), own: None, landing: None, next: None }, 1, "E_SEND_REFUSED"),
        ("anchor", vec![], Reply::OnChain { names: vec!["0xh".into()], tx: "0xt".into(), block: 5 }, 1, "E_ON_CHAIN"),
        ("anchor", vec![], Reply::Closed, 4, "E_DESKTOP"),
    ];
    for (verb, flags, reply, code, reason) in replies {
        let bytes = reply.to_bytes().expect("bytes");
        let (closer, rx) = desktop(&b.place(), move |_| Some(bytes.clone()));
        let mut args = vec![verb, "--home", b.home()];
        args.extend(flags);
        let (got, out, err) = b.run(&args, EN);
        closer.close();
        let v = galeed::json::accept(&out).unwrap_or_else(|_| panic!("{reply:?}: exit {got}, not one value: {err}"));
        assert_eq!((got, text(&v, "reason")), (code, reason.to_string()), "{reply:?}: {err}");
        let q = rx.recv().expect("the request came");
        assert_eq!(q.verb, verb);
        assert_eq!(q.home, b.home().to_string(), "the home as the system resolves it");
        match &reply {
            Reply::Answer { body } => assert_eq!(&v, body),
            Reply::Done { .. } | Reply::Unchecked { .. } | Reply::Judged { .. } => {}
            Reply::Wrote { .. } => assert_eq!((text(&v, "entry_id"), text(&v, "ledger"), v.get("seq")), ("0xe".to_string(), "/l".to_string(), Some(&Value::Int(7)))),
            Reply::Anchored { .. } => assert_eq!((text(&v, "txHash"), v.get("block")), ("0xt".to_string(), Some(&Value::Int(9)))),
            Reply::Reverted { .. } => assert_eq!((text(&v, "txHash"), v.get("status")), ("0xt".to_string(), Some(&Value::Int(0)))),
            Reply::NotYet { .. } => assert_eq!((text(&v, "txHash"), v.get("count")), ("0xt".to_string(), Some(&Value::Int(60)))),
            Reply::Unheard { .. } => assert_eq!((text(&v, "txHash"), text(&v, "detail")), ("0xt".to_string(), "d".to_string())),
            Reply::Voided { .. } => assert_eq!(text(&v, "txHash"), "0xt"),
            Reply::Kit { .. } => {}
            Reply::Queued { .. } => assert_eq!(v.get("count"), Some(&Value::Int(3))),
            Reply::Beside { .. } => assert_eq!((v.get("names"), v.get("held"), v.get("owed")), (Some(&Value::Arr(vec![Value::Str("0xh".into())])), Some(&Value::Arr(vec![Value::Str("0xa".into())])), Some(&Value::Arr(vec![Value::Str("0xb".into())]))), "victim: one whose command line goes through the desktop and who is not told which entries left"),
            Reply::OnChain { .. } => assert_eq!((text(&v, "txHash"), v.get("block"), v.get("names")), ("0xt".to_string(), Some(&Value::Int(5)), Some(&Value::Arr(vec![Value::Str("0xh".into())])))),
            Reply::Refused { .. } if reason == "E_DESKTOP" => assert_eq!(text(&v, "detail"), "CLOSED"),
            Reply::Refused { code, tail, .. } => assert_eq!((text(&v, "token"), text(&v, "detail")), (if code == reason { String::new() } else { code.clone() }, tail.clone())),
            Reply::RuleRefused { .. } => {}
            Reply::Closed => assert_eq!(text(&v, "detail"), "CLOSED"),
            Reply::OnDesktop => {}
        }
        let line = err.lines().next().unwrap_or_default().to_string();
        match &reply {
            Reply::Queued { .. } => assert_eq!(line, "Queued; waiting for the user to send it from the desktop"),
            Reply::OnDesktop => assert_eq!(line, "This action must be done on the desktop"),
            Reply::OnChain { .. } | Reply::Beside { .. } => assert_eq!(line, "The chain already holds this anchor (put on chain elsewhere); nothing was sent"),
            Reply::Closed | Reply::Refused { .. } if reason == "E_DESKTOP" => assert_eq!(line, "The desktop locked, closed this data folder or quit before it responded"),
            Reply::Refused { en, .. } | Reply::RuleRefused { en, .. } => assert_eq!(&line, en),
            _ => assert!(err.is_empty(), "{reply:?}: {err}"),
        }
    }
}

#[test]
fn the_output_through_the_desktop_is_the_same_in_either_language() {
    let b = Bench::new("tongue");
    let replies = [
        ("anchor", Reply::Refused { code: "READ_ONLY".into(), tail: "read-only evidence".into(), network: false, zh: "只读".into(), en: "read only".into(), own: None, landing: None, next: None }),
        ("anchor", Reply::Refused { code: "UNREACHABLE".into(), tail: "transport failed".into(), network: true, zh: "连不上".into(), en: "unreachable".into(), own: None, landing: None, next: None }),
        ("anchor", Reply::Unheard { tx: "0xt".into(), detail: "no node answered".into() }),
    ];
    for (verb, reply) in replies {
        let mut seen = Vec::new();
        for lang in [EN, ZH] {
            let bytes = reply.to_bytes().expect("a reply in range");
            let (closer, _rx) = desktop(&b.place(), move |_| Some(bytes.clone()));
            let (code, out, err) = b.run(&[verb, "--home", b.home()], lang);
            closer.close();
            seen.push((code, out, err.lines().next().unwrap_or_default().to_string()));
        }
        assert_eq!((seen[0].0, &seen[0].1), (seen[1].0, &seen[1].1), "{verb}: the same output in either language");
        if !matches!(reply, Reply::Unheard { .. }) {
            assert_ne!(seen[0].2, seen[1].2, "{verb}: the line for people follows the language");
        }
    }
}

#[test]
fn the_request_carries_each_flag_as_read() {
    let b = Bench::new("args");
    let note = b.root.join("note.md");
    std::fs::write(&note, "a note\nover two lines").expect("note");
    let wrote = Reply::Wrote { entry_id: "0xe".into(), ledger: "/l".into(), seq: 1 }.to_bytes().expect("bytes");
    let (closer, rx) = desktop(&b.place(), move |_| Some(wrote.clone()));
    let (code, _, err) = b.run(&["annotation", "--home", b.home(), "--note-md", note.to_str().unwrap(), "--subject", "0xs"], EN);
    closer.close();
    assert_eq!(code, 0, "{err}");
    let q = rx.recv().expect("came");
    let mut got: Vec<(&str, String)> = q.args.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let mut want = vec![("note-md", "a note\nover two lines".to_string()), ("subject", "0xs".to_string())];
    want.sort();
    got.sort();
    assert_eq!(got, want);
}

#[test]
fn misuse_is_judged_before_the_desktop_is_asked() {
    let b = Bench::new("misuse");
    let (closer, rx) = desktop(&b.place(), |_| Some(Reply::Closed.to_bytes().expect("bytes")));
    let home = b.home().to_string();
    let file = b.root.join("plain");
    std::fs::write(&file, b"x").expect("file");
    let file = file.display().to_string();
    let cases: Vec<(Vec<&str>, &str, &str)> = vec![
        (vec!["annotation", "--home", "/nowhere/at/all", "--note-md", &file], "E_UNREADABLE #3 (15 bytes)", "cannot be read"),
        (vec!["annotation", "--home", &home, "--key-file", "x"], "E_ARGS --key-file", "not taken with --home (through the desktop the verb takes its row's flags only)"),
        (vec!["annotation", "--home", &home, "--data", "x"], "E_ARGS --data", "not taken with --home (through the desktop the verb takes its row's flags only)"),
        (vec!["annotation", "--home", &home], "E_ARGS --note-md", "this flag is missing"),
        (vec!["annotation", "--home", &home, "--note-md", "/no/such/note"], "", "cannot be read"),
        (vec!["anchor", "--home", &home, "--chain", "1"], "E_ARGS --chain", "not taken with --home (through the desktop the verb takes its row's flags only)"),
        (vec!["anchor", "--home", &file], "", "cannot be read"),
        (vec!["papers-pass-check", "--home", &home], "E_ARGS --home", "not among this verb's flags"),
        (vec!["vault-derive-seat", "--home", &home], "E_ARGS #1 (17 bytes)", "not a verb of this program"),
        (vec!["anchor", "--home", &home, "--home", &home], "E_ARGS --home", "given more than once"),
    ];
    for (args, first, second) in cases {
        let (code, out, err) = b.run(&args, EN);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(out.is_empty(), "{args:?}: misuse writes nothing to stdout");
        let mut lines = err.lines();
        let l1 = lines.next().unwrap_or_default();
        if !first.is_empty() {
            assert_eq!(l1, first, "{args:?}");
        } else {
            assert!(l1.starts_with("E_UNREADABLE "), "{args:?}: {err}");
        }
        assert_eq!(lines.next(), Some(second), "{args:?}");
    }
    closer.close();
    assert!(rx.try_recv().is_err(), "the desktop was never asked");
}

#[test]
fn a_door_that_breaks_or_cannot_be_reached_is_named() {
    let b = Bench::new("broken");
    for answer in [None, Some(b"{\"form\":\"galeed-desk.door/1\",\"reply\":\"later\"}".to_vec())] {
        let (closer, _rx) = desktop(&b.place(), move |_| answer.clone());
        let (code, out, err) = b.run(&["anchor", "--home", b.home()], EN);
        closer.close();
        let v = json(&out);
        assert_eq!((code, text(&v, "reason"), text(&v, "detail")), (4, "E_DESKTOP".into(), "BROKEN".into()), "{err}");
        assert_eq!(err.lines().next(), Some("The desktop broke off, or responded in a form this version cannot read"));
    }
    let pointer = galeed_os::machine::pointer_dir(&b.root).join(galeed_os::machine::POINTER);
    let deep = b.root.join("d".repeat(galeed_os::door::PLACE_MAX));
    std::fs::create_dir_all(&deep).expect("deep");
    std::fs::write(&pointer, format!("{}\n", deep.display())).expect("pointer");
    let (code, out, _) = b.run(&["anchor", "--home", b.home()], EN);
    assert_eq!((code, text(&json(&out), "detail")), (4, "PATH_TOO_LONG".into()));
    std::fs::write(&pointer, b"../relative\n").expect("pointer");
    let (code, out, err) = b.run(&["anchor", "--home", b.home()], ZH);
    assert_eq!((code, text(&json(&out), "detail")), (4, "NO_MACHINE".into()));
    assert_eq!(err.lines().next(), Some("未找到本机数据所在的文件夹"));
}

#[test]
fn succeed_through_the_desktop_is_done_on_the_desktop_only() {
    let b = Bench::new("succeed");
    let (closer, rx) = desktop(&b.place(), |_| Some(Reply::Wrote { entry_id: "0xe".into(), ledger: "/l".into(), seq: 1 }.to_bytes().expect("bytes")));
    for (lang, line) in [(EN, "This action must be done on the desktop"), (ZH, "此动作须在桌面上做")] {
        let (code, out, err) = b.run(&["succession", "--home", b.home.to_str().unwrap(), "--to", &format!("0x{}", "11".repeat(20)), "--kind", "rekey", "--effective", "5"], lang);
        assert_eq!((code, String::from_utf8_lossy(&out).to_string()), (1, r#"{"ok":false,"reason":"E_ON_DESKTOP"}"#.to_string()), "{lang}: {err}");
        assert_eq!(err.lines().next(), Some(line), "{lang}");
    }
    closer.close();
    assert!(rx.try_recv().is_err(), "the desktop was asked nothing");
    assert_eq!(std::fs::read_dir(&b.home).expect("home").count(), 0, "nothing written into the home");
}


#[test]
fn a_blank_subject_is_refused_as_on_every_road_before_the_desktop_is_asked() {
    let b = Bench::new("blank-subject");
    let note = b.root.join("note.md");
    std::fs::write(&note, "n").expect("note");
    let (closer, rx) = desktop(&b.place(), |_| Some(Reply::Wrote { entry_id: "0xe".into(), ledger: "/l".into(), seq: 1 }.to_bytes().expect("bytes")));
    for blank in ["", "  "] {
        let (code, out, err) = b.run(&["annotation", "--home", b.home.to_str().unwrap(), "--subject", blank, "--note-md", note.to_str().unwrap()], EN);
        assert_eq!(code, 1, "{blank:?}: {err}");
        let v = json(&out);
        assert_eq!((text(&v, "reason"), text(&v, "token")), ("E_ENTRY".into(), "CONTENT_SHAPE".into()), "{blank:?}: {v:?}");
    }
    closer.close();
    assert!(rx.try_recv().is_err(), "the desktop was asked nothing");
    assert_eq!(std::fs::read_dir(&b.home).expect("home").count(), 0, "nothing written into the home");
}


#[test]
fn every_desk_refusal_has_its_name_through_the_door() {
    use galeed_cli::codes::Reason;
    let codes: Vec<&str> = app::fault::Known::ALL.iter().map(|k| k.as_str()).collect();
    let rows: Vec<&str> = galeed_glue::door::DESK.iter().map(|(c, _, _)| *c).collect();
    assert_eq!(rows, codes, "one row a code, in the closed table's order");
    for code in &codes {
        let (reason, _) = galeed_cli::codes_own::desk_reason(code).unwrap_or_else(|| panic!("{code}: a name"));
        assert_ne!(reason, Reason::Store, "{code}: never the store's");
    }
    let name = |c: &str| galeed_cli::codes_own::desk_reason(c).map(|(r, _)| r.as_str());
    assert_eq!(name("NO_HOME"), Some("E_NO_HOME"));
    assert_eq!(name("LOCKED"), Some("E_DESK_LOCKED"));
    assert_eq!(name("LOCKED_OUT"), Some("E_LOCKED"), "the vault locked out: the command line's own name for it");
    assert_eq!(name("DOOR_SHUT"), Some("E_DESKTOP"));
    assert_eq!(name("INSUFFICIENT_FUNDS"), Some("E_INSUFFICIENT_FUNDS"), "the command line's own name of the same spelling");
    assert_eq!(name("RATE_LIMITED"), Some("E_UNREACHABLE"), "a chain read that got no answer");
    assert_eq!(name("NOT_A_CODE_OF_ANY_DESK"), None, "a code this version does not know");
}

#[test]
fn a_refusal_through_the_desktop_says_what_to_do_next_on_its_second_line() {
    let b = Bench::new("next-line");
    let note = b.root.join("n.md");
    std::fs::write(&note, "a note").expect("note");
    let note = note.display().to_string();
    let refused = |next: Option<(String, String)>| Reply::Refused { code: "READ_ONLY".into(), tail: "t".into(), network: false, zh: "此家只读,未写入。".into(), en: "This home is read only; nothing was written.".into(), own: None, landing: None, next };
    for (reply, lines) in [(refused(Some(("请在写入的那台机器上操作。".into(), "Do it on the machine that writes.".into()))), 2), (refused(None), 1)] {
        let bytes = reply.to_bytes().expect("bytes");
        let (closer, _rx) = desktop(&b.place(), move |_| Some(bytes.clone()));
        let (code, out, err) = b.run(&["annotation", "--home", b.home(), "--subject", "0xs", "--note-md", &note], ZH);
        closer.close();
        let out = String::from_utf8_lossy(&out).into_owned();
        assert_eq!(code, 1, "{out}");
        assert_eq!(err.lines().filter(|l| !l.trim().is_empty()).count(), lines, "victim: one told what went wrong and never what to do: {err}");
        if lines == 2 {
            assert!(err.lines().nth(1).is_some_and(|l| l.starts_with('请')), "what to do next: {err}");
        }
    }
}
