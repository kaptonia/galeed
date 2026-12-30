use std::sync::OnceLock;
use std::time::Duration;

use crate::action::OpenNode;
use crate::json::Value;
use crate::rpc::{self, Endpoint as Way};
use crate::trouble::{Trouble, Why};
use crate::wire::W;

pub use zikaron_anchor::node::*;

type Opened = Box<dyn Way + Send>;

static GIVEN: OnceLock<OpenNode> = OnceLock::new();

pub fn open_nodes_with(open: OpenNode) -> bool {
    crate::here();
    GIVEN.set(open).is_ok()
}

pub(crate) fn opened(url: &str) -> Option<Opened> {
    let ep = given(url)?;
    Some(match COMPARED.get() {
        Some(of) => Box::new(Compared { of, ep }),
        None => ep,
    })
}

type Of = (&'static str, &'static [&'static str]);

thread_local! {
    static COMPARED: std::cell::Cell<Option<Of>> = const { std::cell::Cell::new(None) };
}

struct Compared {
    of: Of,
    ep: Opened,
}

impl Compared {
    fn cut(&self, method: &str, w: W) -> W {
        if method == self.of.0 { crate::judge_own::project(&w, self.of.1) } else { w }
    }
}

impl crate::nodes::Fronts for Compared {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Way) -> R) -> R {
        f(self.ep.as_mut())
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Way) -> R) -> R {
        f(self.ep.as_ref())
    }
    fn call(&mut self, method: &str, params: &Value) -> Result<W, rpc::Trouble> {
        self.ep.call(method, params).map(|w| self.cut(method, w))
    }
    fn call_within(&mut self, method: &str, params: &Value, within: Duration) -> Result<W, rpc::Trouble> {
        self.ep.call_within(method, params, within).map(|w| self.cut(method, w))
    }
    fn call_batch(&mut self, asks: &[rpc::Ask<'_>]) -> Option<Result<rpc::Batched, rpc::Trouble>> {
        let got = self.ep.call_batch(asks)?;
        Some(got.map(|all| all.into_iter().zip(asks).map(|(a, (m, _))| a.map(|a| a.map(|w| self.cut(m, w)))).collect()))
    }
    fn another(&self) -> Option<Opened> {
        Some(Box::new(Compared { of: self.of, ep: self.ep.another()? }))
    }
}

