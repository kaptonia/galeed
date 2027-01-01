use crate::rpc::{Endpoint, Trouble};
use crate::wire::W;
use crate::form::core;
use crate::json::Value as Core;
use galeed::json::{self, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

pub const FORMAT_VERSION: u64 = 1;
pub const KEY_FORMAT: &str = "formatVersion";
pub const KEY_CHAINS: &str = "chains";
pub const KEY_CHAIN_ID: &str = "chainId";
pub const KEY_ENDPOINTS: &str = "endpoints";
pub const KEY_START_BLOCK: &str = "startBlock";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    Json,
    FormatVersion(Option<u64>),
    Shape(&'static str),
    DuplicateChain(u64),
}

impl ConfigError {
    pub fn face(&self) -> Value {
        match self {
            ConfigError::Json => Value::Str("json".into()),
            ConfigError::FormatVersion(None) => Value::Str("format-version:absent".into()),
            ConfigError::FormatVersion(Some(v)) => Value::Str(format!("format-version:{v}")),
            ConfigError::Shape(w) => Value::Str(format!("shape:{w}")),
            ConfigError::DuplicateChain(c) => Value::Str(format!("duplicate-chain:{c}")),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Endpoints {
    chains: BTreeMap<u64, Vec<String>>,
    starts: BTreeMap<u64, u64>,
}

impl Endpoints {
    pub fn kept_on(&self, chain: u64, keep: impl Fn(&str) -> bool) -> Endpoints {
        let mut out = self.clone();
        if let Some(row) = out.chains.get_mut(&chain) {
            let kept: Vec<String> = row.iter().filter(|n| keep(n)).cloned().collect();
            if !kept.is_empty() {
                *row = kept;
            }
        }
        out
    }

    pub fn empty() -> Endpoints {
        Endpoints::default()
    }

    pub fn from_json(b: &[u8]) -> Result<Endpoints, ConfigError> {
        galeed::marks::mark(galeed::marks::Feature::A5);
        Endpoints::parse(b)
    }


    fn parse(b: &[u8]) -> Result<Endpoints, ConfigError> {
        let v = json::read_open(b).ok_or(ConfigError::Json)?;
        if v.as_obj().is_none() {
            return Err(ConfigError::Json);
        }
        match v.get(KEY_FORMAT) {
            Some(Value::Int(n)) if *n == FORMAT_VERSION => {}
            Some(Value::Int(n)) => return Err(ConfigError::FormatVersion(Some(*n))),
            _ => return Err(ConfigError::FormatVersion(None)),
        }
        let Some(Value::Arr(rows)) = v.get(KEY_CHAINS) else {
            return Err(ConfigError::Shape(KEY_CHAINS));
        };
        let mut chains: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        let mut starts: BTreeMap<u64, u64> = BTreeMap::new();
        for row in rows {
            let Some(Value::Int(id)) = row.get(KEY_CHAIN_ID) else {
                return Err(ConfigError::Shape(KEY_CHAIN_ID));
            };
            let Some(Value::Arr(us)) = row.get(KEY_ENDPOINTS) else {
                return Err(ConfigError::Shape(KEY_ENDPOINTS));
            };
            let mut urls = Vec::new();
            for u in us {
                let Some(s) = u.as_str() else {
                    return Err(ConfigError::Shape(KEY_ENDPOINTS));
                };
                if s.is_empty() {
                    return Err(ConfigError::Shape(KEY_ENDPOINTS));
                }
                if !urls.contains(&s.to_string()) {
                    urls.push(s.to_string());
                }
            }
            match row.get(KEY_START_BLOCK) {
                None => {}
                Some(Value::Int(n)) => {
                    starts.insert(*id, *n);
                }
                Some(_) => return Err(ConfigError::Shape(KEY_START_BLOCK)),
            }
            if chains.insert(*id, urls).is_some() {
                return Err(ConfigError::DuplicateChain(*id));
            }
        }
        Ok(Endpoints { chains, starts })
    }

    pub fn one(chain_id: u64, url: &str) -> Endpoints {
        let mut chains = BTreeMap::new();
        chains.insert(chain_id, vec![url.to_string()]);
        Endpoints { chains, starts: BTreeMap::new() }
    }

    pub fn only(&self, chain_id: u64, names: &[String]) -> Endpoints {
        let kept: Vec<String> = self.of(chain_id).iter().filter(|u| names.contains(u)).cloned().collect();
        let mut chains = BTreeMap::new();
        chains.insert(chain_id, kept);
        Endpoints { chains, starts: self.starts.iter().filter(|(id, _)| **id == chain_id).map(|(id, n)| (*id, *n)).collect() }
    }

    pub fn of(&self, chain_id: u64) -> &[String] {
        self.chains.get(&chain_id).map_or(&[], Vec::as_slice)
    }

    pub fn start(&self, chain_id: u64) -> u64 {
        match self.starts.get(&chain_id) {
            Some(given) if GIVEN_STANDS.lock().unwrap_or_else(|e| e.into_inner()).contains(&chain_id) => *given,
            given => given.copied().unwrap_or(0).max(build_start(chain_id)),
        }
    }

    pub fn chain_ids(&self) -> Vec<u64> {
        self.chains.keys().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.chains.values().all(Vec::is_empty)
    }

    pub fn face(&self) -> Value {
        Value::Arr(
            self.chains
                .iter()
                .map(|(id, urls)| {
                    let mut row = vec![
                        (KEY_CHAIN_ID.to_string(), Value::Int(*id)),
                        (KEY_ENDPOINTS.to_string(), Value::Arr(urls.iter().map(|u| Value::Str(u.clone())).collect())),
                    ];
                    if let Some(n) = self.starts.get(id) {
                        row.push((KEY_START_BLOCK.to_string(), Value::Int(*n)));
                    }
                    Value::Obj(row)
                })
                .collect(),
        )
    }
}

static BUILD_STARTS: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());

thread_local! {
    static SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub struct Shown(bool);

pub fn shown() -> Shown {
    Shown(SHOWN.with(|c| c.replace(true)))
}

impl Drop for Shown {
    fn drop(&mut self) {
        SHOWN.with(|c| c.set(self.0));
    }
}

pub fn only_shown() -> bool {
    SHOWN.with(|c| c.get())
}

type Answer = Result<W, Trouble>;

#[allow(clippy::type_complexity)]
fn each_node(nodes: Vec<(String, Box<dyn Endpoint + Send>)>, method: &str, params: &Value, mut enough: impl FnMut(&[(String, Option<&Answer>)]) -> bool, shown: bool) -> Vec<(String, Option<Answer>)> {
    let names: Vec<String> = nodes.iter().map(|(n, _)| n.clone()).collect();
    let (m, p) = (method.to_string(), core(params));
    let seen = names.clone();
    crate::endpoints::until_enough(
        nodes,
        move |(_, mut ep)| crate::patience::ask(ep.as_mut(), &m, &p),
        || Err(Trouble::Transport(crate::rpc::Broke::Short)),
        |slots| {
            let view: Vec<(String, Option<&Answer>)> = seen.iter().cloned().zip(slots.iter().map(Option::as_ref)).collect();
            enough(&view)
        },
        move |got: &Answer| shown && got.is_ok(),
    )
    .into_iter()
    .zip(names)
    .map(|(got, name)| (name, got))
    .collect()
}

pub fn build_starts(chain_id: u64, block: u64) {
    BUILD_STARTS.lock().unwrap_or_else(|e| e.into_inner()).insert(chain_id, block);
}

static GIVEN_STANDS: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());

pub fn given_start_stands(chain_id: u64) {
    GIVEN_STANDS.lock().unwrap_or_else(|e| e.into_inner()).insert(chain_id);
}

static UNDEPLOYED: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

pub fn build_lacks(chain_id: u64, registry: &str) {
    let mut u = UNDEPLOYED.lock().unwrap_or_else(|e| e.into_inner());
    let r = (chain_id, registry.to_ascii_lowercase());
    if !u.contains(&r) {
        u.push(r);
    }
}

pub fn undeployed(chain_id: u64, address: &str) -> bool {
    let a = address.to_ascii_lowercase();
    UNDEPLOYED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(c, r)| *c == chain_id && *r == a)
}


static FLOORS: Mutex<BTreeMap<(u64, String), u64>> = Mutex::new(BTreeMap::new());

pub fn build_floor(chain_id: u64, address: &str, block: u64) {
    FLOORS.lock().unwrap_or_else(|e| e.into_inner()).insert((chain_id, address.to_ascii_lowercase()), block);
}

pub fn floor_of(chain_id: u64, address: &str) -> Option<u64> {
    FLOORS.lock().unwrap_or_else(|e| e.into_inner()).get(&(chain_id, address.to_ascii_lowercase())).copied()
}

pub fn build_start(chain_id: u64) -> u64 {
    BUILD_STARTS.lock().unwrap_or_else(|e| e.into_inner()).get(&chain_id).copied().unwrap_or(0)
}

#[derive(Clone)]
pub struct Node {
    name: String,
    place: String,
    channel: Arc<Mutex<Box<dyn Endpoint + Send>>>,
    handed: Arc<Mutex<Handed>>,
}

#[derive(Default)]
struct Handed {
    catching: bool,
    answers: BTreeMap<(String, Vec<u8>), W>,
}

impl Node {
    fn take_handed(&self, method: &str, params: &Core) -> Option<W> {
        let mut h = self.handed.lock().unwrap_or_else(|e| e.into_inner());
        if h.answers.is_empty() {
            return None;
        }
        let got = h.answers.remove(&(method.to_string(), crate::json::canon_bytes(params)));
        drop(h);
        if got.is_some() {
            let _ = crate::action::answer_for(&self.name, method, params);
        }
        got
    }

    fn catch(&self, asks: impl Iterator<Item = (String, Core)>, got: &Option<Result<crate::rpc::Batched, Trouble>>) {
        let Some(Ok(answers)) = got else { return };
        let mut h = self.handed.lock().unwrap_or_else(|e| e.into_inner());
        if !h.catching {
            return;
        }
        for ((m, p), a) in asks.zip(answers) {
            if let Some(Ok(w)) = a {
                h.answers.insert((m, crate::json::canon_bytes(&p)), w.clone());
            }
        }
    }
}

impl Node {
    pub fn place(&self) -> &str {
        &self.place
    }
}

pub trait Fronts {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Endpoint) -> R) -> R;
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Endpoint) -> R) -> R;
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        self.front(|ep| ep.call(method, params))
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        self.front(|ep| ep.call_within(method, params, within))
    }
    fn waits_out_limits(&self, method: &str) -> bool {
        self.front_ref(|ep| ep.waits_out_limits(method))
    }
    fn asks_a_node(&self) -> bool {
        self.front_ref(|ep| ep.asks_a_node())
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        self.front(|ep| ep.call_batch(asks))
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        None
    }
    fn picked_nonce(&mut self, from: &[u8; 20]) -> Option<u64> {
        self.front(|ep| ep.picked_nonce(from))
    }
    fn name(&self) -> String {
        self.front_ref(|ep| ep.name())
    }
    fn place(&self) -> String {
        self.front_ref(|ep| ep.place())
    }
}

