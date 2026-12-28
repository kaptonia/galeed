use std::sync::{Arc, Mutex};
use galeed_chain::json::Value;
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::send::{self, Earlier, Unheld};
use galeed_chain::wire::{self, W};

fn w(s: &str) -> W {
    wire::parse(s.as_bytes()).expect("a wire value")
}

fn quick() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
}

struct Scripted {
    asked: Arc<Mutex<Vec<String>>>,
    answer: fn(&str, usize) -> Result<W, Trouble>,
}

impl Scripted {
    fn new(answer: fn(&str, usize) -> Result<W, Trouble>) -> (Scripted, Arc<Mutex<Vec<String>>>) {
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        (Scripted { asked: asked.clone(), answer }, asked)
    }
}

impl Endpoint for Scripted {
    fn call(&mut self, method: &str, _: &Value) -> Result<W, Trouble> {
        let mut a = self.asked.lock().unwrap();
        let before = a.iter().filter(|m| *m == method).count();
        a.push(method.to_string());
        drop(a);
        (self.answer)(method, before)
    }
    fn name(&self) -> String {
        "scripted".into()
    }
    fn place(&self) -> String {
        self.name()
    }
}

fn count(asked: &Arc<Mutex<Vec<String>>>, method: &str) -> usize {
    asked.lock().unwrap().iter().filter(|m| *m == method).count()
}

const FROM: [u8; 20] = [0x11; 20];
const ONE: [u8; 32] = [0xa1; 32];
const TWO: [u8; 32] = [0xa2; 32];

#[test]
fn transactions_no_node_holds_are_judged_by_the_nonce_on_chain() {
    assert_eq!(send::unheld(None, 5, || true), Unheld::Wait, "not read");
    assert_eq!(send::unheld(Some(5), 5, || panic!("not asked")), Unheld::Unused, "at the sent nonce");
    assert_eq!(send::unheld(Some(0), 5, || panic!("not asked")), Unheld::Unused, "below it");
    assert_eq!(send::unheld(Some(6), 5, || true), Unheld::Void, "past it, none included");
    assert_eq!(send::unheld(Some(u64::MAX), 5, || false), Unheld::Wait, "past it, a receipt heard");
    assert_eq!(send::unheld(Some(1), 0, || true), Unheld::Void, "nonce zero used");
}

fn receipt_of_two(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionReceipt" => w("{\"blockNumber\":\"0x9\",\"status\":\"0x1\"}"),
        _ => w("null"),
    })
}
fn held(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionByHash" => w(&format!("{{\"hash\":\"0x{}\",\"nonce\":\"0x3\"}}", "a2".repeat(32))),
        _ => w("null"),
    })
}
fn past(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionCount" => w("\"0x4\""),
        _ => w("null"),
    })
}
fn unused(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionCount" => w("\"0x3\""),
        _ => w("null"),
    })
}
fn late_receipt(m: &str, before: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionCount" => w("\"0x4\""),
        "eth_getTransactionReceipt" if before >= 2 => w("{\"blockNumber\":\"0xa\",\"status\":\"0x0\"}"),
        _ => w("null"),
    })
}
fn receipt_shape(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionReceipt" => w("\"0x1\""),
        _ => w("null"),
    })
}
fn held_shape(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionByHash" => w("7"),
        _ => w("null"),
    })
}
fn nonce_shape(m: &str, _: usize) -> Result<W, Trouble> {
    Ok(match m {
        "eth_getTransactionCount" => w("\"0xzz\""),
        _ => w("null"),
    })
}
fn silent(_: &str, _: usize) -> Result<W, Trouble> {
    Err(Trouble::Transport(galeed_chain::rpc::Broke::Said("connection refused".into())))
}

#[test]
fn what_was_sent_before_is_asked_about_by_its_hashes() {
    quick();
    let sent = [(3u64, ONE), (3u64, TWO)];
    let ask = |answer: fn(&str, usize) -> Result<W, Trouble>| {
        let (mut ep, asked) = Scripted::new(answer);
        (send::earlier(&mut ep, &FROM, &sent), asked)
    };
    let (got, _) = ask(receipt_of_two);
    assert_eq!(got, Earlier::Included { tx: ONE, status: 1, block_number: 9 }, "in the block");
    let (got, asked) = ask(held);
    assert_eq!(got, Earlier::Held { tx: ONE }, "in the pool");
    assert_eq!(count(&asked, "eth_getTransactionCount"), 0, "in the pool: the nonce never asked");
    let (got, asked) = ask(past);
    assert_eq!(got, Earlier::Void, "held by none, nonce past");
    assert_eq!(count(&asked, "eth_getTransactionReceipt"), 4, "each receipt asked again before void");
    let (got, _) = ask(unused);
    assert_eq!(got, Earlier::Unused { nonce: 3 }, "held by none, nonce unused");
    let (got, _) = ask(late_receipt);
    assert_eq!(got, Earlier::Included { tx: ONE, status: 0, block_number: 10 }, "a receipt heard on asking again");
    for (form, answer) in [("receiptShape", receipt_shape as fn(&str, usize) -> Result<W, Trouble>), ("heldShape", held_shape), ("nonceShape", nonce_shape), ("silent", silent)] {
        let (got, _) = ask(answer);
        assert!(matches!(got, Earlier::Unread { tx, .. } if tx == TWO), "{form}: {got:?}");
    }
}
