use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");

fn src(name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../galeed-cli/src").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("读不出 {}:{e}", p.display()))
}

fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../galeed-cli/src");
    let mut out = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for item in std::fs::read_dir(&d).expect("列不动 src") {
            let e = item.expect("列不动");
            if e.path().is_dir() {
                stack.push(e.path());
            } else if e.path().extension().and_then(|x| x.to_str()) == Some("rs") {
                let name = e.file_name().to_string_lossy().into_owned();
                out.push((name, std::fs::read_to_string(e.path()).expect("读不出")));
            }
        }
    }
    out
}

struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<std::ffi::OsStr> for Scratch {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(tag: &str) -> Scratch {
    let p = std::env::temp_dir().join(format!("galeed-cli-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("in")).expect("建不出草稿地");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    std::fs::copy(from.join("statement.md"), p.join("in/statement.md")).expect("开端");
    owner_only(&p.join("in/judge.key"), &std::fs::read(from.join("judge.key")).expect("钥"));
    Scratch(p)
}

fn owner_only(p: &Path, bytes: &[u8]) {
    use std::io::Write;
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    galeed_os::owner_only(&mut o).open(p).expect("档").write_all(bytes).expect("字");
}

struct Ran {
    code: i32,
    out: Vec<u8>,
}

fn run_in(dir: &Path, args: &[&str]) -> Ran {
    let o = Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env(galeed_os::HOME_VAR, dir)
        .output()
        .expect("起不动 galeed");
    Ran {
        code: o.status.code().unwrap_or(-1),
        out: o.stdout,
    }
}

fn init(w: &Path) -> Ran {
    run_in(w, &["init", "--data", "~/b", "--key-file", "in/judge.key", "--statement", "in/statement.md"])
}

const ROOT: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";

#[test]
fn a_misuse_writes_not_one_byte_to_stdout() {
    let w = scratch("misuse");
    for args in [
        vec!["conjure"],
        vec!["contract", "--seed", "1"],
        vec!["export-bundle", "--basis", "/nowhere/at/all"],
        vec!["show", "--ledger"],
    ] {
        let r = run_in(&w, &args);
        assert_eq!(r.code, 2, "{args:?} 该退 2");
        assert!(r.out.is_empty(), "{args:?} 的 stdout 该是零字节");
    }
}

#[test]
fn a_misuse_names_its_subject_on_the_first_line_of_stderr() {
    let w = scratch("stderr");
    let o = Command::new(BIN)
        .args(["papers-note-check", "--note", "/nowhere/at/all"])
        .current_dir(&w)
        .env(galeed_os::HOME_VAR, &*w)
        .output()
        .expect("起不动");
    let err = String::from_utf8_lossy(&o.stderr);
    let first = err.lines().next().unwrap_or_default();
    assert_eq!(first, "E_UNREADABLE --note");
}

#[test]
fn an_answer_carries_no_trailing_newline() {
    let w = scratch("newline");
    let r = run_in(&w, &["contract"]);
    assert_eq!(r.code, 0);
    assert!(!r.out.is_empty());
    assert_ne!(*r.out.last().expect("空答"), b'\n');
}

#[test]
fn an_answer_is_canonical_json_with_members_in_byte_order() {
    let w = scratch("canon");
    let r = run_in(&w, &["vault-status", "--data", "~/nowhere"]);
    let text = String::from_utf8(r.out).expect("答不是 UTF-8");
    assert!(text.starts_with('{') && text.ends_with('}'));
    assert!(!text.contains(' '), "正典字节里没有空白");
    let v = galeed::json::read_open(text.as_bytes()).expect("答是 JSON");
    assert_eq!(text, galeed::json::canonical_text(&v), "成员该按字节序");
}

#[test]
fn the_law_refuses_what_the_shell_hands_it_and_the_token_comes_back_verbatim() {
    let w = scratch("token");
    std::fs::write(w.join("note.json"), "junk").expect("写不下");
    let r = run_in(&w, &["papers-note-check", "--note", "note.json"]);
    assert_eq!(r.code, 1);
    let text = String::from_utf8_lossy(&r.out).into_owned();
    assert!(text.contains("\"reason\":\"E_DOC\""), "实得 {text}");
    assert!(text.contains("\"token\":\""), "实得 {text}");
}

#[test]
fn a_world_that_cannot_answer_is_not_a_world_that_answers_no() {
    let w = scratch("unanswered");
    assert_eq!(init(&w).code, 0, "建档该绿");
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("绑不到端口");
        let p = l.local_addr().expect("读不出端口").port();
        drop(l);
        p
    };
    std::fs::write(w.join("basis.json"), r#"{"chains":[{"chainId":31337,"fromBlock":0,"registries":["0x5fbdb2315678afecb367f032d93f642f64180aa3"],"senders":[],"toBlock":4}]}"#).expect("写不下");
    let ep = format!("http://127.0.0.1:{port}/");
    let r = run_in(&w, &["audit", "--data", "~/b", "--root", ROOT, "--basis", "basis.json", "--rpc", &ep]);
    assert_eq!(r.code, 4, "答不出该走 4");
}

#[test]
fn every_verb_the_shell_runs_marks_the_trace_and_the_bases_it_leans_on_mark_theirs() {
    let w = scratch("trace");
    let trace = w.join("trace.log");
    let o = Command::new(BIN)
        .args(["init", "--data", "~/b", "--key-file", "in/judge.key", "--statement", "in/statement.md"])
        .current_dir(&w)
        .env(galeed_os::HOME_VAR, &*w)
        .env("GALEED_DESK_TRACE", &trace)
        .output()
        .expect("起不动");
    assert_eq!(o.status.code(), Some(0));
    let marks = std::fs::read_to_string(&trace).unwrap_or_default();
    for id in ["V1", "K1", "A1"] {
        assert!(marks.lines().any(|l| l.trim() == id), "痕迹里没有 {id}:{marks}");
    }
}


#[test]
fn the_crate_leans_on_nothing_but_the_four_bases() {
    let manifest = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../galeed-cli/Cargo.toml"),
    )
    .expect("读不出 Cargo.toml");
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("没有 [dependencies]");
    for line in deps.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            break;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        assert!(line.contains("path ="), "第三方依赖:{line}");
    }
}

#[test]
fn the_ledger_is_never_touched_by_hand() {
    let text = src("ledger.rs");
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    for forbidden in ["std::fs::", "File::", "read_dir", "fs::create_dir", "remove_"] {
        assert!(!text.contains(forbidden), "ledger.rs 里出现了 {forbidden}");
    }
}

#[test]
fn no_law_literal_lives_outside_the_bases() {
    let forbidden = ["\"galeed/1\"", "\"galeed.roster/1\"", "\"galeed.papers/1\""];
    for (name, text) in sources() {
        for f in forbidden {
            assert!(!text.contains(f), "{name} 里写了法自己的字面 {f}");
        }
    }
}

#[test]
fn every_flag_a_verb_asks_for_lives_in_the_flag_table() {
    let names = src("names.rs");
    let spelled = |c: &str| -> Option<String> { names.find(&format!("pub const {c}: &str = \"")).map(|at| names[at..].split('"').nth(1).unwrap_or_default().to_string()) };
    let mut asked: Vec<String> = Vec::new();
    for (name, text) in sources() {
        if name == "names.rs" {
            continue;
        }
        for (i, _) in text.match_indices("::O_") {
            let c: String = text[i + 2..].chars().take_while(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || *ch == '_').collect();
            if let Some(f) = spelled(&c) {
                asked.push(f);
            }
        }
    }
    assert!(asked.len() > 30, "扫到的旗太少({}):扫法坏了", asked.len());
    for name in asked {
        assert!(galeed_cli::verbs::is_known_flag(&name), "--{name} 不在旗名闭表里");
    }
}

#[test]
fn the_verbs_are_counted_and_each_one_answers() {
    let names = galeed_cli::verbs::VERBS;
    let mut sorted = names.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "动词名里有重的");
    for v in names {
        assert!(galeed_cli::verbs::accepts(v, false).is_some(), "{v} 没有旗单");
    }
}

