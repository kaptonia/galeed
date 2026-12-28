pub fn reading_at(hash: Option<[u8; 32]>) -> impl Drop {
    crate::ahead::reading_at(hash)
}

pub fn time_at(chain: u64, number: u64) -> Option<u64> {
    crate::ahead::time_at(chain, number)
}

pub fn code_at(chain: u64, who: &[u8; 20], number: u64) -> Option<bool> {
    crate::ahead::code_at(chain, who, number)
}

pub type Ask = (String, galeed::json::Value);

pub fn lent(asks: &[Ask]) -> Vec<crate::rpc::Ask<'_>> {
    asks.iter().map(|(m, p)| (m.as_str(), crate::form::core(p))).collect()
}

pub fn ask_ahead(nodes: &crate::endpoints::Nodes, names: &[String], asks: &[Ask]) {
    if asks.len() < 2 || crate::action::current().is_none() {
        return;
    }
    let mut asks = asks.to_vec();
    asks.sort_by(|a, b| (a.0.as_str(), galeed::json::canon_bytes(&a.1)).cmp(&(b.0.as_str(), galeed::json::canon_bytes(&b.1))));
    asks.dedup();
    let _ = crate::endpoints::until_enough(nodes.channels(names), move |(_, mut ep)| crate::ahead::ask_ahead(ep.as_mut(), &lent(&asks)), || (), crate::endpoints::every, |_| false);
}

pub fn read_ahead_on(nodes: &crate::endpoints::Nodes, names: &[String], chain: u64, wants: &[crate::ahead::Want], first: std::sync::Arc<dyn Fn(usize, &mut dyn crate::rpc::Endpoint) + Send + Sync>) {
    nodes.proofs_on_tape().read_ahead(chain, wants);
    read_ahead_all(nodes.channels(names).into_iter().map(|(_, ep)| ep).collect(), chain, wants, first);
}

fn read_ahead_all(eps: Vec<Box<dyn crate::rpc::Endpoint + Send>>, chain: u64, wants: &[crate::ahead::Want], first: std::sync::Arc<dyn Fn(usize, &mut dyn crate::rpc::Endpoint) + Send + Sync>) {
    if wants.is_empty() || crate::action::current().is_none() {
        return;
    }
    let places: Vec<String> = eps.iter().map(|e| e.place()).collect();
    let list = crate::settled::nodes_of(places.iter().map(String::as_str));
    let wants: Vec<crate::ahead::Want> = wants.to_vec();
    let items: Vec<(usize, Box<dyn crate::rpc::Endpoint + Send>)> = eps.into_iter().enumerate().collect();
    let _ = crate::endpoints::until_enough(
        items,
        move |(i, mut ep)| {
            first(i, ep.as_mut());
            let share = crate::ahead::Share::of(&ep.place(), Some(&list));
            crate::ahead::read_ahead(ep.as_mut(), chain, &wants, share);
        },
        || (),
        crate::endpoints::every,
        |_| false,
    );
}

