use super::bounded_nodes_cli::{begun, code_hash, node, run, walk, Heard, Kind};
use galeed::json::Value;
use std::sync::Arc;

fn anchor(tag: &str, first: (&'static str, Kind), second: (&'static str, Kind)) -> (i32, Value, String) {
    let (root, kf, me, d, id, mut raw) = begun(tag);
    let heard = Arc::new(Heard::default());
    let (a, b) = (node(first.0, first.1, heard.clone()), node(second.0, second.1, heard.clone()));
    let reg = galeed_cli::chain::REGISTRY.to_ascii_lowercase();
    let ch = code_hash();
    let (c, v, out) = run(&root, &["anchor", "--key-file", &kf, "--data", &d, "--root", &me, "--chain", "11155111", "--registry", &reg, "--code-hash", &ch, "--entry", &id, "--rpc", &a, "--rpc", &b]);
    raw.push_str(&out);
    raw.push_str(&heard.text());
    walk(tag, &raw);
    let _ = std::fs::remove_dir_all(&root);
    (c, v, out)
}

fn reason(v: &Value) -> Option<&str> {
    v.get(galeed_cli::names::K_REASON).and_then(Value::as_str)
}

fn code_face(v: &Value) -> &Value {
    v.get(galeed_cli::names::K_CODE_HASH).unwrap_or(&Value::Null)
}

#[test]
fn a_registry_code_one_node_did_not_answer_is_unread_with_that_node_and_its_words_never_a_mismatch() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (c, v, out) = anchor("t55-one-answered", ("whole", Kind::Whole), ("refused", Kind::CodeRefused));
    assert_eq!((c, reason(&v)), (4, Some("E_UNREACHABLE")), "victim: a script told the registry's code does not match, a refusal it never asks again, while one node did not answer: {out}");
    assert_eq!(v.get(galeed_cli::names::K_TOKEN).and_then(Value::as_str), Some(galeed_cli::names::REGISTRY_CHECK_UNREAD), "{out}");
    assert_eq!(code_face(&v).get("reading").and_then(Value::as_str), Some(galeed_chain::consensus::SOURCING_SINGLE), "{out}");
    let who = galeed_chain::consensus::who_in(code_face(&v));
    assert!(who.iter().any(|(e, s)| e == &galeed_cli::names::endpoint_alias(2) && s.contains("internal server fault")), "the node that did not answer and what it said: {who:?}\n{out}");
}

#[test]
fn a_registry_code_read_that_differs_or_is_absent_is_still_a_mismatch() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let (c, v, out) = anchor("t55-differs", ("other-a", Kind::OtherCode), ("other-b", Kind::OtherCode));
    assert_eq!((c, reason(&v)), (1, Some("E_CODE_HASH")), "{out}");
    assert_eq!(code_face(&v).get(galeed_cli::names::K_CODE_HASH).and_then(Value::as_str), Some("differs"), "{out}");
    let (c, v, out) = anchor("t55-no-code", ("none-a", Kind::NoCode), ("none-b", Kind::NoCode));
    assert_eq!((c, reason(&v)), (1, Some("E_CODE_HASH")), "{out}");
    assert_eq!(code_face(&v).get(galeed_cli::names::K_CODE_HASH).and_then(Value::as_str), Some("no-code"), "{out}");
}
