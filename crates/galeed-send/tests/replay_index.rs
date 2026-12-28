use galeed_chain::json::Value;

#[test]
fn a_log_index_node_on_a_replayed_run_is_read_from_the_tape_and_never_dialled() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    l.set_nonblocking(true).expect("nonblocking");
    let url = format!("http://{}/logs", l.local_addr().expect("addr"));
    let tape = br#"{"rpc":{"rpc-1":[{"method":"eth_chainId","params":[],"result":"0x1"}]}}"#;
    let _armed = galeed_chain::nodes::replay_call("index-tape", tape).expect("a tape");
    let mut ep = galeed_send::node::index_at(&url).expect("the log index node opens on the tape");
    assert!(ep.call("eth_chainId", &Value::Arr(Vec::new())).is_err(), "not on the tape: no answer");
    assert!(matches!(l.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock), "the replayed run never dials the log index node; victim: a recorded journey whose replay reaches a live service");
}

#[test]
fn the_process_wide_tape_is_armed_only_in_this_test_binary() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let this = root.join("tests").join("replay_index.rs");
    let mut armed = Vec::new();
    let mut dirs = vec![root.join("src"), root.join("tests")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).expect("a source folder").flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") && p != this {
                let text = std::fs::read_to_string(&p).expect("a source file");
                if text.contains("replay_call(") || text.contains("record_call(") {
                    armed.push(p.display().to_string());
                }
            }
        }
    }
    assert!(armed.is_empty(), "victim: a node test sharing a process with a test that arms the tape, its live nodes read as a replay that never recorded them: {armed:?}");
}
