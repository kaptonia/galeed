use galeed::json::Value;
use galeed_cli::mcptools::TABLE as T;
use galeed_cli::verbs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
#[path = "common/sealed_machine.rs"]
mod sealed_machine;

fn row(verb: &str, homed: bool) -> Vec<&'static str> {
    verbs::accepts(verb, homed).unwrap_or_else(|| panic!("{verb} is a verb"))
}

fn homed(verb: &str) -> bool {
    verbs::HOME.iter().any(|(v, _)| *v == verb)
}

fn placed() {
    let _ = app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(std::env::temp_dir().join(format!("gl-place-{}", std::process::id()))), user_home: None });
    app::desk_port::install();
}

#[test]
fn the_tool_table_names_only_verbs_and_flags_of_the_verb_table() {
    placed();
    let tools: Vec<&str> = verbs::VERBS.iter().copied().filter(|v| galeed_cli::mcp::given(&T, v)).collect();
    for &(verb, withheld) in T.reads {
        let flags = row(verb, false);
        for f in withheld {
            assert!(flags.contains(f), "{verb} withholds --{f}, a flag of its row");
        }
    }
    for v in T.writes_too.iter().chain(T.home_optional).chain(T.sends) {
        assert!(tools.contains(v), "{v} is a tool");
    }
    for v in T.writes_too {
        assert!(T.reads.iter().any(|(r, _)| r == v) && homed(v), "{v} is a read tool the desktop does too");
    }
    for &(verb, flag) in T.as_home {
        assert!(T.reads.iter().any(|(r, _)| *r == verb) && row(verb, false).contains(&flag), "{verb} --{flag}");
    }
    let flags_of = |v: &str| if homed(v) && !T.reads.iter().any(|(r, _)| *r == v) { row(v, true) } else { row(v, false) };
    for &(verb, flag) in T.paths {
        if verb.is_empty() {
            assert!(tools.iter().any(|v| flags_of(v).contains(&flag)), "--{flag} is some tool's");
        } else {
            assert!(tools.contains(&verb) && flags_of(verb).contains(&flag), "{verb} --{flag}");
        }
    }
    for f in T.joined {
        assert!(T.paths.iter().any(|(_, p)| p == f), "--{f} is a path");
    }
    for v in &tools {
        assert!(!(T.told)(v).is_empty(), "{v} says its sentence");
    }
    for v in &tools {
        assert!(!app::cover::sends(v) || T.sends.contains(v), "{v} sends: in the tool table's spending list");
    }
}

fn session(lines: &[&str]) -> (Vec<Value>, i32) {
    let mut child = Command::new(BIN).arg("mcp").env("LANG", "en_US.UTF-8").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("galeed starts");
    let mut input = child.stdin.take().expect("stdin");
    let mut answers = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let mut out = Vec::new();
    for l in lines {
        input.write_all(l.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush()).expect("a line goes in");
        if l.contains("\"method\":\"notifications/") {
            continue;
        }
        let line = answers.next().expect("an answer").expect("a line").replace("\"code\":-", "\"code\":");
        out.push(galeed::json::parse(line.as_bytes()).unwrap_or_else(|t| panic!("a message is one JSON value: {t:?}")));
    }
    drop(input);
    assert!(answers.next().is_none(), "nothing more once the input closed");
    let code = child.wait().expect("galeed ends").code().unwrap_or(-1);
    (out, code)
}

#[test]
fn calls_piped_in_before_the_input_closes_are_each_done_and_answered() {
    let mut child = Command::new(BIN).arg("mcp").env("LANG", "en_US.UTF-8").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("galeed starts");
    let mut input = child.stdin.take().expect("stdin");
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"contract","arguments":{}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"contract","arguments":{}}}"#,
    ] {
        input.write_all(line.as_bytes()).and_then(|_| input.write_all(b"\n")).expect("a line goes in");
    }
    drop(input);
    let out = child.wait_with_output().expect("galeed ends");
    let ids: Vec<Value> = String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| galeed::json::parse(l.as_bytes()).ok()).filter_map(|v| v.member("id").cloned()).collect();
    assert_eq!(ids, [Value::Int(1), Value::Int(2), Value::Int(3)], "every call in the queue is answered before the server ends; victim: a script that pipes its requests and closes, told nothing of calls still queued");
}

fn by_id(out: &[Value], id: u64) -> &Value {
    out.iter().find(|m| m.member("id") == Some(&Value::Int(id))).unwrap_or_else(|| panic!("an answer to {id}"))
}