macro_rules! fronted {
    ($($t:ty),+) => {
        $(
            impl $crate::rpc::Endpoint for $t {
                fn call(&mut self, method: &str, params: &$crate::json::Value) -> Result<$crate::wire::W, $crate::rpc::Trouble> {
                    $crate::nodes::Fronts::call(self, method, params)
                }
                fn call_within(&mut self, method: &str, params: &$crate::json::Value, within: std::time::Duration) -> Result<$crate::wire::W, $crate::rpc::Trouble> {
                    $crate::nodes::Fronts::call_within(self, method, params, within)
                }
                fn waits_out_limits(&self, method: &str) -> bool {
                    $crate::nodes::Fronts::waits_out_limits(self, method)
                }
                fn asks_a_node(&self) -> bool {
                    $crate::nodes::Fronts::asks_a_node(self)
                }
                fn call_batch(&mut self, asks: &[$crate::rpc::Ask<'_>]) -> Option<Result<$crate::rpc::Batched, $crate::rpc::Trouble>> {
                    $crate::nodes::Fronts::call_batch(self, asks)
                }
                fn another(&self) -> Option<Box<dyn $crate::rpc::Endpoint + Send>> {
                    $crate::nodes::Fronts::another(self)
                }
                fn picked_nonce(&mut self, from: &[u8; 20]) -> Option<u64> {
                    $crate::nodes::Fronts::picked_nonce(self, from)
                }
                fn name(&self) -> String {
                    $crate::nodes::Fronts::name(self)
                }
                fn place(&self) -> String {
                    $crate::nodes::Fronts::place(self)
                }
            }
        )+
    };
}

pub(crate) use fronted;

fronted!(Node, Taped, Lane);

impl Fronts for Node {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Endpoint) -> R) -> R {
        let mut ch = self.channel.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut **ch)
    }
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        if let Some(w) = self.take_handed(method, params) {
            return Ok(w);
        }
        self.front(|ep| ep.call(method, params))
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        if let Some(w) = self.take_handed(method, params) {
            return Ok(w);
        }
        self.front(|ep| ep.call_within(method, params, within))
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        let got = self.front(|ep| ep.call_batch(asks));
        self.catch(asks.iter().map(|(m, p)| (m.to_string(), p.clone())), &got);
        got
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Endpoint) -> R) -> R {
        let ch = self.channel.lock().unwrap_or_else(|e| e.into_inner());
        f(&**ch)
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        let channel = self.front_ref(|ep| ep.another())?;
        Some(Box::new(Node { name: self.name.clone(), place: self.place.clone(), channel: Arc::new(Mutex::new(channel)), handed: self.handed.clone() }))
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn place(&self) -> String {
        Node::place(self).to_string()
    }
}

struct Refusing(String, Trouble);

impl Endpoint for Refusing {
    fn call(&mut self, _method: &str, _params: &Core) -> Result<W, Trouble> {
        Err(self.1.clone())
    }
    fn asks_a_node(&self) -> bool {
        false
    }
    fn name(&self) -> String {
        self.0.clone()
    }
    fn place(&self) -> String {
        self.name()
    }
}

struct Awaiting(std::sync::Arc<crate::consensus::Line>, Box<dyn Endpoint + Send>);

fn asks_the_chain(method: &str) -> bool {
    method == crate::consensus::CHAIN_ID_METHOD
}

impl Awaiting {
    fn kept<R>(&mut self, ask: impl FnOnce(&mut (dyn Endpoint + Send)) -> Result<R, Trouble>) -> Result<R, Trouble> {
        let _early = self.0.asking();
        self.in_chain()?;
        ask(self.1.as_mut())
    }

    fn in_chain(&mut self) -> Result<(), Trouble> {
        self.0.waited(self.1.as_mut()).inspect_err(|t| crate::fates::out(&self.1.place(), t))
    }
}

impl Endpoint for Awaiting {
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        if asks_the_chain(method) {
            return self.1.call(method, params);
        }
        self.kept(|ep| ep.call(method, params))
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        if asks_the_chain(method) {
            return self.1.call_within(method, params, within);
        }
        self.kept(|ep| ep.call_within(method, params, within))
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        if asks.iter().any(|(m, _)| asks_the_chain(m)) {
            return self.1.call_batch(asks);
        }
        let _early = self.0.asking();
        match self.in_chain() {
            Err(t) => Some(Err(t)),
            Ok(()) => self.1.call_batch(asks),
        }
    }
    fn waits_out_limits(&self, method: &str) -> bool {
        self.1.waits_out_limits(method)
    }
    fn asks_a_node(&self) -> bool {
        self.1.asks_a_node()
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        Some(Box::new(Awaiting(self.0.clone(), self.1.another()?)))
    }
    fn name(&self) -> String {
        self.1.name()
    }
    fn place(&self) -> String {
        self.1.place()
    }
}

struct Lane {
    ep: Box<dyn Endpoint + Send>,
    own: bool,
}

impl Fronts for Lane {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Endpoint) -> R) -> R {
        if !std::mem::replace(&mut self.own, true) {
            if let Some(ep) = self.ep.another() {
                self.ep = ep;
            }
        }
        f(self.ep.as_mut())
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Endpoint) -> R) -> R {
        f(self.ep.as_ref())
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        self.ep.another()
    }
}

pub type Open = dyn Fn(&str) -> (String, Result<Box<dyn Endpoint + Send>, Trouble>) + Send + Sync;

struct Held {
    open: Box<Open>,
    nodes: Mutex<BTreeMap<String, Node>>,
    left: Mutex<BTreeMap<String, Trouble>>,
    taped: crate::tape_proofs::TapeProofs,
}

#[derive(Clone)]
pub struct Nodes {
    held: Arc<Held>,
}

impl Nodes {
    pub fn new(open: impl Fn(&str) -> (String, Result<Box<dyn Endpoint + Send>, Trouble>) + Send + Sync + 'static) -> Nodes {
        Nodes::with_proofs(crate::tape_proofs::TapeProofs::default(), open)
    }

    fn with_proofs(taped: crate::tape_proofs::TapeProofs, open: impl Fn(&str) -> (String, Result<Box<dyn Endpoint + Send>, Trouble>) + Send + Sync + 'static) -> Nodes {
        Nodes { held: Arc::new(Held { open: Box::new(open), nodes: Mutex::new(BTreeMap::new()), left: Mutex::new(BTreeMap::new()), taped }) }
    }

    pub fn proofs_on_tape(&self) -> &crate::tape_proofs::TapeProofs {
        &self.held.taped
    }

    pub fn live() -> Nodes {
        Nodes::new(|name| {
            let place = crate::endpoints::place_of(name);
            let got = on_call_tape(&place, || crate::body::open(name)).unwrap_or_else(|| crate::body::open(name));
            (place, got)
        })
    }

    pub fn node(&self, name: &str) -> Node {
        let mut nodes = self.held.nodes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = nodes.get(name) {
            return n.clone();
        }
        let (place, channel) = (self.held.open)(name);
        let channel: Box<dyn Endpoint + Send> = match channel {
            Ok(c) => c,
            Err(t) => Box::new(Refusing(name.to_string(), t)),
        };
        let n = Node { name: name.to_string(), place, channel: Arc::new(Mutex::new(channel)), handed: Arc::new(Mutex::new(Handed::default())) };
        nodes.insert(name.to_string(), n.clone());
        n
    }

