use super::bounded_nodes_cli::{anchor_step, asked_whole_only, begun, code_hash, genesis_bytes, landed, node, read_by_one_within_its_bound, run, walk, Heard, Kind};
use galeed::json::Value;
use std::sync::Arc;

const HEAD: u64 = galeed_cli::chain::SEPOLIA_FROM_BLOCK + 250_000;

const WHOLE: u64 = HEAD - galeed_cli::chain::SEPOLIA_FROM_BLOCK + 1;

fn asked(heard: &Heard, names: &[&str]) -> String {
    names.iter().map(|n| { let s = heard.log_spans(n); format!("{n}: {} log questions, {} within 30,000 blocks, {} within 10: {:?}\n", s.len(), s.iter().filter(|w| **w <= 30_000).count(), s.iter().filter(|w| **w <= 10).count(), &s[..s.len().min(40)]) }).collect()
}

fn ten_block_node_bounded(heard: &Heard, out: &str) {
    let s = heard.log_spans("free10");
    assert!(!s.is_empty() && s.len() as u64 <= galeed_chain::action::ASKS_DEFAULT + 2, "free10 asked within the cap on questions: {} questions\n{out}", s.len());
    assert!(s.iter().all(|w| *w > 10), "free10 gave way before it was cut down to its ten blocks: {:?}\n{out}", &s[..s.len().min(40)]);
}

fn read_beside_the_ten_block_node(heard: &Heard, out: &str) {
    read_by_one_within_its_bound(heard, &[("r30k", 30_000), ("free10", 10)], WHOLE, out);
    ten_block_node_bounded(heard, out);
    asked_whole_only(heard, "limited", WHOLE, out);
}

#[test]
fn anchor_beside_a_ten_block_node_reads_on_the_other() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, id, mut raw) = begun("t105-anchor");
    let heard = Arc::new(Heard::at(HEAD));
    let (limited, r30, f10) = (node("limited", Kind::Limited, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("free10", Kind::Free10, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let started = std::time::Instant::now();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &limited, "--rpc", &r30, "--rpc", &f10]);
    raw.push_str(&out);
    raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["limited", "r30k", "free10"]), heard.text()));
    walk("t105-anchor-ten-block-node", &raw);
    let bytes = genesis_bytes(&d, &id);
    let sent = heard.sent.lock().unwrap().iter().any(|r| r.to_ascii_lowercase().contains(&bytes));
    read_beside_the_ten_block_node(&heard, &out);
    let check = [v.get("reason"), v.get("token")].into_iter().flatten().filter_map(Value::as_str).any(|w| w == "E_CODE_HASH" || w == galeed_cli::names::REGISTRY_CHECK_UNREAD);
    assert!((landed(c, &v) && sent) || check, "sent, or refused by the code check alone and never as a chain unread: {out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn amanah_publish_beside_a_ten_block_node_anchors() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, _, mut raw) = begun("t105-amanah");
    let heard = Arc::new(Heard::at(HEAD));
    let (limited, r30, f10) = (node("limited", Kind::Limited, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("free10", Kind::Free10, heard.clone()));
    let (c, _, out) = run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &limited, "--rpc", &r30, "--rpc", &f10]);
    raw.push_str(&out);
    assert_eq!(c, 0, "{raw}");
    let draft = app::amanah::Draft { version: 1, text_md: "本席审理经声明场所售出之货的争议。\n".into(), anchor_chain_id: 11_155_111, ..app::amanah::Draft::default() };
    let draft_path = root.join("draft.json");
    std::fs::write(&draft_path, galeed::json::canonical(&draft.value()).unwrap()).unwrap();
    let doc_out = root.join("doc.json");
    let (draft_path, doc_out) = (draft_path.to_string_lossy().to_string(), doc_out.to_string_lossy().to_string());
    let args = ["amanah-publish", "--key-file", &kf, "--data", &d, "--draft", &draft_path, "--name", "本席", "--doc-out", &doc_out, "--rpc", &limited, "--rpc", &r30, "--rpc", &f10];
    let started = std::time::Instant::now();
    let (_, first, out1) = run(&root, &args);
    raw.push_str(&out1);
    let (c, v, out) = run(&root, &args);
    raw.push_str(&out);
    raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["limited", "r30k", "free10"]), heard.text()));
    walk("t105-amanah-publish-ten-block-node", &raw);
    for (press, said) in [(anchor_step(&first), &out1), (anchor_step(&v), &out)] {
        assert!(press.0 || press.1 == galeed_cli::exit::R_ONE_WITNESS || press.1.split(':').next() == Some(app::publish::SINGLE_SOURCE) || press.1.starts_with("code-hash"), "went, or told one node's reading or the code check, never a chain unread (exit {c}): {said}");
    }
    read_beside_the_ten_block_node(&heard, &out);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn audit_beside_a_ten_block_node_reads_on_the_other() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, _, me, d, _, mut raw) = begun("t105-audit");
    let heard = Arc::new(Heard::at(HEAD));
    let (limited, r30, f10) = (node("limited", Kind::Limited, heard.clone()), node("r30k", Kind::Range30k, heard.clone()), node("free10", Kind::Free10, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let basis = root.join("basis.json");
    std::fs::write(&basis, format!("{{\"chains\":[{{\"chainId\":11155111,\"fromBlock\":{},\"registries\":[\"{reg}\"],\"senders\":[\"{me}\"],\"toBlock\":{HEAD}}}]}}", galeed_cli::chain::SEPOLIA_FROM_BLOCK)).unwrap();
    let started = std::time::Instant::now();
    let (c, v, out) = run(&root, &["audit", "--data", &d, "--root", &me, "--basis", &basis.to_string_lossy(), "--rpc", &limited, "--rpc", &r30, "--rpc", &f10]);
    raw.push_str(&out);
    raw.push_str(&format!("---- {} ms ----\n{}---- asked ----\n{}", started.elapsed().as_millis(), asked(&heard, &["limited", "r30k", "free10"]), heard.text()));
    walk("t105-audit-ten-block-node", &raw);
    assert_ne!(c, 4, "the chain read: {out}");
    assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{out}");
    read_beside_the_ten_block_node(&heard, &out);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_table_whose_widest_node_cannot_read_the_head_of_the_range_anchors_on_the_other() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (root, kf, me, d, id, mut raw) = begun("judge-a");
    let heard = Arc::new(Heard::at(HEAD));
    let (r30, pruned) = (node("r30k", Kind::Range30k, heard.clone()), node("r50k", Kind::Pruned50k, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &r30, "--rpc", &pruned]);
    raw.push_str(&out);
    raw.push_str(&format!("{}---- asked ----\n{}", asked(&heard, &["r30k", "r50k"]), heard.text()));
    walk("judge-a-anchor-widest-pruned", &raw);
    let bytes = genesis_bytes(&d, &id);
    assert!(heard.sent.lock().unwrap().iter().any(|r| r.to_ascii_lowercase().contains(&bytes)), "the anchor was sent carrying the entry: {out}");
    assert!(landed(c, &v), "on chain, short only of the proof these nodes serve no block receipts for: {out}");
    read_by_one_within_its_bound(&heard, &[("r30k", 30_000)], WHOLE, &out);
    let widest = heard.log_spans("r50k");
    assert!(!widest.is_empty() && widest.len() as u64 <= 4 * (galeed_chain::action::ASKS_DEFAULT + 2), "the widest node asked within the cap: {}\n{out}", widest.len());
    let _ = std::fs::remove_dir_all(&root);
}
