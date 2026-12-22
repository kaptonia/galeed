use galeed::json::Value;
use galeed_anchor::codehash::{self, CodeCheck};
use galeed_chain::endpoints::{Endpoints, Nodes};
use galeed_chain::rpc::{Broke, Endpoint, Trouble};
use galeed_chain::wire::W;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CODE: &str = "\"0x60806040\"";
const ADDRESS: [u8; 20] = [0xab; 20];

type Rule = dyn Fn(&str, usize) -> Result<String, Trouble> + Send + Sync;

struct Fake {
    place: String,
    rule: Arc<Rule>,
    asked: Arc<AtomicUsize>,
}

impl Endpoint for Fake {
    fn call(&mut self, method: &str, _: &Value) -> Result<W, Trouble> {
        let n = if method == codehash::CODE_METHOD { self.asked.fetch_add(1, Ordering::SeqCst) } else { 0 };
        (self.rule)(method, n).map(|s| galeed_chain::wire::parse(s.as_bytes()).expect("a fake answer reads"))
    }
    fn name(&self) -> String {
        self.place.clone()
    }
    fn place(&self) -> String {
        self.place.clone()
    }
}

fn want() -> [u8; 32] {
    galeed::cryptox::keccak256(&galeed::hexform::decode("0x60806040").expect("hex"))
}

fn steady(head: u64) -> Arc<Rule> {
    Arc::new(move |method, _| Ok(if method == "eth_blockNumber" { format!("\"0x{head:x}\"") } else { CODE.to_string() }))
}

fn other(head: u64, code: impl Fn(usize) -> Result<String, Trouble> + Send + Sync + 'static) -> Arc<Rule> {
    Arc::new(move |method, n| if method == "eth_blockNumber" { Ok(format!("\"0x{head:x}\"")) } else { code(n) })
}

struct Read {
    check: CodeCheck,
    took: Duration,
    asked_other: usize,
}

fn read(tag: &str, first: Arc<Rule>, second: Arc<Rule>) -> Read {
    let (a, b) = (format!("{tag}-a"), format!("{tag}-b"));
    let asked = Arc::new(AtomicUsize::new(0));
    let (seen, b2) = (asked.clone(), b.clone());
    let nodes = Nodes::new(move |name| {
        let (rule, asked) = if name == b2 { (second.clone(), seen.clone()) } else { (first.clone(), Arc::new(AtomicUsize::new(0))) };
        (name.to_string(), Ok(Box::new(Fake { place: name.to_string(), rule, asked }) as Box<dyn Endpoint + Send>))
    });
    let eps = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":["{a}","{b}"]}}]}}"#).as_bytes()).expect("the table reads");
    let started = Instant::now();
    let check = codehash::verify(&nodes, &eps, 1, &ADDRESS, &want());
    Read { check, took: started.elapsed(), asked_other: asked.load(Ordering::SeqCst) }
}

fn node_says(words: &str) -> Trouble {
    Trouble::Node(words.to_string())
}

const NOT_FOUND: &str = r#"{"code":-32000,"message":"block not found"}"#;
const RATE_LIMITED: &str = r#"{"code":-32005,"message":"rate limit exceeded"}"#;

fn named_with_words(check: &CodeCheck, node: &str, words: &str) -> bool {
    matches!(check, CodeCheck::Unavailable { who, .. } if who.iter().any(|(e, s)| e == node && s.contains(words)))
}

#[test]
fn one_form_a_node_that_has_not_got_the_block_yet_is_waited_for_and_both_agree() {
    let r = read("b1a-late", steady(0x10), other(0x10, |n| if n < 2 { Err(node_says(NOT_FOUND)) } else { Ok(CODE.to_string()) }));
    println!("form 1 · block not found twice, then there: {:?}, {} ms, asked the late node {}", r.check, r.took.as_millis(), r.asked_other);
    assert_eq!(r.check, CodeCheck::Match { code_hash: want() }, "the late node is waited for through the table for falling behind, never left as one source");
    assert!(r.took >= Duration::from_millis(750) && r.asked_other == 3, "waited 250 and 500 ms before the third ask: {} ms, {} asks", r.took.as_millis(), r.asked_other);
}

#[test]
fn two_form_a_node_rate_limited_throughout_leaves_one_source_after_the_limit_table_and_is_named_with_its_words() {
    let r = read("b1a-limited", steady(0x10), other(0x10, |_| Err(node_says(RATE_LIMITED))));
    println!("form 2 · rate limited at every ask: {:?}, {} ms, asked the limited node {}", r.check, r.took.as_millis(), r.asked_other);
    assert_eq!(r.check.kind(), "unavailable", "one source carries no code check");
    assert!(named_with_words(&r.check, "b1a-limited-b", "rate limit exceeded"), "the node that did not answer and what it said: {:?}", r.check);
    assert!(r.took >= Duration::from_millis(1200), "the limit table is waited out first, 300 and 900 ms: {} ms", r.took.as_millis());
    let r = read("b1a-limited-twice", steady(0x10), other(0x10, |n| if n < 2 { Err(node_says(RATE_LIMITED)) } else { Ok(CODE.to_string()) }));
    println!("form 2 · rate limited twice, then answers: {:?}, {} ms", r.check, r.took.as_millis());
    assert_eq!(r.check, CodeCheck::Match { code_hash: want() }, "a node limited for a moment answers within the limit table");
}

#[test]
fn three_form_a_slow_node_is_waited_for_and_only_one_past_its_deadline_is_left_out_at_once() {
    let r = read("b1a-slow", steady(0x10), other(0x10, |_| {
        std::thread::sleep(Duration::from_millis(1500));
        Ok(CODE.to_string())
    }));
    println!("form 3 · slow 1.5 s: {:?}, {} ms", r.check, r.took.as_millis());
    assert_eq!(r.check, CodeCheck::Match { code_hash: want() }, "with two nodes the question waits for both: two alike are needed");
    assert!(r.took >= Duration::from_millis(1500));
    let r = read("b1a-past-deadline", steady(0x10), other(0x10, |_| Err(Trouble::Transport(Broke::Late { node: "b1a-past-deadline-b".into(), deadline: Duration::from_secs(30) }))));
    println!("form 3 · past its deadline: {:?}, {} ms", r.check, r.took.as_millis());
    assert_eq!(r.check.kind(), "unavailable");
    assert!(matches!(&r.check, CodeCheck::Unavailable { reading, .. } if reading == "single-source"), "{:?}", r.check);
    assert!(matches!(&r.check, CodeCheck::Unavailable { who, .. } if who.iter().any(|(e, s)| e == "b1a-past-deadline-b" && !s.is_empty())), "named with what was heard: {:?}", r.check);
}

#[test]
fn four_form_a_node_one_or_two_blocks_ahead_or_behind_is_read_at_the_block_both_reached() {
    for (tag, a, b) in [("b1a-ahead", 0x10u64, 0x12u64), ("b1a-behind", 0x12, 0x10), ("b1a-one", 0x10, 0x11)] {
        let r = read(tag, steady(a), steady(b));
        println!("form 4 · heads {a:#x} and {b:#x}: {:?}, {} ms", r.check, r.took.as_millis());
        assert_eq!(r.check, CodeCheck::Match { code_hash: want() }, "{tag}: the block asked is one both heads reached");
        assert!(r.took < Duration::from_millis(250), "{tag}: no wait: {} ms", r.took.as_millis());
    }
}
