use galeed_chain::json::Value;
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::send::{confirm_each, Confirm};
use galeed_chain::wire::{self, Body, W};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy)]
enum Gives {
    After(usize, u64),
    Never,
    Unfinished,
}

struct Node {
    name: &'static str,
    gives: Gives,
    receipts: Arc<AtomicUsize>,
    heads: Arc<AtomicUsize>,
}

impl Node {
    fn answer(&mut self, method: &str) -> Result<W, Trouble> {
        match method {
            "eth_blockNumber" => {
                self.heads.fetch_add(1, Ordering::SeqCst);
                Ok(W::of(Body::Str("0x20".into())))
            }
            _ => {
                let n = self.receipts.fetch_add(1, Ordering::SeqCst);
                let receipt = |b: u64| wire::parse(format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x{b:x}\",\"status\":\"0x1\"}}", "ab".repeat(32)).as_bytes()).expect("json");
                Ok(match self.gives {
                    Gives::After(k, b) if n >= k => receipt(b),
                    Gives::Unfinished => wire::parse(br#"{"blockNumber":"0x11"}"#).expect("json"),
                    _ => W::of(Body::Null),
                })
            }
        }
    }
}

impl Endpoint for Node {
    fn call(&mut self, method: &str, _: &Value) -> Result<W, Trouble> {
        self.answer(method)
    }
    fn call_within(&mut self, method: &str, _: &Value, _: Duration) -> Result<W, Trouble> {
        self.answer(method)
    }
    fn name(&self) -> String {
        self.name.into()
    }
    fn place(&self) -> String {
        format!("http://{}.agreeing.test", self.name)
    }
}

fn run(gives: &[Gives], wait: Duration) -> (Confirm, Vec<usize>, usize) {
    const NAMES: [&str; 4] = ["a", "b", "c", "d"];
    let receipts: Vec<Arc<AtomicUsize>> = gives.iter().map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let heads = Arc::new(AtomicUsize::new(0));
    let mut nodes: Vec<Node> = gives.iter().zip(&receipts).zip(NAMES).map(|((g, r), name)| Node { name, gives: *g, receipts: r.clone(), heads: heads.clone() }).collect();
    let mut refs: Vec<&mut dyn Endpoint> = nodes.iter_mut().map(|n| n as &mut dyn Endpoint).collect();
    let got = confirm_each(&mut refs, &[7; 32], wait, &[Duration::ZERO]);
    (got, receipts.iter().map(|r| r.load(Ordering::SeqCst)).collect(), heads.load(Ordering::SeqCst))
}

const WAIT: Duration = Duration::from_secs(30);
const SHORT: Duration = Duration::from_millis(40);
const BEHIND: Gives = Gives::After(5, 0x11);
const HAS: Gives = Gives::After(0, 0x11);

#[test]
fn two_of_three_settle_it_wherever_the_node_behind_stands() {
    for (at, gives) in [("头", [BEHIND, HAS, HAS]), ("中", [HAS, BEHIND, HAS]), ("尾", [HAS, HAS, BEHIND])] {
        let (got, asked, heads) = run(&gives, WAIT);
        eprintln!("三家落后一家在{at}:回执问数 {asked:?}(合 {}),看头问数 {heads}", asked.iter().sum::<usize>());
        assert_eq!(got, Confirm::Included { status: 1, block_number: 0x11 }, "behind at the {at}");
        let behind = gives.iter().position(|g| matches!(g, Gives::After(5, _))).expect("one behind");
        assert!(asked.iter().enumerate().filter(|(i, _)| *i != behind).all(|(_, n)| *n <= 1), "the two that have it asked once each: {asked:?}");
    }
}

#[test]
fn one_receipt_is_not_enough_where_two_are_there() {
    galeed_chain::patience::set_waits(Some(Duration::ZERO));
    assert!(matches!(run(&[HAS, Gives::Never, Gives::Never], SHORT).0, Confirm::Split { has, .. } if has == ["a"]));
    assert!(!matches!(run(&[Gives::Never, Gives::Never, HAS], SHORT).0, Confirm::Included { .. }));
    assert!(matches!(run(&[Gives::Never, Gives::Never, HAS], Duration::ZERO).0, Confirm::Split { has, .. } if has == ["c"]));
    assert!(matches!(run(&[HAS, Gives::Never, Gives::Never], Duration::ZERO).0, Confirm::Split { .. }));
    assert!(matches!(run(&[HAS, Gives::Never], SHORT).0, Confirm::Split { .. }), "a table of two: one is not enough");
    assert_eq!(run(&[HAS, HAS], SHORT).0, Confirm::Included { status: 1, block_number: 0x11 }, "a table of two: both");
    assert_eq!(run(&[HAS], SHORT).0, Confirm::Included { status: 1, block_number: 0x11 }, "a table of one: its one");
    assert_eq!(run(&[Gives::Never, Gives::Never, Gives::Never], SHORT).0, Confirm::NotYet);
    galeed_chain::patience::set_waits(None);
}

#[test]
fn receipts_that_differ_make_no_reading() {
    let other = Gives::After(0, 0x12);
    let (got, _, _) = run(&[HAS, other, HAS], SHORT);
    assert_eq!(got, Confirm::Included { status: 1, block_number: 0x11 }, "two alike, the other not counted: {got:?}");
    let (got, _, _) = run(&[HAS, HAS, other], Duration::ZERO);
    assert_eq!(got, Confirm::Included { status: 1, block_number: 0x11 }, "a look with no wait, alike: {got:?}");
}

#[test]
fn a_look_with_no_wait_says_not_yet_only_on_the_nodes_word() {
    let (got, _, _) = run(&[Gives::Unfinished, Gives::Never, Gives::Never], Duration::ZERO);
    assert_eq!(got, Confirm::NotYet, "an unfinished receipt at the look: {got:?}");
    let (got, _, _) = run(&[Gives::Never, Gives::Never, Gives::Never], Duration::ZERO);
    assert_eq!(got, Confirm::NotYet);
}