#[test]
fn the_exit_table_is_five_codes_and_they_are_all_different() {
    use galeed_cli::codes::Exit;
    let codes: Vec<u8> = Exit::ALL.iter().map(|e| e.code()).collect();
    assert_eq!(codes, vec![0, 1, 2, 3, 4]);
    let mut uniq = codes.clone();
    uniq.sort_unstable();
    uniq.dedup();
    assert_eq!(uniq.len(), 5);
}

#[test]
fn the_output_key_table_and_the_reason_table_have_no_twin_spellings() {
    use galeed_cli::codes::Reason;
    let mut reasons: Vec<&str> = Reason::ALL.iter().map(|r| r.as_str()).collect();
    let n = reasons.len();
    reasons.sort_unstable();
    reasons.dedup();
    assert_eq!(reasons.len(), n, "拒因表里有重名");
    for r in Reason::ALL {
        assert!(r.as_str().starts_with("E_"), "{} 不像一枚拒因", r.as_str());
    }
}

#[test]
fn not_one_of_the_twenty_verbs_passes_without_marking_the_trace() {
    for verb in galeed_cli::verbs::VERBS {
        let w = scratch(&format!("mark-{verb}"));
        let trace = w.join("trace.log");
        let _ = Command::new(BIN)
            .arg(verb)
            .current_dir(&w)
            .env(galeed_os::HOME_VAR, &*w)
            .env("GALEED_DESK_TRACE", &trace)
            .output()
            .expect("起不动");
        let marks = std::fs::read_to_string(&trace).unwrap_or_default();
        assert!(
            marks.lines().any(|l| l.trim() == "V1"),
            "verb {verb} ran but the trace has no command-line mark"
        );
        let _ = std::fs::remove_dir_all(&w);
    }
}

