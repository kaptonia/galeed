use super::send_gates::{bench, chain, first_param, node, tidy, Node, Reply, PLENTY};
use app::queue::Kept as _;
use app::action::{apply, apply_settled, Action, Applied};
use app::fault::Known;
use app::task::{Done, Kind};
use std::time::{Duration, Instant};

fn this() -> u64 {
    app::deploy::KNOWN[0].chain_id
}

fn this_node() -> Node {
    node(|m, b| if m == "eth_chainId" { Reply::Result(format!("\"0x{:x}\"", this())) } else { chain(m, b, PLENTY) })
}

fn landed(shell: &mut app::shell::Shell, kind: Kind) -> Option<Result<Done, app::fault::Fault>> {
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(o) = shell.drain().into_iter().find(|o| o.kind == kind) {
            return Some(o.result);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn other_chain() -> Node {
    node(|m, b| if m == "eth_chainId" { Reply::Result("\"0x1\"".into()) } else { chain(m, b, PLENTY) })
}

fn dead() -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    drop(l);
    url
}

#[test]
fn a_table_with_no_node_of_the_chain_is_refused_at_the_estimate() {
    if super::alone_in(module_path!(), "a_table_with_no_node_of_the_chain_is_refused_at_the_estimate") {
        return;
    }
    let live = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("node_table_reads-a4", &[&live]);
    let other = other_chain();
    let gone = dead();
    let mut estimate = |eps: Vec<app::chainx::Endpoint>| -> app::fault::Fault {
        app::chainx::forget_serving();
        shell.endpoints = eps;
        match apply_settled(&mut shell, Action::EstimateGas { count: 1 }) {
            Applied::Trouble(f) => f,
            other => panic!("refused at the estimate: {other:?}"),
        }
    };
    let at = |u: &str| app::chainx::Endpoint::at(31337, app::chainx::NodeAddr::new(u));
    let none = estimate(vec![app::chainx::Endpoint::at(1, app::chainx::NodeAddr::new(&other.url))]);
    assert_eq!(none.which(), Some(Known::NoEndpoint), "{none:?}");
    let alone = estimate(vec![at(&gone)]);
    let beside = estimate(vec![at(&gone), at(&other.url)]);
    assert_eq!(alone.which(), beside.which(), "two forms, one answer: {alone:?} / {beside:?}");
    assert!(beside.tail().contains(&other.url), "the other chain's node is named: {}", beside.tail());
    let wrong = estimate(vec![at(&other.url)]);
    assert_eq!(wrong.which(), Some(Known::WrongChain), "{wrong:?}");
    assert!(other.asked("eth_estimateGas").is_empty() && other.asked("eth_sendRawTransaction").is_empty(), "the other chain's node never estimates or takes a send");
    let poor = node(|m, b| chain(m, b, "\"0x0\""));
    let mut shell = bench("node_table_reads-a4-poor", &[&poor]);
    let id = shell.next_batch_here(1).first().cloned().expect("a queued entry");
    let _ = super::send_gates::send(&mut shell);
    let disk = app::queue::Queue::read(shell.home.as_ref().expect("a home")).expect("the queue reads");
    let code = app::ledgerx::refusal_of(&id, &disk).map(str::to_string);
    assert_eq!(code.as_deref(), Some(Known::InsufficientFunds.as_str()), "the refusal's code kept with the entry");
    assert_eq!(code.as_deref().and_then(Known::of_str).map(Known::what), Some(Known::InsufficientFunds.what()), "said in the table's words");
    assert_eq!(app::ledgerx::refusal_of("0x00", &disk), None, "an entry not refused says nothing");
    tidy();
}

#[test]
fn a_receipt_this_home_holds_is_on_chain_while_the_node_lags() {
    if super::alone_in(module_path!(), "a_receipt_this_home_holds_is_on_chain_while_the_node_lags") {
        return;
    }
    fn lagging(m: &str, b: &str) -> Reply {
        match m {
            "eth_getTransactionReceipt" => Reply::Result("{\"status\":\"0x1\",\"blockNumber\":\"0x30\"}".into()),
            "eth_getTransactionByHash" => Reply::Result(format!("{{\"hash\":\"{}\",\"blockNumber\":\"0x30\",\"from\":\"0x{}\",\"input\":\"0x\"}}", first_param(b), "11".repeat(20))),
            _ => chain(m, b, PLENTY),
        }
    }
    let (n, n2) = (node(lagging), node(lagging));
    let mut shell = bench("node_table_reads-a2", &[&n, &n2]);
    let _ = apply(&mut shell, Action::Audit);
    let audited = landed(&mut shell, Kind::Audit);
    let read = shell.audit.as_ref().map(|a| (a.label.clone(), a.asked, a.unanswered.clone(), a.mark, shell.book_mark));
    assert!(shell.audit_in_step(), "the audit is in step with the ledger it read: {read:?} {audited:?}");
    let id = shell.next_batch_here(1).first().cloned().expect("a queued entry");
    let sent = super::send_gates::send(&mut shell);
    assert!(matches!(sent, Ok(Done::Submitted { .. })), "{sent:?}");
    let got = landed(&mut shell, Kind::Anchor).expect("the receipt landed");
    assert!(matches!(got, Ok(Done::Anchored { confirmed: true, .. })), "{got:?}");
    let on = shell.on_chain();
    assert!(on.anywhere(&id) && on.on(31337, &id), "on chain by this home's receipt");
    assert!(shell.audit_in_step(), "a batch landing does not make the audit behind");
    if shell.tasks.in_flight(Kind::Audit) {
        let _ = landed(&mut shell, Kind::Audit);
    }
    let _on = shell.on_chain();
    let at = shell.audit.as_ref().map(|a| a.at).unwrap_or_default();
    assert!(!shell.audit_lags(at + 1.0), "not before the pause");
    assert!(shell.audit_lags(at + app::shell::AUDIT_LAG_AGAIN), "the report finds the received entry unanchored: asked again");
    let _ = apply_settled(&mut shell, Action::Annotate { subject: String::new(), note_md: "more".into() });
    let _ = apply(&mut shell, Action::ReadLedger);
    let _ = landed(&mut shell, Kind::Ledger);
    assert!(!shell.audit_in_step(), "an entry the report never read");
    let newest = shell.rows.as_ref().and_then(|(r, _)| r.first()).map(|r| r.id.clone()).expect("the newest row");
    shell.queue.blocks.push(app::queue::Block { id: newest, tx: id.clone(), chain: 31337, block: 0x31 });
    assert!(shell.audit_in_step(), "every entry the report did not read has this home's receipt");
    tidy();
}

#[test]
fn a_marked_homes_tail_is_asked_again_when_its_ledger_changes() {
    if super::alone_in(module_path!(), "a_marked_homes_tail_is_asked_again_when_its_ledger_changes") {
        return;
    }
    let n = this_node();
    let laid = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("node_table_reads-a1", &[&laid]);
    let spec = format!("{}={}", this(), n.url);
    shell.commit_settings(|s| {
        s.put_write_specs(this(), app::key::Address([0x11; 20]), 0, std::slice::from_ref(&spec));
    }).expect("saved");
    shell.endpoints = vec![app::chainx::Endpoint::at(this(), app::chainx::NodeAddr::new(&n.url))];
    let home = app::home::Home::bare(shell.home.as_ref().map(|h| h.root().to_path_buf()).expect("a home"));
    let marked = app::restorex::State::NewerElsewhere { missing: 1, lacks: Vec::new() };
    app::restorex::write(&home, &marked).expect("marked");
    shell.unfetched = Some(marked.clone());
    shell.seat_identities(app::register::view().ok());
    shell.tail_asked = Some(shell.book_mark);
    let _ = shell.drain_at(1.0);
    assert!(!shell.tasks.in_flight(Kind::Fetch), "nothing changed, nothing asked");
    let look_lands = |shell: &mut app::shell::Shell, now: f64| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while shell.tasks.in_flight(Kind::Look) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let _ = shell.drain_at(now);
        }
    };
    look_lands(&mut shell, 1.0);
    shell.seen_entries = Some(0);
    let _ = shell.drain_at(100.0);
    look_lands(&mut shell, 100.0);
    assert!(shell.tasks.in_flight(Kind::Fetch) && shell.fetch_checks_tail, "the tail is asked again");
    let got = landed(&mut shell, Kind::Fetch).expect("the tail landed");
    assert!(matches!(got, Ok(Done::TailChecked { .. })), "{got:?}");
    assert_eq!(shell.unfetched, None, "passed: the mark is lifted");
    assert_eq!(app::restorex::read(&home).ok().flatten(), None, "and off the disk");
    fn audit_lands(shell: &mut app::shell::Shell, home: &app::home::Home, marked: app::restorex::State, label: galeed::tokens::Label, now: f64) -> bool {
        app::restorex::write(home, &marked).expect("marked again");
        shell.unfetched = Some(marked.clone());
        shell.tail_asked = Some(shell.book_mark);
        let complete = label == galeed::tokens::Label::Complete;
        let report = galeed::json::Value::Obj(vec![("anchored".into(), galeed::json::Value::Arr(Vec::new())), ("missing".into(), galeed::json::Value::Arr(Vec::new()))]);
        let label = label.as_str().to_string();
        let _ = shell.tasks.spawn(Kind::Audit, move || Ok(Done::Audited { label, complete, broken: false, entries: 2, report, unanswered: Vec::new(), unproven: Vec::new(), asked: 1, single_source: false, fragment: galeed::json::Value::Null, recounted: false }));
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if shell.drain_at(now).iter().any(|o| o.kind == Kind::Audit) {
                let asked = shell.tasks.in_flight(Kind::Fetch);
                let _ = landed(shell, Kind::Fetch);
                return asked;
            }
            assert!(Instant::now() < until, "the audit landed");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(audit_lands(&mut shell, &home, marked.clone(), galeed::tokens::Label::Complete, 200.0), "complete, nothing missing: asked again");
    assert_eq!(shell.unfetched, None, "and the pass lifts the mark");
    assert!(!audit_lands(&mut shell, &home, marked, galeed::tokens::Label::Gaps, 300.0), "with gaps: not asked");
    tidy();
}

