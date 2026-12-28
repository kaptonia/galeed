use galeed::json::Value;
use galeed_chain::endpoints::{Endpoints, Nodes};
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::wire::W;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CHAIN: u64 = 31_337;
const OUTSIDE: &str = "logs outside the galeed-logs index are served at most 200000 blocks per request";

#[derive(Clone)]
struct Plan {
    behind_asks: usize,
    behind: u64,
    head: u64,
    limit: Option<u64>,
    logs_at: Vec<u64>,
    cap: Option<u64>,
}

struct Index {
    url: String,
    heads: Arc<AtomicUsize>,
    logs: Arc<Mutex<Vec<(u64, u64)>>>,
}

fn log_at(b: u64) -> String {
    format!(r#"{{"address":"0x{a}","blockNumber":"0x{b:x}","data":"0x","logIndex":"0x0","topics":["0x{t}"],"transactionHash":"0x{b:064x}"}}"#, a = "ab".repeat(20), t = "aa".repeat(32))
}

fn index(plan: Plan) -> Index {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let heads = Arc::new(AtomicUsize::new(0));
    let logs: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
    let (h, g) = (heads.clone(), logs.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (h, g, plan) = (h.clone(), g.clone(), plan.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_string();
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break String::from_utf8_lossy(&raw[i + 4..i + 4 + len]).to_string();
                    }
                };
                let method = body.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                let id = body.split("\"id\":").nth(1).and_then(|r| r.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let block = |k: &str| body.split(&format!("\"{k}\":\"0x")).nth(1).and_then(|r| r.split('"').next()).and_then(|x| u64::from_str_radix(x, 16).ok()).unwrap_or(0);
                let member = match method.as_str() {
                    "eth_chainId" => format!("\"result\":\"0x{CHAIN:x}\""),
                    "eth_blockNumber" => {
                        let n = h.fetch_add(1, Ordering::SeqCst);
                        format!("\"result\":\"0x{:x}\"", if n < plan.behind_asks { plan.behind } else { plan.head })
                    }
                    "eth_getLogs" => {
                        let (f, t) = (block("fromBlock"), block("toBlock"));
                        g.lock().unwrap().push((f, t));
                        match plan.limit {
                            Some(most) if t - f + 1 > most => format!("\"error\":{{\"code\":-32005,\"message\":\"{OUTSIDE}\"}}"),
                            _ => format!("\"result\":[{}]", plan.logs_at.iter().filter(|b| (f..=t).contains(b)).map(|b| log_at(*b)).collect::<Vec<_>>().join(",")),
                        }
                    }
                    _ => "\"error\":{\"code\":-32601,\"message\":\"the method does not exist\"}".to_string(),
                };
                let body = format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",{member}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    Index { url, heads, logs }
}

struct Node(String, u64, Arc<AtomicUsize>);

impl Endpoint for Node {
    fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
        let said = match method {
            "eth_chainId" => format!("\"0x{CHAIN:x}\""),
            "eth_blockNumber" => format!("\"0x{:x}\"", self.1),
            "eth_getLogs" => {
                self.2.fetch_add(1, Ordering::SeqCst);
                "[]".to_string()
            }
            "eth_getTransactionReceipt" => {
                let b = params.as_arr().and_then(|p| p.first()).and_then(galeed_chain::json::Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                format!(r#"{{"blockNumber":"0x{b:x}","logs":[{}],"status":"0x1","transactionHash":"0x{b:064x}"}}"#, log_at(b))
            }
            _ => return Err(Trouble::Node(r#"{"code":-32601,"message":"the method does not exist"}"#.into())),
        };
        Ok(galeed_chain::wire::parse(said.as_bytes()).expect("a fake answer reads"))
    }
    fn name(&self) -> String {
        self.0.clone()
    }
    fn place(&self) -> String {
        self.0.clone()
    }
}

struct Outcome {
    got: Result<galeed_chain::logs::Got, galeed_chain::logs::LogsError>,
    heads: usize,
    index_logs: Vec<(u64, u64)>,
    node_logs: usize,
}

fn read(tag: &str, plan: Plan, from: u64, to: u64) -> Outcome {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let _opened = galeed_chain::action::open(None);
    if let Some(c) = plan.cap {
        galeed_chain::action::ask_at_most(c);
    }
    let node_head = plan.head;
    let ix = index(plan);
    galeed_send::node::read_index_table(galeed_send::node::IndexTable { nodes: vec![(CHAIN, ix.url.clone())], seeded: Vec::new() });
    let node_logs = Arc::new(AtomicUsize::new(0));
    let asked = node_logs.clone();
    let nodes = Nodes::new(move |name| (name.to_string(), Ok(Box::new(Node(name.to_string(), node_head, asked.clone())) as Box<dyn Endpoint + Send>)));
    let eps = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":31337,"endpoints":["{tag}-a","{tag}-b"]}}]}}"#).as_bytes()).expect("the table reads");
    let topic = |b: &str| Value::Str(format!("0x{}", b.repeat(32)));
    let by_event = vec![("topics".to_string(), Value::Arr(vec![topic("aa"), topic("bb")]))];
    let got = galeed_chain::logs::logs(&nodes, &eps, CHAIN, &by_event, galeed_chain::logs::Subject::At(1), from, Some(to), &mut |_, _| {});
    let r = Outcome { got, heads: ix.heads.load(Ordering::SeqCst), index_logs: ix.logs.lock().unwrap().clone(), node_logs: node_logs.load(Ordering::SeqCst) };
    println!("{tag}: {:?}; index head asked {} times; index logs asked {:?}; node logs asked {}", r.got.as_ref().map(|g| (g.logs.len(), g.indexed, g.said())), r.heads, r.index_logs, r.node_logs);
    r
}

fn blocks(r: &Outcome) -> Vec<u64> {
    r.got.as_ref().map(|g| g.logs.iter().filter_map(|l| l.member("blockNumber").and_then(Value::as_str)).filter_map(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).collect()).unwrap_or_default()
}

#[test]
fn an_index_that_catches_up_while_waited_for_is_read_and_its_head_is_asked_each_round() {
    let r = read("k5", Plan { behind_asks: 2, behind: 100, head: 250, limit: None, logs_at: Vec::new(), cap: None }, 1, 200);
    assert!(r.got.is_ok(), "an index that caught up while waited for is read; victim: an auditor reading events by name alone, told they could not be read: {:?}", r.got.as_ref().err());
    assert!(r.heads > 2, "the index head is asked anew each round, never taken from an earlier answer: {}", r.heads);
    assert!(r.index_logs.iter().any(|(f, t)| *f > 100 && *t >= 200), "the tail past the index head is asked of the index once it has it: {:?}", r.index_logs);
}

#[test]
fn a_window_wholly_past_the_index_head_is_waited_for_and_read_once_the_index_reaches_it() {
    let r = read("t57-caught", Plan { behind_asks: 2, behind: 100, head: 250, limit: None, logs_at: Vec::new(), cap: None }, 150, 200);
    assert!(r.got.is_ok(), "victim: a guild drawing a few blocks after its last scan, refused at once because the index is a block or two behind: {:?}", r.got.as_ref().err());
    assert!(r.heads > 2, "the head asked again while waiting: {}", r.heads);
    assert_eq!(r.node_logs, 0, "no node is asked a question with no address");
    let r = read("t57-never", Plan { behind_asks: usize::MAX, behind: 100, head: 100, limit: None, logs_at: Vec::new(), cap: None }, 150, 200);
    let said = format!("{:?}", r.got.as_ref().err().expect("still behind when the wait runs out: unread"));
    assert!(said.contains("BEHIND 100"), "named behind at the head it last gave: {said}");
    assert!(r.heads > 1, "asked more than once before giving up: {}", r.heads);
}

#[test]
fn a_range_the_index_refuses_as_too_wide_is_asked_whole_once_and_unread_naming_its_words() {
    let at = vec![1, 150_000, 500_000];
    let whole = read("t56-whole", Plan { behind_asks: 0, behind: 0, head: 500_000, limit: None, logs_at: at.clone(), cap: None }, 1, 500_000);
    assert_eq!(blocks(&whole), at, "an index that takes the whole range reads it whole");
    let wide = read("t56-wide", Plan { behind_asks: 0, behind: 0, head: 500_000, limit: Some(200_000), logs_at: at, cap: None }, 1, 500_000);
    let said = format!("{:?}", wide.got.as_ref().err().expect("a read naming no address that the index refuses is unread"));
    assert!(said.contains("at most 200000 blocks"), "the index named with its own words, the events it lacks left for the index service to add: {said}");
    assert_eq!(wide.index_logs, vec![(1, 500_000)], "the index is asked the whole range once and never in pieces");
    assert_eq!(wide.node_logs, 0, "no node is asked a question with no address");
}