    pub fn leave(&self, name: &str, t: Trouble) {
        self.held.left.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_string(), t);
    }

    pub fn left(&self, name: &str) -> Option<Trouble> {
        self.held.left.lock().unwrap_or_else(|e| e.into_inner()).get(name).cloned()
    }

    pub fn place(&self, name: &str) -> String {
        self.node(name).place
    }

    pub fn channels(&self, names: &[String]) -> Vec<(String, Box<dyn Endpoint + Send>)> {
        let mut seen: Vec<String> = Vec::new();
        let mut out: Vec<(String, Box<dyn Endpoint + Send>)> = Vec::new();
        for name in names {
            let node = self.node(name);
            if seen.contains(&node.place) {
                continue;
            }
            seen.push(node.place.clone());
            match self.left(name).or_else(|| crate::phase::passed_over(&node.place)) {
                Some(t) => out.push((name.clone(), Box::new(Refusing(name.clone(), t)))),
                None => match crate::consensus::line_of(&node.place) {
                    Some(line) => out.push((name.clone(), Box::new(Awaiting(line, crate::oneread::one_ask(Box::new(node)))))),
                    None => out.push((name.clone(), crate::oneread::one_ask(Box::new(node)))),
                },
            }
        }
        out
    }

    pub(crate) fn lane(&self, name: &str) -> Option<Box<dyn Endpoint + Send>> {
        let (_, ep) = self.channels(std::slice::from_ref(&name.to_string())).pop()?;
        Some(Box::new(Lane { ep, own: false }))
    }

    fn asked_nodes(&self, names: &[String]) -> Vec<Node> {
        let mut seen: Vec<String> = Vec::new();
        let mut nodes: Vec<Node> = Vec::new();
        for name in names {
            let node = self.node(name);
            if seen.contains(&node.place) {
                continue;
            }
            seen.push(node.place.clone());
            let fits = crate::consensus::line_of(&node.place).is_none_or(|l| l.fits());
            if fits && self.left(name).is_none() && crate::phase::passed_over(&node.place).is_none() {
                nodes.push(node);
            }
        }
        nodes
    }

    pub fn ask_layer(&self, names: &[String], asks: &[crate::proved::Ask]) {
        if asks.len() < 2 || crate::action::current().is_none() {
            return;
        }
        let nodes = self.asked_nodes(names);
        let asks: Vec<crate::proved::Ask> = asks.to_vec();
        let _ = crate::endpoints::until_enough(
            nodes,
            move |mut node| {
                {
                    let mut h = node.handed.lock().unwrap_or_else(|e| e.into_inner());
                    h.answers.clear();
                    h.catching = true;
                }
                crate::ahead::ask_ahead(&mut node, &crate::proved::lent(&asks));
                node.handed.lock().unwrap_or_else(|e| e.into_inner()).catching = false;
            },
            || (),
            crate::endpoints::every,
            |_| false,
        );
    }

    pub fn ask(&self, names: &[String], method: &str, params: &Value) -> Vec<(String, Result<W, Trouble>)> {
        self.ask_until(names, method, params, None, false)
    }

    pub fn ask_at(&self, names: &[String], method: &str, params: &Value, floor: Option<u64>) -> Vec<(String, Result<W, Trouble>)> {
        self.ask_until(names, method, params, floor, false)
    }

    pub fn ask_every(&self, names: &[String], method: &str, params: &Value) -> Vec<(String, Result<W, Trouble>)> {
        self.ask_until(names, method, params, None, true)
    }

    fn ask_until(&self, names: &[String], method: &str, params: &Value, floor: Option<u64>, all: bool) -> Vec<(String, Result<W, Trouble>)> {
        type View<'a> = [(String, Option<&'a Result<W, Trouble>>)];
        let (m, p) = (method.to_string(), params.clone());
        let aside: Vec<String> = names.iter().filter(|n| crate::consensus::unheard(&self.place(n))).cloned().collect();
        let enough = move |view: &View<'_>| {
            if all || m == crate::rpc::BROADCAST {
                return false;
            }
            let arrived: Vec<(String, Result<W, crate::judge::Missing>)> = view.iter().filter(|(n, _)| !aside.contains(n)).filter_map(|(n, a)| a.map(|a| (n.clone(), a.clone().map_err(crate::judge::Missing::Trouble)))).collect();
            crate::judge_own::enough(&m, &p, &arrived, floor)
        };
        let shown = only_shown();
        let mut got = each_node(self.channels(names), method, params, &enough, shown);
        let viewed = |got: &[(String, Option<Result<W, Trouble>>)]| -> Vec<(String, Option<Result<W, Trouble>>)> { got.to_vec() };
        let view_of = |got: &[(String, Option<Result<W, Trouble>>)]| enough(&got.iter().map(|(n, a)| (n.clone(), a.as_ref())).collect::<Vec<_>>());
        let had_enough = view_of(&got);
        let again: Vec<usize> = if had_enough {
            Vec::new()
        } else {
            got.iter()
                .enumerate()
                .filter(|(_, (n, a))| matches!(a, Some(Err(t)) if crate::patience::asked_again(method, t)) && self.left(n).is_none() && crate::phase::passed_over(&self.place(n)).is_none() && crate::action::unnamed(&self.place(n)).is_none())
                .map(|(i, _)| i)
                .collect()
        };
        if !again.is_empty() && method != crate::rpc::BROADCAST {
            crate::action::step_aside(crate::patience::waited(AGAIN_AFTER));
            let names: Vec<String> = again.iter().map(|i| got[*i].0.clone()).collect();
            let before: Vec<(String, Option<Result<W, Trouble>>)> = viewed(&got).into_iter().filter(|(n, a)| a.is_some() && !names.contains(n)).collect();
            let more = |view: &View<'_>| {
                let mut all_in: Vec<(String, Option<&Result<W, Trouble>>)> = before.iter().map(|(n, a)| (n.clone(), a.as_ref())).collect();
                all_in.extend(view.iter().cloned());
                enough(&all_in)
            };
            for (name, a) in each_node(self.channels(&names), method, params, more, shown) {
                if let Some(slot) = got.iter_mut().find(|(n, _)| *n == name) {
                    slot.1 = a;
                }
            }
        }
        if method != crate::rpc::BROADCAST && view_of(&got) {
            for (n, a) in &got {
                if a.is_none() && self.left(n).is_none() && crate::consensus::undeclared(&self.place(n)) {
                    crate::consensus::not_heard(&self.place(n));
                }
            }
        }
        let got: Vec<(String, Result<W, Trouble>)> = got.into_iter().filter_map(|(n, a)| a.map(|a| (n, a))).collect();
        if got.iter().any(|(_, a)| a.is_ok()) {
            for (n, a) in &got {
                self.heard(n, method, a);
            }
        }
        got
    }

    pub fn heard(&self, name: &str, method: &str, got: &Result<W, Trouble>) {
        let Err(t) = got else { return };
        if crate::oneread::passes_over(method, t) && self.left(name).is_none() {
            crate::phase::pass_over(&self.place(name), t);
        }
    }

    pub fn call(&self, name: &str, method: &str, params: &Value) -> Result<Value, Trouble> {
        if let Some(t) = self.left(name) {
            return Err(t);
        }
        let mut node = self.node(name);
        if let Some(line) = crate::consensus::line_of(&node.place) {
            let mut ch = node.channel.lock().unwrap_or_else(|e| e.into_inner());
            line.waited(&mut **ch)?;
        }
        let w = crate::patience::ask(&mut node, method, &core(params))?;
        crate::judge_own::read_as_compared(method, params, &w).ok_or_else(|| outside(name))
    }
}

pub const AGAIN_AFTER: std::time::Duration = crate::patience::RATE_LIMITED[0];

pub const RECORDING_RPC: &str = "rpc";

pub struct SceneDoc {
    pub doc: W,
    pub values: Value,
}

impl SceneDoc {
    pub fn read(bytes: &[u8]) -> Option<SceneDoc> {
        let doc = crate::wire::parse(bytes)?;
        let values = crate::wire::value_of(&without_recordings(&doc))?;
        Some(SceneDoc { doc, values })
    }

    pub fn recording(&self) -> Option<W> {
        recording_in(&self.doc)
    }
}

impl std::ops::Deref for SceneDoc {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.values
    }
}

