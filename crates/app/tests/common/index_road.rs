use super::*;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const LOCAL: u64 = 31_337;

fn serve(asked: Arc<Mutex<Vec<String>>>) -> String {
    serve_on(LOCAL, asked)
}

fn floor_of(chain: u64) -> Option<u64> {
    galeed_chain::deploy::ROWS.iter().find(|r| r.chain_id == chain).map(|r| r.from_block)
}

fn serve_on(chain: u64, asked: Arc<Mutex<Vec<String>>>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let asked = asked.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_string();
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break String::from_utf8_lossy(&raw[i + 4..i + 4 + len]).to_string();
                    }
                };
                let parsed = galeed::json::parse(body.as_bytes()).unwrap_or(Value::Null);
                let (asks, batch) = match parsed {
                    Value::Arr(a) => (a, true),
                    one => (vec![one], false),
                };
                let answers: Vec<String> = asks
                    .iter()
                    .map(|q| {
                        let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                        let id = q.get("id").map(|i| galeed::json::canonical_text(i)).unwrap_or_else(|| "1".to_string());
                        let from = q.get("params").and_then(|p| match p { Value::Arr(a) => a.first().cloned(), _ => None }).and_then(|f| f.get("fromBlock").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
                        asked.lock().unwrap().push(if from.is_empty() { method.clone() } else { format!("{method} {from}") });
                        let member = match method.as_str() {
                            "eth_chainId" => format!("\"result\":\"0x{chain:x}\""),
                            "eth_blockNumber" => format!("\"result\":\"0x{:x}\"", floor_of(chain).map_or(0x64, |b| b + 163_933)),
                            "eth_getLogs" => "\"result\":[]".to_string(),
                            _ => "\"error\":{\"code\":-32601,\"message\":\"the method does not exist\"}".to_string(),
                        };
                        format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",{member}}}")
                    })
                    .collect();
                let body = if batch { format!("[{}]", answers.join(",")) } else { answers.concat() };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    url
}

fn home_with(chains: Vec<galeed_seal::ground::Chain>) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[0x5a; 16], "judge");
    let home = family_home(&d, &me).expect("the seat's home");
    let mut s = crate::settings::Settings::read(&home).expect("its settings");
    for c in chains {
        s.put_chain(c);
    }
    s.write(&home).expect("written");
    (turn, d, me)
}

fn local(chain: u64, standing: galeed_seal::ground::Standing, node: &str, index: &str) -> galeed_seal::ground::Chain {
    galeed_seal::ground::Chain { nodes: vec![node.to_string()], log_indexes: vec![index.to_string()], ..galeed_seal::ground::Chain::new(chain, standing, [0x42; 20], 0) }
}

fn table_of(nodes: &[&str]) -> String {
    galeed_chain::settled::nodes_of(nodes.iter().map(|u| galeed_chain::endpoints::place_of(u)).collect::<Vec<_>>().iter().map(String::as_str))
}