#[test]
fn the_chain_is_read_again_when_the_node_table_changes() {
    if super::alone_in(module_path!(), "the_chain_is_read_again_when_the_node_table_changes") {
        return;
    }
    let (a, b) = (this_node(), this_node());
    let laid = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("node_table_reads-c16", &[&laid]);
    shell.settings.put_write(this(), app::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
    let specs = |ns: &[&Node]| ns.iter().map(|n| format!("{}={}", this(), n.url)).collect::<Vec<_>>().join(" ");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&a, &b]) }), Applied::Endpoints(2)));
    assert!(shell.chain.is_none(), "the reading over the table before is gone");
    let got = landed(&mut shell, Kind::Chain).expect("read again");
    assert!(matches!(got, Ok(Done::Chain { sources: 2, .. })), "both nodes now: {got:?}");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&a]) }), Applied::Endpoints(1)));
    assert!(shell.chain.is_none());
    let got = landed(&mut shell, Kind::Chain).expect("read again");
    assert!(matches!(got, Ok(Done::Chain { sources: 1, .. })), "one node now, never \"2 agree\": {got:?}");
    assert_eq!(shell.tasks.started_over(Kind::Chain), None, "landed, none in flight names no table");
    assert!(matches!(apply(&mut shell, Action::ReadChain), Applied::Started(Kind::Chain)));
    let old = shell.tasks.started_over(Kind::Chain);
    assert!(old.is_some(), "the reading in flight names the table it started over");
    assert!(matches!(apply(&mut shell, Action::ReadChain), Applied::Refused(Kind::Chain)), "one in flight: nothing starts");
    assert_eq!(shell.tasks.started_over(Kind::Chain), old, "the table unmoved: the one in flight is the old reading");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&a, &b]) }), Applied::Endpoints(2)));
    assert!(shell.tasks.started_over(Kind::Chain) > old, "the table moved: the reading in flight started over a later one");
    let until = Instant::now() + Duration::from_secs(60);
    while shell.tasks.started_over(Kind::Chain).is_some() && Instant::now() < until {
        let _ = shell.drain();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(shell.tasks.started_over(Kind::Chain), None, "both landed, none in flight names no table");
    assert!(matches!(shell.chain, Some(Done::Chain { sources: 2, .. })), "the old table's reading set nothing");
    tidy();
}