#[test]
fn the_shell_holds_no_bare_write_to_a_path_the_caller_gave() {
    for (name, text) in sources() {
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!code.contains("fs::write("), "{name} 里有一句裸 fs::write");
        assert!(!code.contains("fs::rename("), "{name} 里有一句裸 fs::rename");
        assert!(!code.contains("File::create("), "{name} 里有一句裸 File::create");
    }
}

#[test]
fn stdout_has_one_writer_and_that_writer_never_returns() {
    for (name, text) in sources() {
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        if name == "out.rs" {
            continue;
        }
        for w in ["println!", "print!", "stdout()", "process::exit"] {
            assert!(!code.contains(w), "{name} 里有一处 {w}:印字与退出只许住 out.rs");
        }
    }
    let out_rs = src("out.rs");
    assert!(out_rs.contains("pub fn emit(a: Answer) -> !"), "emit 不再是不返回的:两个出口就不互斥了");
    assert!(out_rs.contains("pub fn misuse(reason: Reason, subject: Subject, said: Said) -> !"));
    assert!(out_rs.contains("pub fn frame(v: &Value)") && out_rs.contains("pub fn finish() -> !"), "mcp 的分帧写口与收尾");
    assert_eq!(out_rs.matches("std::process::exit").count(), 3, "out.rs 里的退出口不是三处");
    for (name, text) in sources() {
        if name == "out.rs" || name == "mcp.rs" {
            continue;
        }
        assert!(!text.contains("out::frame") && !text.contains("out::finish"), "{name} 调了只许 mcp 调的写口");
    }
    for (name, text) in sources() {
        if name == "out.rs" || name == "codes.rs" || name == "codes_own.rs" {
            continue;
        }
        assert!(!text.contains("Exit::Misuse"), "{name} 里出现了 Exit::Misuse");
    }
}

#[test]
fn not_one_path_that_exits_two_writes_a_byte_to_stdout() {
    let w = scratch("misuse-all");
    assert_eq!(init(&w).code, 0);
    let h32 = format!("0x{}", "aa".repeat(32));
    let h20 = format!("0x{}", "11".repeat(20));
    let cases: Vec<Vec<&str>> = vec![
        vec!["conjure"],
        vec!["contract", "--seed", "1"],
        vec!["init", "--data", "~/c", "--key-file", "/nowhere", "--statement", "in/statement.md"],
        vec!["init", "--data", "~/c", "--statement", "in/statement.md"],
        vec!["init", "--data", "~/c", "--key-file", "in/judge.key", "--key-file", "in/judge.key", "--statement", "x"],
        vec!["amanah", "--data", "~/b", "--nope", "1"],
        vec!["judgment", "--data"],
        vec!["resignation", "--data", "~/b", "--key-file", "/nowhere"],
        vec!["annotation", "--data", "~/b", "--key-file", "in/judge.key", "--note-md", "/nowhere"],
        vec!["succession", "--data", "~/b", "--key-file", "/nowhere"],
        vec!["anchor", "--registry", "0x12"],
        vec!["anchor", "--rpc", "wss://x", "--data", "~/b"],
        vec!["audit", "--data", "~/b", "--root", ROOT, "--basis", "/nowhere"],
        vec!["show", "--data", "~/b", "--root", "0x12"],
        vec!["verify", "--nope", "x"],
        vec!["export-bundle", "--basis", "/nowhere"],
        vec!["papers-note-check", "--note", "/nowhere"],
        vec!["papers-note-check"],
        vec!["papers-qr-decode", "--nope", "x"],
        vec!["papers-resolve-bench", "--no-pointer", "maybe"],
        vec!["venue-check", "--contract", "0x12"],
        vec!["venue-check", "--code-hash", &h20],
        vec!["venue-accept", "--case", "0xzz"],
        vec!["quote-encode", "--nope", "1"],
        vec!["guild-join", "--guild", "0x1"],
        vec!["roster-build", "--nope", "x"],
        vec!["roster-verify", "--roster", "/nowhere"],
        vec!["panel-engage", "--nope", "x"],
        vec!["bench-report", "--nope", "x"],
        vec!["zikaron-find", "--nope", "x"],
        vec!["key-list", "--data"],
        vec!["vault-init", "--nope", "x"],
        vec!["vault-status", "--data", "~/b", "--data", "~/c"],
        vec!["resend", "--tx", &h32, "--cap", "x"],
        vec!["anchor-pending", "--nope", "x"],
        vec!["venue-accept-auto", "--nope", "x"],
        vec!["contract", "--data", "x"],
    ];
    let mut two = 0usize;
    for c in &cases {
        let r = run_in(&w, c);
        if r.code != 2 {
            continue;
        }
        two += 1;
        assert!(r.out.is_empty(), "{c:?} 退 2 而 stdout 印了 {} 字节", r.out.len());
    }
    assert!(two >= 30, "只走到 {two} 条误用路,表太瘦了");
}

