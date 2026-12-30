use crate::basis::{self, Window};
use crate::txform;
use crate::verdict;
use galeed::audit::{self, Record};
use galeed::cryptox;
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::consensus::{load_bearing, Reading};
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

pub struct Ask<'a> {
    pub nodes: &'a Nodes,
    pub kept: Option<crate::kept::Kept<'a>>,
    pub silent: std::cell::RefCell<Vec<String>>,
    pub unread: std::cell::RefCell<Vec<galeed_chain::errors::ChainError>>,
    pub kits: Option<&'a dyn crate::kits::Kits>,
    given: std::cell::RefCell<std::collections::BTreeMap<(u64, String, String), crate::kits::Given>>,
    kit_used: std::cell::RefCell<std::collections::BTreeSet<(u64, String, String)>>,
    pick: Option<Pick<'a>>,
    candidates: std::cell::RefCell<Vec<Candidate>>,
    on: std::cell::Cell<Option<u64>>,
}

impl<'a> Ask<'a> {
    pub fn new(nodes: &'a Nodes, kept: Option<crate::kept::Kept<'a>>) -> Ask<'a> {
        Ask { nodes, kept, silent: std::cell::RefCell::new(Vec::new()), unread: std::cell::RefCell::new(Vec::new()), kits: None, given: Default::default(), kit_used: Default::default(), pick: None, candidates: Default::default(), on: Default::default() }
    }

    pub fn with_kits(mut self, kits: Option<&'a dyn crate::kits::Kits>) -> Ask<'a> {
        self.kits = kits;
        self
    }

    pub fn picking(mut self, pick: Option<Pick<'a>>) -> Ask<'a> {
        self.pick = pick;
        self
    }

    fn heard_why(&self, errors: &[galeed_chain::errors::ChainError]) {
        let mut u = self.unread.borrow_mut();
        for e in errors {
            if !u.iter().any(|x| x.endpoint == e.endpoint) {
                u.push(e.clone());
            }
        }
    }


    fn heard_silence(&self, who: impl IntoIterator<Item = String>) {
        let mut s = self.silent.borrow_mut();
        for w in who {
            if !s.contains(&w) {
                s.push(w);
            }
        }
    }
}

impl Ask<'_> {
    pub(crate) fn proved(&self, chain_id: u64, method: &str, params: &Value, value: &Value) {
        if let Some(k) = &self.kept {
            k.proved(chain_id, method, params, value);
        }
    }

    pub fn reading(&self, eps: &Endpoints, chain_id: u64, method: &str, params: &Value) -> Reading {
        self.read_by(eps, chain_id, method, params, || load_bearing(self.nodes, eps, chain_id, method, params))
    }

    fn read_by(&self, eps: &Endpoints, chain_id: u64, method: &str, params: &Value, ask: impl FnOnce() -> Reading) -> Reading {
        if let Some(v) = self.kept.as_ref().and_then(|k| k.fact(chain_id, method, params)) {
            return Reading::Agreed { value: v, endpoints: eps.of(chain_id).len() };
        }
        let r = ask();
        if let Some(k) = &self.kept {
            k.heard(chain_id, method, params, &r);
        }
        if let Reading::SingleSource { errors, .. } = &r {
            self.heard_silence(errors.iter().map(|e| e.endpoint.clone()));
            self.heard_why(errors);
        }
        r
    }

    fn receipt(&self, eps: &Endpoints, chain_id: u64, tx: &str, block: u64) -> Reading {
        let params = Value::Arr(vec![Value::Str(tx.to_string())]);
        self.read_by(eps, chain_id, RECEIPT_METHOD, &params, || galeed_chain::consensus::receipt_logged(self.nodes, eps, chain_id, tx, block))
    }
}

pub const NO_AUDIT: &str = "no-audit-this-round";

pub use galeed_chain::consensus::{SOURCING_AGREED, SOURCING_SINGLE};

pub const CHAIN_ID_METHOD: &str = "eth_chainId";
pub const TX_METHOD: &str = "eth_getTransactionByHash";
pub const RECEIPT_METHOD: &str = "eth_getTransactionReceipt";
pub const BLOCK_METHOD: &str = "eth_getBlockByNumber";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanError {
    NoLabel,
    Unread { what: &'static str },
    ChainMismatch { want: u64, said: u64 },
    OutsideBasis,
    NotBorne { chain_id: u64, what: &'static str, reading: String, who: Vec<(String, String)>, unread: Vec<(String, String)> },
    ReceiptUnreadable { chain_id: u64, tx: String, unread: Vec<(String, String)> },
    PastHead { chain_id: u64, to_block: u64, head: u64 },
    Undeployed { chain_id: u64 },
}

pub const KINDS: [&str; 8] = [audit::NO_LABEL, "unread", "chain-mismatch", "outside-basis", RECEIPT_UNREADABLE, PAST_HEAD, NO_AUDIT, UNDEPLOYED];

pub use galeed_chain::logs::UNDEPLOYED;

pub const PAST_HEAD: &str = "past-head";

pub const RECEIPT_UNREADABLE: &str = "receipt-unreadable";

pub const NO_RECEIPT: &str = "NO_RECEIPT ";

impl ScanError {
    pub fn kind(&self) -> &'static str {
        match self {
            ScanError::NoLabel => audit::NO_LABEL,
            ScanError::Unread { .. } => "unread",
            ScanError::ChainMismatch { .. } => "chain-mismatch",
            ScanError::OutsideBasis => "outside-basis",
            ScanError::ReceiptUnreadable { .. } => RECEIPT_UNREADABLE,
            ScanError::PastHead { .. } => PAST_HEAD,
            ScanError::NotBorne { .. } => NO_AUDIT,
            ScanError::Undeployed { .. } => UNDEPLOYED,
        }
    }
    pub fn face(&self) -> Value {
        match self {
            ScanError::NoLabel => audit::no_label(),
            ScanError::Unread { what } => Value::Obj(vec![
                ("ok".to_string(), Value::Bool(false)),
                ("reason".to_string(), Value::Str("unread".to_string())),
                ("what".to_string(), Value::Str((*what).to_string())),
            ]),
            ScanError::ChainMismatch { want, said } => Value::Obj(vec![
                ("ok".to_string(), Value::Bool(false)),
                ("reason".to_string(), Value::Str("chain-mismatch".to_string())),
                ("said".to_string(), Value::Int(*said)),
                ("want".to_string(), Value::Int(*want)),
            ]),
            ScanError::OutsideBasis => Value::Obj(vec![
                ("ok".to_string(), Value::Bool(false)),
                ("reason".to_string(), Value::Str("outside-basis".to_string())),
            ]),
            ScanError::ReceiptUnreadable { chain_id, tx, unread } => {
                let mut m = vec![
                    ("chainId".to_string(), Value::Int(*chain_id)),
                    ("ok".to_string(), Value::Bool(false)),
                    ("reason".to_string(), Value::Str(RECEIPT_UNREADABLE.to_string())),
                    ("tx".to_string(), Value::Str(tx.clone())),
                ];
                if !unread.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(unread)));
                }
                Value::Obj(m)
            }
            ScanError::PastHead { chain_id, to_block, head } => Value::Obj(vec![
                ("chainId".to_string(), Value::Int(*chain_id)),
                ("head".to_string(), Value::Int(*head)),
                ("ok".to_string(), Value::Bool(false)),
                ("reason".to_string(), Value::Str(PAST_HEAD.to_string())),
                ("toBlock".to_string(), Value::Int(*to_block)),
            ]),
            ScanError::Undeployed { chain_id } => Value::Obj(vec![
                ("chainId".to_string(), Value::Int(*chain_id)),
                ("ok".to_string(), Value::Bool(false)),
                ("reason".to_string(), Value::Str(UNDEPLOYED.to_string())),
            ]),
            ScanError::NotBorne { chain_id, what, reading, who, unread } => {
                let who = if who.is_empty() { unread } else { who };
                let mut m = vec![
                    ("chainId".to_string(), Value::Int(*chain_id)),
                    ("ok".to_string(), Value::Bool(false)),
                    ("reading".to_string(), Value::Str(reading.clone())),
                    ("reason".to_string(), Value::Str(NO_AUDIT.to_string())),
                    ("what".to_string(), Value::Str((*what).to_string())),
                ];
                if !who.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(who)));
                }
                Value::Obj(m)
            }
        }
    }
}

