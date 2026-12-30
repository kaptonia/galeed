use super::bounded_nodes_cli::{begun, node, run, walk, Heard, Kind};
use galeed::json::Value;
use std::sync::Arc;

fn closed() -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    drop(l);
    url
}

fn broken_tls(_heard: &Arc<Heard>) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = l.local_addr().expect("addr");
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let mut st = st;
            let mut hello = [0u8; 512];
            let _ = st.read(&mut hello);
            let _ = st.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    format!("https://{at}/")
}

fn basis(root: &std::path::Path, me: &str) -> String {
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let p = root.join("basis.json");
    std::fs::write(&p, format!("{{\"chains\":[{{\"chainId\":11155111,\"fromBlock\":{},\"registries\":[\"{reg}\"],\"senders\":[\"{me}\"],\"toBlock\":{}}}]}}", galeed_cli::chain::SEPOLIA_FROM_BLOCK, super::bounded_nodes_cli::HEAD)).unwrap();
    p.to_string_lossy().to_string()
}

fn rows(v: &Value) -> Vec<(String, Value, bool, Value)> {
    v.get("nodeAnswers")
        .and_then(Value::as_arr)
        .map(|a| a.iter().map(|r| (r.get("endpoint").and_then(Value::as_str).unwrap_or_default().to_string(), r.get("chain").cloned().unwrap_or(Value::Null), r.get("compared") == Some(&Value::Bool(true)), r.get("said").cloned().unwrap_or(Value::Null))).collect())
        .unwrap_or_default()
}

fn unread_of(v: &Value) -> Vec<String> {
    v.get("unread").and_then(Value::as_arr).map(|a| a.iter().map(|u| u.get("endpoint").and_then(Value::as_str).unwrap_or_default().to_string()).collect()).unwrap_or_default()
}

fn entry_file(d: &str, id: &str) -> String {
    let want = format!("{}.entry", id.trim_start_matches("0x").to_ascii_lowercase());
    let mut stack = vec![std::path::PathBuf::from(d)];
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == want) {
                return path.to_string_lossy().to_string();
            }
        }
    }
    panic!("the genesis entry file under {d}")
}

fn host(url: &str) -> String {
    galeed_net::sayable(url)
}