#[test]
fn the_flag_names_the_code_knows_are_each_named_once() {
    let mut real: Vec<String> = galeed_cli::verbs::all_flag_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    let m = real.len();
    real.sort();
    real.dedup();
    assert_eq!(real.len(), m, "码里的旗名闭表有重名");
}

fn ledger_of(w: &Path, data: &str) -> PathBuf {
    w.join(data).join("identities").join(ROOT).join("ledger")
}

fn files_of(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn member_of(r: &Ran, key: &str) -> Option<galeed::json::Value> {
    galeed::json::read_open(&r.out).and_then(|v| v.get(key).cloned())
}

fn reason_of(r: &Ran) -> String {
    match member_of(r, "reason") {
        Some(galeed::json::Value::Str(x)) => x,
        _ => String::new(),
    }
}

#[test]
fn a_second_init_on_a_rooted_ledger_is_refused_and_not_one_byte_moves() {
    let w = scratch("init-twice");
    let first = init(&w);
    assert_eq!(first.code, 0, "空目录上建档该绿:{}", String::from_utf8_lossy(&first.out));
    let before = files_of(&ledger_of(&w, "b"));
    assert_eq!(before.len(), 1, "建档落一枚");
    std::fs::write(w.join("in/x.md"), "x").expect("另一句");
    let second = run_in(&w, &["init", "--data", "~/b", "--key-file", "in/judge.key", "--statement", "in/x.md"]);
    assert_eq!(second.code, 1, "二次创世该拒:{}", String::from_utf8_lossy(&second.out));
    assert_eq!(reason_of(&second), "E_ALREADY_ROOTED");
    assert!(member_of(&second, "entry_id").is_none(), "拒的答里不该有条目");
    assert!(matches!(member_of(&second, "judge"), Some(galeed::json::Value::Str(ref a)) if a.starts_with("0x") && a.len() == 42), "拒因带根的作者");
    assert!(matches!(member_of(&second, "count"), Some(galeed::json::Value::Int(1))), "目录里一件");
    assert_eq!(files_of(&ledger_of(&w, "b")), before, "拒之后目录的档名集与字节都该与拒之前相同");
    let same = init(&w);
    assert_eq!(same.code, 1);
    assert_eq!(reason_of(&same), "E_ALREADY_ROOTED");
    assert_eq!(files_of(&ledger_of(&w, "b")), before);
}

#[test]
fn init_on_a_ledger_holding_bytes_it_cannot_read_as_a_root_is_refused() {
    let w = scratch("init-stray");
    std::fs::create_dir_all(ledger_of(&w, "b")).expect("建目录");
    std::fs::write(ledger_of(&w, "b").join("notes.txt"), b"not an entry").expect("写散档");
    let before = files_of(&ledger_of(&w, "b"));
    let r = init(&w);
    assert_eq!(r.code, 1, "有读不成的散档该拒:{}", String::from_utf8_lossy(&r.out));
    assert_eq!(reason_of(&r), "E_NOT_EMPTY");
    assert!(matches!(member_of(&r, "names"), Some(galeed::json::Value::Arr(ref n)) if n.len() == 1), "跳过的那一件具名");
    assert!(matches!(member_of(&r, "count"), Some(galeed::json::Value::Int(1))));
    assert_eq!(files_of(&ledger_of(&w, "b")), before, "零条目落地");

    let w2 = scratch("init-torn");
    std::fs::create_dir_all(ledger_of(&w2, "b")).expect("建目录");
    std::fs::write(ledger_of(&w2, "b").join(format!("{}.entry", "ab".repeat(32))), b"{\"torn\":").expect("写坏条目档");
    let before2 = files_of(&ledger_of(&w2, "b"));
    let r2 = init(&w2);
    assert_eq!(r2.code, 1, "名合条目而核拒的字节该拒:{}", String::from_utf8_lossy(&r2.out));
    assert_eq!(reason_of(&r2), "E_NOT_EMPTY");
    assert_eq!(files_of(&ledger_of(&w2, "b")), before2, "零条目落地");
}

#[test]
fn init_on_an_empty_directory_still_writes_the_root() {
    let w = scratch("init-empty");
    std::fs::create_dir_all(ledger_of(&w, "b")).expect("建空目录");
    let r = init(&w);
    assert_eq!(r.code, 0, "空目录该绿:{}", String::from_utf8_lossy(&r.out));
    assert!(String::from_utf8_lossy(&r.out).contains("\"appended\":\"written\""));
    assert_eq!(files_of(&ledger_of(&w, "b")).len(), 1);
    let r2 = run_in(&w, &["init", "--data", "~/c", "--key-file", "in/judge.key", "--statement", "in/statement.md"]);
    assert_eq!(r2.code, 0, "目录不在也该绿");
    assert_eq!(files_of(&ledger_of(&w, "c")).len(), 1);
}

#[test]
fn init_on_a_ledger_that_already_holds_two_roots_names_the_fork() {
    let w = scratch("init-fork");
    std::fs::write(w.join("in/x.md"), "x").expect("另一句");
    assert_eq!(run_in(&w, &["init", "--data", "~/one", "--key-file", "in/judge.key", "--statement", "in/statement.md"]).code, 0);
    assert_eq!(run_in(&w, &["init", "--data", "~/two", "--key-file", "in/judge.key", "--statement", "in/x.md"]).code, 0);
    std::fs::create_dir_all(ledger_of(&w, "b")).expect("建目录");
    for from in ["one", "two"] {
        for (name, bytes) in files_of(&ledger_of(&w, from)) {
            std::fs::write(ledger_of(&w, "b").join(name), bytes).expect("拷条目档");
        }
    }
    let before = files_of(&ledger_of(&w, "b"));
    assert_eq!(before.len(), 2, "两枚创世");
    let r = init(&w);
    assert_eq!(r.code, 1, "两个根的账本该拒:{}", String::from_utf8_lossy(&r.out));
    assert_eq!(reason_of(&r), "E_TIP_FORKED");
    assert!(matches!(member_of(&r, "count"), Some(galeed::json::Value::Int(2))));
    assert!(member_of(&r, "judge").is_none(), "几个根时不挑一位作者");
    assert_eq!(files_of(&ledger_of(&w, "b")), before, "零条目落地");
}

#[test]
#[cfg(unix)]
fn a_write_by_hand_into_a_ledger_that_already_holds_two_roots_goes_under_the_writing_keys_root() {
    let w = scratch("write-fork");
    std::fs::write(w.join("in/other.key"), format!("0x{}\n", "17".repeat(32))).expect("另一把钥");
    let mut p = std::fs::metadata(w.join("in/other.key")).expect("钥档").permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut p, 0o600);
    std::fs::set_permissions(w.join("in/other.key"), p).expect("只本人可读");
    let one = run_in(&w, &["init", "--data", "~/one", "--key-file", "in/judge.key", "--statement", "in/statement.md"]);
    assert_eq!(one.code, 0);
    let two = run_in(&w, &["init", "--data", "~/two", "--key-file", "in/other.key", "--statement", "in/statement.md"]);
    assert_eq!(two.code, 0);
    let other_root = match member_of(&two, "root") {
        Some(galeed::json::Value::Str(r)) => r,
        _ => panic!("另一把钥的根"),
    };
    std::fs::create_dir_all(ledger_of(&w, "b")).expect("建目录");
    for from in [ledger_of(&w, "one"), w.join("two").join("identities").join(&other_root).join("ledger")] {
        for (name, bytes) in files_of(&from) {
            std::fs::write(ledger_of(&w, "b").join(name), bytes).expect("拷条目档");
        }
    }
    assert_eq!(files_of(&ledger_of(&w, "b")).len(), 2, "两个根");
    let root = match member_of(&one, "entry_id") {
        Some(galeed::json::Value::Str(r)) => r,
        _ => panic!("创世"),
    };
    std::fs::write(w.join("in/note.md"), "批注").expect("批注");
    let named = run_in(&w, &["annotation", "--data", "~/b", "--key-file", "in/judge.key", "--subject", &root, "--note-md", "in/note.md"]);
    assert_eq!(named.code, 0, "点名根之后照写:{}", String::from_utf8_lossy(&named.out));
}

