use galeed_chain::json::Value;
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::scan::{logs_agreed, LogFilter, Topic};
use galeed_chain::wire::{self, W};
use galeed_chain::{action, endpoints, node, send, settled};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REG: [u8; 20] = [0x11; 20];
const ME: [u8; 20] = [0x22; 20];
const ENTRY: [u8; 32] = [0xa1; 32];
const TX: [u8; 32] = [0x01; 32];

fn hex(b: &[u8]) -> String {
    galeed::hexform::encode(b)
}

fn word(a: &[u8; 20]) -> String {
    format!("0x{}{}", "00".repeat(12), &hex(a)[2..])
}

type Asked = Arc<Mutex<Vec<Value>>>;

struct Chain {
    name: &'static str,
    slow: Duration,
    log: String,
    topics: Vec<String>,
    asked: Asked,
}

impl Chain {
    fn with_one_entry(name: &'static str, slow: Duration) -> Chain {
        let t0 = hex(&galeed::cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes()));
        let topics = vec![t0, word(&ME), hex(&ENTRY)];
        let log = format!(
            r#"{{"address":"{}","blockHash":"{}","blockNumber":"0x10","data":"0x","logIndex":"0x0","topics":["{}"],"transactionHash":"{}","transactionIndex":"0x0"}}"#,
            hex(&REG),
            hex(&[0x07; 32]),
            topics.join("\",\""),
            hex(&TX)
        );
        Chain { name, slow, log, topics, asked: Asked::default() }
    }

    fn matches(&self, filter: &Value) -> bool {
        let at = |k: &str| filter.member(k).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok());
        if at("fromBlock").is_some_and(|b| b > 0x10) || at("toBlock").is_some_and(|b| b < 0x10) {
            return false;
        }
        let Some(Value::Arr(want)) = filter.member("topics") else { return true };
        want.iter().zip(&self.topics).all(|(w, has)| match w {
            Value::Str(s) => s == has,
            Value::Arr(any) => any.iter().any(|x| x.as_str() == Some(has)),
            _ => true,
        })
    }
}

impl Endpoint for Chain {
    fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
        let said = match method {
            "eth_blockNumber" => "\"0x64\"".to_string(),
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_getLogs" => {
                std::thread::sleep(self.slow);
                let filter = params.as_arr().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
                self.asked.lock().unwrap().push(filter.clone());
                if self.matches(&filter) { format!("[{}]", self.log) } else { "[]".to_string() }
            }
            "eth_getBlockByNumber" => format!(r#"{{"hash":"{}","number":"0x10"}}"#, hex(&[0x07; 32])),
            _ => return Err(Trouble::Node("refused".into())),
        };
        Ok(wire::parse(said.as_bytes()).expect("a wire value"))
    }
    fn name(&self) -> String {
        self.name.into()
    }
    fn place(&self) -> String {
        self.name.into()
    }
}

#[test]
fn an_entry_already_on_chain_under_this_products_anchor_is_found_by_every_question_asked_before_a_send() {
    let mut at = Chain::with_one_entry("http://one.test", Duration::ZERO);
    let found = vec![send::OnChain { hash: ENTRY, tx: TX, block: 0x10 }];
    assert_eq!(send::on_chain(&mut at, 1, &[REG], &ME, &[ENTRY], 0).expect("answered"), found, "victim: a judge whose entry is on chain, anchored again and paid for again because the question looked for another product's event and heard \"not there\"");
    assert_eq!(send::held_among(&mut at, 1, &[REG], &[ME], &ME, &[ENTRY], 0, None, "http://one.test").expect("answered").found, found);
    assert_eq!(send::latest_among(&mut at, 1, &[REG], &[ME], &[ME], &[ENTRY], 0, None, "http://one.test").expect("answered"), Some(0x10));
    let ahead = send::held_among_asks(&at, 1, &[REG], &[ME], 0, 0x64, "http://one.test");
    assert_eq!(ahead.len(), 1);
    assert!(ahead.iter().all(|(m, p)| *m == "eth_getLogs" && p.as_arr().and_then(|a| a.first()).is_some_and(|f| at.matches(f))), "what is asked ahead is the question asked after: {ahead:?}");
}