#[test]
fn the_exit_gate_leaves_out_a_node_of_another_chain_however_late_it_says_so() {
    if super::alone_in(module_path!(), "the_exit_gate_leaves_out_a_node_of_another_chain_however_late_it_says_so") {
        return;
    }
    let live = node(|m, b| chain(m, b, PLENTY));
    let late = node(|m, b| match m {
        "eth_chainId" => {
            std::thread::sleep(std::time::Duration::from_millis(300));
            Reply::Result("\"0x1\"".into())
        }
        "eth_blockNumber" => Reply::Result("\"0x100000\"".into()),
        _ => chain(m, b, PLENTY),
    });
    let mut shell = bench("t103-gate-serving-late", &[&live]);
    app::chainx::forget_serving();
    shell.endpoints.push(app::chainx::Endpoint::at(31337, late.url.clone()));
    let ask = app::exitgate::ask_of(&shell).expect("the gate's question");
    let got = app::exitgate::read(&ask);
    assert!(got.is_ok(), "the node of another chain, slower to say so, is still left out: {:?}", got.err().map(|f| f.raw()));
    tidy();
}

#[test]
fn the_exit_gate_reads_over_the_nodes_that_serve_the_chain() {
    if super::alone_in(module_path!(), "the_exit_gate_reads_over_the_nodes_that_serve_the_chain") {
        return;
    }
    let live = node(|m, b| chain(m, b, PLENTY));
    let far = node(|m, b| match m {
        "eth_chainId" => Reply::Result("\"0x1\"".into()),
        "eth_blockNumber" => Reply::Result("\"0x100000\"".into()),
        _ => chain(m, b, PLENTY),
    });
    let mut shell = bench("t103-gate-serving", &[&live]);
    app::chainx::forget_serving();
    shell.endpoints.push(app::chainx::Endpoint::at(31337, far.url.clone()));
    let ask = app::exitgate::ask_of(&shell).expect("the gate's question");
    let got = app::exitgate::read(&ask);
    assert!(got.is_ok(), "read over the node that serves the chain: {:?}", got.err().map(|f| f.raw()));
    tidy();
}

