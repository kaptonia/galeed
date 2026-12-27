use crate::consensus::Reading;
use crate::endpoints::Endpoints;
use crate::endpoints::Nodes;
use galeed::json::{self, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

enum Held {
    Closed,
    Open(BTreeMap<Vec<u8>, Reading>),
    Spent,
}

thread_local! {
    static ROUND: RefCell<(usize, Held)> = const { RefCell::new((0, Held::Closed)) };
    static PASSED: RefCell<Vec<(String, crate::rpc::Trouble)>> = const { RefCell::new(Vec::new()) };
    static OPENED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static LANDED: RefCell<BTreeMap<u64, u64>> = const { RefCell::new(BTreeMap::new()) };
    static ACTION: RefCell<Option<crate::action::Opened>> = const { RefCell::new(None) };
}

pub fn current() -> Option<u64> {
    ROUND.with(|r| matches!(r.borrow().1, Held::Open(_)).then(|| OPENED.with(std::cell::Cell::get)))
}

#[must_use = "the round closes when this is dropped"]
pub struct Round {
    _private: (),
}

pub fn open() -> Round {
    let outermost = ROUND.with(|r| {
        let mut r = r.borrow_mut();
        let outermost = r.0 == 0;
        if outermost {
            r.1 = Held::Open(BTreeMap::new());
            LANDED.with(|l| l.borrow_mut().clear());
            PASSED.with(|p| p.borrow_mut().clear());
            OPENED.with(|n| n.set(n.get() + 1));
        }
        r.0 += 1;
        outermost
    });
    if outermost && crate::action::current().is_none() {
        let opened = crate::action::open(None);
        ACTION.with(|a| *a.borrow_mut() = Some(opened));
    }
    Round { _private: () }
}

impl Drop for Round {
    fn drop(&mut self) {
        let closed = ROUND.with(|r| {
            let mut r = r.borrow_mut();
            r.0 = r.0.saturating_sub(1);
            if r.0 == 0 {
                r.1 = Held::Closed;
                LANDED.with(|l| l.borrow_mut().clear());
                PASSED.with(|p| p.borrow_mut().clear());
            }
            r.0 == 0
        });
        if closed {
            let opened = ACTION.with(|a| a.borrow_mut().take());
            drop(opened);
        }
    }
}

pub fn sent() {
    ROUND.with(|r| {
        let mut r = r.borrow_mut();
        if r.0 > 0 {
            r.1 = Held::Spent;
        }
    });
    PASSED.with(|p| p.borrow_mut().clear());
}

pub fn pass_over(place: &str, t: &crate::rpc::Trouble) {
    if ROUND.with(|r| r.borrow().0) == 0 {
        return;
    }
    PASSED.with(|p| {
        let mut p = p.borrow_mut();
        if !p.iter().any(|(k, _)| k == place) {
            p.push((place.to_string(), t.clone()));
        }
    });
}


pub fn passed_over(place: &str) -> Option<crate::rpc::Trouble> {
    PASSED.with(|p| p.borrow().iter().find(|(k, _)| k == place).map(|(_, t)| t.clone()))
}

pub fn landed(chain_id: u64, block: u64) {
    if ROUND.with(|r| r.borrow().0) == 0 {
        return;
    }
    LANDED.with(|l| {
        let mut l = l.borrow_mut();
        let at = l.entry(chain_id).or_insert(block);
        *at = (*at).max(block);
    });
}

static FLOOR: std::sync::Mutex<BTreeMap<(u64, String), u64>> = std::sync::Mutex::new(BTreeMap::new());

pub fn note_landed(chain_id: u64, places: &[String], block: u64) {
    let mut f = FLOOR.lock().unwrap_or_else(|e| e.into_inner());
    for p in places {
        let at = f.entry((chain_id, p.clone())).or_insert(block);
        *at = (*at).max(block);
    }
}

pub fn floor(chain_id: u64, places: &[String]) -> Option<u64> {
    let here = {
        let f = FLOOR.lock().unwrap_or_else(|e| e.into_inner());
        places.iter().filter_map(|p| f.get(&(chain_id, p.clone())).copied()).max()
    };
    here.max(kept_floor(chain_id, places))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub chain: u64,
    pub node: String,
    pub block: u64,
    pub at: u64,
}

#[derive(Clone, Copy)]
pub struct Heights {
    pub path: fn() -> Option<std::path::PathBuf>,
    pub read: fn() -> Vec<Landing>,
    pub keep: fn(&[Landing]),
}

type Stamp = Option<(u64, std::time::SystemTime)>;

static HEIGHTS: std::sync::Mutex<Option<Heights>> = std::sync::Mutex::new(None);
static SEEN: std::sync::Mutex<Option<(std::path::PathBuf, Stamp, Vec<Landing>)>> = std::sync::Mutex::new(None);

pub const HEIGHT_KEPT_SECS: u64 = 180;

pub fn keep_heights(h: Option<Heights>) {
    *HEIGHTS.lock().unwrap_or_else(|e| e.into_inner()) = h;
}

fn heights() -> Option<Heights> {
    *HEIGHTS.lock().unwrap_or_else(|e| e.into_inner())
}

fn wall() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn node_tag(place: &str) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(place.as_bytes())[..8])
}