pub fn recording_in(doc: &W) -> Option<W> {
    use crate::wire::Body;
    Some(W::of(Body::Obj(vec![(RECORDING_RPC.to_string(), doc.member(RECORDING_RPC)?.clone())])))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeUnread {
    NotJson,
    NotTape,
}

pub fn tape_of(bytes: &[u8]) -> Result<W, TapeUnread> {
    use crate::wire::Body;
    let doc = crate::wire::parse(bytes).ok_or(TapeUnread::NotJson)?;
    let tape = recording_in(&doc).ok_or(TapeUnread::NotTape)?;
    let Some(Body::Obj(names)) = tape.member(RECORDING_RPC).map(|r| &r.body) else { return Err(TapeUnread::NotTape) };
    for (name, section) in names {
        let exchanges = section.as_arr().ok_or(TapeUnread::NotTape)?;
        if !exchanges.iter().all(|e| e.member("method").and_then(W::as_str).is_some()) {
            return Err(TapeUnread::NotTape);
        }
        rounds_of(&name, exchanges).map_err(|_| TapeUnread::NotTape)?;
    }
    Ok(tape)
}

fn without_recordings(w: &W) -> W {
    use crate::wire::Body;
    W::of(match &w.body {
        Body::Obj(ms) => Body::Obj(ms.iter().filter(|(k, _)| k != RECORDING_RPC).map(|(k, v)| (k.clone(), without_recordings(v))).collect()),
        Body::Arr(a) => Body::Arr(a.iter().map(without_recordings).collect()),
        other => other.clone(),
    })
}

impl Nodes {
    pub fn replay(tag: &str, recording: &W) -> Result<Nodes, Trouble> {
        let Some(crate::wire::Body::Obj(names)) = recording.member(RECORDING_RPC).map(|r| r.body.clone()) else {
            return Err(Trouble::Contradiction(format!("{tag}: no {RECORDING_RPC} member")));
        };
        let mut replays: BTreeMap<String, Ordered> = BTreeMap::new();
        for (name, exchanges) in names {
            let rounds = rounds_of(&name, exchanges.as_arr().unwrap_or(&[]))?;
            replays.insert(name.clone(), Ordered { rounds, walked: walked_of(tag, &name) });
        }
        let replays = Mutex::new(replays);
        let tag = tag.to_string();
        let taped = crate::tape_proofs::TapeProofs::of(&crate::tape_proofs::sections_of(recording));
        Ok(Nodes::with_proofs(taped, move |name| {
            let place = format!("{tag}#{name}");
            match replays.lock().unwrap_or_else(|e| e.into_inner()).remove(name) {
                Some(r) => (place, Ok(Box::new(r) as Box<dyn Endpoint + Send>)),
                None => (place, crate::rpc::Replay::new(name, &[]).map(|r| Box::new(r) as Box<dyn Endpoint + Send>)),
            }
        }))
    }

    pub fn answering(tag: &str, per: &[(&str, Vec<(&str, Value, Result<Value, Value>)>)]) -> Nodes {
        use crate::wire::{written, Body};
        let names: Vec<(String, W)> = per
            .iter()
            .map(|(name, ex)| {
                let rows: Vec<W> = ex
                    .iter()
                    .map(|(m, p, a)| {
                        let answer = match a {
                            Ok(r) => ("result".to_string(), written(r)),
                            Err(e) => ("error".to_string(), written(e)),
                        };
                        W::of(Body::Obj(vec![("method".to_string(), W::of(Body::Str(m.to_string()))), ("params".to_string(), written(p)), answer]))
                    })
                    .collect();
                (name.to_string(), W::of(Body::Arr(rows)))
            })
            .collect();
        let recording = W::of(Body::Obj(vec![(RECORDING_RPC.to_string(), W::of(Body::Obj(names)))]));
        Nodes::replay(tag, &recording).unwrap_or_else(|t| Nodes::new(move |name| (name.to_string(), Err(t.clone()))))
    }

    pub fn taped(open: impl Fn(&str) -> (String, Result<Box<dyn Endpoint + Send>, Trouble>) + Send + Sync + 'static) -> (Nodes, Tape) {
        let tape = Tape::default();
        (Nodes::taping(tape.clone(), open), tape)
    }

    pub fn taping(tape: Tape, open: impl Fn(&str) -> (String, Result<Box<dyn Endpoint + Send>, Trouble>) + Send + Sync + 'static) -> Nodes {
        Nodes::new(move |name| {
            let (place, channel) = open(name);
            let channel = channel.map(|c| Box::new(Taped { name: name.to_string(), recorder: crate::rpc::Recorder::new(c), tape: tape.clone(), copied: 0 }) as Box<dyn Endpoint + Send>);
            (place, channel)
        })
    }
}

#[derive(Clone, Default)]
pub struct Tape(Arc<Mutex<BTreeMap<String, Vec<W>>>>);

impl Tape {
    pub fn recording(&self) -> Option<W> {
        use crate::wire::Body;
        let all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if all.values().all(Vec::is_empty) {
            return None;
        }
        let names: Vec<(String, W)> = all.iter().map(|(n, ex)| (n.clone(), W::of(Body::Arr(ex.clone())))).collect();
        Some(W::of(Body::Obj(vec![(RECORDING_RPC.to_string(), W::of(Body::Obj(names)))])))
    }

    pub fn settled(&self) -> Option<W> {
        use crate::wire::Body;
        let all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<(String, W)> = Vec::new();
        for (name, ex) in all.iter() {
            let mut kept: Vec<W> = Vec::new();
            for e in ex {
                if e.member("result").is_some_and(|r| r.body == Body::Null) {
                    continue;
                }
                match kept.iter_mut().rev().find(|x| same_question(x, e)) {
                    Some(last) if same_answer(last, e) => *last = with_asked(last, asked_count(last) + 1),
                    _ => kept.push(e.clone()),
                }
            }
            if !kept.is_empty() {
                out.push((name.clone(), W::of(Body::Arr(kept))));
            }
        }
        (!out.is_empty()).then(|| W::of(Body::Obj(vec![(RECORDING_RPC.to_string(), W::of(Body::Obj(out)))])))
    }
}

fn same_question(a: &W, b: &W) -> bool {
    a.member("method") == b.member("method") && a.member("params") == b.member("params")
}

pub const ASKED: &str = "asked";

fn same_answer(a: &W, b: &W) -> bool {
    a.member("result") == b.member("result") && a.member("error") == b.member("error")
}

fn asked_count(e: &W) -> usize {
    match e.member(ASKED).map(|n| &n.body) {
        Some(crate::wire::Body::Num(n)) => n.parse::<usize>().ok().filter(|n| *n >= 1).unwrap_or(1),
        _ => 1,
    }
}

fn with_asked(e: &W, n: usize) -> W {
    use crate::wire::Body;
    let Body::Obj(ms) = &e.body else { return e.clone() };
    let mut ms: Vec<(String, W)> = ms.iter().filter(|(k, _)| k != ASKED).cloned().collect();
    ms.push((ASKED.to_string(), W::of(Body::Num(n.to_string()))));
    W::of(Body::Obj(ms))
}

fn rounds_of(name: &str, exchanges: &[W]) -> Result<Vec<Round>, Trouble> {
    let mut rounds: Vec<Vec<(usize, W)>> = vec![Vec::new()];
    for (i, e) in exchanges.iter().enumerate() {
        let from: usize = exchanges[..i].iter().filter(|x| same_question(x, e)).map(asked_count).sum();
        let to = from + asked_count(e);
        if rounds.len() < to {
            rounds.resize_with(to, Vec::new);
        }
        for round in &mut rounds[from..to] {
            round.push((i, spelled_once(e)));
        }
    }
    rounds.into_iter().map(|r| Round::new(name, r)).collect()
}

#[derive(Default)]
struct Walked {
    asked: BTreeMap<String, usize>,
    reached: usize,
}

impl Walked {
    fn turn(&mut self, counted: String, reads_the_head: bool, place: impl Fn(usize) -> Option<usize>) -> usize {
        let n = self.asked.get(&counted).copied().unwrap_or(0);
        let at = place(n);
        if let (true, Some(at), Some(last)) = (reads_the_head, at, n.checked_sub(1).and_then(&place)) {
            if last < at && self.reached < at {
                return n - 1;
            }
        }
        self.asked.insert(counted, n + 1);
        self.reached = self.reached.max(at.map_or(0, |at| at + 1));
        n
    }
}

type Walk = Arc<Mutex<Walked>>;

fn replay_order() -> &'static Mutex<BTreeMap<(String, String), Walk>> {
    static ORDER: std::sync::OnceLock<Mutex<BTreeMap<(String, String), Walk>>> = std::sync::OnceLock::new();
    ORDER.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn walked_of(tag: &str, name: &str) -> Walk {
    replay_order().lock().unwrap_or_else(|e| e.into_inner()).entry((tag.to_string(), name.to_string())).or_default().clone()
}

pub fn forget_replay_order() {
    replay_order().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

#[derive(Clone)]
enum CallTape {
    Replay { tag: String, recording: Arc<W> },
    Record { tape: Tape },
}

static CALL_TAPE: Mutex<Option<CallTape>> = Mutex::new(None);

fn call_tape() -> Option<CallTape> {
    CALL_TAPE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub struct Armed {
    before: Option<Option<CallTape>>,
}

impl Drop for Armed {
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            *CALL_TAPE.lock().unwrap_or_else(|e| e.into_inner()) = before;
        }
    }
}

fn arm(t: CallTape) -> Armed {
    let mut held = CALL_TAPE.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_some() {
        return Armed { before: None };
    }
    Armed { before: Some(held.replace(t)) }
}

pub fn replay_call(tag: &str, bytes: &[u8]) -> Result<Armed, TapeUnread> {
    let recording = tape_of(bytes)?;
    Ok(arm(CallTape::Replay { tag: tag.to_string(), recording: Arc::new(recording) }))
}

pub fn record_call(tape: Tape) -> Armed {
    arm(CallTape::Record { tape })
}

pub fn call_taped() -> bool {
    call_tape().is_some()
}

pub fn call_replayed() -> bool {
    matches!(call_tape(), Some(CallTape::Replay { .. }))
}

fn section(recording: &W, name: &str) -> Vec<W> {
    recording.member(RECORDING_RPC).and_then(|r| r.member(name)).and_then(|s| s.as_arr()).map(<[W]>::to_vec).unwrap_or_default()
}

pub fn on_call_tape(place: &str, open: impl FnOnce() -> Result<Box<dyn Endpoint + Send>, Trouble>) -> Option<Result<Box<dyn Endpoint + Send>, Trouble>> {
    match call_tape()? {
        CallTape::Replay { tag, recording } => {
            let rounds = rounds_of(place, &section(&recording, place));
            Some(rounds.map(|rounds| Box::new(Ordered { rounds, walked: walked_of(&tag, place) }) as Box<dyn Endpoint + Send>))
        }
        CallTape::Record { tape } => Some(open().map(|c| Box::new(Taped { name: place.to_string(), recorder: crate::rpc::Recorder::new(c), tape, copied: 0 }) as Box<dyn Endpoint + Send>)),
    }
}

struct Question {
    key: String,
    any_sender: Option<String>,
    reads_the_head: bool,
}

fn key_of(method: &str, params: &Core) -> String {
    format!("{method} {}", String::from_utf8_lossy(&crate::json::canon_bytes(params)))
}

impl Question {
    fn of(method: &str, params: &Core) -> Question {
        let any_sender = (method == "eth_getLogs").then_some(params).and_then(|params| {
            let Core::Arr(ps) = params else { return None };
            let [Core::Obj(filter)] = ps.as_slice() else { return None };
            let mut filter = filter.clone();
            let topics = &mut filter.iter_mut().find(|(k, _)| k == "topics")?.1;
            let Core::Arr(t) = &*topics else { return None };
            let [event, _] = t.as_slice() else { return None };
            *topics = Core::Arr(vec![event.clone()]);
            Some(key_of(method, &Core::Arr(vec![Core::Obj(filter)])))
        });
        let reads_the_head = method == crate::consensus::HEAD_METHOD || (method == crate::chaintime::BLOCK_METHOD && params.as_arr().and_then(|ps| ps.first()).and_then(Core::as_str) == Some("latest"));
        Question { key: key_of(method, params), any_sender, reads_the_head }
    }
}

struct Round {
    replay: crate::rpc::Replay,
    places: BTreeMap<String, usize>,
}

fn spelled_once(e: &W) -> W {
    use crate::wire::Body;
    let (Body::Obj(ms), Some(method)) = (&e.body, e.member("method").and_then(W::as_str)) else { return e.clone() };
    let one = |p: &W| crate::wire::to_core(p).map_or_else(|| p.clone(), |v| crate::wire::from_core(&one_spelling(method, &v)));
    W::of(Body::Obj(ms.iter().map(|(k, v)| (k.clone(), if k == "params" { one(v) } else { v.clone() })).collect()))
}

impl Round {
    fn new(name: &str, held: Vec<(usize, W)>) -> Result<Round, Trouble> {
        let mut places = BTreeMap::new();
        for (at, e) in &held {
            let params = e.member("params").map_or(Some(Core::Arr(Vec::new())), crate::wire::to_core);
            if let (Some(method), Some(params)) = (e.member("method").and_then(W::as_str), params) {
                places.entry(key_of(method, &params)).or_insert(*at);
            }
        }
        let exchanges: Vec<W> = held.into_iter().map(|(_, e)| e).collect();
        Ok(Round {
            replay: crate::rpc::Replay::new(name, &exchanges)?,
            places,
})
    }

    fn holds(&mut self, method: &str, params: &Core) -> bool {
        let held = !matches!(self.call(method, params), Err(Trouble::NotServed(_)));
        self.replay.asked.pop();
        held
    }

    fn place(&self, q: &Question) -> Option<usize> {
        [Some(q.key.as_str()), q.any_sender.as_deref()].into_iter().flatten().find_map(|key| self.places.get(key).copied())
    }

    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        self.replay.call(method, &one_spelling(method, params))
    }


}