#[test]
fn an_earlier_chain_whose_nodes_disagree_holds_the_export_by_that_name_and_the_anchoring_goes_on() {
    if super::alone_in(module_path!(), "an_earlier_chain_whose_nodes_disagree_holds_the_export_by_that_name_and_the_anchoring_goes_on") {
        return;
    }
    const EARLIER: u64 = 560_048;
    let live = node(|m, b| chain(m, b, PLENTY));
    let at = |head: &'static str| {
        node(move |m, b| match m {
            "eth_chainId" => Reply::Result(format!("\"0x{EARLIER:x}\"")),
            "eth_blockNumber" => Reply::Result(format!("\"{head}\"")),
            _ => chain(m, b, PLENTY),
        })
    };
    let (low, high) = (at("0x40"), at("0x100000"));
    let mut shell = bench("t104-gate-earlier-disagree", &[&live]);
    let laid = shell.commit_settings(|s| {
        s.put_chain(galeed_seal::ground::Chain { nodes: vec![low.url.clone(), high.url.clone()], ..galeed_seal::ground::Chain::new(EARLIER, galeed_seal::ground::Standing::Earlier, [0x12; 20], 0) });
    });
    assert!(laid.is_ok(), "the earlier chain is laid: {laid:?}");
    shell.endpoints.extend([app::chainx::Endpoint::at(EARLIER, low.url.clone()), app::chainx::Endpoint::at(EARLIER, high.url.clone())]);
    let home = app::home::Home::bare(shell.home.as_ref().expect("a home").root().to_path_buf());
    let id = shell.queue.items.first().map(|q| q.id.clone()).expect("an entry waits to be anchored");
    let placed = app::queue::amend(&home, |q| {
        q.anchored_out_on(std::slice::from_ref(&id), EARLIER);
    });
    assert!(placed.is_ok(), "the entry is placed as sent on the earlier chain: {:?}", placed.err().map(|f| f.raw()));
    shell.queue = app::queue::Queue::read(&home).expect("the queue");
    app::chainx::forget_serving();
    let ask = app::exitgate::ask_of(&shell).expect("the gate's question");
    let held = app::exitgate::pass(&ask).err().expect("an export touching that entry is held");
    assert_eq!(held.which(), Some(Known::Disagree), "the export is held because the earlier chain's nodes disagree, not as unreachable: {}", held.raw());
    assert!(app::exitgate::pass_touching(&ask, &app::exitgate::Touches::None).is_ok(), "a send to the chain written to touches none of the entries on the earlier chain and goes on");
    match apply_settled(&mut shell, Action::EstimateGas { count: 1 }) {
        Applied::Gas { count: 1, .. } => {}
        other => panic!("the batch is estimated again: {other:?}"),
    }
    let sent = super::send_gates::send(&mut shell);
    assert!(sent.is_ok(), "the anchoring goes out on the chain written to: {:?}", sent.err().map(|f| f.raw()));
    assert!(!live.raws().is_empty(), "something went to the chain written to");
    tidy();
}