fn two(first: Duration, second: Duration) -> Vec<Box<dyn Endpoint + Send>> {
    vec![Box::new(Chain::with_one_entry("http://first.test", first)), Box::new(Chain::with_one_entry("http://second.test", second))]
}

fn of_the_registry() -> LogFilter {
    LogFilter { addresses: vec![REG], topics: vec![Topic::Any] }
}

#[test]
fn an_account_read_waits_for_its_second_node_while_the_rest_of_the_action_keeps_its_own_grace() {
    let first = Duration::from_millis(300);
    let past = first + endpoints::GRACE_LEAST + Duration::from_millis(300);
    let _action = action::open(None);
    let carried = action::current().map(|a| a.worker());
    let slow = std::thread::spawn(move || action::within(carried, || logs_agreed(two(first, past), 1, &of_the_registry(), 0, 0x64)));
    std::thread::sleep(Duration::from_millis(100));
    let quick = logs_agreed(two(Duration::ZERO, Duration::ZERO), 10, &of_the_registry(), 0, 0x64);
    assert!(quick.agreed, "another chain's read in the same action ends first");
    let got = slow.join().expect("read");
    assert_eq!((got.agreed, got.answered), (true, 2), "victim: one whose gate says one witness because a node answered after the grace a shown page gives");
    assert_eq!(endpoints::grace_after(Duration::ZERO), endpoints::GRACE_LEAST, "victim: one whose send then waits out every slow node, asked after the ledger was read in the same action");
    endpoints::set_grace(Some(Duration::from_millis(50)));
    assert!(logs_agreed(two(Duration::ZERO, Duration::from_millis(200)), 1, &of_the_registry(), 0, 0x64).agreed);
    assert_eq!(endpoints::grace_after(Duration::ZERO), Duration::from_millis(50), "a grace given before stands after");
}

#[test]
fn a_read_only_shown_goes_by_the_grace() {
    let _action = action::open(None);
    endpoints::set_grace(Some(Duration::from_millis(50)));
    let _shown = galeed_chain::nodes::shown();
    let got = logs_agreed(two(Duration::ZERO, Duration::from_millis(400)), 1, &of_the_registry(), 0, 0x64);
    assert_eq!((got.agreed, got.answered), (false, 1), "victim: one looking at a page held up by its slowest node");
}

#[test]
fn tables_of_log_indexes_given_one_after_another_are_read_together() {
    let table = |chain: u64, url: &str, seeded: bool| node::IndexTable { nodes: vec![(chain, url.into())], seeded: if seeded { vec![(chain, url.into())] } else { Vec::new() } };
    let (one, ten, more) = ("https://logs.one.test/x", "https://logs.ten.test/x", "https://logs.more.test/x");
    let _action = action::open(None);
    node::read_index_table(table(1, one, true));
    let also = |t: node::IndexTable| action::read_logs_also(action::LogIndexes { nodes: t.nodes, seeded: t.seeded, open: Arc::new(node::index_at) });
    also(table(10, ten, false));
    also(table(1, more, false));
    also(table(1, one, false));
    let public = endpoints::place_of("https://node.example/");
    let own = endpoints::place_of("http://127.0.0.1:8545/");
    assert_eq!(action::log_indexes_of(1, &public), [one, more], "victim: one reading several chains whose first chain falls back to public nodes for its logs");
    assert_eq!(action::log_indexes_of(1, &own), [more], "a seeded one stays seeded");
    assert_eq!(action::log_indexes_of(10, &own), [ten]);
    let behind = action::open_behind(None);
    also(table(10, more, false));
    assert_eq!((action::log_indexes_of(1, &public).len(), action::log_indexes_of(10, &own).len()), (2, 2), "an action opened behind adds to what it took over");
    drop(behind);
    assert_eq!(action::log_indexes_of(10, &own), [ten]);
}