struct Ordered {
    rounds: Vec<Round>,
    walked: Walk,
}

impl Endpoint for Ordered {
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        let first = self.rounds[0].call(method, params);
        let Some(key) = self.rounds[0].replay.asked.last().cloned() else { return first };
        let question = Question::of(method, &one_spelling(method, params));
        let place = |n: usize| self.rounds.iter().take(n + 1).rev().find_map(|r| r.place(&question));
        let n = self.walked.lock().unwrap_or_else(|e| e.into_inner()).turn(key, question.reads_the_head, place);
        for round in self.rounds[1..].iter_mut().take(n).rev() {
            match round.call(method, params) {
                Err(Trouble::NotServed(_)) => continue,
                got => return got,
            }
        }
        first
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        Some(Ok(asks.iter().map(|(m, p)| self.rounds[0].holds(m, p).then(|| self.call(m, p))).collect()))
    }
    fn name(&self) -> String {
        self.rounds[0].replay.name()
    }
    fn place(&self) -> String {
        self.rounds[0].replay.place()
    }
}

struct Taped {
    name: String,
    recorder: crate::rpc::Recorder,
    tape: Tape,
    copied: usize,
}

impl Taped {
    fn copied(&mut self, out: Result<W, Trouble>) -> Result<W, Trouble> {
        self.copy();
        out
    }
    fn copy(&mut self) {
        let new = &self.recorder.exchanges[self.copied..];
        self.tape.0.lock().unwrap_or_else(|e| e.into_inner()).entry(self.name.clone()).or_default().extend_from_slice(new);
        self.copied = self.recorder.exchanges.len();
    }
}

impl Fronts for Taped {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Endpoint) -> R) -> R {
        f(&mut self.recorder)
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Endpoint) -> R) -> R {
        f(&self.recorder)
    }
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        let out = self.recorder.call(method, params);
        self.copied(out)
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        let out = self.recorder.call_within(method, params, within);
        self.copied(out)
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        let out = self.recorder.call_batch(asks);
        self.copy();
        out
    }
    fn name(&self) -> String {
        self.name.clone()
    }
}

pub const OUTSIDE: &str = "的答出了律的值域";

pub fn outside(name: &str) -> Trouble {
    Trouble::Transport(crate::rpc::Broke::Said(format!("{name}{OUTSIDE}")))
}

pub fn is_outside(t: &Trouble) -> bool {
    matches!(t, Trouble::Transport(crate::rpc::Broke::Said(w)) if w.ends_with(OUTSIDE))
}

pub const NOT_AN_ADDRESS: &str = "不成节点地址";

pub fn address_trouble(url: &str) -> Trouble {
    refused_address(url, crate::body::url_of(url).err().unwrap_or(crate::body::URL_FORM))
}

fn refused_address(url: &str, why: &str) -> Trouble {
    Trouble::Transport(crate::rpc::Broke::Said(format!("{NOT_AN_ADDRESS}({why}):{}", galeed_net::sayable(url))))
}

pub fn unread_address(t: &Trouble) -> Option<&'static str> {
    let Trouble::Transport(crate::rpc::Broke::Said(said)) = t else { return None };
    let rest = said.strip_prefix(NOT_AN_ADDRESS)?.strip_prefix('(')?;
    let (why, _) = rest.split_once(')')?;
    crate::body::URL_REFUSALS.iter().copied().find(|n| *n == why)
}

pub fn one_spelling(method: &str, params: &Core) -> Core {
    let Core::Arr(ps) = params else { return params.clone() };
    let [Core::Obj(filter)] = ps.as_slice() else { return params.clone() };
    if method != "eth_getLogs" {
        return params.clone();
    }
    let low = |v: &Core| match v {
        Core::Str(s) => Core::Str(s.to_ascii_lowercase()),
        Core::Arr(a) => Core::Arr(a.iter().map(|x| x.as_str().map_or_else(|| x.clone(), |s| Core::Str(s.to_ascii_lowercase()))).collect()),
        other => other.clone(),
    };
    let mut out: Vec<(String, Core)> = filter.iter().filter(|(k, _)| k != "address" && k != "topics").cloned().collect();
    let address = match filter.iter().find(|(k, _)| k == "address").map(|(_, v)| v) {
        None => Core::Arr(Vec::new()),
        Some(Core::Str(s)) => Core::Arr(vec![Core::Str(s.to_ascii_lowercase())]),
        Some(other) => low(other),
    };
    let topics = match filter.iter().find(|(k, _)| k == "topics").map(|(_, v)| v) {
        None => Core::Arr(Vec::new()),
        Some(Core::Arr(t)) => Core::Arr(t.iter().map(low).collect()),
        Some(other) => other.clone(),
    };
    out.push(("address".to_string(), address));
    out.push(("topics".to_string(), topics));
    Core::Arr(vec![Core::Obj(out)])
}

pub trait Record {
    fn fact(&self, key: &str) -> Option<Value>;
    fn keep(&self, key: &str, fact: Value);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Batches(std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl Endpoint for Batches {
        fn call(&mut self, _: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            Ok(crate::wire::parse(b"\"0x1\"").unwrap())
        }
        fn waits_out_limits(&self, method: &str) -> bool {
            method == "eth_getLogs"
        }
        fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(Ok(asks.iter().map(|_| Some(Ok(crate::wire::parse(b"\"0x2\"").unwrap()))).collect()))
        }
        fn name(&self) -> String {
            "batches".into()
        }
        fn place(&self) -> String {
            "batches".into()
        }
    }

