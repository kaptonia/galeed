use super::{probe_shell, vault_open};
use app::action::{apply, record_of, Action, Applied, Cells};
use app::chainpages as cp;
use galeed::json::Value;
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::scan::{logs_agreed, LogFilter};
use galeed_chain::wire::W;
use galeed_seal::ground::{Chain, Ground, Standing};
use std::sync::{Arc, Mutex};

const OP_SEPOLIA: u64 = 11_155_420;
const INDEX: &str = "https://logs.galeed.xyz/op-sepolia";
const BOOK: &str = "0x3db7c505dd25361f1a66f6c5bd96b48df27f668c";
const NODES: [&str; 2] = ["https://node-a.example/op", "https://node-b.example/op"];

fn added(chain: &str, nodes: &str, index: Option<&str>) -> Chain {
    let filled = app::own::log_index_for(chain, galeed_cli::chain::REGISTRY, nodes);
    record_of(&Cells { name: "x", chain, from_block: "7", nodes, rest: "", log_indexes: index.unwrap_or(&filled), registry: galeed_cli::chain::REGISTRY, revocations: "", book: BOOK }).expect("the cells read")
}

fn in_use(c: &Chain) -> Vec<String> {
    galeed_send::node::log_indexes_of(&Ground { list: vec![c.clone()], ..Ground::default() }).into_iter().map(|(_, u)| u).collect()
}