#[cfg(test)]
mod t177_tests {
    use crate::endpoints::{Endpoints, Nodes};
    use crate::rpc::{Ask, Batched, Endpoint, Trouble};
    use crate::wire::{self, W};
    use galeed::json::Value;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }

    fn w(s: &str) -> W {
        wire::parse(s.as_bytes()).unwrap()
    }
    struct Scripted {
        name: String,
        rule: Arc<dyn Fn(&str, &Value) -> Result<W, Trouble> + Send + Sync>,
        singles: Arc<AtomicUsize>,
        batches: Arc<AtomicUsize>,
    }
    impl Endpoint for Scripted {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            self.singles.fetch_add(1, Ordering::SeqCst);
            (self.rule)(method, params)
        }
        fn call_batch(&mut self, asks: &[Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            self.batches.fetch_add(1, Ordering::SeqCst);
            Some(Ok(asks.iter().map(|(m, p)| Some((self.rule)(m, &crate::form::own(p.clone())))).collect()))
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    fn scripted(name: &str, rule: impl Fn(&str, &Value) -> Result<W, Trouble> + Send + Sync + 'static) -> Scripted {
        Scripted { name: name.into(), rule: Arc::new(rule), singles: Arc::new(AtomicUsize::new(0)), batches: Arc::new(AtomicUsize::new(0)) }
    }














    #[test]
    fn d2_a_beat_waited_asks_the_head_anew() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        let nodes = Nodes::new(move |name| {
            let ep = scripted(name, |_, _| Ok(w("\"0x5\"")));
            (name.to_string(), Ok(crate::endpoints::remembering(name, Box::new(Counted(ep, c.clone())))))
        });
        let _a = crate::action::open(None);
        let names = vec!["d2-node".to_string()];
        nodes.ask(&names, crate::consensus::HEAD_METHOD, &Value::Arr(vec![]));
        nodes.ask(&names, crate::consensus::HEAD_METHOD, &Value::Arr(vec![]));
        assert_eq!(n.load(Ordering::SeqCst), 1, "动作内头只问一回");
        crate::consensus::head_again(&nodes, &names, std::time::Duration::from_secs(2));
        assert_eq!(n.load(Ordering::SeqCst), 2, "等过一拍再问,真上网");
        crate::patience::set_waits(None);
    }

    struct Counted(Scripted, Arc<AtomicUsize>);
    impl Endpoint for Counted {
        fn call(&mut self, m: &str, p: &crate::json::Value) -> Result<W, Trouble> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.call(m, p)
        }
        fn name(&self) -> String {
            self.0.name()
        }
        fn place(&self) -> String {
            self.0.place()
        }
    }

    #[test]
    fn d4_questions_handed_over_together_are_judged_as_one_by_one() {
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["x","y"]}]}"#).unwrap();
        let p = Value::Arr(vec![s("0x00000000000000000000000000000000000000aa"), s("0x1")]);
        let q = Value::Arr(vec![s("0x00000000000000000000000000000000000000bb"), s("0x1")]);
        let read = |y_fails: bool, ahead: bool| {
            let nodes = Nodes::new(move |name| {
                let ep = if name == "x" {
                    scripted(name, |_, _| Ok(w("\"0x6000\"")))
                } else if y_fails {
                    scripted(name, |_, _| Err(Trouble::Transport(crate::rpc::Broke::Short)))
                } else {
                    scripted(name, |_, _| Ok(w("\"0x6001\"")))
                };
                (name.to_string(), Ok(crate::endpoints::remembering(name, Box::new(ep))))
            });
            let _a = crate::action::open(None);
            if ahead {
                super::ask_ahead(&nodes, eps.of(1), &[("eth_getCode".into(), p.clone()), ("eth_getCode".into(), q.clone())]);
            }
            crate::consensus::load_bearing(&nodes, &eps, 1, "eth_getCode", &p).kind().to_string()
        };
        assert_eq!(read(false, true), read(false, false), "两家不同:成组前后同一读成");
        assert_eq!(read(true, true), read(true, false), "一家不答:成组前后同一读成");
        assert_ne!(read(false, false), read(true, false));
    }
}

#[cfg(test)]
mod t180_tests {
    use crate::rpc::{Batched, Endpoint, Trouble};
    use crate::wire::{self, W};
    use galeed::json::Value;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Took {
        singles: AtomicUsize,
        batches: Mutex<Vec<(String, Vec<Value>)>>,
        inflight: AtomicUsize,
        peak: AtomicUsize,
    }

    type Rule = Arc<dyn Fn(&str, &Value, usize) -> Option<Result<W, Trouble>> + Send + Sync>;

    #[derive(Clone)]
    struct Stub {
        place: String,
        rule: Rule,
        took: Arc<Took>,
        opens: bool,
    }

    fn limited() -> Trouble {
        Trouble::Transport(crate::rpc::Broke::Status { node: "stub".into(), code: 429 })
    }