#[test]
fn a_transaction_past_the_familys_anchor_gas_is_estimated_and_priced_under_this_products_ceiling() {
    let gas = |n: u64| send::estimate_gas(|| Ok::<u64, ()>(1), |_| Ok(Value::Str(format!("0x{n:x}"))), Value::Null, |_| false);
    assert_eq!(gas(300_000), Ok(300_000), "victim: one anchoring a long entry, opening a split or writing to a venue, refused at a ceiling that is another product's");
    assert_eq!(gas(send::GAS_LIMIT + 1), Err(send::NoGas::OverCap(u128::from(send::GAS_LIMIT) + 1)));
    assert_eq!((send::limit_for(300_000), send::limit_for(11_184_810), send::limit_for(11_184_811), send::limit_for(u64::MAX)), (450_000, 16_777_215, 1 << 24, 1 << 24));
    for f in [send::fallback(), send::fees_of(Some(1), Some(1)), send::fees_of(None, None), node::fees(&[], 1).0, node::fee_reading(&[], 1).fees] {
        assert_eq!(f.gas_limit, 1 << 24, "{f:?}");
        assert_eq!(send::with_estimate(f, 300_000).gas_limit, 450_000);
    }
    assert_eq!(send::fee_cap_wei(), u128::from(send::MAX_FEE) << 24);
}

#[test]
fn every_chain_this_product_knows_is_known_to_the_reader_under_it() {
    for r in galeed_chain::deploy::ROWS {
        let table = endpoints::place_of(r.nodes[0]);
        let _action = action::open(None);
        node::read_index_table(node::IndexTable { nodes: vec![(r.chain_id, "https://logs.test/x".into())], seeded: vec![(r.chain_id, "https://logs.test/x".into())] });
        assert_eq!(action::log_indexes_of(r.chain_id, &table), ["https://logs.test/x"], "{}: victim: one on a chain this product ships whose preset log index is passed over", r.name);
        assert_eq!(galeed_chain::settled::margin_of(r.chain_id), galeed_chain::deploy::blocks_in(r.chain_id, galeed_chain::settled::MARGIN_MS), "{}: one pace of blocks", r.name);
    }
}

#[derive(Default)]
struct Shelf(Mutex<std::collections::BTreeMap<String, Vec<u8>>>);

impl settled::Keep for Shelf {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(part).cloned()
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), settled::Unkept> {
        self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
        Ok(())
    }
    fn parts(&self) -> Vec<String> {
        self.0.lock().unwrap().keys().cloned().collect()
    }
}

#[test]
fn the_logs_an_earlier_version_kept_are_read_back_and_kept_on_under_the_name_it_gave_them() {
    assert_eq!(settled::FORM, "galeed.settled-logs/2");
    let shelf = Arc::new(Shelf::default());
    let kept = |s: &Shelf| s.0.lock().unwrap().values().map(|v| String::from_utf8_lossy(v).into_owned()).collect::<Vec<_>>();
    let read = |to: u64| {
        let (a, b) = (Chain::with_one_entry("http://kept-a.test", Duration::ZERO), Chain::with_one_entry("http://kept-b.test", Duration::ZERO));
        let asked = a.asked.clone();
        let _action = action::open(Some(shelf.clone()));
        let got = logs_agreed(vec![Box::new(a), Box::new(b)], 1, &of_the_registry(), 0, to);
        assert!(got.agreed, "{:?}", got.refused);
        let from: Vec<String> = asked.lock().unwrap().iter().filter_map(|f| f.member("fromBlock").and_then(Value::as_str).map(str::to_string)).collect();
        (got.logs.len(), from)
    };
    assert_eq!(read(0x1000), (1, vec!["0x0".to_string()]));
    let first = kept(&shelf);
    assert!(!first.is_empty() && first.iter().all(|t| t.contains("\"form\":\"galeed.settled-logs/2\"") && !t.contains("zikaron")), "victim: one who goes back to the version before and finds every log read again from the first block: {first:?}");
    let (logs, from) = read(0x1000);
    assert_eq!(logs, 1);
    assert!(!from.contains(&"0x0".to_string()), "victim: one whose machine already holds these logs, every one of them asked for again after an update: {from:?}");
}