#[test]
fn each_node_of_the_table_is_named_by_network_check_and_by_audit() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _kf, me, d, _, mut raw) = begun("t43");
    let heard = Arc::new(Heard::default());
    let (a, b, tls, limited, other) = (node("a", Kind::LogsLast, heard.clone()), node("b", Kind::LogsLast, heard.clone()), broken_tls(&heard), node("limited", Kind::Limited, heard.clone()), node("other", Kind::OtherChain, heard.clone()));
    let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &a, "--rpc", &b, "--rpc", &tls, "--rpc", &limited, "--rpc", &other]);
    raw.push_str(&out);
    assert_eq!(c, 0, "{out}");
    let (c, v, out) = run(&root, &["network-check", "--data", &d, "--root", &me]);
    raw.push_str(&out);
    let got = rows(&v);
    assert_eq!(c, 0, "{out}");
    assert_eq!(got.len(), 5, "one row a node of the table, the whole table asked; victim: one checking a node table with broken nodes in it: {out}");
    for good in [&a, &b] {
        assert!(got.iter().any(|(e, ch, cmp, said)| *e == host(good) && *ch == Value::Int(11_155_111) && *cmp && *said == Value::Null), "{good} answered and stands in the comparison: {out}");
    }
    for bad in [&tls, &limited] {
        assert!(got.iter().any(|(e, ch, cmp, said)| *e == host(bad) && *ch == Value::Null && !*cmp && said.as_str().is_some_and(|w| !w.is_empty())), "{bad} named with its words: {out}");
    }
    assert!(got.iter().any(|(e, _, _, said)| *e == host(&tls) && said.as_str().is_some_and(|w| w.contains("handshake"))), "the node that broke the handshake is waited for and named by its own words, the whole table asked before the answer: {out}");
    assert!(got.iter().any(|(e, ch, cmp, _)| *e == host(&other) && *ch == Value::Int(1) && !*cmp), "the node of another chain says which chain it answered: {out}");
    let b = basis(&root, &me);
    heard.asked.lock().unwrap().clear();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &b]);
    raw.push_str(&out);
    assert_eq!(c, 0, "audit reads the nodes the working folder keeps, no --rpc given; victim: a script that would restate them every time: {out}");
    let unread = unread_of(&v);
    for (alias, bad) in [("rpc-4", &limited), ("rpc-5", &other)] {
        assert!(unread.iter().any(|u| u == alias), "{bad} ({alias}) is in unread though the reading agreed: {unread:?}\n{out}");
    }
    assert!(!unread.iter().any(|u| u == "rpc-1" || u == "rpc-2"), "the two nodes that answered are not: {unread:?}");
    let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--rpc", &other]);
    raw.push_str(&out);
    assert_eq!(c, 0, "{out}");
    let (c, v, out) = run(&root, &["network-check", "--data", &d, "--root", &me]);
    raw.push_str(&out);
    assert_ne!(c, 0, "a table of one node of another chain reads nothing: {out}");
    assert_eq!(rows(&v).iter().map(|(e, ch, cmp, _)| (e.clone(), ch.clone(), *cmp)).collect::<Vec<_>>(), vec![(host(&other), Value::Int(1), false)], "and the refusal says the node answered another chain: {out}");
    walk("t199-t43", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_node_that_reads_no_logs_beside_one_that_does_leaves_the_audit_agreed_and_a_node_cut_off_does_not() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _kf, me, d, _, mut raw) = begun("qi2");
    let heard = Arc::new(Heard::default());
    let (whole, logs_limited) = (node("whole", Kind::Whole, heard.clone()), node("logs-limited", Kind::LogsLimited, heard.clone()));
    let b = basis(&root, &me);
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &b, "--chain", "11155111", "--rpc", &whole, "--rpc", &logs_limited]);
    raw.push_str(&out);
    assert_eq!((c, v.get("sourcing").and_then(Value::as_str)), (0, Some("agreed")), "the logs one node read, the facts both answer: not single-source; victim: an auditor on public nodes that cap their logs: {out}");
    assert_eq!(unread_of(&v), vec!["rpc-2".to_string()], "the node that refused the logs ({logs_limited}) is named: {out}");
    let (c, v, out) = run(&root, &["export-bundle", "--data", &d, "--root", &me, "--basis", &b, "--chain", "11155111", "--rpc", &whole, "--rpc", &logs_limited, "--out", &root.join("bundle").to_string_lossy()]);
    raw.push_str(&out);
    assert_ne!(v.get("token").and_then(Value::as_str), Some("one-witness"), "the exit gate does not refuse it as one witness: {c} {out}");
    let gone = closed();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &b, "--chain", "11155111", "--rpc", &whole, "--rpc", &gone]);
    raw.push_str(&out);
    assert_eq!((c, v.get("sourcing").and_then(Value::as_str)), (0, Some("single-source")), "a node cut off leaves one node: single-source as before: {out}");
    walk("t199-qi2", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_working_folder_that_keeps_its_chain_and_nodes_is_read_by_the_keyless_verbs_without_naming_them() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _kf, me, d, id, mut raw) = begun("t44");
    let heard = Arc::new(Heard::default());
    let (a, b) = (node("a", Kind::Whole, heard.clone()), node("b", Kind::Whole, heard.clone()));
    let bare = root.join("bare-bundle");
    let (c, v, out) = run(&root, &["export-bundle", "--data", &d, "--root", &me, "--out", &bare.to_string_lossy()]);
    raw.push_str(&out);
    assert_ne!(c, 0, "nothing kept, nothing given: refused by name as before: {out}");
    assert_eq!(v.get("why").and_then(Value::as_str), Some("unset"), "{out}");
    let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &a, "--rpc", &b]);
    raw.push_str(&out);
    assert_eq!(c, 0, "{out}");
    let b = basis(&root, &me);
    let (c, v, out) = run(&root, &["export-bundle", "--data", &d, "--root", &me, "--basis", &b, "--out", &root.join("bundle").to_string_lossy()]);
    raw.push_str(&out);
    assert_ne!(v.get("why").and_then(Value::as_str), Some("unset"), "the folder's nodes are read; victim: a script told chain 1 / unset on a Sepolia folder: {c} {out}");
    assert!(heard.asked.lock().unwrap().iter().any(|(n, _, _)| n == "a" || n == "b"), "the kept nodes were asked: {out}");
    let entry = entry_file(&d, &id);
    heard.asked.lock().unwrap().clear();
    let (c, v, out) = run(&root, &["judgment-export", "--data", &d, "--root", &me, "--basis", &b, "--entry", &entry]);
    raw.push_str(&out);
    assert_ne!(c, 2, "judgment-export takes the flags it was given: {out}");
    assert_ne!(v.get("why").and_then(Value::as_str), Some("unset"), "{c} {out}");
    assert!(heard.asked.lock().unwrap().iter().any(|(n, _, _)| n == "a" || n == "b"), "judgment-export asked the kept nodes; victim: one exporting a judgment from a folder that keeps its nodes: {out}");
    let (c2, v2, out2) = run(&root, &["judgment-export", "--data", &d, "--root", &me, "--basis", &b, "--entry", &id]);
    raw.push_str(&out2);
    assert_eq!((c2, v2.get("bytes"), v2.get("entryId")), (c, v.get("bytes"), v.get("entryId")), "the entry named by its id is taken from the ledger, the same as its file; victim: a script that has only the entry id show and venue-rule answered: {out2}");
    let (c, _, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &b]);
    raw.push_str(&out);
    assert_eq!(c, 0, "audit reads the kept nodes without --rpc: {out}");
    walk("t199-t44", &raw);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_log_index_node_given_without_its_chain_is_told_the_shape_wanted() {
    let root = std::env::temp_dir().join(format!("galeed-t45-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let (c, _, out) = run(&root, &["audit", "--data", &root.to_string_lossy(), "--root", "0x1111111111111111111111111111111111111111", "--rpc", "http://127.0.0.1:9/", "--log-index", "https://logs.example/"]);
    assert_eq!(c, 2, "{out}");
    assert!(out.contains("E_ARGS --log-index"), "{out}");
    let said = galeed_cli::out::Said::LogIndexShape.words();
    assert!(out.contains(said.0) || out.contains(said.1), "the line says the shape wanted, <chain id>=<address>; victim: one who left the chain off and was told of a file: {out}");
    assert!(said.0.contains("<链号>=<地址>") && said.1.contains("<chain id>=<address>"), "{said:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_sealed_home_takes_no_log_index_node_on_its_command_line_its_settings_say_them() {
    let root = std::env::temp_dir().join(format!("galeed-t46-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("kept");
    let label = galeed_seal::envelope::label_path(&home);
    std::fs::create_dir_all(label.parent().expect("settings")).unwrap();
    std::fs::write(&label, b"{}").unwrap();
    let ledger = home.join("ledger").display().to_string();
    let (c, _, out) = run(&root, &["anchor", "--ledger", &ledger, "--log-index", "11155111=https://logs.example/"]);
    assert_eq!(c, 2, "{out}");
    assert!(out.contains("E_ARGS --log-index") && out.contains(galeed_cli::out::Said::HomeSettingsSay.words().1), "the only road that sets the home's table before a reading refuses the node given by name, so no node given is dropped unsaid; victim: one who added a node on the command line of a sealed home: {out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_node_that_never_answers_does_not_hold_the_first_command_for_the_transports_half_minute() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _kf, me, _d, _, _) = begun("t89");
    let good = node("good", Kind::Whole, Arc::new(Heard::default()));
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let hung = format!("http://{}/", l.local_addr().expect("addr"));
    std::thread::spawn(move || l.incoming().flatten().collect::<Vec<_>>());
    let from = std::time::Instant::now();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_galeed"))
        .args(["papers-service-of", "--address", &me, "--registry", galeed_cli::chain::REGISTRY, "--chain", "11155111", "--rpc", &good, "--rpc", &hung])
        .current_dir(&root)
        .env(galeed_os::HOME_VAR, &root)
        .output()
        .expect("runs");
    let took = from.elapsed();
    let v = galeed::json::read_open(&out.stdout).unwrap_or(Value::Null);
    assert_eq!((out.status.code(), v.get("sourcing").and_then(Value::as_str)), (Some(0), Some("single-source")), "the node that answers is read: {v:?} {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(unread_of(&v), vec!["rpc-2".to_string()], "the node that does not is named: {v:?}");
    assert!(took < std::time::Duration::from_secs(15), "victim: one with a hung node in the table, whose first command waits half a minute: {took:?}");
    println!("T89 {took:?} {}", galeed::json::canonical_text(&v));
    let _ = std::fs::remove_dir_all(&root);
}
