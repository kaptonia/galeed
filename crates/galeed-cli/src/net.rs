use crate::cmd::{self, Misuse, Opts};
use crate::names;
use galeed::cryptox::Privkey;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_anchor::tx;
use galeed_chain::chaintime::hex_quantity;
use galeed_chain::consensus::{self, load_bearing, Reading, SOURCING_SINGLE};
use galeed_chain::rpc::{Endpoint, Trouble};
use galeed_chain::endpoints::{self, Endpoints, Nodes, Tape};
use galeed_chain::nonce::{self, Gap, Own};
use galeed_seal::queue::Queue;
use galeed_chain::send::{self, Confirm, Fees, NoGas};
use galeed_chain::settle::{self, Next, Offer};
use galeed_chain::wire::W;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

pub fn new_run() {
    galeed_chain::runs::new_run();
    tapes().lock().unwrap_or_else(|e| e.into_inner()).clear();
    cmd::forget_traces();
}

pub struct Acting {
    before: Option<(std::path::PathBuf, String)>,
}

thread_local! {
    static ACTING: std::cell::RefCell<Option<(std::path::PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}

pub fn acting_as(seat: Option<(&std::path::Path, &str)>) -> Acting {
    let now = seat.map(|(d, s)| (d.to_path_buf(), s.to_ascii_lowercase()));
    Acting { before: ACTING.with(|a| a.replace(now)) }
}

impl Drop for Acting {
    fn drop(&mut self) {
        let before = self.before.take();
        ACTING.with(|a| *a.borrow_mut() = before);
    }
}

pub fn acting_now() -> Option<(std::path::PathBuf, String)> {
    ACTING.with(|a| a.borrow().clone())
}

thread_local! {
    static BARE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn bare_facts_in(machine: Option<&std::path::Path>) -> Bare {
    Bare { before: BARE.with(|b| b.replace(machine.map(std::path::Path::to_path_buf))) }
}

pub struct Bare {
    before: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub nodes: Vec<String>,
    pub start: Option<u64>,
}

thread_local! {
    static READER: std::cell::RefCell<Vec<Row>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub struct Reader(Vec<Row>);

pub fn reader_rows_in(rows: Vec<Row>) -> Reader {
    Reader(READER.with(|r| r.replace(rows)))
}

impl Drop for Reader {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        READER.with(|r| *r.borrow_mut() = before);
    }
}

static READER_NODES: OnceLock<fn(&std::path::Path, &str) -> Vec<Row>> = OnceLock::new();

pub fn reader_rows_by(f: fn(&std::path::Path, &str) -> Vec<Row>) {
    let _ = READER_NODES.set(f);
}

static GUILD_CHAINS: OnceLock<fn(&std::path::Path, &str, u64) -> Vec<u64>> = OnceLock::new();

pub fn guild_chains_by(f: fn(&std::path::Path, &str, u64) -> Vec<u64>) {
    let _ = GUILD_CHAINS.set(f);
}

pub fn guild_chains(chain: u64) -> Vec<u64> {
    match (GUILD_CHAINS.get(), acting_now()) {
        (Some(f), Some((data, seat))) => f(&data, &seat, chain),
        _ => vec![chain],
    }
}

static HOME_CHAINS: OnceLock<fn(&std::path::Path, &str) -> Option<Vec<u64>>> = OnceLock::new();

pub fn home_chains_by(f: fn(&std::path::Path, &str) -> Option<Vec<u64>>) {
    let _ = HOME_CHAINS.set(f);
}

pub fn home_chains() -> Vec<u64> {
    match (HOME_CHAINS.get(), acting_now()) {
        (Some(f), Some((data, seat))) => f(&data, &seat).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub struct Landing<'a> {
    pub chain: u64,
    pub sender: &'a str,
    pub hashes: &'a [String],
    pub landed: &'a str,
    pub rest: Option<Rest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Priced {
    pub fees: Fees,
    pub rest: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub value: u128,
    pub kept_back: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rested {
    pub tx: String,
    pub value: u128,
    pub kept_back: u128,
}

static LANDED: OnceLock<fn(&Landing<'_>)> = OnceLock::new();

pub fn landed_by(f: fn(&Landing<'_>)) {
    let _ = LANDED.set(f);
}

static QUEUED: OnceLock<fn() -> Vec<Queue>> = OnceLock::new();

pub fn queued_by(f: fn() -> Vec<Queue>) {
    let _ = QUEUED.set(f);
}

fn landed_as(f: &InFlight, hash: &str) {
    if let Some(tell) = LANDED.get() {
        let sent = f.rest_of(hash);
        tell(&Landing { chain: f.chain, sender: &f.sender, hashes: &f.hashes, landed: hash, rest: sent.map(|value| Rest { value, kept_back: f.fees.emptying().cap_wei() }) });
    }
}

pub fn valued_call(sender: &[u8; 20], to: &[u8; 20], value: u128, data: &[u8]) -> Value {
    match settle::estimate_call(sender, to, data) {
        Value::Obj(mut m) if value > 0 => {
            m.push(("value".into(), Value::Str(format!("0x{value:x}"))));
            Value::Obj(m)
        }
        call => call,
    }
}

static HOME_KEPT: OnceLock<fn(&std::path::Path, &str) -> Vec<galeed_seal::ground::Chain>> = OnceLock::new();

pub fn home_kept_by(f: fn(&std::path::Path, &str) -> Vec<galeed_seal::ground::Chain>) {
    let _ = HOME_KEPT.set(f);
}

pub fn home_kept_at(data: &std::path::Path, account: &str) -> Vec<galeed_seal::ground::Chain> {
    HOME_KEPT.get().map(|f| f(data, account)).unwrap_or_default()
}

static HOME_INDEXED: OnceLock<fn(&std::path::Path, &str) -> Vec<galeed_seal::ground::Chain>> = OnceLock::new();

pub fn home_indexed_by(f: fn(&std::path::Path, &str) -> Vec<galeed_seal::ground::Chain>) {
    let _ = HOME_INDEXED.set(f);
}

pub fn home_indexed_at(data: &std::path::Path, account: &str) -> Vec<galeed_seal::ground::Chain> {
    match HOME_INDEXED.get() {
        Some(f) => f(data, account),
        None => home_kept_at(data, account),
    }
}

pub fn home_kept(o: &Opts) -> Vec<galeed_seal::ground::Chain> {
    let at = acting_now().or_else(|| Some((cmd::path(o.get(names::O_DATA)?).ok()?, crate::keysource::acting(o)?)));
    at.map(|(d, a)| home_kept_at(&d, &a)).unwrap_or_default()
}

fn address_words(url: &str) -> crate::out::Said {
    crate::out::address_said(url)
}

fn log_indexes_given(o: &Opts) -> Result<Vec<(u64, String)>, Misuse> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for a in o.many(names::O_LOG_INDEX) {
        let spec = cmd::text(a)?;
        let (chain, url) = galeed_chain::rpc::endpoint_spec(spec).map_err(|_| Misuse::flag(names::O_LOG_INDEX, crate::out::Said::LogIndexShape))?;
        if galeed_chain::rest::of_lane(&url).is_some() || galeed_chain::body::url_of(&url).is_err() {
            return Err(Misuse::flag(names::O_LOG_INDEX, address_words(&url)));
        }
        if !out.contains(&(chain, url.clone())) {
            out.push((chain, url));
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Says {
    Index,
    NodesAlone,
}

fn index_logs(o: &Opts, data: Option<&std::path::Path>, reader: Option<&str>, says: Says) -> Result<Option<galeed_chain::action::Opened>, Misuse> {
    let given = log_indexes_given(o)?;
    let set = galeed_chain::action::reads_logs_set();
    let kept = match (data, reader) {
        (Some(d), Some(r)) if !set => home_indexed_at(d, r),
        _ => Vec::new(),
    };
    let mut table = galeed_send::node::index_table(&galeed_seal::ground::Ground { list: kept, ..galeed_seal::ground::Ground::default() });
    for g in given {
        if !table.nodes.contains(&g) {
            table.nodes.push(g);
        }
    }
    if set {
        galeed_chain::action::read_logs_also(galeed_chain::action::LogIndexes { nodes: table.nodes, seeded: table.seeded, open: std::sync::Arc::new(galeed_send::node::index_at) });
        return Ok(None);
    }
    let opened = galeed_chain::action::current().is_none().then(|| galeed_chain::action::open(galeed_chain::action::keeper()));
    if says == Says::Index || !table.nodes.is_empty() {
        galeed_send::node::read_index_table(table);
    }
    Ok(opened)
}

fn taped(o: &Opts) -> bool {
    o.get(names::O_REPLAY).is_some() || o.get(names::O_RECORD).is_some()
}

pub struct TapeCall {
    _armed: Option<galeed_chain::nodes::Armed>,
    write: Option<(std::ffi::OsString, Tape)>,
}

impl Drop for TapeCall {
    fn drop(&mut self) {
        let Some((out, tape)) = &self.write else { return };
        let Some(recording) = tape.settled() else { return };
        if let Err(m) = cmd::write(out, galeed_chain::wire::write(&recording).as_bytes()) {
            let (first, second) = m.lines();
            crate::out::tell(&format!("{first}\n{second}"));
        }
    }
}

pub fn tape_call(replay: Option<&std::ffi::OsStr>, record: Option<&std::ffi::OsStr>) -> TapeCall {
    tape_checked(replay, record).unwrap_or(TapeCall { _armed: None, write: None })
}

pub fn tape_checked(replay: Option<&std::ffi::OsStr>, record: Option<&std::ffi::OsStr>) -> Result<TapeCall, Misuse> {
    let idle = TapeCall { _armed: None, write: None };
    if galeed_chain::nodes::call_taped() {
        return Ok(idle);
    }
    match (replay, record) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[names::O_RECORD, names::O_REPLAY], crate::out::Said::RecordRealOnly)),
        (Some(p), None) => {
            let armed = match galeed_chain::nodes::replay_call(&p.to_string_lossy(), &cmd::read(p)?) {
                Ok(a) => a,
                Err(u) => return Err(tape_unread(p, u)),
            };
            galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
            Ok(TapeCall { _armed: Some(armed), write: None })
        }
        (None, Some(p)) => {
            let tape = tapes().lock().unwrap_or_else(|e| e.into_inner()).entry(p.to_os_string()).or_default().clone();
            Ok(TapeCall { _armed: Some(galeed_chain::nodes::record_call(tape.clone())), write: Some((p.to_os_string(), tape)) })
        }
        (None, None) => Ok(idle),
    }
}

fn tape_unread(p: &std::ffi::OsStr, u: galeed_chain::nodes::TapeUnread) -> Misuse {
    let said = match u {
        galeed_chain::nodes::TapeUnread::NotJson => crate::out::Said::NotJson,
        galeed_chain::nodes::TapeUnread::NotTape => crate::out::Said::ReplayShape,
    };
    Misuse::of_value(crate::codes::Reason::Unreadable, p, said)
}

pub fn tape_call_of(o: &Opts) -> Result<TapeCall, Misuse> {
    tape_checked(o.get(names::O_REPLAY).map(std::ffi::OsString::as_os_str), o.get(names::O_RECORD).map(std::ffi::OsString::as_os_str))
}

pub fn rows_over(o: &Opts, chain: u64) -> Result<Vec<Row>, Misuse> {
    let rpcs: Vec<String> = o.many(names::O_RPC).iter().map(|a| cmd::text(a).map(str::to_string)).collect::<Result<_, _>>()?;
    let start = o.get(names::O_START_BLOCK).map(|v| cmd::int(v)).transpose()?;
    let mut rows: Vec<Row> = home_kept(o).into_iter().map(|c| Row { chain: c.chain_id, nodes: c.nodes, start: Some(c.from_block).filter(|n| *n > 0) }).collect();
    if !rpcs.is_empty() {
        match rows.iter_mut().find(|r| r.chain == chain) {
            Some(r) => {
                r.nodes = rpcs;
                r.start = start.or(r.start);
            }
            None => rows.insert(0, Row { chain, nodes: rpcs, start }),
        }
    }
    rows.retain(|r| !r.nodes.is_empty());
    Ok(rows)
}


pub fn reader_rows() -> Vec<Row> {
    let held = READER.with(|r| r.borrow().clone());
    if !held.is_empty() {
        return held;
    }
    match (READER_NODES.get(), acting_now()) {
        (Some(f), Some((data, seat))) => f(&data, &seat),
        _ => Vec::new(),
    }
}

pub fn bare_now() -> Option<std::path::PathBuf> {
    BARE.with(|b| b.borrow().clone())
}

impl Drop for Bare {
    fn drop(&mut self) {
        let before = self.before.take();
        BARE.with(|b| *b.borrow_mut() = before);
    }
}

fn tapes() -> &'static Mutex<BTreeMap<std::ffi::OsString, Tape>> {
    static TAPES: OnceLock<Mutex<BTreeMap<std::ffi::OsString, Tape>>> = OnceLock::new();
    TAPES.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub fn landed(receipt: Option<&Value>) -> Result<Value, (&'static str, Value)> {
    let status = receipt.and_then(|r| r.get(names::RECEIPT_STATUS)).cloned().unwrap_or(Value::Null);
    match status_refusal(&status) {
        None => Ok(status),
        Some(why) => Err((why, status)),
    }
}


pub fn status_refusal(status: &Value) -> Option<&'static str> {
    match status.as_str() {
        Some(names::RECEIPT_OK) => None,
        _ if *status == Value::Null => Some(names::R_RECEIPT),
        _ => Some(names::R_REFUSED_TX),
    }
}

pub fn receipt_face(signed: &tx::Signed, receipt: &Value) -> Value {
    let judged = landed(Some(receipt));
    let status = judged.clone().unwrap_or_else(|(_, s)| s);
    let face = cmd::obj(vec![(names::K_OK, Value::Bool(judged.is_ok())), (names::K_STATUS, status), (names::K_TX_HASH, cmd::s(&hexform::encode(&signed.tx_hash)))]);
    match judged {
        Ok(_) => face,
        Err((why, _)) => cmd::refused_as(face, why),
    }
}

pub fn gas_limit(estimate: u64) -> Result<u64, Value> {
    if estimate > send::GAS_MAX {
        return Err(over_cap(u128::from(estimate)));
    }
    Ok(send::limit_for(estimate))
}

pub fn key_refusal(r: &galeed_chain::delegation::Refusal) -> Value {
    use galeed_chain::delegation::Refusal;
    match r {
        Refusal::Delegated { to } => cmd::refused_by(crate::codes::Reason::SendRefused, r.name(), vec![(names::K_DELEGATED_TO, cmd::s(&hexform::encode(to))), (names::K_ERROR, cmd::s(&r.evidence()))]),
        Refusal::HasCode => cmd::refused_by(crate::codes::Reason::SendRefused, r.name(), vec![(names::K_ERROR, cmd::s(&r.evidence()))]),
        Refusal::Unread { .. } => cmd::refused_by(crate::codes::Reason::Read, r.name(), vec![(names::K_ERROR, cmd::s(&r.evidence()))]),
    }
}

pub fn balance_unread(errors: Vec<galeed_chain::errors::ChainError>) -> Value {
    cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, Reading::Unavailable { errors }.face())])
}

pub(crate) fn over_cap(estimate: u128) -> Value {
    let whole = |n: u128| u64::try_from(n).ok().filter(|n| *n <= galeed::json::INT_MAX).map_or_else(|| cmd::s(&n.to_string()), Value::Int);
    cmd::refused(crate::codes::Reason::GasOverCap, vec![(names::K_GAS, whole(estimate)), (names::K_GAS_LIMIT_MAX, whole(u128::from(send::GAS_MAX)))])
}

pub fn other_chain(want: u64, said: u64) -> Option<(u64, u64)> {
    (said != want).then_some((want, said))
}


fn kits_folder(a: &std::ffi::OsStr) -> Result<std::path::PathBuf, Misuse> {
    let p = cmd::path(a)?;
    if galeed_store::local::is_dir(&p) {
        Ok(p)
    } else {
        Err(Misuse::of_value(crate::codes::Reason::Unreadable, a, crate::out::Said::Unreadable))
    }
}

struct Said {
    alias: String,
    inner: Box<dyn Endpoint + Send>,
}

impl Said {
    fn said(&self, method: &str, out: Result<W, Trouble>) -> Result<W, Trouble> {
        let held_back = matches!(&out, Err(Trouble::Transport(galeed_chain::rpc::Broke::Short))) && (galeed_chain::endpoints::stopped() || galeed_chain::action::unwanted());
        if let (Err(t), false) = (&out, held_back) {
            let words = match t {
                Trouble::Node(w) | Trouble::NotServed(w) | Trouble::Contradiction(w) => w.clone(),
                Trouble::Transport(b) => b.evidence(),
            };
            crate::out::tell(&format!("{}: {} {method}: {}", names::BINARY, self.alias, galeed_chain::errors::tail_of(&words)));
        }
        out
    }
}

pub fn unread_face(nodes: &Nodes, eps: &Endpoints, chain: u64) -> Value {
    Value::Arr(galeed_chain::logs::unread_of(nodes, eps, chain).iter().map(galeed_chain::errors::ChainError::face).collect())
}

pub fn asks_out() {
    static ON: OnceLock<()> = OnceLock::new();
    ON.get_or_init(|| {
        galeed_chain::rpc::watch_asks(move |a| {
            galeed_chain::fates::seen(a);
            asks_put(&asks_line(a));
        });
    });
}

fn asks_file() -> Option<&'static std::path::PathBuf> {
    static FILE: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    FILE.get_or_init(|| std::env::var_os(names::ASKS_OUT).filter(|v| !v.is_empty()).map(std::path::PathBuf::from)).as_ref()
}

pub fn asks_on() -> bool {
    asks_file().is_some()
}

pub fn asks_put(line: &[u8]) {
    static TURN: Mutex<()> = Mutex::new(());
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(file) = asks_file() else { return };
    let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
    use std::io::Write;
    let open = || std::fs::OpenOptions::new().append(true).open(file);
    let wrote = match open() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => galeed_os::owner_only(galeed_os::Options::new().write(true).create(true)).open(file).and_then(|_| open()),
        other => other,
    }
    .and_then(|mut f| f.write_all(line));
    if let Err(e) = wrote {
        if !SAID.swap(true, std::sync::atomic::Ordering::SeqCst) {
            crate::out::tell(&format!("{}: {} {}: {e}", names::BINARY, names::ASKS_OUT, file.display()));
        }
    }
}

pub fn asks_line(a: &galeed_chain::rpc::Asked<'_>) -> Vec<u8> {
    use galeed_chain::rpc::Ended;
    let ms = |d: std::time::Duration| Value::Int(u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let mut row: Vec<(&str, Value)> = vec![
        ("at", ms(a.at.duration_since(std::time::UNIX_EPOCH).unwrap_or_default())),
        ("pid", Value::Int(u64::from(std::process::id()))),
        ("node", Value::Str(hexform::encode(&galeed::cryptox::sha256(a.place.as_bytes())).trim_start_matches("0x").to_string())),
        ("method", Value::Str(a.method.to_string())),
        ("from", galeed_chain::form::own(a.from.clone())),
        ("to", galeed_chain::form::own(a.to.clone())),
        ("ms", ms(a.took)),
        ("lane", Value::Str(a.lane.word().to_string())),
    ];
    if !a.methods.is_empty() {
        let mut methods: Vec<&str> = a.methods.to_vec();
        methods.sort_unstable();
        methods.dedup();
        row.push(("batch", Value::Int(a.methods.len() as u64)));
        row.push(("methods", Value::Arr(methods.into_iter().map(|m| Value::Str(m.to_string())).collect())));
    }
    let (word, extra): (&str, Vec<(&str, Value)>) = match &a.ended {
        Ended::Answered { logs, bytes } => ("answered", vec![("logs", logs.map_or(Value::Null, |n| Value::Int(n as u64))), ("bytes", Value::Int(*bytes as u64))]),
        Ended::Rejected(words) => ("rejected", vec![("words", Value::Str((*words).to_string()))]),
        Ended::Deadline => ("deadline", Vec::new()),
        Ended::Closed => ("closed", Vec::new()),
        Ended::Status(code) => ("status", vec![("status", Value::Int(u64::from(*code)))]),
        Ended::Broke("other") if galeed_chain::endpoints::stopped() => ("held-back", Vec::new()),
        Ended::Broke(kind) => ("broke", vec![("kind", Value::Str((*kind).to_string()))]),
        Ended::Unserved => ("unserved", Vec::new()),
        Ended::Contradiction => ("contradiction", Vec::new()),
    };
    row.push(("ended", Value::Str(word.to_string())));
    row.extend(extra);
    let mut line = json::canonical_text(&Value::Obj(row.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).into_bytes();
    line.push(b'\n');
    line
}

impl Endpoint for Said {
    fn call(&mut self, method: &str, params: &galeed_chain::json::Value) -> Result<W, Trouble> {
        let out = self.inner.call(method, params);
        self.said(method, out)
    }
    fn call_within(&mut self, method: &str, params: &galeed_chain::json::Value, within: std::time::Duration) -> Result<W, Trouble> {
        let out = self.inner.call_within(method, params, within);
        self.said(method, out)
    }
    fn call_batch(&mut self, asks: &[galeed_chain::rpc::Ask<'_>]) -> Option<Result<galeed_chain::rpc::Batched, Trouble>> {
        let got = self.inner.call_batch(asks)?;
        match got {
            Ok(got) => Some(Ok(got)),
            Err(t) => Some(self.said(asks.first().map_or("", |(m, _)| *m), Err(t)).map(|_| Vec::new())),
        }
    }
    fn waits_out_limits(&self, method: &str) -> bool {
        self.inner.waits_out_limits(method)
    }
    fn asks_a_node(&self) -> bool {
        self.inner.asks_a_node()
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        self.inner.another().map(|inner| Box::new(Said { alias: self.alias.clone(), inner }) as Box<dyn Endpoint + Send>)
    }
    fn name(&self) -> String {
        self.alias.clone()
    }
    fn place(&self) -> String {
        self.inner.place()
    }
}

pub struct Net {
    pub wire: Nodes,
    pub rpcs: Vec<String>,
    record_to: Option<(std::ffi::OsString, Tape)>,
    sends_to: Option<std::ffi::OsString>,
    sends: RefCell<Vec<Value>>,
    start: Option<u64>,
    starts: BTreeMap<u64, u64>,
    _replayed: Option<galeed_chain::action::Opened>,
    took: RefCell<Option<String>>,
    data: Option<std::path::PathBuf>,
    reader: Option<String>,
    bare: Option<std::path::PathBuf>,
    opened: RefCell<BTreeMap<String, std::rc::Rc<crate::ledger::checked::Checked>>>,
    kits: Option<std::path::PathBuf>,
    kits_used: std::cell::Cell<usize>,
    picked: RefCell<Option<std::rc::Rc<dyn Fn(&str, Option<&[u8]>) -> bool>>>,
    untested: RefCell<Vec<galeed_scan::scan::Candidate>>,
    held: BTreeMap<u64, Vec<String>>,
    on_call: bool,
    _indexed: Option<galeed_chain::action::Opened>,
}

#[derive(Default)]
struct Passing(std::sync::Mutex<BTreeMap<String, Vec<u8>>>);

fn rooms() -> &'static Mutex<BTreeMap<std::ffi::OsString, std::sync::Arc<Passing>>> {
    static ROOMS: OnceLock<Mutex<BTreeMap<std::ffi::OsString, std::sync::Arc<Passing>>>> = OnceLock::new();
    ROOMS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn passing(file: &std::ffi::OsStr) -> std::sync::Arc<dyn galeed_chain::settled::Keep> {
    rooms().lock().unwrap_or_else(|e| e.into_inner()).entry(file.to_os_string()).or_default().clone()
}

impl galeed_chain::settled::Keep for Passing {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).get(part).cloned()
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), galeed_chain::settled::Unkept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(part.to_string(), plain.to_vec());
        Ok(())
    }
    fn parts(&self) -> Vec<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect()
    }
}

pub fn fund_to(need: u128) -> u128 {
    need.saturating_add(need.div_ceil(5))
}

impl Net {
    pub fn from(o: &Opts) -> Result<Net, Misuse> {
        let rpcs: Vec<String> = o.many(names::O_RPC).iter().map(|a| cmd::text(a).map(str::to_string)).collect::<Result<_, _>>()?;
        Net::from_rpcs(o, rpcs, Says::Index)
    }