#[test]
fn the_snapshots_reading_crates_are_named_only_where_this_product_wraps_them() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut dirs, mut seen, mut off) = (vec![crates.clone()], 0, Vec::new());
    let shells = [
        "galeed-net/src/lib.rs", "galeed-together/src/lib.rs", "galeed-chain/src/lib.rs", "galeed-chain/src/action.rs", "galeed-chain/src/carried.rs", "galeed-chain/src/judge.rs", "galeed-chain/src/node.rs", "galeed-chain/src/nonce.rs", "galeed-chain/src/patience.rs", "galeed-chain/src/said.rs",
        "galeed-chain/src/scan.rs", "galeed-chain/src/send.rs", "galeed-chain/src/settled.rs", "galeed-chain/src/wire.rs",
    ];
    let past = ["zikaron_net::", "zikaron_anchor::", "zikaron_together::", "zikaron_os::", "Limits::from_env(", "host_is(", "compare_by(", "open_nodes_with(", "Fees::of(", "Fees::fallback(", "Fees::with_estimate(", ".with_estimate(", "Https::new(", "Rest::open("];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(&crates).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                if rel.split('/').count() != 2 || rel.ends_with("/src") {
                    dirs.push(p);
                }
                continue;
            }
            if p.extension().is_none_or(|x| x != "rs") || shells.contains(&rel.as_str()) {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&p).expect("a source file");
            off.extend(past.iter().filter(|n| text.contains(**n)).map(|n| format!("{rel}: {n}")));
            if text.contains("Http::new(") && !text.contains("struct Http ") {
                off.push(format!("{rel}: Http::new("));
            }
        }
    }
    assert!(seen > 300, "{seen}");
    assert!(off.is_empty(), "victim: one whose request goes out under another product's name, whose nodes are compared by another product's facts, or whose transaction is held to another product's gas ceiling, because a file reached past the wrapper: {off:#?}");
}

type Opens = fn() -> bool;

const OPENERS: [(&str, Opens); 5] = [
    ("the desk's own https line", || node::https("https://node.example/x").is_some()),
    ("a node by its address", || node::endpoint_at("https://node.example/x").is_some()),
    ("this product's own reader", || galeed_chain::body::open("https://node.example/x").is_ok()),
    ("a REST service", || galeed_chain::rest::open("https://api.example/v1#rest=1", |_| Trouble::Node(String::new())).is_some()),
    ("a REST service through this product's own reader", || galeed_chain::body::open("https://api.example/v1#rest=1").is_ok()),
];

#[test]
fn whichever_transport_a_process_makes_first_this_products_name_alone_does_not_pass_for_the_lock() {
    const WHICH: &str = "GALEED_TEST_OPENER";
    if let Some(i) = std::env::var(WHICH).ok().and_then(|i| i.parse::<usize>().ok()) {
        assert!(OPENERS[i].1(), "opened");
        return;
    }
    let (ours, theirs) = (galeed_net::LOOPBACK_ONLY_NAME, galeed_net::LOOPBACK_ONLY_VAR);
    for (i, (which, _)) in OPENERS.iter().enumerate() {
        let run = |both: bool| {
            let mut c = std::process::Command::new(std::env::current_exe().expect("this test"));
            c.args(["--exact", "whichever_transport_a_process_makes_first_this_products_name_alone_does_not_pass_for_the_lock", "--nocapture"]).env(WHICH, i.to_string()).env(ours, "1");
            if both { c.env(theirs, "1") } else { c.env_remove(theirs) };
            let out = c.output().expect("run");
            (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout))
        };
        let (ok, said) = run(false);
        assert!(!ok && said.contains(&format!("{ours} is set without {theirs}")), "{which}; victim: a test process held to this machine by the name it knows, whose first question goes out to a public node: {said}");
        let (ok, said) = run(true);
        assert!(ok, "{which}: {said}");
    }
}