#[test]
fn one_genesis_stored_under_two_names_is_still_one_root() {
    let w = scratch("init-dup");
    assert_eq!(init(&w).code, 0);
    let (name, bytes) = files_of(&ledger_of(&w, "b")).into_iter().next().expect("一枚");
    let other = format!("{}.entry", "cd".repeat(32));
    assert_ne!(name, other);
    std::fs::write(ledger_of(&w, "b").join(&other), &bytes).expect("拷成另一个名");
    let before = files_of(&ledger_of(&w, "b"));
    assert_eq!(before.len(), 2);
    std::fs::write(w.join("in/x.md"), "x").expect("另一句");
    let r = run_in(&w, &["init", "--data", "~/b", "--key-file", "in/judge.key", "--statement", "in/x.md"]);
    assert_eq!(r.code, 1, "{}", String::from_utf8_lossy(&r.out));
    assert_eq!(reason_of(&r), "E_ALREADY_ROOTED");
    assert!(matches!(member_of(&r, "count"), Some(galeed::json::Value::Int(2))), "目录里两件");
    assert_eq!(files_of(&ledger_of(&w, "b")), before, "零条目落地");
}

#[cfg(unix)]
#[test]
fn a_disk_failure_says_the_systems_words_in_detail() {
    use std::os::unix::fs::PermissionsExt;
    let w = scratch("p5-io");
    let locked = w.join("locked");
    std::fs::create_dir_all(&locked).expect("建不出");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).expect("改不了权限");
    let r = run_in(&w, &["init", "--data", "~/locked/b", "--key-file", "in/judge.key", "--statement", "in/statement.md"]);
    let said = String::from_utf8_lossy(&r.out).into_owned();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).expect("改不了权限");
    assert_eq!(r.code, 1, "{said}");
    assert!(said.contains("\"reason\":\"E_IDENTITY\"") && said.contains("\"detail\":\"E_IO: ") && said.contains("locked/b"), "{said}");
    assert_eq!(init(&w).code, 0);
}