pub fn still_new(rows: Vec<Landing>) -> Vec<Landing> {
    let now = wall();
    rows.into_iter().filter(|r| r.at <= now && now - r.at <= HEIGHT_KEPT_SECS).collect()
}

pub fn keep_landed(chain: u64, places: &[String], block: u64) {
    let Some(h) = heights() else { return };
    let at = wall();
    let rows: Vec<Landing> = places.iter().map(|p| Landing { chain, node: node_tag(p), block, at }).collect();
    (h.keep)(&rows);
}

fn kept_floor(chain: u64, places: &[String]) -> Option<u64> {
    let h = heights()?;
    let path = (h.path)()?;
    let stamp: Stamp = std::fs::metadata(&path).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    stamp?;
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.as_ref().is_none_or(|(p, s, _)| *p != path || *s != stamp) {
        *seen = Some((path, stamp, (h.read)()));
    }
    let rows = seen.as_ref().map(|(_, _, r)| still_new(r.clone())).unwrap_or_default();
    drop(seen);
    let tags: Vec<String> = places.iter().map(|p| node_tag(p)).collect();
    rows.iter().filter(|r| r.chain == chain && tags.contains(&r.node)).map(|r| r.block).max()
}

pub fn landed_at(chain_id: u64) -> Option<u64> {
    LANDED.with(|l| l.borrow().get(&chain_id).copied())
}

pub const PENDING: &str = "pending";

const PINNED_TAGS: &[&str] = &[crate::settle::LATEST];

fn at_block(params: &Value, tags: &[&str], block: u64) -> Option<Value> {
    let Value::Arr(a) = params else { return None };
    let tagged = |p: &Value| p.as_str().is_some_and(|t| tags.contains(&t));
    a.iter().any(tagged).then(|| Value::Arr(a.iter().map(|p| if tagged(p) { crate::consensus::block_tag(block) } else { p.clone() }).collect()))
}

pub fn pinned(chain_id: u64, params: &Value) -> Value {
    landed_at(chain_id).and_then(|b| at_block(params, PINNED_TAGS, b)).unwrap_or_else(|| params.clone())
}

pub fn landed_beside(chain_id: u64, method: &str, params: &Value) -> Option<Value> {
    (method == crate::settle::NONCE_METHOD).then(|| landed_at(chain_id).and_then(|b| at_block(params, &[PENDING], b))).flatten()
}


fn key(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: &Value) -> Option<Vec<u8>> {
    let who: Vec<Value> = eps.of(chain_id).iter().map(|u| Value::Str(nodes.place(u))).collect();
    json::canonical(&Value::Arr(vec![Value::Arr(who), Value::Int(chain_id), Value::Str(method.to_string()), params.clone()])).ok()
}