#[test]
fn a_home_that_keeps_a_log_index_reads_its_logs_from_it_on_the_line_the_desk_opens() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (node_asked, index_asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (node, index) = (serve(node_asked.clone()), serve(index_asked.clone()));
    let (_turn, d, me) = home_with(vec![local(LOCAL, galeed_seal::ground::Standing::Watch, &node, &index)]);
    let w = chain_line(&d, &me, LOCAL).expect("the home's line on the chain it keeps");
    let _action = galeed_chain::action::open(None);
    let (net, eps) = crate::publish::net_of(&w).expect("the line opens");
    let filter = vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
    let got = galeed_chain::logs::logs(&net.wire, &eps, LOCAL, &filter, galeed_chain::logs::Subject::At(1), 1, Some(50), &mut |_, _| {}).expect("read");
    assert!(got.indexed, "the logs come from the home's log index; victim: a judge whose reads go to the public nodes while the home keeps an index");
    assert!(index_asked.lock().unwrap().iter().any(|m| m.starts_with("eth_getLogs")), "the index was asked: {:?}", index_asked.lock().unwrap());
    assert!(!node_asked.lock().unwrap().iter().any(|m| m.starts_with("eth_getLogs")), "no node was asked for logs: {:?}", node_asked.lock().unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_chain_of_a_home_has_its_log_index_when_another_chains_line_opened_first_in_the_same_action() {
    let (a, b) = ("http://127.0.0.1:9/a", "http://127.0.0.1:9/b");
    let (ia, ib) = ("http://127.0.0.1:9/logs-a", "http://127.0.0.1:9/logs-b");
    let (_turn, d, me) = home_with(vec![local(LOCAL, galeed_seal::ground::Standing::Watch, a, ia), local(LOCAL + 1, galeed_seal::ground::Standing::Watch, b, ib)]);
    let _action = galeed_chain::action::open(None);
    crate::publish::net_of(&chain_line(&d, &me, LOCAL).expect("chain a")).expect("opens");
    crate::publish::net_of(&chain_line(&d, &me, LOCAL + 1).expect("chain b")).expect("opens");
    assert_eq!(galeed_chain::action::log_indexes_of(LOCAL + 1, &table_of(&[b])), vec![ib.to_string()], "victim: a guild drawing on its second chain, whose read went to the public nodes because the first chain's line set the action's table");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_working_folder_on_the_preset_chain_and_nodes_carries_the_preset_log_index_on_its_line_and_its_seat() {
    let row = galeed_chain::deploy::ROWS.iter().find(|r| r.name == "sepolia").expect("the row");
    let d = std::env::temp_dir().join(format!("galeed-eps-workdir-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    galeed_store::identity::bed(&d, tests_a()).unwrap();
    let nodes: Vec<String> = row.nodes.iter().map(|u| u.to_string()).collect();
    write(&d, tests_a(), &table(row.chain_id, &nodes, None)).unwrap();
    let t = table_of(&row.nodes[..2]);
    let want = vec![row.log_indexes[0].to_string()];
    let w = line(&d, tests_a(), row.chain_id, "");
    assert!(w.log_indexes().iter().any(|s| s.ends_with(row.log_indexes[0])), "the folder's line carries the preset log index: {:?}", w.log_indexes());
    {
        let _action = galeed_chain::action::open(None);
        crate::publish::net_of(&w).expect("the line opens");
        assert_eq!(galeed_chain::action::log_indexes_of(row.chain_id, &t), want, "victim: one on a working folder on Sepolia whose reads go to the public nodes alone");
    }
    galeed_cli::net::home_kept_by(kept);
    let _acting = galeed_cli::net::acting_as(Some((d.as_path(), tests_a())));
    let _action = galeed_chain::action::open(None);
    crate::publish::net_of(&Wire::of_nodes(row.chain_id, &row.nodes[..1])).expect("a line of given nodes opens");
    assert_eq!(galeed_chain::action::log_indexes_of(row.chain_id, &t), want, "the seat acting on the folder takes the folder's log index whatever line a read opens");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_line_taken_from_a_home_carries_the_homes_log_indexes_and_only_lines_of_given_nodes_carry_none() {
    let code = include_str!("../../src/endpoints.rs").split("#[cfg(test)]").next().unwrap_or_default();
    let mut at = String::new();
    let (mut bare, mut other) = (Vec::new(), Vec::new());
    for l in code.lines() {
        let t = l.trim_start();
        if let Some(rest) = t.strip_prefix("pub fn ").or_else(|| t.strip_prefix("fn ")).or_else(|| t.strip_prefix("pub(crate) fn ")) {
            at = rest.split(['(', '<']).next().unwrap_or_default().to_string();
        }
        if !l.contains("Wire {") {
            continue;
        }
        let Some(rhs) = l.split("indexes: ").nth(1) else { continue };
        if rhs.starts_with("Vec::new()") {
            bare.push(at.clone());
        } else if !rhs.starts_with("indexes_of_home(") && !(rhs.starts_with("log_index_specs(") && at == "record_line") && !rhs.starts_with("indexes ") && !rhs.starts_with("indexes,") && !rhs.starts_with("indexes }") {
            other.push(at.clone());
        }
    }
    bare.sort();
    bare.dedup();
    assert_eq!(bare, vec!["line", "of_nodes", "unset"], "only a line of nodes someone gave, or none at all, carries no log index; a new line taken from a home with none is a read gone to the public nodes; victim: a reader on a home that keeps an index");
    assert!(other.is_empty(), "a home line takes its log indexes from the home's kept chains alone: {other:?}");
}

#[test]
fn a_desk_thread_reads_within_one_action_so_its_read_store_and_the_homes_log_index_hold_for_the_whole_job() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (node_asked, index_asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (node, index) = (serve(node_asked.clone()), serve(index_asked.clone()));
    let (_turn, d, me) = home_with(vec![local(LOCAL, galeed_seal::ground::Standing::Watch, &node, &index)]);
    let (dd, mm) = (d.clone(), me.clone());
    let (kept, indexed, held) = crate::desk_task::start_named("index-road", move || {
        galeed_chain::action::keep_in(crate::sendx::record::settled_keeper());
        let kept = galeed_chain::action::keeper().is_some();
        let indexed = {
            let w = chain_line(&dd, &mm, LOCAL).expect("the home's line");
            let (net, eps) = crate::publish::net_of(&w).expect("the line opens");
            let filter = vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
            galeed_chain::logs::logs(&net.wire, &eps, LOCAL, &filter, galeed_chain::logs::Subject::At(1), 1, Some(50), &mut |_, _| {}).map(|g| g.indexed).unwrap_or(false)
        };
        (kept, indexed, galeed_chain::action::reads_logs_set())
    })
    .expect("a desk thread")
    .join()
    .expect("joined");
    assert!(kept, "the read store the job keeps its reads in holds on the desk thread; victim: a judge whose every sync scans from the registry's first block again");
    assert!(indexed, "the desk thread's read comes from the home's log index; nodes asked: {:?}", node_asked.lock().unwrap());
    assert!(held, "the home's log index stays set on the job's action after the line that set it is gone, so the next read of the same job asks it too");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_read_on_a_new_desk_thread_asks_the_log_index_first_and_its_second_trip_goes_on_from_where_the_first_stopped() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (node_asked, index_asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (node, index) = (serve(node_asked.clone()), serve(index_asked.clone()));
    let (_turn, d, me) = home_with(vec![local(LOCAL, galeed_seal::ground::Standing::Watch, &node, &index)]);
    let trip = |d: std::path::PathBuf, me: String| {
        crate::desk_task::start_named("index-road-trip", move || {
            galeed_chain::action::keep_in(crate::sendx::record::settled_keeper());
            let w = chain_line(&d, &me, LOCAL).expect("the home's line");
            let (net, eps) = crate::publish::net_of(&w).expect("the line opens");
            let filter = vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
            galeed_chain::logs::logs(&net.wire, &eps, LOCAL, &filter, galeed_chain::logs::Subject::At(1), 1, None, &mut |_, _| {}).is_ok()
        })
        .expect("a desk thread")
        .join()
        .expect("joined")
    };
    assert!(trip(d.clone(), me.clone()), "the first trip reads; nodes asked: {:?}", node_asked.lock().unwrap());
    let first: Vec<String> = std::mem::take(&mut *index_asked.lock().unwrap());
    assert!(first.iter().any(|m| m == "eth_getLogs 0x1"), "the first trip asks the index from the start: {first:?}");
    assert!(trip(d.clone(), me.clone()), "the second trip reads");
    let second: Vec<String> = index_asked.lock().unwrap().iter().filter(|m| m.starts_with("eth_getLogs")).cloned().collect();
    assert!(!second.iter().any(|m| m == "eth_getLogs 0x1"), "victim: a judge whose every sync on a desk thread scans the chain from its first block again: {second:?}");
    assert!(!node_asked.lock().unwrap().iter().any(|m| m.starts_with("eth_getLogs")), "no node was asked for logs: {:?}", node_asked.lock().unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn each_line_of_one_job_brings_its_log_index_whichever_line_opened_first() {
    let (a, b) = ("http://127.0.0.1:9/a", "http://127.0.0.1:9/b");
    let (ia, ib) = ("http://127.0.0.1:9/logs-a", "http://127.0.0.1:9/logs-b");
    let (_turn, d, me) = home_with(vec![local(LOCAL, galeed_seal::ground::Standing::Watch, a, ia)]);
    let added = local(LOCAL + 1, galeed_seal::ground::Standing::Watch, b, ib);
    for first in [record_line(&added).expect("the added chain's line"), Wire::of_nodes(GIVEN, &[b])] {
        let _action = galeed_chain::action::open(None);
        crate::publish::net_of(&first).expect("opens");
        crate::publish::net_of(&chain_line(&d, &me, LOCAL).expect("the home's line")).expect("opens");
        assert_eq!(galeed_chain::action::log_indexes_of(LOCAL, &table_of(&[a])), vec![ia.to_string()], "victim: a judge adding a chain, whose home chain is read whole from the public nodes because the added chain's line opened first");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_home_on_two_chains_audits_and_passes_its_exit_gate_through_both_log_indexes() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let asked = || Arc::new(Mutex::new(Vec::new()));
    let (na, nb, xa, xb) = (asked(), asked(), asked(), asked());
    let (first, other) = (galeed_cli::chain::first().id, LOCAL + 1);
    let (a, b, ia, ib) = (serve_on(first, na.clone()), serve_on(other, nb.clone()), serve_on(first, xa.clone()), serve_on(other, xb.clone()));
    let (_turn, d, me) = home_with(vec![local(other, galeed_seal::ground::Standing::Earlier, &b, &ib)]);
    let home = family_home(&d, &me).expect("the seat's home");
    let mut kept = crate::settings::Settings::read(&home).expect("its settings");
    if kept.chain(first).is_none() {
        kept.put_write(first, crate::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
    }
    let c = kept.chain_mut(first).expect("the network it was made on");
    (c.nodes, c.log_indexes, c.log_indexes_seeded) = (vec![a.clone()], vec![ia.clone()], Vec::new());
    kept.write(&home).expect("written");
    let w = chain_line(&d, &me, first).expect("the home's line");
    let both = w.clone().with_tape(format!("{a}{SEP}{b}"), None, Vec::new());
    let rows = reader_rows(&d, &me).into_iter().filter(|r| [first, other].contains(&r.chain)).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2, "both chains' nodes");
    let logs = |at: &Arc<Mutex<Vec<String>>>| at.lock().unwrap().iter().filter(|m| m.starts_with("eth_getLogs")).count();
    let filter = vec![(galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
    for (what, open) in [("audit", 0), ("exit gate", 1)] {
        let _action = galeed_chain::action::open(None);
        let net = if open == 0 { crate::audit::home_net(&d, &me, &w) } else { crate::publish::net_on(&both, &rows).map(|(n, _)| n) }.expect("opens");
        for (chain, from) in [(first, floor_of(first).map_or(1, |b| b + 10)), (other, 1)] {
            let eps = net.endpoints(&[chain]).expect("its nodes");
            let _ = galeed_chain::logs::logs(&net.wire, &eps, chain, &filter, galeed_chain::logs::Subject::At(1), from, Some(from + 50), &mut |_, _| {});
        }
        assert_eq!((logs(&na), logs(&nb)), (0, 0), "{what}: victim: a judge on two chains whose window reads both chains' whole history from the public nodes: {:?} {:?}", na.lock().unwrap(), nb.lock().unwrap());
        assert!(logs(&xa) > 0 && logs(&xb) > 0, "{what}: each chain's index was asked: {:?} {:?}", xa.lock().unwrap(), xb.lock().unwrap());
        for at in [&na, &nb, &xa, &xb] {
            at.lock().unwrap().clear();
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

fn tests_a() -> &'static str {
    "0x1111111111111111111111111111111111111111"
}

const GIVEN: u64 = galeed_cli::names::SEPOLIA;

struct Unset;

impl Drop for Unset {
    fn drop(&mut self) {
        galeed_send::node::read_index_table_by_default(galeed_send::node::IndexTable::default());
    }
}

fn logs_on(w: &Wire, chain: u64) {
    let _action = galeed_chain::action::open(None);
    let (net, eps) = crate::publish::net_of(w).expect("the line opens");
    let filter = vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
    let _ = galeed_chain::logs::logs(&net.wire, &eps, chain, &filter, galeed_chain::logs::Subject::At(1), 12_000_000, Some(12_000_050), &mut |_, _| {});
}

fn seat_opts(d: &std::path::Path, me: &str) -> galeed_cli::cmd::Opts {
    const SPEC: galeed_cli::cmd::Spec = galeed_cli::cmd::Spec { single: &[galeed_cli::names::O_DATA, galeed_cli::names::O_AS], multi: &[], dirs: &[], switches: &[] };
    let args: Vec<std::ffi::OsString> = vec!["--data".into(), d.as_os_str().into(), "--as".into(), me.into()];
    galeed_cli::cmd::Opts::parse(&args, &SPEC).expect("the seat's flags")
}

#[test]
fn a_chain_asked_before_a_ledger_is_started_reads_its_own_log_index_and_not_its_nodes() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (node_asked, index_asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (node, index) = (serve_on(GIVEN, node_asked.clone()), serve_on(GIVEN, index_asked.clone()));
    let _unset = Unset;
    crate::chainx::read_by_default(Vec::new());
    let asked = |index: Option<galeed_seal::ground::Chain>| crate::own::Asked { chain: GIVEN, nodes: vec![crate::chainx::Endpoint::parse(&format!("{GIVEN}={node}")).unwrap()], registry: format!("0x{}", "42".repeat(20)), from_block: 0, sender: tests_a().to_string(), index };
    let logs = |at: &Arc<Mutex<Vec<String>>>| at.lock().unwrap().iter().filter(|m| m.starts_with("eth_getLogs")).count();
    let found = crate::own::ask_each(vec![asked(Some(local(GIVEN, galeed_seal::ground::Standing::Watch, &node, &index)))]);
    assert_eq!(found, vec![(GIVEN, crate::own::Found::None)], "no ledger of this key there");
    assert!(logs(&index_asked) > 0, "the chain's index was asked: {:?}", index_asked.lock().unwrap());
    assert_eq!(logs(&node_asked), 0, "victim: one starting a ledger, whose window sends hundreds of eth_getLogs to the public nodes of chains outside the home: {:?}", node_asked.lock().unwrap());
    let before = logs(&index_asked);
    let _ = crate::own::ask_each(vec![asked(None)]);
    assert_eq!(logs(&index_asked), before, "a chain asked through nodes of the owner's own takes no index");
}

#[test]
fn a_preset_rows_nodes_and_index_come_together_and_nodes_of_ones_own_bring_none() {
    for row in galeed_chain::deploy::ROWS.iter().filter(|r| !r.log_indexes.is_empty()) {
        let nodes: Vec<String> = row.nodes.iter().map(|u| u.to_string()).collect();
        let c = crate::own::row_record(row.chain_id, galeed_cli::chain::registry_bytes(), 0, nodes.clone());
        assert_eq!(c.log_indexes, vec![row.log_indexes[0].to_string()], "{}", row.name);
        let typed = |endpoint: String| door(&Typed { endpoint, chain_id: row.chain_id, registry: galeed_cli::chain::REGISTRY.to_string() }, None);
        assert_eq!(typed(nodes.join(SEP)).log_indexes(), [format!("{}={}", row.chain_id, row.log_indexes[0])], "{}: a pass checked on the row the page fills in reads the row's index", row.name);
        assert!(typed("http://127.0.0.1:9/".into()).log_indexes().is_empty(), "{}: nodes someone gave bring none", row.name);
    }
}

#[test]
fn a_line_of_nodes_someone_gave_never_takes_the_homes_log_index_from_the_process_default() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (node_asked, index_asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (node, index) = (serve_on(GIVEN, node_asked.clone()), serve_on(GIVEN, index_asked.clone()));
    let (_turn, d, me) = home_with(vec![local(GIVEN, galeed_seal::ground::Standing::Watch, &node, &index)]);
    let _unset = Unset;
    crate::cli_app::home_by_default(&seat_opts(&d, &me));
    {
        let _action = galeed_chain::action::open(None);
        assert_eq!(galeed_chain::action::log_indexes_of(GIVEN, &table_of(&[node.as_str()])), vec![index.clone()], "the host command line's seat set the process default to its home's table");
    }
    let given = [Wire::of_nodes(GIVEN, &[node.as_str()]), door(&Typed { endpoint: node.clone(), chain_id: GIVEN, ..Default::default() }, None)];
    for w in &given {
        logs_on(w, GIVEN);
    }
    assert!(!index_asked.lock().unwrap().iter().any(|m| m.starts_with("eth_getLogs")), "victim: one who gave a door its own nodes, whose read went to the home's log index anyway: {:?}", index_asked.lock().unwrap());
    assert!(node_asked.lock().unwrap().iter().any(|m| m.starts_with("eth_getLogs")), "the nodes given read the logs: {:?}", node_asked.lock().unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_process_default_follows_the_seat_a_command_line_process_is_acting_for_next() {
    let index = "http://127.0.0.1:9/logs-first";
    let (_turn, d, me) = home_with(vec![local(LOCAL + 7, galeed_seal::ground::Standing::Watch, "http://127.0.0.1:9/a", index), local(LOCAL + 8, galeed_seal::ground::Standing::Watch, "http://127.0.0.1:9/b", "http://127.0.0.1:9/logs-second")]);
    let _unset = Unset;
    crate::cli_app::home_by_default(&seat_opts(&d, &me));
    {
        let _action = galeed_chain::action::open(None);
        assert_eq!(galeed_chain::action::log_indexes_of(LOCAL + 7, &table_of(&["http://127.0.0.1:9/a"])), vec![index.to_string()], "the whole home's table: the first chain");
        assert_eq!(galeed_chain::action::log_indexes_of(LOCAL + 8, &table_of(&["http://127.0.0.1:9/b"])), vec!["http://127.0.0.1:9/logs-second".to_string()], "the whole home's table: the second chain");
    }
    let other = std::env::temp_dir().join(format!("galeed-eps-next-seat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&other);
    galeed_store::identity::bed(&other, tests_a()).unwrap();
    write(&other, tests_a(), &table(LOCAL + 7, &["http://127.0.0.1:9/a".to_string()], None)).unwrap();
    crate::cli_app::home_by_default(&seat_opts(&other, tests_a()));
    {
        let _action = galeed_chain::action::open(None);
        assert!(galeed_chain::action::log_indexes_of(LOCAL + 7, &table_of(&["http://127.0.0.1:9/a"])).is_empty(), "victim: a process serving a second seat whose reads asked the first seat's log index");
    }
    let _ = std::fs::remove_dir_all(&other);
    let _ = std::fs::remove_dir_all(&d);
}
