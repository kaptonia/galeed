use crate::rpc::{self, Endpoint, Limits, Trouble};
use crate::wire::W;
use crate::json::Value as Core;
use galeed::json::Value;

pub const PROXY_SYSTEM: &str = "system";
pub const PROXY_NONE: &str = "none";

pub fn choice_of(written: &str) -> Result<galeed_net::Choice, galeed_net::NotAProxy> {
    match written.trim() {
        PROXY_SYSTEM => Ok(galeed_net::Choice::System),
        PROXY_NONE => Ok(galeed_net::Choice::Off),
        p => galeed_net::proxy_of(p).map(galeed_net::Choice::Manual),
    }
}

pub use galeed_net::{proxy_of, read_choice, set_choice, Choice, Kind, NotAProxy, Target};

pub const LOOPBACK: &str = "127.0.0.1";

pub const SCHEME_MARK: &str = "://";

pub const URL_SCHEME: &str = "url-scheme";
pub const URL_HOST: &str = "url-host";
pub const URL_PORT: &str = "url-port";
pub const URL_FORM: &str = "url-form";
pub const URL_REFUSALS: [&str; 4] = [URL_SCHEME, URL_HOST, URL_PORT, URL_FORM];

fn refusal_name(why: galeed_net::NotAnAddress) -> &'static str {
    match why {
        galeed_net::NotAnAddress::Scheme => URL_SCHEME,
        galeed_net::NotAnAddress::Host => URL_HOST,
        galeed_net::NotAnAddress::Port => URL_PORT,
        galeed_net::NotAnAddress::Shape => URL_FORM,
    }
}

pub fn url_of(endpoint: &str) -> Result<galeed_net::Target, &'static str> {
    galeed_net::read_address(endpoint).map_err(refusal_name)
}


pub fn endpoint_at(port: u16) -> String {
    format!("http://{LOOPBACK}:{port}/")
}

pub fn loopback(port: u16) -> galeed_net::Target {
    galeed_net::Target { scheme: galeed_net::Scheme::Http, host: LOOPBACK.to_string(), port, path: "/".to_string() }
}

fn next_id() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Name,
    Connect,
    Handshake,
    Certificate,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Name, Layer::Connect, Layer::Handshake, Layer::Certificate];

    pub fn code(self) -> &'static str {
        match self {
            Layer::Name => "net.name",
            Layer::Connect => "net.connect",
            Layer::Handshake => "net.handshake",
            Layer::Certificate => "net.certificate",
        }
    }

    pub fn of(t: &Trouble) -> Option<Layer> {
        let Trouble::Transport(rpc::Broke::Said(said)) = t else { return None };
        Layer::ALL.into_iter().find(|l| said.strip_prefix(l.code()).is_some_and(|r| r.starts_with(LAYER_MARK)))
    }
}

const LAYER_MARK: &str = " · ";

fn layered(layer: Layer, url: &str, words: &str) -> Trouble {
    Trouble::Transport(rpc::Broke::Said(format!("{}{LAYER_MARK}{}: {words}", layer.code(), galeed_net::sayable(url))))
}

static PROXY_ASKED: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