    #[test]
    fn a_node_passes_on_its_channels_batch_and_its_own_waiting() {
        let posts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let p2 = posts.clone();
        let n = Nodes::new(move |name| (format!("g11-{name}"), Ok(Box::new(Batches(p2.clone())) as Box<dyn Endpoint + Send>)));
        let mut node = n.node("a");
        let qs = vec![Core::Arr(vec![]), Core::Arr(vec![Core::Int(1)])];
        let qs: Vec<crate::rpc::Ask<'_>> = qs.into_iter().map(|p| ("eth_getBlockByNumber", p)).collect();
        let got = Endpoint::call_batch(&mut node, &qs).expect("the batch goes through").expect("answered");
        assert_eq!(got.len(), 2);
        assert_eq!(posts.load(std::sync::atomic::Ordering::SeqCst), 1, "one batch, one post");
        assert!(Endpoint::waits_out_limits(&node, "eth_getLogs"), "the channel's own waiting is seen through the node");
        assert!(!Endpoint::waits_out_limits(&node, "eth_call"));
        assert_eq!(Endpoint::name(&node), "a", "the node keeps its own name");
        assert_eq!(Endpoint::place(&node), "g11-a", "and its own place");
        let posts2 = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let p3 = posts2.clone();
        let (taped, _tape) = Nodes::taped(move |name| (format!("g11t-{name}"), Ok(Box::new(Batches(p3.clone())) as Box<dyn Endpoint + Send>)));
        let mut t = taped.node("t");
        assert!(Endpoint::waits_out_limits(&t, "eth_getLogs") == crate::rpc::Recorder::new(Box::new(Batches(posts2.clone()))).waits_out_limits("eth_getLogs"), "a taped node answers as its recorder does");
        assert!(Endpoint::call(&mut t, "eth_chainId", &Core::Arr(vec![])).is_ok());
    }

