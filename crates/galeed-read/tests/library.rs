use galeed::json::{self, Value};
use galeed_read::wire::{canon, obj, s};
use galeed_read::{answered, offline, Session, EXIT_ANSWERED, EXIT_MISUSE};

const JUDGE: &str = "0x00000000000000000000000000000000000000a1";
const NODE: &str = "http://one/";
const OTHER: &str = "http://two/";

fn table() -> Value {
    obj(vec![("fromBlock", Value::Int(0)), ("registry", s("0x00000000000000000000000000000000000000f1"))])
}

fn query(role: &str) -> Value {
    obj(vec![("chainId", Value::Int(31_337)), ("publishers", Value::Arr(vec![obj(vec![("address", s(JUDGE)), ("role", s(role))])])), ("table", table())])
}

fn reply(id: &str, source: &str, result: &str) -> Value {
    obj(vec![("id", s(id)), ("result", s(result)), ("source", s(source))])
}

fn failed(id: &str, source: &str, kind: &str) -> Value {
    obj(vec![("error", obj(vec![("kind", s(kind)), ("text", s("no"))])), ("id", s(id)), ("source", s(source))])
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn requests(step: &Value) -> Vec<Value> {
    step.get("requests").and_then(Value::as_arr).cloned().unwrap_or_default()
}

fn block(n: u64) -> String {
    format!(r#"{{"hash":"0x{n:064x}","number":"0x{n:x}","timestamp":"0x{:x}"}}"#, 1_700_000_000 + n * 12)
}

fn plain(r: &Value) -> String {
    match text(r, "method") {
        "eth_blockNumber" => "\"0x64\"".into(),
        "eth_getBlockByNumber" => block(galeed_payout::reads::quantity(r.get("params").and_then(Value::as_arr).and_then(|p| p[0].as_str()).unwrap_or_default()).unwrap_or(0)),
        "eth_getLogs" => "[]".into(),
        _ => "\"0x\"".into(),
    }
}

fn run(q: &Value, answer: impl Fn(&Value) -> Vec<Value>) -> Value {
    let mut open = Session::open("open", q).expect("a query");
    let mut step = open.step(&Value::Arr(vec![])).expect("a step");
    for _ in 0..60 {
        if text(&step, "kind") == "done" {
            return step.get("report").cloned().unwrap_or(Value::Null);
        }
        let replies = requests(&step).iter().flat_map(&answer).collect();
        step = open.step(&Value::Arr(replies)).expect("a step");
    }
    panic!("no end: {step:?}")
}

#[test]
fn a_publisher_with_nothing_on_chain_is_answered_with_no_case_and_nothing_left_unread() {
    for role in ["judge", "guild"] {
        let report = run(&query(role), |r| vec![reply(text(r, "id"), NODE, &plain(r))]);
        assert_eq!((text(&report, "overall"), report.get("notRead")), ("out-of-scope", Some(&Value::Int(0))), "{report:?}");
        assert_eq!(report.get("failures"), Some(&Value::Arr(vec![])));
        let basis = report.get("basis").unwrap();
        assert_eq!((basis.get("block"), basis.get("settled")), (Some(&Value::Int(99)), Some(&Value::Bool(true))));
    }
}

#[test]
fn two_nodes_that_differ_leave_the_reading_unread_and_name_both_answers() {
    let report = run(&query("judge"), |r| {
        let (id, own) = (text(r, "id"), plain(r));
        if text(r, "via") == "index" {
            return vec![reply(id, NODE, &own)];
        }
        let other = if text(r, "method") == "eth_getBlockByNumber" { own.replace("0x", "0x1") } else { own.clone() };
        vec![reply(id, NODE, &own), reply(id, OTHER, &other)]
    });
    let failures = report.get("failures").and_then(Value::as_arr).cloned().unwrap_or_default();
    assert_eq!(failures.iter().map(|f| (text(f, "item"), text(f, "why"))).collect::<Vec<_>>(), [("block-time", "disagree")], "victim: a broker shown a verdict from the one node that lies: {report:?}");
    assert_eq!(failures[0].get("detail").and_then(Value::as_arr).map(Vec::len), Some(2));
    assert_eq!(report.get("basis").and_then(|b| b.get("sources")).and_then(|x| x.get("agreed")), Some(&Value::Bool(false)));
}

#[test]
fn a_log_index_that_does_not_answer_is_named_and_no_case_is_said_to_be_out_of_scope() {
    let report = run(&query("guild"), |r| {
        let id = text(r, "id");
        vec![if text(r, "via") == "index" { failed(id, NODE, "timeout") } else { reply(id, NODE, &plain(r)) }]
    });
    let failures = report.get("failures").and_then(Value::as_arr).cloned().unwrap_or_default();
    assert_eq!(failures.iter().map(|f| (text(f, "item"), text(f, "why"))).collect::<Vec<_>>(), [("registry-log", "index-down")], "{report:?}");
}

#[test]
fn one_node_down_leaves_the_other_ones_answer_standing() {
    let report = run(&query("judge"), |r| {
        let id = text(r, "id");
        if text(r, "via") == "index" { vec![reply(id, NODE, &plain(r))] } else { vec![reply(id, NODE, &plain(r)), failed(id, OTHER, "http")] }
    });
    assert_eq!(report.get("failures"), Some(&Value::Arr(vec![])), "{report:?}");
    assert_eq!(report.get("basis").and_then(|b| b.get("sources")).and_then(|x| x.get("node")), Some(&Value::Int(1)));
}

#[test]
fn a_question_outside_its_form_opens_nothing() {
    let mut no_table = query("judge");
    if let Value::Obj(m) = &mut no_table {
        m.retain(|(k, _)| k != "table");
    }
    assert!(Session::open("open", &no_table).is_none() && Session::open("open", &query("broker")).is_none() && Session::open("else", &query("judge")).is_none());
    assert_eq!(answered(9, b"{\"do\":\"step\",\"session\":7,\"replies\":[]}").0, EXIT_MISUSE);
    assert_eq!(answered(3, b"[\"pending\",\"broken\"]"), (EXIT_ANSWERED, b"{\"overall\":\"broken\"}".to_vec()));
    assert!(offline("read-body", b"[]").is_none());
}

#[test]
fn a_session_through_the_door_a_page_uses_steps_and_closes() {
    let ask = |v: Value| {
        let (code, out) = answered(9, &canon(&v));
        (code, json::read_open(&out).unwrap_or(Value::Null))
    };
    let (code, at) = ask(obj(vec![("do", s("start")), ("kind", s("consent")), ("query", obj(vec![("by", s(&format!("0x{}", "b2".repeat(32)))), ("chainId", Value::Int(1)), ("publisher", obj(vec![("address", s(JUDGE)), ("role", s("guild"))])), ("replaces", s(&format!("0x{}", "b1".repeat(32)))), ("table", table())]))]));
    assert_eq!(code, EXIT_ANSWERED);
    let (_, step) = ask(obj(vec![("do", s("step")), ("replies", Value::Arr(vec![])), ("session", at.clone())]));
    assert_eq!((text(&step, "kind"), requests(&step).len()), ("need", 1), "{step:?}");
    assert_eq!(step.get("partial").and_then(|p| p.get("allowed")), Some(&Value::Bool(false)), "victim: a broker asked to sign before anything was read");
    let (code, _) = ask(obj(vec![("do", s("close")), ("session", at.clone())]));
    assert_eq!(code, EXIT_ANSWERED);
    assert_eq!(ask(obj(vec![("do", s("step")), ("replies", Value::Arr(vec![])), ("session", at)])).0, EXIT_MISUSE);
}