pub fn kept(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: &Value) -> Option<Reading> {
    let k = key(nodes, eps, chain_id, method, params)?;
    ROUND.with(|r| match &r.borrow().1 {
        Held::Open(m) => m.get(&k).cloned(),
        _ => None,
    })
}


pub const MOVING: [&str; 7] = ["eth_getTransactionReceipt", "eth_blockNumber", "eth_getTransactionCount", "eth_gasPrice", "eth_maxPriorityFeePerGas", "eth_estimateGas", "eth_feeHistory"];
pub const MOVING_TAGS: [&str; 2] = ["latest", "pending"];

fn moving(method: &str, params: &Value) -> bool {
    let tagged = match params {
        Value::Arr(a) => a.iter().any(|p| p.as_str().is_some_and(|t| MOVING_TAGS.contains(&t))) && method == "eth_getBlockByNumber",
        _ => false,
    };
    MOVING.contains(&method) || tagged || matches!(params, Value::Arr(a) if a.iter().any(|p| p.as_str() == Some("pending")))
}

pub fn keep(nodes: &Nodes, eps: &Endpoints, chain_id: u64, method: &str, params: &Value, reading: &Reading) {
    if !reading.green() || moving(method, params) {
        return;
    }
    let Some(k) = key(nodes, eps, chain_id, method, params) else { return };
    ROUND.with(|r| {
        if let Held::Open(m) = &mut r.borrow_mut().1 {
            m.insert(k, reading.clone());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::{Endpoint, Trouble};
    use crate::wire::{self, W};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Counting(String, Arc<AtomicUsize>);

    impl Endpoint for Counting {
        fn call(&mut self, _: &str, _: &Value) -> Result<W, Trouble> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Ok(wire::parse(b"\"0x1\"").unwrap())
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.name()
        }
    }

    struct Nine;

    impl Endpoint for Nine {
        fn call(&mut self, _: &str, _: &Value) -> Result<W, Trouble> {
            Ok(wire::parse(b"\"0x9\"").unwrap())
        }
        fn name(&self) -> String {
            "nine".into()
        }
        fn place(&self) -> String {
            self.name()
        }
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    #[test]
    fn a_question_is_asked_once_in_a_round_and_anew_after_a_send() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = asked.clone();
        let nodes = Nodes::new(move |name| (format!("real-{name}"), Ok(Box::new(Counting(name.to_string(), counter.clone())) as Box<dyn Endpoint + Send>)));
        let p = Value::Arr(vec![]);
        let ask = || crate::consensus::load_bearing(&nodes, &eps(), 1, "eth_call", &p);
        let n = || asked.load(Ordering::SeqCst);
        assert!(ask().green());
        assert!(ask().green());
        assert_eq!(n(), 4, "轮外照问:两问各问两家");
        {
            let _round = open();
            ask();
            ask();
            assert_eq!(n(), 6, "一趟之内同一问只问一次");
            let _inner = open();
            ask();
            assert_eq!(n(), 6, "套在里面的一趟是同一趟");
            sent();
            ask();
            ask();
            assert_eq!(n(), 10, "发出一笔之后同一问重新问,此后不再记");
        }
        let _again = open();
        ask();
        ask();
        assert_eq!(n(), 12, "新的一趟重新记");
    }

    #[test]
    fn a_round_opens_an_action_with_it_and_joins_one_already_open() {
        struct Keeps;
        impl crate::settled::Keep for Keeps {
            fn load(&self, _: &str) -> Option<Vec<u8>> {
                None
            }
            fn save(&self, _: &str, _: &[u8]) -> Result<(), crate::settled::Unkept> {
                Ok(())
            }
        }
        assert!(crate::action::current().is_none(), "轮外无动作");
        {
            let _round = open();
            assert!(crate::action::current().is_some(), "开轮即开动作");
            assert!(crate::action::keeper().is_none(), "入口没给保管者即不留");
            crate::action::keep_in(std::sync::Arc::new(Keeps));
            {
                let _inner = open();
                assert!(crate::action::keeper().is_some(), "套在里面的一趟是同一个动作");
            }
            assert!(crate::action::keeper().is_some(), "里层收了,外层的动作还在");
        }
        assert!(crate::action::current().is_none(), "轮收即动作收");
        let _task = crate::action::open(Some(std::sync::Arc::new(Keeps)));
        {
            let _round = open();
            assert!(crate::action::keeper().is_some(), "已开的动作(任务的)照用,保管者不丢");
        }
        assert!(crate::action::keeper().is_some(), "轮收不收别人开的动作");
    }

    #[test]
    fn a_landed_send_pins_the_rest_of_the_round_at_its_block() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = asked.clone();
        let nodes = Nodes::new(move |name| (format!("real-{name}"), Ok(Box::new(Counting(name.to_string(), counter.clone())) as Box<dyn Endpoint + Send>)));
        let tagged = Value::Arr(vec![Value::Str("0xab".into()), Value::Str(crate::settle::LATEST.into())]);
        let waiting = Value::Arr(vec![Value::Str("0xab".into()), Value::Str("pending".into())]);
        landed(1, 9);
        assert_eq!(landed_at(1), None, "轮外不记");
        {
            let _round = open();
            assert_eq!(pinned(1, &tagged), tagged, "没落块之前照原样");
            landed(1, 9);
            landed(1, 7);
            assert_eq!(landed_at(1), Some(9), "取最高那一块");
            assert_eq!(pinned(1, &tagged), Value::Arr(vec![Value::Str("0xab".into()), Value::Str("0x9".into())]));
            assert_eq!(pinned(2, &tagged), tagged, "别链不钉");
            assert_eq!(pinned(1, &waiting), waiting, "victim: a send still in the pool, replaced by the next one that was given its number");
            crate::patience::set_waits(Some(std::time::Duration::ZERO));
            assert!(crate::consensus::head_block(&nodes, &eps(), 1).is_err(), "节点没到落块那一块:不读成旧的");
            let at9 = Nodes::new(|name| (format!("nine-{name}"), Ok(Box::new(Nine) as Box<dyn Endpoint + Send>)));
            assert_eq!(crate::consensus::head_block(&at9, &eps(), 1).map(|(h, _)| h), Ok(9));
            assert_eq!(crate::consensus::load_bearing(&at9, &eps(), 1, crate::consensus::HEAD_METHOD, &Value::Arr(vec![])).agreed_value(), Some(&Value::Str("0x9".into())));
        }
        let _again = open();
        assert_eq!(landed_at(1), None, "新的一趟不钉");
    }

    const COUNT: &str = "eth_getTransactionCount";

    fn counted(tag: &str, waiting: [Option<u64>; 2], at_the_block: [Option<u64>; 2]) -> (Nodes, Value) {
        let who = crate::send::nonce_params(&[0xab; 20]);
        let block = Value::Arr(vec![who.as_arr().unwrap()[0].clone(), Value::Str("0x9".into())]);
        let down = || Err(galeed::json::read_open(br#"{"message":"busy"}"#).unwrap());
        let said = |n: Option<u64>| n.map_or_else(down, |n| Ok(Value::Str(format!("0x{n:x}"))));
        let row = |i: usize| vec![(COUNT, who.clone(), said(waiting[i])), (COUNT, block.clone(), said(at_the_block[i]))];
        (Nodes::answering(tag, &[("a", row(0)), ("b", row(1))]), who)
    }

    fn next_number(nodes: &Nodes, who: &Value, pin: bool) -> Reading {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let _round = open();
        if pin {
            landed(1, 9);
        }
        crate::consensus::load_bearing(nodes, &eps(), 1, COUNT, who)
    }

    fn number(r: &Reading) -> Option<&str> {
        r.agreed_value().and_then(Value::as_str)
    }

    #[test]
    fn the_second_send_of_one_run_takes_the_number_after_the_first_while_every_node_is_behind() {
        let (nodes, who) = counted("t129-behind", [Some(5), Some(5)], [Some(6), Some(6)]);
        let got = next_number(&nodes, &who, true);
        assert_eq!(number(&got), Some("0x6"), "victim: a judge whose old key keeps its balance, the second send refused for a number already used: {got:?}");
    }

    #[test]
    fn the_next_number_counts_what_waits_whichever_node_is_behind_and_whatever_is_pinned() {
        let (nodes, who) = counted("t126-waits", [Some(5), Some(7)], [Some(6), Some(6)]);
        let got = next_number(&nodes, &who, true);
        assert_eq!(number(&got), Some("0x7"), "{got:?}");
        let (nodes, who) = counted("t126-unpinned", [Some(5), Some(5)], [Some(6), Some(6)]);
        let got = next_number(&nodes, &who, false);
        assert_eq!(number(&got), Some("0x5"), "nothing pinned: the one question and no other: {got:?}");
    }

    #[test]
    fn a_number_is_read_only_when_both_what_waits_and_the_block_are_read() {
        let (nodes, who) = counted("t129-no-waiting", [None, None], [Some(6), Some(6)]);
        let got = next_number(&nodes, &who, true);
        assert!(matches!(got, Reading::Unavailable { .. }), "victim: a send still in the pool, replaced by one numbered from the block alone: {got:?}");
        let (nodes, who) = counted("t129-no-block", [Some(5), Some(5)], [None, None]);
        let got = next_number(&nodes, &who, true);
        assert!(matches!(got, Reading::Unavailable { .. }), "{got:?}");
        let (nodes, who) = counted("t129-one-block", [Some(5), Some(5)], [Some(6), None]);
        let got = next_number(&nodes, &who, true);
        assert!(matches!(&got, Reading::SingleSource { value, endpoint, errors } if value.as_str() == Some("0x6") && endpoint == "a" && errors.len() == 1), "one node alone vouched for the block: said so: {got:?}");
        let (nodes, who) = counted("t129-one-waiting", [Some(7), None], [Some(6), Some(6)]);
        let got = next_number(&nodes, &who, true);
        assert!(matches!(&got, Reading::SingleSource { value, .. } if value.as_str() == Some("0x7")), "{got:?}");
    }
}

#[cfg(test)]
mod height_tests {
    use super::*;

    fn path() -> Option<std::path::PathBuf> {
        Some(std::env::temp_dir().join(format!("galeed-heights-{}", std::process::id())))
    }

    fn read() -> Vec<Landing> {
        let text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        text.lines().filter_map(|l| { let mut x = l.split(' '); Some(Landing { chain: x.next()?.parse().ok()?, node: x.next()?.into(), block: x.next()?.parse().ok()?, at: x.next()?.parse().ok()? }) }).collect()
    }

    fn keep(rows: &[Landing]) {
        let text: String = rows.iter().map(|r| format!("{} {} {} {}\n", r.chain, r.node, r.block, r.at)).collect();
        std::fs::write(path().unwrap(), text).unwrap();
    }

    #[test]
    fn a_landing_kept_by_another_process_is_the_height_to_read_at_until_it_is_old() {
        let places = vec!["node-a".to_string(), "node-b".to_string()];
        keep_heights(Some(Heights { path, read, keep }));
        assert_eq!(floor(424_811, &places), None);
        keep_landed(424_811, &places[..1], 77);
        assert_eq!(FLOOR.lock().unwrap().get(&(424_811, "node-a".into())), None, "known only from what was kept");
        assert_eq!((floor(424_811, &places), floor(424_812, &places), floor(424_811, &["node-c".to_string()])), (Some(77), None, None), "victim: one whose payee was just registered and whose withdrawal is refused as not registered");
        keep(&[Landing { chain: 424_811, node: node_tag("node-a"), block: 7_777, at: wall() - HEIGHT_KEPT_SECS - 5 }]);
        assert_eq!(floor(424_811, &places), None, "an old one is not waited for");
        keep_heights(None);
        let _ = std::fs::remove_file(path().unwrap());
    }
}
