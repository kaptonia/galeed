use galeed::json::{self as gjson, Value};
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::endpoints::{Endpoints, Node, Nodes};
use galeed_chain::wire::W;
use std::sync::{Arc, Mutex};

pub const KEY_RPC: &str = "rpc";
pub const KEY_BASIS: &str = "basis";
pub const KEY_EXPECTED: &str = "expected";
pub const KEY_ERROR: &str = "error";
pub const KEY_RESULT: &str = "result";

pub struct Recording {
    pub nodes: Nodes,
    pub endpoints: Endpoints,
    pub chains: Vec<u64>,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

impl Recording {
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub fn endpoint_of(chain_id: u64) -> String {
    chain_id.to_string()
}

struct Noted {
    inner: Node,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

impl Endpoint for Noted {
    fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push((self.inner.name(), method.to_string()));
        self.inner.call(method, params)
    }
    fn name(&self) -> String {
        self.inner.name()
    }
    fn place(&self) -> String {
        self.inner.place().to_string()
    }
}

pub fn read(fixture: &W) -> Option<Recording> {
    use galeed_chain::wire::Body;
    let Body::Obj(chains) = &fixture.member(KEY_RPC)?.body else { return None };
    let mut per: Vec<(String, Vec<W>)> = Vec::new();
    let mut ids = Vec::new();
    let mut table = Vec::new();
    let mut add = |name: &str, list: &[W]| -> Option<()> {
        if list.iter().any(|e| e.member("method").is_none() || e.member("params").is_none() || e.member(KEY_RESULT).is_some() == e.member(KEY_ERROR).is_some()) {
            return None;
        }
        match per.iter_mut().find(|(n, _)| n == name) {
            Some((_, ex)) => ex.extend(list.iter().cloned()),
            None => per.push((name.to_string(), list.to_vec())),
        }
        Some(())
    };
    for (chain, exchanges) in chains {
        let id: u64 = chain.parse().ok()?;
        ids.push(id);
        let names = match &exchanges.body {
            Body::Arr(list) => {
                add(&endpoint_of(id), list)?;
                vec![endpoint_of(id)]
            }
            Body::Obj(by_endpoint) => {
                let mut names = Vec::new();
                for (name, list) in by_endpoint {
                    add(name, list.as_arr()?)?;
                    names.push(name.clone());
                }
                if names.is_empty() {
                    return None;
                }
                names
            }
            _ => return None,
        };
        table.push(Value::Obj(vec![
            ("chainId".to_string(), Value::Int(id)),
            ("endpoints".to_string(), Value::Arr(names.into_iter().map(Value::Str).collect())),
        ]));
    }
    ids.sort_unstable();
    table.sort_by_key(|t| t.get("chainId").and_then(|v| if let Value::Int(n) = v { Some(*n) } else { None }).unwrap_or(0));
    let recording = W::of(Body::Obj(vec![(
        galeed_chain::endpoints::RECORDING_RPC.to_string(),
        W::of(Body::Obj(per.into_iter().map(|(n, ex)| (n, W::of(Body::Arr(ex)))).collect())),
    )]));
    let inner = Nodes::replay("scan", &recording).ok()?;
    let asked: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let noted = asked.clone();
    let nodes = Nodes::new(move |name| (inner.place(name), Ok(Box::new(Noted { inner: inner.node(name), asked: noted.clone() }) as Box<dyn Endpoint + Send>)));
    let cfg = Value::Obj(vec![("chains".to_string(), Value::Arr(table)), ("formatVersion".to_string(), Value::Int(1))]);
    let endpoints = Endpoints::from_json(&gjson::canonical(&cfg).ok()?).ok()?;
    Some(Recording { nodes, endpoints, chains: ids, asked })
}