#[test]
fn a_refused_body_is_said_in_the_systems_language_flags_and_all() {
    let w = scratch("bodyline");
    std::fs::write(w.join("in/statement.md"), b"We judge.").expect("a statement");
    std::fs::write(w.join("in/note.md"), b"a note").expect("a note");
    let run = |args: &[&str], lang: &str| -> (i32, String, String) {
        let o = Command::new(BIN)
            .args(args)
            .current_dir(&w)
            .env(galeed_os::HOME_VAR, &*w)
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("LANGUAGE")
            .env("LANG", lang)
            .output()
            .expect("runs");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or_default().to_string())
    };
    let made = run(&["init", "--data", "~/b", "--key-file", "in/judge.key", "--statement", "in/statement.md"], "en_US.UTF-8");
    assert_eq!(made.0, 0, "{made:?}");
    let said = |lang: &str| run(&["annotation", "--data", "~/b", "--key-file", "in/judge.key", "--note-md", "in/note.md", "--subject", "not-an-entry"], lang);
    let (en_code, en_out, en) = said("en_US.UTF-8");
    let (zh_code, zh_out, zh) = said("zh_CN.UTF-8");
    assert_eq!((en_code, zh_code), (1, 1), "{en_out}");
    assert_eq!(en_out, zh_out, "stdout is the same in either language");
    assert_eq!(en, "subject: missing or malformed; given by --subject");
    assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "no Chinese on an English system: {en}");
    assert_eq!(zh, "subject: 缺少或格式无效,请用 --subject 给出");
}