pub fn not_borne(chain_id: u64, what: &'static str, reading: &galeed_chain::consensus::Reading) -> ScanError {
    let unread = match reading {
        galeed_chain::consensus::Reading::Unavailable { .. } => reading.who_said(),
        _ => Vec::new(),
    };
    ScanError::NotBorne { chain_id, what, reading: reading.kind().to_string(), who: reading.who(), unread }
}

fn hex_qty(n: u64) -> String {
    format!("0x{n:x}")
}

fn qty_num(v: &Value, k: &str) -> Option<u64> {
    txform::u64_of_qty(&txform::qty(v.get(k)?.as_str()?)?)
}

fn read(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, method: &str, params: Value, what: &'static str, weakest: &mut &'static str) -> Result<Value, ScanError> {
    let reading = rpc.reading(eps, chain_id, method, &params);
    match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => Ok(v.clone()),
        (None, Some(v)) => {
            *weakest = SOURCING_SINGLE;
            Ok(v.clone())
        }
        _ => Err(not_borne(chain_id, what, &reading)),
    }
}

fn bearing(eps: &Endpoints, chain_id: u64) -> Endpoints {
    let _ = chain_id;
    eps.clone()
}



pub fn carried_topic0() -> String {
    hexform::encode(&cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes()))
}

pub const HEAD_METHOD: &str = "eth_blockNumber";

fn head_of(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, weakest: &mut &'static str) -> Result<u64, ScanError> {
    let v = read(rpc, eps, chain_id, HEAD_METHOD, Value::Arr(vec![]), "head", weakest)?;
    v.as_str().and_then(txform::qty).as_deref().and_then(txform::u64_of_qty).ok_or(ScanError::Unread { what: "head" })
}


pub fn chain_id_check(rpc: &Ask<'_>, eps: &Endpoints, want: u64, weakest: &mut &'static str) -> Result<(), ScanError> {
    let v = read(rpc, eps, want, CHAIN_ID_METHOD, Value::Arr(vec![]), "chainId", weakest)?;
    let said = v
        .as_str()
        .and_then(txform::qty)
        .as_deref()
        .and_then(txform::u64_of_qty)
        .ok_or(ScanError::Unread { what: "chainId" })?;
    if said == want { Ok(()) } else { Err(ScanError::ChainMismatch { want, said }) }
}


struct Found {
    chain_id: u64,
    block_number: u64,
    block_hash: Option<[u8; 32]>,
    tx: String,
    sender: String,
    hash: String,
    entry: Option<Vec<u8>>,
    kit: Option<(u64, Option<galeed::audit::Verdict>)>,
}

pub use galeed::kit::contained;

pub struct Scanned {
    pub fragment: Value,
    pub sourcing: &'static str,
    pub silent: Vec<String>,
    pub unread: Vec<galeed_chain::errors::ChainError>,
    pub kits: usize,
    pub candidates: Vec<Candidate>,
}

#[derive(Clone, Copy)]
pub enum Pick<'a> {
    All,
    Only(&'a dyn Fn(&str, Option<&[u8]>) -> bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub chain_id: u64,
    pub block_number: u64,
    pub tx: String,
    pub log_index: Option<u64>,
    pub sender: String,
    pub hash: String,
    pub bytes: Option<Vec<u8>>,
}

impl Candidate {
    pub fn untested(&self) -> crate::fast::Untested {
        crate::fast::Untested { hash: self.hash.clone(), bytes: self.bytes.clone() }
    }
}

#[derive(Debug)]
pub struct Stop {
    pub chain: Option<u64>,
    pub error: ScanError,
}

pub const LOGS_SILENT: &str = "logs";

pub fn scan(rpc: &Nodes, eps: &Endpoints, basis_value: &Value) -> Result<Scanned, ScanError> {
    scan_through(&Ask::new(rpc, None), eps, basis_value).map_err(|s| s.error)
}

pub fn scan_from(rpc: &Nodes, eps: &Endpoints, basis_value: &Value, record: Option<&dyn crate::kept::Record>, kits: Option<&dyn crate::kits::Kits>) -> Result<Scanned, Stop> {
    let kept = record.map(|r| crate::kept::Kept::new(eps, r));
    scan_through(&Ask::new(rpc, kept).with_kits(kits), eps, basis_value)
}

pub fn scan_picked(rpc: &Nodes, eps: &Endpoints, basis_value: &Value, record: Option<&dyn crate::kept::Record>, kits: Option<&dyn crate::kits::Kits>, pick: Pick<'_>) -> Result<Scanned, Stop> {
    let kept = record.map(|r| crate::kept::Kept::new(eps, r));
    let only = match pick {
        Pick::All => None,
        only => Some(only),
    };
    scan_through(&Ask::new(rpc, kept).with_kits(kits).picking(only), eps, basis_value)
}

fn split_picked(rpc: &Ask<'_>, w: &Window, addresses: &[String], carried0: &str, logs: Vec<Value>) -> Vec<Value> {
    let Some(Pick::Only(pick)) = rpc.pick else { return logs };
    let mut tested = Vec::new();
    for lg in logs {
        let shaped = (|| {
            let (Some(Value::Arr(topics)), Some(address)) = (lg.get("topics"), lg.get("address").and_then(Value::as_str)) else { return None };
            let tops: Vec<String> = topics.iter().filter_map(|t| t.as_str().map(str::to_lowercase)).collect();
            if tops.len() != 3 || topics.len() != 3 || tops[0] != carried0 {
                return None;
            }
            let listed = addresses.iter().any(|a| a.eq_ignore_ascii_case(address));
            if !listed && w.classes.is_empty() {
                return None;
            }
            let number = qty_num(&lg, "blockNumber")?;
            let tx = lg.get("transactionHash").and_then(Value::as_str)?.to_ascii_lowercase();
            if number < w.from_block || number > w.to_block || !w.senders.iter().any(|a| sender_topic(a) == tops[1]) {
                return None;
            }
            let h: [u8; 32] = txform::bytes(&tops[2]).and_then(|b| <[u8; 32]>::try_from(b).ok())?;
            let who = txform::bytes(&tops[1]).filter(|b| b.len() == 32).map(|b| hexform::encode(&b[12..]))?;
            let bytes = lg.get("data").and_then(Value::as_str).and_then(txform::bytes).and_then(|d| galeed::kit::carried_anchor(&d, &h));
            Some(Candidate { chain_id: w.chain_id, block_number: number, tx, log_index: qty_num(&lg, "logIndex"), sender: who, hash: hexform::encode(&h), bytes })
        })();
        match shaped {
            Some(c) if !pick(&c.hash, c.bytes.as_deref()) => rpc.candidates.borrow_mut().push(c),
            _ => tested.push(lg),
        }
    }
    tested
}

fn scan_through(rpc: &Ask<'_>, eps: &Endpoints, basis_value: &Value) -> Result<Scanned, Stop> {
    galeed::marks::mark(galeed::marks::Feature::A3);
    let mut weakest = SOURCING_AGREED;
    let fragment = scan_with(rpc, eps, basis_value, &mut weakest).map_err(|error| Stop { chain: rpc.on.get(), error })?;
    Ok(Scanned { fragment, sourcing: weakest, silent: rpc.silent.borrow().clone(), unread: rpc.unread.borrow().clone(), kits: rpc.kit_used.borrow().len(), candidates: rpc.candidates.take() })
}

pub fn scan_kept(rpc: &Nodes, eps: &Endpoints, basis_value: &Value, record: &dyn crate::kept::Record) -> Result<Scanned, ScanError> {
    scan_through(&Ask::new(rpc, Some(crate::kept::Kept::new(eps, record))), eps, basis_value).map_err(|s| s.error)
}

pub fn undeployed_window(b: &basis::Basis) -> Option<u64> {
    b.windows.iter().find(|w| w.registries.iter().any(|r| galeed_chain::nodes::undeployed(w.chain_id, r))).map(|w| w.chain_id)
}

pub fn undeployed_in(basis_value: &Value) -> Option<u64> {
    basis::read(basis_value).as_ref().and_then(undeployed_window)
}

fn head_known(eps: &Endpoints, chain_id: u64) -> Option<u64> {
    let places: Vec<String> = eps.of(chain_id).iter().map(|u| galeed_chain::endpoints::place_of(u)).collect();
    galeed_chain::phase::head_read(chain_id, &places)
}