    fn from_rpcs(o: &Opts, rpcs: Vec<String>, says: Says) -> Result<Net, Misuse> {
        galeed_chain::said::name_errors_by(galeed_venue::errors::name_of);
        if rpcs.is_empty() {
            return Err(Misuse::flag(names::O_RPC, crate::out::Said::Missing));
        }
        if rpcs.iter().enumerate().any(|(i, r)| rpcs[..i].iter().any(|x| endpoints::distinct_places([x.as_str(), r.as_str()]) < 2)) {
            return Err(Misuse::flag(names::O_RPC, crate::out::Said::SameEndpoint));
        }
        if o.get(names::O_RECORD).is_some() && o.get(names::O_REPLAY).is_some() {
            return Err(Misuse::flags(&[names::O_RECORD, names::O_REPLAY], crate::out::Said::RecordRealOnly));
        }
        let aliases: Vec<String> = (1..=rpcs.len()).map(names::endpoint_alias).collect();
        let replayed = o.get(names::O_REPLAY).or_else(|| o.get(names::O_RECORD)).map(|p| galeed_chain::action::open(galeed_chain::action::keeper().map(|_| passing(p))));
        let (wire, record_to) = match o.get(names::O_REPLAY) {
            Some(p) => {
                let w = galeed_chain::nodes::tape_of(&cmd::read(p)?).map_err(|u| tape_unread(p, u))?;
                let nodes = Nodes::replay(&p.to_string_lossy(), &w).map_err(|_| tape_unread(p, galeed_chain::nodes::TapeUnread::NotTape))?;
                galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
                (nodes, None)
            }
            None => {
                if let Some(r) = rpcs.iter().find(|r| galeed_chain::body::url_of(r).is_err()) {
                    return Err(Misuse::new(crate::codes::Reason::Args, crate::out::unechoed_endpoint(crate::cmd::place_of(r), r), address_words(r)));
                }
                galeed_chain::patience::set_waits(galeed_chain::nodes::call_replayed().then_some(std::time::Duration::ZERO));
                let (real, named, inherit) = (rpcs.clone(), aliases.clone(), !taped(o));
                let open = move |alias: &str| match named.iter().position(|a| a == alias) {
                    Some(i) => {
                        let place = endpoints::place_of(&real[i]);
                        let live = || galeed_chain::body::open(&real[i]).map(|inner| Box::new(Said { alias: alias.to_string(), inner }) as Box<dyn Endpoint + Send>);
                        let got = if inherit { galeed_chain::nodes::on_call_tape(&place, live).unwrap_or_else(live) } else { live() };
                        (place, got)
                    }
                    None => (alias.to_string(), Err(endpoints::address_trouble(alias))),
                };
                match o.get(names::O_RECORD) {
                    Some(path) => {
                        let tape = tapes().lock().unwrap_or_else(|e| e.into_inner()).entry(path.clone()).or_default().clone();
                        (Nodes::taping(tape.clone(), open), Some((path.clone(), tape)))
                    }
                    None => (Nodes::new(open), None),
                }
            }
        };
        let live = !taped(o) && o.get(names::O_REPLAY).is_none() && !galeed_chain::nodes::call_taped() && !galeed_chain::nodes::call_replayed();
        galeed_chain::phase::keep_heights(live.then(crate::landings::heights));
        let start = match o.get(names::O_START_BLOCK) {
            Some(v) => Some(cmd::int(v)?),
            None => None,
        };
        let (data, reader) = match acting_now() {
            Some((d, seat)) => (Some(d), Some(seat)),
            None => (if o.get(names::O_REPLAY).is_some() { None } else { o.get(names::O_DATA).map(|a| cmd::path(a)).transpose()? }, crate::keysource::acting(o)),
        };
        let bare = if o.get(names::O_REPLAY).is_some() || o.get(names::O_RECORD).is_some() { None } else { BARE.with(|b| b.borrow().clone()) };
        let kits = o.get(names::O_KITS).map(|a| kits_folder(a)).transpose()?;
        let indexed = index_logs(o, data.as_deref(), reader.as_deref(), says)?;
        Ok(Net { wire, rpcs: aliases, record_to, sends_to: o.get(names::O_SENDS_OUT).cloned(), sends: RefCell::new(Vec::new()), start, starts: BTreeMap::new(), _replayed: replayed, took: RefCell::new(None), data, reader, bare, opened: RefCell::new(BTreeMap::new()), kits, kits_used: std::cell::Cell::new(0), picked: RefCell::new(None), untested: RefCell::new(Vec::new()), held: BTreeMap::new(), on_call: !taped(o) && galeed_chain::nodes::call_taped(), _indexed: indexed })
    }

    pub fn kits_for(&self, root: &str) -> Vec<std::path::PathBuf> {
        let mut dirs: Vec<std::path::PathBuf> = self.kits.iter().cloned().collect();
        if self.taped_or_replayed() {
            return dirs;
        }
        if let Some(own) = self.data.as_ref().and_then(|d| galeed_store::places::papers_dir(d, &root.to_ascii_lowercase())).map(|p| p.join(galeed_store::places::fixed::KITS)) {
            if galeed_store::local::is_dir(&own) && !dirs.contains(&own) {
                dirs.push(own);
            }
        }
        dirs
    }

    pub(crate) fn taped_or_replayed(&self) -> bool {
        self.record_to.is_some() || self._replayed.is_some() || self.on_call
    }

    pub fn hand_kits(&mut self, dir: std::path::PathBuf) {
        self.kits = Some(dir);
    }

    pub fn kits_gave(&self, n: usize) {
        self.kits_used.set(self.kits_used.get() + n);
    }

    pub fn kits_used(&self) -> Option<usize> {
        self.kits.as_ref().map(|_| self.kits_used.get())
    }

    pub fn picking(&self, pick: Option<std::rc::Rc<dyn Fn(&str, Option<&[u8]>) -> bool>>) {
        *self.picked.borrow_mut() = pick;
        self.untested.borrow_mut().clear();
    }

    pub fn pick(&self) -> Option<std::rc::Rc<dyn Fn(&str, Option<&[u8]>) -> bool>> {
        self.picked.borrow().clone()
    }

    pub fn left_untested(&self, candidates: Vec<galeed_scan::scan::Candidate>) {
        *self.untested.borrow_mut() = candidates;
    }

    pub fn untested(&self) -> Vec<galeed_scan::scan::Candidate> {
        self.untested.borrow().clone()
    }

    pub fn record_for(&self, root: &str) -> Option<std::rc::Rc<crate::ledger::checked::Checked>> {
        if self.taped_or_replayed() {
            return None;
        }
        let machine = || {
            let machine = self.bare.as_ref()?;
            Some(self.opened.borrow_mut().entry(String::new()).or_insert_with(|| std::rc::Rc::new(crate::ledger::checked::Checked::in_machine(machine))).clone())
        };
        let Some(data) = self.data.as_ref() else { return machine() };
        match self.seat_in(data, root) {
            Some(seat) => Some(self.opened.borrow_mut().entry(seat.clone()).or_insert_with(|| std::rc::Rc::new(crate::ledger::checked::Checked::open(data, &seat))).clone()),
            None => machine(),
        }
    }

    pub fn kept_book(&self, chain: u64) -> Option<std::path::PathBuf> {
        if self.taped_or_replayed() {
            return None;
        }
        let data = self.data.as_ref()?;
        crate::v4::kept_book_path(data, &self.seat_in(data, "")?, chain)
    }

    fn seat_in(&self, data: &std::path::Path, root: &str) -> Option<String> {
        let held = |seat: &str| galeed_store::places::papers_dir(data, seat).is_some_and(|p| galeed_store::local::is_dir(&p));
        let root = root.to_ascii_lowercase();
        let only = || {
            let listed = galeed_store::local::seats(data).unwrap_or_else(|| {
                let at = data.join(galeed_store::places::IDENTITIES);
                galeed_store::local::list(&at).unwrap_or_default().into_iter().filter(|c| c.dir && !c.raw && hexform::is_hex20(&c.name)).map(|c| c.name).collect()
            });
            let mut seats = listed.into_iter().map(|s| s.to_ascii_lowercase()).filter(|s| held(s));
            match (seats.next(), seats.next()) {
                (Some(one), None) => Some(one),
                _ => None,
            }
        };
        if held(&root) { Some(root) } else { self.reader.clone().filter(|s| held(s)).or_else(only) }
    }

    pub fn of_rows(rows: &[Row]) -> Result<Net, Misuse> {
        Net::of_rows_with(rows, &[])
    }

    pub fn of_rows_with(rows: &[Row], indexes: &[String]) -> Result<Net, Misuse> {
        const SPEC: cmd::Spec = cmd::Spec { single: &[], multi: &[names::O_LOG_INDEX, names::O_RPC], dirs: &[], switches: &[] };
        let mut urls: Vec<&str> = Vec::new();
        for n in rows.iter().flat_map(|r| r.nodes.iter()) {
            if !urls.contains(&n.as_str()) {
                urls.push(n);
            }
        }
        let named = |flag: &str, x: &str| [std::ffi::OsString::from(format!("--{flag}")), std::ffi::OsString::from(x)];
        let args: Vec<std::ffi::OsString> = urls.iter().flat_map(|u| named(names::O_RPC, u)).chain(indexes.iter().flat_map(|x| named(names::O_LOG_INDEX, x))).collect();
        let rpcs = urls.iter().map(|u| u.to_string()).collect();
        let mut net = Net::from_rpcs(&Opts::parse(&args, &SPEC)?, rpcs, if indexes.is_empty() { Says::NodesAlone } else { Says::Index })?.started(rows);
        net.held = rows.iter().map(|r| (r.chain, r.nodes.iter().filter_map(|n| urls.iter().position(|u| u == n)).map(|i| names::endpoint_alias(i + 1)).collect())).collect();
        Ok(net)
    }

    pub fn over(o: &Opts, chain: u64) -> Result<Net, Misuse> {
        if !o.many(names::O_RPC).is_empty() {
            return Net::from(o);
        }
        match rows_over(o, chain)?.into_iter().find(|r| r.chain == chain) {
            Some(row) if taped(o) => Net::taped_rows(o, &[row]),
            Some(row) => Ok(Net::of_rows(&[row])?.carried(o)?),
            None => Net::from(o),
        }
    }

    pub fn wide(o: &Opts, chain: u64) -> Result<Net, Misuse> {
        let rows = rows_over(o, chain)?;
        match rows.len() {
            n if n > 1 && taped(o) => Net::taped_rows(o, &rows),
            n if n > 1 => Net::of_rows(&rows)?.carried(o),
            _ => Net::over(o, chain),
        }
    }

    fn taped_rows(o: &Opts, rows: &[Row]) -> Result<Net, Misuse> {
        if !galeed_chain::nodes::call_taped() {
            drop(tape_call_of(o)?);
        }
        let mut urls: Vec<String> = Vec::new();
        for n in rows.iter().flat_map(|r| r.nodes.iter()) {
            if !urls.contains(n) {
                urls.push(n.clone());
            }
        }
        let mut net = Net::from_rpcs(o, urls.clone(), Says::Index)?.started(rows);
        net.held = rows.iter().map(|r| (r.chain, r.nodes.iter().filter_map(|n| urls.iter().position(|u| u == n)).map(|i| names::endpoint_alias(i + 1)).collect())).collect();
        Ok(net)
    }

    fn carried(mut self, o: &Opts) -> Result<Net, Misuse> {
        let (data, reader) = match acting_now() {
            Some((d, seat)) => (Some(d), Some(seat)),
            None => (o.get(names::O_DATA).map(|a| cmd::path(a)).transpose()?, crate::keysource::acting(o)),
        };
        if let Some(opened) = index_logs(o, data.as_deref(), reader.as_deref(), Says::Index)? {
            self._indexed = Some(opened);
        }
        self.data = data;
        self.reader = reader;
        self.sends_to = o.get(names::O_SENDS_OUT).cloned();
        self.kits = o.get(names::O_KITS).map(|a| kits_folder(a)).transpose()?;
        Ok(self)
    }

    pub fn started(mut self, rows: &[Row]) -> Net {
        self.start = None;
        self.starts = rows.iter().filter_map(|r| r.start.filter(|n| *n > 0).map(|n| (r.chain, n))).collect();
        self
    }

    pub fn served(&self, chains: &[u64]) -> Vec<u64> {
        if chains.len() < 2 {
            return chains.to_vec();
        }
        let serving = consensus::chain_ids(&self.wire, &self.rpcs);
        chains.iter().copied().filter(|c| serving.iter().any(|(_, said)| said.is_some_and(|s| other_chain(*c, s).is_none()))).collect()
    }

    pub fn whose(&self, alias: &str) -> Option<(u64, String)> {
        let mut of = self.held.iter().filter(|(_, held)| held.iter().any(|a| a == alias)).map(|(c, _)| *c);
        let (chain, more) = (of.next()?, of.next());
        more.is_none().then(|| (chain, consensus::named_place(&self.wire.place(alias)).split_once("://").map_or_else(String::new, |(_, host)| host.to_string()))).filter(|(_, host)| !host.is_empty())
    }

    pub fn nodes_on(&self, chain: u64) -> usize {
        self.pool(chain).len()
    }

    fn pool(&self, chain: u64) -> Vec<String> {
        self.held.get(&chain).cloned().unwrap_or_else(|| self.rpcs.clone())
    }

    pub fn endpoints(&self, chains: &[u64]) -> Result<Endpoints, Misuse> {
        let serving: Vec<(String, Option<u64>)> = if chains.len() > 1 { consensus::chain_ids(&self.wire, &self.rpcs) } else { Vec::new() };
        if let [chain] = chains {
            for (alias, served) in consensus::chain_ids_for(&self.wire, &self.pool(*chain), Some(*chain)) {
                match served {
                    consensus::Served::Said(s) => {
                        if let Some((want, said)) = other_chain(*chain, s) {
                            self.wire.leave(&alias, consensus::wrong_chain(want, said));
                        }
                    }
                    consensus::Served::Pending => {}
                    consensus::Served::Silent(t) => {
                        if self.wire.left(&alias).is_none() && galeed_chain::oneread::passes_over(consensus::CHAIN_ID_METHOD, &t) {
                            self.wire.leave(&alias, t);
                        }
                    }
                }
            }
        }
        let rows: Vec<Value> = chains
            .iter()
            .map(|c| {
                let nodes: Vec<Value> = if serving.is_empty() || self.held.get(c).is_some_and(|h| serving.iter().filter(|(r, _)| h.contains(r)).all(|(_, said)| said.is_none())) {
                    self.pool(*c).iter().map(|r| cmd::s(r)).collect()
                } else {
                    serving.iter().filter(|(r, said)| said.is_some_and(|s| other_chain(*c, s).is_none()) && self.held.get(c).is_none_or(|h| h.contains(r))).map(|(r, _)| cmd::s(r)).collect()
                };
                let mut row = vec![(endpoints::KEY_CHAIN_ID.to_string(), Value::Int(*c)), (endpoints::KEY_ENDPOINTS.to_string(), Value::Arr(nodes))];
                if let Some(n) = self.starts.get(c).copied().or(self.start) {
                    row.push((endpoints::KEY_START_BLOCK.to_string(), Value::Int(n)));
                }
                Value::Obj(row)
            })
            .collect();
        let config = Value::Obj(vec![
            (endpoints::KEY_CHAINS.to_string(), Value::Arr(rows)),
            (endpoints::KEY_FORMAT.to_string(), Value::Int(endpoints::FORMAT_VERSION)),
        ]);
        Endpoints::from_json(&cmd::canon(&config)?).map_err(|_| Misuse::flag(names::O_RPC, crate::out::Said::EndpointTable))
    }

    pub fn read_value(&self, eps: &Endpoints, chain: u64, method: &str, params: Value, weakest: &mut &'static str) -> Result<Value, Value> {
        taken(load_bearing(&self.wire, eps, chain, method, &params), weakest)
    }

    pub fn estimate(&self, eps: &Endpoints, chain: u64, call: Value, weakest: &mut &'static str) -> Result<u64, Value> {
        self.estimate_over(eps, chain, call, None, weakest)
    }