thread_local! {
    static CURRENT: std::cell::RefCell<Option<crate::nodes::Nodes>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn through<T>(nodes: &crate::nodes::Nodes, work: impl FnOnce() -> T) -> T {
    struct Back(Option<crate::nodes::Nodes>);
    impl Drop for Back {
        fn drop(&mut self) {
            let was = self.0.take();
            CURRENT.with(|c| *c.borrow_mut() = was);
        }
    }
    let _back = Back(CURRENT.with(|c| c.borrow_mut().replace(nodes.clone())));
    work()
}

fn by_its_facts<T>(method: &str, ask: impl FnOnce() -> T) -> T {
    struct Back(Option<Of>);
    impl Drop for Back {
        fn drop(&mut self) {
            COMPARED.set(self.0);
        }
    }
    let _back = Back(COMPARED.replace(crate::judge_own::compared_beside(method)));
    ask()
}

fn given(url: &str) -> Option<Opened> {
    if let Some(nodes) = CURRENT.with(|c| c.borrow().clone()) {
        return nodes.lane(url);
    }
    if let Some(open) = GIVEN.get() {
        return open(url);
    }
    match crate::nodes::on_call_tape(&crate::endpoints::place_of(url), || by_address(url).ok_or_else(|| crate::nodes::address_trouble(url))) {
        Some(taped) => taped.ok(),
        None => by_address(url),
    }
}

fn by_address(url: &str) -> Option<Opened> {
    let ep: Opened = if let Some((base, _)) = crate::rest::of_lane(url) {
        let at = Https::new(base).map(|_| base.to_string())?;
        Box::new(crate::rest::Rest::open(url, move |f| layered(&at, &f))?)
    } else {
        match galeed_net::parse(url)?.scheme {
            galeed_net::Scheme::Http => Box::new(rpc::Http::new(url)?),
            galeed_net::Scheme::Https => Box::new(Https::new(url)?),
        }
    };
    Some(Box::new(Listening(ep)))
}

struct Listening(Opened);

impl crate::nodes::Fronts for Listening {
    fn front<R>(&mut self, f: impl FnOnce(&mut dyn Way) -> R) -> R {
        f(self.0.as_mut())
    }
    fn front_ref<R>(&self, f: impl FnOnce(&dyn Way) -> R) -> R {
        f(self.0.as_ref())
    }
    fn call(&mut self, method: &str, params: &Value) -> Result<W, rpc::Trouble> {
        self.0.call(method, params).inspect_err(crate::body::heard_from_proxy)
    }
    fn call_within(&mut self, method: &str, params: &Value, within: Duration) -> Result<W, rpc::Trouble> {
        self.0.call_within(method, params, within).inspect_err(crate::body::heard_from_proxy)
    }
    fn call_batch(&mut self, asks: &[rpc::Ask<'_>]) -> Option<Result<rpc::Batched, rpc::Trouble>> {
        self.0.call_batch(asks).map(|got| got.inspect_err(crate::body::heard_from_proxy))
    }
    fn another(&self) -> Option<Opened> {
        Some(Box::new(Listening(self.0.another()?)))
    }
}

crate::nodes::fronted!(Listening, Compared);

type LayerWords = fn(Layer, &str, &str) -> String;

static LAYER_WORDS: OnceLock<LayerWords> = OnceLock::new();

pub fn say_layers(words: LayerWords) {
    let _ = LAYER_WORDS.set(words);
    zikaron_anchor::node::say_layers(words);
}

fn layered(at: &str, f: &galeed_net::Fail) -> rpc::Trouble {
    let (layer, detail) = match f {
        galeed_net::Fail::Name(x) => (Layer::Name, x),
        galeed_net::Fail::Connect(x) => (Layer::Connect, x),
        galeed_net::Fail::Handshake(x) => (Layer::Handshake, x),
        galeed_net::Fail::Certificate(x) => (Layer::Certificate, x),
        _ => return rpc::transport_said(at, f),
    };
    let node = galeed_net::sayable(at);
    let words = LAYER_WORDS.get().map_or_else(|| format!("{node}: {detail}"), |w| w(layer, &node, detail));
    rpc::Trouble::Transport(rpc::Broke::Said(format!("{} · {words}", layer.code())))
}

pub fn endpoint_at(url: &str) -> Option<Opened> {
    crate::here();
    zikaron_anchor::node::endpoint_at(url)
}

pub fn https(url: &str) -> Option<Https> {
    crate::here();
    Https::new(url)
}

pub fn index_at(url: &str) -> Option<Opened> {
    crate::here();
    zikaron_anchor::node::index_at(url)
}

pub fn read_index_table(t: IndexTable) {
    crate::here();
    crate::action::read_logs_at(crate::action::LogIndexes { nodes: t.nodes, seeded: t.seeded, open: std::sync::Arc::new(index_at) });
}

pub fn read_index_table_by_default(t: IndexTable) {
    crate::here();
    zikaron_anchor::node::read_index_table_by_default(t);
}

pub fn read_logs_at(indexes: Vec<(u64, String)>) {
    read_index_table(IndexTable { nodes: indexes, seeded: Vec::new() });
}

pub fn places(eps: &[Endpoint]) -> usize {
    crate::endpoints::distinct_places(eps.iter().map(|e| e.url.for_transport()))
}

pub fn ask(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, Trouble> {
    crate::here();
    by_its_facts(method, || zikaron_anchor::node::ask(eps, method, params))
}

pub fn ask_call(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, (Trouble, bool)> {
    crate::here();
    by_its_facts(method, || zikaron_anchor::node::ask_call(eps, method, params))
}

pub fn ask_named(eps: &[Endpoint], method: &str, params: &Value, facts: &[&str]) -> Result<Reading, Trouble> {
    crate::here();
    zikaron_anchor::node::ask_named(eps, method, params, facts)
}

pub fn ask_named_within(eps: &[Endpoint], method: &str, params: &Value, facts: &[&str], within: Option<Duration>) -> Result<Reading, Trouble> {
    crate::here();
    zikaron_anchor::node::ask_named_within(eps, method, params, facts, within)
}

pub fn serving(eps: &[Endpoint], chain: u64) -> Result<(Vec<Endpoint>, Vec<Why>), Trouble> {
    crate::here();
    zikaron_anchor::node::serving(eps, chain)
}


#[allow(clippy::type_complexity)]
pub fn open_each(eps: &[Endpoint], chain: u64) -> Result<(Vec<(String, Opened)>, Vec<Why>), Trouble> {
    crate::here();
    zikaron_anchor::node::open_each(eps, chain)
}

pub fn ask_ahead(eps: &[Endpoint], chain: u64, asks: &(dyn Fn(&mut dyn Way, u64, u64) -> Vec<rpc::Ask<'static>> + Sync)) {
    crate::here();
    zikaron_anchor::node::ask_ahead(eps, chain, asks)
}

pub fn head_block(eps: &[Endpoint], chain: u64) -> Result<(u64, usize), Trouble> {
    crate::here();
    let got = zikaron_anchor::node::head_block(eps, chain);
    if let Ok((head, _)) = &got {
        crate::phase::note_head(chain, eps.iter().filter(|e| e.chain == chain).map(|e| crate::endpoints::place_of(e.url.for_transport())).collect(), *head);
    }
    got
}

pub fn head_time(eps: &[Endpoint], chain: u64) -> Result<(u64, u64, usize), Trouble> {
    crate::here();
    zikaron_anchor::node::head_time(eps, chain)
}

pub fn head_time_now(eps: &[Endpoint], chain: u64) -> Result<u64, Trouble> {
    crate::here();
    zikaron_anchor::node::head_time_now(eps, chain)
}

pub fn block_time(eps: &[Endpoint], chain: u64, number: u64) -> Result<u64, Trouble> {
    crate::here();
    zikaron_anchor::node::block_time(eps, chain, number)
}

pub fn balance(eps: &[Endpoint], chain: u64, who: &[u8; 20]) -> Result<(u128, Reading), Trouble> {
    crate::here();
    zikaron_anchor::node::balance(eps, chain, who)
}

pub fn caught_up(eps: &[Endpoint], chain: u64, who: &[u8; 20], have: u128, need: u128) -> u128 {
    crate::here();
    zikaron_anchor::node::caught_up(eps, chain, who, have, need)
}

pub fn fees(eps: &[Endpoint], chain: u64) -> (crate::send::Fees, Vec<Why>) {
    crate::here();
    let (fees, left) = zikaron_anchor::node::fees(eps, chain);
    (crate::send::ceiled(fees), left)
}

pub fn fee_reading(eps: &[Endpoint], chain: u64) -> FeeReading {
    crate::here();
    let read = zikaron_anchor::node::fee_reading(eps, chain);
    FeeReading { fees: crate::send::ceiled(read.fees), ..read }
}

pub fn tx_known(urls: &[NodeAddr], chain: u64, hash: &[u8; 32]) -> bool {
    crate::here();
    zikaron_anchor::node::tx_known(urls, chain, hash)
}

pub fn tx_as_held(urls: &[NodeAddr], chain: u64, tx: &str) -> AsHeld {
    crate::here();
    zikaron_anchor::node::tx_as_held(urls, chain, tx)
}