fn scan_with(rpc: &Ask<'_>, eps: &Endpoints, basis_value: &Value, weakest: &mut &'static str) -> Result<Value, ScanError> {
    let Some(b) = basis::read(basis_value) else { return Err(ScanError::NoLabel) };
    if let Some(chain_id) = undeployed_window(&b) {
        rpc.on.set(Some(chain_id));
        return Err(ScanError::Undeployed { chain_id });
    }
    let mut chains: Vec<u64> = b.windows.iter().map(|w| w.chain_id).collect();
    chains.sort_unstable();
    chains.dedup();
    let mut heads: Vec<(u64, u64)> = Vec::new();
    for c in &chains {
        rpc.on.set(Some(*c));
        chain_id_check(rpc, eps, *c, weakest)?;
        let wanted = b.windows.iter().filter(|w| w.chain_id == *c).map(|w| w.to_block).max().unwrap_or(0);
        let head = match head_known(eps, *c).filter(|h| *h >= wanted) {
            Some(h) => h,
            None => match head_of(rpc, eps, *c, weakest)? {
                h if h < wanted && wanted - h <= galeed_chain::consensus::MAX_HEAD_LAG => galeed_chain::consensus::head_reached(rpc.nodes, eps, *c, wanted).unwrap_or(h),
                h => h,
            },
        };
        heads.push((*c, head));
    }
    for w in &b.windows {
        let head = heads.iter().find(|(c, _)| *c == w.chain_id).map_or(0, |(_, h)| *h);
        if w.to_block > head {
            rpc.on.set(Some(w.chain_id));
            return Err(ScanError::PastHead { chain_id: w.chain_id, to_block: w.to_block, head });
        }
    }
    let mut found: Vec<Found> = Vec::new();
    for w in &b.windows {
        rpc.on.set(Some(w.chain_id));
        registry_form(rpc, eps, w, &mut found, weakest)?;
    }
    let mut records: Vec<Value> = Vec::new();
    for f in &found {
        rpc.on.set(Some(f.chain_id));
        let _at = galeed_chain::proved::reading_at(f.block_hash);
        let block_params = Value::Arr(vec![Value::Str(hex_qty(f.block_number)), Value::Bool(false)]);
        let kit_time = f.kit.map(|(ts, _)| ts);
        if let (Some(ts), Some(at)) = (kit_time, f.block_hash) {
            let proved = Value::Obj(vec![("hash".to_string(), Value::Str(hexform::encode(&at))), ("number".to_string(), Value::Str(hex_qty(f.block_number))), ("timestamp".to_string(), Value::Str(hex_qty(ts)))]);
            rpc.proved(f.chain_id, BLOCK_METHOD, &block_params, &proved);
        }
        let ts = match kit_time.or_else(|| galeed_chain::proved::time_at(f.chain_id, f.block_number)) {
            Some(ts) => {
                if let Some(at) = f.block_hash {
                    let proved = Value::Obj(vec![("hash".to_string(), Value::Str(hexform::encode(&at))), ("number".to_string(), Value::Str(hex_qty(f.block_number))), ("timestamp".to_string(), Value::Str(hex_qty(ts)))]);
                    rpc.proved(f.chain_id, BLOCK_METHOD, &block_params, &proved);
                }
                ts
            }
            None => {
                let block = read(rpc, eps, f.chain_id, BLOCK_METHOD, block_params, "block", weakest)?;
                qty_num(&block, "timestamp").ok_or(ScanError::Unread { what: "timestamp" })?
            }
        };
        let v = match f.kit.and_then(|(_, v)| v) {
            Some(v) => {
                if v == galeed::audit::Verdict::Counted {
                    verdict::proved_codeless(rpc, f.chain_id, &f.sender, f.block_number);
                }
                v
            }
            None => verdict::decide(rpc, eps, f.chain_id, &f.sender, f.block_number, weakest)?,
        };
        let mut m = vec![
            ("blockNumber".to_string(), Value::Int(f.block_number)),
            ("blockTimestamp".to_string(), Value::Int(ts)),
            ("chainId".to_string(), Value::Int(f.chain_id)),
            ("hash".to_string(), Value::Str(f.hash.clone())),
            ("sender".to_string(), Value::Str(f.sender.clone())),
            ("tx".to_string(), Value::Str(f.tx.clone())),
            ("verdict".to_string(), Value::Str(verdict::name(&v).to_string())),
        ];
        if let Some(e) = &f.entry {
            m.push(("entry".to_string(), Value::Str(hexform::encode(e))));
        }
        records.push(Value::Obj(m));
    }
    rpc.on.set(None);
    let input = audit::read_input(&basis::minimal_input(&b.value, records)).ok_or(ScanError::OutsideBasis)?;
    Ok(Value::Obj(vec![
        ("anchors".to_string(), Value::Arr(input.anchors.iter().map(record_value).collect())),
        ("basis".to_string(), input.basis),
    ]))
}

fn record_value(r: &Record) -> Value {
    let mut m = vec![
        ("blockNumber".to_string(), Value::Int(r.block_number)),
        ("blockTimestamp".to_string(), Value::Int(r.block_timestamp)),
        ("chainId".to_string(), Value::Int(r.chain_id)),
        ("hash".to_string(), Value::Str(r.hash.clone())),
        ("sender".to_string(), Value::Str(r.sender.clone())),
        ("tx".to_string(), Value::Str(r.tx.clone())),
        ("verdict".to_string(), Value::Str(verdict::name(&r.verdict).to_string())),
    ];
    if let Some(e) = &r.entry {
        m.push(("entry".to_string(), Value::Str(hexform::encode(e))));
    }
    Value::Obj(m)
}

fn registry_form(rpc: &Ask<'_>, eps: &Endpoints, w: &Window, out: &mut Vec<Found>, weakest: &mut &'static str) -> Result<(), ScanError> {
    let addresses: Vec<String> = w.registries.clone();
    if addresses.is_empty() && w.classes.is_empty() {
        return Ok(());
    }
    let carried0 = carried_topic0();
    let forms = Value::Arr(vec![Value::Str(carried0.clone())]);
    let mut query: Vec<(String, Value)> = Vec::new();
    if w.classes.is_empty() {
        query.push(("address".to_string(), Value::Arr(addresses.iter().map(|a| Value::Str(a.clone())).collect())));
    }
    let (topics, subject) = window_question(forms, &w.senders, w.classes.is_empty());
    query.push(("topics".to_string(), Value::Arr(topics)));
    let from = w.from_block;
    let got = window_logs(rpc, eps, w, &query, subject, from)?;
    if got.sourcing == SOURCING_SINGLE && !got.logs_only {
        *weakest = SOURCING_SINGLE;
        rpc.heard_silence([format!("{}:{}", LOGS_SILENT, w.chain_id)]);
    }
    rpc.heard_why(&got.unread);
    let logs = got.logs;
    if let Some(k) = &rpc.kept {
        k.following(w.chain_id, &logs);
    }
    if rpc.pick.is_some() {
        let logs = split_picked(rpc, w, &addresses, &carried0, logs);
        kits_for_window(rpc, w, &logs);
        read_ahead(rpc, eps, w, &addresses, &carried0, &logs);
        return registry_logs(rpc, eps, w, &addresses, &carried0, &logs, out, weakest);
    }
    kits_for_window(rpc, w, &logs);
    match SHARED.with(|s| s.borrow_mut().pending.take()) {
        Some((group, members, all)) => {
            let done = SHARED.with(|s| s.borrow().ahead.iter().any(|(g, m)| *g == group && *m == members));
            if !done {
                if let Some(k) = &rpc.kept {
                    k.following(w.chain_id, &all);
                }
                let wide = Window { senders: members.clone(), ..w.clone() };
                read_ahead(rpc, eps, &wide, &addresses, &carried0, &all);
                SHARED.with(|s| s.borrow_mut().ahead.push((group, members)));
            }
            read_ahead(rpc, eps, w, &addresses, &carried0, &logs);
        }
        None => read_ahead(rpc, eps, w, &addresses, &carried0, &logs),
    }
    registry_logs(rpc, eps, w, &addresses, &carried0, &logs, out, weakest)
}