    impl Endpoint for Stub {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            self.took.singles.fetch_add(1, Ordering::SeqCst);
            (self.rule)(method, params, usize::MAX).unwrap_or_else(|| Err(limited()))
        }
        fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            let n = {
                let mut b = self.took.batches.lock().unwrap();
                b.push((asks.first().map_or(String::new(), |(m, _)| m.to_string()), asks.iter().map(|(_, p)| crate::form::own(p.clone())).collect()));
                b.len() - 1
            };
            let now = self.took.inflight.fetch_add(1, Ordering::SeqCst) + 1;
            self.took.peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(60));
            self.took.inflight.fetch_sub(1, Ordering::SeqCst);
            let mut out = Vec::new();
            for (method, p) in asks {
                match (self.rule)(method, &crate::form::own(p.clone()), n) {
                    Some(a) => out.push(Some(a)),
                    None => return Some(Err(limited())),
                }
            }
            Some(Ok(out))
        }
        fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
            self.opens.then(|| Box::new(self.clone()) as Box<dyn Endpoint + Send>)
        }
        fn name(&self) -> String {
            self.place.clone()
        }
        fn place(&self) -> String {
            self.place.clone()
        }
    }



    const CHAIN: u64 = 31337;

    fn leaf_root() -> ([u8; 32], Vec<u8>) {
        let other = galeed::cryptox::keccak256(b"t164 someone");
        let mut path = vec![0x20];
        path.extend_from_slice(&other);
        let leaf = galeed::rlp::encode(&galeed::rlp::Rlp::List(vec![galeed::rlp::Rlp::Bytes(&path), galeed::rlp::Rlp::Bytes(b"x")]));
        (galeed::cryptox::keccak256(&leaf), leaf)
    }

    fn blocks(from: u64, to: u64) -> Vec<([u8; 32], u64, W)> {
        let (root, _) = leaf_root();
        let mut out: Vec<([u8; 32], u64, W)> = Vec::new();
        let mut parent = [0x11u8; 32];
        for n in from..=to {
            let hx = |b: &[u8]| galeed::hexform::encode(b);
            let text = format!(
                r#"{{"parentHash":"{}","sha3Uncles":"{}","miner":"{}","stateRoot":"{}","transactionsRoot":"{}","receiptsRoot":"{}","logsBloom":"{}","difficulty":"0x0","number":"0x{n:x}","gasLimit":"0x1c9c380","gasUsed":"0x0","timestamp":"0x{:x}","extraData":"0x","mixHash":"{}","nonce":"0x0000000000000000"}}"#,
                hx(&parent), hx(&[0u8; 32]), hx(&[0u8; 20]), hx(&root), hx(&[0u8; 32]), hx(&[0u8; 32]), hx(&[0u8; 256]), 1000 + n, hx(&[0u8; 32])
            );
            let w = wire::parse(text.as_bytes()).unwrap();
            let hash = galeed::cryptox::keccak256(&crate::ahead::header_rlp(&w).unwrap());
            out.push((hash, n, w));
            parent = hash;
        }
        out
    }

    fn chain_rule(chain: Arc<Vec<([u8; 32], u64, W)>>, bad_proofs: bool) -> Rule {
        Arc::new(move |m, p, _n| {
            let first = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_string();
            Some(Ok(match m {
                "eth_getBlockByHash" => chain.iter().find(|(h, _, _)| galeed::hexform::encode(h) == first).map(|(_, _, w)| w.clone()).unwrap_or(W::of(wire::Body::Null)),
                "eth_getBlockByNumber" => chain.iter().find(|(_, n, _)| format!("0x{n:x}") == first).map(|(_, _, w)| w.clone()).unwrap_or(W::of(wire::Body::Null)),
                "eth_getProof" => {
                    let node = if bad_proofs { vec![0xc0] } else { leaf_root().1 };
                    wire::parse(format!(r#"{{"accountProof":["{}"]}}"#, galeed::hexform::encode(&node)).as_bytes()).unwrap()
                }
                _ => W::of(wire::Body::Null),
            }))
        })
    }


    fn wants_of(chain: &[([u8; 32], u64, W)], who: [u8; 20]) -> Vec<crate::ahead::Want> {
        chain.iter().enumerate().filter(|(i, _)| i % 2 == 1).map(|(i, (h, n, _))| crate::ahead::Want { tx: [i as u8 + 1; 32], block: *h, number: *n, who, hash: [0; 32] }).collect()
    }

    fn settled(chain: &[([u8; 32], u64, W)], wants: &[crate::ahead::Want]) -> bool {
        let _ = chain;
        wants.iter().all(|w| {
            let _at = crate::proved::reading_at(Some(w.block));
            crate::proved::time_at(CHAIN, w.number).is_some() && crate::proved::code_at(CHAIN, &w.who, w.number) == Some(false) && crate::proved::code_at(CHAIN, &w.who, w.number - 1) == Some(false)
        })
    }



    #[test]
    fn what_a_run_read_ahead_live_its_replay_reads_ahead_alike() {
        let chain = Arc::new(blocks(10, 21));
        let who = [0x42u8; 20];
        let wants = wants_of(&chain, who);
        let rule = chain_rule(chain.clone(), false);
        let (nodes, tape) = crate::endpoints::Nodes::taped(move |name| (name.to_string(), Ok(Box::new(Stub { place: name.into(), rule: rule.clone(), took: Arc::new(Took::default()), opens: true }) as Box<dyn Endpoint + Send>)));
        let names = vec!["t165-a".to_string(), "t165-b".to_string()];
        {
            let _a = crate::action::open(None);
            let mut eps: Vec<Box<dyn Endpoint + Send>> = nodes.channels(&names).into_iter().map(|(_, e)| e).collect();
            super::read_ahead_all(std::mem::take(&mut eps), CHAIN, &wants, std::sync::Arc::new(|_, _| {}));
            assert!(settled(&chain, &wants), "真链那一趟证成");
        }
        let recording = tape.settled().expect("带上有话");
        let replayed = crate::endpoints::Nodes::replay("t165", &recording).expect("回放");
        let _a = crate::action::open(None);
        let mut eps: Vec<Box<dyn Endpoint + Send>> = replayed.channels(&names).into_iter().map(|(_, e)| e).collect();
        super::read_ahead_all(std::mem::take(&mut eps), CHAIN, &wants, std::sync::Arc::new(|_, _| {}));
        assert!(settled(&chain, &wants), "回放那一趟照带证成,同真链");
        assert!(crate::ahead::unproven().is_empty(), "回放里没有证不成的");
    }

    #[test]
    fn a_replay_proves_what_its_recording_proved_whichever_node_starts_late() {
        let chain = Arc::new(blocks(8, 10));
        let want = |i: usize, who: [u8; 20]| crate::ahead::Want { tx: [i as u8; 32], block: chain[i].0, number: chain[i].1, who, hash: [0; 32] };
        let wants = vec![want(1, [0x42; 20]), want(2, [0x43; 20])];
        let rule = chain_rule(chain.clone(), false);
        let (nodes, tape) = crate::endpoints::Nodes::taped(move |name| (name.to_string(), Ok(Box::new(Stub { place: name.into(), rule: rule.clone(), took: Arc::new(Took::default()), opens: true }) as Box<dyn Endpoint + Send>)));
        let names = vec!["t49-a".to_string(), "t49-b".to_string()];
        let run = |nodes: &crate::endpoints::Nodes, late: Option<usize>| {
            super::read_ahead_on(
                nodes,
                &names,
                CHAIN,
                &wants,
                std::sync::Arc::new(move |i, _| {
                    if late == Some(i) {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    }
                }),
            );
        };
        {
            let _a = crate::action::open(None);
            run(&nodes, None);
            assert!(settled(&chain, &wants), "the recording proves both");
        }
        let recording = tape.settled().expect("a tape");
        for late in [None, Some(0), Some(1)] {
            crate::endpoints::forget_replay_order();
            let replayed = crate::endpoints::Nodes::replay("t49", &recording).expect("a replay");
            let _a = crate::action::open(None);
            run(&replayed, late);
            assert!(settled(&chain, &wants), "node {late:?} starting late; victim: one replaying a recorded audit told an anchor is unproven that the recording proved");
        }
    }

    #[derive(Clone)]
    struct Narrow {
        place: String,
        width: usize,
        rule: Rule,
        singles: Arc<Mutex<Vec<String>>>,
        posts: Arc<AtomicUsize>,
    }

    impl Endpoint for Narrow {
        fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
            let params = &crate::form::own(params.clone());
            self.singles.lock().unwrap().push(method.to_string());
            (self.rule)(method, params, usize::MAX).unwrap_or_else(|| Err(limited()))
        }
        fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<Batched, Trouble>> {
            self.posts.fetch_add(1, Ordering::SeqCst);
            if self.width == 0 || asks.len() > self.width {
                return Some(Err(limited()));
            }
            Some(Ok(asks.iter().map(|(m, p)| (self.rule)(m, &crate::form::own(p.clone()), 0)).collect()))
        }
        fn name(&self) -> String {
            self.place.clone()
        }
        fn place(&self) -> String {
            self.place.clone()
        }
    }

    fn narrow(place: &str, width: usize, rule: Rule) -> (Box<dyn Endpoint + Send>, Arc<Mutex<Vec<String>>>, Arc<AtomicUsize>) {
        let (singles, posts) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)));
        let n = Narrow { place: place.into(), width, rule, singles: singles.clone(), posts: posts.clone() };
        (crate::endpoints::remembering(place, Box::new(n)), singles, posts)
    }

    #[test]
    fn u1_a_node_limiting_a_batch_is_asked_its_halves_and_never_one_question_at_a_time() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let chain = Arc::new(blocks(10, 57));
        let who = [0x43u8; 20];
        let wants = wants_of(&chain, who);
        assert_eq!(wants.len(), 24);
        for (place, width) in [("u1-b-wide", usize::MAX), ("u1-b-ten", 10), ("u1-b-none", 0)] {
            let _a = crate::action::open(None);
            let (a, a_singles, _) = narrow("u1-a", usize::MAX, chain_rule(chain.clone(), false));
            let (b, b_singles, b_posts) = narrow(place, width, chain_rule(chain.clone(), false));
            let _ = &a_singles;
            let mut eps = vec![a, b];
            super::read_ahead_all(std::mem::take(&mut eps), CHAIN, &wants, std::sync::Arc::new(|_, _| {}));
            assert!(settled(&chain, &wants), "{place}: every candidate proved, as with both nodes answering everything");
            let alone = |s: &Arc<Mutex<Vec<String>>>| s.lock().unwrap().iter().filter(|m| *m == "eth_getBlockByHash" || *m == "eth_getProof").count();
            assert_eq!((alone(&a_singles), alone(&b_singles)), (0, 0), "{place}: no block or proof asked alone");
            assert!(b_posts.load(Ordering::SeqCst) > 0, "{place}: asked in batches");
        }
        crate::patience::set_waits(None);
    }
}
