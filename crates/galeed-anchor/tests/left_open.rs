use galeed::json::Value;
use galeed_anchor::codehash::{verify, CodeCheck, CODE_METHOD};
use galeed_chain::consensus::{self, CHAIN_ID_METHOD, HEAD_METHOD};
use galeed_chain::nodes::{Endpoints, Nodes};
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::wire::{parse, W};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Told {
    chain_held: Mutex<bool>,
    came: Condvar,
    limited: AtomicBool,
}

struct Node(String, Arc<Told>);

impl Endpoint for Node {
    fn call(&mut self, method: &str, _: &Value) -> Result<W, Trouble> {
        if method == CHAIN_ID_METHOD {
            let mut held = self.1.chain_held.lock().unwrap();
            while *held {
                held = self.1.came.wait(held).unwrap();
            }
        } else if self.1.limited.load(SeqCst) {
            return Err(Trouble::Node(r#"{"code":-32005,"message":"rate limit exceeded"}"#.into()));
        }
        let said = match method {
            CHAIN_ID_METHOD => "\"0x1\"",
            HEAD_METHOD => "\"0x10\"",
            CODE_METHOD => "\"0x60\"",
            _ => r#"{"number":"0x10","timestamp":"0x64"}"#,
        };
        Ok(parse(said.as_bytes()).unwrap())
    }
    fn name(&self) -> String {
        self.0.clone()
    }
    fn place(&self) -> String {
        self.0.clone()
    }
}

#[test]
fn a_registry_is_confirmed_and_chain_time_read_again_once_a_limited_node_answers_again() {
    galeed_chain::patience::set_waits(Some(Duration::ZERO));
    let names: Vec<String> = ["a", "b", "c"].iter().map(|x| format!("left-open-{x}")).collect();
    let told: Vec<Arc<Told>> = names.iter().map(|_| Arc::default()).collect();
    *told[2].chain_held.lock().unwrap() = true;
    let table: Vec<(String, Arc<Told>)> = names.iter().cloned().zip(told.iter().cloned()).collect();
    let nodes = Nodes::new(move |name| {
        let (n, t) = table.iter().find(|(n, _)| n == name).cloned().unwrap();
        (n.clone(), Ok(Box::new(Node(n, t)) as Box<dyn Endpoint + Send>))
    });
    let on = |at: &[usize]| {
        let listed: Vec<String> = at.iter().map(|i| format!("\"{}\"", names[*i])).collect();
        Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{}]}}]}}"#, listed.join(",")).as_bytes()).unwrap()
    };
    let want = galeed::cryptox::keccak256(&[0x60]);
    let asked = |eps: &Endpoints| {
        let _act = galeed_chain::action::open(None);
        let _round = galeed_chain::phase::open();
        let _ = consensus::chain_ids_for(&nodes, eps.of(1), Some(1));
        (verify(&nodes, eps, 1, &[7u8; 20], &want), galeed_chain::chaintime::chain_time(&nodes, eps, 1).seconds)
    };
    let (three, two) = (on(&[0, 1, 2]), on(&[0, 2]));
    assert!(matches!(asked(&three), (CodeCheck::Match { .. }, Some(100))));
    *told[2].chain_held.lock().unwrap() = false;
    told[2].came.notify_all();
    std::thread::sleep(Duration::from_millis(200));
    told[2].limited.store(true, SeqCst);
    let (code, time) = asked(&two);
    assert!(matches!(code, CodeCheck::Unavailable { .. }) && time.is_none(), "one node limited, one vouches: a write that wants two waits: {code:?} {time:?}");
    told[2].limited.store(false, SeqCst);
    let (code, time) = asked(&two);
    println!("after the limit: {code:?} {time:?}");
    assert!(matches!(code, CodeCheck::Match { .. }) && time == Some(100), "victim: a registry not saved, a document not published, for as long as the desk stays open: {code:?} {time:?}");
}