#[test]
fn a_session_answers_as_the_contract_says() {
    placed();
    let (out, code) = session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"contract","arguments":{}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"verify","arguments":{"entry":"relative/entry.json"}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"key-words","arguments":{}}}"#,
        "not json",
    ]);
    assert_eq!(code, 0, "the input closed: the session ends");
    let init = by_id(&out, 1).member("result").expect("initialize answered");
    assert_eq!(init.member("protocolVersion").and_then(Value::as_str), Some("2025-06-18"));
    assert_eq!(init.member("serverInfo").and_then(|s| s.member("name")).and_then(Value::as_str), Some("galeed"));

    let Some(Value::Arr(tools)) = by_id(&out, 2).member("result").and_then(|r| r.member("tools")) else { panic!("tools/list") };
    let names: Vec<&str> = tools.iter().filter_map(|t| t.member("name").and_then(Value::as_str)).collect();
    let mut want: Vec<&str> = verbs::VERBS.iter().copied().filter(|v| *v != "mcp" && !galeed_cli::verbs_own::at_desk(v) && !T.withheld.contains(v)).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    want.sort_unstable();
    assert_eq!(sorted, want, "the tools are every verb but the rule's three kinds");
    for gone in ["mcp", "key-words", "key-primary", "vault-reseal"] {
        assert!(!names.contains(&gone), "{gone} is no tool");
    }

    let contract = by_id(&out, 3).member("result").expect("contract answered");
    assert_eq!(contract.member("isError"), Some(&Value::Bool(false)));
    let structured = contract.member("structuredContent").expect("structured");
    assert_eq!(structured.member("exit"), Some(&Value::Int(0)));
    let Some(Value::Arr(verbs_listed)) = structured.member("answer").and_then(|a| a.member("verbs")) else { panic!("the contract's verbs") };
    assert!(verbs_listed.iter().any(|v| v.member("name").and_then(Value::as_str) == Some("mcp")), "the contract lists mcp");

    let relative = by_id(&out, 4).member("result").expect("refused as a result");
    assert_eq!(relative.member("isError"), Some(&Value::Bool(true)));
    assert_eq!(relative.member("structuredContent").and_then(|s| s.member("exit")), Some(&Value::Int(2)));
    let Some(Value::Arr(content)) = relative.member("content") else { panic!("content") };
    let text = content[0].member("text").and_then(Value::as_str).unwrap_or_default();
    assert!(text.starts_with("E_ARGS --entry\n"), "named by its flag, never echoed: {text}");

    let unknown = by_id(&out, 5).member("error").expect("an unknown tool is an error");
    assert_eq!(unknown.member("message").and_then(Value::as_str), Some("Unknown tool"));
    let parse = out.iter().find(|m| m.member("id") == Some(&Value::Null)).and_then(|m| m.member("error")).expect("a line that is not JSON");
    assert_eq!(parse.member("message").and_then(Value::as_str), Some("Parse error"));
}

