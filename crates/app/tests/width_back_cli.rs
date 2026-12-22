use super::bounded_nodes_cli::{anchor_step, begun, code_hash, genesis_bytes, landed, node, read_by_one_within_its_bound, run, Heard, Kind};
use galeed::json::Value;
use std::path::Path;
use std::sync::Arc;

const HEAD: u64 = galeed_cli::chain::SEPOLIA_FROM_BLOCK + 250_000;
const WHOLE: u64 = HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1;

fn walk(name: &str, text: &str) {
    if let Ok(d) = std::env::var("T141_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

fn asked(heard: &Heard, names: &[&str]) -> String {
    names
        .iter()
        .map(|n| {
            let s = heard.log_spans(n);
            format!("{n}: {} log questions, {} within 30,000 blocks, {} within 10,000: {:?}\n", s.len(), s.iter().filter(|w| **w <= 30_000).count(), s.iter().filter(|w| **w <= 10_000).count(), &s[..s.len().min(40)])
        })
        .collect()
}

fn echo_never_a_block_narrower(heard: &Heard, out: &str) {
    let s = heard.log_spans("echo");
    assert!(s.len() < 200, "echo never asked into its limit: {} questions\n{out}", s.len());
    assert!(s.windows(2).all(|p| p[1] + 1 != p[0]), "never a block narrower at a time: {:?}\n{out}", &s[..s.len().min(60)]);
}

fn unbounded_never_cut(heard: &Heard, out: &str) {
    let s = heard.log_spans("unbounded");
    assert!(s.iter().all(|w| *w + 64 >= WHOLE || *w <= 64), "the rate limited or stalling node is never cut: {s:?}\n{out}");
}

fn read_beside_echo(heard: &Heard, out: &str) {
    read_by_one_within_its_bound(heard, &[("r30k", 30_000), ("echo", 10_000)], WHOLE, out);
    echo_never_a_block_narrower(heard, out);
    unbounded_never_cut(heard, out);
}

fn unbounded(kind: Kind, heard: &Arc<Heard>) -> String {
    node("unbounded", kind, heard.clone())
}

fn form_name(kind: Kind) -> &'static str {
    if kind == Kind::Stalled { "stalled" } else { "limited" }
}

#[test]
fn anchor_beside_a_node_saying_the_width_back_reads_in_halves() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    for kind in [Kind::Limited, Kind::Stalled] {
        let (root, kf, me, d, id, mut raw) = begun(&format!("t106-anchor-{}", form_name(kind)));
        let heard = Arc::new(Heard::at(HEAD));
        let (u, r30, echo) = (unbounded(kind, &heard), node("r30k", Kind::Range30k, heard.clone()), node("echo", Kind::Echo10k, heard.clone()));
        let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
        let ch = code_hash();
        let started = std::time::Instant::now();
        let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &u, "--rpc", &r30, "--rpc", &echo]);
        raw.push_str(&out);
        raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["unbounded", "r30k", "echo"]), heard.text()));
        walk(&format!("t106-anchor-{}", form_name(kind)), &raw);
        read_beside_echo(&heard, &out);
        let bytes = genesis_bytes(&d, &id);
        assert!(heard.sent.lock().unwrap().iter().any(|r| r.to_ascii_lowercase().contains(&bytes)), "the anchor was sent carrying the entry: {out}");
        assert!(landed(c, &v), "on chain, short only of the proof these nodes serve no block receipts for: {out}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn amanah_publish_beside_a_node_saying_the_width_back_anchors() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    for kind in [Kind::Limited, Kind::Stalled] {
        let (root, kf, me, d, _, mut raw) = begun(&format!("t106-amanah-{}", form_name(kind)));
        let heard = Arc::new(Heard::at(HEAD));
        let (u, r30, echo) = (unbounded(kind, &heard), node("r30k", Kind::Range30k, heard.clone()), node("echo", Kind::Echo10k, heard.clone()));
        let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &u, "--rpc", &r30, "--rpc", &echo]);
        raw.push_str(&out);
        assert_eq!(c, 0, "{raw}");
        let draft = app::amanah::Draft { version: 1, text_md: "本席审理经声明场所售出之货的争议。\n".into(), anchor_chain_id: 11_155_111, ..app::amanah::Draft::default() };
        let draft_path = root.join("draft.json");
        std::fs::write(&draft_path, galeed::json::canonical(&draft.value()).unwrap()).unwrap();
        let doc_out = root.join("doc.json");
        let (draft_path, doc_out) = (draft_path.to_string_lossy().to_string(), doc_out.to_string_lossy().to_string());
        let args = ["amanah-publish", "--key-file", &kf, "--data", &d, "--draft", &draft_path, "--name", "本席", "--doc-out", &doc_out, "--rpc", &u, "--rpc", &r30, "--rpc", &echo];
        let started = std::time::Instant::now();
        let (_, first, out1) = run(&root, &args);
        raw.push_str(&out1);
        let (c, v, out) = run(&root, &args);
        raw.push_str(&out);
        raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["unbounded", "r30k", "echo"]), heard.text()));
        walk(&format!("t106-amanah-publish-{}", form_name(kind)), &raw);
        let one = anchor_step(&first);
        assert!(one.0 || one.1 == galeed_cli::exit::R_ONE_WITNESS, "the first press went or was told one node's reading: {out1}");
        assert!(one.0 || anchor_step(&v).0, "the anchor step went within two presses (exit {c}): {out}");
        assert!(!heard.sent.lock().unwrap().is_empty(), "{out}");
        read_beside_echo(&heard, &out);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn audit_beside_a_node_saying_the_width_back_reads_in_halves() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _, me, d, _, mut raw) = begun("t106-audit");
    let heard = Arc::new(Heard::at(HEAD));
    let (u, r30, echo) = (unbounded(Kind::Limited, &heard), node("r30k", Kind::Range30k, heard.clone()), node("echo", Kind::Echo10k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let basis = root.join("basis.json");
    std::fs::write(&basis, format!("{{\"chains\":[{{\"chainId\":11155111,\"fromBlock\":{},\"registries\":[\"{reg}\"],\"senders\":[\"{me}\"],\"toBlock\":{HEAD}}}]}}", galeed_cli::chain::SEPOLIA_FROM_BLOCK)).unwrap();
    let started = std::time::Instant::now();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &basis.to_string_lossy(), "--rpc", &u, "--rpc", &r30, "--rpc", &echo]);
    raw.push_str(&out);
    raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["unbounded", "r30k", "echo"]), heard.text()));
    walk("t106-audit", &raw);
    read_beside_echo(&heard, &out);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_node_answering_whole_beside_one_saying_the_width_back_cuts_nothing() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, id, mut raw) = begun("t106-whole");
    let heard = Arc::new(Heard::at(HEAD));
    let (w, r30, echo) = (node("unbounded", Kind::Whole, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("echo", Kind::Echo10k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &w, "--rpc", &r30, "--rpc", &echo]);
    raw.push_str(&out);
    raw.push_str(&format!("{}---- asked ----\n{}", asked(&heard, &["unbounded", "r30k", "echo"]), heard.text()));
    walk("t106-anchor-whole", &raw);
    assert!(landed(c, &v), "on chain, short only of the proof these nodes serve no block receipts for: {out}");
    for n in ["unbounded", "r30k", "echo"] {
        let s = heard.log_spans(n);
        assert!(!s.is_empty() && s.iter().all(|w| *w + 64 >= WHOLE), "{n} asked whole ranges only: {s:?}\n{out}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_node_saying_the_width_back_alone_reads_in_halves_it_answers() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _, me, d, _, mut raw) = begun("t106-alone");
    let heard = Arc::new(Heard::at(HEAD));
    let (u, echo) = (unbounded(Kind::Stalled, &heard), node("echo", Kind::Echo10k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let basis = root.join("basis.json");
    std::fs::write(&basis, format!("{{\"chains\":[{{\"chainId\":11155111,\"fromBlock\":{},\"registries\":[\"{reg}\"],\"senders\":[\"{me}\"],\"toBlock\":{HEAD}}}]}}", galeed_cli::chain::SEPOLIA_FROM_BLOCK)).unwrap();
    let started = std::time::Instant::now();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &basis.to_string_lossy(), "--rpc", &u, "--rpc", &echo]);
    raw.push_str(&out);
    raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["unbounded", "echo"]), heard.text()));
    walk("t106-audit-echo-alone", &raw);
    read_by_one_within_its_bound(&heard, &[("echo", 10_000)], WHOLE, &out);
    echo_never_a_block_narrower(&heard, &out);
    unbounded_never_cut(&heard, &out);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}