#[derive(Clone)]
struct Node {
    place: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Node {
    fn new(url: &str) -> Node {
        Node { place: galeed_chain::endpoints::place_of(url), asked: Default::default() }
    }
    fn logs_asked(&self) -> usize {
        self.asked.lock().unwrap().iter().filter(|m| *m == "eth_getLogs").count()
    }
}

fn log(b: u64) -> String {
    format!(r#"{{"address":"{}","blockHash":"0x{b:064x}","blockNumber":"0x{b:x}","data":"0x","logIndex":"0x0","topics":[],"transactionHash":"0x{b:064x}","transactionIndex":"0x0"}}"#, galeed_cli::chain::REGISTRY.to_ascii_lowercase())
}

impl Endpoint for Node {
    fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
        self.asked.lock().unwrap().push(method.to_string());
        let first = params.as_arr().and_then(|p| p.first()).cloned().unwrap_or(galeed_chain::json::Value::Null);
        let n = first.as_str().and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let text = match method {
            "eth_chainId" => format!("\"0x{OP_SEPOLIA:x}\""),
            "eth_blockNumber" => "\"0x3e8\"".to_string(),
            "eth_getLogs" => format!("[{}]", log(300)),
            "eth_getTransactionReceipt" => format!(r#"{{"blockHash":"0x{n:064x}","blockNumber":"0x{n:x}","logs":[{}],"status":"0x1","transactionHash":"0x{n:064x}"}}"#, log(n)),
            "eth_getBlockByNumber" => format!(r#"{{"hash":"0x{n:064x}","number":"0x{n:x}"}}"#),
            _ => "null".to_string(),
        };
        Ok(galeed_chain::wire::parse(text.as_bytes()).expect("json"))
    }
    fn name(&self) -> String {
        self.place.clone()
    }
    fn place(&self) -> String {
        self.place.clone()
    }
}

#[test]
fn a_known_chain_added_with_its_nodes_alone_asks_its_logs_of_its_index_and_none_of_the_nodes() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let c = added(&OP_SEPOLIA.to_string(), &NODES.join("\n"), None);
    assert_eq!(in_use(&c), [INDEX], "victim: one who added OP Sepolia with nodes alone, every log question put to its public nodes");
    let index = Node::new(INDEX);
    let (a, b) = (Node::new(NODES[0]), Node::new(NODES[1]));
    let _action = galeed_chain::action::open(None);
    let t = galeed_send::node::index_table(&Ground { list: vec![c.clone()], ..Ground::default() });
    let one = index.clone();
    galeed_chain::action::read_logs_at(galeed_chain::action::LogIndexes { nodes: t.nodes, seeded: t.seeded, open: Arc::new(move |u| (u == INDEX).then(|| Box::new(one.clone()) as Box<dyn Endpoint + Send>)) });
    let eps: Vec<Box<dyn Endpoint + Send>> = vec![Box::new(a.clone()), Box::new(b.clone())];
    let got = logs_agreed(eps, OP_SEPOLIA, &LogFilter { addresses: vec![c.registry], topics: Vec::new() }, 7, 1_000);
    assert_eq!(got.logs.len(), 1, "read whole: {got:?}");
    assert!(index.logs_asked() >= 1, "the index is asked");
    assert_eq!((a.logs_asked(), b.logs_asked()), (0, 0), "no public node is asked a log");
}

#[test]
fn a_chain_on_local_nodes_an_unknown_chain_and_a_registry_of_ones_own_take_no_index() {
    for (chain, nodes) in [("11155420", "http://127.0.0.1:8545\nhttp://192.168.1.4:8545"), ("10", "http://localhost:8545"), ("424242", "https://node.example")] {
        let c = added(chain, nodes, None);
        assert!(c.log_indexes.is_empty() && c.log_indexes_seeded.is_empty(), "{chain} on {nodes}; victim: one on a local fork whose logs would come from the real chain: {c:?}");
    }
    let mut own = Chain { nodes: vec![NODES[0].into()], ..Chain::new(OP_SEPOLIA, Standing::Watch, [0x77; 20], 0) };
    assert!(!app::own::seed_log_indexes(&mut own), "a registry of one's own");
}

#[test]
fn an_index_cleared_or_changed_while_adding_stands_as_typed() {
    let none = added("11155420", NODES[0], Some(""));
    assert!(in_use(&none).is_empty(), "cleared: none is used");
    let mut again = none.clone();
    assert!(!app::own::seed_log_indexes(&mut again) && again == none, "and none put back at the next opening; victim: one whose cleared cell is filled in behind them");
    let other = added("11155420", NODES[0], Some("https://logs.mine.example/op"));
    assert_eq!(in_use(&other), ["https://logs.mine.example/op"], "the one typed, alone");
    let kept = added("11155420", NODES[0], Some(INDEX));
    assert_eq!(kept, added("11155420", NODES[0], None), "left as prefilled: the same record the command line makes");
    let bad = record_of(&Cells { name: "x", chain: "11155420", from_block: "7", nodes: NODES[0], rest: "", log_indexes: "ftp://x", registry: galeed_cli::chain::REGISTRY, revocations: "", book: BOOK });
    assert_eq!(bad.expect_err("no address").which(), Some(app::fault::Known::SettingsShape));
}

#[test]
fn a_home_made_before_takes_the_index_on_opening_once_and_none_on_local_nodes() {
    if super::alone_in(module_path!(), "a_home_made_before_takes_the_index_on_opening_once_and_none_on_local_nodes") {
        return;
    }
    vault_open();
    let dir = std::env::temp_dir().join(format!("gl-known-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    let registry = galeed_cli::chain::registry_bytes();
    let old = |chain: u64, standing: Standing, node: &str| Chain { nodes: vec![node.into()], ..Chain::new(chain, standing, registry, 0) };
    let mut s = app::settings::Settings::read(&home).expect("settings");
    s.chains = vec![old(1, Standing::Write, "https://node.example/eth"), old(OP_SEPOLIA, Standing::Earlier, NODES[0]), old(10, Standing::Earlier, "http://127.0.0.1:8545")];
    s.write(&home).expect("written");
    drop(home);
    let open = || {
        let ctx = galeed_ui::egui::Context::default();
        let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
        super::seated(&mut shell, &dir);
        assert!(matches!(apply(&mut shell, Action::OpenHome { root: dir.display().to_string() }), Applied::Homed { .. }));
        shell
    };
    let mut shell = open();
    let of = |shell: &app::shell::Shell, c: u64| shell.settings.chain(c).map(in_use).unwrap_or_default();
    assert_eq!(of(&shell, OP_SEPOLIA), [INDEX], "victim: one who added the chain before the upgrade and still reads its logs from public nodes");
    assert_eq!(of(&shell, 1), ["https://logs.galeed.xyz/mainnet"], "the chain it was made on, read through a node of the owner's choosing");
    assert!(of(&shell, 10).is_empty(), "a chain on local nodes takes none");
    let got = apply(&mut shell, Action::RemoveLogIndex { chain: OP_SEPOLIA.to_string(), url: INDEX.into() });
    assert!(matches!(got, Applied::LogIndexRemoved { .. }), "{got:?}");
    drop(shell);
    let shell = open();
    assert!(of(&shell, OP_SEPOLIA).is_empty(), "removed: not put back at the next opening");
    assert_eq!(of(&shell, 1), ["https://logs.galeed.xyz/mainnet"]);
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_custom_network_chosen_with_the_index_cleared_is_kept_cleared() {
    let cleared = app::own::custom_of(&added("11155420", NODES[0], Some("")));
    assert_eq!(cleared.log_indexes, Some(Vec::new()), "victim: one who cleared the cell in the wizard and whose home is made with the index");
    let unknown = app::own::custom_of(&added("424242", NODES[0], None));
    assert_eq!(unknown.log_indexes, None, "nothing written for a chain with none");
    let taken = app::own::custom_of(&added("11155420", NODES[0], None));
    assert_eq!(taken.log_indexes, Some(vec![INDEX.to_string()]));
}

#[test]
fn the_add_network_card_shows_the_log_index_filled_in_follows_the_nodes_typed_and_leaves_one_cleared_alone() {
    use app::lang::{t, Key};
    if super::alone_in(module_path!(), "the_add_network_card_shows_the_log_index_filled_in_follows_the_nodes_typed_and_leaves_one_cleared_alone") {
        return;
    }
    vault_open();
    for lang in [app::lang::Lang::Zh, app::lang::Lang::En] {
        app::lang::set(lang);
        let ctx = galeed_ui::egui::Context::default();
        let shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
        let mut cells = cp::blank(&[galeed_cli::chain::REGISTRY.to_string(), BOOK.to_string()]);
        cells[cp::CHAIN] = "12345".into();
        cells[cp::NODES] = NODES[0].into();
        let steps = [("12345", "11155420"), (NODES[0], "http://127.0.0.1:8545"), ("http://127.0.0.1:8545", "https://two.example"), (INDEX, ""), ("https://two.example", "https://three.example")];
        let (_, said) = app::window::probe_add_network(&ctx, shell, cells, &steps, 1100.0, 900.0);
        let has = |i: usize, w: &str| said[i].iter().any(|x| x == w);
        let op = app::own::preset_cells(app::deploy::named("op-mainnet").expect("the preset"));
        assert!(has(0, t(Key::NetLogIndexTitle)) && (op[cp::INDEXES].is_empty() || has(0, &op[cp::INDEXES])), "{lang:?}: a preset opens with its log index in sight: {:?}", said[0]);
        assert!(!has(1, INDEX), "a chain not known shows none");
        assert!(has(2, "11155420") && has(2, INDEX), "{lang:?}: the chain id of a known chain typed fills it in; victim: one never told a log index is used: {:?}", said[2]);
        assert!(has(3, "http://127.0.0.1:8545") && !has(3, INDEX), "nodes on this machine alone take it away: {:?}", said[3]);
        assert!(has(4, "https://two.example") && has(4, INDEX), "a public node brings it back");
        assert!(!has(5, INDEX), "it can be cleared");
        assert!(has(6, "https://three.example") && !has(6, INDEX), "one cleared is not filled in again by the next edit; victim: one who cleared it and finds it kept: {:?}", said[6]);
    }
}

#[test]
fn the_add_network_card_offers_op_mainnet_and_base_and_a_new_home_stands_on_mainnet_alone() {
    if super::alone_in(module_path!(), "the_add_network_card_offers_op_mainnet_and_base_and_a_new_home_stands_on_mainnet_alone") {
        return;
    }
    let (mut shell, dir) = two_chain_home("offers-base");
    let got = app::action::apply(&mut shell, app::action::Action::ChooseNetwork { name: app::deploy::DEFAULT.into() });
    assert!(matches!(got, app::action::Applied::NetworkChosen { .. }), "{got:?}");
    assert_eq!(shell.settings.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), [1], "Base is there to be added, not put in");
    let ctx = galeed_ui::egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (_, said) = app::window::probe_add_network(&ctx, shell, cp::blank(&[galeed_cli::chain::REGISTRY.to_string(), BOOK.to_string()]), &[], 1100.0, 900.0);
    assert!(["OP Mainnet", "Base"].iter().all(|w| said[0].iter().any(|x| x == w)), "victim: one who wants Base and has to fill in every cell: {:?}", said[0]);
    let base = app::own::preset_cells(app::deploy::named("base").expect("the preset"));
    assert_eq!((base[cp::CHAIN].as_str(), base[cp::FROM].as_str(), base[cp::CONTRACTS].as_str(), base[cp::CONTRACTS + 1].as_str()), ("8453", "70877419", galeed_cli::chain::REGISTRY.to_ascii_lowercase().as_str(), BOOK));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_home_that_added_base_by_itself_opens_with_the_nodes_and_the_registry_it_put_in() {
    if super::alone_in(module_path!(), "a_home_that_added_base_by_itself_opens_with_the_nodes_and_the_registry_it_put_in") {
        return;
    }
    vault_open();
    let base = app::deploy::named("base").expect("a row");
    let main = app::deploy::named(app::deploy::DEFAULT).expect("the main row");
    let nodes = vec!["https://own.example/key".to_string(), "http://127.0.0.1:9".to_string()];
    for (what, registry, from) in [("own", [0xa7; 20], 9_000), ("family", base.registry_address().0, base.from_block)] {
        let dir = std::env::temp_dir().join(format!("gl-chains-base-{what}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let h = app::home::Home::open_or_create(&dir).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        s.chains = vec![galeed_seal::ground::Chain::new(main.chain_id, galeed_seal::ground::Standing::Write, main.registry_address().0, main.from_block), galeed_seal::ground::Chain { nodes: nodes.clone(), name: Some("My Base".into()), ..galeed_seal::ground::Chain::new(base.chain_id, galeed_seal::ground::Standing::Earlier, registry, from) }];
        s.write(&h).expect("a home written before Base was listed");
        drop(h);
        for turn in 0..2 {
            let shell = opened(&dir);
            let c = shell.settings.chain(base.chain_id).cloned().expect("Base is still there");
            assert_eq!((c.nodes, c.registry, c.from_block, c.standing), (nodes.clone(), registry, from, galeed_seal::ground::Standing::Earlier), "{what}, opening {turn}; victim: one whose own nodes or registry are changed for others by an update");
            assert_eq!(c.log_indexes.is_empty(), what == "own", "{what}: the log index goes with the family's registry alone");
            assert_eq!(shell.settings.chain_id(), Some(main.chain_id));
            drop(shell);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn opened(dir: &std::path::Path) -> app::shell::Shell {
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    super::seated(&mut shell, dir);
    let got = app::action::apply(&mut shell, app::action::Action::OpenHome { root: dir.display().to_string() });
    assert!(matches!(got, app::action::Applied::Homed { .. }), "{got:?}");
    shell
}

const REG: [u8; 20] = [0x11; 20];

fn two_chain_home(name: &str) -> (app::shell::Shell, std::path::PathBuf) {
    super::vault_open();
    let dir = std::env::temp_dir().join(format!("gl-node-table-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    (shell, dir)
}

fn refused(a: app::action::Applied) -> String {
    match a {
        app::action::Applied::Trouble(f) => f.said().split([' ', ':']).next().unwrap_or_default().to_string(),
        other => panic!("refused by name: {other:?}"),
    }
}

#[test]
fn the_last_node_of_one_chain_removed_leaves_the_other_chains_nodes_as_they_were() {
    let (first, added) = (11_155_111u64, 424_248u64);
    let table = |s: &app::settings::Settings, id: u64| s.chain(id).map(|c| c.nodes.clone()).unwrap_or_default();
    let two = |tag: &str| {
        let (mut shell, dir) = two_chain_home(tag);
        shell
            .commit_settings(|s| {
                s.put_write(first, app::key::Address(REG), 7, vec!["http://127.0.0.1:9/".into(), "http://127.0.0.1:8/".into(), "http://127.0.0.1:7/".into()]);
                s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:6/".into()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, REG, 3) });
            })
            .expect("two chains");
        (shell, dir)
    };
    for (gone, kept) in [(added, first), (first, added)] {
        let (mut shell, dir) = two(&format!("last-node-{gone}"));
        let was = table(&shell.settings, kept);
        assert!(!was.is_empty());
        let got = app::action::apply(&mut shell, app::action::Action::SetEndpoints { specs: format!("{gone}=") });
        assert!(matches!(got, app::action::Applied::Endpoints(_)), "{got:?}");
        assert_eq!((table(&shell.settings, gone), table(&shell.settings, kept)), (Vec::new(), was.clone()), "victim: one who removes the last node of an added network and loses every node of the first");
        let on_disk = app::settings::Settings::read(shell.home.as_ref().expect("a home")).expect("reads");
        assert_eq!((table(&on_disk, gone), table(&on_disk, kept)), (Vec::new(), was), "on disk too");
        assert_eq!(shell.settings.chain(gone).map(|c| (c.registry, c.from_block)), Some((REG, if gone == first { 7 } else { 3 })), "the chain itself stays");
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }
    let (mut shell, dir) = two("no-node-named");
    let was = shell.settings.chains.clone();
    for nothing in ["", "  "] {
        assert!(refused(app::action::apply(&mut shell, app::action::Action::SetEndpoints { specs: nothing.into() })).starts_with("FIELD_MISSING"), "nothing given is refused by name");
        assert_eq!(shell.settings.chains, was, "and nothing is written");
    }
    let got = app::action::apply(&mut shell, app::action::Action::SetEndpoints { specs: "77=".into() });
    assert!(matches!(got, app::action::Applied::Trouble(_)) && shell.settings.chains == was, "a chain the home does not have: {got:?}");
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

type Heard = Arc<Mutex<Vec<String>>>;

fn node_at(chain: u64, limits: bool) -> (String, Heard) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let heard = Heard::default();
    let kept = heard.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let kept = kept.clone();
            std::thread::spawn(move || {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if body.len() >= len {
                        break body.to_string();
                    }
                };
                let q = galeed::json::read_open(body.as_bytes()).unwrap_or(Value::Null);
                let of = |q: &Value| {
                    let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                    let id = q.get("id").map(galeed::json::canonical_text).unwrap_or_else(|| "1".into());
                    let said = if method == "eth_chainId" { format!("\"0x{chain:x}\"") } else { "\"0x5\"".to_string() };
                    (method, format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{said}}}"#))
                };
                let (methods, body): (Vec<String>, String) = match &q {
                    Value::Arr(all) => {
                        let (m, b): (Vec<String>, Vec<String>) = all.iter().map(of).unzip();
                        (m, format!("[{}]", b.join(",")))
                    }
                    one => {
                        let (m, b) = of(one);
                        (vec![m], b)
                    }
                };
                let refused = limits && !methods.iter().any(|m| m == "eth_chainId");
                kept.lock().unwrap().push(methods.join("+"));
                let (status, body) = if refused { ("429 Too Many Requests", String::new()) } else { ("200 OK", body) };
                if !limits {
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    (url, heard)
}

#[test]
fn two_nodes_each_resting_for_three_methods_are_still_asked_a_fourth() {
    if super::alone_in(module_path!(), "two_nodes_each_resting_for_three_methods_are_still_asked_a_fourth") {
        return;
    }
    use galeed_chain::endpoints::{place_of, resting};
    const CHAIN: u64 = 31_381;
    let ((a, on_a), (b, on_b)) = (node_at(CHAIN, true), node_at(CHAIN, true));
    let b = b.replace("127.0.0.1", "localhost");
    let net = galeed_cli::net::Net::of_rows(&[galeed_cli::net::Row { chain: CHAIN, nodes: vec![a.clone(), b.clone()], start: None }]).ok().expect("a net");
    let eps = net.endpoints(&[CHAIN]).ok().expect("a table");
    let two = Value::Arr(vec![Value::Str("0x3db7c505dd25361f1a66f6c5bd96b48df27f668c".into()), Value::Str("latest".into())]);
    let ask = |m: &str| {
        let mut weakest = "AGREED";
        let params = if m.starts_with("eth_get") { two.clone() } else { Value::Arr(Vec::new()) };
        let _ = net.read_value(&eps, CHAIN, m, params, &mut weakest);
    };
    let tired = ["eth_getBalance", "eth_getTransactionCount", "eth_getCode"];
    for _ in 0..3 {
        galeed_chain::endpoints::move_limit_clock_all(std::time::Duration::from_secs(1));
        tired.iter().for_each(|m| ask(m));
    }
    for (url, heard) in [(&a, &on_a), (&b, &on_b)] {
        assert!(tired.iter().all(|m| resting(&place_of(url), m).is_some()), "each of the three rests on {url}: {:?}", heard.lock().unwrap());
        assert!(resting(&place_of(url), "eth_gasPrice").is_none(), "and nothing else does");
    }
    ask("eth_gasPrice");
    for (url, heard) in [(&a, &on_a), (&b, &on_b)] {
        assert!(heard.lock().unwrap().iter().any(|m| m == "eth_gasPrice"), "{url}: victim: a judge whose two nodes tired at once, and every reading on that network fails without being asked");
    }
}

#[test]
fn a_waiting_ring_stands_still_under_reduced_motion_and_asks_for_no_frame() {
    use galeed_ui::egui;
    let ctx = egui::Context::default();
    let drawn = |at: f64| {
        let mut p = 0.0;
        let input = egui::RawInput { time: Some(at), ..Default::default() };
        let out = ctx.run_ui(input, |ui| p = galeed_ui::motion::cycle(ui.ctx(), 1.0));
        (p, out.viewport_output.values().map(|v| v.repaint_delay).min().expect("a window"))
    };
    let _ = (drawn(1.0), drawn(1.1), drawn(1.2));
    let ((a, wait), (b, _)) = (drawn(1.3), drawn(1.4));
    assert!(a != b, "it turns");
    assert!(wait > std::time::Duration::ZERO && wait <= galeed_ui::motion::CYCLE_FRAME, "and is drawn about thirty times a second, not as fast as the screen goes: {wait:?}");
    galeed_ui::motion::set_reduced(&ctx, true);
    let _ = (drawn(2.0), drawn(2.1), drawn(2.2));
    let ((a, wait), (b, _)) = (drawn(2.3), drawn(2.7));
    assert_eq!(a, b, "victim: one who asked the system for less motion and sees a ring turn");
    assert!(wait > std::time::Duration::from_secs(1), "and the window asks for no frame: {wait:?}");
}

#[test]
fn a_reading_no_longer_wanted_asks_the_desks_nodes_nothing_more_one_by_one_or_in_a_batch_and_a_transaction_still_goes() {
    use galeed_chain::action;
    const CHAIN: u64 = 31_382;
    let (url, heard) = node_at(CHAIN, false);
    let net = galeed_cli::net::Net::of_rows(&[galeed_cli::net::Row { chain: CHAIN, nodes: vec![url], start: None }]).ok().expect("a net");
    let name = net.endpoints(&[CHAIN]).ok().expect("a table").of(CHAIN)[0].clone();
    let none = galeed_chain::json::Value::Arr(Vec::new());
    let _action = action::open(None);
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let told = gone.clone();
    action::unwanted_when(Arc::new(move || told.load(std::sync::atomic::Ordering::SeqCst)));
    let mut node = net.wire.node(&name);
    let two = [("eth_gasPrice", none.clone()), ("eth_blockNumber", none.clone())];
    assert!(node.call_batch(&two).is_some_and(|b| b.is_ok()), "wanted: it is asked");
    let before = heard.lock().unwrap().len();
    gone.store(true, std::sync::atomic::Ordering::SeqCst);
    let fresh = [("eth_maxPriorityFeePerGas", none.clone()), ("eth_syncing", none.clone())];
    assert!(node.call_batch(&fresh).is_none_or(|b| b.is_err()));
    assert!(node.call("eth_maxPriorityFeePerGas", &none).is_err());
    assert!(node.call_within("eth_syncing", &none, std::time::Duration::from_secs(5)).is_err());
    assert_eq!(heard.lock().unwrap().len(), before, "victim: one whose locked window goes on spending a node's allowance on an answer it throws away: {:?}", heard.lock().unwrap());
    let _ = node.call(galeed_chain::rpc::BROADCAST, &galeed_chain::json::Value::Arr(vec![galeed_chain::json::Value::Str("0x02".into())]));
    assert!(heard.lock().unwrap().last().is_some_and(|m| m == galeed_chain::rpc::BROADCAST), "a transaction is handed over all the same");
}

#[test]
fn a_network_refused_for_an_empty_cell_brings_that_cell_into_sight() {
    use app::lang::{t, Key};
    if super::alone_in(module_path!(), "a_network_refused_for_an_empty_cell_brings_that_cell_into_sight") {
        return;
    }
    vault_open();
    app::lang::set(app::lang::Lang::Zh);
    let ctx = galeed_ui::egui::Context::default();
    let shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let mut cells = cp::blank(&[String::new(), String::new()]);
    cells[cp::CHAIN] = "12345".into();
    cells[cp::NODES] = NODES[0].into();
    let (_, said) = app::window::probe_add_network(&ctx, shell, cells, &[(t(Key::WizardNext), "x")], 1100.0, 420.0);
    let label = t(app::own::Contract::ALL[0].label());
    let has = |i: usize| said[i].iter().any(|w| w == label);
    assert!(!has(1), "the window is short: the cell lies below: {:?}", said[1]);
    assert!(has(2), "victim: one who presses Next, sees nothing change and is not told which cell is empty: {:?}", said[2]);
}

#[test]
fn a_log_index_not_in_use_says_whether_the_network_has_no_node_or_none_that_is_public() {
    use app::lang::{t, Key};
    if super::alone_in(module_path!(), "a_log_index_not_in_use_says_whether_the_network_has_no_node_or_none_that_is_public") {
        return;
    }
    app::lang::set(app::lang::Lang::Zh);
    for (nodes, says, not) in [(Vec::new(), Key::NetLogIndexNoNode, Key::NetLogIndexIdle), (vec!["http://127.0.0.1:9/".to_string()], Key::NetLogIndexIdle, Key::NetLogIndexNoNode)] {
        let (mut shell, dir) = two_chain_home(&format!("index-idle-{}", nodes.len()));
        shell
            .commit_settings(|s| {
                s.put_write(11_155_111, app::key::Address(REG), 7, vec!["http://127.0.0.1:8/".into()]);
                s.put_chain(Chain { nodes: nodes.clone(), log_indexes: vec![INDEX.to_string()], log_indexes_seeded: vec![INDEX.to_string()], ..Chain::new(11_155_420, galeed_seal::ground::Standing::Earlier, REG, 3) });
            })
            .expect("a network with a log index");
        let ctx = galeed_ui::egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let (shell, seen) = app::window::probe_face_landed(&ctx, shell, app::nav::Place::Settings(app::nav::Section::Network), 1180.0, 2400.0);
        let words: Vec<&str> = seen.texts.iter().map(String::as_str).collect();
        assert!(words.contains(&t(says)) && !words.contains(&t(not)), "victim: one with no node set up, told that its nodes are all on this machine: {words:?}");
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_network_whose_ledger_did_not_read_does_not_say_its_nodes_agree() {
    use app::nav::{Place, Section};
    use app::task::{Done, Kind};
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = probe_shell(&ctx);
    let (before_chain, before_failed, before_settings) = (shell.chain.clone(), shell.failed.clone(), shell.settings.clone());
    let agreed = app::lang::fill1(app::lang::Key::SetAgreed, "3");
    let failed_head = app::lang::t(app::lang::Key::SetReadFailedNow).split("{0}").next().unwrap_or("").to_string();
    shell.settings.put_write(31337, app::key::Address([0x11; 20]), 0, vec!["http://node.invalid".into()]);
    shell.chain = Some(Done::Chain { gas_wei: Some(7), sources: 3, single_source: false, unanswered: Vec::new(), differed: Vec::new(), head_time: None });
    shell.failed.remove(&Kind::Chain);
    let unread = |chain: u64| {
        let face = galeed_scan::scan::ScanError::ReceiptUnreadable { chain_id: chain, tx: format!("0x{}", "ab".repeat(32)), unread: vec![("https://two.example".into(), format!("{}two.example 16", galeed_scan::scan::NO_RECEIPT))] }.face();
        app::scanx::nodes_named(app::fault::Fault::known(app::fault::Known::Unreachable, galeed::json::canonical_text(&face)))
    };
    let page = |shell: app::shell::Shell, chain: u64| {
        let mut shell = shell;
        shell.failed.insert(Kind::Audit, unread(chain));
        let (back, r) = app::window::probe_face(&ctx, shell, Place::Settings(Section::Network), 1180.0, 760.0);
        (back, r.texts)
    };
    let (back, texts) = page(shell, 31337);
    assert!(!texts.iter().any(|t| t.contains(&agreed)), "victim: a judge told the nodes agree while one of them lacks a receipt and the ledger does not read: {texts:?}");
    assert!(texts.iter().any(|t| t.starts_with(&failed_head) && t.contains("two.example")), "the same words as the notice, in the network's group: {texts:?}");
    let (mut shell, texts) = page(back, 10);
    assert!(texts.iter().any(|t| t.contains(&agreed)) && !texts.iter().any(|t| t.contains("two.example")), "another network's failure is not said here: {texts:?}");
    shell.chain = before_chain;
    shell.failed = before_failed;
    shell.settings = before_settings;
}