fn kits_for_window(rpc: &Ask<'_>, w: &Window, logs: &[Value]) {
    let Some(kits) = rpc.kits else { return };
    for lg in logs {
        let Some(g) = crate::kits::given(kits, w.chain_id, lg) else { continue };
        let Some(Value::Arr(topics)) = lg.get("topics") else { continue };
        let Some(hash) = topics.get(2).and_then(Value::as_str).map(str::to_ascii_lowercase) else { continue };
        rpc.given.borrow_mut().insert((w.chain_id, g.tx.clone(), hash), g);
    }
}

fn read_ahead(rpc: &Ask<'_>, eps: &Endpoints, w: &Window, addresses: &[String], carried0: &str, logs: &[Value]) {
    if galeed_chain::action::current().is_none() {
        return;
    }
    let h32 = |v: Option<&Value>| v.and_then(Value::as_str).and_then(txform::bytes).and_then(|b| <[u8; 32]>::try_from(b).ok());
    let mut wants: Vec<galeed_chain::ahead::Want> = Vec::new();
    let mut codes: Vec<Value> = Vec::new();
    let mut receipts: Vec<Value> = Vec::new();
    let kept = |method: &str, params: Value| rpc.kept.as_ref().is_some_and(|k| k.fact(w.chain_id, method, &params).is_some());
    for lg in logs {
        let (Some(Value::Arr(topics)), Some(address)) = (lg.get("topics"), lg.get("address").and_then(Value::as_str)) else { continue };
        let tops: Vec<String> = topics.iter().filter_map(|t| t.as_str().map(str::to_lowercase)).collect();
        if tops.len() != 3 || tops[0] != carried0 {
            continue;
        }
        let listed = addresses.iter().any(|a| a.eq_ignore_ascii_case(address));
        if !listed && w.classes.is_empty() {
            continue;
        }
        let (Some(number), Some(tx), Some(block)) = (qty_num(lg, "blockNumber"), h32(lg.get("transactionHash")), h32(lg.get("blockHash"))) else { continue };
        if number < w.from_block || number > w.to_block || !w.senders.iter().any(|a| sender_topic(a) == tops[1]) {
            continue;
        }
        let Some(who) = txform::bytes(&tops[1]).filter(|b| b.len() == 32).and_then(|b| <[u8; 20]>::try_from(&b[12..]).ok()) else { continue };
        let tx_params = Value::Arr(vec![Value::Str(hexform::encode(&tx))]);
        let tx_held = kept(TX_METHOD, tx_params.clone());
        let held = tx_held && kept(RECEIPT_METHOD, tx_params.clone());
        if held || rpc.given.borrow().contains_key(&(w.chain_id, hexform::encode(&tx), tops[2].clone())) {
            continue;
        }
        let sender = hexform::encode(&who);
        let code_kept = |n: u64| kept(verdict::CODE_METHOD, Value::Arr(vec![Value::Str(sender.clone()), Value::Str(verdict::block_tag(n))]));
        if tx_held && kept(BLOCK_METHOD, Value::Arr(vec![Value::Str(hex_qty(number)), Value::Bool(false)])) && code_kept(number) && (number == 0 || code_kept(number - 1)) {
            if !receipts.contains(&tx_params) {
                receipts.push(tx_params);
            }
            continue;
        }
        let hash = txform::bytes(&tops[2]).and_then(|b| <[u8; 32]>::try_from(b).ok()).unwrap_or([0; 32]);
        wants.push(galeed_chain::ahead::Want { tx, block, number, who, hash });
        if !listed {
            let code = Value::Arr(vec![Value::Str(address.to_lowercase()), Value::Str(verdict::block_tag(number))]);
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
    }
    let chain = w.chain_id;
    let receipts: Vec<galeed_chain::proved::Ask> = receipts.into_iter().map(|r| (RECEIPT_METHOD.to_string(), r)).collect();
    if wants.is_empty() {
        galeed_chain::proved::ask_ahead(rpc.nodes, &bearing(eps, chain).of(chain), &receipts);
        return;
    }
    let codes: Vec<galeed_chain::proved::Ask> = codes.into_iter().map(|c| (verdict::CODE_METHOD.to_string(), c)).chain(receipts).collect();
    galeed_chain::proved::read_ahead_on(
        rpc.nodes,
        bearing(eps, chain).of(chain),
        chain,
        &wants,
        std::sync::Arc::new(move |_, ep: &mut dyn galeed_chain::rpc::Endpoint| {
            if !codes.is_empty() {
                galeed_chain::ahead::ask_ahead(ep, &galeed_chain::proved::lent(&codes));
            }
        }),
    );
}

#[derive(Default)]
struct Shared {
    round: Option<u64>,
    expected: Vec<String>,
    windows: Vec<(Vec<u8>, Vec<String>, galeed_chain::logs::Got)>,
    ahead: Vec<(Vec<u8>, Vec<String>)>,
    pending: Option<(Vec<u8>, Vec<String>, Vec<Value>)>,
}

thread_local! {
    static SHARED: std::cell::RefCell<Shared> = std::cell::RefCell::new(Shared::default());
}

pub fn expect(senders: &[String]) {
    let Some(round) = galeed_chain::phase::current() else { return };
    SHARED.with(|s| {
        let mut s = s.borrow_mut();
        if s.round != Some(round) {
            *s = Shared { round: Some(round), ..Shared::default() };
        }
        for a in senders {
            let a = a.to_ascii_lowercase();
            if !s.expected.contains(&a) {
                s.expected.push(a);
            }
        }
    });
}

fn round_groups(subjects: &[String]) -> Vec<Vec<String>> {
    let mut once: Vec<String> = Vec::new();
    for s in subjects {
        if !once.iter().any(|x| x.eq_ignore_ascii_case(s)) {
            once.push(s.clone());
        }
    }
    once.chunks(galeed_chain::scan::SUBJECT_GROUP).map(<[String]>::to_vec).collect()
}

fn window_logs(rpc: &Ask<'_>, eps: &Endpoints, w: &Window, query: &[(String, Value)], subject: galeed_chain::logs::Subject, from: u64) -> Result<galeed_chain::logs::Got, ScanError> {
    let ask = |q: &[(String, Value)]| {
        let mut asked = || {
            galeed_chain::logs::logs(rpc.nodes, &bearing(eps, w.chain_id), w.chain_id, q, subject, from, Some(w.to_block), &mut |_, _| {}).map_err(|e| match e {
                galeed_chain::logs::LogsError::Unread { reading, .. } => not_borne(w.chain_id, "logs", &reading),
                galeed_chain::logs::LogsError::Head(h) => {
                    not_borne(w.chain_id, "logs", &h.reading())
                }
                galeed_chain::logs::LogsError::Undeployed { chain_id } => ScanError::Undeployed { chain_id },
                galeed_chain::logs::LogsError::Unnarrowed | galeed_chain::logs::LogsError::Unnamed | galeed_chain::logs::LogsError::Unwritten => ScanError::Unread { what: "logs" },
            })
        };
        match &rpc.kept {
            Some(k) => k.logs_from_record(w.chain_id, q, &mut asked),
            None => asked(),
        }
    };
    let Some(round) = galeed_chain::phase::current().filter(|_| subject == galeed_chain::logs::Subject::At(SENDER_POSITION)) else { return ask(query) };
    let mine: Vec<String> = w.senders.iter().map(|a| a.to_ascii_lowercase()).collect();
    let group = galeed::json::canonical(&Value::Arr(vec![
        Value::Int(w.chain_id),
        Value::Arr(query.iter().filter(|(k, _)| k != "topics").map(|(k, v)| Value::Arr(vec![Value::Str(k.clone()), v.clone()])).collect()),
        query.iter().find(|(k, _)| k == "topics").and_then(|(_, t)| match t {
            Value::Arr(t) => t.first().cloned(),
            _ => None,
        }).unwrap_or(Value::Null),
        Value::Int(from),
        Value::Int(w.to_block),
    ]))
    .unwrap_or_default();
    let mut order: Vec<String> = SHARED.with(|s| if s.borrow().round == Some(round) { s.borrow().expected.clone() } else { Vec::new() });
    for m in &mine {
        if !order.contains(m) {
            order.push(m.clone());
        }
    }
    let groups: Vec<Vec<String>> = round_groups(&order).into_iter().filter(|g| g.iter().any(|a| mine.contains(a))).collect();
    let mut answers: Vec<(Vec<String>, galeed_chain::logs::Got)> = Vec::new();
    for members in groups {
        let held = SHARED.with(|s| {
            let s = s.borrow();
            (s.round == Some(round)).then(|| s.windows.iter().find(|(g, asked, _)| *g == group && *asked == members).map(|(_, _, got)| got.clone())).flatten()
        });
        let got = match held {
            Some(got) => got,
            None => {
                let mut q: Vec<(String, Value)> = query.to_vec();
                if let Some((_, Value::Arr(t))) = q.iter_mut().find(|(k, _)| k == "topics") {
                    if t.len() > SENDER_POSITION {
                        t[SENDER_POSITION] = Value::Arr(members.iter().map(|a| Value::Str(sender_topic(a))).collect());
                    }
                }
                let got = ask(&q)?;
                SHARED.with(|s| {
                    let mut s = s.borrow_mut();
                    if s.round != Some(round) {
                        *s = Shared { round: Some(round), ..Shared::default() };
                    }
                    s.windows.push((group.clone(), members.clone(), got.clone()));
                });
                got
            }
        };
        answers.push((members, got));
    }
    let everyone: Vec<String> = answers.iter().flat_map(|(m, _)| m.iter().cloned()).collect();
    if everyone.len() > mine.len() {
        let all: Vec<Value> = answers.iter().flat_map(|(_, got)| got.logs.iter().cloned()).collect();
        SHARED.with(|s| s.borrow_mut().pending = Some((group.clone(), everyone, all)));
    }
    let mut sorted_mine = mine.clone();
    sorted_mine.sort();
    sorted_mine.dedup();
    if let [(asked_for, got)] = answers.as_slice() {
        let mut asked_sorted = asked_for.clone();
        asked_sorted.sort();
        if asked_sorted == sorted_mine {
            return Ok(got.clone());
        }
    }
    let mut whole = galeed_chain::logs::Got { logs: Vec::new(), sourcing: galeed_chain::consensus::SOURCING_AGREED, unread: Vec::new(), logs_only: true, indexed: true };
    for (_, got) in answers {
        if got.sourcing != galeed_chain::consensus::SOURCING_AGREED {
            whole.sourcing = got.sourcing;
            whole.logs_only &= got.logs_only;
            whole.indexed &= got.indexed;
        }
        whole.logs.extend(got.logs);
        whole.unread.extend(got.unread);
    }
    let at = |l: &Value| (qty_num(l, "blockNumber").unwrap_or(0), qty_num(l, "logIndex").unwrap_or(0));
    whole.logs.sort_by_key(at);
    Ok(split_by_sender(whole, &mine))
}

fn split_by_sender(got: galeed_chain::logs::Got, mine: &[String]) -> galeed_chain::logs::Got {
    let own: Vec<String> = mine.iter().map(|a| sender_topic(a)).collect();
    let logs = got.logs.into_iter().filter(|l| matches!(l.get("topics"), Some(Value::Arr(t)) if t.get(SENDER_POSITION).and_then(Value::as_str).is_some_and(|t1| own.iter().any(|o| o.eq_ignore_ascii_case(t1))))).collect();
    galeed_chain::logs::Got { logs, sourcing: got.sourcing, unread: got.unread, logs_only: got.logs_only, indexed: got.indexed }
}


#[allow(clippy::too_many_arguments)]
fn registry_logs(rpc: &Ask<'_>, eps: &Endpoints, w: &Window, addresses: &[String], carried0: &str, logs: &[Value], out: &mut Vec<Found>, weakest: &mut &'static str) -> Result<(), ScanError> {
    for lg in logs {
        let (Some(Value::Arr(topics)), Some(address)) = (lg.get("topics"), lg.get("address").and_then(Value::as_str)) else {
            continue;
        };
        if topics.len() != 3 {
            continue;
        }
        let tops: Vec<String> = topics.iter().filter_map(|t| t.as_str().map(str::to_lowercase)).collect();
        if tops.len() != 3 {
            continue;
        }
        if tops[0] != carried0 {
            continue;
        }
        let listed = addresses.iter().any(|a| a.eq_ignore_ascii_case(address));
        if !listed && w.classes.is_empty() {
            continue;
        }
        let (Some(block_number), Some(tx_hash)) = (qty_num(lg, "blockNumber"), lg.get("transactionHash").and_then(Value::as_str)) else {
            continue;
        };
        if block_number < w.from_block || block_number > w.to_block {
            continue;
        }
        let given = rpc.given.borrow().get(&(w.chain_id, tx_hash.to_ascii_lowercase(), tops[2].clone())).cloned();
        if let Some(g) = given {
            if !sender_listed(w, &g.sender) || tops[1] != sender_topic(&g.sender) {
                continue;
            }
            let Some(hash_bytes) = txform::bytes(&tops[2]).filter(|b| b.len() == 32) else { continue };
            let mut h = [0u8; 32];
            h.copy_from_slice(&hash_bytes);
            if !listed {
                let admitted = match g.emitter_code_hash {
                    Some(code) => w.classes.iter().any(|c| c.eq_ignore_ascii_case(&hexform::encode(&code))),
                    None => admitted_by_class(rpc, eps, w, address, block_number, weakest)?,
                };
                if !admitted {
                    continue;
                }
            }
            let entry = lg.get("data").and_then(Value::as_str).and_then(txform::bytes).and_then(|d| galeed::kit::carried_anchor(&d, &h));
            let block_hash = lg.get("blockHash").and_then(Value::as_str).and_then(txform::bytes).and_then(|b| <[u8; 32]>::try_from(b).ok());
            rpc.kit_used.borrow_mut().insert((w.chain_id, g.tx.clone(), tops[2].clone()));
            push_found(out, Found { chain_id: w.chain_id, block_number, block_hash, tx: g.tx, sender: g.sender, hash: tops[2].clone(), entry, kit: Some((g.block_timestamp, g.verdict)) });
            continue;
        }
        let Some(tx) = fetch_tx(rpc, eps, w.chain_id, tx_hash, weakest)? else { continue };
        let Some(sender) = tx.sender.clone() else { continue };
        if tx.chain_id != Some(w.chain_id) {
            continue;
        }
        if !sender_listed(w, &sender) {
            continue;
        }
        if tops[1] != sender_topic(&sender) {
            continue;
        }
        if fetch_receipt(rpc, eps, w.chain_id, tx_hash, block_number, weakest)? != Settled::Succeeded {
            continue;
        }
        let Some(hash_bytes) = txform::bytes(&tops[2]).filter(|b| b.len() == 32) else { continue };
        let mut h = [0u8; 32];
        h.copy_from_slice(&hash_bytes);
        if !contained(&tx.input, &h) {
            continue;
        }
        if !listed && !admitted_by_class(rpc, eps, w, address, block_number, weakest)? {
            continue;
        }
        let entry = lg.get("data").and_then(Value::as_str).and_then(txform::bytes).and_then(|d| galeed::kit::carried_anchor(&d, &h));
        let block_hash = lg.get("blockHash").and_then(Value::as_str).and_then(txform::bytes).and_then(|b| <[u8; 32]>::try_from(b).ok());
        push_found(out, Found { chain_id: w.chain_id, block_number, block_hash, tx: tx.hash.clone(), sender, hash: tops[2].clone(), entry, kit: None });
    }
    Ok(())
}

pub const ENVELOPE: &str = "envelope";

fn sender_listed(w: &Window, sender: &str) -> bool {
    w.senders.iter().any(|s| s.eq_ignore_ascii_case(sender))
}


pub const SENDER_POSITION: usize = 1;

fn window_question(forms: Value, senders: &[String], by_address: bool) -> (Vec<Value>, galeed_chain::logs::Subject) {
    let _ = by_address;
    (vec![forms, Value::Arr(senders.iter().map(|a| Value::Str(sender_topic(a))).collect())], galeed_chain::logs::Subject::At(SENDER_POSITION))
}


fn sender_topic(address: &str) -> String {
    let mut t = String::from("0x000000000000000000000000");
    t.push_str(&address.trim_start_matches("0x").to_lowercase());
    t
}

fn admitted_by_class(rpc: &Ask<'_>, eps: &Endpoints, w: &Window, address: &str, block: u64, weakest: &mut &'static str) -> Result<bool, ScanError> {
    let params = Value::Arr(vec![Value::Str(address.to_lowercase()), Value::Str(verdict::block_tag(block))]);
    let v = read(rpc, eps, w.chain_id, verdict::CODE_METHOD, params, "emitter-code", weakest)?;
    let Some(code) = v.as_str().and_then(txform::bytes) else { return Err(ScanError::Unread { what: "emitter-code" }) };
    let digest = hexform::encode(&cryptox::keccak256(&code));
    Ok(w.classes.iter().any(|c| c.eq_ignore_ascii_case(&digest)))
}


fn push_found(out: &mut Vec<Found>, f: Found) {
    if let Some(seen) = out.iter_mut().find(|o| o.chain_id == f.chain_id && o.block_number == f.block_number && o.tx == f.tx && o.hash == f.hash) {
        if seen.entry.is_none() {
            seen.entry = f.entry;
        }
        return;
    }
    out.push(f);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Settled {
    Succeeded,
    Reverted,
}

fn fetch_receipt(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, tx_hash: &str, block: u64, weakest: &mut &'static str) -> Result<Settled, ScanError> {
    let reading = rpc.receipt(&bearing(eps, chain_id), chain_id, tx_hash, block);
    let unreadable = |unread: Vec<(String, String)>| ScanError::ReceiptUnreadable { chain_id, tx: tx_hash.to_string(), unread };
    let v = match &reading {
        Reading::Agreed { value, .. } => value,
        Reading::SingleSource { value, .. } => {
            *weakest = SOURCING_SINGLE;
            value
        }
        Reading::Unavailable { .. } => return Err(unreadable(reading.who_said())),
        Reading::Disagreed { .. } => return Err(not_borne(chain_id, "receipt", &reading)),
    };
    match v.get("status") {
        None | Some(Value::Null) => Ok(Settled::Reverted),
        Some(_) => match qty_num(v, "status") {
            Some(1) => Ok(Settled::Succeeded),
            Some(_) => Ok(Settled::Reverted),
            None => Err(unreadable(Vec::new())),
        },
    }
}

fn fetch_tx(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, tx_hash: &str, weakest: &mut &'static str) -> Result<Option<txform::Tx>, ScanError> {
    let params = Value::Arr(vec![Value::Str(tx_hash.to_string())]);
    let v = match proven_tx(rpc, eps, chain_id, tx_hash, &params) {
        Some(Proven::Tx(t)) => return Ok(t.to.is_some().then(|| of_proven(&t))),
        Some(Proven::Answer(v)) => v,
        None => {
            let v = read(rpc, eps, chain_id, TX_METHOD, params, "transaction", weakest)?;
            if v == Value::Null {
                return Err(ScanError::Unread { what: "transaction" });
            }
            v
        }
    };
    if matches!(v.get("to"), None | Some(Value::Null)) {
        return Ok(None);
    }
    match txform::read_envelope(&v) {
        Ok(tx) => Ok(Some(tx)),
        Err(txform::TxFault::UndecodableEnvelope) => Err(ScanError::Unread { what: ENVELOPE }),
        Err(txform::TxFault::Unreadable) => Err(ScanError::Unread { what: "transaction" }),
    }
}

enum Proven {
    Answer(Value),
    Tx(galeed_chain::tx::Tx),
}

fn of_proven(t: &galeed_chain::tx::Tx) -> txform::Tx {
    txform::Tx {
        hash: hexform::encode(&t.hash),
        sender: t.sender.map(|a| hexform::encode(&a)),
        to: t.to.map(|a| hexform::encode(&a)),
        input: t.input.clone(),
        creation: t.to.is_none(),
        chain_id: t.chain_id,
        tx_type: t.tx_type,
        block_number: t.block_number,
    }
}

pub fn proven_transaction(nodes: &Nodes, eps: &Endpoints, chain_id: u64, record: Option<&dyn crate::kept::Record>, logs: &[Value], tx_hash: &str) -> Option<txform::Tx> {
    let kept = record.map(|r| {
        let k = crate::kept::Kept::new(eps, r);
        k.following(chain_id, logs);
        k
    });
    let rpc = Ask::new(nodes, kept);
    match proven_tx(&rpc, eps, chain_id, tx_hash, &Value::Arr(vec![Value::Str(tx_hash.to_string())]))? {
        Proven::Answer(v) => txform::read(&v),
        Proven::Tx(t) => Some(of_proven(&t)),
    }
}

pub fn transaction_kept(eps: &Endpoints, chain_id: u64, record: Option<&dyn crate::kept::Record>, logs: &[Value], tx_hash: &str) -> bool {
    let Some(r) = record else { return false };
    let k = crate::kept::Kept::new(eps, r);
    k.following(chain_id, logs);
    k.fact(chain_id, TX_METHOD, &Value::Arr(vec![Value::Str(tx_hash.to_string())])).is_some()
}

thread_local! {
    static PROVED_TXS: std::cell::RefCell<(Option<u64>, std::collections::BTreeMap<(u64, [u8; 32]), Value>)> = std::cell::RefCell::new((None, std::collections::BTreeMap::new()));
}

fn proven_tx(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, tx_hash: &str, params: &Value) -> Option<Proven> {
    let hash = txform::bytes(tx_hash).and_then(|b| <[u8; 32]>::try_from(b).ok());
    if let Some(v) = rpc.kept.as_ref().and_then(|k| k.fact(chain_id, TX_METHOD, params)) {
        return Some(match hash.and_then(|h| crate::kept::tx_of(&v, &h)) {
            Some(t) => Proven::Tx(t),
            None => Proven::Answer(v),
        });
    }
    let hash = hash?;
    let round = galeed_chain::phase::current();
    let held = PROVED_TXS.with(|p| {
        let mut p = p.borrow_mut();
        if p.0 != round || round.is_none() {
            *p = (round, std::collections::BTreeMap::new());
        }
        p.1.get(&(chain_id, hash)).cloned()
    });
    if let Some(v) = held {
        return Some(Proven::Answer(v));
    }
    let mut value: Option<Value> = None;
    let got = galeed_chain::action::proven(chain_id, &hash, || -> Result<Option<galeed_chain::tx::Tx>, ()> {
        for (_, mut ep) in rpc.nodes.channels(bearing(eps, chain_id).of(chain_id)) {
            let Ok(w) = galeed_chain::patience::ask(ep.as_mut(), TX_METHOD, &galeed_chain::form::core(params)) else { continue };
            let Ok(t) = galeed_chain::tx::read(&w) else { continue };
            if t.hash == hash && !t.raw.is_empty() {
                value = galeed_chain::judge::read_as_decided(TX_METHOD, &galeed_chain::form::core(params), &w).map(galeed_chain::form::own);
                return Ok(Some(t));
            }
        }
        Ok(None)
    });
    let v = match got {
        Ok(Some(t)) => match value {
            Some(v) => v,
            None => {
                if let Some(k) = &rpc.kept {
                    k.proved_tx(chain_id, params, &t);
                }
                return Some(Proven::Tx(t));
            }
        },
        _ => return None,
    };
    rpc.proved(chain_id, TX_METHOD, params, &v);
    if round.is_some() {
        PROVED_TXS.with(|p| p.borrow_mut().1.insert((chain_id, hash), v.clone()));
    }
    Some(Proven::Answer(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endpoint_that_did_not_answer_is_named_silent() {
        let p = Value::Arr(vec![]);
        let n = Nodes::answering("silent", &[("alpha", vec![(CHAIN_ID_METHOD, p.clone(), Ok(Value::Str("0x1".into())))]), ("beta", vec![])]);
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["alpha","beta"]}]}"#).unwrap();
        let a = Ask::new(&n, None);
        let r = a.reading(&eps, 1, CHAIN_ID_METHOD, &p);
        assert!(r.single_source_value().is_some(), "{r:?}");
        let silent = a.silent.borrow().clone();
        assert!(silent.len() == 1 && silent[0].contains("beta"), "{silent:?}");
        a.reading(&eps, 1, "eth_getCode", &p);
        let unread = a.unread.borrow().clone();
        assert!(unread.len() == 1 && unread[0].endpoint == silent[0] && !unread[0].tail().is_empty(), "{unread:?}");
    }

    fn one_node_answering_a_transaction() -> (Nodes, std::sync::Arc<std::sync::atomic::AtomicUsize>, String) {
        use galeed_chain::rpc::{Endpoint, Trouble};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let fees = galeed_chain::send::Fees { max_fee: 2_000_000_000, priority: 1_000_000_000, gas_limit: 60_000, from_chain: true, data: 0 };
        let (raw, hash) = galeed_chain::send::sign_plain(&[0x42; 32], 1, [0xee; 20], 0, &[0xab; 36], fees, 3).expect("signed");
        let item = galeed_chain::rlp::decode_all(&raw[1..]).expect("rlp");
        let l = item.list().expect("list");
        let b = |i: usize| l[i].bytes().expect("bytes").to_vec();
        let q = |x: &[u8]| {
            let t = hexform::encode(x).trim_start_matches("0x").trim_start_matches('0').to_string();
            format!("0x{}", if t.is_empty() { "0".to_string() } else { t })
        };
        let object = format!(
            r#"{{"blockHash":"0x{}","blockNumber":"0x10","chainId":"{}","nonce":"{}","maxPriorityFeePerGas":"{}","maxFeePerGas":"{}","gas":"{}","to":"{}","value":"{}","input":"{}","accessList":[],"yParity":"{}","v":"{}","r":"{}","s":"{}","type":"0x2","hash":"{}","transactionIndex":"0x0"}}"#,
            "bb".repeat(32), q(&b(0)), q(&b(1)), q(&b(2)), q(&b(3)), q(&b(4)), hexform::encode(&b(5)), q(&b(6)), hexform::encode(&b(7)), q(&b(9)), q(&b(9)), q(&b(10)), q(&b(11)), hexform::encode(&hash)
        );
        struct One(String, Arc<AtomicUsize>);
        impl Endpoint for One {
            fn call(&mut self, method: &str, _: &galeed_chain::json::Value) -> Result<galeed_chain::wire::W, Trouble> {
                if method == TX_METHOD {
                    self.1.fetch_add(1, Ordering::SeqCst);
                }
                Ok(galeed_chain::wire::parse(self.0.as_bytes()).expect("json"))
            }
            fn name(&self) -> String {
                "t148".into()
            }
            fn place(&self) -> String {
                "t148".into()
            }
        }
        let asked = Arc::new(AtomicUsize::new(0));
        let (o, a2) = (object.clone(), asked.clone());
        let n = Nodes::new(move |name| (format!("t148-{name}"), Ok(Box::new(One(o.clone(), a2.clone())) as Box<dyn Endpoint + Send>)));
        (n, asked, hexform::encode(&hash))
    }

    #[test]
    fn a_transaction_proved_in_one_round_is_asked_of_no_node_in_the_next() {
        use std::sync::atomic::Ordering;
        let (n, asked, tx) = one_node_answering_a_transaction();
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a"]}]}"#).unwrap();
        let _action = galeed_chain::action::open(None);
        let first = {
            let _round = galeed_chain::phase::open();
            proven_transaction(&n, &eps, 1, None, &[], &tx).expect("proved by the node's answer")
        };
        let second = {
            let _round = galeed_chain::phase::open();
            proven_transaction(&n, &eps, 1, None, &[], &tx).expect("proved by the action's record")
        };
        assert_eq!(asked.load(Ordering::SeqCst), 1, "one question for the action");
        assert_eq!((second.sender.clone(), second.to.clone(), second.input.clone(), second.chain_id), (first.sender.clone(), first.to.clone(), first.input.clone(), first.chain_id), "the same facts either way");
        assert_eq!(second.input, vec![0xab; 36]);
    }

    #[test]
    fn a_transaction_proved_by_another_round_is_kept_and_read_back_with_no_question() {
        use std::sync::atomic::Ordering;
        let (n, asked, tx) = one_node_answering_a_transaction();
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
        let record = crate::kept::InMemory::default();
        let logs = vec![Value::Obj(vec![("blockHash".into(), Value::Str(format!("0x{}", "bb".repeat(32)))), ("blockNumber".into(), Value::Str("0x10".into())), ("transactionHash".into(), Value::Str(tx.clone()))])];
        let first = {
            let _action = galeed_chain::action::open(None);
            let first = {
                let _round = galeed_chain::phase::open();
                proven_transaction(&n, &eps, 1, None, &[], &tx).expect("proved by the node's answer")
            };
            let _round = galeed_chain::phase::open();
            proven_transaction(&n, &eps, 1, Some(&record), &logs, &tx).expect("proved by the action");
            first
        };
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(record.facts.borrow().len(), 1, "the transaction the action proved goes into the record");
        let later = proven_transaction(&n, &eps, 1, Some(&record), &logs, &tx).expect("read back from the record");
        assert_eq!(asked.load(Ordering::SeqCst), 1, "a later read asks no node");
        assert_eq!((later.sender.clone(), later.to.clone(), later.input.clone(), later.chain_id, later.block_number), (first.sender.clone(), first.to.clone(), first.input.clone(), first.chain_id, Some(16)));
        let elsewhere = vec![Value::Obj(vec![("blockHash".into(), Value::Str(format!("0x{}", "cc".repeat(32)))), ("blockNumber".into(), Value::Str("0x10".into())), ("transactionHash".into(), Value::Str(tx.clone()))])];
        let _ = proven_transaction(&n, &eps, 1, Some(&record), &elsewhere, &tx);
        assert_eq!(asked.load(Ordering::SeqCst), 2, "bound to another block, it is asked afresh");
    }

    #[test]
    fn every_scan_failure_name_is_in_the_closed_table() {
        let all = [
            ScanError::NoLabel,
            ScanError::Unread { what: "logs" },
            ScanError::ChainMismatch { want: 1, said: 2 },
            ScanError::OutsideBasis,
            ScanError::ReceiptUnreadable { chain_id: 1, tx: String::new(), unread: Vec::new() },
            ScanError::PastHead { chain_id: 1, to_block: 2, head: 1 },
            ScanError::NotBorne { chain_id: 1, what: "logs", reading: String::new(), who: Vec::new(), unread: Vec::new() },
            ScanError::Undeployed { chain_id: 1 },
        ];
        for e in &all {
            assert!(KINDS.contains(&e.kind()), "{}", e.kind());
            assert_eq!(galeed::answer::name_of(&e.face()).as_deref(), Some(e.kind()));
        }
        assert_eq!(all.len(), KINDS.len());
    }

    #[test]
    fn the_containment_offsets_are_word_aligned_or_four_plus_word_aligned() {
        let h = [7u8; 32];
        let mut at0 = h.to_vec();
        at0.extend_from_slice(&[0u8; 32]);
        assert!(contained(&at0, &h), "偏移 0");
        let mut at4 = vec![1, 2, 3, 4];
        at4.extend_from_slice(&h);
        assert!(contained(&at4, &h), "偏移 4(选择子之后的第一个字)");
        let mut at36 = vec![1, 2, 3, 4];
        at36.extend_from_slice(&[0u8; 32]);
        at36.extend_from_slice(&h);
        assert!(contained(&at36, &h), "偏移 36");
        let mut skew = vec![0u8; 101];
        skew.extend_from_slice(&h);
        assert!(!contained(&skew, &h), "偏移 101 不是字对齐");
        assert!(!contained(&h[..31], &h), "整段落不进去就不算");
    }

    #[test]
    fn the_topic_zero_is_the_law_constant() {
        assert_eq!(carried_topic0(), hexform::encode(&cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes())));
        assert_eq!(carried_topic0().len(), 66);
    }
}

