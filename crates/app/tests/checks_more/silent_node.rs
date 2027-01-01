use super::send_gates::{bench, chain, node, tidy, Node, Reply, PLENTY};
use app::action::{apply, Action, Applied};
use app::lang::{fill1, t, Key};
use app::nav::{tab, Place, View};
use app::shell::Shell;
use app::task::Kind;
use app::watchx::{Item, Light, Row, Say};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn that_may_be_silent(up: Arc<AtomicBool>) -> Node {
    node(move |m, b| if up.load(Ordering::SeqCst) { chain(m, b, PLENTY) } else { Reply::Close })
}

fn place(n: &Node) -> String {
    n.url.trim_start_matches("http://").to_string()
}

fn lands(shell: &mut Shell, now: f64) {
    let until = Instant::now() + Duration::from_secs(60);
    while shell.tasks.in_flight(Kind::Audit) {
        shell.drain_at(now);
        assert!(Instant::now() < until, "the check landed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn checked(shell: &mut Shell, now: f64) {
    assert_eq!(apply(shell, Action::Audit), Applied::Started(Kind::Audit));
    lands(shell, now);
}

fn audit_row(shell: &Shell) -> Row {
    shell.watch_rows().into_iter().find(|r| r.item == Item::AuditLabel).expect("the row")
}

#[test]
fn a_node_that_does_not_answer_turns_the_light_yellow_as_it_holds_the_pen() {
    if super::alone_in(module_path!(), "a_node_that_does_not_answer_turns_the_light_yellow_as_it_holds_the_pen") {
        return;
    }
    let up = Arc::new(AtomicBool::new(true));
    let (good, odd) = (node(|m, b| chain(m, b, PLENTY)), that_may_be_silent(up.clone()));
    let mut shell = bench("silent-node", &[&good, &odd]);
    up.store(false, Ordering::SeqCst);
    checked(&mut shell, 10.0);
    let a = shell.audit.clone().expect("read");
    assert_eq!((a.label.as_str(), a.unanswered.is_empty()), (galeed::tokens::Label::Complete.as_str(), false), "nothing missing, and not read in full: {:?}", a.unanswered);
    assert_eq!(app::own::silent_in(&a), vec![place(&odd)], "the one that did not answer, not the other: {:?}", a.unanswered);
    assert_eq!(shell.pen, app::auditx::Pen::Held(app::auditx::PenWhy::Partial), "the pen is held");
    let r = audit_row(&shell);
    assert_eq!((r.light, r.gap.map(|g| g.say)), (Light::Warn, Some(Say::AuditUnavailable)), "victim: a judge whose node is down and who sees a green light");
    let named = fill1(Key::NodesSilentOf, &place(&odd));
    let (back, texts) = page(shell, Place::View(View::Alerts, 0));
    assert!(texts.contains(&named), "the alert says which: {texts:?}");
    let (back, texts) = page(back, Place::View(View::Log, tab::LOG_ENTRIES));
    assert!(texts.contains(&named) && texts.iter().any(|x| x == t(Key::ReadShort)) && !texts.iter().any(|x| x == t(Key::V2Normal)), "and so does the ledger's own card: {texts:?}");
    let mut shell = back;
    up.store(true, Ordering::SeqCst);
    checked(&mut shell, 30.0);
    assert_eq!((audit_row(&shell).light, shell.pen), (Light::Ok, app::auditx::Pen::Granted), "green once it answers");
    assert!(app::own::silent(&shell).is_empty());
    let both = std::mem::replace(&mut shell.endpoints, vec![app::chainx::Endpoint::at(31337, good.url.clone())]);
    checked(&mut shell, 50.0);
    assert_eq!((audit_row(&shell).light, app::own::silent(&shell)), (Light::Ok, Vec::new()), "victim: a judge with one node, which answers, told for good that a node does not: {:?}", shell.audit.as_ref().map(|a| &a.unanswered));
    let (mut shell, texts) = page(shell, Place::View(View::Log, tab::LOG_ENTRIES));
    let lone = |texts: &[String]| texts.iter().any(|x| x.ends_with(&format!("\u{b7} {}", t(Key::LoneNode))));
    assert!(texts.iter().any(|x| x == t(Key::V2Normal)) && lone(&texts) && !texts.iter().any(|x| x.contains(t(Key::NodesSilent))), "victim: a judge with one node, not told that no second one checked the ledger: {texts:?}");
    shell.endpoints = both;
    checked(&mut shell, 70.0);
    let (_, texts) = page(shell, Place::View(View::Log, tab::LOG_ENTRIES));
    assert!(texts.iter().any(|x| x == t(Key::V2Normal)) && !texts.contains(&named) && !lone(&texts), "two that agree: nothing beside it: {texts:?}");
    tidy();
}

fn page(shell: Shell, at: Place) -> (Shell, Vec<String>) {
    let ctx = galeed_ui::egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (back, read) = app::window::probe_face(&ctx, shell, at, 1180.0, 2400.0);
    (back, read.texts)
}

#[test]
fn the_nodes_said_silent_are_those_of_the_table_the_lines_name() {
    let at = |c: u64, u: &str| app::chainx::Endpoint::at(c, u);
    let table = [at(1, "https://a.example/key-of-mine"), at(1, "https://a.example.net"), at(1, "http://127.0.0.1:80"), at(1, "http://127.0.0.1:8099"), at(10, "https://b.example"), at(10, "https://c.example")];
    let silent = |lines: &[&str]| app::own::silent_among(&table, &lines.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(silent(&[]), Vec::<String>::new());
    assert_eq!(silent(&["https://a.example: no answer (timed out)"]), ["a.example"], "not the longer name, and nothing after the host");
    assert_eq!(silent(&["https://a.example.net: refused", "https://a.example.net: refused again"]), ["a.example.net"], "once");
    assert_eq!(silent(&["http://127.0.0.1:8099 no answer"]), ["127.0.0.1:8099"], "not the port it begins with");
    assert_eq!(silent(&["chainId=10 UNREACHABLE:x · late"]), ["b.example", "c.example"], "a chain not read: each of its nodes");
    assert_eq!(silent(&["chainId=10 DISAGREE:x · https://b.example"]), ["b.example", "c.example"]);
    assert_eq!(silent(&["https://b.example serves chainId=1"]), ["b.example"], "a chain in a node's own words is not a chain not read");
    assert_eq!(silent(&["chainId=137 NO_ENDPOINT:x"]), [app::own::chain_in(None, 137)], "a chain with no node set: the chain");
    assert_eq!(silent(&["logs:1", "https://a.example"]), ["a.example"], "the logs of a chain one of whose nodes is named: that node");
    assert_eq!(app::own::silent_among(&table[..1], &["logs:1".to_string()]), Vec::<String>::new(), "a chain with one node, which answered: nobody is silent");
    assert_eq!(silent(&["logs:10"]), [app::own::chain_in(None, 10)], "no node named: the chain, and not a node that did answer");
    let of = |read: &[u64], nodes: usize| app::own::Lone::of(read, |c| if c == 10 { 1 } else { 2 }, nodes).beside("x");
    assert_eq!((of(&[1], 2), of(&[10], 1)), ("x".to_string(), format!("x \u{b7} {}", t(Key::LoneNode))), "two nodes: nothing added");
    assert_eq!(of(&[1, 10], 3), format!("x \u{b7} {} \u{b7} {}", app::own::chain_in(None, 10), t(Key::LoneNode)), "victim: one with several networks, not told which has one node");
}