pub fn proxy_asked_last() -> Option<bool> {
    *PROXY_ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn heard_from_proxy(t: &Trouble) {
    if let Trouble::Transport(rpc::Broke::ProxyCredentials { given, .. }) = t {
        *PROXY_ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(*given);
    }
}

pub fn said(url: &str, f: &galeed_net::Fail) -> Trouble {
    let t = said_by_layer(url, f);
    heard_from_proxy(&t);
    t
}

fn said_by_layer(url: &str, f: &galeed_net::Fail) -> Trouble {
    match f {
        galeed_net::Fail::Name(x) => layered(Layer::Name, url, x),
        galeed_net::Fail::Connect(x) => layered(Layer::Connect, url, x),
        galeed_net::Fail::Handshake(x) => layered(Layer::Handshake, url, x),
        galeed_net::Fail::Certificate(x) => certificate_of(url, x),
        other => rpc::transport_said(url, other),
    }
}

fn certificate_of(url: &str, name: &str) -> Trouble {
    layered(Layer::Certificate, url, name)
}


pub struct Node {
    url: String,
    target: galeed_net::Target,
    next_id: u64,
    limits: Limits,
}

impl Node {
    fn ask(&mut self, method: &str, params: &Core, limits: Limits) -> Result<W, Trouble> {
        let id = self.next_id;
        self.next_id += 1;
        let url = self.url.clone();
        rpc::ask_node(&self.url, None, &self.target, &limits, id, method, params, &|f| said(&url, &f))
    }
}

impl Endpoint for Node {
    fn call(&mut self, method: &str, params: &Core) -> Result<W, Trouble> {
        self.ask(method, params, self.limits)
    }
    fn call_batch(&mut self, asks: &[rpc::Ask<'_>]) -> Option<Result<rpc::Batched, Trouble>> {
        let first = self.next_id;
        self.next_id += asks.len() as u64;
        let url = self.url.clone();
        let limits = if asks.iter().any(|(m, _)| *m == crate::consensus::CHAIN_ID_METHOD) { rpc::within(self.limits, crate::send::ONE_ASK) } else { self.limits };
        Some(rpc::ask_batch(&self.url, &self.target, &limits, first, asks, &|f| said(&url, &f)))
    }
    fn call_within(&mut self, method: &str, params: &Core, within: std::time::Duration) -> Result<W, Trouble> {
        self.ask(method, params, rpc::within(self.limits, within))
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        Some(Box::new(Node { url: self.url.clone(), target: self.target.clone(), next_id: 1, limits: self.limits }))
    }
    fn name(&self) -> String {
        galeed_net::sayable(&self.url)
    }
    fn place(&self) -> String {
        galeed_net::place_key(&self.url)
    }
}

pub fn open(url: &str) -> Result<Box<dyn Endpoint + Send>, Trouble> {
    if crate::rest::of_lane(url).is_some() {
        let base = crate::rest::of_lane(url).map(|(b, _)| b.to_string()).unwrap_or_default();
        return crate::rest::open(url, move |f| said(&base, &f)).map(|r| crate::endpoints::remembering(url, Box::new(r))).ok_or_else(|| crate::endpoints::address_trouble(url));
    }
    let target = url_of(url).map_err(|_| crate::endpoints::address_trouble(url))?;
    Ok(crate::endpoints::remembering(url, Box::new(Node { url: url.trim().to_string(), target, next_id: 1, limits: galeed_net::limits() })))
}

pub fn ask(target: &galeed_net::Target, method: &str, params: &Value) -> Result<Value, Trouble> {
    let url = target.url();
    let w = rpc::ask_node(&url, None, target, &galeed_net::limits(), next_id(), method, &crate::form::core(params), &|f| said(&url, &f))?;
    crate::wire::value_of(&w).ok_or_else(|| crate::endpoints::outside(&galeed_net::sayable(&url)))
}

pub fn fetch(target: &galeed_net::Target, deadline: std::time::Duration) -> Result<Vec<u8>, Trouble> {
    let url = target.url();
    let limits = rpc::within(galeed_net::limits(), deadline);
    let got = galeed_net::get(target, &limits).map_err(|f| said(&url, &f))?;
    if !(200..300).contains(&got.status) {
        return Err(rpc::status(&url, got.status));
    }
    Ok(got.body)
}

pub fn check_chain(host: &str, chain: &[Vec<u8>], now: u64) -> Result<(), Trouble> {
    galeed_net::check_chain(host, chain, now).map_err(|f| said(host, &f))
}

pub fn check_chain_with_roots(roots_der: &[Vec<u8>], host: &str, chain: &[Vec<u8>], now: u64) -> Result<(), Trouble> {
    galeed_net::check_chain_with_roots(roots_der, host, chain, now).map_err(|f| said(host, &f))
}

#[cfg(test)]
mod tests {
    use crate::json::Value as Core;
    use super::*;
    use std::io::{Read, Write};

    fn node(status: u16, body: &'static str) -> String {
        let l = std::net::TcpListener::bind((LOOPBACK, 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                    if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&got[..at]).to_ascii_lowercase();
                        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if got.len() >= at + 4 + len {
                            break;
                        }
                    }
                }
                let text = String::from_utf8_lossy(&got).to_string();
                let id = text.split("\"id\":").nth(1).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()).unwrap_or("0").to_string();
                let body = body.replace("{id}", &id);
                let reason = if status == 200 { "OK" } else { "X" };
                let _ = write!(s, "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        endpoint_at(port)
    }

    #[test]
    fn a_node_sends_a_batch_in_one_post() {
        let ok = node(200, r#"[{"jsonrpc":"2.0","id":1,"result":"0xa"},{"jsonrpc":"2.0","id":2,"result":"0xb"}]"#);
        let mut ep = open(&ok).unwrap();
        let qs = vec![Core::Arr(vec![]), Core::Arr(vec![])];
        let qs: Vec<crate::rpc::Ask<'_>> = qs.into_iter().map(|p| ("eth_chainId", p)).collect();
        let got = ep.call_batch(&qs).expect("a live node batches").expect("answered");
        let said: Vec<String> = got.iter().map(|g| crate::wire::write(g.as_ref().unwrap().as_ref().unwrap())).collect();
        assert_eq!(said, vec!["\"0xa\"".to_string(), "\"0xb\"".to_string()]);
        let refuses = node(200, r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"batch not supported"}}"#);
        let t = open(&refuses).unwrap().call_batch(&qs).expect("asked").unwrap_err();
        assert!(matches!(&t, Trouble::Node(w) if w.contains("batch not supported")), "{t:?}");
    }

    #[test]
    fn an_endpoint_reads_in_three_forms_and_the_older_one_is_refused() {
        assert_eq!(url_of("http://Node.Example:8545/rpc").map(|t| (t.host, t.port, t.path)), Ok(("node.example".into(), 8545, "/rpc".into())));
        assert_eq!(url_of(" https://a.example ").map(|t| t.port), Ok(443), "white space around it is passed over");
        assert_eq!(url_of("http://[::1]:8545").map(|t| t.host), Ok("[::1]".into()));
        assert_eq!(url_of("127.0.0.1:8545"), Err(URL_SCHEME), "the older form without a scheme");
        assert_eq!(url_of("http://127.0.0.1:0/").map(|t| t.port), Ok(0), "port 0 reads");
        assert_eq!(url_of("http://127.0.0.1:65536/"), Err(URL_PORT));
        assert_eq!(url_of("http://u@h:1/"), Err(URL_FORM));
        assert_eq!(url_of("http://h:1/a b"), Err(URL_FORM));
        assert_eq!(url_of("http://[fe80::1%25en0]:1/"), Err(URL_HOST), "an IPv6 zone id is no host");
        assert_eq!(url_of("ftp://h/"), Err(URL_SCHEME));
        assert!(url_of("https://a.example?apikey=K").is_ok_and(|t| t.host == "a.example" && t.path == "/?apikey=K"), "victim: a key pasted right after the host was read as the host name");
        assert!(url_of("https://a.example#k").is_ok_and(|t| t.host == "a.example"));
        assert!(url_of("https://a.example/?apikey=K").is_ok_and(|t| t.host == "a.example" && t.path == "/?apikey=K"));
        assert_eq!(galeed_net::sayable("https://a.example:8443?apikey=K"), "https://a.example:8443", "victim: the key leaked into refusals");
        assert_eq!(open("127.0.0.1:1").err().and_then(|t| crate::endpoints::unread_address(&t)), Some(URL_SCHEME), "nothing is dialled");
    }

    #[test]
    fn the_last_port_reads() {
        assert_eq!(url_of("http://127.0.0.1:65535/").map(|t| t.port), Ok(65535));
    }

    #[test]
    fn a_hash_mark_in_an_address_stays_where_it_is_written() {
        assert_eq!(url_of("http://h:1/a#b").map(|t| t.path), Ok("/a#b".into()), "a # in the path stays in the path");
        assert!(url_of("http://h#b").is_ok_and(|t| t.host == "h"), "a # right after the host ends the host, not read as part of it");
    }

    #[test]
    fn a_node_answer_is_read_once() {
        let ask = |url: &str, method: &str| open(url).unwrap().call(method, &Core::Arr(vec![]));
        let ok = node(200, r#"{"id":{id},"jsonrpc":"2.0","result":"0x1"}"#);
        assert_eq!(ask(&ok, "eth_chainId").ok().and_then(|w| crate::wire::value_of(&w)), Some(Value::Str("0x1".into())));
        let refused = node(500, r#"{"error":{"code":-32000,"data":"0x","message":"execution reverted"},"id":{id},"jsonrpc":"2.0"}"#);
        assert!(matches!(ask(&refused, "eth_call"), Err(Trouble::Node(_))), "a coded error under a 5xx is the node's word");
        let other_id = node(200, r#"{"id":999999999,"jsonrpc":"2.0","result":"0x1"}"#);
        assert!(matches!(ask(&other_id, "eth_chainId"), Err(Trouble::Transport(rpc::Broke::Shapeless { .. }))), "another question's answer is not this one's");
        let page = node(429, "busy");
        assert!(matches!(ask(&page, "eth_chainId"), Err(t) if rpc::status_of(&t) == Some(429)));
        let not_json = node(200, "<html>");
        assert!(matches!(ask(&not_json, "eth_chainId"), Err(Trouble::Transport(rpc::Broke::NotJson))));
        let fraction = node(200, r#"{"id":{id},"jsonrpc":"2.0","result":{"gasUsedRatio":[0.5],"reward":[["0x1"]]}}"#);
        let w = ask(&fraction, "eth_feeHistory").unwrap();
        assert_eq!(crate::wire::value_of(&w), None, "a fraction is outside the core's values");
        assert!(crate::judge::read_as_decided("eth_feeHistory", &Core::Arr(vec![]), &w).is_some(), "the facts a decision reads still read");
    }

    #[test]
    fn what_the_one_opening_opens_remembers() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let counted = |body: &'static str| {
            let l = std::net::TcpListener::bind((LOOPBACK, 0)).unwrap();
            let port = l.local_addr().unwrap().port();
            let asked = Arc::new(AtomicUsize::new(0));
            let n = asked.clone();
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    let mut s = s;
                    let mut got = Vec::new();
                    let mut buf = [0u8; 4096];
                    while let Ok(k) = s.read(&mut buf) {
                        if k == 0 {
                            break;
                        }
                        got.extend_from_slice(&buf[..k]);
                        if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&got[..at]).to_ascii_lowercase();
                            let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                            if got.len() >= at + 4 + len {
                                break;
                            }
                        }
                    }
                    n.fetch_add(1, Ordering::SeqCst);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let id = text.split("\"id\":").nth(1).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()).unwrap_or("0").to_string();
                    let body = body.replace("{id}", &id);
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                }
            });
            (endpoint_at(port), asked)
        };
        let p = Core::Arr(vec![]);
        let (chain, asked) = counted(r#"{"id":{id},"jsonrpc":"2.0","result":"0x1"}"#);
        {
            let _action = crate::action::open(None);
            assert!(open(&chain).unwrap().call("eth_chainId", &p).is_ok());
            assert!(open(&chain).unwrap().call("eth_chainId", &p).is_ok(), "再开一次同一址");
            assert_eq!(asked.load(Ordering::SeqCst), 1, "一个动作里同一家同一问只问一回");
        }
        assert!(open(&chain).unwrap().call("eth_chainId", &p).is_ok());
        assert_eq!(asked.load(Ordering::SeqCst), 2, "新的动作(或动作外)照问");
        let (lacks, asked) = counted(r#"{"error":{"code":-32601,"message":"the method eth_getProof does not exist"},"id":{id},"jsonrpc":"2.0"}"#);
        assert!(open(&lacks).unwrap().call("eth_getProof", &p).is_err());
        assert!(open(&lacks).unwrap().call("eth_getProof", &p).is_err(), "缺的方法照答缺");
        assert_eq!(asked.load(Ordering::SeqCst), 1, "说过缺的方法不再问这一家");
    }

    #[test]
    fn a_refused_connection_is_unreachable_and_a_fetch_names_its_status() {
        let port = std::net::TcpListener::bind((LOOPBACK, 0)).unwrap().local_addr().unwrap().port();
        let t = open(&endpoint_at(port)).unwrap().call("eth_chainId", &Core::Arr(vec![])).unwrap_err();
        assert!(Layer::of(&t) == Some(Layer::Connect), "{t:?}");
        let missing = node(404, "no");
        let t = fetch(&url_of(&missing).unwrap(), std::time::Duration::from_secs(5)).unwrap_err();
        assert!(rpc::status_of(&t) == Some(404), "{t:?}");
        let there = node(200, "bytes");
        assert_eq!(fetch(&url_of(&there).unwrap(), std::time::Duration::from_secs(5)), Ok(b"bytes".to_vec()));
    }

    #[test]
    fn a_written_way_out_reads_or_is_refused() {
        assert_eq!(choice_of("system"), Ok(Choice::System));
        assert_eq!(choice_of(" none "), Ok(Choice::Off));
        assert!(matches!(choice_of("socks5://127.0.0.1:1080"), Ok(Choice::Manual(_))));
        assert!(matches!(choice_of("http://u:pw@p:1"), Ok(Choice::Manual(_))), "a proxy's credentials read");
        assert_eq!(choice_of("socks4://u:pw@p:1"), Err(NotAProxy::Credentials), "SOCKS4 carries no password");
        assert_eq!(choice_of("pac://x"), Err(NotAProxy::Shape));
    }

    fn only_in_tests(p: &std::path::Path) -> bool {
        let Some(name) = p.file_stem().and_then(|n| n.to_str()).filter(|n| *n == "tests" || n.ends_with("_tests")) else { return false };
        let Some(dir) = p.parent() else { return false };
        let declared = |f: std::path::PathBuf| std::fs::read_to_string(f).is_ok_and(|t| t.contains(&format!("#[cfg(test)]\nmod {name};")));
        declared(dir.with_extension("rs")) || declared(dir.join("mod.rs")) || declared(dir.join("lib.rs"))
    }

    #[test]
    fn no_product_crate_opens_a_connection_of_its_own() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let forms = ["TcpStream", "TcpListener", "UdpSocket", "rustls::", "ToSocketAddrs"];
        let mut found = Vec::new();
        for c in ["app/src", "galeed-cli/src", "galeed-anchor/src", "galeed-venue/src", "galeed-scan/src", "galeed-store/src", "galeed-chain/src"] {
            let mut stack = vec![crates.join(c)];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).unwrap().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        if p.file_name().is_some_and(|n| n != "bin") {
                            stack.push(p);
                        }
                    } else if p.extension().is_some_and(|x| x == "rs") {
                        if only_in_tests(&p) {
                            continue;
                        }
                        let text = std::fs::read_to_string(&p).unwrap();
                        let code = text.split("#[cfg(test)]").next().unwrap_or("");
                        found.extend(forms.iter().filter(|f| code.contains(*f)).map(|f| format!("{} {f}", p.display())));
                    }
                }
            }
        }
        assert!(found.is_empty(), "传输只在 galeed-net:{found:?}");
    }
}