#[cfg(test)]
mod ahead_tests {
    use super::*;
    use galeed_chain::rpc::{Batched, Endpoint, Trouble};
    use galeed_chain::wire::{self, W};
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_windows_candidates_are_read_ahead_in_batches_and_a_class_emitters_code_with_them() {
        struct Batches(String, Arc<Mutex<Vec<(String, String, usize)>>>);
        impl Endpoint for Batches {
            fn call(&mut self, _: &str, _: &galeed_chain::json::Value) -> Result<W, Trouble> {
                Ok(wire::parse(b"null").unwrap())
            }
            fn call_batch(&mut self, asks: &[galeed_chain::rpc::Ask<'_>]) -> Option<Result<Batched, Trouble>> {
                let mut methods: Vec<&str> = asks.iter().map(|(m, _)| *m).collect();
                methods.dedup();
                for m in methods {
                    self.1.lock().unwrap().push((self.0.clone(), m.to_string(), asks.iter().filter(|(x, _)| *x == m).count()));
                }
                Some(Ok(asks.iter().map(|_| Some(Ok(wire::parse(b"null").unwrap()))).collect()))
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let seen = Arc::new(Mutex::new(Vec::new()));
        let counter = seen.clone();
        let nodes = Nodes::new(move |name| (format!("rb-{name}"), Ok(Box::new(Batches(name.to_string(), counter.clone())) as Box<dyn Endpoint + Send>)));
        let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap();
        let sender = "0x00000000000000000000000000000000000000c1";
        let w = Window { chain_id: 1, from_block: 0, to_block: 100, registries: Vec::new(), classes: vec![format!("0x{}", "cc".repeat(32))], senders: vec![sender.to_string()] };
        let t0 = carried_topic0();
        let log = |i: u8, emitter: &str| {
            let s = |x: String| Value::Str(x);
            Value::Obj(vec![
                ("address".into(), s(emitter.to_string())),
                ("blockHash".into(), s(format!("0x{}", format!("{i:02x}").repeat(32)))),
                ("blockNumber".into(), s("0x10".into())),
                ("topics".into(), Value::Arr(vec![s(t0.clone()), s(sender_topic(sender)), s(format!("0x{}", "ab".repeat(32)))])),
                ("transactionHash".into(), s(format!("0x{}", format!("{:02x}", i + 0x10).repeat(32)))),
            ])
        };
        let logs = vec![log(1, "0x00000000000000000000000000000000000000e1"), log(2, "0x00000000000000000000000000000000000000e2")];
        let ask = Ask::new(&nodes, None);
        read_ahead(&ask, &eps, &w, &[], &t0, &logs);
        assert!(seen.lock().unwrap().is_empty(), "动作外不预读");
        let _action = galeed_chain::action::open(None);
        read_ahead(&ask, &eps, &w, &[], &t0, &logs);
        let got = seen.lock().unwrap().clone();
        for n in ["a", "b"] {
            assert!(got.iter().any(|(x, m, k)| x == n && m == RECEIPT_METHOD && *k == 2), "{n}:两笔回执一批:{got:?}");
            assert!(got.iter().any(|(x, m, k)| x == n && m == verdict::CODE_METHOD && *k == 2), "{n}:两个类目发出者的码一批,各家各问:{got:?}");
        }
    }
}

#[cfg(test)]
mod unread_named_tests {
    use super::*;
    use galeed_chain::consensus::Reading;
    use galeed_chain::errors::ChainError;
    use galeed_chain::judge::Missing;
    use galeed_chain::rpc::Trouble;

    #[test]
    fn a_node_whose_address_carries_a_path_and_a_query_is_named_by_scheme_host_and_port_alone() {
        let at = "https://node.example.test:8545/v2/secret-path?apikey=secret-query";
        let reading = Reading::Unavailable { errors: vec![ChainError::of(at, Missing::Trouble(Trouble::Node(r#"{"code":-32000,"message":"history not available"}"#.into())))] };
        let ScanError::NotBorne { unread, .. } = not_borne(1, "tx", &reading) else { panic!("not borne") };
        let said: String = unread.iter().map(|(node, words)| format!("{node}: {words}")).collect();
        assert!(said.contains("history not available"), "the node's own words: {said}");
        assert!(said.contains("https://node.example.test:8545"), "named by scheme, host and port: {said}");
        assert!(!said.contains("secret-path") && !said.contains("secret-query"), "victim: one who pastes the refusal to others and hands out the node's key with it: {said}");
    }
}

#[cfg(test)]
mod receipt_logged_tests {
    use super::*;
    use galeed_chain::rpc::{Endpoint, Trouble};
    use galeed_chain::wire::{self, W};
    use std::sync::{Arc, Mutex};

    const AT: u64 = 0x10;

    struct Node(String, Arc<Mutex<Vec<String>>>);

    impl Endpoint for Node {
        fn call(&mut self, method: &str, _: &galeed_chain::json::Value) -> Result<W, Trouble> {
            if method == RECEIPT_METHOD {
                self.1.lock().unwrap().push(self.0.clone());
            }
            let limited = || Err(Trouble::Node(r#"{"code":-32005,"message":"over rate limit"}"#.into()));
            let said = match (method, self.0.split('-').next().unwrap_or_default()) {
                (RECEIPT_METHOD, "has") => format!(r#"{{"blockHash":"0x{}","blockNumber":"0x{AT:x}","status":"0x1"}}"#, "ab".repeat(32)),
                (RECEIPT_METHOD, "busy") => return limited(),
                (HEAD_METHOD, "behind") => format!("\"0x{AT:x}\""),
                (HEAD_METHOD, _) => "\"0xffffff\"".to_string(),
                _ => "null".to_string(),
            };
            Ok(wire::parse(said.as_bytes()).unwrap())
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    type Asked = Arc<Mutex<Vec<String>>>;

    fn read(names: &[&str], before: impl FnOnce(&Nodes)) -> (Result<Settled, ScanError>, &'static str, Vec<String>) {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let asked: Asked = Arc::default();
        let log = asked.clone();
        let nodes = Nodes::new(move |n| (n.to_string(), Ok(Box::new(Node(n.to_string(), log.clone())) as Box<dyn Endpoint + Send>)));
        let list = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(",");
        let eps = Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{list}]}}]}}"#).as_bytes()).unwrap();
        let _round = galeed_chain::phase::open();
        before(&nodes);
        let mut weakest = SOURCING_AGREED;
        let got = fetch_receipt(&Ask::new(&nodes, None), &eps, 1, &format!("0x{}", "cd".repeat(32)), AT, &mut weakest);
        let asked = asked.lock().unwrap().clone();
        (got, weakest, asked)
    }

    #[test]
    fn a_node_without_the_receipt_of_a_logged_transaction_does_not_stop_the_reading() {
        for names in [&["has-a1", "none-b1"][..], &["none-b2", "has-a2", "busy-c2"], &["has-a3", "none-b3", "none-d3"], &["has-a4", "behind-b4"]] {
            let (got, weakest, _) = read(names, |_| ());
            assert_eq!((got, weakest), (Ok(Settled::Succeeded), SOURCING_SINGLE), "{names:?}; victim: a judge whose ledger never reads while a ruling is due; one place is still said to be one");
        }
        let (got, weakest, _) = read(&["has-a5", "none-b5", "has-c5"], |_| ());
        assert_eq!((got, weakest), (Ok(Settled::Succeeded), SOURCING_AGREED), "two that have it agree");
    }

    #[test]
    fn a_node_set_aside_by_an_earlier_question_is_asked_for_the_receipt_when_the_rest_have_none() {
        let aside = |nodes: &Nodes| {
            for n in ["has-a", "busy-a"] {
                galeed_chain::phase::pass_over(&nodes.place(n), &Trouble::Node(r#"{"code":-32005,"message":"over rate limit"}"#.into()));
            }
        };
        let (got, weakest, asked) = read(&["has-a", "none-b"], aside);
        assert_eq!((got, weakest), (Ok(Settled::Succeeded), SOURCING_SINGLE), "victim: a judge whose first node missed one question and was never asked for the receipt it holds");
        assert_eq!(asked, ["none-b", "has-a"]);
        let (got, _, asked) = read(&["busy-a", "none-b"], aside);
        assert!(matches!(got, Err(ScanError::ReceiptUnreadable { .. })), "{got:?}");
        assert!(asked.contains(&"busy-a".to_string()));
    }

    #[test]
    fn a_receipt_no_node_gave_is_unread_and_names_the_chain_the_nodes_and_the_transaction() {
        for (names, named) in [(&["busy-a", "none-b"][..], 2), (&["none-a", "none-b"], 2), (&["busy-a", "none-b", "none-c"], 3), (&["busy-a", "busy-b", "none-c", "none-d"], 4)] {
            let (got, _, _) = read(names, |_| ());
            let Err(e) = got else { panic!("{names:?}: {got:?}") };
            let face = e.face();
            let who = galeed_chain::consensus::who_in(&face);
            assert_eq!((e.kind(), who.len()), (RECEIPT_UNREADABLE, named), "{names:?}: {who:?}");
            assert!(who.iter().filter(|(n, _)| n.starts_with("none")).all(|(_, said)| said.starts_with(NO_RECEIPT)), "victim: one not told which node to change: {who:?}");
            assert_eq!((face.get("chainId"), face.get("tx").and_then(Value::as_str)), (Some(&Value::Int(1)), Some(format!("0x{}", "cd".repeat(32)).as_str())));
        }
    }
}