    #[test]
    fn every_endpoint_method_is_forwarded() {
        let src = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(f)).unwrap();
        let fns = |body: &str| -> std::collections::BTreeSet<String> {
            body.lines().filter_map(|l| l.trim().strip_prefix("fn ")).map(|r| r.split(['(', '<']).next().unwrap().to_string()).collect()
        };
        let block = |text: &str, head: &str| -> String {
            let at = text.find(head).unwrap_or_else(|| panic!("{head}"));
            let rest = &text[at..];
            let end = rest.find("\n}\n").unwrap();
            rest[..end].to_string()
        };
        let rpc = src("../../../vendor/zikaron-crates/crates/zikaron-anchor/src/rpc.rs");
        let me = src("nodes.rs");
        let trait_fns = fns(&block(&rpc, "pub trait Endpoint {"));
        let mut base = fns(&block(&me, "pub trait Fronts {"));
        base.remove("front");
        base.remove("front_ref");
        let blanket = fns(&block(&me, "macro_rules! fronted {"));
        assert_eq!(trait_fns, base, "the base forwards every method of the trait");
        assert_eq!(trait_fns, blanket, "and the one implementation names every one");
    }

    struct Serves(String);

    impl Endpoint for Serves {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            if method == "eth_getCode" && self.0 == "b" {
                return Err(Trouble::Transport(crate::rpc::Broke::Unserved { node: "b".into(), method: method.into() }));
            }
            Ok(crate::wire::parse(b"\"0x60\"").unwrap())
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    #[test]
    fn a_question_a_rest_row_does_not_serve_leaves_it_asked_for_the_rest_of_the_round() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let n = Nodes::new(|name| (format!("t169-{name}"), Ok(Box::new(Serves(name.to_string())) as Box<dyn Endpoint + Send>)));
        let eps = crate::endpoints::Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
        let p = Value::Arr(vec![]);
        let _round = crate::phase::open();
        let first = crate::consensus::load_bearing(&n, &eps, 1, "eth_getCode", &p);
        assert!(matches!(&first, crate::consensus::Reading::SingleSource { .. }), "{first:?}");
        assert!(crate::phase::passed_over("t169-b").is_none(), "不答这一问不算节点有病");
        let later = crate::consensus::load_bearing(&n, &eps, 1, "eth_call", &p);
        assert!(later.green(), "它答得了的下一问照问照比:{later:?}");
        n.heard("b", "eth_call", &Err(Trouble::Transport(crate::rpc::Broke::NoKey { node: "b".into() })));
        assert!(crate::phase::passed_over("t169-b").is_none(), "这里没钥的 REST 行不跳过");
        n.heard("b", "eth_call", &Err(Trouble::Transport(crate::rpc::Broke::Closed { node: "b".into() })));
        assert!(crate::phase::passed_over("t169-b").is_some(), "断了的路照跳过");
    }

    struct Held3 {
        name: String,
        gate: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    }

    impl Endpoint for Held3 {
        fn call(&mut self, method: &str, _: &crate::json::Value) -> Result<W, Trouble> {
            let down = || Err(Trouble::Node("{\"code\":-32603,\"message\":\"service temporarily unavailable\"}".into()));
            let who = self.name.rsplit('-').next().unwrap_or_default().to_string();
            match (who.as_str(), method) {
                ("b", "eth_chainId") => {
                    let mut open = self.gate.0.lock().unwrap();
                    while !*open {
                        open = self.gate.1.wait(open).unwrap();
                    }
                    Ok(crate::wire::parse(b"\"0x1\"").unwrap())
                }
                (_, "eth_chainId") => Ok(crate::wire::parse(b"\"0x1\"").unwrap()),
                ("c", "eth_getBalance") => down(),
                _ => Ok(crate::wire::parse(b"\"0x01\"").unwrap()),
            }
        }
        fn name(&self) -> String {
            self.name.clone()
        }
        fn place(&self) -> String {
            self.name.clone()
        }
    }

    #[test]
    fn who_vouches_does_not_turn_on_which_node_answered_its_chain_first() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let p = Value::Arr(vec![]);
        let mut seen = Vec::new();
        for (tag, b_late) in [("wvx", true), ("wvy", false)] {
            let names: Vec<String> = ["a", "b", "c"].iter().map(|x| format!("{tag}-{x}")).collect();
            let eps = crate::endpoints::Endpoints::from_json(format!("{{\"formatVersion\":1,\"chains\":[{{\"chainId\":1,\"endpoints\":[\"{}\",\"{}\",\"{}\"]}}]}}", names[0], names[1], names[2]).as_bytes()).unwrap();
            let gate = std::sync::Arc::new((std::sync::Mutex::new(!b_late), std::sync::Condvar::new()));
            let g = gate.clone();
            let n = Nodes::new(move |name| (name.to_string(), Ok(Box::new(Held3 { name: name.to_string(), gate: g.clone() }) as Box<dyn Endpoint + Send>)));
            let _round = crate::phase::open();
            if b_late {
                let served = crate::consensus::chain_ids_for(&n, &names, Some(1));
                assert!(matches!(served[1].1, crate::consensus::Served::Pending), "{served:?}");
            }
            let first = crate::consensus::load_bearing(&n, &eps, 1, "eth_call", &p);
            *gate.0.lock().unwrap() = true;
            gate.1.notify_all();
            assert!(first.green(), "{first:?}");
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while (crate::consensus::chain_ids_for(&n, &names, Some(1))[1].1 != crate::consensus::Served::Said(1) || crate::consensus::unheard(&names[1])) && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let later = crate::consensus::load_bearing(&n, &eps, 1, "eth_getBalance", &p);
            seen.push(matches!(later, crate::consensus::Reading::Agreed { endpoints: 2, .. }));
        }
        assert_eq!(seen, vec![true, true], "b 的链号早到晚到,b 自己都答得好:下一问都是 a、b 两家作证;链号晚到一回的健康节点不整趟放在一边");
    }

    #[test]
    fn only_a_node_failing_now_is_passed_over_for_the_round() {
        let n = Nodes::new(|name| (format!("p-{name}"), Ok(Box::new(Serves(name.to_string())) as Box<dyn Endpoint + Send>)));
        let node = |code: i64, msg: &str| Trouble::Node(format!("{{\"code\":{code},\"message\":\"{msg}\"}}"));
        let shapes = [
            ("lacks", node(-32601, "the method eth_getProof does not exist"), false),
            ("range", node(-32012, "block range too large"), false),
            ("results", node(-32005, "query returned more than 10000 results"), false),
            ("params", node(-32602, "invalid params"), false),
            ("revert", node(3, "execution reverted"), false),
            ("limited", node(-32005, "rate limit exceeded"), true),
            ("broke", Trouble::Transport(crate::rpc::Broke::Closed { node: "x".into() }), true),
            ("state", node(-32603, "service temporarily unavailable"), true),
        ];
        for (name, t, passed) in shapes {
            let _round = crate::phase::open();
            n.heard(name, "eth_call", &Err(t.clone()));
            assert_eq!(crate::phase::passed_over(&format!("p-{name}")).is_some(), passed, "{name}: {t:?}");
        }
    }

    #[test]
    fn a_rest_row_opens_in_a_live_run_and_is_placed_by_its_service() {
        let lane = crate::rest::lane("https://api.etherscan.io/v2/api", 11155111);
        assert!(crate::body::open(&lane).is_ok(), "a REST row opens");
        let n = Nodes::live();
        assert_eq!(Some(n.place(&lane)), crate::rest::place(&lane), "its place is its service");
        assert_eq!(n.place("https://rpc.example"), galeed_net::place_key("https://rpc.example"), "a JSON-RPC node by its address");
    }

    #[test]
    fn a_log_question_has_one_spelling() {
        let read = |s: &str| core(&json::read_open(s.as_bytes()).unwrap());
        let text = |v: Core| json::canonical_text(&crate::form::own(v));
        let one = read(r#"[{"address":["0xab"],"fromBlock":"0x1","toBlock":"0x2","topics":[]}]"#);
        for written in [
            r#"[{"address":"0xab","fromBlock":"0x1","toBlock":"0x2"}]"#,
            r#"[{"address":"0xAB","fromBlock":"0x1","toBlock":"0x2","topics":[]}]"#,
            r#"[{"address":["0xab"],"fromBlock":"0x1","toBlock":"0x2"}]"#,
        ] {
            assert_eq!(text(one_spelling("eth_getLogs", &read(written))), text(one.clone()), "{written}");
        }
        let bare = read(r#"[{"fromBlock":"0x1","toBlock":"0x2"}]"#);
        assert_eq!(text(one_spelling("eth_getLogs", &bare)), r#"[{"address":[],"fromBlock":"0x1","toBlock":"0x2","topics":[]}]"#);
        let other = read(r#"[{"address":"0xAB"}]"#);
        assert_eq!(one_spelling("eth_call", &other), other, "另一方法照原样");
        let two = read(r#"[{"address":"0xab"},"latest"]"#);
        assert_eq!(one_spelling("eth_getLogs", &two), two, "另一形照原样");
    }

    #[test]
    fn a_node_address_that_does_not_read_never_says_what_was_typed() {
        for typed in ["https://u:S3CRET@[bad", "http://127.0.0.1:99999/S3CRET", "S3CRET-not-a-url"] {
            let t = address_trouble(typed);
            let Trouble::Transport(crate::rpc::Broke::Said(said)) = &t else { panic!("an address trouble") };
            assert!(!said.contains("S3CRET"), "{said}");
            assert!(unread_address(&t).is_some(), "the reason still reads back: {said}");
        }
    }

    #[test]
    fn a_recording_keeps_each_questions_settled_answers_in_order() {
        let ex = |method: &str, params: &str, result: &str| crate::wire::written(&json::read_open(format!(r#"{{"method":"{method}","params":{params},"result":{result}}}"#).as_bytes()).unwrap());
        let tape = Tape::default();
        tape.0.lock().unwrap().insert(
            "alpha".into(),
            vec![
                ex("eth_getTransactionReceipt", r#"["0x1"]"#, "null"),
                ex("eth_blockNumber", "[]", r#""0x1""#),
                ex("eth_blockNumber", "[]", r#""0x1""#),
                ex("eth_getTransactionReceipt", r#"["0x1"]"#, r#"{"status":"0x1"}"#),
                ex("eth_blockNumber", "[]", r#""0x2""#),
            ],
        );
        tape.0.lock().unwrap().insert("beta".into(), vec![ex("eth_getTransactionReceipt", r#"["0x1"]"#, "null")]);
        let got = crate::wire::value_of(&tape.settled().unwrap()).unwrap();
        let alpha = got.get(RECORDING_RPC).and_then(|r| r.get("alpha")).cloned().unwrap();
        let Value::Arr(alpha) = alpha else { panic!() };
        let said: Vec<(&str, String)> = alpha.iter().map(|e| (e.get("method").and_then(Value::as_str).unwrap(), json::canonical_text(e.get("result").unwrap()))).collect();
        assert_eq!(said, vec![("eth_blockNumber", "\"0x1\"".to_string()), ("eth_getTransactionReceipt", r#"{"status":"0x1"}"#.to_string()), ("eth_blockNumber", "\"0x2\"".to_string())], "the head twice, in order; the unchanged ask once; the receipt that came, not the poll");
        assert_eq!(alpha[0].get(ASKED), Some(&Value::Int(2)), "the unchanged ask is counted: asked twice so");
        assert_eq!(alpha[1].get(ASKED), None, "a question asked once carries no count");
        assert!(got.get(RECORDING_RPC).and_then(|r| r.get("beta")).is_none(), "a node that settled nothing is left out");
        assert!(Tape::default().settled().is_none());
    }

    #[test]
    fn a_replay_answers_a_question_in_the_order_its_answers_were_said() {
        let rec = crate::wire::parse(br#"{"rpc":{"alpha":[{"method":"eth_getCode","params":["0x00000000000000000000000000000000000000ab","latest"],"result":"0x01"},{"method":"eth_chainId","params":[],"result":"0x1"},{"method":"eth_getCode","params":["0x00000000000000000000000000000000000000ab","latest"],"result":"0x02"}]}}"#).unwrap();
        let tag = "order-test.replay.json";
        let code = Value::Arr(vec![Value::Str("0x00000000000000000000000000000000000000ab".into()), Value::Str("latest".into())]);
        let head = |n: &Nodes| n.call("alpha", "eth_getCode", &code).map(|v| v.as_str().map(str::to_string));
        forget_replay_order();
        let one = Nodes::replay(tag, &rec).unwrap();
        assert_eq!(head(&one).unwrap(), Some("0x01".into()), "first asking, first answer");
        let two = Nodes::replay(tag, &rec).unwrap();
        assert_eq!(head(&two).unwrap(), Some("0x02".into()), "a second opening in the same run reads on");
        assert_eq!(head(&two).unwrap(), Some("0x02".into()), "past the last answer, the last");
        assert!(two.call("alpha", "eth_chainId", &Value::Arr(vec![])).is_ok(), "a question answered once answers every asking");
        forget_replay_order();
        assert_eq!(head(&Nodes::replay(tag, &rec).unwrap()).unwrap(), Some("0x01".into()), "a new run starts from the first answer");
        let counted = crate::wire::parse(br#"{"rpc":{"alpha":[{"asked":2,"method":"eth_getCode","params":["0x00000000000000000000000000000000000000ab","latest"],"result":"0x01"},{"method":"eth_getCode","params":["0x00000000000000000000000000000000000000ab","latest"],"result":"0x02"}]}}"#).unwrap();
        forget_replay_order();
        let n = Nodes::replay("order-test-counted.replay.json", &counted).unwrap();
        let said: Vec<Option<String>> = (0..3).map(|_| head(&n).unwrap()).collect();
        assert_eq!(said, vec![Some("0x01".into()), Some("0x01".into()), Some("0x02".into())]);
    }

    fn told(method: &str, params: &str, result: &str, times: usize) -> String {
        format!(r#"{{"asked":{times},"method":"{method}","params":{params},"result":{result}}}"#)
    }

    fn tape_from(rows: &[String]) -> W {
        crate::wire::parse(format!(r#"{{"rpc":{{"alpha":[{}]}}}}"#, rows.join(",")).as_bytes()).unwrap()
    }

    fn asked(n: &Nodes, method: &str, params: &str) -> Result<String, String> {
        n.call("alpha", method, &json::read_open(params.as_bytes()).unwrap()).map(|v| json::canonical_text(&v)).map_err(|t| format!("{method} {params}: {t:?}"))
    }

    const EVENT: &str = r#""address":"0x00000000000000000000000000000000000000ab","topics":["0x00000000000000000000000000000000000000000000000000000000000000cd","0x00000000000000000000000000000000000000000000000000000000000000ef"]"#;

    fn logs_of(from: u64, to: u64) -> String {
        format!(r#"[{{{EVENT},"fromBlock":"0x{from:x}","toBlock":"0x{to:x}"}}]"#)
    }

    const PENDING: &str = r#"["0x00000000000000000000000000000000000000ab","pending"]"#;

    fn code_at(block: &str) -> String {
        format!(r#"["0x00000000000000000000000000000000000000ab",{block}]"#)
    }

    #[test]
    fn a_question_asked_once_more_leaves_the_tape_where_it_was() {
        let rec = tape_from(&[
            told("eth_blockNumber", "[]", r#""0x5""#, 2),
            told("eth_getCode", &code_at(r#""0x5""#), r#""0x60""#, 1),
            told("eth_getLogs", &logs_of(0, 5), "[]", 1),
            told("eth_getTransactionCount", PENDING, r#""0x0""#, 1),
            told("eth_sendRawTransaction", r#"["0xf0"]"#, r#""0xaa""#, 1),
            told("eth_blockNumber", "[]", r#""0x6""#, 1),
            told("eth_getTransactionReceipt", r#"["0xaa"]"#, r#"{"status":"0x1"}"#, 1),
            told("eth_getCode", &code_at(r#""0x6""#), r#""0x61""#, 1),
            told("eth_getTransactionCount", PENDING, r#""0x1""#, 1),
            told("eth_sendRawTransaction", r#"["0xf1"]"#, r#""0xbb""#, 1),
            told("eth_blockNumber", "[]", r#""0x7""#, 2),
            told("eth_getLogs", &logs_of(0, 7), r#"[{"blockNumber":"0x6"}]"#, 1),
        ]);
        let run = |tag: &str, again: Option<(usize, &str)>| -> Result<Vec<String>, String> {
            let n = Nodes::replay(tag, &rec).unwrap();
            let (mut head, mut nonce, mut step, mut out) = (String::new(), String::new(), 0, Vec::new());
            for ask in ["head", "code", "head", "logs", "nonce", "send", "head", "receipt 0xaa", "code", "nonce", "send", "head", "logs", "head"] {
                let mut put = |ask: &str| -> Result<String, String> {
                    let got = match ask {
                        "head" => asked(&n, "eth_blockNumber", "[]")?,
                        "code" => asked(&n, "eth_getCode", &code_at(&head))?,
                        "logs" => asked(&n, "eth_getLogs", &logs_of(0, u64::from_str_radix(head.trim_matches('"').trim_start_matches("0x"), 16).unwrap()))?,
                        "nonce" => asked(&n, "eth_getTransactionCount", PENDING)?,
                        "send" => asked(&n, "eth_sendRawTransaction", &format!(r#"["0xf{}"]"#, nonce.trim_matches('"').trim_start_matches("0x")))?,
                        other => asked(&n, "eth_getTransactionReceipt", &format!(r#"["{}"]"#, other.trim_start_matches("receipt ")))?,
                    };
                    match ask {
                        "head" => head = got.clone(),
                        "nonce" => nonce = got.clone(),
                        _ => {}
                    }
                    Ok(got)
                };
                if let Some((_, more)) = again.filter(|(at, _)| *at == step) {
                    put(more)?;
                }
                out.push(put(ask)?);
                step += 1;
            }
            Ok(out)
        };
        let as_recorded = run("once-more-none", None).unwrap();
        assert_eq!(as_recorded.iter().filter(|a| a.starts_with(r#""0x"#) && a.len() == 5).cloned().collect::<Vec<_>>(), [r#""0x5""#, r#""0x5""#, r#""0x0""#, r#""0x6""#, r#""0x1""#, r#""0x7""#, r#""0x7""#]);
        for (at, more) in [(1, "head"), (2, "head"), (3, "head"), (4, "head"), (5, "head"), (7, "head"), (8, "head"), (9, "head"), (10, "head"), (12, "head"), (13, "head"), (2, "code"), (9, "code")] {
            let got = run(&format!("once-more-{at}-{more}"), Some((at, more)));
            assert_eq!(got.as_ref(), Ok(&as_recorded), "{more} asked once more before step {at}; victim: a product that checks a contract or a block once more before it sends, read as one that answers otherwise");
        }
    }

    #[test]
    fn a_tape_asked_as_it_was_recorded_answers_as_it_was_recorded() {
        let mut dice = 0x9e37_79b9_u64;
        let mut roll = |n: u64| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) % n
        };
        for round in 0..200 {
            let tape = Tape::default();
            let mut held: Vec<(String, String, String)> = Vec::new();
            let mut now = [0u64; 6];
            for _ in 0..60 {
                let q = roll(6) as usize;
                if roll(3) == 0 {
                    now[q] = roll(4);
                }
                let (method, params) = match q {
                    0 => ("eth_blockNumber", "[]".to_string()),
                    1 => ("eth_getTransactionCount", PENDING.to_string()),
                    2 => ("eth_getTransactionReceipt", r#"["0xaa"]"#.to_string()),
                    n => ("eth_getCode", code_at(&format!(r#""0x{n}""#))),
                };
                let result = if q == 2 && now[q] == 0 { "null".to_string() } else { format!(r#""0x{:x}""#, now[q]) };
                held.push((method.to_string(), params, result));
            }
            tape.0.lock().unwrap().insert("alpha".into(), held.iter().map(|(m, p, r)| crate::wire::parse(told(m, p, r, 1).replace(r#""asked":1,"#, "").as_bytes()).unwrap()).collect());
            for (form, rec) in [("as written down", tape.settled().unwrap()), ("every exchange", tape.recording().unwrap())] {
                let n = Nodes::replay(&format!("as-recorded-{round}-{form}"), &rec).unwrap();
                for (i, (m, p, r)) in held.iter().enumerate() {
                    if r != "null" || form == "every exchange" {
                        assert_eq!(asked(&n, m, p).as_ref(), Ok(r), "tape {round}, {form}, exchange {i}: {held:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_fraction_in_one_answer_keeps_the_whole_recording() {
        let tape = Tape::default();
        let fees = crate::wire::parse(br#"{"method":"eth_feeHistory","params":["0x1","latest",[50]],"result":{"baseFeePerGas":["0x1","0x1"],"gasUsedRatio":[0.25],"reward":[["0x1"]]}}"#).unwrap();
        let sent = crate::wire::parse(br#"{"method":"eth_sendRawTransaction","params":["0x02"],"result":"0xab"}"#).unwrap();
        tape.0.lock().unwrap().insert("alpha".into(), vec![fees.clone(), sent.clone()]);
        let got = tape.settled().expect("a recording");
        let alpha = got.member(RECORDING_RPC).and_then(|r| r.member("alpha")).and_then(W::as_arr).unwrap().to_vec();
        assert_eq!(alpha, vec![fees, sent]);
        assert!(crate::wire::write(&got).contains("0.25"), "the fraction as it was said");
        let back = Nodes::replay("t", &crate::wire::parse(crate::wire::write(&got).as_bytes()).unwrap());
        assert!(back.is_ok(), "the written recording reads back as a replay");
    }

    #[test]
    fn a_file_reads_as_a_tape_only_in_the_shape_a_recording_is_written() {
        let tape = Tape::default();
        let ex = crate::wire::parse(br#"{"method":"eth_blockNumber","params":[],"result":"0x7"}"#).unwrap();
        tape.0.lock().unwrap().insert("alpha".into(), vec![ex.clone(), ex]);
        let written = crate::wire::write(&tape.settled().expect("a recording"));
        assert!(tape_of(written.as_bytes()).is_ok(), "what a recording writes reads back");
        assert!(tape_of(br#"{"rpc":{}}"#).is_ok(), "a tape of no node");
        assert!(tape_of(br#"{"rpc":{"rpc-1":[],"rpc-2":[]}}"#).is_ok(), "a node that answered nothing");
        assert_eq!(tape_of(b"not json\n").err(), Some(TapeUnread::NotJson));
        for (form, bytes) in [
            ("a number", &b"42\n"[..]),
            ("an array", b"[]\n"),
            ("an empty object", b"{}\n"),
            ("an object of another key", b"{\"x\":1}\n"),
            ("a tape member that is not an object", br#"{"rpc":[]}"#),
            ("a node whose exchanges are not a list", br#"{"rpc":{"alpha":5}}"#),
            ("an exchange that is not an object", br#"{"rpc":{"alpha":[3]}}"#),
            ("an exchange with no method", br#"{"rpc":{"alpha":[{"params":[],"result":"0x1"}]}}"#),
        ] {
            assert_eq!(tape_of(bytes).err(), Some(TapeUnread::NotTape), "{form}");
        }
    }

    #[test]
    fn a_call_tape_is_armed_only_by_a_file_that_reads_as_a_tape() {
        for bytes in [&b"42"[..], b"[]", b"{}", b"{\"x\":1}", b"not json"] {
            assert!(replay_call("t", bytes).is_err());
            assert!(!call_taped(), "nothing armed, so no line is answered from it");
        }
    }

    #[test]
    fn factory_is_empty_and_unknown_version_refuses_the_whole_file() {
        assert!(Endpoints::empty().is_empty());
        assert!(Endpoints::empty().of(1).is_empty());
        let two = br#"{"formatVersion":2,"chains":[{"chainId":1,"endpoints":["alpha"]}]}"#;
        assert_eq!(Endpoints::from_json(two), Err(ConfigError::FormatVersion(Some(2))));
        let none = br#"{"chains":[]}"#;
        assert_eq!(Endpoints::from_json(none), Err(ConfigError::FormatVersion(None)));
    }

    #[test]
    fn table_is_per_chain_deduped_and_refuses_a_chain_written_twice() {
        let ok = br#"{"formatVersion":1,"chains":[{"chainId":11155111,"endpoints":["alpha","beta","alpha"]},{"chainId":1,"endpoints":[]}]}"#;
        let e = Endpoints::from_json(ok).unwrap();
        assert_eq!(e.of(11155111), ["alpha", "beta"]);
        assert!(e.of(1).is_empty());
        assert!(e.of(999).is_empty(), "表上没有的链没有端点,不兜底");
        assert_eq!(e.chain_ids(), vec![1, 11155111]);
        let dup = br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a"]},{"chainId":1,"endpoints":["b"]}]}"#;
        assert_eq!(Endpoints::from_json(dup), Err(ConfigError::DuplicateChain(1)));
    }

    #[test]
    fn a_chain_row_may_carry_its_start_block_and_absent_is_zero() {
        let e = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":11155111,"endpoints":["a"],"startBlock":11800000},{"chainId":1,"endpoints":["b"]}]}"#).unwrap();
        assert_eq!((e.start(11155111), e.start(1), e.start(7)), (11_800_000, 0, 0));
        let bad = br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a"],"startBlock":"0x10"}]}"#;
        assert_eq!(Endpoints::from_json(bad), Err(ConfigError::Shape(KEY_START_BLOCK)));
    }
}
