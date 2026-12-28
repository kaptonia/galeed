use galeed::json::Value;
use galeed_chain::consensus::{self, Reading};
use galeed_chain::endpoints::{Endpoints, Nodes};
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::wire::{self, W};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const N: u64 = 0x100;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Late {
    Catches,
    Never,
    Past,
}

struct Node {
    name: String,
    late: Option<Late>,
    blocks: Arc<AtomicUsize>,
    heads: Arc<AtomicUsize>,
}

fn w(s: &str) -> W {
    wire::parse(s.as_bytes()).expect("a wire value")
}

fn block() -> String {
    format!("{{\"number\":\"0x{N:x}\",\"hash\":\"0x{}\",\"parentHash\":\"0x{}\",\"timestamp\":\"0x64\",\"baseFeePerGas\":\"0x1\"}}", "ab".repeat(32), "cd".repeat(32))
}

impl Endpoint for Node {
    fn call(&mut self, method: &str, _params: &galeed_chain::json::Value) -> Result<W, Trouble> {
        if self.name == "limited" {
            return Err(Trouble::Node("{\"code\":-32005,\"message\":\"rate limit exceeded\"}".into()));
        }
        let caught = match self.late {
            None => true,
            Some(Late::Catches) => self.blocks.load(Ordering::SeqCst) >= 3,
            Some(Late::Never) | Some(Late::Past) => false,
        };
        match method {
            "eth_blockNumber" => {
                self.heads.fetch_add(1, Ordering::SeqCst);
                let head = if caught || self.late == Some(Late::Past) { N + 2 } else { N - 1 };
                Ok(w(&format!("\"0x{head:x}\"")))
            }
            "eth_getBlockByNumber" => {
                self.blocks.fetch_add(1, Ordering::SeqCst);
                let caught = match self.late {
                    Some(Late::Catches) => self.blocks.load(Ordering::SeqCst) >= 3,
                    other => other.is_none(),
                };
                Ok(w(&if caught { block() } else { "null".to_string() }))
            }
            "eth_chainId" => Ok(w("\"0x1\"")),
            _ => Err(Trouble::Node("{\"code\":-32601,\"message\":\"the method does not exist\"}".into())),
        }
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn place(&self) -> String {
        format!("p-{}", self.name)
    }
}

fn read(late: Late) -> (Reading, usize, usize) {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let blocks = Arc::new(AtomicUsize::new(0));
    let heads = Arc::new(AtomicUsize::new(0));
    let (b, h) = (blocks.clone(), heads.clone());
    let made: Arc<Mutex<Vec<String>>> = Arc::default();
    let nodes = Nodes::new(move |name| {
        made.lock().unwrap().push(name.to_string());
        let mine = name == "late";
        let node = Node {
            name: name.to_string(),
            late: mine.then_some(late),
            blocks: if mine { b.clone() } else { Arc::new(AtomicUsize::new(0)) },
            heads: if mine { h.clone() } else { Arc::new(AtomicUsize::new(0)) },
        };
        (format!("p-{name}"), Ok(Box::new(node) as Box<dyn Endpoint + Send>))
    });
    let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["has","late","limited"]}]}"#).expect("a table");
    let params = Value::Arr(vec![Value::Str(format!("0x{N:x}")), Value::Bool(false)]);
    let r = consensus::load_bearing(&nodes, &eps, 1, "eth_getBlockByNumber", &params);
    (r, blocks.load(Ordering::SeqCst), heads.load(Ordering::SeqCst))
}

fn kind(r: &Reading) -> &'static str {
    r.kind()
}

#[test]
fn a_block_one_node_has_beside_a_null_is_waited_for_and_settles_as_the_family_judges() {
    let mut said = String::new();
    let (r, blocks, heads) = read(Late::Catches);
    said.push_str(&format!("catches: {} blocks {blocks} heads {heads}\n", kind(&r)));
    assert!(matches!(r, Reading::Agreed { endpoints: 2, .. }), "{said}{r:?}");
    assert_eq!(blocks, 3, "{said}");
    let (r, blocks, heads) = read(Late::Never);
    said.push_str(&format!("never: {} blocks {blocks} heads {heads}\n", kind(&r)));
    assert!(matches!(r, Reading::SingleSource { .. }), "{said}{r:?}");
    assert_eq!(blocks, 1 + galeed_chain::judge::not_yet_pauses().len(), "{said}");
    let (r, blocks, heads) = read(Late::Past);
    said.push_str(&format!("past: {} blocks {blocks} heads {heads}\n", kind(&r)));
    assert!(matches!(r, Reading::SingleSource { .. }), "{said}{r:?}");
    assert_eq!(blocks, 2, "{said}");
    if let Ok(d) = std::env::var("T196_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(std::path::Path::new(&d).join("settled-read.txt"), &said);
    }
}