    pub fn estimate_over(&self, eps: &Endpoints, chain: u64, call: Value, over: Option<&Value>, weakest: &mut &'static str) -> Result<u64, Value> {
        let single = std::cell::Cell::new(false);
        let head = || consensus::head_block(&self.wire, eps, chain).map(|(h, r)| {
            single.set(single.get() || !r.green());
            h
        }).map_err(consensus::NoHead::reading);
        let ask = |params: &Value| {
            let params = match (params, over) {
                (Value::Arr(p), Some(o)) => Value::Arr(p.iter().cloned().chain(std::iter::once(o.clone())).collect()),
                _ => params.clone(),
            };
            let r = load_bearing(&self.wire, eps, chain, names::M_ESTIMATE_GAS, &params);
            match (r.agreed_value(), r.single_source_value()) {
                (Some(v), _) => Ok(v.clone()),
                (None, Some(v)) => {
                    single.set(true);
                    Ok(v.clone())
                }
                _ => Err(r),
            }
        };
        let about_the_call = |r: &Reading| errors_of(r).iter().any(|e| e.trouble().is_some_and(galeed_chain::said::refuses_the_call));
        let got = settle::estimate_gas(head, ask, call, |r| !about_the_call(r));
        if single.get() {
            *weakest = SOURCING_SINGLE;
        }
        match got {
            Ok(n) => gas_limit(n).map(|_| n),
            Err(NoGas::Refused(r)) => match errors_of(&r).iter().find_map(galeed_chain::errors::reverted) {
                Some((data, said)) => Err(cmd::refused(crate::codes::Reason::EstimateRevert, vec![(names::K_DATA, cmd::s(&data)), (names::K_SAID, said.map_or(Value::Null, Value::Str))])),
                None => Err(cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, r.face())])),
            },
            Err(NoGas::Network(r)) => Err(cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, r.face())])),
            Err(NoGas::NotText(v)) => Err(cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, galeed_chain::form::own(v))])),
            Err(NoGas::Unreadable(s)) => Err(cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, Value::Str(s))])),
            Err(NoGas::OverCap(n)) => Err(over_cap(n)),
        }
    }

    pub fn next_nonce(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], weakest: &mut &'static str) -> Result<u64, Value> {
        nonce::next_through(&self.wire, eps, chain, sender, &sent_and_queued(), || {
            let nonce = self.read_value(eps, chain, names::M_NONCE, settle::nonce_params(sender), weakest)?;
            nonce.as_str().and_then(hex_quantity).ok_or_else(|| cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, nonce.clone())]))
        })
    }

    pub fn no_gap(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], nonce: u64) -> Result<(), Value> {
        nonce::gap_through(&self.wire, eps, chain, sender, &sent_and_queued(), nonce).map_or(Ok(()), |gap| Err(gap_refused(gap)))
    }

    #[allow(clippy::too_many_arguments)]
    fn priced(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], to: &[u8; 20], value: u128, data: &[u8], weakest: &mut &'static str) -> Result<Fees, Value> {
        let fees = self.fees_told(eps, chain);
        let estimate = self.estimate(eps, chain, valued_call(sender, to, value, data), weakest)?;
        Ok(send::with_estimate(fees, estimate))
    }

    fn fees_told(&self, eps: &Endpoints, chain: u64) -> Fees {
        let read = settle::fee_reading(&self.wire, eps, chain);
        if !read.fees.from_chain {
            crate::out::tell(&format!("{}: {}", names::BINARY, FEE_FALLBACK_SAID));
        }
        read.fees
    }

    pub fn clearing_fees(&self, eps: &Endpoints, chain: u64, key: &Privkey, weakest: &mut &'static str) -> Result<Fees, Value> {
        use galeed_chain::delegation::{Clear, CLEAR_GAS};
        let me = key.address();
        let fees = self.fees_told(eps, chain);
        let nonce = self.next_nonce(eps, chain, &me, weakest)?;
        let call = Clear { chain_id: chain, nonce, max_priority_fee: fees.priority, max_fee: fees.max_fee, gas: CLEAR_GAS }.estimate_call(key).ok_or_else(unsignable)?;
        let limit = self.estimate(eps, chain, call, weakest).ok().map(send::limit_for).filter(|limit| *limit >= CLEAR_GAS);
        if limit.is_none() {
            crate::out::tell(&format!("{}: {}", names::BINARY, CLEAR_FALLBACK_SAID));
        }
        let fees = Fees { gas_limit: limit.unwrap_or(CLEAR_GAS), ..fees };
        Ok(fees.with_data(self.data_fee(eps, chain, &fees.draft(chain, me, 0, &[]), weakest)?))
    }

    pub fn plan_fees(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], to: &[u8; 20], data: &[u8], weakest: &mut &'static str) -> Result<Fees, Value> {
        self.plan_fees_valued(eps, chain, sender, to, 0, data, weakest)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn plan_fees_valued(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], to: &[u8; 20], value: u128, data: &[u8], weakest: &mut &'static str) -> Result<Fees, Value> {
        let fees = self.priced(eps, chain, sender, to, value, data, weakest)?;
        Ok(fees.with_data(self.data_fee(eps, chain, &fees.draft(chain, *to, value, data), weakest)?))
    }

    pub fn planned_gas(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], to: &[u8; 20], data: &[u8], weakest: &mut &'static str) -> Result<u64, Value> {
        self.priced(eps, chain, sender, to, 0, data, weakest).map(|f| f.gas_limit)
    }

    pub fn data_fee(&self, eps: &Endpoints, chain: u64, tx: &send::Unsigned, weakest: &mut &'static str) -> Result<u128, Value> {
        let shape = |_: &str, v: &Value| cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, v.clone())]);
        settle::data_fee(tx, &mut |method, params| self.read_value(eps, chain, method, params.clone(), weakest), &shape)
    }


    pub fn plan_later(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], gas: u64, weakest: &mut &'static str) -> Result<tx::Plan, Value> {
        let nonce = self.next_nonce(eps, chain, sender, weakest)?;
        let fees = settle::fee_reading(&self.wire, eps, chain).fees;
        Ok(tx::Plan { chain_id: chain, nonce, gas_limit: gas, max_fee: fees.max_fee.saturating_mul(2), max_priority: fees.priority })
    }

    pub fn send_asks(&self, chain: u64, head: u64, sender: &[u8; 20], to: &[u8; 20], data: &[u8], key_code: bool) -> Vec<galeed_chain::proved::Ask> {
        self.send_asks_valued(chain, head, sender, to, 0, data, key_code)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn send_asks_valued(&self, chain: u64, head: u64, sender: &[u8; 20], to: &[u8; 20], value: u128, data: &[u8], key_code: bool) -> Vec<galeed_chain::proved::Ask> {
        let tag = consensus::block_tag(head);
        let mut asks = vec![
            (names::M_NONCE.to_string(), settle::nonce_params(sender)),
            (names::M_NONCE.to_string(), Value::Arr(vec![Value::Str(hexform::encode(sender)), Value::Str(settle::LATEST.into())])),
            (settle::BLOCK_METHOD.to_string(), Value::Arr(vec![tag, Value::Bool(false)])),
            (settle::FEE_HISTORY_METHOD.to_string(), settle::tip_params(head)),
            (names::M_ESTIMATE_GAS.to_string(), Value::Arr(vec![valued_call(sender, to, value, data), Value::Str(format!("0x{head:x}"))])),
            (settle::BALANCE_METHOD.to_string(), galeed_chain::phase::pinned(chain, &Value::Arr(vec![Value::Str(hexform::encode(sender)), Value::Str(settle::LATEST.into())]))),
            oracle_ask(chain),
        ];
        if key_code {
            asks.push((galeed_chain::delegation::CODE_METHOD.to_string(), galeed_chain::delegation::code_params(sender)));
        }
        asks
    }

    pub fn ask_layer(&self, eps: &Endpoints, chain: u64, asks: &[galeed_chain::proved::Ask]) {
        self.wire.ask_layer(eps.of(chain), asks);
    }

    pub fn funds(&self, eps: &Endpoints, chain: u64, sender: &str, need: u128) -> Result<(), Value> {
        match settle::balance_first(&self.wire, eps, chain, sender) {
            Ok(have) if have >= need => Ok(()),
            Ok(have) => Err(cmd::refused(crate::codes::Reason::Funds, vec![(names::K_HAVE, cmd::s(&have.to_string())), (names::K_NEED, cmd::s(&need.to_string())), (names::K_FUND_TO, cmd::s(&fund_to(need).to_string())), (names::K_CHAIN, Value::Int(chain))])),
            Err(errors) => Err(balance_unread(errors)),
        }
    }

    pub fn broadcast(&self, eps: &Endpoints, chain: u64, raw_hex: &str, nonce: u64, to: &[u8; 20]) -> Result<(), Value> {
        self.handed(eps, chain, raw_hex, nonce, to).map_err(|(face, _)| face)
    }

    fn handed(&self, eps: &Endpoints, chain: u64, raw_hex: &str, nonce: u64, to: &[u8; 20]) -> Result<(), (Value, bool)> {
        galeed_chain::phase::sent();
        let bytes = galeed_anchor::codehash::hex_bytes(raw_hex).unwrap_or_default();
        let hash = galeed::cryptox::keccak256(&bytes);
        let hash_hex = hexform::encode(&hash);
        let waits: Vec<std::time::Duration> = std::iter::once(std::time::Duration::ZERO).chain(galeed_chain::said::RATE_BACKOFF.iter().map(|d| galeed_chain::patience::waited(*d))).collect();
        let mut troubles: Vec<galeed_chain::errors::ChainError> = Vec::new();
        let (mut taken, mut stopped, mut handed) = (false, false, false);
        *self.took.borrow_mut() = None;
        'places: for alias in eps.of(chain) {
            for w in &waits {
                if !w.is_zero() {
                    std::thread::sleep(*w);
                }
                let sent = match self.wire.left(alias) {
                    Some(t) => Err(t),
                    None => galeed_chain::send::submit(&mut self.wire.node(alias), &bytes, &hash),
                };
                match sent {
                    Ok(()) => {
                        taken = true;
                        *self.took.borrow_mut() = Some(alias.clone());
                        break 'places;
                    }
                    Err(t) => {
                        if settle::already_taken(&t) && settle::tx_seen(&self.wire, eps, chain, &hash_hex) != settle::Seen::NotHeld {
                            taken = true;
                            *self.took.borrow_mut() = Some(alias.clone());
                            break 'places;
                        }
                        troubles.push(settle::refused_broadcast(alias, t.clone()));
                        match settle::next_after(&t) {
                            Next::Retry => {}
                            Next::NextEndpoint => {
                                handed = true;
                                continue 'places;
                            }
                            Next::Stop => {
                                stopped = true;
                                break 'places;
                            }
                        }
                    }
                }
            }
        }
        if !taken && handed {
            let seen = settle::tx_seen(&self.wire, eps, chain, &hash_hex);
            taken = seen == settle::Seen::Held || (seen == settle::Seen::Unread && !stopped);
        }
        let row = cmd::obj(vec![
            (names::T_ACCEPTED, Value::Bool(taken)),
            (names::T_KECCAK, cmd::s(&hash_hex)),
            (names::T_NONCE, Value::Int(nonce)),
            (names::T_RAW, cmd::s(raw_hex)),
            (names::T_TO, cmd::s(&hexform::encode(to))),
        ]);
        self.sends.borrow_mut().push(row.clone());
        if let Some(out) = &self.sends_to {
            if let Err(m) = cmd::trace_send(out, row) {
                let (first, second) = m.lines();
                crate::out::tell(&format!("{first}\n{second}"));
            }
        }
        if taken {
            return Ok(());
        }
        Err((cmd::refused(crate::codes::Reason::Send, vec![(names::K_SEND, Value::Arr(troubles.iter().map(galeed_chain::errors::ChainError::face).collect()))]), stopped))
    }

    pub fn receipt(&self, eps: &Endpoints, chain: u64, tx_hex: &str) -> Result<Value, Value> {
        let hashes = [tx_hex.to_ascii_lowercase()];
        match settle::confirm(&self.wire, eps, chain, &hashes, receipt_wait(), &receipt_backoff(), self.took.borrow().as_deref()) {
            (Confirm::Included { status, block_number }, Some(h)) => Ok(self.receipt_value(eps, chain, &h, status, block_number)),
            _ => Err(cmd::refused(crate::codes::Reason::Receipt, vec![(names::K_TX_HASH, cmd::s(tx_hex))])),
        }
    }

    fn receipt_value(&self, eps: &Endpoints, chain: u64, hash: &str, status: u64, block: u64) -> Value {
        let _ = consensus::head_block(&self.wire, eps, chain);
        let r = load_bearing(&self.wire, eps, chain, settle::RECEIPT_METHOD, &Value::Arr(vec![cmd::s(hash)]));
        r.agreed_value().or(r.single_source_value()).filter(|v| **v != Value::Null).cloned().unwrap_or_else(|| {
            Value::Obj(vec![(names::RECEIPT_BLOCK.to_string(), cmd::s(&format!("0x{block:x}"))), (names::RECEIPT_STATUS.to_string(), cmd::s(&format!("0x{status:x}")))])
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hand_kept(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], call: &tx::Call, fees: Fees, nonce: u64, raw_hex: &str) -> Result<Value, Value> {
        let hash = settle::raw_hash(raw_hex);
        let f = InFlight { call: call.clone(), chain, sender: hexform::encode(sender), nonce, fees, hashes: vec![hash.clone()], rest: Vec::new() };
        self.first_handed(eps, &f, raw_hex)?;
        let receipt = self.receipt(eps, chain, &hash)?;
        f.landed(&hash);
        Ok(receipt)
    }


    fn first_handed(&self, eps: &Endpoints, f: &InFlight, raw_hex: &str) -> Result<(), Value> {
        let signer = hexform::decode(&f.sender).and_then(|b| <[u8; 20]>::try_from(b).ok()).unwrap_or([0; 20]);
        let stood = put_in_flight(f)?;
        self.broadcast(eps, f.chain, raw_hex, f.nonce, &f.call.to_and_data(&signer).0).inspect_err(|_| take_back(f, &stood))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn settle(&self, eps: &Endpoints, chain: u64, key: &Privkey, plan: &tx::Plan, fees: Fees, call: &tx::Call, first_raw: &str) -> Result<(String, Value), Value> {
        if let Some(waited) = self.see_one_held(eps, chain, &key.address(), |c| c == call, || Some(plan.nonce)) {
            return waited;
        }
        self.settle_noted(eps, chain, key, plan, Priced { fees, rest: false }, call, first_raw, &|_| Ok(())).map(|(hash, _, receipt)| (hash, receipt))
    }

    fn sent_before(&self, eps: &Endpoints, chain: u64, sender: &str, pick: &dyn Fn(&InFlight) -> bool, next: impl FnOnce() -> Option<u64>) -> Option<(InFlight, Before)> {
        let f = find_in_flight(chain, sender, pick)?;
        if let (Confirm::Included { status, block_number }, Some(hash)) = settle::confirm(&self.wire, eps, chain, &f.hashes, std::time::Duration::ZERO, &[], None) {
            return Some((f, Before::Landed { hash, status, block: block_number }));
        }
        if next() == Some(f.nonce) && f.hashes.iter().all(|h| settle::said_unknown(&self.wire, eps, chain, h)) {
            return Some((f, Before::NeverTaken));
        }
        if f.offer(&self.wire, eps) == Offer::Void {
            drop_in_flight(&f);
            return None;
        }
        Some((f, Before::Out))
    }


    pub fn landed_before(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], to: &[u8; 20], value: Option<u128>) -> Option<(String, Value)> {
        let same = |f: &InFlight| f.call.goes_to(to) && value.map_or(!f.rest.is_empty(), |v| f.rest.is_empty() && f.call.value() == v);
        match self.sent_before(eps, chain, &hexform::encode(sender), &same, || None)? {
            (f, Before::Landed { hash, status, block }) => {
                f.landed(&hash);
                let receipt = self.receipt_value(eps, chain, &hash, status, block);
                Some((hash, receipt))
            }
            _ => None,
        }
    }

    fn see_one_held(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], same: impl Fn(&tx::Call) -> bool, next: impl FnOnce() -> Option<u64>) -> Option<Result<(String, Value), Value>> {
        match self.sent_before(eps, chain, &hexform::encode(sender), &|f| same(&f.call), next)? {
            (f, Before::Landed { hash, .. }) => {
                f.landed(&hash);
                None
            }
            (_, Before::NeverTaken) => None,
            (f, Before::Out) => Some(self.see_through(eps, &f, &[]).map(|(hash, _, receipt)| (hash, receipt))),
        }
    }

    pub fn see_venue_call(&self, eps: &Endpoints, chain: u64, sender: &str, venue: &[u8; 20], head: &[u8]) -> Result<(), Value> {
        let same = |c: &tx::Call| matches!(c, tx::Call::Venue { venue: v, data } if v == venue && data.starts_with(head));
        let Some(sender) = hexform::decode(sender).and_then(|b| <[u8; 20]>::try_from(b).ok()) else { return Ok(()) };
        let next = || {
            let mut weakest = consensus::SOURCING_AGREED;
            self.next_nonce(eps, chain, &sender, &mut weakest).ok()
        };
        self.see_one_held(eps, chain, &sender, same, next).map_or(Ok(()), |r| r.map(|_| ()))
    }

    #[allow(clippy::too_many_arguments)]
    fn settle_noted(&self, eps: &Endpoints, chain: u64, key: &Privkey, plan: &tx::Plan, Priced { fees, rest }: Priced, call: &tx::Call, first_raw: &str, note: &dyn Fn(&str) -> Result<(), Value>) -> Result<(String, String, Value), Value> {
        if let Some(refused) = in_flight_unplaced() {
            return Err(refused);
        }
        let sender = hexform::encode(&key.address());
        self.funds(eps, chain, &sender, fees.cap_wei().saturating_add(call.value()))?;
        let f = InFlight { call: call.clone(), chain, sender, nonce: plan.nonce, fees, hashes: vec![settle::raw_hash(first_raw)], rest: if rest { vec![call.value()] } else { Vec::new() } };
        self.first_handed(eps, &f, first_raw)?;
        note(&settle::raw_hash(first_raw))?;
        self.see_through(eps, &f, &[first_raw.to_string()])
    }

    fn see_through(&self, eps: &Endpoints, f: &InFlight, raws: &[String]) -> Result<(String, String, Value), Value> {
        let last = f.hashes.last().cloned().unwrap_or_default();
        match settle::confirm(&self.wire, eps, f.chain, &f.hashes, receipt_wait(), &receipt_backoff(), self.took.borrow().as_deref()) {
            (Confirm::Included { status, block_number }, Some(h)) => {
                f.landed(&h);
                let raw = raws.iter().find(|r| settle::raw_hash(r).eq_ignore_ascii_case(&h)).cloned().unwrap_or_default();
                Ok((h.clone(), raw, self.receipt_value(eps, f.chain, &h, status, block_number)))
            }
            (Confirm::Included { .. }, None) | (Confirm::NotYet, _) => Err(self.stuck(eps, f)),
            (Confirm::Split { has, not_yet }, _) => Err(cmd::refused(crate::codes::Reason::Receipt,
                vec![(names::K_SPLIT, cmd::obj(vec![(names::K_HAS, strs(&has)), (names::K_NOT_YET, strs(&not_yet))])), (names::K_TX_HASH, cmd::s(&last))],
            )),
            (Confirm::Unreachable(_), _) => Err(cmd::refused(crate::codes::Reason::Receipt, vec![(names::K_TX_HASH, cmd::s(&last))])),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn send_rest(&self, eps: &Endpoints, chain: u64, key: &Privkey, to: &[u8; 20], value: u128, fees: Fees, weakest: &mut &'static str, handed: &mut dyn FnMut(&Rested)) -> Result<(Rested, Value), Value> {
        let sender = key.address();
        let of_rest = |f: &InFlight| !f.rest.is_empty() && f.call.goes_to(to);
        let rested = |tx: &str, f: Option<&InFlight>| Rested {
            tx: tx.to_ascii_lowercase(),
            value: f.and_then(|f| f.rest_of(tx)).unwrap_or(value),
            kept_back: f.map_or(fees, |f| f.fees).emptying().cap_wei(),
        };
        let earlier = match self.sent_before(eps, chain, &hexform::encode(&sender), &of_rest, || self.next_nonce(eps, chain, &sender, weakest).ok()) {
            Some((f, Before::Landed { hash, .. })) => {
                f.landed(&hash);
                None
            }
            Some((f, Before::NeverTaken)) => Some(f),
            Some((f, Before::Out)) if self.strands(eps, &f, fees.data) => Some(f),
            Some((f, Before::Out)) => {
                let (tx, _, receipt) = self.see_through(eps, &f, &[])?;
                return Ok((rested(&tx, Some(&f)), receipt));
            }
            None => None,
        };
        if let Some(f) = earlier {
            let raised = Fees { gas_limit: fees.gas_limit, ..send::replacing(f.fees, fees) };
            let mut told = None;
            let (signed, receipt) = self.replaced(eps, key, &f, raised, &mut |r| {
                told = Some(r.clone());
                handed(r);
            })?;
            let tx = hexform::encode(&signed.tx_hash);
            return Ok((told.filter(|r| r.tx == tx).unwrap_or_else(|| rested(&tx, Some(&f))), receipt));
        }
        if let Some(refused) = in_flight_unplaced() {
            return Err(refused);
        }
        let nonce = self.next_nonce(eps, chain, &sender, weakest)?;
        let call = tx::Call::WithValue { to: *to, value, data: Vec::new() };
        let raw = tx::sign_and_encode(key, &plan_of(chain, nonce, &fees), &call).ok_or_else(unsignable)?.raw_hex();
        let f = InFlight { call, chain, sender: hexform::encode(&sender), nonce, fees, hashes: vec![settle::raw_hash(&raw)], rest: vec![value] };
        self.first_handed(eps, &f, &raw)?;
        handed(&rested(&f.hashes[0], None));
        let (tx, _, receipt) = self.see_through(eps, &f, &[raw])?;
        Ok((rested(&tx, None), receipt))
    }

    fn strands(&self, eps: &Endpoints, f: &InFlight, data: u128) -> bool {
        let Some(value) = f.rest.last() else { return false };
        let owed = f.fees.with_data(data).cap_wei().saturating_add(*value);
        settle::balance_first(&self.wire, eps, f.chain, &f.sender).is_ok_and(|have| have >= *value && owed > have)
    }

    pub fn rest_stranded(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], tx: &str, data: u128) -> bool {
        find_in_flight(chain, &hexform::encode(sender), |f| f.hashes.iter().any(|h| h.eq_ignore_ascii_case(tx))).is_some_and(|f| self.strands(eps, &f, data))
    }

    fn offered(&self, eps: &Endpoints, f: &InFlight) -> Offer {
        let offer = f.offer(&self.wire, eps);
        if f.rest.is_empty() {
            return offer;
        }
        match offer {
            Offer::Again { fees, base_now } => Offer::Again { fees: send::replacing(f.fees, fees), base_now },
            Offer::NotAbove { base_now } => {
                let (to, input) = f.call.to_and_data(&hexform::decode(&f.sender).and_then(|b| <[u8; 20]>::try_from(b).ok()).unwrap_or_default());
                match settle::data_fee_of(&self.wire, eps, f.chain, &f.fees.draft(f.chain, to, f.call.value(), &input)) {
                    Some(data) if self.strands(eps, f, data) => Offer::Resend { fees: send::replacing(f.fees, settle::fee_reading(&self.wire, eps, f.chain).fees).with_data(data), base_now },
                    _ => offer,
                }
            }
            offer => offer,
        }
    }

    fn stuck(&self, eps: &Endpoints, f: &InFlight) -> Value {
        let offer = self.offered(eps, f);
        let reason = if offer == Offer::Void {
            drop_in_flight(f);
            crate::codes::Reason::TxVoid
        } else {
            crate::codes::Reason::Receipt
        };
        cmd::refused(reason, vec![(names::K_RESEND, offer_face(&offer)), (names::K_TX_HASH, cmd::s(f.hashes.last().map_or("", String::as_str)))])
    }

    pub fn check_stuck(&self, eps: &Endpoints, chain: u64, sender: &str, tx: &str) -> Value {
        let Some(f) = find_in_flight(chain, sender, |f| f.hashes.last().is_some_and(|h| h.eq_ignore_ascii_case(tx))) else {
            return cmd::refused(crate::codes::Reason::NoResend, vec![(names::K_TX_HASH, cmd::s(tx))]);
        };
        match settle::confirm(&self.wire, eps, chain, &f.hashes, std::time::Duration::ZERO, &[], None) {
            (Confirm::Included { status, block_number }, Some(h)) => {
                f.landed(&h);
                let receipt = self.receipt_value(eps, chain, &h, status, block_number);
                let judged = landed(Some(&receipt));
                let face = cmd::obj(vec![(names::K_OK, Value::Bool(judged.is_ok())), (names::K_STATUS, judged.clone().unwrap_or_else(|(_, s)| s)), (names::K_TX_HASH, cmd::s(&h))]);
                match judged {
                    Ok(_) => face,
                    Err((why, _)) => cmd::refused_as(face, why),
                }
            }
            _ => self.stuck(eps, &f),
        }
    }

    pub fn send_layer(&self, eps: &Endpoints, chain: u64, sender: &[u8; 20], call: &tx::Call, codes: &[[u8; 20]]) {
        let (to, data) = call.to_and_data(sender);
        if let Ok((head, _)) = consensus::head_block(&self.wire, eps, chain) {
            let mut asks = self.send_asks_valued(chain, head, sender, &to, call.value(), &data, false);
            if matches!(call, tx::Call::Publish { .. } | tx::Call::SetStatus { .. }) {
                asks.extend(crate::v4::current_asks(chain, head, &[hexform::encode(sender)]));
            }
            asks.extend(codes.iter().map(|c| galeed_venue::deployment::code_ask(&hexform::encode(c), head)));
            self.ask_layer(eps, chain, &asks);
        }
    }

    pub fn send_call(&self, eps: &Endpoints, chain: u64, key: &Privkey, call: &tx::Call, weakest: &mut &'static str) -> Result<(tx::Signed, Value), Value> {
        self.send_call_noted(eps, chain, key, call, None, &|_| Ok(()), weakest)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn send_call_noted(&self, eps: &Endpoints, chain: u64, key: &Privkey, call: &tx::Call, priced: Option<Priced>, note: &dyn Fn(&str) -> Result<(), Value>, weakest: &mut &'static str) -> Result<(tx::Signed, Value), Value> {
        let declared = eps.kept_on(chain, |n| consensus::line_of(&self.wire.place(n)).is_none_or(|l| l.fits()));
        let eps = &declared;
        let sender = key.address();
        let waited = |hash: String, receipt: Value| {
            let tx_hash = hexform::decode_digits(hash.trim_start_matches("0x").as_bytes()).and_then(|b| <[u8; 32]>::try_from(b).ok()).unwrap_or_default();
            Ok((tx::Signed { raw: Vec::new(), tx_hash, sender, kind: call.kind() }, receipt))
        };
        let noted = |f: &InFlight| f.hashes.last().map_or(Ok(()), |last| note(last));
        let number = match self.sent_before(eps, chain, &hexform::encode(&sender), &|f| f.call == *call, || self.next_nonce(eps, chain, &sender, weakest).ok()) {
            Some((f, Before::Landed { hash, .. })) if matches!(call, tx::Call::SetStatus { .. }) && self.next_nonce(eps, chain, &sender, weakest).is_ok_and(|n| n > f.nonce + 1) => {
                f.landed(&hash);
                None
            }
            Some((f, Before::Landed { hash, status, block })) => {
                noted(&f)?;
                f.landed(&hash);
                let receipt = self.receipt_value(eps, chain, &hash, status, block);
                return waited(hash, receipt);
            }
            Some((f, Before::Out)) => {
                noted(&f)?;
                let (hash, _, receipt) = self.see_through(eps, &f, &[])?;
                return waited(hash, receipt);
            }
            Some((f, Before::NeverTaken)) => Some(f.nonce),
            None => None,
        };
        let (to, data) = call.to_and_data(&sender);
        self.send_layer(eps, chain, &sender, call, &[]);
        if matches!(call, tx::Call::Publish { .. } | tx::Call::SetStatus { .. }) {
            crate::v4::still_current(self, eps, chain, &hexform::encode(&sender))?;
        }
        let priced = match priced {
            Some(priced) => priced,
            None => Priced { fees: self.plan_fees_valued(eps, chain, &sender, &to, call.value(), &data, weakest)?, rest: false },
        };
        let nonce = number.map_or_else(|| self.next_nonce(eps, chain, &sender, weakest), Ok)?;
        let plan = plan_of(chain, nonce, &priced.fees);
        let signed = tx::sign_and_encode(key, &plan, call).ok_or_else(unsignable)?;
        let (_, raw, receipt) = self.settle_noted(eps, chain, key, &plan, priced, call, &signed.raw_hex(), note)?;
        let landed = if raw == signed.raw_hex() {
            signed
        } else {
            let bytes = galeed_anchor::codehash::hex_bytes(&raw).unwrap_or_default();
            tx::Signed { tx_hash: galeed::cryptox::keccak256(&bytes), raw: bytes, ..signed }
        };
        Ok((landed, receipt))
    }

    pub fn key_code(&self, eps: &Endpoints, chain: u64, from: &[u8; 20]) -> Result<(), galeed_chain::delegation::Refusal> {
        let from = *from;
        let answers: Vec<(String, Result<Value, galeed_chain::rpc::Trouble>)> = galeed_chain::endpoints::until_enough(
            self.wire.channels(eps.of(chain)),
            move |(name, mut ep)| (name, galeed_chain::delegation::ask(ep.as_mut(), &from).1),
            || (String::new(), Err(galeed_chain::rpc::Trouble::Transport(galeed_chain::rpc::Broke::Short))),
            galeed_chain::endpoints::every,
            |_| false,
        )
        .into_iter()
        .flatten()
        .collect();
        galeed_chain::delegation::may_send(&answers)
    }

    pub fn key_gate(&self, eps: &Endpoints, chain: u64, from: &[u8; 20]) -> Result<(), Value> {
        self.key_code(eps, chain, from).map_err(|r| key_refusal(&r))
    }

    pub fn resend(&self, eps: &Endpoints, chain: u64, key: &Privkey, tx_hex: &str, cap: u128) -> Result<(tx::Signed, Value), Value> {
        let sender = key.address();
        let sender_hex = hexform::encode(&sender);
        let Some(f) = find_in_flight(chain, &sender_hex, |f| f.hashes.last().is_some_and(|h| h.eq_ignore_ascii_case(tx_hex))) else {
            return Err(cmd::refused(crate::codes::Reason::NoResend, vec![(names::K_TX_HASH, cmd::s(tx_hex))]));
        };
        if let Ok((head, _)) = consensus::head_block(&self.wire, eps, chain) {
            let mut asks = vec![
                (galeed_chain::delegation::CODE_METHOD.to_string(), galeed_chain::delegation::code_params(&sender)),
                (settle::BLOCK_METHOD.to_string(), Value::Arr(vec![consensus::block_tag(head), Value::Bool(false)])),
                (settle::FEE_HISTORY_METHOD.to_string(), settle::tip_params(head)),
                (settle::BALANCE_METHOD.to_string(), galeed_chain::phase::pinned(chain, &Value::Arr(vec![Value::Str(sender_hex.clone()), Value::Str(settle::LATEST.into())]))),
                oracle_ask(chain),
            ];
            asks.extend(f.hashes.iter().map(|h| (settle::TX_METHOD.to_string(), Value::Arr(vec![Value::Str(h.to_ascii_lowercase())]))));
            self.ask_layer(eps, chain, &asks);
        }
        self.key_gate(eps, chain, &sender)?;
        let offer = self.offered(eps, &f);
        let fees = match offer {
            Offer::Resend { fees, .. } | Offer::Again { fees, .. } if fees.cap_wei() <= cap => fees,
            Offer::Resend { .. } | Offer::Again { .. } => return Err(cmd::refused(crate::codes::Reason::ResendAbove, vec![(names::K_RESEND, offer_face(&offer)), (names::K_TX_HASH, cmd::s(tx_hex))])),
            Offer::Void => {
                drop_in_flight(&f);
                return Err(cmd::refused(crate::codes::Reason::TxVoid, vec![(names::K_RESEND, offer_face(&offer)), (names::K_TX_HASH, cmd::s(tx_hex))]));
            }
            Offer::NotAbove { .. } | Offer::PriceUnread | Offer::Spent => return Err(cmd::refused(crate::codes::Reason::NoResend, vec![(names::K_RESEND, offer_face(&offer)), (names::K_TX_HASH, cmd::s(tx_hex))])),
        };
        self.replaced(eps, key, &f, fees, &mut |_| ())
    }

    fn replaced(&self, eps: &Endpoints, key: &Privkey, f: &InFlight, fees: Fees, handed: &mut dyn FnMut(&Rested)) -> Result<(tx::Signed, Value), Value> {
        let (chain, sender, sender_hex) = (f.chain, key.address(), hexform::encode(&key.address()));
        let mut g = f.clone();
        if let (false, tx::Call::WithValue { value, .. }) = (f.rest.is_empty(), &mut g.call) {
            let have = settle::balance_first(&self.wire, eps, chain, &sender_hex).map_err(balance_unread)?;
            *value = have.saturating_sub(fees.emptying().cap_wei()).max(1);
        }
        self.funds(eps, chain, &sender_hex, fees.cap_wei().saturating_add(g.call.value()))?;
        self.no_gap(eps, chain, &sender, f.nonce)?;
        let plan = plan_of(chain, f.nonce, &fees);
        let signed = tx::sign_and_encode(key, &plan, &g.call).ok_or_else(unsignable)?;
        let hash = hexform::encode(&signed.tx_hash);
        if !g.hashes.iter().any(|h| h.eq_ignore_ascii_case(&hash)) {
            g.hashes.push(hash);
            if !f.rest.is_empty() {
                g.rest.push(g.call.value());
            }
        }
        g.fees = fees;
        put_in_flight(&g)?;
        let to = f.call.to_and_data(&sender).0;
        if let Err((face, stopped)) = self.handed(eps, chain, &signed.raw_hex(), plan.nonce, &to) {
            let low = !f.rest.is_empty() && underpriced(&face);
            if stopped {
                let _ = put_in_flight(&if low { InFlight { fees, ..f.clone() } } else { f.clone() });
            }
            return Err(if low { in_the_way(face, f) } else { face });
        }
        handed(&Rested { tx: hexform::encode(&signed.tx_hash), value: g.call.value(), kept_back: fees.emptying().cap_wei() });
        let (h, raw, receipt) = self.see_through(eps, &g, &[signed.raw_hex()])?;
        let landed = if raw == signed.raw_hex() {
            signed
        } else {
            let tx_hash = hexform::decode_digits(h.trim_start_matches("0x").as_bytes()).and_then(|b| <[u8; 32]>::try_from(b).ok()).unwrap_or_default();
            tx::Signed { raw: Vec::new(), tx_hash, ..signed }
        };
        Ok((landed, receipt))
    }
}

pub fn wei(a: &std::ffi::OsStr) -> Result<u128, Misuse> {
    let text = cmd::text(a)?;
    match text.parse() {
        Ok(c) if !text.starts_with('+') && !(text.len() > 1 && text.starts_with('0')) => Ok(c),
        _ => Err(Misuse::flag(names::O_CAP, crate::out::Said::NotWei)),
    }
}

pub const CLEAR_FALLBACK_SAID: &str = "gas: a fixed limit (the chain gave no estimate for clearing the delegation)";

pub const FEE_FALLBACK_SAID: &str = "fees: the fallback pair (the chain's base fee could not be read)";

#[cfg(not(test))]
fn receipt_wait() -> std::time::Duration {
    galeed_chain::patience::waited(settle::RECEIPT_WAIT)
}

#[cfg(test)]
fn receipt_wait() -> std::time::Duration {
    std::time::Duration::ZERO
}

fn receipt_backoff() -> Vec<std::time::Duration> {
    send::RECEIPT_BACKOFF.iter().map(|d| galeed_chain::patience::waited(*d)).collect()
}

fn taken(r: Reading, weakest: &mut &'static str) -> Result<Value, Value> {
    match (r.agreed_value(), r.single_source_value()) {
        (Some(v), _) => Ok(v.clone()),
        (None, Some(v)) => {
            *weakest = SOURCING_SINGLE;
            Ok(v.clone())
        }
        _ => Err(cmd::refused(crate::codes::Reason::Read, vec![(names::K_ERROR, r.face())])),
    }
}

fn errors_of(r: &Reading) -> Vec<galeed_chain::errors::ChainError> {
    match r {
        Reading::Unavailable { errors } | Reading::SingleSource { errors, .. } => errors.clone(),
        _ => Vec::new(),
    }
}

fn strs(v: &[String]) -> Value {
    Value::Arr(v.iter().map(|s| cmd::s(s)).collect())
}

fn oracle_ask(chain: u64) -> galeed_chain::proved::Ask {
    (names::M_GET_CODE.to_string(), galeed_chain::phase::pinned(chain, &Value::Arr(vec![Value::Str(hexform::encode(&send::DATA_FEE_ORACLE)), Value::Str(settle::LATEST.into())])))
}

pub fn plan_of(chain: u64, nonce: u64, fees: &Fees) -> tx::Plan {
    tx::Plan { chain_id: chain, nonce, gas_limit: fees.gas_limit, max_fee: fees.max_fee, max_priority: fees.priority }
}

fn underpriced(face: &Value) -> bool {
    use galeed_chain::{errors::ChainError, said::{refusal, Refusal}};
    let low = |t: &Value| ChainError::trouble_of_face(t).is_some_and(|t| refusal(&t) == Some(Refusal::Underpriced));
    face.get(names::K_SEND).and_then(Value::as_arr).is_some_and(|said| said.iter().any(low))
}

fn in_the_way(face: Value, before: &InFlight) -> Value {
    let said = face.get(names::K_SEND).cloned().unwrap_or(Value::Null);
    cmd::refused_by(crate::codes::Reason::Send, names::R_IN_THE_WAY, vec![(names::K_SEND, said), (names::K_TX_HASH, cmd::s(before.hashes.last().map_or("", String::as_str)))])
}

fn unsignable() -> Value {
    cmd::refused(crate::codes::Reason::Key, vec![])
}

pub fn offer_face(o: &Offer) -> Value {
    let fees = |name: &str, f: &Fees, base: u64| {
        cmd::obj(vec![
            (names::K_OFFER, cmd::s(name)),
            (names::K_BASE_NOW, Value::Int(base)),
            (names::K_CAP, cmd::s(&f.cap_wei().to_string())),
            (names::K_GAS_LIMIT, Value::Int(f.gas_limit)),
            (names::K_MAX_FEE, Value::Int(f.max_fee)),
            (names::K_PRIORITY, Value::Int(f.priority)),
        ])
    };
    match o {
        Offer::Resend { fees: f, base_now } => fees(names::OFFER_RESEND, f, *base_now),
        Offer::Again { fees: f, base_now } => fees(names::OFFER_AGAIN, f, *base_now),
        Offer::NotAbove { base_now } => cmd::obj(vec![(names::K_OFFER, cmd::s(names::OFFER_NOT_ABOVE)), (names::K_BASE_NOW, Value::Int(*base_now))]),
        Offer::PriceUnread => cmd::obj(vec![(names::K_OFFER, cmd::s(names::OFFER_PRICE_UNREAD))]),
        Offer::Spent => cmd::obj(vec![(names::K_OFFER, cmd::s(names::OFFER_SPENT))]),
        Offer::Void => cmd::obj(vec![(names::K_OFFER, cmd::s(names::OFFER_VOID))]),
    }
}

const ROWS: &str = "rows";
const IN_CHAIN: &str = "chainId";
const IN_SENDER: &str = "sender";
const IN_NONCE: &str = "nonce";
const IN_GAS: &str = "gas";
const IN_MAX_FEE: &str = "maxFee";
const IN_PRIORITY: &str = "priority";
const IN_CALL: &str = "call";
const IN_HASHES: &str = "hashes";
const IN_REST: &str = "rest";
const IN_FLIGHT_UNREAD: &str = "a row of the in-flight record does not read; it is passed over";
const IN_FLIGHT_KEPT: &str = "the in-flight record does not read; it is kept as it is and this send is not written into it";

#[derive(Clone, Debug, PartialEq, Eq)]
struct InFlight {
    call: tx::Call,
    chain: u64,
    sender: String,
    nonce: u64,
    fees: Fees,
    hashes: Vec<String>,
    rest: Vec<u128>,
}

enum Before {
    Landed { hash: String, status: u64, block: u64 },
    NeverTaken,
    Out,
}

impl InFlight {
    fn row(&self) -> Value {
        let rest = (!self.rest.is_empty()).then(|| (IN_REST.to_string(), Value::Arr(self.rest.iter().map(|v| Value::Str(v.to_string())).collect())));
        let mut row = vec![
            (IN_CALL.to_string(), self.call.face()),
            (IN_CHAIN.to_string(), Value::Int(self.chain)),
            (IN_GAS.to_string(), Value::Int(self.fees.gas_limit)),
            (IN_HASHES.to_string(), Value::Arr(self.hashes.iter().map(|h| Value::Str(h.to_ascii_lowercase())).collect())),
            (IN_MAX_FEE.to_string(), Value::Int(self.fees.max_fee)),
            (IN_NONCE.to_string(), Value::Int(self.nonce)),
            (IN_PRIORITY.to_string(), Value::Int(self.fees.priority)),
        ];
        row.extend(rest);
        row.push((IN_SENDER.to_string(), Value::Str(self.sender.to_ascii_lowercase())));
        Value::Obj(row)
    }

    fn of(row: &Value) -> Option<InFlight> {
        let int = |k: &str| match row.get(k) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        let hashes: Vec<String> = match row.get(IN_HASHES) {
            Some(Value::Arr(a)) => a.iter().map(|h| h.as_str().map(str::to_string)).collect::<Option<_>>()?,
            _ => return None,
        };
        let fees = Fees { max_fee: int(IN_MAX_FEE)?, priority: int(IN_PRIORITY)?, gas_limit: int(IN_GAS)?, from_chain: true, data: 0 };
        let rest: Vec<u128> = match row.get(IN_REST) {
            None => Vec::new(),
            Some(v) => v.as_arr()?.iter().map(|v| v.as_str()?.parse().ok()).collect::<Option<_>>().filter(|r: &Vec<u128>| r.len() == hashes.len())?,
        };
        Some(InFlight { call: tx::Call::of_face(row.get(IN_CALL)?)?, chain: int(IN_CHAIN)?, sender: row.get(IN_SENDER)?.as_str()?.to_ascii_lowercase(), nonce: int(IN_NONCE)?, fees, hashes, rest })
    }

    fn offer(&self, nodes: &Nodes, eps: &Endpoints) -> Offer {
        let signer = hexform::decode(&self.sender).and_then(|b| <[u8; 20]>::try_from(b).ok()).unwrap_or([0; 20]);
        let (to, input) = self.call.to_and_data(&signer);
        settle::offer(nodes, eps, self.chain, self.fees, &self.hashes, self.nonce, &self.sender, to, self.call.value(), &input)
    }

    fn own(&self) -> Vec<Own> {
        let from = hexform::decode(&self.sender).and_then(|b| <[u8; 20]>::try_from(b).ok());
        let hash = |h: &String| hexform::decode(&h.to_ascii_lowercase()).and_then(|b| <[u8; 32]>::try_from(b).ok());
        self.hashes.iter().filter_map(hash).map(|tx| Own { chain: Some(self.chain), from, nonce: self.nonce, tx }).collect()
    }

    fn landed(&self, hash: &str) {
        drop_in_flight(self);
        for o in self.own().into_iter().filter(|o| hexform::encode(&o.tx).eq_ignore_ascii_case(hash)) {
            galeed_chain::phase::landed_number(o);
        }
        landed_as(self, hash);
    }

    fn rest_of(&self, tx: &str) -> Option<u128> {
        self.hashes.iter().position(|h| h.eq_ignore_ascii_case(tx)).and_then(|i| self.rest.get(i).copied())
    }

    fn same_send(&self, other: &InFlight) -> bool {
        self.chain == other.chain && self.sender == other.sender && self.nonce == other.nonce
    }
}

pub fn in_flight_path() -> Option<std::path::PathBuf> {
    let held = galeed_store::places::fixed::HELD_SENDS;
    if let Some((data, _)) = acting_now() {
        return Some(galeed_store::places::machine_room(&data).join(held));
    }
    if let Some(r) = crate::keysource::opened_root() {
        return Some(galeed_store::places::machine_room(&r).join(held));
    }
    let (machine, _) = galeed_os::machine::here().ok()?;
    galeed_store::local::create_dir_all(&machine).ok()?;
    Some(galeed_store::places::machine_room(&machine).join(held))
}

fn in_flight_unplaced() -> Option<Value> {
    let named = galeed_os::data_named().ok().flatten()?;
    if in_flight_path().is_some() {
        return None;
    }
    Some(cmd::refused_by(crate::codes::Reason::Unreadable, &crate::sealed::word(galeed_seal::Code::MachineShape), vec![(names::K_DETAIL, cmd::s(&named.display().to_string()))]))
}

fn in_flight_rows() -> Vec<Value> {
    match in_flight_path() {
        Some(path) => rows_at(&path),
        None => Vec::new(),
    }
}

pub fn sent_from(data: &std::path::Path) -> Vec<Own> {
    rows_at(&galeed_store::places::machine_room(data).join(galeed_store::places::fixed::HELD_SENDS)).iter().filter_map(InFlight::of).flat_map(|f| f.own()).collect()
}

fn sent_and_queued() -> Vec<Own> {
    let sent = in_flight_rows().iter().filter_map(InFlight::of).flat_map(|f| f.own()).collect::<Vec<Own>>();
    nonce::joined(sent.into_iter().chain(queued()))
}

pub fn queued() -> Vec<Own> {
    QUEUED.get().map(|f| f()).unwrap_or_default().iter().flat_map(galeed_send::gate::out_in).collect()
}

pub fn gap_refused(gap: Gap) -> Value {
    cmd::refused(crate::codes::Reason::NonceGap, vec![(names::K_DETAIL, cmd::s(&galeed_send::said(&gap.trouble().why)))])
}

fn rows_at(path: &std::path::Path) -> Vec<Value> {
    read_record(path).1.unwrap_or_else(|| {
        crate::out::tell(&format!("{}: {}: {}", names::BINARY, galeed_store::places::fixed::HELD_SENDS, IN_FLIGHT_UNREAD));
        Vec::new()
    })
}

fn read_record(path: &std::path::Path) -> (Option<Vec<u8>>, Option<Vec<Value>>) {
    match galeed_store::local::read_seen(path) {
        Ok(None) => (None, Some(Vec::new())),
        Ok(Some((plain, raw))) => (
            Some(raw),
            json::read_open(&plain).and_then(|v| match v.get(ROWS) {
                Some(Value::Arr(rows)) => Some(rows.clone()),
                _ => None,
            }),
        ),
        Err(_) => (None, None),
    }
}


pub fn in_flight_at(data: &std::path::Path, sender: &str) -> Vec<(u64, String)> {
    rows_at(&galeed_store::places::machine_room(data).join(galeed_store::places::fixed::HELD_SENDS))
        .iter()
        .filter_map(InFlight::of)
        .filter(|f| f.sender.eq_ignore_ascii_case(sender))
        .filter_map(|f| f.hashes.last().map(|h| (f.chain, h.clone())))
        .collect()
}

pub fn sent_together(data: &std::path::Path, chain: u64, sender: &str, tx: &str) -> Vec<String> {
    let of = |f: &InFlight| f.chain == chain && f.sender.eq_ignore_ascii_case(sender) && f.hashes.iter().any(|h| h.eq_ignore_ascii_case(tx));
    rows_at(&galeed_store::places::machine_room(data).join(galeed_store::places::fixed::HELD_SENDS)).iter().filter_map(InFlight::of).find(of).map_or_else(|| vec![tx.to_string()], |f| f.hashes)
}

pub fn in_flight_of(data: &std::path::Path, keys: &[String]) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for row in keys.iter().flat_map(|k| in_flight_at(data, k)) {
        if !out.contains(&row) {
            out.push(row);
        }
    }
    out
}

fn find_in_flight(chain: u64, sender: &str, pick: impl Fn(&InFlight) -> bool) -> Option<InFlight> {
    for row in in_flight_rows() {
        match InFlight::of(&row) {
            Some(f) if f.chain == chain && f.sender.eq_ignore_ascii_case(sender) && pick(&f) => return Some(f),
            Some(_) => {}
            None => crate::out::tell(&format!("{}: {}: {}", names::BINARY, galeed_store::places::fixed::HELD_SENDS, IN_FLIGHT_UNREAD)),
        }
    }
    None
}

const RECORD_REST_MS: u64 = 1;
const RECORD_REST_CAP_MS: u64 = 64;
#[cfg(not(test))]
const RECORD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
#[cfg(test)]
const RECORD_WAIT: std::time::Duration = std::time::Duration::from_secs(3);
const IN_FLIGHT_BUSY: &str = "the in-flight record stayed held by another process for the whole wait; this change is not written";

fn update_in_flight(change: impl Fn(Vec<Value>) -> Option<Vec<Value>>) -> Result<(), String> {
    in_flight_path().map_or(Ok(()), |path| update_record(&path, change).map_err(|e| format!("{}: {e}", path.display())))
}

fn update_record(path: &std::path::Path, change: impl Fn(Vec<Value>) -> Option<Vec<Value>>) -> Result<(), String> {
    let said = |e: &dyn std::fmt::Display| crate::out::tell(&format!("{}: {}: {e}", names::BINARY, galeed_store::places::fixed::HELD_SENDS));
    let mut rest = RECORD_REST_MS;
    let until = std::time::Instant::now() + RECORD_WAIT;
    while std::time::Instant::now() < until {
        let (seen, rows) = read_record(path);
        let Some(rows) = rows else {
            said(&IN_FLIGHT_KEPT);
            return Ok(());
        };
        let Some(rows) = change(rows) else { return Ok(()) };
        let bytes = match json::canonical(&Value::Obj(vec![(ROWS.to_string(), Value::Arr(rows))])) {
            Ok(b) => b,
            Err(_) => return Err(ROWS.to_string()),
        };
        let placed = path.parent().map_or(Ok(()), galeed_store::local::create_dir_all);
        match placed.and_then(|()| galeed_store::local::write_onto(path, seen.as_deref(), &bytes)) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::AlreadyExists) => {
                std::thread::sleep(std::time::Duration::from_millis(rest));
                rest = (rest * 2).min(RECORD_REST_CAP_MS);
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(IN_FLIGHT_BUSY.to_string())
}

type Stood = Vec<(usize, Value)>;

fn put_in_flight(f: &InFlight) -> Result<Stood, Value> {
    let stood = std::cell::RefCell::new(Stood::new());
    update_in_flight(|rows| {
        let (was, rest): (Stood, Stood) = rows.into_iter().enumerate().partition(|(_, r)| InFlight::of(r).is_some_and(|g| g.same_send(f)));
        *stood.borrow_mut() = was;
        Some(rest.into_iter().map(|(_, r)| r).chain([f.row()]).collect())
    })
    .map(|()| stood.take())
    .map_err(|e| cmd::refused_by(crate::codes::Reason::Store, names::R_SEND_UNKEPT, vec![(names::K_DETAIL, cmd::s(&e))]))
}

fn take_back(f: &InFlight, stood: &Stood) {
    let mine = f.row();
    let done = update_in_flight(|mut rows| {
        rows.remove(rows.iter().position(|r| *r == mine)?);
        for (at, row) in stood {
            rows.insert((*at).min(rows.len()), row.clone());
        }
        Some(rows)
    });
    if let Err(e) = done {
        crate::out::tell(&format!("{}: {e}", names::BINARY));
    }
}


fn drop_in_flight(f: &InFlight) {
    let done = update_in_flight(|rows| rows.iter().any(|r| InFlight::of(r).is_some_and(|g| g.same_send(f))).then(|| rows.into_iter().filter(|r| !InFlight::of(r).is_some_and(|g| g.same_send(f))).collect()));
    if let Err(e) = done {
        crate::out::tell(&format!("{}: {e}", names::BINARY));
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        let Some((out, tape)) = &self.record_to else { return };
        let Some(recording) = tape.settled() else { return };
        if let Err(m) = cmd::write(out, galeed_chain::wire::write(&recording).as_bytes()) {
            let (first, second) = m.lines();
            crate::out::tell(&format!("{first}\n{second}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_question_is_written_on_the_lane_the_watch_hands_over() {
        use galeed_chain::rpc::Lane;
        let line = |lane: Lane| {
            let place = galeed_chain::endpoints::place_of("https://logs.example/sepolia");
            let a = galeed_chain::rpc::Asked { place: &place, lane, method: "eth_getLogs", methods: &[], from: &galeed_chain::json::Value::Int(1), to: &galeed_chain::json::Value::Int(9), at: std::time::SystemTime::now(), took: std::time::Duration::ZERO, ended: galeed_chain::rpc::Ended::Answered { logs: Some(0), bytes: 2 } };
            String::from_utf8(asks_line(&a)).unwrap()
        };
        assert!(line(Lane::Index).contains("\"lane\":\"index\""), "victim: one reading the asks file who cannot tell the log index node from the public ones");
        assert!(line(Lane::Node).contains("\"lane\":\"node\""), "the same place asked as a node is written as a node");
        assert!(line(Lane::Rest).contains("\"lane\":\"rest\""), "a REST row's question is written as rest");
    }

    use galeed_chain::wire;
    use std::sync::{Arc, Mutex};

    fn held_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-cli-held-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn add(n: u64) -> impl Fn(Vec<Value>) -> Option<Vec<Value>> {
        move |mut rows| {
            rows.push(cmd::obj(vec![("n", Value::Int(n))]));
            Some(rows)
        }
    }

    fn numbers(at: &std::path::Path) -> Vec<u64> {
        let mut n: Vec<u64> = read_record(at).1.expect("reads").iter().filter_map(|r| match r.get("n") {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        }).collect();
        n.sort();
        n
    }

    #[test]
    fn two_writers_at_once_keep_both_rows() {
        let d = held_dir("both");
        let at = d.join(galeed_store::places::fixed::HELD_SENDS);
        let threads: Vec<_> = (0..2u64)
            .map(|t| {
                let at = at.clone();
                std::thread::spawn(move || (0..20u64).for_each(|i| update_record(&at, add(t * 100 + i)).unwrap()))
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
        let want: Vec<u64> = (0..20).chain(100..120).collect();
        assert_eq!(numbers(&at), want, "两写者的行一行不丢");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_held_latch_is_waited_for() {
        let d = held_dir("latch");
        let at = d.join(galeed_store::places::fixed::HELD_SENDS);
        let latch = galeed_os::lock_dir(&d).unwrap().expect("this test holds the latch");
        let writer = {
            let at = at.clone();
            std::thread::spawn(move || drop(update_record(&at, add(1))))
        };
        std::thread::sleep(std::time::Duration::from_millis(30));
        drop(latch);
        writer.join().unwrap();
        assert_eq!(numbers(&at), vec![1], "门闩放开后照写,不丢");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_latch_held_long_is_waited_out_and_the_row_lands() {
        let d = held_dir("latch-long");
        let at = d.join(galeed_store::places::fixed::HELD_SENDS);
        let latch = galeed_os::lock_dir(&d).unwrap().expect("this test holds the latch");
        let writer = {
            let at = at.clone();
            std::thread::spawn(move || drop(update_record(&at, add(2))))
        };
        std::thread::sleep(std::time::Duration::from_millis(1500));
        assert!(!writer.is_finished(), "still waiting while the latch is held");
        drop(latch);
        writer.join().unwrap();
        assert_eq!(numbers(&at), vec![2], "the row lands once the latch is let go");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_latch_never_let_go_ends_the_wait() {
        let d = held_dir("latch-stuck");
        let at = d.join(galeed_store::places::fixed::HELD_SENDS);
        let latch = galeed_os::lock_dir(&d).unwrap().expect("this test holds the latch");
        let started = std::time::Instant::now();
        assert!(update_record(&at, add(3)).is_err(), "not written is said");
        assert!(started.elapsed() >= RECORD_WAIT && started.elapsed() < RECORD_WAIT * 2, "{:?}", started.elapsed());
        drop(latch);
        assert!(numbers(&at).is_empty(), "nothing written while the latch was held");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_record_changes_and_one_that_does_not_read_is_kept() {
        let d = held_dir("plain");
        let at = d.join(galeed_store::places::fixed::HELD_SENDS);
        update_record(&at, add(1)).unwrap();
        update_record(&at, add(2)).unwrap();
        assert_eq!(numbers(&at), vec![1, 2], "封存的记录一笔接一笔写得进");
        let _ = update_record(&at, |rows| Some(rows.into_iter().filter(|r| r.get("n") != Some(&Value::Int(1))).collect()));
        assert_eq!(numbers(&at), vec![2]);
        let disk = at.clone();
        std::fs::write(&disk, b"not a record").unwrap();
        assert_eq!(read_record(&at).1, None);
        assert_eq!(update_record(&at, add(3)), Ok(()));
        assert_eq!(std::fs::read(&disk).unwrap(), b"not a record", "读不成的记录一字不覆盖");
        let _ = std::fs::remove_dir_all(&d);
    }

    type Rule = dyn Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync;

    fn net(rule: impl Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync + 'static, names: &[&str]) -> (Net, Arc<Mutex<Vec<(String, String)>>>) {
        net_opened(rule, names, false)
    }

    fn net_kept(rule: impl Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync + 'static, names: &[&str]) -> (Net, Arc<Mutex<Vec<(String, String)>>>) {
        net_opened(rule, names, true)
    }

    fn net_opened(rule: impl Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync + 'static, names: &[&str], remember: bool) -> (Net, Arc<Mutex<Vec<(String, String)>>>) {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let rule: Arc<Rule> = Arc::new(rule);
        let asked: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        static NETS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let which = NETS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let wire = Nodes::new(move |name| {
            struct One(String, Arc<Rule>, Arc<Mutex<Vec<(String, String)>>>);
            impl Endpoint for One {
                fn call(&mut self, m: &str, p: &galeed_chain::json::Value) -> Result<W, Trouble> {
                    let mut a = self.2.lock().unwrap();
                    let n = a.iter().filter(|(e, _)| *e == self.0).count();
                    a.push((self.0.clone(), m.to_string()));
                    drop(a);
                    (self.1)(&self.0, m, &galeed_chain::form::own(p.clone()), n)
                }
                fn call_batch(&mut self, asks: &[galeed_chain::rpc::Ask<'_>]) -> Option<Result<galeed_chain::rpc::Batched, Trouble>> {
                    let mut a = self.2.lock().unwrap();
                    let n = a.iter().filter(|(e, _)| *e == self.0).count();
                    a.push((self.0.clone(), BATCH.to_string()));
                    drop(a);
                    Some(Ok(asks.iter().map(|(m, p)| Some((self.1)(&self.0, m, &galeed_chain::form::own(p.clone()), n))).collect()))
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.name()
                }
            }
            let one: Box<dyn Endpoint + Send> = Box::new(One(name.to_string(), rule.clone(), seen.clone()));
            (format!("net{which}#{name}"), Ok(if remember { galeed_chain::endpoints::remembering(name, one) } else { one }))
        });
        (Net { wire, rpcs: names.iter().map(|n| n.to_string()).collect(), record_to: None, sends_to: None, sends: RefCell::new(Vec::new()), start: None, starts: BTreeMap::new(), _replayed: None, took: RefCell::new(None), data: None, reader: None, bare: None, opened: RefCell::new(BTreeMap::new()), kits: None, kits_used: std::cell::Cell::new(0), picked: RefCell::new(None), untested: RefCell::new(Vec::new()), held: BTreeMap::new(), on_call: false, _indexed: None }, asked)
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":5,"endpoints":["a","b"]}]}"#).unwrap()
    }

    const BATCH: &str = "<batch>";

    #[test]
    fn a_sends_questions_out_as_one_layer_are_read_in_place_without_going_out() {
        let rule = |_: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            let t = match m {
                "eth_blockNumber" => "\"0x20\"",
                "eth_getTransactionCount" => "\"0x3\"",
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}",
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}",
                "eth_estimateGas" => "\"0x5208\"",
                "eth_getBalance" => "\"0xffffffffffffffff\"",
                "eth_getCode" => "\"0x\"",
                _ => "null",
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        };
        let (from, to, data) = ([1u8; 20], [2u8; 20], vec![0xab, 0xcd]);
        let planned = |layer: bool| {
            let (n, asked) = net_kept(rule, &["a", "b"]);
            let _a = galeed_chain::action::open(None);
            let e = eps();
            if layer {
                let (head, _) = consensus::head_block(&n.wire, &e, 5).unwrap();
                n.ask_layer(&e, 5, &n.send_asks(5, head, &from, &to, &data, true));
            }
            n.key_code(&e, 5, &from).unwrap();
            let mut weakest = consensus::SOURCING_AGREED;
            let fees = n.plan_fees(&e, 5, &from, &to, &data, &mut weakest).unwrap();
            let plan = plan_of(5, n.next_nonce(&e, 5, &from, &mut weakest).unwrap(), &fees);
            n.funds(&e, 5, &hexform::encode(&from), fees.cap_wei()).unwrap();
            let asked = asked.lock().unwrap().clone();
            ((plan.nonce, plan.gas_limit, plan.max_fee, plan.max_priority), asked)
        };
        let (one_by_one, _) = planned(false);
        let (layered, asked) = planned(true);
        assert_eq!(layered, one_by_one, "成层前后同一份计划");
        for node in ["a", "b"] {
            let singles: Vec<&String> = asked.iter().filter(|(e, m)| e == node && m != "eth_blockNumber" && m != BATCH).map(|(_, m)| m).collect();
            assert!(singles.is_empty(), "{node}: 发前各读又逐个上网 {singles:?}");
            assert_eq!(asked.iter().filter(|(e, m)| e == node && m == BATCH).count(), 1, "{node}: 每家一帖");
        }
    }

    #[test]
    fn a_send_on_a_chain_that_charges_for_data_is_capped_with_the_charge_read_for_it_and_refused_when_it_does_not_read() {
        let funnel = |code: &'static str, fee: &'static str| {
            let rule = move |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
                let oracle = json::canonical_text(p).contains("420000000000000000000000000000000000000f");
                let t = match m {
                    "eth_blockNumber" => "\"0x20\"".to_string(),
                    "eth_getTransactionCount" => "\"0x3\"".to_string(),
                    "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                    "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                    "eth_estimateGas" => "\"0x5208\"".to_string(),
                    "eth_getCode" if oracle => code.to_string(),
                    "eth_call" if oracle => fee.to_string(),
                    _ => "null".to_string(),
                };
                Ok(wire::parse(t.as_bytes()).unwrap())
            };
            let (n, asked) = net(rule, &["a", "b"]);
            let mut weakest = consensus::SOURCING_AGREED;
            let got = n.plan_fees(&eps(), 5, &[1; 20], &[2; 20], &[0xab, 0xcd], &mut weakest);
            let calls = asked.lock().unwrap().iter().filter(|(_, m)| m == "eth_call").count();
            (got, calls)
        };
        let word = "\"0x0000000000000000000000000000000000000000000000000000000000001b58\"";
        let (got, _) = funnel("\"0x6080\"", word);
        let fees = got.expect("priced");
        assert_eq!(fees.data, 7_000, "the charge the oracle gives for this transaction");
        assert_eq!(fees.cap_wei(), u128::from(fees.max_fee) * u128::from(fees.gas_limit) + 7_000, "the cap the gate and the card read: gas cap and data charge");
        let (got, calls) = funnel("\"0x\"", word);
        assert_eq!((got.expect("priced").data, calls), (0, 0), "no code at the oracle: no charge, the price never asked");
        for (code, fee, form) in [("12", word, "code that does not read"), ("\"0x6080\"", "\"0x1b58\"", "a price shorter than a word"), ("\"0x6080\"", "\"0x0100000000000000000000000000000000000000000000000000000000001b58\"", "a price past 128 bits"), ("\"0x6080\"", "null", "no price")] {
            let (got, _) = funnel(code, fee);
            assert_eq!(reason(&got.expect_err(form)), Some(names::R_READ), "{form}: refused by name, never sent without the charge");
        }
    }

    fn charging(code: &'static str, fee: &'static str, balance: u128) -> impl Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync + 'static {
        move |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let oracle = json::canonical_text(p).contains("420000000000000000000000000000000000000f");
            let t = match m {
                "eth_chainId" => "\"0x5\"".to_string(),
                "eth_blockNumber" => "\"0x20\"".to_string(),
                "eth_getTransactionCount" => "\"0x3\"".to_string(),
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                "eth_estimateGas" => "\"0x5208\"".to_string(),
                "eth_getBalance" => format!("\"0x{balance:x}\""),
                "eth_getCode" if oracle => code.to_string(),
                "eth_getCode" => "\"0x\"".to_string(),
                "eth_call" if oracle => fee.to_string(),
                _ => return Err(says(-1, "no")),
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        }
    }

    const PRICE_WORD: &str = "\"0x0000000000000000000000000000000000000000000000000000000000001b58\"";

    #[test]
    fn a_draw_and_an_accession_request_are_gated_on_the_gas_cap_and_the_data_charge_and_refused_when_the_charge_does_not_read() {
        let e = eps();
        let key = Privkey::from_bytes(&[0x21; 32]).unwrap();
        let (probe, _) = net(charging("\"0x\"", PRICE_WORD, 0), &["a", "b"]);
        let fees = settle::fee_reading(&probe.wire, &e, 5).fees;
        let gas_cap = u128::from(fees.max_fee) * u128::from(gas_limit(0x5208).unwrap());
        let draw = |code: &'static str, fee: &'static str, balance: u128| {
            let (n, _) = net(charging(code, fee, balance), &["a", "b"]);
            crate::v4::draw_send(&n, &e, 5, std::slice::from_ref(&key), &[0x33; 20], b"\x01", None).unwrap_err()
        };
        let token = |v: &Value| v.get(names::K_TOKEN).and_then(Value::as_str).map(str::to_string);
        let short = draw("\"0x6080\"", PRICE_WORD, gas_cap + 6_999);
        assert_eq!(token(&short).as_deref(), Some(crate::v4::DRAW_NO_FUNDS), "the gas cap alone held, the charge not: {}", json::canonical_text(&short));
        let enough = draw("\"0x6080\"", PRICE_WORD, gas_cap + 7_000);
        assert_ne!(token(&enough).as_deref(), Some(crate::v4::DRAW_NO_FUNDS), "the gas cap and the charge held: past the gate");
        let plain = draw("\"0x\"", PRICE_WORD, gas_cap);
        assert_ne!(token(&plain).as_deref(), Some(crate::v4::DRAW_NO_FUNDS), "no code at the oracle: the gas cap alone, as before");
        assert_eq!(reason(&draw("\"0x6080\"", "\"0x1b58\"", gas_cap * 2)), Some(names::R_READ), "a price that does not read: refused by name");

        let fees = send::with_estimate(fees, 0x5208);
        let plan = plan_of(5, 3, &fees);
        let call = tx::Call::Venue { venue: [0x44; 20], data: vec![1, 2] };
        let signed = tx::sign_and_encode(&key, &plan, &call).unwrap();
        let request = crate::succession::Request { to: hexform::encode(&key.address()), holder: hexform::encode(&[0x55; 20]), chain: 5, raw: signed.raw.clone() };
        let unsigned = crate::succession::request_unsigned(&request.raw).expect("the request's transaction reads back");
        assert_eq!((unsigned.gas, unsigned.max_fee, unsigned.to, unsigned.data.clone()), (fees.gas_limit, fees.max_fee, [0x44; 20], vec![1, 2]), "the transaction asked about is the one signed");
        let need = fees.cap_wei();
        let ask = |code: &'static str, fee: &'static str, balance: u128| {
            let (n, _) = net(charging(code, fee, balance), &["a", "b"]);
            crate::v4::request_payable(&n, &e, 5, &crate::v4::Taker::Request(&request), &request.to)
        };
        assert_eq!(reason(&ask("\"0x6080\"", PRICE_WORD, need + 6_999).unwrap_err()), Some(names::R_FUNDS), "the request's gas cap alone held, the charge not");
        assert!(ask("\"0x6080\"", PRICE_WORD, need + 7_000).is_ok(), "the request's gas cap and the charge held");
        assert!(ask("\"0x\"", PRICE_WORD, need).is_ok(), "no code at the oracle: as before");
        assert_eq!(reason(&ask("12", PRICE_WORD, need * 2).unwrap_err()), Some(names::R_READ), "code that does not read: refused by name");
    }

    #[test]
    fn a_send_that_lands_names_its_chain_as_spent_on() {
        let _r = room("spent-on");
        let seen = Arc::new(Mutex::new(String::new()));
        let hash = seen.clone();
        let rule = move |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let t = match m {
                "eth_blockNumber" => "\"0x20\"".to_string(),
                "eth_getTransactionCount" => "\"0x3\"".to_string(),
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                "eth_estimateGas" => "\"0x5208\"".to_string(),
                "eth_getBalance" => "\"0xffffffffffffffff\"".to_string(),
                "eth_getCode" => "\"0x\"".to_string(),
                "eth_sendRawTransaction" => {
                    let raw = match p { Value::Arr(a) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(), _ => String::new() };
                    let h = hexform::encode(&galeed::cryptox::keccak256(&galeed_anchor::codehash::hex_bytes(&raw).unwrap()));
                    *hash.lock().unwrap() = h.clone();
                    format!("\"{h}\"")
                }
                "eth_getTransactionReceipt" => format!(r#"{{"status":"0x1","transactionHash":"{}","blockNumber":"0x20"}}"#, hash.lock().unwrap()),
                _ => "null".to_string(),
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        };
        let (n, _) = net(rule, &["a", "b"]);
        let key = Privkey::from_bytes(&[7; 32]).unwrap();
        let mut weakest = consensus::SOURCING_AGREED;
        let call = tx::Call::Venue { venue: [9; 20], data: vec![1] };
        let got = n.send_call(&eps(), 5, &key, &call, &mut weakest);
        assert!(got.is_ok(), "{got:?}");
        assert!(!seen.lock().unwrap().is_empty(), "sent");
        assert!(settle::spent().contains(&5), "the chain the send landed on is named spent on");
    }

    fn valued_rule(refuse: bool, raws: Arc<Mutex<Vec<String>>>) -> impl Fn(&str, &str, &Value, usize) -> Result<W, Trouble> + Send + Sync + 'static {
        move |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let t = match m {
                "eth_blockNumber" => "\"0x20\"".to_string(),
                "eth_getTransactionCount" => "\"0x3\"".to_string(),
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                "eth_estimateGas" => "\"0x5208\"".to_string(),
                "eth_getBalance" => "\"0xffffffffffffffff\"".to_string(),
                "eth_getCode" => "\"0x\"".to_string(),
                "eth_sendRawTransaction" if refuse => return Err(says(-32000, "replacement transaction underpriced")),
                "eth_sendRawTransaction" => {
                    let raw = match p { Value::Arr(a) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(), _ => String::new() };
                    let h = hexform::encode(&galeed::cryptox::keccak256(&galeed_anchor::codehash::hex_bytes(&raw).unwrap()));
                    raws.lock().unwrap().push(raw);
                    format!("\"{h}\"")
                }
                "eth_getTransactionReceipt" => match raws.lock().unwrap().last() {
                    Some(raw) => format!(r#"{{"status":"0x1","transactionHash":"{}","blockNumber":"0x20"}}"#, settle::raw_hash(raw)),
                    None => "null".to_string(),
                },
                _ => "null".to_string(),
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        }
    }

    #[test]
    fn a_valued_send_notes_its_hash_only_once_a_node_took_it_and_signs_with_the_fees_it_was_priced_at() {
        let _r = room("valued");
        let key = Privkey::from_bytes(&[7; 32]).unwrap();
        let call = tx::Call::WithValue { to: [9; 20], value: 5, data: vec![1] };
        let priced = galeed_chain::send::Fees { gas_limit: 60_000, ..galeed_chain::send::fees_of(Some(77), None) };
        let notes = std::cell::RefCell::new(Vec::<String>::new());
        let note = |h: &str| {
            notes.borrow_mut().push(h.to_string());
            Ok(())
        };
        let raws = Arc::new(Mutex::new(Vec::new()));
        let (n, _) = net(valued_rule(true, raws.clone()), &["a", "b"]);
        let mut weakest = consensus::SOURCING_AGREED;
        assert!(n.send_call_noted(&eps(), 5, &key, &call, Some(Priced { fees: priced, rest: false }), &note, &mut weakest).is_err());
        assert!(notes.borrow().is_empty(), "victim: a deposit no node took keeps a hash that never lands and greys its lane for good");
        let (n, _) = net(valued_rule(false, raws.clone()), &["a", "b"]);
        let got = n.send_call_noted(&eps(), 5, &key, &call, Some(Priced { fees: priced, rest: false }), &note, &mut weakest);
        assert!(got.is_ok(), "{got:?}");
        let raw = raws.lock().unwrap().last().cloned().unwrap();
        assert_eq!(*notes.borrow(), vec![settle::raw_hash(&raw)], "the hash the node took is noted once");
        let bytes = galeed_anchor::codehash::hex_bytes(&raw).unwrap();
        let fields = galeed::rlp::decode(&bytes[1..]).unwrap();
        let items = fields.list().unwrap();
        let word = |i: usize| items[i].bytes().unwrap().iter().fold(0u128, |a, b| (a << 8) | u128::from(*b));
        assert_eq!((word(2), word(3), word(4), word(6)), (u128::from(priced.priority), u128::from(priced.max_fee), 60_000, 5), "victim: 'all' priced at one reading and re-priced at another is refused for want of funds");
    }

    #[derive(Clone, Default)]
    struct Pool {
        latest: u64,
        pending: u64,
        holds: Vec<String>,
        lands: bool,
        silent: bool,
        no_lookup: bool,
    }

    fn at(latest: u64, pending: u64) -> Pool {
        Pool { latest, pending, ..Pool::default() }
    }

    type Raws = Arc<Mutex<Vec<String>>>;

    fn pools(both: [Pool; 2]) -> (Net, Raws) {
        let raws = Raws::default();
        let (seen, both) = (raws.clone(), Arc::new(Mutex::new(both)));
        let rule = move |name: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let both = both.lock().unwrap();
            let p0 = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let i = usize::from(name == "b");
            let hash_of = |raw: &String| settle::raw_hash(raw);
            let t = match m {
                "eth_chainId" => "\"0x5\"".to_string(),
                "eth_getTransactionCount" if both[i].silent => return Err(says(-32000, "busy")),
                "eth_getTransactionCount" => format!("\"0x{:x}\"", if json::canonical_text(p).contains("pending") { both[i].pending } else { both[i].latest }),
                "eth_blockNumber" => "\"0x20\"".to_string(),
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                "eth_estimateGas" => "\"0x5208\"".to_string(),
                "eth_getBalance" => "\"0xffffffffffffffff\"".to_string(),
                "eth_getCode" => "\"0x\"".to_string(),
                "eth_getTransactionByHash" if both[i].no_lookup => return Err(says(-32601, "no such method")),
                "eth_getTransactionByHash" => match both[i].holds.iter().find(|r| hash_of(r) == p0) {
                    Some(raw) => {
                        let (tx, from) = send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(raw).unwrap()).unwrap();
                        format!("{{\"blockHash\":null,\"blockNumber\":null,\"from\":\"{}\",\"hash\":\"{p0}\",\"nonce\":\"0x{:x}\"}}", hexform::encode(&from), tx.nonce)
                    }
                    None => "null".to_string(),
                },
                "eth_sendRawTransaction" => {
                    seen.lock().unwrap().push(p0.clone());
                    format!("\"{}\"", hash_of(&p0))
                }
                "eth_getTransactionReceipt" if both[i].lands && seen.lock().unwrap().iter().any(|r| hash_of(r) == p0) => format!(r#"{{"status":"0x1","transactionHash":"{p0}","blockNumber":"0x20"}}"#),
                _ => "null".to_string(),
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        };
        (net(rule, &["a", "b"]).0, raws)
    }

    fn numbers_of(raws: &Raws) -> Vec<u64> {
        raws.lock().unwrap().iter().map(|r| send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(r).unwrap()).unwrap().0.nonce).collect()
    }

    struct Room(std::path::PathBuf, Acting);

    fn room(tag: &str) -> Room {
        let d = held_dir(tag);
        let acting = acting_as(Some((&d, "0xaa")));
        Room(d, acting)
    }

    impl Drop for Room {
        fn drop(&mut self) {
            let _ = &self.1;
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sender() -> Privkey {
        Privkey::from_bytes(&[0x31; 32]).unwrap()
    }

    const SENDS: [&str; 4] = ["a call", "the rest of a key's balance", "a draw", "a take-up signed ahead"];

    fn number_taken(road: &str, n: &Net, raws: &Raws, id: u8) -> u64 {
        let (e, key, mut w) = (eps(), sender(), consensus::SOURCING_AGREED);
        let fees = Fees { gas_limit: 60_000, ..send::fees_of(Some(77), None) };
        match road {
            "a call" => drop(n.send_call(&e, 5, &key, &tx::Call::Venue { venue: [id; 20], data: vec![id] }, &mut w)),
            "the rest of a key's balance" => drop(crate::succession::sweep_send(n, &e, 5, &key, &[id; 20], 1_000, fees, &mut w, &mut |_| ())),
            "a draw" => drop(crate::v4::draw_send(n, &e, 5, std::slice::from_ref(&key), &[id; 20], &[id], None)),
            _ => return n.plan_later(&e, 5, &key.address(), 60_000, &mut w).expect("planned").nonce,
        }
        *numbers_of(raws).last().expect("it went out")
    }

    fn signed_at(id: u8, nonce: u64) -> (InFlight, String) {
        let (key, call) = (sender(), tx::Call::Venue { venue: [id; 20], data: vec![id] });
        let fees = Fees { gas_limit: 60_000, ..send::fees_of(Some(1), Some(1)) };
        let signed = tx::sign_and_encode(&key, &plan_of(5, nonce, &fees), &call).unwrap();
        let f = InFlight { call, chain: 5, sender: hexform::encode(&key.address()), nonce, fees, hashes: vec![hexform::encode(&signed.tx_hash)], rest: Vec::new() };
        (f, signed.raw_hex())
    }

    #[test]
    fn every_road_takes_the_empty_number_a_node_alone_counts_past() {
        let taken = |tag: &str, both: &dyn Fn() -> [Pool; 2]| {
            SENDS.map(|road| {
                let _r = room(tag);
                let (n, raws) = pools(both());
                (road, number_taken(road, &n, &raws, 1))
            })
        };
        assert_eq!(taken("alone", &|| [at(5, 6), at(5, 5)]), SENDS.map(|road| (road, 5)), "victim: a judge or a guild whose earlier transaction a node knew and let go, and whose every later one says it is sent and never gets into a block");
        assert_eq!(taken("two", &|| [at(5, 6), at(5, 6)]), SENDS.map(|road| (road, 6)), "two nodes count it");
    }

    #[test]
    fn what_this_key_sent_before_and_a_node_still_has_keeps_its_number_on_every_road() {
        for road in SENDS {
            for shows in [true, false] {
                let _r = room("before");
                let (f, raw) = signed_at(9, 5);
                put_in_flight(&f).unwrap();
                let (n, raws) = pools([Pool { holds: if shows { vec![raw] } else { Vec::new() }, ..at(5, 6) }, at(5, 5)]);
                assert_eq!(number_taken(road, &n, &raws, 1), 6, "{road}, its node {}; victim: one whose good transaction is replaced by the next", if shows { "showing it" } else { "only counting it" });
            }
            let _r = room("dropped");
            put_in_flight(&signed_at(9, 5).0).unwrap();
            let (n, raws) = pools([at(5, 5), at(5, 5)]);
            assert_eq!(number_taken(road, &n, &raws, 1), 5, "{road}: held by no node, it gives its number up");
        }
    }

    #[test]
    fn what_follows_a_landed_send_takes_the_next_number_while_the_nodes_still_count_as_before() {
        for road in SENDS {
            let _r = room("landed");
            let _round = galeed_chain::phase::open();
            let (n, raws) = pools([Pool { lands: true, ..at(5, 5) }, Pool { lands: true, ..at(5, 5) }]);
            assert_eq!(number_taken("a call", &n, &raws, 1), 5);
            assert!(in_flight_rows().is_empty(), "landed: off the record");
            assert_eq!(number_taken(road, &n, &raws, 2), 6, "{road}; victim: a judge whose old key keeps its balance, the second send refused for a number already used");
        }
    }

    #[test]
    fn what_an_old_key_moves_out_is_on_the_record_until_it_lands() {
        let _r = room("sweep");
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        assert_eq!(number_taken(SENDS[1], &n, &raws, 1), 5);
        let rows: Vec<InFlight> = in_flight_rows().iter().filter_map(InFlight::of).collect();
        assert_eq!(rows.iter().map(|f| (f.nonce, f.hashes.clone())).collect::<Vec<_>>(), [(5, vec![settle::raw_hash(&raws.lock().unwrap()[0])])], "victim: one whose next send takes the number of the balance still on its way");
        let (n, raws) = pools([Pool { lands: true, ..at(5, 5) }, Pool { lands: true, ..at(5, 5) }]);
        let _ = std::fs::remove_file(in_flight_path().unwrap());
        assert_eq!(number_taken(SENDS[1], &n, &raws, 1), 5);
        assert!(in_flight_rows().is_empty(), "landed: off the record");
    }

    #[test]
    fn a_send_raised_or_handed_over_behind_an_empty_number_is_refused_by_name_and_nothing_moves() {
        let refusal = |v: &Value| (v.get(names::K_REASON).and_then(Value::as_str).map(str::to_string), v.get(names::K_DETAIL).and_then(Value::as_str).map(str::to_string));
        let named = (Some("E_NONCE_GAP".to_string()), Some("nextNonce=5 nonce=6".to_string()));
        let (e, key) = (eps(), sender());
        let _r = room("gap");
        let (f, raw) = signed_at(9, 6);
        put_in_flight(&f).unwrap();
        let before = in_flight_rows();
        let resend = |n: &Net| n.resend(&e, 5, &key, &f.hashes[0], u128::MAX);
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        let got = resend(&n).unwrap_err();
        assert_eq!(refusal(&got), named, "{got:?} victim: one told a transaction is on its way that can never get into a block");
        assert_eq!((raws.lock().unwrap().len(), in_flight_rows() == before), (0, true), "nothing broadcast, the record as it was");

        let me = hexform::encode(&key.address());
        let request = crate::succession::Request { to: me.clone(), holder: hexform::encode(&[0x55; 20]), chain: 5, raw: galeed_anchor::codehash::hex_bytes(&raw).unwrap() };
        let hand = |n: &Net| crate::v4::request_in_line(n, &e, 5, &crate::v4::Taker::Request(&request), &me);
        let refused = hand(&n).unwrap_err();
        assert_eq!((refusal(&refused), refused.get(names::RD_TO).and_then(Value::as_str)), (named, Some(me.as_str())), "the same words, with the key that signed it");

        let (n, raws) = pools([at(5, 5), Pool { silent: true, ..Pool::default() }]);
        assert!(hand(&n).is_ok(), "a node that did not say is not taken for a gap");
        let _ = resend(&n);
        assert_eq!(numbers_of(&raws), [6], "nor does it stop a raise");
        let (n, _) = pools([at(6, 6), at(6, 6)]);
        assert!(hand(&n).is_ok(), "no gap");
        put_in_flight(&f).unwrap();
        let (n, raws) = pools([at(6, 6), at(6, 6)]);
        let _ = resend(&n);
        assert_eq!(numbers_of(&raws), [6], "no gap: raised as before");

        let _q = room("gap-filled");
        let (g, first) = signed_at(8, 5);
        put_in_flight(&f).unwrap();
        put_in_flight(&g).unwrap();
        let (n, raws) = pools([Pool { holds: vec![first], ..at(5, 6) }, at(5, 5)]);
        let _ = resend(&n);
        assert_eq!(numbers_of(&raws), [6], "the one before it is out, held by one node");
    }

    type Seen = Arc<Mutex<Vec<(String, bool)>>>;

    fn watched(taken: [bool; 2]) -> (Net, Seen) {
        let (at, seen) = (in_flight_path().unwrap(), Seen::default());
        let kept = seen.clone();
        let rule = move |name: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let t = match m {
                "eth_chainId" => "\"0x5\"".to_string(),
                "eth_getTransactionCount" => "\"0x5\"".to_string(),
                "eth_blockNumber" => "\"0x20\"".to_string(),
                "eth_getBlockByNumber" => "{\"number\":\"0x20\",\"baseFeePerGas\":\"0x10\",\"timestamp\":\"0x1\"}".to_string(),
                "eth_feeHistory" => "{\"reward\":[[\"0x2\"]],\"baseFeePerGas\":[\"0x10\"],\"oldestBlock\":\"0x1\"}".to_string(),
                "eth_estimateGas" => "\"0x5208\"".to_string(),
                "eth_getBalance" => "\"0xffffffffffffffff\"".to_string(),
                "eth_getCode" => "\"0x\"".to_string(),
                "eth_sendRawTransaction" => {
                    let raw = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_string();
                    let hash = settle::raw_hash(&raw);
                    let held = rows_at(&at).iter().filter_map(InFlight::of).any(|f| f.hashes.contains(&hash));
                    kept.lock().unwrap().push((hash.clone(), held));
                    if !taken[usize::from(name == "b")] {
                        return Err(late());
                    }
                    format!("\"{hash}\"")
                }
                _ => "null".to_string(),
            };
            Ok(wire::parse(t.as_bytes()).unwrap())
        };
        (net(rule, &["a", "b"]).0, seen)
    }

    const DIRECT: [&str; 5] = ["a call", "the rest of a key's balance", "a draw", "a take-up handed over", "a raise"];

    fn directly(road: &str, n: &Net) {
        let (e, key) = (eps(), sender());
        match road {
            "a take-up handed over" => {
                let (f, raw) = signed_at(9, 5);
                drop(n.hand_kept(&e, 5, &key.address(), &f.call, f.fees, 5, &raw));
            }
            "a raise" => {
                let (f, _) = signed_at(9, 5);
                put_in_flight(&f).unwrap();
                drop(n.resend(&e, 5, &key, &f.hashes[0], u128::MAX));
            }
            road => {
                let (mut w, fees) = (consensus::SOURCING_AGREED, Fees { gas_limit: 60_000, ..send::fees_of(Some(77), None) });
                match road {
                    "a call" => drop(n.send_call(&e, 5, &key, &tx::Call::Venue { venue: [1; 20], data: vec![1] }, &mut w)),
                    "a draw" => drop(crate::v4::draw_send(n, &e, 5, std::slice::from_ref(&key), &[1; 20], &[1], None)),
                    _ => drop(crate::succession::sweep_send(n, &e, 5, &key, &[1; 20], 1_000, fees, &mut w, &mut |_| ())),
                }
            }
        }
    }

    #[test]
    fn a_send_is_on_the_record_before_a_node_is_given_it_and_off_it_when_none_takes_it() {
        let of = |f: &InFlight| f.hashes.clone();
        for road in DIRECT {
            for taken in [[true, true], [false, true], [false, false]] {
                let _r = room("first");
                let (n, seen) = watched(taken);
                directly(road, &n);
                let seen = seen.lock().unwrap().clone();
                assert!(!seen.is_empty() && seen.iter().all(|(_, held)| *held), "{road} {taken:?} · victim: one whose machine stops between the two and who, finding no word of the first, does it again: {seen:?}");
                let rows: Vec<InFlight> = in_flight_rows().iter().filter_map(InFlight::of).collect();
                if taken == [false, false] && road != "a raise" {
                    assert!(rows.is_empty(), "{road}: no node took it, so nothing is waited for");
                } else {
                    assert_eq!(rows.iter().map(|f| of(f).last().cloned()).collect::<Vec<_>>(), [Some(seen[0].0.clone())], "{road} {taken:?}: held by one node, it stays until it lands");
                }
            }
        }
    }

    #[test]
    fn a_send_no_node_takes_leaves_the_record_as_it_was_the_earlier_one_at_its_number_with_it() {
        for road in ["a call", "the rest of a key's balance", "a draw", "a take-up handed over"] {
            let _r = room("row-back");
            for (id, nonce) in [(6, 3), (8, 5), (7, 4)] {
                put_in_flight(&signed_at(id, nonce).0).unwrap();
            }
            let before = in_flight_rows();
            let (n, seen) = watched([false, false]);
            directly(road, &n);
            assert!(seen.lock().unwrap().iter().all(|(_, held)| *held) && !seen.lock().unwrap().is_empty(), "{road}: given out, its own row in place");
            assert_eq!(in_flight_rows(), before, "{road} · victim: the one whose earlier transaction no node holds, and whose wallet page says nothing of it once a later send at its number is refused everywhere");

            let (n, seen) = watched([true, true]);
            directly(road, &n);
            let rows: Vec<InFlight> = in_flight_rows().iter().filter_map(InFlight::of).collect();
            let last = seen.lock().unwrap().last().unwrap().0.clone();
            assert_eq!(rows.iter().filter(|f| f.nonce == 5).map(|f| f.hashes.clone()).collect::<Vec<_>>(), [vec![last]], "{road}: taken by a node, the number is the later one's");
        }
    }

    #[test]
    fn only_the_row_this_send_wrote_is_taken_back() {
        let _r = room("row-own");
        let (old, mine, other) = (signed_at(8, 5).0, signed_at(9, 5).0, signed_at(7, 5).0);
        put_in_flight(&old).unwrap();
        let stood = put_in_flight(&mine).unwrap();
        put_in_flight(&other).unwrap();
        take_back(&mine, &stood);
        assert_eq!(in_flight_rows(), [other.row()], "victim: another window's send at the same number, on its way, its row gone with this one's");
    }

    #[test]
    fn the_first_send_of_a_home_that_has_no_room_for_the_record_yet_makes_it_and_goes_out() {
        for road in ["a call", "a draw"] {
            let r = room("no-dir");
            std::fs::remove_dir_all(&r.0).unwrap();
            let (n, seen) = watched([true, true]);
            directly(road, &n);
            let seen = seen.lock().unwrap().clone();
            assert!(!seen.is_empty() && seen.iter().all(|(_, held)| *held), "{road} · victim: one who works from the command line alone, whose every anchor and registration is refused for a folder nobody made: {seen:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_send_the_record_cannot_take_goes_to_no_node() {
        use std::os::unix::fs::PermissionsExt;
        for road in ["a call", "the rest of a key's balance", "a draw", "a take-up handed over"] {
            let r = room("no-room");
            let (n, seen) = watched([true, true]);
            std::fs::set_permissions(&r.0, std::fs::Permissions::from_mode(0o500)).unwrap();
            directly(road, &n);
            std::fs::set_permissions(&r.0, std::fs::Permissions::from_mode(0o700)).unwrap();
            assert!(seen.lock().unwrap().is_empty(), "{road} · victim: one whose disk is full and whose transaction goes out with no word of it kept here");
        }
    }

    #[test]
    fn the_rest_of_a_balance_goes_again_at_what_the_price_now_leaves_of_it() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let q = |x: u128| wire::parse(format!("\"0x{x:x}\"").as_bytes()).unwrap();
        let price = Arc::new(Mutex::new((10u128.pow(16), 1_000_000_000u64)));
        let raws = Raws::default();
        let (now, kept) = (price.clone(), raws.clone());
        let (n, _) = net(
            move |_, m, p, _| {
                let first = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_string();
                match m {
                    "eth_chainId" => Ok(q(5)),
                    "eth_blockNumber" => Ok(q(100)),
                    "eth_getBlockByNumber" => Ok(wire::parse(format!(r#"{{"number":"0x64","baseFeePerGas":"0x{:x}"}}"#, now.lock().unwrap().1).as_bytes()).unwrap()),
                    "eth_getBalance" => Ok(q(now.lock().unwrap().0)),
                    "eth_estimateGas" => Ok(q(21_000)),
                    "eth_getCode" => Ok(wire::parse(b"\"0x\"").unwrap()),
                    "eth_getTransactionCount" => Ok(q(5)),
                    "eth_sendRawTransaction" => {
                        kept.lock().unwrap().push(first.clone());
                        Ok(wire::parse(format!("\"{}\"", settle::raw_hash(&first)).as_bytes()).unwrap())
                    }
                    "eth_getTransactionByHash" if kept.lock().unwrap().iter().any(|r| settle::raw_hash(r) == first) => Ok(wire::parse(format!(r#"{{"blockHash":null,"blockNumber":null,"hash":"{first}","nonce":"0x5"}}"#).as_bytes()).unwrap()),
                    "eth_getTransactionByHash" | "eth_getTransactionReceipt" => Ok(wire::parse(b"null").unwrap()),
                    _ => Err(says(-32601, "no such method")),
                }
            },
            &["a", "b"],
        );
        let _r = room("rest");
        let (e, key, me) = (eps(), sender(), hexform::encode(&sender().address()));
        let mut w = consensus::SOURCING_AGREED;
        let Ok(crate::succession::Sweep::Send { value, fees, .. }) = crate::succession::sweep_reading(&n, &e, 5, &key.address(), &[2; 20], &mut w) else { panic!("a balance to move") };
        assert!(crate::succession::sweep_send(&n, &e, 5, &key, &[2; 20], value, fees, &mut w, &mut |_| ()).is_err(), "out, not in a block");
        let sent = |raws: &Raws| {
            let raw = raws.lock().unwrap().last().cloned().unwrap();
            let (tx, _) = send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(&raw).unwrap()).unwrap();
            (tx.nonce, tx.value, u128::from(tx.max_fee) * u128::from(tx.gas), settle::raw_hash(&raw))
        };
        let first = sent(&raws);
        assert_eq!(first.1 + first.2, 10u128.pow(16));
        price.lock().unwrap().1 = 5_000_000_000;
        let cap = |tx: &str| n.check_stuck(&e, 5, &me, tx).get(names::K_RESEND).and_then(|r| r.get(names::K_CAP)).and_then(Value::as_str).and_then(|c| c.parse::<u128>().ok()).expect("a raise is offered");
        let most = cap(&first.3);
        let got = n.resend(&e, 5, &key, &first.3, most);
        let second = sent(&raws);
        assert_eq!((raws.lock().unwrap().len(), second.0, second.1), (2, 5, 10u128.pow(16) - most), "victim: a judge moving the last of an old key, whose button to send it again answers that the balance is short: {got:?}");
        assert!(second.2 > first.2, "at the price now");
        *price.lock().unwrap() = (most / 2, 50_000_000_000);
        let before = in_flight_rows();
        let refused = n.resend(&e, 5, &key, &second.3, u128::MAX).unwrap_err();
        assert_eq!(refused.get(names::K_REASON).and_then(Value::as_str), Some("E_INSUFFICIENT_FUNDS"), "{refused:?}");
        assert_eq!((raws.lock().unwrap().len(), in_flight_rows() == before), (2, true), "nothing left over after the fee: nothing goes, the record is as it was");
    }

    #[derive(Clone, Copy, Debug)]
    struct Came {
        nonce: u64,
        max_fee: u64,
        priority: u64,
        gas: u64,
        value: u128,
    }

    struct Purse {
        balance: u128,
        data: u128,
        shows: bool,
        held: Option<Came>,
        hash: String,
        came: Vec<Came>,
    }

    impl Purse {
        fn pays(&self, tx: &Came) -> bool {
            u128::from(tx.max_fee) * u128::from(tx.gas) + self.data + tx.value <= self.balance
        }

        fn take(&mut self, raw: &str) -> Result<W, Trouble> {
            let (tx, _) = send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(raw).unwrap()).unwrap();
            let tx = Came { nonce: tx.nonce, max_fee: tx.max_fee, priority: tx.max_priority_fee, gas: tx.gas, value: tx.value };
            self.came.push(tx);
            let tenth_more = |new: u64, old: u64| u128::from(new) * 10 >= u128::from(old) * 11;
            match &self.held {
                Some(old) if !tenth_more(tx.max_fee, old.max_fee) || !tenth_more(tx.priority, old.priority) => Err(says(-32000, "replacement transaction underpriced")),
                _ if !self.pays(&tx) => Err(says(-32000, "insufficient funds for gas * price + value")),
                _ => {
                    self.hash = settle::raw_hash(raw);
                    self.held = Some(tx);
                    Ok(wire::parse(format!("\"{}\"", self.hash).as_bytes()).unwrap())
                }
            }
        }
    }

    const PURSE: u128 = 1_000_000_000_000_000;

    fn emptying(tag: &str, shows: bool, steps: impl FnOnce(&Net, &Arc<Mutex<Purse>>, &dyn Fn() -> Result<Rested, Value>)) {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let purse = Arc::new(Mutex::new(Purse { balance: PURSE, data: 1_000_000_000, shows, held: None, hash: String::new(), came: Vec::new() }));
        let (at, q) = (purse.clone(), |x: u128| wire::parse(format!("\"0x{x:x}\"").as_bytes()).unwrap());
        let (n, _) = net(
            move |_, m, p, _| {
                let first = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_string();
                let mut purse = at.lock().unwrap();
                match m {
                    "eth_chainId" => Ok(q(5)),
                    "eth_blockNumber" => Ok(q(100)),
                    "eth_getBlockByNumber" => Ok(wire::parse(br#"{"number":"0x64","baseFeePerGas":"0x3b9aca00"}"#).unwrap()),
                    "eth_getBalance" => Ok(q(purse.balance)),
                    "eth_estimateGas" => Ok(q(21_000)),
                    "eth_getCode" if first.eq_ignore_ascii_case(&hexform::encode(&sender().address())) => Ok(wire::parse(b"\"0x\"").unwrap()),
                    "eth_getCode" => Ok(wire::parse(b"\"0x6080\"").unwrap()),
                    "eth_call" => Ok(wire::parse(format!("\"0x{:064x}\"", purse.data).as_bytes()).unwrap()),
                    "eth_getTransactionCount" => Ok(q(5)),
                    "eth_sendRawTransaction" => purse.take(&first),
                    "eth_getTransactionByHash" if purse.shows && purse.hash == first => Ok(wire::parse(format!(r#"{{"blockHash":null,"blockNumber":null,"hash":"{first}","nonce":"0x5"}}"#).as_bytes()).unwrap()),
                    "eth_getTransactionByHash" | "eth_getTransactionReceipt" => Ok(wire::parse(b"null").unwrap()),
                    _ => Err(says(-32601, "no such method")),
                }
            },
            &["a", "b"],
        );
        let _r = room(tag);
        let go = || {
            let mut w = consensus::SOURCING_AGREED;
            let Ok(crate::succession::Sweep::Send { value, fees, .. }) = crate::succession::sweep_reading(&n, &eps(), 5, &sender().address(), &[2; 20], &mut w) else { panic!("a balance to move") };
            crate::succession::sweep_send(&n, &eps(), 5, &sender(), &[2; 20], value, fees, &mut w, &mut |_| ())
        };
        steps(&n, &purse, &go);
    }

    #[test]
    fn a_balance_moved_whole_that_the_risen_data_charge_strands_is_replaced_by_the_next_press() {
        for shows in [false, true] {
            emptying(if shows { "purse-shown" } else { "purse-unshown" }, shows, |_, purse, go| {
                assert!(go().is_err(), "taken, and in no block");
                purse.lock().unwrap().data = 2_100_000_000;
                assert_eq!(reason(&go().unwrap_err()), Some(names::R_RECEIPT), "shown {shows}; victim: one who emptied a balance on Base and whose transaction hangs: every press after it is refused as underpriced");
                let p = purse.lock().unwrap();
                let (first, now) = (&p.came[0], &p.came[1]);
                assert_eq!(p.came.len(), 2, "one more, and the pool took it");
                assert!(now.nonce == first.nonce && now.max_fee > first.max_fee && now.value < first.value && p.pays(now), "{now:?}");
                assert!(first.value - now.value < first.value / 5, "all but the fee still goes: {} {}", first.value, now.value);
            });
        }
    }

    #[test]
    fn a_balance_moved_whole_that_can_still_be_paid_is_waited_on() {
        emptying("purse-waits", true, |_, purse, go| {
            assert!(go().is_err());
            purse.lock().unwrap().data = 900_000_000;
            assert!(go().is_err());
            assert_eq!(purse.lock().unwrap().came.len(), 1, "only slow: nothing else is signed; victim: one who pays a higher price for nothing");
        });
    }

    #[test]
    fn the_button_that_sends_it_again_is_offered_once_the_charge_strands_it_and_goes_through() {
        emptying("purse-button", true, |n, purse, go| {
            assert!(go().is_err());
            let (first, me) = (purse.lock().unwrap().hash.clone(), hexform::encode(&sender().address()));
            let offer = |tx: &str| n.check_stuck(&eps(), 5, &me, tx).get(names::K_RESEND).and_then(|r| r.get(names::K_OFFER)).and_then(Value::as_str).unwrap_or_default().to_string();
            assert_eq!(offer(&first), names::OFFER_NOT_ABOVE, "payable: nothing to press");
            purse.lock().unwrap().data = 2_100_000_000;
            assert_eq!(offer(&first), names::OFFER_RESEND, "victim: one told the price is still within the cap while the transaction can no longer be paid");
            assert_eq!(reason(&n.resend(&eps(), 5, &sender(), &first, u128::MAX).unwrap_err()), Some(names::R_RECEIPT), "taken by the pool, not yet in a block");
            assert!(purse.lock().unwrap().hash != first);
        });
    }

    #[test]
    fn a_price_too_low_to_replace_names_the_one_in_the_way_and_each_press_raises_it() {
        emptying("purse-in-the-way", false, |_, purse, go| {
            assert!(go().is_err());
            let first = {
                let mut p = purse.lock().unwrap();
                p.data = 2_100_000_000;
                p.held.as_mut().unwrap().max_fee *= 100;
                p.hash.clone()
            };
            let said = go().unwrap_err();
            assert_eq!((said.get(names::K_TOKEN).and_then(Value::as_str), said.get(names::K_TX_HASH).and_then(Value::as_str)), (Some(names::R_IN_THE_WAY), Some(first.as_str())), "victim: one told only the node's words, who presses the same thing again and again: {said:?}");
            assert!(go().is_err());
            let p = purse.lock().unwrap();
            assert!(p.came[2].max_fee > p.came[1].max_fee && p.came[1].max_fee > p.came[0].max_fee, "each at more than the last");
        });
    }

    #[test]
    fn clearing_a_delegation_is_priced_by_the_chain_and_by_the_fixed_figure_only_where_it_gives_none() {
        for (form, estimate, want) in [("priced", Some(60_000u64), 90_000u128), ("another gas count", Some(400_000), 600_000), ("no estimate", None, 50_000), ("the list left out", Some(21_000), 50_000)] {
            let raws = Raws::default();
            let (kept, calls) = (raws.clone(), Arc::new(Mutex::new(Vec::<Value>::new())));
            let seen = calls.clone();
            let q = |x: u128| wire::parse(format!("\"0x{x:x}\"").as_bytes()).unwrap();
            let (n, _) = net(
                move |_, m, p, _| {
                    let first = p.as_arr().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
                    match m {
                        "eth_chainId" => Ok(q(5)),
                        "eth_blockNumber" => Ok(q(32)),
                        "eth_getBlockByNumber" => Ok(wire::parse(br#"{"number":"0x20","baseFeePerGas":"0x10","timestamp":"0x1"}"#).unwrap()),
                        "eth_feeHistory" => Ok(wire::parse(br#"{"reward":[["0x2"]]}"#).unwrap()),
                        "eth_getTransactionCount" => Ok(q(5)),
                        "eth_getBalance" => Ok(q(10u128.pow(18))),
                        "eth_getCode" if first.as_str().is_some_and(|a| a.eq_ignore_ascii_case(&hexform::encode(&sender().address()))) => Ok(wire::parse(format!("\"0xef0100{}\"", "11".repeat(20)).as_bytes()).unwrap()),
                        "eth_getCode" => Ok(wire::parse(b"\"0x\"").unwrap()),
                        "eth_estimateGas" => {
                            let listed = first.get("authorizationList").is_some();
                            seen.lock().unwrap().push(first);
                            match estimate {
                                Some(n) if listed => Ok(q(u128::from(n))),
                                Some(_) => Ok(q(21_000)),
                                None => Err(says(-32602, "invalid argument 0: unknown field")),
                            }
                        }
                        "eth_sendRawTransaction" => {
                            let raw = first.as_str().unwrap_or_default().to_string();
                            let h = settle::raw_hash(&raw);
                            kept.lock().unwrap().push(raw);
                            Ok(wire::parse(format!("\"{h}\"").as_bytes()).unwrap())
                        }
                        "eth_getTransactionReceipt" => Ok(wire::parse(format!(r#"{{"status":"0x1","transactionHash":"{}","blockNumber":"0x20"}}"#, first.as_str().unwrap_or_default()).as_bytes()).unwrap()),
                        _ => Ok(wire::parse(b"null").unwrap()),
                    }
                },
                &["a", "b"],
            );
            let _r = room("clear");
            let face = crate::v1::clear_delegation_on(&n, &eps(), 5, &sender());
            assert_eq!(face.get(names::K_OK), Some(&Value::Bool(true)), "{form}: {face:?}");
            let raw = galeed_anchor::codehash::hex_bytes(&raws.lock().unwrap()[0]).unwrap();
            let body = galeed::rlp::decode(&raw[1..]).unwrap();
            let gas = body.list().unwrap()[4].bytes().unwrap().iter().fold(0u128, |a, b| (a << 8) | u128::from(*b));
            assert_eq!(gas, want, "{form} · victim: one on a chain that counts gas anew, whose clearing runs out at a fixed figure and is charged all the same");
            let calls = calls.lock().unwrap();
            let asked = calls.iter().find_map(|c| c.get("authorizationList").and_then(Value::as_arr).and_then(|a| a.first()).cloned()).expect("the authorization goes with the question");
            assert_eq!((asked.get("nonce").and_then(Value::as_str), asked.get("address").and_then(Value::as_str)), (Some("0x6"), Some(hexform::encode(&[0u8; 20]).as_str())), "{form}");
        }
    }

    #[test]
    fn the_same_send_pressed_again_waits_for_the_one_on_its_way_on_every_road() {
        for road in ["a call", "a draw"] {
            let _r = room("again");
            let (n, raws) = pools([at(5, 5), at(5, 5)]);
            number_taken(road, &n, &raws, 1);
            let held = raws.lock().unwrap().clone();
            let (n, raws) = pools([Pool { holds: held, ..at(5, 6) }, at(5, 6)]);
            raws.lock().unwrap().push(signed_at(9, 5).1);
            assert_eq!((number_taken(road, &n, &raws, 1), raws.lock().unwrap().len()), (5, 1), "{road} · victim: a judge or a guild who pressed again after three minutes and paid for a second one the venue turns back");
        }
        let _r = room("again-dropped");
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        assert_eq!((number_taken("a draw", &n, &raws, 1), number_taken("a draw", &n, &raws, 1), numbers_of(&raws)), (5, 5, vec![5, 5]), "let go by every node: it goes out anew at its own number; victim: two parties whose guild's draw waits for good on one no node has");
        let four = |f: InFlight| InFlight { hashes: f.hashes.iter().cloned().chain((1..=3u8).map(|i| hexform::encode(&[i; 32]))).collect(), ..f };
        let _r = room("again-spent");
        put_in_flight(&four(signed_at(1, 5).0)).unwrap();
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        assert_eq!(number_taken("a draw", &n, &raws, 1), 5, "raised as often as it goes and let go: the number is empty and the new one takes it");
        let _r = room("again-void");
        put_in_flight(&signed_at(1, 5).0).unwrap();
        let (n, raws) = pools([at(6, 6), at(6, 6)]);
        assert_eq!(number_taken("a draw", &n, &raws, 1), 6, "its number went to another: it can never land, and the new one goes out in the same press");
        let _r = room("again-landed");
        let (f, raw) = signed_at(1, 5);
        put_in_flight(&f).unwrap();
        let (n, raws) = pools([Pool { lands: true, ..at(6, 6) }, Pool { lands: true, ..at(6, 6) }]);
        raws.lock().unwrap().push(raw);
        assert_eq!((number_taken("a draw", &n, &raws, 1), raws.lock().unwrap().len()), (6, 2), "landed long ago and never taken off the record; victim: two parties whose second draw is said to be sent by an earlier one");
        let paused = tx::Call::SetStatus { active: false, registry: [7; 20] };
        for (now, want) in [(6, 5), (7, 7)] {
            let _r = room("again-paused");
            let fees = Fees { gas_limit: 60_000, ..send::fees_of(Some(1), Some(1)) };
            let signed = tx::sign_and_encode(&sender(), &plan_of(5, 5, &fees), &paused).unwrap();
            put_in_flight(&InFlight { call: paused.clone(), chain: 5, sender: hexform::encode(&sender().address()), nonce: 5, fees, hashes: vec![hexform::encode(&signed.tx_hash)], rest: Vec::new() }).unwrap();
            let (n, raws) = pools([Pool { lands: true, ..at(now, now) }, Pool { lands: true, ..at(now, now) }]);
            raws.lock().unwrap().push(signed.raw_hex());
            let mut w = consensus::SOURCING_AGREED;
            assert!(n.send_call(&eps(), 5, &sender(), &paused, &mut w).is_ok());
            assert_eq!(*numbers_of(&raws).last().unwrap(), want, "at {now}: a pause that landed unseen answers the same press, and one after a resume goes out; victim: a judge told the seat is paused while it still takes cases");
        }
        let _r = room("again-head");
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        let (e, me) = (eps(), hexform::encode(&sender().address()));
        number_taken("a draw", &n, &raws, 1);
        let held = raws.lock().unwrap().clone();
        let (n, _) = pools([Pool { holds: held, ..at(5, 6) }, at(5, 6)]);
        assert!(n.see_venue_call(&e, 5, &me, &[1; 20], &[1]).is_err(), "one of the same venue and seat is still out");
        for (venue, head) in [([2; 20], [1]), ([1; 20], [2])] {
            assert_eq!(n.see_venue_call(&e, 5, &me, &venue, &head), Ok(()), "another venue, another seat");
        }
    }

    #[test]
    fn a_send_on_the_record_that_no_node_was_given_goes_out_once_and_one_a_node_has_never_twice() {
        let laid = |both: [Pool; 2]| {
            put_in_flight(&signed_at(1, 5).0).unwrap();
            pools(both)
        };
        for road in ["a call", "a draw"] {
            let _r = room("never-given");
            let (n, raws) = laid([at(5, 5), at(5, 5)]);
            assert_eq!((number_taken(road, &n, &raws, 1), numbers_of(&raws)), (5, vec![5]), "{road} · victim: a judge whose machine stopped before any node had the payout registration, told ever after that it is sent");
            let rows: Vec<InFlight> = in_flight_rows().iter().filter_map(InFlight::of).collect();
            assert_eq!(rows.iter().map(|f| (f.nonce, f.hashes.clone())).collect::<Vec<_>>(), [(5, vec![settle::raw_hash(&raws.lock().unwrap()[0])])], "{road}: one row, the one that went out");

            let held = raws.lock().unwrap().clone();
            let (n, again) = pools([Pool { holds: held, ..at(5, 6) }, at(5, 5)]);
            again.lock().unwrap().push(signed_at(9, 5).1);
            number_taken(road, &n, &again, 1);
            assert_eq!(again.lock().unwrap().len(), 1, "{road} · victim: one who pressed again with the first on its way and pays for a second");

            let _r = room("never-given-counted");
            let (n, raws) = laid([at(5, 6), at(5, 5)]);
            raws.lock().unwrap().push(signed_at(9, 5).1);
            number_taken(road, &n, &raws, 1);
            assert_eq!(raws.lock().unwrap().len(), 1, "{road}: a node that counts it and does not show it has it");

            let _r = room("never-given-silent");
            let (n, raws) = laid([Pool { silent: true, ..Pool::default() }, at(5, 5)]);
            assert_eq!((number_taken(road, &n, &raws, 1), numbers_of(&raws)), (5, vec![5]), "{road}: one node says nothing: at the same number, so at most one lands");

            let deaf = || Pool { silent: true, no_lookup: true, ..Pool::default() };
            let _r = room("never-given-one-down");
            let (n, raws) = laid([deaf(), at(5, 5)]);
            raws.lock().unwrap().push(signed_at(9, 5).1);
            number_taken(road, &n, &raws, 1);
            assert_eq!(raws.lock().unwrap().len(), 1, "{road}: of two nodes one is down: one word that none holds it is not enough, the first is waited for");

            let _r = room("never-given-unasked");
            let (n, raws) = laid([Pool { no_lookup: true, ..at(5, 5) }, Pool { no_lookup: true, ..at(5, 5) }]);
            raws.lock().unwrap().push(signed_at(9, 5).1);
            number_taken(road, &n, &raws, 1);
            assert_eq!(raws.lock().unwrap().len(), 1, "{road}: no node says it lacks the first: waited for");

            let _r = room("never-given-taken");
            let (n, raws) = laid([at(6, 6), at(6, 6)]);
            assert_eq!((number_taken(road, &n, &raws, 1), numbers_of(&raws)), (6, vec![6]), "{road}: its number went to another");
        }
        let _r = room("never-given-landed");
        let (n, raws) = laid([Pool { lands: true, ..at(6, 6) }, Pool { lands: true, ..at(6, 6) }]);
        let first = signed_at(1, 5).1;
        raws.lock().unwrap().push(first.clone());
        let (notes, mut w) = (std::cell::RefCell::new(Vec::<String>::new()), consensus::SOURCING_AGREED);
        let note = |h: &str| {
            notes.borrow_mut().push(h.to_string());
            Ok(())
        };
        let (sent, _) = n.send_call_noted(&eps(), 5, &sender(), &tx::Call::Venue { venue: [1; 20], data: vec![1] }, None, &note, &mut w).expect("landed");
        assert_eq!((hexform::encode(&sent.tx_hash), raws.lock().unwrap().len(), in_flight_rows().len()), (settle::raw_hash(&first), 1, 0), "victim: one whose send landed while the program was closed, and who sends it a second time");
        assert_eq!(*notes.borrow(), [settle::raw_hash(&first)]);
    }

    #[test]
    fn a_send_one_node_took_without_a_word_stays_on_the_record_though_the_next_refuses_it() {
        let taken_by = |held: bool, answers: bool| {
            net(move |e, m, _, _| match (e, m) {
                ("a", names::M_SEND_RAW) => Err(late()),
                (_, names::M_SEND_RAW) => Err(says(-32000, "insufficient funds for gas * price + value")),
                ("a", settle::TX_METHOD) if !answers => Err(late()),
                ("a", settle::TX_METHOD) if held => Ok(wire::parse(br#"{"nonce":"0x3"}"#).unwrap()),
                _ => Ok(wire::parse(b"null").unwrap()),
            }, &["a", "b"]).0
        };
        assert!(taken_by(true, true).broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok(), "victim: one told nothing went out, whose transaction the first node has and puts in a block");
        for answers in [true, false] {
            assert_eq!(reason(&taken_by(false, answers).broadcast(&eps(), 5, RAW, 3, &[1; 20]).unwrap_err()), Some(names::R_SEND), "none that answers has it ({answers}): refused; victim: one whose refusal turns into three minutes of waiting because another node is down");
        }
    }

    #[test]
    fn a_send_raised_to_the_last_whose_number_went_to_another_is_void_and_off_the_record() {
        let _r = room("spent-void");
        let four = |nonce: u64| {
            let (f, _) = signed_at(9, nonce);
            InFlight { hashes: (1..=4u8).map(|i| hexform::encode(&[i; 32])).collect(), ..f }
        };
        put_in_flight(&four(5)).unwrap();
        let me = hexform::encode(&sender().address());
        let said = |n: &Net| {
            let v = n.check_stuck(&eps(), 5, &me, &hexform::encode(&[4; 32]));
            (reason(&v).map(str::to_string), v.get(names::K_RESEND).and_then(|r| r.get(names::K_OFFER)).and_then(Value::as_str).map(str::to_string))
        };
        let (n, _) = pools([at(5, 5), at(5, 5)]);
        assert_eq!((said(&n).1.as_deref(), in_flight_rows().len()), (Some(names::OFFER_SPENT), 1), "its number still open: raised as often as it goes");
        let (n, _) = pools([at(6, 6), at(6, 6)]);
        assert_eq!((said(&n).1.as_deref(), in_flight_rows().len()), (Some(names::OFFER_VOID), 0), "victim: one whose send can never land, told for good that no raise is left, and who can never do the thing again");
    }

    #[test]
    fn a_whole_balance_sent_through_a_contract_goes_again_at_what_the_price_now_leaves_of_it() {
        let _r = room("rest-call");
        let (n, raws) = pools([at(5, 5), at(5, 5)]);
        let (e, key, mut w) = (eps(), sender(), consensus::SOURCING_AGREED);
        let fees = Fees { gas_limit: 60_000, ..send::fees_of(Some(1), Some(1)) };
        let call = tx::Call::WithValue { to: [7; 20], value: u128::from(u64::MAX) - fees.cap_wei(), data: vec![9, 9] };
        drop(n.send_call_noted(&e, 5, &key, &call, Some(Priced { fees, rest: true }), &|_| Ok(()), &mut w));
        let row = in_flight_rows().iter().find_map(InFlight::of).expect("out");
        let got = n.resend(&e, 5, &key, &row.hashes[0], u128::MAX);
        let sent: Vec<send::Unsigned> = raws.lock().unwrap().iter().map(|r| send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(r).unwrap()).unwrap().0).collect();
        assert_eq!(sent.len(), 2, "victim: one who moved a whole balance to another network, whose button to send it again answers that the balance is short: {got:?}");
        assert!(sent[1].value < sent[0].value && sent[1].data == sent[0].data, "less of it, the same call");
        let row = in_flight_rows().iter().find_map(InFlight::of).expect("still out");
        assert_eq!(row.rest, sent.iter().map(|t| t.value).collect::<Vec<_>>(), "each amount beside its hash");
        let me = hexform::encode(&key.address());
        assert_eq!(sent_together(&_r.0, 5, &me, &row.hashes[0]), row.hashes, "one asking after the first is told of both");
        assert_eq!(sent_together(&_r.0, 5, &me, "0xother"), ["0xother"]);
    }

    #[test]
    fn several_addresses_codes_are_asked_together() {
        let rule = |_: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            Ok(wire::parse(if m == "eth_blockNumber" { b"\"0x20\"" as &[u8] } else { b"\"0x6000\"" }).unwrap())
        };
        let (n, asked) = net_kept(rule, &["a", "b"]);
        let _a = galeed_chain::action::open(None);
        let e = eps();
        let ats: Vec<String> = (0..4).map(|i| format!("0x{:040x}", 0x10 + i)).collect();
        let states = crate::v4::codes_of(Some((&n, &e)), 5, &ats);
        assert!(states.iter().all(|s| *s == crate::v4::CodeState::Code));
        let asked = asked.lock().unwrap().clone();
        assert!(!asked.iter().any(|(_, m)| m == "eth_getCode"), "逐个读码又上网");
        assert_eq!(asked.iter().filter(|(_, m)| m == BATCH).count(), 2, "每家一帖");
    }

    const RAW: &str = "0x02abcdef";

    fn echo() -> W {
        let h = galeed::cryptox::keccak256(&galeed_anchor::codehash::hex_bytes(RAW).unwrap());
        wire::parse(format!("\"{}\"", hexform::encode(&h)).as_bytes()).unwrap()
    }

    fn says(code: i64, words: &str) -> Trouble {
        Trouble::Node(format!("{{\"code\":{code},\"message\":\"{words}\"}}"))
    }

    fn sends_of(asked: &Arc<Mutex<Vec<(String, String)>>>) -> Vec<String> {
        asked.lock().unwrap().iter().filter(|(_, m)| m == names::M_SEND_RAW).map(|(e, _)| e.clone()).collect()
    }

    fn reason(v: &Value) -> Option<&str> {
        v.get(names::K_REASON).and_then(Value::as_str).map(crate::codes::word_of_str)
    }

    #[test]
    fn the_bytes_go_place_by_place_until_an_echo_matches() {
        let (n, asked) = net(|_, _, _, _| Ok(echo()), &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok());
        assert_eq!(sends_of(&asked), ["a"], "第一处回显相符即收下,不再交下一处");
        assert_eq!(n.sends.borrow().len(), 1);
        assert_eq!(n.sends.borrow()[0].get(names::T_ACCEPTED), Some(&Value::Bool(true)));
        let (n, asked) = net(|e, _, _, _| if e == "a" { Ok(wire::parse(format!("\"0x{}\"", "11".repeat(32)).as_bytes()).unwrap()) } else { Ok(echo()) }, &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok());
        assert_eq!(sends_of(&asked), ["a", "b"], "回显不符即换下一处");
    }

    #[test]
    fn a_refusal_decides_what_is_next() {
        let (n, asked) = net(|_, _, _, _| Err(says(-32000, "insufficient funds for gas * price + value")), &["a", "b"]);
        let face = n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).unwrap_err();
        assert_eq!(reason(&face), Some(names::R_SEND));
        assert_eq!(sends_of(&asked), ["a"], "实质拒即停");
        assert_eq!(n.sends.borrow()[0].get(names::T_ACCEPTED), Some(&Value::Bool(false)));
        let (n, asked) = net(|e, _, _, k| if e == "a" && k < 2 { Err(says(-32005, "rate limit exceeded")) } else { Ok(echo()) }, &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok());
        assert_eq!(sends_of(&asked), ["a", "a", "a"], "限流同处再交");
        let (n, asked) = net(|e, m, _, _| match (e, m) {
            ("a", names::M_SEND_RAW) => Err(Trouble::Transport(galeed_chain::rpc::Broke::Said("net.connect · http://a: refused".into()))),
            (_, names::M_SEND_RAW) => Ok(echo()),
            _ => Ok(wire::parse(b"null").unwrap()),
        }, &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok());
        assert_eq!(sends_of(&asked), ["a", "b"], "网络类换下一处");
    }

    #[test]
    fn already_taken_and_handed_without_an_answer_are_asked_by_hash() {
        let known = |m: &str| if m == settle::TX_METHOD { Ok(wire::parse(br#"{"nonce":"0x3"}"#).unwrap()) } else { Err(says(-32000, "already known")) };
        let (n, _) = net(move |_, m, _, _| known(m), &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok(), "已在待定且按哈希问得到:算收下");
        let (n, _) = net(|_, m, _, _| if m == settle::TX_METHOD { Ok(wire::parse(b"null").unwrap()) } else { Err(says(-32000, "nonce too low")) }, &["a", "b"]);
        assert_eq!(reason(&n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).unwrap_err()), Some(names::R_SEND), "nonce 已用且无人知:拒,不另签");
        let (n, _) = net(move |_, m, _, _| if m == settle::TX_METHOD { Ok(wire::parse(br#"{"nonce":"0x3"}"#).unwrap()) } else { Err(late()) }, &["a", "b"]);
        assert!(n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).is_ok(), "交过无答而按哈希问得到:算收下");
        let (n, _) = net(move |_, m, _, _| if m == settle::TX_METHOD { Ok(wire::parse(b"null").unwrap()) } else { Err(late()) }, &["a", "b"]);
        assert_eq!(reason(&n.broadcast(&eps(), 5, RAW, 3, &[1; 20]).unwrap_err()), Some(names::R_SEND), "交过无答且无人知:拒");
    }

    fn late() -> Trouble {
        galeed_chain::rpc::late("http://n", std::time::Duration::from_secs(1))
    }

    #[test]
    fn the_balance_gate_takes_exactly_the_cap_and_refuses_one_wei_short() {
        let (n, _) = net(|_, _, _, _| Ok(wire::parse(b"\"0x64\"").unwrap()), &["a", "b"]);
        assert!(n.funds(&eps(), 5, "0xab", 100).is_ok(), "恰好够");
        let short = n.funds(&eps(), 5, "0xab", 101).unwrap_err();
        assert_eq!((reason(&short), short.get(names::K_NEED).and_then(Value::as_str), short.get(names::K_HAVE).and_then(Value::as_str)), (Some(names::R_FUNDS), Some("101"), Some("100")));
        assert_eq!(short.get(names::K_CHAIN), Some(&Value::Int(5)), "the refusal names the chain the fee is paid on");
        assert_eq!(short.get(names::K_FUND_TO).and_then(Value::as_str), Some("122"), "a fifth more than the need of this minute; victim: one who sends exactly the amount the refusal names and is refused again a minute later");
        assert_eq!((fund_to(0), fund_to(1), fund_to(171_482_586_334) > 171_630_249_336, fund_to(u128::MAX)), (0, 2, true, u128::MAX));
        let (n, _) = net(|_, _, _, _| Err(late()), &["a", "b"]);
        assert_eq!(reason(&n.funds(&eps(), 5, "0xab", 1).unwrap_err()), Some(names::R_READ), "读不出不猜");
    }

    #[test]
    fn a_gas_limit_is_the_estimate_and_half_again_with_no_other_ceiling() {
        assert_eq!(gas_limit(0), Ok(0));
        assert_eq!(gas_limit(21_000), Ok(31_500));
        assert_eq!(gas_limit(3), Ok(5), "向上取整");
        assert_eq!(gas_limit(20_000_000), Ok(30_000_000), "victim: one on a chain that counts gas anew, refused at a number written before it did");
        assert_eq!(gas_limit(send::GAS_MAX), Ok(u64::MAX), "the last estimate a transaction's field can carry");
        for over in [send::GAS_MAX + 1, u64::MAX] {
            let r = gas_limit(over).unwrap_err();
            assert_eq!(reason(&r), Some(names::R_GAS_OVER_CAP), "{over}");
            assert_eq!(r.get(names::K_GAS), Some(&cmd::s(&over.to_string())), "past what a number here can be, its digits");
            assert_eq!(r.get(names::K_GAS_LIMIT_MAX), Some(&cmd::s(&send::GAS_MAX.to_string())));
            assert!(galeed::json::canonical(&r).is_ok());
        }
    }

    #[test]
    fn an_in_flight_row_reads_back_and_an_older_one_does_not() {
        let f = InFlight {
            call: tx::Call::SetStatus { active: true, registry: [7; 20] },
            chain: 5,
            sender: "0xab".into(),
            nonce: 3,
            fees: Fees { max_fee: 30, priority: 2, gas_limit: 21_000, from_chain: true, data: 0 },
            hashes: vec![format!("0x{}", "cd".repeat(32))],
            rest: Vec::new(),
        };
        assert_eq!(InFlight::of(&f.row()), Some(f.clone()));
        let rest = InFlight { rest: vec![7], ..f.clone() };
        assert_eq!(InFlight::of(&rest.row()), Some(rest.clone()));
        assert_eq!(InFlight::of(&InFlight { rest: vec![7, 8], ..f.clone() }.row()), None, "one amount for each hash");
        let Value::Obj(mut old) = f.row() else { unreachable!() };
        old.retain(|(k, _)| k != IN_MAX_FEE && k != IN_PRIORITY);
        old.push(("price".into(), Value::Int(30)));
        assert_eq!(InFlight::of(&Value::Obj(old)), None, "旧行读不成");
    }

    #[test]
    fn the_sends_in_flight_are_read_under_every_key_of_a_record() {
        let data = std::env::temp_dir().join(format!("galeed-in-flight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let row = |sender: &str, hash: &str| InFlight { call: tx::Call::SetStatus { active: true, registry: [7; 20] }, chain: 5, sender: sender.into(), nonce: 3, fees: Fees { max_fee: 30, priority: 2, gas_limit: 21_000, from_chain: true, data: 0 }, hashes: vec![hash.to_string()], rest: Vec::new() }.row();
        let path = galeed_store::places::machine_room(&data).join(galeed_store::places::fixed::HELD_SENDS);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rows = Value::Obj(vec![(ROWS.to_string(), Value::Arr(vec![row("0xaa", "0x01"), row("0xbb", "0x02"), row("0xcc", "0x03")]))]);
        std::fs::write(&path, json::canonical(&rows).unwrap()).unwrap();
        assert_eq!(in_flight_at(&data, "0xbb"), vec![(5, "0x02".to_string())], "一把钥只见自己的");
        assert_eq!(in_flight_of(&data, &["0xaa".to_string(), "0xbb".to_string(), "0xbb".to_string()]), vec![(5, "0x01".to_string()), (5, "0x02".to_string())], "记录诸钥各一次,别人的不算");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_panel_is_engaged_only_once_the_book_has_said_when_the_others_end() {
        let (book, root) = ("0x00000000000000000000000000000000000000b0", "0x00000000000000000000000000000000000000aa");
        let ask = |says: fn() -> Result<W, Trouble>| {
            let (n, _) = net(move |_, m, _, _| if m == "eth_call" { says() } else { Ok(wire::parse(b"\"0x5\"").unwrap()) }, &["a", "b"]);
            crate::v4::book_expires_early(&n, &eps(), 5, book, root, &[7; 32], 100)
        };
        assert_eq!(ask(|| Ok(wire::parse(format!("\"0x{}\"", "00".repeat(32)).as_bytes()).unwrap())), Ok(None), "no panel on the book yet");
        assert!(ask(|| Err(late())).is_err(), "victim: a guild that cuts its own panel short because the book did not answer");
    }

    #[test]
    fn each_offer_is_faced_by_its_own_name() {
        let f = Fees { max_fee: 30, priority: 2, gas_limit: 21_000, from_chain: true, data: 0 };
        let face = offer_face(&Offer::Resend { fees: f, base_now: 20 });
        assert_eq!((face.get(names::K_OFFER).and_then(Value::as_str), face.get(names::K_CAP).and_then(Value::as_str)), (Some(names::OFFER_RESEND), Some("630000")));
        let all = [Offer::Again { fees: f, base_now: 1 }, Offer::NotAbove { base_now: 1 }, Offer::PriceUnread, Offer::Spent, Offer::Void];
        let got: Vec<String> = all.iter().map(|o| offer_face(o).get(names::K_OFFER).and_then(Value::as_str).unwrap_or("").to_string()).collect();
        assert_eq!(got, [names::OFFER_AGAIN, names::OFFER_NOT_ABOVE, names::OFFER_PRICE_UNREAD, names::OFFER_SPENT, names::OFFER_VOID]);
    }

    #[test]
    fn each_chain_row_holds_only_the_nodes_that_said_that_chain() {
        let rule = |node: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            if m != galeed_chain::consensus::CHAIN_ID_METHOD {
                return Err(says(-1, "no"));
            }
            let id = match node {
                "n53-five" => "0x5",
                "n53-seven" => "0x7",
                _ => return Err(says(-1, "no")),
            };
            Ok(wire::parse(format!("\"{id}\"").as_bytes()).unwrap())
        };
        let (net, _) = net(rule, &["n53-five", "n53-seven", "n53-mute"]);
        let eps = net.endpoints(&[5, 7, 9]).unwrap();
        assert_eq!(eps.of(5), ["n53-five".to_string()]);
        assert_eq!(eps.of(7), ["n53-seven".to_string()]);
        assert!(eps.of(9).is_empty(), "没有节点答 9 号链,那一行空");
    }

    #[test]
    fn an_address_s_code_is_one_of_four_states_never_two_folded() {
        let rule = |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
            let addr = p.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_string();
            let said = match m {
                "eth_blockNumber" => "\"0x10\"".to_string(),
                "eth_getCode" if addr.ends_with("a1") => "\"0x6000\"".to_string(),
                "eth_getCode" if addr.ends_with("b2") => "\"0x\"".to_string(),
                _ => return Err(says(-1, "no")),
            };
            Ok(wire::parse(said.as_bytes()).unwrap())
        };
        let (net, _) = net(rule, &["n24-one", "n24-two"]);
        let table = |nodes: &str| Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":5,"endpoints":[{nodes}]}}]}}"#).as_bytes()).unwrap();
        let (eps, alone) = (table(r#""n24-one","n24-two""#), table(r#""n24-one""#));
        let line = Some((&net, &eps));
        let of = |a: &str| crate::v4::code_of(line, 5, a);
        assert_eq!(of("0x00000000000000000000000000000000000000a1"), crate::v4::CodeState::Code);
        assert_eq!(of("0x00000000000000000000000000000000000000b2"), crate::v4::CodeState::NoCode);
        assert_eq!(crate::v4::code_of(Some((&net, &alone)), 5, "0x00000000000000000000000000000000000000b2"), crate::v4::CodeState::Unread, "one node alone does not make a no");
        assert_eq!(of("0x00000000000000000000000000000000000000c3"), crate::v4::CodeState::Unread);
        assert_eq!(crate::v4::code_of(None, 5, "0x00000000000000000000000000000000000000a1"), crate::v4::CodeState::NotRead);
    }

    #[test]
    fn a_ledger_that_does_not_read_is_the_store_s_refusal_never_a_chain_read() {
        let (net, asked) = net(|_: &str, _: &str, _: &Value, _: usize| -> Result<W, Trouble> { Err(says(-1, "no")) }, &["n29-one"]);
        let dir = held_dir("n29");
        let not_a_dir = dir.join("ledger");
        std::fs::write(&not_a_dir, b"not a directory").unwrap();
        let face = crate::basisgen::seat_basis(&net, &not_a_dir, "0x00000000000000000000000000000000000000a1", 5, Some("0x00000000000000000000000000000000000000b2"), &[], None).unwrap().unwrap_err();
        assert_eq!(face.get(names::K_REASON).and_then(Value::as_str), Some(crate::codes::Reason::Store.as_str()), "{}", galeed::json::canonical_text(&face));
        assert!(asked.lock().unwrap().is_empty(), "账本读不成时不问链");
    }

    #[test]
    fn a_key_carrying_code_signs_nothing() {
        let code_of = |answer: &'static str| move |_: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            if m != "eth_getCode" {
                return Err(says(-1, "no"));
            }
            if answer.is_empty() {
                return Err(says(-1, "no"));
            }
            Ok(wire::parse(format!("\"{answer}\"").as_bytes()).unwrap())
        };
        let eps = |name: &str| Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":5,"endpoints":["{name}"]}}]}}"#).as_bytes()).unwrap();
        let from = [0x11u8; 20];
        let token = |r: Result<(), Value>| r.err().and_then(|f| f.get(names::K_TOKEN).and_then(Value::as_str).map(str::to_string));
        let (n1, _) = net(code_of("0xef0100000000000000000000000000000000000000dead"), &["n58-delegated"]);
        assert_eq!(token(n1.key_gate(&eps("n58-delegated"), 5, &from)).as_deref(), Some("key-delegated"));
        let (n2, _) = net(code_of("0x6000"), &["n58-code"]);
        assert_eq!(token(n2.key_gate(&eps("n58-code"), 5, &from)).as_deref(), Some("key-has-code"));
        let (n3, _) = net(code_of(""), &["n58-mute"]);
        assert_eq!(token(n3.key_gate(&eps("n58-mute"), 5, &from)).as_deref(), Some("key-code-unread"));
        let (n4, _) = net(code_of("0x"), &["n58-clean"]);
        assert!(n4.key_gate(&eps("n58-clean"), 5, &from).is_ok(), "无码放行");
    }

    #[test]
    fn a_draw_whose_only_key_carries_code_says_the_key_and_not_no_funds() {
        let eps = |name: &str| Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":5,"endpoints":["{name}"]}}]}}"#).as_bytes()).unwrap();
        let key = galeed::cryptox::Privkey::from_bytes(&[0x21; 32]).unwrap();
        let rule = move |_: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            match m {
                "eth_getCode" => Ok(wire::parse(br#""0xef0100000000000000000000000000000000000000dead""#).unwrap()),
                "eth_getBalance" => Ok(wire::parse(br#""0xffffffffffffffff""#).unwrap()),
                _ => Err(says(-1, "no")),
            }
        };
        let (n, _) = net(rule, &["d-coded"]);
        let got = crate::v4::draw_send(&n, &eps("d-coded"), 5, std::slice::from_ref(&key), &[0x33; 20], b"", None).unwrap_err();
        assert_eq!(got.get(names::K_TOKEN).and_then(Value::as_str), Some("key-delegated"), "victim: told to fund a key that is delegated: {}", galeed::json::canonical_text(&got));
        assert_eq!(got.get(names::K_REASON).and_then(Value::as_str), Some(crate::codes::Reason::SendRefused.as_str()));
        assert_eq!(crate::cmd::exit_of(&got), crate::codes::Reason::SendRefused.exit());
    }

    #[test]
    fn a_draw_says_no_funds_only_where_every_balance_was_read() {
        let eps = |name: &str| Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":5,"endpoints":["{name}"]}}]}}"#).as_bytes()).unwrap();
        let key = galeed::cryptox::Privkey::from_bytes(&[0x21; 32]).unwrap();
        let rule = |balance: &'static str| move |_: &str, m: &str, _: &Value, _: usize| -> Result<W, Trouble> {
            match m {
                "eth_getCode" => Ok(wire::parse(br#""0x""#).unwrap()),
                "eth_getBalance" if !balance.is_empty() => Ok(wire::parse(format!("\"{balance}\"").as_bytes()).unwrap()),
                _ => Err(says(-1, "no")),
            }
        };
        let (empty, _) = net(rule("0x0"), &["d-empty"]);
        let got = crate::v4::draw_send(&empty, &eps("d-empty"), 5, std::slice::from_ref(&key), &[0x33; 20], b"", None).unwrap_err();
        assert_eq!(got.get(names::K_TOKEN).and_then(Value::as_str), Some(crate::v4::DRAW_NO_FUNDS), "读到零余额:具名不发");
        let (mute, _) = net(rule(""), &["d-mute"]);
        let got = crate::v4::draw_send(&mute, &eps("d-mute"), 5, std::slice::from_ref(&key), &[0x33; 20], b"", None).unwrap_err();
        assert_eq!(got.get(names::K_REASON).and_then(Value::as_str), Some(crate::codes::Reason::Read.as_str()), "余额读不到即读不到,不说没钱:{}", galeed::json::canonical_text(&got));
    }

    #[test]
    fn every_keys_registry_logs_are_one_question_and_a_doors_read_asks_the_documents_alone() {
        let filters: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = filters.clone();
        let (net, asked) = net(
            move |_: &str, m: &str, p: &Value, _: usize| -> Result<W, Trouble> {
                match m {
                "eth_chainId" => Ok(galeed_chain::wire::parse(b"\"0x5\"").unwrap()),
                "eth_blockNumber" => Ok(galeed_chain::wire::parse(b"\"0x20\"").unwrap()),
                "eth_getLogs" => {
                    if let Value::Arr(a) = p {
                        seen.lock().unwrap().extend(a.first().cloned());
                    }
                    Ok(galeed_chain::wire::parse(b"[]").unwrap())
                }
                _ => Err(Trouble::Node("{\"code\":-32601,\"message\":\"no\"}".into())),
                }
            },
            &["a", "b"],
        );
        let registry = "0x00000000000000000000000000000000000000aa";
        let keys = vec!["0x00000000000000000000000000000000000000b1".to_string(), "0x00000000000000000000000000000000000000b2".to_string()];
        let logs_asked = |asked: &Arc<Mutex<Vec<(String, String)>>>| std::mem::take(&mut *asked.lock().unwrap()).into_iter().filter(|(_, m)| m == "eth_getLogs").count();
        assert!(crate::v4::registry_logs(&net, &eps(), 5, registry, &keys, 0).is_ok());
        assert_eq!(logs_asked(&asked), 2, "两把钥的文书与状态,每家一问");
        let both = std::mem::take(&mut *filters.lock().unwrap());
        let topic0 = |f: &Value| match f.get("topics") {
            Some(Value::Arr(t)) => t.first().cloned(),
            _ => None,
        };
        assert!(both.iter().all(|f| matches!(topic0(f), Some(Value::Arr(t)) if t.len() == 2)), "第零个主题是两种事件:{both:?}");
        assert!(crate::v4::registry_docs(&net, &eps(), 5, registry, &keys, 0).is_ok());
        assert_eq!(logs_asked(&asked), 2, "门读只问文书,每家一问");
        let docs = std::mem::take(&mut *filters.lock().unwrap());
        assert!(docs.iter().all(|f| matches!(topic0(f), Some(Value::Str(_)))), "只问文书那一种事件:{docs:?}");
    }

    fn sweep_net(held: u128, gas: fn(usize) -> u64, code: &'static str, l1: u128, head: bool) -> Net {
        let q = |x: u128| wire::parse(format!("\"0x{x:x}\"").as_bytes()).unwrap();
        let asks = Arc::new(Mutex::new(0usize));
        net(
            move |_, m, _, _| match m {
                "eth_blockNumber" if head => Ok(q(100_000)),
                "eth_blockNumber" => Err(says(-32000, "no head")),
                "eth_getBlockByNumber" => Ok(wire::parse(br#"{"number":"0x64","baseFeePerGas":"0x3b9aca00"}"#).unwrap()),
                "eth_getBalance" => Ok(q(held)),
                "eth_estimateGas" => {
                    let mut a = asks.lock().unwrap();
                    *a += 1;
                    Ok(q(u128::from(gas(*a))))
                }
                "eth_getCode" => Ok(wire::parse(format!("\"{code}\"").as_bytes()).unwrap()),
                "eth_call" => Ok(wire::parse(format!("\"0x{l1:064x}\"").as_bytes()).unwrap()),
                _ => Err(says(-32601, "no such method")),
            },
            &["a", "b"],
        )
        .0
    }

    fn one_ep() -> Endpoints {
        eps()
    }

    fn cost(estimate: u64, l1: u128) -> u128 {
        u128::from(send::limit_for(estimate)) * u128::from(galeed_chain::send::fees_of(Some(1_000_000_000), None).max_fee) + l1
    }

    #[test]
    fn a_sweep_sends_all_but_its_own_cost_with_the_data_fee_where_the_chain_charges_one() {
        let held = 10u128.pow(18);
        let mut w = galeed_chain::consensus::SOURCING_AGREED;
        match crate::succession::sweep_reading(&sweep_net(held, |_| 21_000, "0x6080", 7_000, true), &one_ep(), 5, &[1; 20], &[2; 20], &mut w).unwrap() {
            crate::succession::Sweep::Send { value, fees, .. } => {
                assert_eq!(fees.data, 7_000, "数据费从预言机读来");
                assert_eq!(value, held - cost(21_000, 14_000), "all but its own fee and twice the data charge read; victim: one who moves everything on Base and whose transaction hangs at the next rise of that charge");
            }
            other => panic!("{other:?}"),
        }
        match crate::succession::sweep_reading(&sweep_net(held, |_| 21_000, "0x", 7_000, true), &one_ep(), 5, &[1; 20], &[2; 20], &mut w).unwrap() {
            crate::succession::Sweep::Send { value, fees, .. } => assert_eq!((fees.data, value), (0, held - cost(21_000, 0)), "无预言机代码:只算燃料"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_sweep_short_unread_or_unsettled_sends_nothing() {
        let mut w = galeed_chain::consensus::SOURCING_AGREED;
        let tiny = cost(21_000, 0) - 1;
        assert!(matches!(crate::succession::sweep_reading(&sweep_net(tiny, |_| 21_000, "0x", 0, true), &one_ep(), 5, &[1; 20], &[2; 20], &mut w), Ok(crate::succession::Sweep::Short { held, .. }) if held == tiny));
        let unread = crate::succession::sweep_reading(&sweep_net(10u128.pow(18), |_| 21_000, "0x", 0, false), &one_ep(), 5, &[1; 20], &[2; 20], &mut w).unwrap_err();
        assert!(crate::codes::said_by(&unread).is_some_and(|s| s.ends_with(crate::succession::SWEEP_FEE_UNREAD)), "{unread:?}");
        assert!(matches!(crate::succession::sweep_reading(&sweep_net(10u128.pow(18), |n| 21_000 + n as u64 * 1_000, "0x", 0, true), &one_ep(), 5, &[1; 20], &[2; 20], &mut w), Ok(crate::succession::Sweep::Unsettled { .. })));
    }

    #[test]
    fn a_sweep_sent_and_failed_is_refused() {
        let raw_hash = std::sync::Arc::new(Mutex::new(String::new()));
        let seen = raw_hash.clone();
        let (n, _) = net(
            move |_, m, p, _| match m {
                "eth_getTransactionCount" => Ok(wire::parse(b"\"0x0\"").unwrap()),
                "eth_sendRawTransaction" => {
                    let raw = match p { Value::Arr(a) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(), _ => String::new() };
                    let h = galeed::cryptox::keccak256(&galeed_anchor::codehash::hex_bytes(&raw).unwrap());
                    *seen.lock().unwrap() = hexform::encode(&h);
                    Ok(wire::parse(format!("\"{}\"", hexform::encode(&h)).as_bytes()).unwrap())
                }
                "eth_getTransactionReceipt" => Ok(wire::parse(format!(r#"{{"status":"0x0","transactionHash":"{}","blockNumber":"0x0"}}"#, seen.lock().unwrap()).as_bytes()).unwrap()),
                "eth_blockNumber" => Ok(wire::parse(b"\"0x1\"").unwrap()),
                _ => Err(says(-32601, "no such method")),
            },
            &["a"],
        );
        let _r = room("sweep-failed");
        let key = galeed::cryptox::Privkey::from_bytes(&[7; 32]).unwrap();
        let fees = galeed_chain::send::Fees { gas_limit: 21_000, ..galeed_chain::send::fees_of(Some(1_000_000_000), None) };
        let mut w = galeed_chain::consensus::SOURCING_AGREED;
        let got = crate::succession::sweep_send(&n, &one_ep(), 5, &key, &[2; 20], 1_000, fees, &mut w, &mut |_| ());
        assert!(got.is_err(), "落块失败不算了结:{got:?}");
        let _ = raw_hash;
    }

    #[test]
    fn a_sweep_that_did_not_land_is_asked_and_signed_anew_at_the_balance_and_fee_of_the_next_press() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let held = Arc::new(Mutex::new((10u128.pow(18), 1_000_000_000u64)));
        let raws: Arc<Mutex<Vec<String>>> = Arc::default();
        let (now, kept) = (held.clone(), raws.clone());
        let q = |x: u128| wire::parse(format!("\"0x{x:x}\"").as_bytes()).unwrap();
        let (n, _) = net(
            move |_, m, p, _| match m {
                "eth_blockNumber" => Ok(q(100)),
                "eth_getBlockByNumber" => Ok(wire::parse(format!(r#"{{"number":"0x64","baseFeePerGas":"0x{:x}"}}"#, now.lock().unwrap().1).as_bytes()).unwrap()),
                "eth_getBalance" => Ok(q(now.lock().unwrap().0)),
                "eth_estimateGas" => Ok(q(21_000)),
                "eth_getCode" => Ok(wire::parse(b"\"0x\"").unwrap()),
                "eth_getTransactionCount" => Ok(q(5)),
                "eth_sendRawTransaction" => {
                    let raw = match p { Value::Arr(a) => a.first().and_then(Value::as_str).unwrap_or_default().to_string(), _ => String::new() };
                    let h = galeed::cryptox::keccak256(&galeed_anchor::codehash::hex_bytes(&raw).unwrap());
                    kept.lock().unwrap().push(raw);
                    Ok(wire::parse(format!("\"{}\"", hexform::encode(&h)).as_bytes()).unwrap())
                }
                "eth_getTransactionByHash" | "eth_getTransactionReceipt" => Ok(wire::parse(b"null").unwrap()),
                _ => Err(says(-32601, "no such method")),
            },
            &["a", "b"],
        );
        let _r = room("sweep-anew");
        let key = galeed::cryptox::Privkey::from_bytes(&[7; 32]).unwrap();
        let mut last = 0;
        for (balance, base) in [(10u128.pow(18), 1_000_000_000u64), (10u128.pow(18), 3_000_000_000), (4 * 10u128.pow(18), 3_000_000_000)] {
            *held.lock().unwrap() = (balance, base);
            let mut w = galeed_chain::consensus::SOURCING_AGREED;
            let Ok(crate::succession::Sweep::Send { value, fees, .. }) = crate::succession::sweep_reading(&n, &one_ep(), 5, &key.address(), &[2; 20], &mut w) else { panic!("there is a balance to move") };
            assert_eq!((fees.gas_limit, value), (send::limit_for(21_000), balance - fees.cap_wei()), "all but its cost at the one rule for a limit, as of this press");
            let before = raws.lock().unwrap().len();
            assert!(crate::succession::sweep_send(&n, &one_ep(), 5, &key, &[2; 20], value, fees, &mut w, &mut |_| ()).is_err(), "not in a block: not settled");
            let sent = raws.lock().unwrap().last().cloned().expect("one went out");
            assert!(raws.lock().unwrap().len() > before, "it goes out on every press");
            let (tx, _) = send::Unsigned::of_raw(&galeed_anchor::codehash::hex_bytes(&sent).unwrap()).unwrap();
            assert!(u128::from(tx.max_fee) * 10 >= last * 11, "each press at a price that replaces the one before: {last} {}", tx.max_fee);
            assert_eq!((tx.nonce, tx.value), (5, balance - u128::from(tx.max_fee) * u128::from(tx.gas)), "victim: one moving the rest of an old key, held to the amount an earlier press signed");
            last = u128::from(tx.max_fee);
        }
    }
}

#[cfg(test)]
mod acting_tests {
    use super::*;

    #[test]
    fn a_network_whose_nodes_do_not_answer_keeps_them_in_the_table() {
        let row = |chain: u64, port: u16| Row { chain, nodes: vec![format!("http://127.0.0.1:{port}")], start: None };
        let table = Net::of_rows(&[row(1, 1), row(10, 2)]).ok().expect("a net").endpoints(&[1, 10]).ok().expect("a table");
        for c in [1, 10] {
            assert!(table.of(c).len() == 1, "victim: one whose node is down, told network {c} has no node in the table");
        }
    }

    const SPEC: cmd::Spec = cmd::Spec { single: &[names::O_DATA, names::O_KEY, names::O_AS, names::O_ROOT, names::O_RECORD], multi: &[names::O_RPC], dirs: &[], switches: &[] };

    fn net(args: &[&str]) -> Net {
        let mut all: Vec<std::ffi::OsString> = vec!["--rpc".into(), "http://127.0.0.1:9".into()];
        all.extend(args.iter().map(std::ffi::OsString::from));
        Net::from(&Opts::parse(&all, &SPEC).unwrap()).unwrap()
    }

    #[test]
    fn the_log_index_nodes_given_ride_on_the_read_and_a_read_with_no_action_holds_its_own() {
        const BARE: cmd::Spec = cmd::Spec { single: &[], multi: &[names::O_RPC], dirs: &[], switches: &[] };
        let parse = |args: &[&str]| Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), &BARE).expect("parses");
        let refused = Net::from(&parse(&["--rpc", "http://127.0.0.1:9", "--log-index", "http://127.0.0.1:10/logs"])).err().expect("a log index node with no chain is refused");
        assert_eq!(refused.lines().1, crate::out::Said::LogIndexShape.text(), "named by its flag and the shape wanted said; victim: one whose log index node would be dropped unsaid");
        let o = parse(&["--rpc", "http://127.0.0.1:9", "--log-index", "1=http://127.0.0.1:10/logs"]);
        {
            let _action = galeed_chain::action::open(None);
            let _net = Net::from(&o).expect("a net");
            assert_eq!(galeed_chain::action::log_indexes_of(1, "x"), vec!["http://127.0.0.1:10/logs".to_string()], "set on the action the read runs in");
        }
        assert!(galeed_chain::action::current().is_none());
        let net = Net::from(&o).expect("a net");
        assert_eq!(galeed_chain::action::log_indexes_of(1, "x"), vec!["http://127.0.0.1:10/logs".to_string()], "a read opened with no action holds one, so the node is not dropped unsaid");
        drop(net);
        assert!(galeed_chain::action::current().is_none(), "and lets it go with the read");
    }

    #[test]
    #[cfg(unix)]
    fn the_seat_a_run_acts_as_names_the_record_it_reads_others_ledgers_with() {
        let data = std::env::temp_dir().join(format!("galeed-acting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let secret = [0x5a_u8; 32];
        let me = hexform::encode(&Privkey::from_bytes(&secret).unwrap().address());
        std::fs::create_dir_all(galeed_store::places::papers_dir(&data, &me).unwrap()).unwrap();
        let second = hexform::encode(&Privkey::from_bytes(&[0x5b_u8; 32]).unwrap().address());
        std::fs::create_dir_all(galeed_store::places::papers_dir(&data, &second).unwrap()).unwrap();
        let key = data.join("me.key");
        std::fs::write(&key, hexform::encode(&secret).trim_start_matches("0x")).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let other = "0x00000000000000000000000000000000000000c1";
        let d = data.display().to_string();
        let k = key.display().to_string();
        assert!(net(&["--data", &d]).record_for(other).is_none(), "工作目录不带库、两席、旗不定席:读者定不出");
        assert!(net(&["--data", &d, "--key-file", &k]).record_for(other).is_some(), "只给 --key-file:读者即这把钥那一席");
        {
            let _acting = acting_as(Some((data.as_path(), &me)));
            assert!(net(&[]).record_for(other).is_some(), "入口定了席:这一趟开的节点表即带那一席的记录");
            let _none = acting_as(None);
            assert!(net(&[]).record_for(other).is_none(), "核验门不作任何一席");
        }
        assert!(net(&[]).record_for(other).is_none(), "入口一退,定席随之退");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_data_directory_with_no_seat_to_read_as_keeps_the_runs_facts_in_the_machines_record() {
        use galeed_scan::kept::Record as _;
        let root = std::env::temp_dir().join(format!("galeed-no-seat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, machine) = (root.join("data"), root.join("machine"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&machine).unwrap();
        let other = "0x00000000000000000000000000000000000000c1";
        let d = data.display().to_string();
        assert!(net(&["--data", &d]).record_for(other).is_none(), "入口没点机器目录:不带记录");
        {
            let _bare = bare_facts_in(Some(&machine));
            let n = net(&["--data", &d]);
            let record = n.record_for(other).expect("数据目录里没有可作的席:取机器那一份");
            record.keep("0xfact", Value::Str("seen".into()));
            record.save().unwrap();
            assert!(net(&[]).record_for(other).is_some_and(|r| r.fact("0xfact").is_some()), "与不带数据目录的读同一份");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(unix)]
    fn a_reading_with_no_data_directory_keeps_its_facts_in_the_machines_record() {
        use galeed_scan::kept::Record as _;
        let machine = std::env::temp_dir().join(format!("galeed-bare-facts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&machine);
        std::fs::create_dir_all(&machine).unwrap();
        let other = "0x00000000000000000000000000000000000000c1";
        assert!(net(&[]).record_for(other).is_none(), "入口没点机器目录:不带记录");
        {
            let _bare = bare_facts_in(Some(&machine));
            let n = net(&[]);
            let record = n.record_for(other).expect("没有数据目录:取机器那一份");
            record.keep("0xfact", Value::Str("seen".into()));
            record.save().unwrap();
            let at = crate::ledger::checked::machine_path(&machine);
            assert!(at.starts_with(machine.join(galeed_send::checked::PLAIN_DIR)), "与裸路的落定日志同处:{}", at.display());
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(std::fs::metadata(&at).unwrap().permissions().mode() & 0o077, 0, "只属主可读写");
            }
            assert_eq!(crate::ledger::checked::Checked::in_machine(&machine).fact("0xfact"), Some(Value::Str("seen".into())), "下一趟读得回");
            let tape = machine.join("tape.json").display().to_string();
            assert!(net(&["--record", &tape]).record_for(other).is_none(), "录制一趟不读不写机器那一份");
        }
        assert!(net(&[]).record_for(other).is_none(), "入口一退,随之退");
        let _ = std::fs::remove_dir_all(&machine);
    }
}

#[cfg(test)]
mod kept_tests {
    use super::*;

    #[cfg(unix)]
    const SPEC: cmd::Spec = cmd::Spec { single: &[names::O_DATA, names::O_AS, names::O_CHAIN, names::O_START_BLOCK], multi: &[names::O_RPC], dirs: &[], switches: &[] };
    #[cfg(unix)]
    fn home() -> std::path::PathBuf {
        std::env::temp_dir().join("kept-home")
    }
    const ADDED: u64 = 560_048;

    #[cfg(unix)]
    fn kept(data: &std::path::Path, _: &str) -> Vec<galeed_seal::ground::Chain> {
        if cmd::path(home().as_os_str()).ok().as_deref() != Some(data) {
            return Vec::new();
        }
        let mut root = galeed_seal::ground::Chain::new(31_337, galeed_seal::ground::Standing::Write, [0xa1; 20], 0);
        root.nodes = vec!["http://127.0.0.1:7/".into()];
        let mut added = galeed_seal::ground::Chain::new(ADDED, galeed_seal::ground::Standing::Earlier, [0xa2; 20], 5);
        added.nodes = vec!["http://127.0.0.1:8/".into()];
        let bare = galeed_seal::ground::Chain::new(424_281, galeed_seal::ground::Standing::Earlier, [0xa3; 20], 0);
        vec![root, added, bare]
    }

    #[cfg(unix)]
    fn opts(args: &[&str]) -> Opts {
        home_kept_by(kept);
        let mut all: Vec<std::ffi::OsString> = vec!["--data".into(), home().into_os_string(), "--as".into(), "0x00000000000000000000000000000000000000b1".into()];
        all.extend(args.iter().map(std::ffi::OsString::from));
        Opts::parse(&all, &SPEC).unwrap()
    }

    #[cfg(unix)]
    fn rows(args: &[&str], chain: u64) -> Vec<(u64, Vec<String>, Option<u64>)> {
        rows_over(&opts(args), chain).unwrap().into_iter().map(|r| (r.chain, r.nodes, r.start)).collect()
    }

    #[test]
    #[cfg(unix)]
    fn a_node_on_the_command_line_stands_in_for_the_chain_it_names_and_the_others_keep_the_homes() {
        let (seven, eight, nine) = (vec!["http://127.0.0.1:7/".to_string()], vec!["http://127.0.0.1:8/".to_string()], vec!["http://127.0.0.1:9/".to_string()]);
        assert_eq!(rows(&[], 31_337), vec![(31_337, seven.clone(), None), (ADDED, eight.clone(), Some(5))], "no node given: the home's; a chain it keeps no node for drops out");
        assert_eq!(rows(&["--rpc", "http://127.0.0.1:9/"], 31_337), vec![(31_337, nine.clone(), None), (ADDED, eight.clone(), Some(5))], "the root's node given");
        assert_eq!(rows(&["--rpc", "http://127.0.0.1:9/", "--start-block", "3"], ADDED), vec![(31_337, seven, None), (ADDED, nine.clone(), Some(3))], "the added chain's node given");
        assert_eq!(rows(&["--rpc", "http://127.0.0.1:9/"], 424_281), vec![(31_337, vec!["http://127.0.0.1:7/".to_string()], None), (ADDED, eight, Some(5)), (424_281, nine, None)], "a kept chain with no node takes the one given");
    }

    #[test]
    #[cfg(unix)]
    fn with_no_chain_named_the_homes_root_is_taken_and_a_chain_it_does_not_keep_is_refused() {
        assert_eq!(cmd::chain(&opts(&[])).ok(), Some(31_337), "the root, not the table's first row");
        assert_eq!(cmd::chain(&opts(&["--chain", &ADDED.to_string()])).ok(), Some(ADDED));
        assert!(cmd::chain(&opts(&["--chain", "424999"])).is_err(), "a chain the home does not keep and the table does not list");
    }

    #[test]
    fn a_net_of_rows_answers_each_chain_by_its_own_nodes() {
        let net = Net::of_rows(&[Row { chain: 31_337, nodes: vec!["http://127.0.0.1:7/".into()], start: None }, Row { chain: ADDED, nodes: vec!["http://127.0.0.1:8/".into(), "http://127.0.0.1:7/".into()], start: None }]).unwrap();
        assert_eq!(net.held.get(&31_337), Some(&vec![names::endpoint_alias(1)]));
        assert_eq!(net.held.get(&ADDED), Some(&vec![names::endpoint_alias(2), names::endpoint_alias(1)]));
        assert_eq!(net.pool(424_999), net.rpcs, "a chain outside the rows takes every node");
        assert_eq!(net.whose(&names::endpoint_alias(2)), Some((ADDED, "127.0.0.1:8".to_string())), "victim: one told only a node's place in a list they never see");
        assert_eq!(net.whose(&names::endpoint_alias(1)), None, "one node on two chains is no one chain's");
    }
}

#[cfg(test)]
mod tape_tests {
    use super::*;

    #[test]
    fn a_replay_file_that_does_not_read_as_a_tape_is_refused_unreadable_before_the_call() {
        let dir = std::env::temp_dir().join(format!("galeed-tape-forms-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (form, bytes, said) in [
            ("num", &b"42\n"[..], crate::out::Said::ReplayShape),
            ("arr", b"[]\n", crate::out::Said::ReplayShape),
            ("obj", b"{}\n", crate::out::Said::ReplayShape),
            ("objkey", b"{\"x\":1}\n", crate::out::Said::ReplayShape),
            ("notjson", b"not json\n", crate::out::Said::NotJson),
        ] {
            let p = dir.join(form);
            std::fs::write(&p, bytes).unwrap();
            let m = tape_checked(Some(p.as_os_str()), None).err().unwrap_or_else(|| panic!("{form}: refused"));
            assert_eq!((m.reason, m.lines().1), (crate::codes::Reason::Unreadable, said.text()), "{form}");
            assert!(!galeed_chain::nodes::call_taped(), "{form}: no tape armed, so the call never runs");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