#[test]
fn mcp_given_a_flag_is_misuse() {
    let out = Command::new(BIN).args(["mcp", "--home", "/tmp"]).stdin(Stdio::null()).output().expect("galeed runs");
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[cfg(unix)]
fn session_in(extra: &[&str], home: &std::path::Path, lines: &[&str]) -> Vec<Value> {
    let mut cmd = Command::new(BIN);
    cmd.arg("mcp").args(extra).env(galeed_os::HOME_VAR, home).env("LANG", "en_US.UTF-8").current_dir(home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(pass) = galeed_os::machine::of(&galeed_os::machine::pointer_dir(home)).ok().and_then(|(m, _)| sealed_machine::pass_of(&m)) {
        cmd.env(galeed_seal::credential::PASS_ENV, pass);
    }
    let mut child = cmd.spawn().expect("galeed starts");
    let mut input = child.stdin.take().expect("stdin");
    let mut answers = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let mut out = Vec::new();
    for l in lines {
        input.write_all(l.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush()).expect("a line goes in");
        if l.contains("\"method\":\"notifications/") {
            continue;
        }
        let line = answers.next().expect("an answer").expect("a line").replace("\"code\":-", "\"code\":");
        out.push(galeed::json::parse(line.as_bytes()).unwrap_or_else(|t| panic!("one JSON value: {t:?}")));
    }
    drop(input);
    let _ = child.wait();
    out
}

#[cfg(unix)]
fn signers(data: &std::path::Path, root: &str) -> Vec<String> {
    let Some(dir) = galeed_store::places::ledger_dir(data, root) else { return Vec::new() };
    galeed_store::local::pile(&dir).map(|p| p.items.iter().filter_map(|b| galeed::entry::check(b).ok().map(|e| e.author)).collect()).unwrap_or_default()
}



#[test]
#[cfg(unix)]
fn the_key_road_goes_before_the_credential_and_the_desktop() {
    placed();
    let root = std::env::temp_dir().join(format!("gd-mcp-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("h");
    std::fs::create_dir_all(&home).unwrap();
    let (machine, _) = galeed_os::machine::of(&galeed_os::machine::pointer_dir(&home)).expect("the machine folder");
    let judge = sealed_machine::sealed_machine(&machine, sealed_machine::WORDS, &["judge"], 1_700_000_000).remove(0);
    let key_file = root.join("key.txt");
    std::fs::write(&key_file, "5a".repeat(32)).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let keyed = galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(&[0x5au8; 32]).unwrap().address());
    let statement = root.join("statement.md");
    std::fs::write(&statement, "A seat.\n").unwrap();
    let note = root.join("note.md");
    std::fs::write(&note, "A note.\n").unwrap();
    let plain = root.join("plain");
    let run = |args: &[&str]| {
        let mut c = Command::new(BIN);
        c.args(args).env(galeed_os::HOME_VAR, &home).current_dir(&home);
        sealed_machine::with_pass(&mut c, &home, args);
        c.output().unwrap()
    };
    let (p, k, st, m) = (plain.display().to_string(), key_file.display().to_string(), statement.display().to_string(), machine.display().to_string());
    let made = run(&["init", "--data", &p, "--key-file", &k, "--statement", &st]);
    assert!(made.status.success(), "the plain folder's ledger: {}", String::from_utf8_lossy(&made.stdout));
    let made = run(&["init", "--data", &m, "--vault", &m, "--as", &judge, "--statement", &st]);
    assert!(made.status.success(), "the vault's ledger: {}", String::from_utf8_lossy(&made.stdout));
    let call = |home_arg: &str, seat: &str| {
        let seat = if seat.is_empty() { String::new() } else { format!(r#","as":"{seat}""#) };
        format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"annotation","arguments":{{"home":"{home_arg}","note-md":"{}"{seat}}}}}}}"#, note.display())
    };
    let lines = |home_arg: &str, seat: &str| vec![r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#.to_string(), r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(), call(home_arg, seat)];
    let exit_of = |out: &[Value]| by_id(out, 2).member("result").and_then(|r| r.member("structuredContent")).and_then(|s| s.member("exit")).cloned();
    let ask = |extra: &[&str], home_arg: &str, seat: &str| {
        let l = lines(home_arg, seat);
        let refs: Vec<&str> = l.iter().map(String::as_str).collect();
        session_in(extra, &home, &refs)
    };
    let before = signers(&plain, &keyed).len();
    let out = ask(&["--key-file", &k], &p, "");
    assert_eq!(exit_of(&out), Some(Value::Int(0)), "{out:?}");
    assert_eq!(signers(&plain, &keyed).len(), before + 1, "one more entry in the folder named");
    assert!(signers(&plain, &keyed).iter().all(|s| s.eq_ignore_ascii_case(&keyed)), "signed by the key file's key");
    sealed_machine::without_credential(&machine);
    let out = ask(&["--key-file", &k], &p, "");
    assert_eq!(exit_of(&out), Some(Value::Int(0)), "{out:?}");
    assert_eq!(signers(&plain, &keyed).len(), before + 2, "the key road goes before the desktop");
    let out = ask(&[], &m, "");
    let answer = |out: &[Value]| by_id(out, 2).member("result").and_then(|r| r.member("structuredContent")).and_then(|s| s.member("answer")).cloned().unwrap_or(Value::Null);
    let said = answer(&out);
    println!("### the desktop's way, none open: {}", galeed::json::canonical_text(&said));
    assert_eq!(said.get("reason").and_then(Value::as_str), Some("E_DESKTOP"), "through the desktop: {out:?}");
    sealed_machine::credential_for(&machine, 1_700_000_000);
    let out = ask(&[], &m, &judge);
    let made = answer(&out);
    println!("### the credential's way: {}", galeed::json::canonical_text(&made));
    assert_eq!(exit_of(&out), Some(Value::Int(0)), "the credential's way: {out:?}");
    assert!(made.get("entry_id").and_then(Value::as_str).is_some_and(|e| e.len() == 66), "an entry written with the vault's key: {made:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_mcp_paths_are_the_doors_and_the_tool_sentences_name_only_tools() {
    placed();
    let (out, _) = session(&[r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#]);
    let Some(Value::Arr(tools)) = by_id(&out, 2).member("result").and_then(|r| r.member("tools")) else { panic!("tools/list") };
    let mut off = Vec::new();
    let mut names = Vec::new();
    for t in tools {
        let name = t.member("name").and_then(Value::as_str).unwrap_or_default().to_string();
        let Some(Value::Obj(props)) = t.member("inputSchema").and_then(|s| s.member("properties")) else { continue };
        for (p, _) in props {
            let Some(k) = galeed_cli::desk_own::kind(&name, p) else { continue };
            let door = matches!(k, galeed_glue::doorverbs::Flag::File | galeed_glue::doorverbs::Flag::Place | galeed_glue::doorverbs::Flag::Out);
            let mcp = T.paths.iter().any(|(v, f)| f == p && (v.is_empty() || *v == name));
            if door != mcp {
                off.push(format!("{name} --{p}: door {door}, mcp {mcp}"));
            }
        }
        names.push(name);
    }
    assert!(off.is_empty(), "the MCP's paths are the door's:\n{}", off.join("\n"));
    let src = include_str!("../../galeed-cli/src/mcptools.rs");
    let told = &src[src.find("fn told(").unwrap()..];
    let told = &told[..told.find("\n}\n").unwrap()];
    for l in told.lines().map(str::trim).filter(|l| l.starts_with('"')) {
        let tool = l[1..].split('"').next().unwrap_or_default();
        assert!(names.iter().any(|n| n == tool), "told names a tool: {tool}");
    }
}

#[test]
fn a_parameter_says_it_takes_a_path_exactly_where_a_relative_path_is_refused() {
    placed();
    let list = galeed_cli::mcp::listed(&T);
    let tools = list.member("tools").and_then(Value::as_arr).expect("tools");
    let mut described = 0;
    for tool in tools {
        let name = tool.member("name").and_then(Value::as_str).expect("a name");
        let Some(Value::Obj(props)) = tool.member("inputSchema").and_then(|s| s.member("properties")) else { panic!("properties of {name}") };
        for (param, schema) in props {
            let given = if schema.member("type").and_then(Value::as_str) == Some("array") { Value::Arr(vec![Value::Str("relative".into())]) } else { Value::Str("relative".into()) };
            let mut call = vec![(param.clone(), given)];
            let home_needed = tool.member("inputSchema").and_then(|s| s.member("required")).and_then(Value::as_arr).is_some_and(|r| r.iter().any(|x| x.as_str() == Some("home")));
            if param != "home" && home_needed {
                call.insert(0, ("home".to_string(), Value::Str(if cfg!(windows) { r"C:\h" } else { "/h" }.into())));
            }
            let refused = matches!(galeed_cli::mcp::argv_of(&T, name, &call, false), Some(Err(e)) if e.contains(galeed_cli::out::Said::McpAbsolute.text()));
            let said = schema.member("description").and_then(Value::as_str);
            let path_said = said.is_some_and(|x| x.contains("本机上的绝对路径") || x.to_lowercase().contains("absolute path"));
            assert_eq!(path_said, refused, "{name} {param}: {schema:?}");
            let says = galeed_cli::flagsays::says(name, param);
            assert_eq!(says.map(|(k, _, _)| k == verbs::Takes::Path), Some(refused), "{name} {param}: the flag table says so too");
            assert!(says.is_some_and(|(_, zh, en)| !zh.is_empty() && !en.is_empty()), "{name} {param} says what it is in both languages");
            described += usize::from(path_said);
            let mut kept: Vec<&String> = match schema {
                Value::Obj(m) => m.iter().map(|(k, _)| k).filter(|k| !["description", "enum"].contains(&k.as_str())).collect(),
                _ => Vec::new(),
            };
            kept.sort();
            assert!(kept == ["type"] || kept == ["items", "type"], "{name} {param}: one type, or a list of one");
        }
    }
    assert!(described > 0, "some parameter takes a path");
}

#[test]
fn the_rule_withholds_only_its_three_kinds_and_no_tool_takes_a_key_as_text() {
    placed();
    for v in galeed_cli::verbs_own::AT_DESK.iter().chain(T.withheld) {
        assert!(verbs::VERBS.contains(v), "{v} is a verb");
    }
    assert!(verbs::VERBS.contains(&"mcp"));
    let list = galeed_cli::mcp::listed(&T);
    let tools = list.member("tools").and_then(Value::as_arr).expect("tools");
    let secret = ["key", "mnemonic", "passphrase", "password", "passcode", "secret", "pin"];
    let mut seen = 0;
    for tool in tools {
        let name = tool.member("name").and_then(Value::as_str).expect("a name");
        let Some(Value::Obj(props)) = tool.member("inputSchema").and_then(|s| s.member("properties")) else { continue };
        for (param, _) in props {
            if secret.iter().any(|w| param.split('-').any(|p| p == *w)) {
                seen += 1;
                assert!(param.ends_with("-file") || param.ends_with("-out"), "{name} --{param}: a key comes only as a file's path");
            }
        }
    }
    assert!(seen > 0, "some tool takes a key file");
}
