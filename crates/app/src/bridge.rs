use galeed::json::Value;
use galeed_ethbridge::host::{Book, Chains, Decimal, Log, Reads, Receipt, Said, Seen, Sender};
use galeed_ethbridge::judge::{self, Judged, State};
use galeed_ethbridge::table::{self as eb, EthLane, WithdrawLane};
use galeed_ethbridge::steps as ws;
use galeed_ethbridge::withdraw::{self as wd, Proves};
use galeed_ethbridge::{abi, deposit, find};
use std::path::{Path, PathBuf};

pub type Flow = eb::Flow<Value>;

pub fn wire_up() {
    galeed_cli::net::landed_by(|l| {
        follow(l);
        crate::moves::follow(l);
    });
}

pub const FLOWS: &str = galeed_store::places::fixed::BRIDGE_FLOWS;

pub const R_NO_LANE: &str = "bridge.no-lane";
pub const R_NOT_HOME: &str = "bridge.not-home";
pub const R_NO_BRIDGE: &str = "bridge.no-bridge";
pub const R_IN_FLIGHT: &str = "bridge.in-flight";
pub const R_UNSAVED: &str = "bridge.unsaved";
pub const R_UNREAD: &str = judge::E_FLOW_UNREAD;
pub const R_SHORT: &str = "bridge.short";
pub const R_ALL_UNSETTLED: &str = "bridge.all-unsettled";
pub const R_ZERO: &str = "bridge.zero";
pub const R_FIND_OTHER: &str = "bridge.find-other";
pub const R_FIND_KIND: &str = "bridge.find-kind";
pub const R_FIND_PENDING: &str = "bridge.find-pending";
pub const R_REVERTED: &str = "bridge.reverted";
pub const R_BACK_REVERTED: &str = "bridge.back-reverted";
pub const R_NO_FLOW: &str = "bridge.no-flow";
pub const R_NOTHING_NEXT: &str = "bridge.nothing-next";
pub const R_L1_SHORT: &str = ws::E_FLOW_L1_SHORT;
pub const R_L1_CODE: &str = ws::E_FLOW_L1_CODE;
pub const R_CLAIM_FAILS: &str = ws::E_FLOW_CLAIM_FAILS;
pub const R_NOT_YET: &str = ws::E_FLOW_NOT_YET;
pub const R_PROOF_UNREAD: &str = wd::E_FLOW_PROOF_UNREAD;
pub const R_PROOF_BAD: &str = wd::E_FLOW_PROOF_BAD;
pub const R_GAME_TYPE: &str = wd::E_FLOW_GAME_TYPE;

pub const SCAN_BLOCKS: u64 = 7_200;

const M_RECEIPT: &str = "eth_getTransactionReceipt";
const M_TX: &str = "eth_getTransactionByHash";
const M_CODE: &str = "eth_getCode";
const M_BALANCE: &str = "eth_getBalance";
const M_CALL: &str = "eth_call";
const M_BLOCK: &str = "eth_getBlockByNumber";
const M_PROOF: &str = "eth_getProof";

pub(crate) mod key {
    pub const FLOWS: &str = "flows";
    pub const ID: &str = "id";
    pub const KIND: &str = "kind";
    pub const FROM: &str = "from";
    pub const TO: &str = "to";
    pub const COIN: &str = "coin";
    pub const AMOUNT: &str = "amount";
    pub const KEY: &str = "key";
    pub const STEPS: &str = "steps";
    pub const STEP: &str = "step";
    pub const CHAIN: &str = "chain";
    pub const STATE: &str = "state";
    pub const TX: &str = "tx";
    pub const KEEP: &str = "keep";
    pub const NEXT_AT: &str = "nextAt";
    pub const HANDS: &str = "hands";
    pub const BEGAN: &str = "began";
    pub const HANDED: &str = "handed";
    pub const EXTRA: &str = "extra";
    pub const ARRIVE_TX: &str = "arriveTx";
    pub const EXPECT_AT: &str = "expectAt";
    pub const UNREAD: &str = "unread";
    pub const NAME: &str = "name";
    pub const DETAIL: &str = "detail";
    pub const FEE_CAP: &str = "feeCap";
    pub const HELD: &str = "held";
    pub const BRIDGE: &str = "bridge";
    pub const FROM_CHAIN: &str = "fromChain";
    pub const TO_CHAIN: &str = "toChain";
    pub const EXPECT_SECS: &str = "expectSecs";
    pub const FOUND: &str = "found";
    pub const ADDED: &str = "added";
    pub const FROM_BLOCK: &str = "fromBlock";
    pub const TO_BLOCK: &str = "toBlock";
    pub const WITHDRAWAL_HASH: &str = "withdrawalHash";
    pub const GAME: &str = "game";
    pub const PROVEN_AT: &str = "provenAt";
    pub const CLAIM_AT: &str = "claimAt";
    pub const PROVE_TX: &str = "proveTx";
    pub const CLAIM_TX: &str = "claimTx";
    pub const L1_SHORT: &str = "l1Short";
    pub const L1_NEED: &str = "l1Need";
    pub const L1_HAVE: &str = "l1Have";
    pub const CLAIM_AFTER: &str = "claimAfter";
    pub const STEP_NEXT: &str = "step";
    pub const FLOW_ID: &str = "flow";
}

fn obj(m: Vec<(&str, Value)>) -> Value {
    let mut m: Vec<(String, Value)> = m.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn flow_face(f: &Flow) -> Value {
    let step = |x: &eb::FlowStep| obj(vec![(key::STEP, s(&x.step)), (key::CHAIN, Value::Int(x.chain)), (key::STATE, s(&x.state)), (key::TX, s(&x.tx))]);
    obj(vec![
        (key::ID, s(&f.id)),
        (key::KIND, s(&f.kind)),
        (key::FROM, Value::Int(f.from)),
        (key::TO, Value::Int(f.to)),
        (key::COIN, s(&f.coin)),
        (key::AMOUNT, s(&f.amount)),
        (key::KEY, s(&f.key)),
        (key::STEPS, Value::Arr(f.steps.iter().map(step).collect())),
        (key::KEEP, Value::Obj(f.keep.iter().map(|(k, v)| (k.clone(), s(v))).collect())),
        (key::NEXT_AT, f.next_at.map_or(Value::Null, Value::Int)),
        (key::HANDS, Value::Bool(f.hands)),
        (key::BEGAN, Value::Int(f.began)),
        (key::HANDED, Value::Bool(f.handed)),
        (key::EXTRA, Value::Obj(f.extra.clone())),
    ])
}

fn flow_of(v: &Value) -> Option<Flow> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let int = |k: &str| match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let flag = |k: &str| match v.get(k) {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    };
    let steps = v.get(key::STEPS)?.as_arr()?.iter().map(|x| {
        let t = |k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
        let chain = match x.get(key::CHAIN) {
            Some(Value::Int(n)) => *n,
            _ => return None,
        };
        Some(eb::FlowStep { step: t(key::STEP)?, chain, state: t(key::STATE)?, tx: t(key::TX)? })
    }).collect::<Option<Vec<_>>>()?;
    let keep = match v.get(key::KEEP) {
        Some(Value::Obj(m)) => m.iter().map(|(k, x)| x.as_str().map(|x| (k.clone(), x.to_string()))).collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let extra = match v.get(key::EXTRA) {
        Some(Value::Obj(m)) => m.clone(),
        _ => return None,
    };
    let next_at = match v.get(key::NEXT_AT) {
        Some(Value::Int(n)) => Some(*n),
        Some(Value::Null) => None,
        _ => return None,
    };
    Some(Flow {
        id: text(key::ID)?,
        kind: text(key::KIND)?,
        from: int(key::FROM)?,
        to: int(key::TO)?,
        coin: text(key::COIN)?,
        amount: text(key::AMOUNT)?,
        key: text(key::KEY)?,
        steps,
        keep,
        next_at,
        hands: flag(key::HANDS)?,
        began: int(key::BEGAN)?,
        handed: flag(key::HANDED)?,
        extra,
    })
}

pub fn path_of(data: &Path, account: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &crate::roster::written_address(account)).map(|p| p.join(FLOWS))
}

pub fn flows(data: &Path, account: &str) -> Result<Vec<Flow>, Said> {
    let unread = |why: String| (R_UNREAD.to_string(), why);
    let Some(v) = crate::kept::load(path_of(data, account).as_deref()).map_err(unread)? else { return Ok(Vec::new()) };
    let rows = v.get(key::FLOWS).and_then(Value::as_arr).ok_or_else(|| unread(FLOWS.to_string()))?;
    rows.iter().map(|r| flow_of(r).ok_or_else(|| unread(FLOWS.to_string()))).collect()
}

const REST_MS: u64 = 2;
const REST_CAP_MS: u64 = 200;
const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

fn rows_of(plain: Option<&[u8]>) -> Result<Vec<Flow>, String> {
    let Some(raw) = plain else { return Ok(Vec::new()) };
    let v = galeed::json::read_open(raw).ok_or_else(|| crate::lang::with_detail(R_UNREAD, crate::kept::UNREADABLE))?;
    let rows = v.get(key::FLOWS).and_then(Value::as_arr).ok_or_else(|| crate::lang::with_detail(R_UNREAD, FLOWS))?;
    rows.iter().map(|r| flow_of(r).ok_or_else(|| crate::lang::with_detail(R_UNREAD, FLOWS))).collect()
}

fn rewrite(data: &Path, account: &str, mut change: impl FnMut(&mut Vec<Flow>)) -> Result<(), String> {
    let path = path_of(data, account).ok_or_else(|| account.to_string())?;
    let mut rest = REST_MS;
    let until = std::time::Instant::now() + WAIT;
    loop {
        let seen = galeed_store::local::read_seen(&path).map_err(|e| crate::lang::with_detail(R_UNREAD, crate::kept::said_of(&e)))?;
        let before = rows_of(seen.as_ref().map(|(plain, _)| plain.as_slice()))?;
        let mut rows = before.clone();
        change(&mut rows);
        if rows == before {
            return Ok(());
        }
        let bytes = galeed::json::canonical(&obj(vec![(key::FLOWS, Value::Arr(rows.iter().map(flow_face).collect()))])).map_err(|t| t.name().to_string())?;
        if let Some(parent) = path.parent() {
            galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        match galeed_store::local::write_onto(&path, seen.as_ref().map(|(_, at)| at.as_slice()), &bytes) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::WouldBlock) && std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(rest));
                rest = (rest * 2).min(REST_CAP_MS);
            }
            Err(e) => return Err(crate::kept::said_of(&e)),
        }
    }
}

static SIGNING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

struct Signing(String);

impl Signing {
    fn now(id: &str) -> Signing {
        SIGNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(id.to_string());
        Signing(id.to_string())
    }
}

impl Drop for Signing {
    fn drop(&mut self) {
        let mut v = SIGNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = v.iter().position(|x| *x == self.0) {
            v.remove(i);
        }
    }
}

fn signing_here(id: &str) -> bool {
    SIGNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|x| x == id)
}

pub struct Kept<'a> {
    pub data: &'a Path,
    pub account: &'a str,
    pub mine: Option<Flow>,
}

impl Book for Kept<'_> {
    type X = Value;
    fn flows(&self) -> Result<Vec<Flow>, Said> {
        flows(self.data, self.account)
    }
    fn begin(&self, f: Flow) -> Result<(), Said> {
        rewrite(self.data, self.account, |rows| {
            if !rows.iter().any(|x| x.id == f.id) {
                rows.push(f.clone());
            }
        })
        .map_err(|why| (R_UNSAVED.to_string(), why))
    }
    fn change(&self, id: &str, f: &mut dyn FnMut(&mut Flow)) -> Result<(), String> {
        rewrite(self.data, self.account, |rows| {
            if let Some(m) = self.mine.as_ref().filter(|m| m.id == id && !rows.iter().any(|x| x.id == id)) {
                rows.push(m.clone());
            }
            rows.iter_mut().filter(|x| x.id == id).for_each(&mut *f);
        })
    }
    fn done(&self, id: &str) -> Result<(), String> {
        rewrite(self.data, self.account, |rows| rows.retain(|x| x.id != id))
    }
    fn found(&self, step: &str, tx: &str, f: Flow) -> Result<(), Said> {
        rewrite(self.data, self.account, |rows| {
            if !find::known_tx(rows, step, tx) {
                rows.push(f.clone());
            }
        })
        .map_err(|why| (R_UNSAVED.to_string(), why))
    }
}

pub struct On {
    net: galeed_cli::net::Net,
    eps: galeed_chain::endpoints::Endpoints,
    chain: u64,
}

impl On {
    pub fn of(w: &crate::publish::Wire) -> Result<On, String> {
        let (net, eps) = crate::publish::net_of(w)?;
        Ok(On { net, eps, chain: w.chain_id })
    }

    fn read(&self, method: &str, params: Vec<Value>) -> Result<Value, Said> {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        self.net.read_value(&self.eps, self.chain, method, Value::Arr(params), &mut weakest).map_err(|f| (R_UNREAD.to_string(), crate::publish::says_of(&f)))
    }

    pub(crate) fn sent(&self, key: &galeed::cryptox::Privkey, call: &galeed_anchor::tx::Call, priced: galeed_cli::net::Priced, note: &dyn Fn(&str) -> Result<(), Value>) -> Result<(String, Value), Value> {
        self.sent_or_before(key, call, priced, note).map(|(tx, receipt, _)| (tx, receipt))
    }

    pub(crate) fn sent_or_before(&self, key: &galeed::cryptox::Privkey, call: &galeed_anchor::tx::Call, priced: galeed_cli::net::Priced, note: &dyn Fn(&str) -> Result<(), Value>) -> Result<(String, Value, bool), Value> {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        self.net.send_call_noted(&self.eps, self.chain, key, call, Some(priced), note, &mut weakest).map(|(signed, receipt)| (galeed::hexform::encode(&signed.tx_hash), receipt, signed.raw.is_empty()))
    }

    pub(crate) fn emptied(&self, key: &galeed::cryptox::Privkey, to: &[u8; 20], value: u128, fees: galeed_chain::send::Fees) -> Result<(String, Value), Value> {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        self.net.send_rest(&self.eps, self.chain, key, to, value, fees, &mut weakest, &mut |_| ()).map(|(sent, receipt)| (sent.tx, receipt))
    }

    pub(crate) fn landed_before(&self, sender: &[u8; 20], to: &[u8; 20], value: Option<u128>) -> Option<(String, Value)> {
        self.net.landed_before(&self.eps, self.chain, sender, to, value)
    }

    pub fn has_code(&self, at: &str) -> Result<bool, Said> {
        let code = self.read(M_CODE, vec![s(at), s("latest")])?;
        Ok(code.as_str().and_then(galeed::hexform::decode).is_some_and(|c| !c.is_empty()))
    }

    pub fn held(&self, who: &str) -> Result<u128, Said> {
        let v = self.read(M_BALANCE, vec![s(who), s("latest")])?;
        v.as_str().and_then(galeed_chain::settle::wei).ok_or_else(|| (R_UNREAD.to_string(), M_BALANCE.to_string()))
    }

    fn head(&self) -> Result<u64, Said> {
        galeed_chain::consensus::head_block(&self.net.wire, &self.eps, self.chain).map(|(h, _)| h).map_err(|_| (R_UNREAD.to_string(), self.chain.to_string()))
    }

    fn sender_of(&self, tx: &str) -> Result<String, Said> {
        let t = self.read(M_TX, vec![s(tx)])?;
        t.get("from").and_then(Value::as_str).map(str::to_ascii_lowercase).ok_or_else(|| (R_UNREAD.to_string(), tx.to_string()))
    }
}

fn quantity(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)
}

fn hex32(v: Option<&Value>) -> Option<[u8; 32]> {
    v.and_then(Value::as_str).and_then(galeed::hexform::decode).and_then(|b| b.try_into().ok())
}

fn word_of(hex: &str) -> Option<[u8; 32]> {
    let digits = hex.trim().strip_prefix("0x")?;
    if digits.is_empty() || digits.len() > 64 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let padded = format!("{digits:0>64}");
    galeed::hexform::decode_digits(padded.as_bytes()).and_then(|b| b.try_into().ok())
}

impl Reads for On {
    fn receipt(&self, tx: &str) -> Result<Option<Receipt>, Said> {
        let v = self.read(M_RECEIPT, vec![s(tx)])?;
        if v == Value::Null {
            return Ok(None);
        }
        let bad = |k: &str| (R_UNREAD.to_string(), format!("{tx} {k}"));
        let status = quantity(v.get("status")).ok_or_else(|| bad("status"))?;
        let block = quantity(v.get("blockNumber")).ok_or_else(|| bad("blockNumber"))?;
        let mut logs = Vec::new();
        for l in v.get("logs").and_then(Value::as_arr).map(Vec::as_slice).unwrap_or_default() {
            let address = l.get("address").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let topics = l.get("topics").and_then(Value::as_arr).map(Vec::as_slice).unwrap_or_default().iter().filter_map(|t| hex32(Some(t))).collect();
            let data = l.get("data").and_then(Value::as_str).and_then(galeed::hexform::decode).unwrap_or_default();
            let index = quantity(l.get("logIndex")).ok_or_else(|| bad("logIndex"))?;
            let block_hash = hex32(l.get("blockHash")).ok_or_else(|| bad("blockHash"))?;
            logs.push(Log { address, topics, data, index, block_hash });
        }
        Ok(Some(Receipt { status, block, logs }))
    }

    fn value(&self, tx: &str) -> Result<Option<[u8; 32]>, Said> {
        let t = self.read(M_TX, vec![s(tx)])?;
        Ok(t.get("value").and_then(Value::as_str).and_then(word_of))
    }

    fn logs(&self, at: &str, topics: Vec<Vec<String>>, index: usize, from: u64, to: u64) -> Result<Vec<Seen>, Said> {
        let topic = |t: &Vec<String>| match t.as_slice() {
            [one] => s(one),
            many => Value::Arr(many.iter().map(|x| s(x)).collect()),
        };
        let filter = vec![
            (galeed_chain::logs::ADDRESS.to_string(), s(at)),
            (galeed_chain::logs::TOPICS.to_string(), Value::Arr(topics.iter().map(topic).collect())),
        ];
        let got = galeed_chain::logs::logs(&self.net.wire, &self.eps, self.chain, &filter, galeed_chain::logs::Subject::At(index), from, Some(to), &mut |_, _| {}).map_err(|e| (R_UNREAD.to_string(), format!("{e:?}")))?;
        Ok(got.logs.iter().map(|l| Seen {
            tx: l.get("transactionHash").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase(),
            data: l.get("data").and_then(Value::as_str).and_then(galeed::hexform::decode).unwrap_or_default(),
        }).collect())
    }
}

pub struct Wired<'a> {
    pub data: &'a Path,
    pub account: &'a str,
}

impl Chains for Wired<'_> {
    type On = On;
    fn on(&self, chain: u64) -> Result<On, String> {
        let w = crate::endpoints::chain_line(self.data, self.account, chain).ok_or_else(|| crate::lang::with_detail(crate::endpoints::R_NO_NODES, chain))?;
        On::of(&w)
    }
}

pub struct Dec;

impl Decimal for Dec {
    fn decimal(&self, word: &[u8; 32]) -> String {
        crate::publish::decimal_of_word(&galeed::hexform::encode(word)).unwrap_or_default()
    }
}

pub struct Pv<'a> {
    pub l1: Result<&'a On, String>,
    pub l2: &'a On,
}

impl Pv<'_> {
    fn one(&self) -> Result<&On, Said> {
        self.l1.clone().map_err(|why| (R_UNREAD.to_string(), why))
    }
}

fn trouble_words(t: &galeed_chain::rpc::Trouble) -> String {
    match t {
        galeed_chain::rpc::Trouble::Node(w) | galeed_chain::rpc::Trouble::NotServed(w) | galeed_chain::rpc::Trouble::Contradiction(w) => w.clone(),
        other => format!("{other:?}"),
    }
}

fn proof_unread(why: impl std::fmt::Display) -> Said {
    (wd::E_FLOW_PROOF_UNREAD.to_string(), why.to_string())
}

fn hex_list(v: Option<&Value>) -> Vec<Vec<u8>> {
    v.and_then(Value::as_arr).map(Vec::as_slice).unwrap_or_default().iter().filter_map(|x| x.as_str().and_then(galeed::hexform::decode)).collect()
}

impl On {
    fn at_head(&self, at: &str, data: &[u8]) -> galeed_chain::consensus::Reading {
        let call = obj(vec![("to", s(at)), ("data", s(&galeed::hexform::encode(data)))]);
        galeed_chain::consensus::at_head(&self.net.wire, &self.eps, self.chain, M_CALL, vec![call])
    }
}

fn reading_said(r: &galeed_chain::consensus::Reading) -> String {
    galeed::json::canonical(&r.face()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|_| r.kind().to_string())
}

fn answered(r: &galeed_chain::consensus::Reading) -> Option<Vec<u8>> {
    r.agreed_value().or(r.single_source_value()).and_then(Value::as_str).and_then(galeed::hexform::decode)
}

impl Proves for Pv<'_> {
    fn l1_call(&self, at: &str, data: &[u8]) -> Result<Vec<u8>, Said> {
        let r = self.one()?.at_head(at, data);
        answered(&r).ok_or_else(|| (R_UNREAD.to_string(), reading_said(&r)))
    }

    fn l1_answer(&self, at: &str, data: &[u8]) -> Result<Option<Vec<u8>>, Said> {
        let r = self.one()?.at_head(at, data);
        match answered(&r) {
            Some(b) => Ok(Some(b)),
            None if r.reverted() => Ok(None),
            None => Err((R_UNREAD.to_string(), reading_said(&r))),
        }
    }

    fn l1_now(&self) -> Result<u64, Said> {
        let on = self.one()?;
        let (method, params) = galeed_chain::chaintime::latest_ask();
        let params = params.as_arr().cloned().unwrap_or_default();
        let b = on.read(&method, params)?;
        quantity(b.get("timestamp")).ok_or_else(|| (R_UNREAD.to_string(), method))
    }

    fn l2_head(&self) -> Result<u64, Said> {
        self.l2.head().map_err(|(_, d)| proof_unread(d))
    }

    fn l2_header(&self, n: u64) -> Result<(Vec<(String, String)>, [u8; 32]), Said> {
        let params = galeed_chain::chaintime::block_params(n).as_arr().cloned().unwrap_or_default();
        let b = self.l2.read(M_BLOCK, params).map_err(|(_, d)| proof_unread(d))?;
        let hash = hex32(b.get("hash")).ok_or_else(|| proof_unread(format!("block {n} has no hash")))?;
        let fields = galeed_chain::ahead::HEADER_FIELDS.iter().filter_map(|k| b.get(k).and_then(Value::as_str).map(|v| ((*k).to_string(), v.to_string()))).collect();
        Ok((fields, hash))
    }

    fn l2_proof(&self, node: usize, addr: &str, slot: &[u8; 32], n: u64) -> Option<(String, Result<(Vec<Vec<u8>>, Vec<Vec<u8>>), Said>)> {
        let url = self.l2.eps.of(self.l2.chain).get(node)?;
        let params = Value::Arr(vec![s(addr), Value::Arr(vec![s(&galeed::hexform::encode(slot))]), galeed_chain::consensus::block_tag(n)]);
        let got = match self.l2.net.wire.call(url, M_PROOF, &params) {
            Ok(v) => {
                let account = hex_list(v.get("accountProof"));
                let storage = v.get("storageProof").and_then(Value::as_arr).and_then(|a| a.first()).map(|x| hex_list(x.get("proof"))).unwrap_or_default();
                if account.is_empty() { Err(proof_unread("no account proof")) } else { Ok((account, storage)) }
            }
            Err(t) => Err(proof_unread(trouble_words(&t))),
        };
        Some((galeed_net::sayable(url), got))
    }

    fn l1_cost(&self, gas: u64) -> Result<u128, Said> {
        let on = self.one()?;
        Ok(galeed_chain::settle::fee_reading(&on.net.wire, &on.eps, on.chain).fees.at_gas(gas))
    }

    fn l1_balance(&self, who: &str) -> Result<u128, Said> {
        self.one()?.held(who)
    }

    fn l1_code(&self, who: &str) -> Result<bool, Said> {
        self.one()?.has_code(who)
    }

    fn l1_limit(&self, from: &str, call: &abi::Call) -> Result<Result<u64, String>, Said> {
        let on = self.one()?;
        let from = crate::key::Address::parse(from).ok_or_else(|| (R_UNREAD.to_string(), from.to_string()))?.0;
        let to = crate::key::Address::parse(&call.to).ok_or_else(|| (R_UNREAD.to_string(), call.to.clone()))?.0;
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        match on.net.estimate(&on.eps, on.chain, galeed_cli::net::valued_call(&from, &to, 0, &call.data), &mut weakest) {
            Ok(g) => Ok(Ok(g)),
            Err(f) if f.get(galeed_cli::names::K_REASON).and_then(Value::as_str) == Some(galeed_cli::codes::Reason::EstimateRevert.as_str()) => Ok(Err(crate::publish::says_of(&f))),
            Err(f) => Err((R_UNREAD.to_string(), crate::publish::says_of(&f))),
        }
    }
}

struct Funnel<'a> {
    on: &'a On,
    key: &'a galeed::cryptox::Privkey,
    fees: galeed_chain::send::Fees,
    all: bool,
}

impl Sender for Funnel<'_> {
    type Sent = (String, Value);
    type Fail = Value;
    fn send(&self, call: &abi::Call, value: &str, note: &dyn Fn(&str) -> Result<(), String>) -> Result<Self::Sent, Self::Fail> {
        let bad = |why: &str| galeed::answer::refused(R_UNSAVED, vec![(galeed_cli::names::K_DETAIL, s(why))]);
        let to = crate::key::Address::parse(&call.to).ok_or_else(|| bad(&call.to))?.0;
        let value = value.parse::<u128>().map_err(|_| bad(value))?;
        let c = galeed_anchor::tx::Call::WithValue { to, value, data: call.data.clone() };
        self.on.sent(self.key, &c, galeed_cli::net::Priced { fees: self.fees, rest: self.all }, &|tx: &str| note(tx).map_err(|why| bad(&why)))
    }
    fn tx_of(&self, sent: &Self::Sent) -> String {
        sent.0.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    All,
    Wei(u128),
}

pub const ALL: &str = "all";

impl Amount {
    pub fn of(text: &str) -> Result<Amount, &'static str> {
        match text.trim() {
            ALL => Ok(Amount::All),
            t => wei_of(t).map(Amount::Wei),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    Open { to: u64 },
    NoLane,
    NotHome { to: u64 },
    NoBridge { to: u64 },
    InFlight { to: u64 },
    Unread { to: u64, why: String },
}

impl Gate {
    pub fn to(&self) -> Option<u64> {
        match self {
            Gate::NoLane => None,
            Gate::Open { to } | Gate::NotHome { to } | Gate::NoBridge { to } | Gate::InFlight { to } | Gate::Unread { to, .. } => Some(*to),
        }
    }

    pub fn refusal(&self) -> Option<String> {
        match self {
            Gate::Open { .. } => None,
            Gate::NoLane => Some(R_NO_LANE.to_string()),
            Gate::NotHome { to } => Some(crate::lang::with_detail(R_NOT_HOME, to)),
            Gate::NoBridge { to } => Some(crate::lang::with_detail(R_NO_BRIDGE, to)),
            Gate::InFlight { to } => Some(crate::lang::with_detail(R_IN_FLIGHT, to)),
            Gate::Unread { why, .. } => Some(why.clone()),
        }
    }
}

pub fn lane_of(home: &[u64], from: u64) -> Result<EthLane, Gate> {
    lane_to(home, from, None)
}

pub fn lane_to(home: &[u64], from: u64, to: Option<u64>) -> Result<EthLane, Gate> {
    let to = match to {
        Some(t) => t,
        None => crate::ethbridge::to_of(home, from).ok_or(Gate::NoLane)?,
    };
    let lane = eb::lane(from, to).ok_or(Gate::NoLane)?;
    if !home.contains(&to) {
        return Err(Gate::NotHome { to });
    }
    Ok(lane)
}

pub fn gate_here(home: &[u64], from: u64, live: &[Flow]) -> Result<EthLane, Gate> {
    gate_to(home, from, live, None)
}

pub fn gate_to(home: &[u64], from: u64, live: &[Flow], to: Option<u64>) -> Result<EthLane, Gate> {
    let lane = lane_to(home, from, to)?;
    if deposit::in_flight(live, lane.from, lane.to) {
        return Err(Gate::InFlight { to: lane.to });
    }
    Ok(lane)
}


pub fn gate_on(on: &On, lane: &EthLane) -> Gate {
    match on.has_code(lane.bridge.send) {
        Ok(true) => Gate::Open { to: lane.to },
        Ok(false) => Gate::NoBridge { to: lane.to },
        Err((n, d)) => Gate::Unread { to: lane.to, why: crate::lang::with_detail(&n, d) },
    }
}

fn home_of(data: &Path, account: &str) -> Vec<u64> {
    crate::endpoints::home_chains(data, account).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Back {
    pub need: u128,
    pub have: u128,
    pub claim_after: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    pub from: u64,
    pub to: u64,
    pub amount: u128,
    pub fee_cap: u128,
    pub held: u128,
    pub expect_secs: u64,
    pub bridge: String,
    pub back: Option<Back>,
}

impl Trial {
    pub fn face(&self) -> Vec<(&'static str, Value)> {
        let mut m = vec![
            (key::AMOUNT, s(&self.amount.to_string())),
            (key::BRIDGE, s(&self.bridge.to_ascii_lowercase())),
            (key::EXPECT_SECS, Value::Int(self.expect_secs)),
            (key::FEE_CAP, s(&self.fee_cap.to_string())),
            (key::FROM_CHAIN, Value::Int(self.from)),
            (key::HELD, s(&self.held.to_string())),
            (key::TO_CHAIN, Value::Int(self.to)),
        ];
        if let Some(b) = &self.back {
            m.push((key::CLAIM_AFTER, Value::Int(b.claim_after)));
            m.push((key::L1_HAVE, s(&b.have.to_string())));
            m.push((key::L1_NEED, s(&b.need.to_string())));
            m.sort_by(|x, y| x.0.cmp(y.0));
        }
        m
    }
}

pub fn back_lane(home: &[u64], from: u64) -> Result<WithdrawLane, Gate> {
    let to = eb::withdraw_targets(from).first().copied().ok_or(Gate::NoLane)?;
    let lane = eb::withdraw_lane(from, to).ok_or(Gate::NoLane)?;
    if !home.contains(&to) {
        return Err(Gate::NotHome { to });
    }
    Ok(lane)
}

pub fn goes_back_from(from: u64) -> bool {
    !eb::withdraw_targets(from).is_empty()
}

fn opened(data: &Path, account: &str, w: &crate::publish::Wire, to: Option<u64>) -> Result<(EthLane, On), String> {
    let live = flows(data, account).map_err(|(n, d)| crate::lang::with_detail(&n, d))?;
    let lane = gate_to(&home_of(data, account), w.chain_id, &live, to).map_err(|g| g.refusal().unwrap_or_default())?;
    let on = On::of(w)?;
    if let Some(why) = gate_on(&on, &lane).refusal() {
        return Err(why);
    }
    Ok((lane, on))
}

fn opened_back(data: &Path, account: &str, w: &crate::publish::Wire) -> Result<(WithdrawLane, On, On), String> {
    let lane = back_lane(&home_of(data, account), w.chain_id).map_err(|g| g.refusal().unwrap_or_default())?;
    let l2 = On::of(w)?;
    let l1 = Wired { data, account }.on(lane.to)?;
    Ok((lane, l2, l1))
}

fn short(name: &str, chain: u64, need: u128, have: u128) -> String {
    use galeed_cli::names as n;
    crate::lang::with_detail(name, format!("{}={chain}:{}={need}:{}={have}", n::K_CHAIN, n::K_NEED, n::K_HAVE))
}

pub(crate) fn priced(on: &On, call: abi::Call, me: &[u8; 20], amount: Amount) -> Result<(u128, galeed_chain::send::Fees, u128, abi::Call), String> {
    let to = crate::key::Address::parse(&call.to).ok_or_else(|| call.to.clone())?.0;
    let said = |f: Value| crate::publish::says_of(&f);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let me_hex = galeed::hexform::encode(me);
    match amount {
        Amount::All => match galeed_cli::succession::sweep_reading_of(&on.net, &on.eps, on.chain, me, &to, &call.data, &mut weakest).map_err(said)? {
            galeed_cli::succession::Sweep::Send { held, value, fees } => Ok((value, fees, held, call)),
            galeed_cli::succession::Sweep::Short { held, cost } => Err(short(R_SHORT, on.chain, cost, held)),
            galeed_cli::succession::Sweep::Unsettled { held } => Err(crate::lang::with_detail(R_ALL_UNSETTLED, format!("{}={}:{}={held}", galeed_cli::names::K_CHAIN, on.chain, galeed_cli::names::K_HAVE))),
        },
        Amount::Wei(0) => Err(R_ZERO.to_string()),
        Amount::Wei(value) => {
            let held = on.held(&me_hex).map_err(|(n, d)| crate::lang::with_detail(&n, d))?;
            if held <= value {
                return Err(short(R_SHORT, on.chain, value.saturating_add(1), held));
            }
            let fees = on.net.plan_fees_valued(&on.eps, on.chain, me, &to, value, &call.data, &mut weakest).map_err(said)?;
            let need = fees.cap_wei().saturating_add(value);
            if held < need {
                return Err(short(R_SHORT, on.chain, need, held));
            }
            Ok((value, fees, held, call))
        }
    }
}

fn said_text((n, d): Said) -> String {
    crate::lang::with_detail(&n, d)
}

fn proving_short(name: &str, detail: &str, chain: u64) -> Option<String> {
    let wei: Vec<u128> = detail.split(' ').filter_map(|w| w.parse().ok()).collect();
    match (name == ws::E_FLOW_L1_SHORT, wei.as_slice()) {
        (true, [have, need]) => Some(short(name, chain, *need, *have)),
        _ => None,
    }
}

fn checked_back(l1: &On, l2: &On, lane: &WithdrawLane, me: &str) -> Result<ws::Checked, String> {
    ws::check(&Pv { l1: Ok(l1), l2 }, lane, me, false).map_err(|(n, d)| proving_short(&n, &d, l1.chain).unwrap_or_else(|| said_text((n, d))))
}

pub fn trial(data: &Path, account: &str, me: &str, w: &crate::publish::Wire, amount: Amount, to: Option<u64>) -> Result<Trial, String> {
    let me_b = crate::key::Address::parse(me).ok_or_else(|| me.to_string())?.0;
    if goes_back_from(w.chain_id) {
        let (lane, l2, l1) = opened_back(data, account, w)?;
        let c = checked_back(&l1, &l2, &lane, me)?;
        let call = wd::initiate_call(&lane, me, eb::WITHDRAW_MIN_GAS)?;
        let (amount, fees, held, _) = priced(&l2, call, &me_b, amount)?;
        let back = Back { need: c.need, have: c.have, claim_after: c.claim_after };
        return Ok(Trial { from: lane.from, to: lane.to, amount, fee_cap: fees.cap_wei(), held, expect_secs: c.claim_after, bridge: lane.passer.to_string(), back: Some(back) });
    }
    let (lane, on) = opened(data, account, w, to)?;
    let call = deposit::call_for(lane.bridge.kind, lane.bridge.send)?;
    let (amount, fees, held, _) = priced(&on, call, &me_b, amount)?;
    Ok(Trial { from: lane.from, to: lane.to, amount, fee_cap: fees.cap_wei(), held, expect_secs: lane.expect_secs, bridge: lane.bridge.send.to_string(), back: None })
}

pub fn send(data: &Path, who: &crate::account::Signer, w: &crate::publish::Wire, amount: Amount, to: Option<u64>, now: u64) -> crate::publish::Step {
    let bad = |says: String| crate::publish::Step { ok: false, says, entry_id: String::new() };
    let account = who.account().to_string();
    let _acting = galeed_cli::net::acting_as(Some((data, account.as_str())));
    let key = match crate::publish::key_for(data, who, crate::publish::Effect::KeyOwn) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    if goes_back_from(w.chain_id) {
        return send_back(data, &account, &key, w, amount, now);
    }
    let (lane, on) = match opened(data, &account, w, to) {
        Ok(x) => x,
        Err(why) => return bad(why),
    };
    let me = key.address();
    let call = match deposit::call_for(lane.bridge.kind, lane.bridge.send) {
        Ok(c) => c,
        Err(why) => return bad(why),
    };
    let (value, fees, _, call) = match priced(&on, call, &me, amount) {
        Ok(x) => x,
        Err(why) => return bad(why),
    };
    let me_hex = galeed::hexform::encode(&me);
    let value = value.to_string();
    let id = find::id_of(&me_hex, now, &value);
    let f: Flow = eb::deposit(&id, lane.from, lane.to, &me_hex, &value, now);
    let _signing = Signing::now(&id);
    let book = Kept { data, account: &account, mine: Some(f.clone()) };
    match deposit::send(&book, &Funnel { on: &on, key: &key, fees, all: amount == Amount::All }, f, &call, &value) {
        Ok((tx, receipt)) => match galeed_cli::net::landed(Some(&receipt)) {
            Ok(_) => crate::publish::Step { ok: true, says: tx, entry_id: id },
            Err(_) => {
                deposit::reverted(&book, &id);
                bad(crate::lang::with_detail(R_REVERTED, tx))
            }
        },
        Err(deposit::Failed::Unsaved((n, d))) => bad(crate::lang::with_detail(&n, d)),
        Err(deposit::Failed::Send(face)) => bad(crate::publish::says_of(&face)),
    }
}

fn send_back(data: &Path, account: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, amount: Amount, now: u64) -> crate::publish::Step {
    let bad = |says: String| crate::publish::Step { ok: false, says, entry_id: String::new() };
    let (lane, l2, l1) = match opened_back(data, account, w) {
        Ok(x) => x,
        Err(why) => return bad(why),
    };
    let me = key.address();
    let me_hex = galeed::hexform::encode(&me);
    if let Err(why) = checked_back(&l1, &l2, &lane, &me_hex) {
        return bad(why);
    }
    let call = match wd::initiate_call(&lane, &me_hex, eb::WITHDRAW_MIN_GAS) {
        Ok(c) => c,
        Err(why) => return bad(why),
    };
    let (value, fees, _, call) = match priced(&l2, call, &me, amount) {
        Ok(x) => x,
        Err(why) => return bad(why),
    };
    let value = value.to_string();
    let id = find::id_of(&me_hex, now, &value);
    let f: Flow = eb::withdraw(&id, eb::KIND_ETH_WITHDRAW, lane.from, lane.to, &me_hex, eb::COIN_NATIVE, &value, now);
    let _signing = Signing::now(&id);
    let book = Kept { data, account, mine: Some(f.clone()) };
    match deposit::send_step(&book, &Funnel { on: &l2, key, fees, all: amount == Amount::All }, f, eb::STEP_INITIATE, &call, &value) {
        Ok((tx, receipt)) => match galeed_cli::net::landed(Some(&receipt)) {
            Ok(_) => crate::publish::Step { ok: true, says: tx, entry_id: id },
            Err(_) => {
                let _ = book.change(&id, &mut |x| eb::step_landed(x, eb::STEP_INITIATE, false));
                bad(crate::lang::with_detail(R_BACK_REVERTED, tx))
            }
        },
        Err(deposit::Failed::Unsaved((n, d))) => bad(crate::lang::with_detail(&n, d)),
        Err(deposit::Failed::Send(face)) => bad(crate::publish::says_of(&face)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextTrial {
    pub id: String,
    pub step: &'static str,
    pub fee_cap: u128,
    pub held: u128,
}

impl NextTrial {
    pub fn face(&self) -> Vec<(&'static str, Value)> {
        vec![(key::FEE_CAP, s(&self.fee_cap.to_string())), (key::FLOW_ID, s(&self.id)), (key::HELD, s(&self.held.to_string())), (key::STEP_NEXT, s(self.step))]
    }
}

struct Ready {
    id: String,
    step: &'static str,
    call: abi::Call,
    fees: galeed_chain::send::Fees,
    held: u128,
    l1: On,
}

fn next_ready(data: &Path, account: &str, me: &str, id: &str, now: u64) -> Result<Ready, String> {
    let (chains, book) = (Wired { data, account }, Kept { data, account, mine: None });
    let mut f = flows(data, account).map_err(said_text)?.into_iter().find(|f| f.id == id).ok_or_else(|| crate::lang::with_detail(R_NO_FLOW, id))?;
    if !goes_back(&f) {
        return Err(crate::lang::with_detail(R_NOTHING_NEXT, id));
    }
    if !f.key.eq_ignore_ascii_case(me) {
        return Err(crate::lang::with_detail(R_FIND_OTHER, &f.key));
    }
    let l2 = chains.on(f.from)?;
    let l1 = chains.on(f.to)?;
    let p = Pv { l1: Ok(&l1), l2: &l2 };
    let state = match ws::judge(&p, &chains, &book, now, &mut f) {
        ws::Judged::At(s, _) => s,
        ws::Judged::Gone | ws::Judged::NoLane => return Err(crate::lang::with_detail(R_NOTHING_NEXT, id)),
    };
    match state {
        ws::State::Provable | ws::State::Reprove | ws::State::Finalizable => {}
        ws::State::AwaitGame | ws::State::Proven => return Err(crate::lang::with_detail(ws::E_FLOW_NOT_YET, word(Stage::Back(state)))),
        _ => return Err(crate::lang::with_detail(R_NOTHING_NEXT, word(Stage::Back(state)))),
    }
    let signer = f.key.clone();
    let next = ws::next(&p, &book, &mut f, state, &signer).map_err(said_text)?;
    let from = crate::key::Address::parse(me).ok_or_else(|| me.to_string())?.0;
    let to = crate::key::Address::parse(&next.call.to).ok_or_else(|| next.call.to.clone())?.0;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let fees = l1.net.plan_fees_valued(&l1.eps, l1.chain, &from, &to, 0, &next.call.data, &mut weakest).map_err(|f| crate::publish::says_of(&f))?;
    let fees = galeed_chain::send::Fees { gas_limit: fees.gas_limit.max(next.floor), ..fees };
    let held = l1.held(me).map_err(said_text)?;
    if held < fees.cap_wei() {
        return Err(short(ws::E_FLOW_L1_SHORT, l1.chain, fees.cap_wei(), held));
    }
    Ok(Ready { id: f.id.clone(), step: next.step, call: next.call, fees, held, l1 })
}

pub fn next_trial(data: &Path, account: &str, me: &str, id: &str, now: u64) -> Result<NextTrial, String> {
    let _acting = galeed_cli::net::acting_as(Some((data, account)));
    let r = next_ready(data, account, &me.to_ascii_lowercase(), id, now)?;
    Ok(NextTrial { id: r.id, step: r.step, fee_cap: r.fees.cap_wei(), held: r.held })
}

pub fn next(data: &Path, who: &crate::account::Signer, id: &str, now: u64) -> crate::publish::Step {
    let bad = |says: String| crate::publish::Step { ok: false, says, entry_id: String::new() };
    let account = who.account().to_string();
    let _acting = galeed_cli::net::acting_as(Some((data, account.as_str())));
    let key = match crate::publish::key_for(data, who, crate::publish::Effect::KeyOwn) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    let me = galeed::hexform::encode(&key.address());
    let r = match next_ready(data, &account, &me, id, now) {
        Ok(r) => r,
        Err(why) => return bad(why),
    };
    let book = Kept { data, account: &account, mine: None };
    let _signing = Signing::now(&r.id);
    ws::opened(&book, &r.id, r.step);
    let step = r.step;
    let noted = |tx: &str| book.change(&r.id, &mut |x| eb::step_sent(x, step, tx));
    match (Funnel { on: &r.l1, key: &key, fees: r.fees, all: false }).send(&r.call, "0", &noted) {
        Ok((tx, receipt)) => {
            let _ = book.change(&r.id, &mut |x| eb::step_sent(x, step, &tx));
            match galeed_cli::net::landed(Some(&receipt)) {
                Ok(_) => crate::publish::Step { ok: true, says: tx, entry_id: r.id.clone() },
                Err(_) => {
                    let _ = book.change(&r.id, &mut |x| eb::step_landed(x, step, false));
                    bad(crate::lang::with_detail(R_BACK_REVERTED, tx))
                }
            }
        }
        Err(face) => bad(crate::publish::says_of(&face)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    In(State),
    Back(ws::State),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub flow: Flow,
    pub state: Stage,
    pub unread: Option<Said>,
    pub l1_short: Option<bool>,
}

impl Row {
    pub fn of(flow: Flow, state: Stage, unread: Option<Said>) -> Row {
        Row { flow, state, unread, l1_short: None }
    }

    pub fn tx(&self) -> String {
        eb::step(&self.flow, first_step(&self.flow)).map(|x| x.tx.clone()).unwrap_or_default()
    }

    pub fn last_tx(&self) -> String {
        self.flow.steps.iter().rev().find(|x| !x.tx.is_empty()).map(|x| x.tx.clone()).unwrap_or_default()
    }

    pub fn expect_at(&self) -> u64 {
        let secs = eb::lane(self.flow.from, self.flow.to).map_or(0, |l| l.expect_secs);
        self.flow.began.saturating_add(secs)
    }

    pub fn face(&self) -> Value {
        let f = &self.flow;
        let arrive = eb::step(f, eb::STEP_ARRIVE).map(|x| x.tx.clone()).unwrap_or_default();
        let mut m = vec![
            (key::ID, s(&f.id)),
            (key::KIND, s(&f.kind)),
            (key::FROM, Value::Int(f.from)),
            (key::TO, Value::Int(f.to)),
            (key::AMOUNT, s(&f.amount)),
            (key::KEY, s(&f.key)),
            (key::STATE, s(word(self.state))),
            (key::TX, s(&self.tx())),
            (key::ARRIVE_TX, s(&arrive)),
            (key::BEGAN, Value::Int(f.began)),
            (key::EXPECT_AT, Value::Int(self.expect_at())),
            (key::UNREAD, self.unread.as_ref().map_or(Value::Null, |(n, d)| obj(vec![(key::NAME, s(n)), (key::DETAIL, s(d))]))),
        ];
        if goes_back(f) {
            let kept = |k: &str| s(f.kept(k).unwrap_or_default());
            let tx_of = |n: &str| s(&eb::step(f, n).map(|x| x.tx.clone()).unwrap_or_default());
            m.push((key::WITHDRAWAL_HASH, kept(eb::KEEP_HASH)));
            m.push((key::GAME, kept(eb::KEEP_GAME)));
            m.push((key::PROVEN_AT, kept(eb::KEEP_PROVEN_AT)));
            m.push((key::CLAIM_AT, f.next_at.map_or(Value::Null, Value::Int)));
            m.push((key::PROVE_TX, tx_of(eb::STEP_PROVE)));
            m.push((key::CLAIM_TX, tx_of(eb::STEP_FINALIZE)));
            m.push((key::L1_SHORT, self.l1_short.map_or(Value::Null, Value::Bool)));
        }
        obj(m)
    }
}

pub fn word(s: Stage) -> &'static str {
    match s {
        Stage::In(State::Signing) | Stage::Back(ws::State::Signing) => "signing",
        Stage::In(State::Sent) | Stage::Back(ws::State::Sent) => "sent",
        Stage::In(State::Late) => "late",
        Stage::In(State::Arriving) => "arriving",
        Stage::In(State::Unfinished) => "unfinished",
        Stage::In(State::Failed) | Stage::Back(ws::State::Failed) => "failed",
        Stage::Back(ws::State::AwaitGame) => "await-game",
        Stage::Back(ws::State::Provable) => "provable",
        Stage::Back(ws::State::Reprove) => "reprove",
        Stage::Back(ws::State::Proven) => "proven",
        Stage::Back(ws::State::ClaimSent) => "claim-sent",
        Stage::Back(ws::State::Finalizable) => "finalizable",
    }
}

pub fn follow(l: &galeed_cli::net::Landing<'_>) {
    let Some((data, account)) = galeed_cli::net::acting_now() else { return };
    let one = |tx: &str| l.hashes.iter().any(|h| h.eq_ignore_ascii_case(tx));
    let moved = |rows: &mut Vec<Flow>| {
        for f in rows.iter_mut().filter(|f| f.key.eq_ignore_ascii_case(l.sender)) {
            let first = first_step(f);
            for s in f.steps.iter_mut().filter(|s| s.chain == l.chain && one(&s.tx)) {
                s.tx = l.landed.to_ascii_lowercase();
                if let Some(rest) = l.rest.filter(|_| s.step == first) {
                    f.amount = rest.value.to_string();
                }
            }
        }
    };
    let _ = rewrite(&data, &account, moved);
}

fn first_step(f: &Flow) -> &'static str {
    if goes_back(f) { eb::STEP_INITIATE } else { eb::STEP_DEPOSIT }
}

fn unresolved(data: &Path, account: &str, f: &Flow) {
    let tx = eb::step(f, first_step(f)).map(|x| x.tx.clone()).unwrap_or_default();
    let held: Vec<(u64, String)> = galeed_cli::net::in_flight_at(data, &f.key).into_iter().filter(|(c, h)| *c == f.from && !h.eq_ignore_ascii_case(&tx)).collect();
    if tx.is_empty() || held.is_empty() {
        return;
    }
    let Some(w) = crate::endpoints::chain_line(data, account, f.from) else { return };
    let Ok((net, eps)) = crate::publish::net_of(&w) else { return };
    for (_, last) in held {
        let _ = net.check_stuck(&eps, f.from, &f.key, &last);
    }
}

struct Here<'a> {
    data: &'a Path,
    chains: &'a Wired<'a>,
    known: &'a [Flow],
}

impl ws::Unsigned for Here<'_> {
    fn signing_here(&self, id: &str) -> bool {
        signing_here(id)
    }

    fn pending(&self, chain: u64, from: &str) -> bool {
        let held: Vec<String> = galeed_cli::net::in_flight_at(self.data, from).into_iter().filter(|(c, h)| *c == chain && !self.known.iter().any(|f| f.steps.iter().any(|x| x.tx.eq_ignore_ascii_case(h)))).map(|(_, h)| h).collect();
        if held.is_empty() {
            return false;
        }
        let Ok(on) = self.chains.on(chain) else { return true };
        let nowhere = |h: &str| galeed_chain::settle::tx_seen(&on.net.wire, &on.eps, on.chain, h) == galeed_chain::settle::Seen::NotHeld;
        held.iter().any(|h| !nowhere(h) && !matches!(on.receipt(h), Ok(Some(_))))
    }
}

fn settle_unsent(data: &Path, account: &str, chains: &Wired, now: u64) {
    let Ok(known) = flows(data, account) else { return };
    for f in known.iter().filter(|f| ws::unsent(f)) {
        let from = f.steps.first().map_or(f.from, |x| if x.chain == 0 { f.from } else { x.chain });
        let head = chains.on(from).ok().and_then(|on| on.head().ok());
        let here = Here { data, chains, known: &known };
        apply_settled(data, account, &f.id, ws::settle(chains, &Dec, &here, f, &known, head, now));
    }
}

fn apply_settled(data: &Path, account: &str, id: &str, got: ws::Settled<Value>) {
    match got {
        ws::Settled::Wait => {}
        ws::Settled::Drop => {
            let _ = rewrite(data, account, |rows| rows.retain(|x| x.id != id || !ws::unsent(x) || signing_here(&x.id)));
        }
        ws::Settled::Fill(x) => {
            let _ = rewrite(data, account, |rows| {
                if let Some(y) = rows.iter_mut().find(|y| y.id == id && ws::unsent(y)) {
                    *y = x.clone();
                }
            });
        }
    }
}

pub struct Rows {
    pub rows: Vec<Row>,
    pub arrived: Vec<u64>,
}

pub fn judge_all(data: &Path, account: &str, now: u64) -> Result<Rows, Said> {
    let _acting = galeed_cli::net::acting_as(Some((data, account)));
    let (chains, book) = (Wired { data, account }, Kept { data, account, mine: None });
    for f in flows(data, account)? {
        unresolved(data, account, &f);
    }
    settle_unsent(data, account, &chains, now);
    let mut out = Rows { rows: Vec::new(), arrived: Vec::new() };
    for mut f in flows(data, account)? {
        if goes_back(&f) {
            if let Some(row) = judge_back(&chains, &book, now, f, &mut out.arrived) {
                out.rows.push(row);
            }
            continue;
        }
        match judge::judge(&chains, &book, now, &mut f) {
            Judged::NoLane => out.rows.push(Row::of(f, Stage::In(State::Sent), None)),
            Judged::Gone => {
                if eb::step(&f, eb::STEP_ARRIVE).is_some_and(|x| !x.tx.is_empty()) {
                    galeed_chain::settle::spent_on(f.to);
                    out.arrived.push(f.to);
                }
            }
            Judged::At(state, unread) => out.rows.push(Row::of(f, Stage::In(state), unread)),
        }
    }
    Ok(out)
}

pub fn goes_back(f: &Flow) -> bool {
    f.kind == eb::KIND_ETH_WITHDRAW || f.kind == eb::KIND_TOKEN_WITHDRAW
}

fn judge_back(chains: &Wired, book: &Kept, now: u64, mut f: Flow, arrived: &mut Vec<u64>) -> Option<Row> {
    let l2 = match chains.on(f.from) {
        Ok(on) => on,
        Err(why) => {
            let state = if ws::unsent(&f) { ws::State::Signing } else { ws::State::Sent };
            return Some(Row::of(f, Stage::Back(state), Some((R_UNREAD.to_string(), why))));
        }
    };
    let l1 = chains.on(f.to);
    let p = Pv { l1: l1.as_ref().map_err(String::clone), l2: &l2 };
    match ws::judge(&p, chains, book, now, &mut f) {
        ws::Judged::NoLane => Some(Row::of(f, Stage::Back(ws::State::Sent), Some((R_UNREAD.to_string(), R_NO_LANE.to_string())))),
        ws::Judged::Gone => {
            galeed_chain::settle::spent_on(f.to);
            arrived.push(f.to);
            None
        }
        ws::Judged::At(state, unread) => {
            let mut row = Row::of(f, Stage::Back(state), unread);
            if matches!(state, ws::State::Provable | ws::State::Reprove | ws::State::Finalizable) {
                row.l1_short = l1.ok().and_then(|on| l1_short(&on, &row.flow.key, state));
            }
            Some(row)
        }
    }
}

fn l1_short(on: &On, key: &str, state: ws::State) -> Option<bool> {
    let gas = if state == ws::State::Finalizable { eb::FINALIZE_GAS } else { eb::PROVE_GAS };
    let need = galeed_chain::settle::fee_reading(&on.net.wire, &on.eps, on.chain).fees.at_gas(gas);
    on.held(key).ok().map(|have| have < need)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    pub chain: u64,
    pub to: u64,
    pub from_block: u64,
    pub to_block: u64,
    pub found: usize,
    pub added: usize,
}

impl Scanned {
    pub fn face(&self) -> Value {
        obj(vec![
            (key::CHAIN, Value::Int(self.chain)),
            (key::TO, Value::Int(self.to)),
            (key::FROM_BLOCK, Value::Int(self.from_block)),
            (key::TO_BLOCK, Value::Int(self.to_block)),
            (key::FOUND, Value::Int(self.found as u64)),
            (key::ADDED, Value::Int(self.added as u64)),
        ])
    }
}

pub fn scan(data: &Path, account: &str, me: &str, now: u64) -> Result<Vec<Scanned>, Said> {
    let _acting = galeed_cli::net::acting_as(Some((data, account)));
    let home = home_of(data, account);
    let (chains, book) = (Wired { data, account }, Kept { data, account, mine: None });
    let me = me.to_ascii_lowercase();
    let mut out = Vec::new();
    for from in &home {
        if goes_back_from(*from) {
            let Ok(lane) = back_lane(&home, *from) else { continue };
            let on = chains.on(*from).map_err(|why| (R_UNREAD.to_string(), why))?;
            let head = on.head()?;
            let start = head.saturating_sub(SCAN_BLOCKS);
            let known = flows(data, account)?;
            let (found, added) = scan_back(&on, &book, &lane, &me, start, head, &known, now)?;
            out.push(Scanned { chain: *from, to: lane.to, from_block: start, to_block: head, found, added });
            continue;
        }
        let Ok(lane) = lane_of(&home, *from) else { continue };
        let on = chains.on(*from).map_err(|why| (R_UNREAD.to_string(), why))?;
        let head = on.head()?;
        let start = head.saturating_sub(SCAN_BLOCKS);
        let known = flows(data, account)?;
        let (found, added) = find::scan_lane(&on, &chains, &book, &Dec, &lane, &me, start, head, &known, now)?;
        out.push(Scanned { chain: *from, to: lane.to, from_block: start, to_block: head, found, added });
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn scan_back(on: &On, book: &Kept, lane: &WithdrawLane, me: &str, start: u64, head: u64, known: &[Flow], now: u64) -> Result<(usize, usize), Said> {
    let topic = find::key_topic(me);
    let who = vec![vec![abi::hex_of(&wd::MESSAGE_PASSED.topic0())], vec![], vec![topic.clone()], vec![topic]];
    let (mut found, mut added) = (0, 0);
    for lg in on.logs(lane.passer, who, 2, start, head)? {
        if lg.tx.is_empty() || find::known_tx(known, eb::STEP_INITIATE, &lg.tx) {
            continue;
        }
        let Some(got) = on.receipt(&lg.tx)? else { continue };
        if got.status != 1 {
            continue;
        }
        let Some(f) = ws::found::<Value>(&Dec, me, lane.from, lane.to, &lg.tx, &got, now) else { continue };
        found += 1;
        book.found(eb::STEP_INITIATE, &lg.tx, f)?;
        added += 1;
    }
    Ok((found, added))
}

pub fn find_tx(data: &Path, account: &str, me: &str, chain: u64, tx: &str, now: u64) -> Result<String, Said> {
    let _acting = galeed_cli::net::acting_as(Some((data, account)));
    let home = home_of(data, account);
    let tx = tx.trim().to_ascii_lowercase();
    let me = me.to_ascii_lowercase();
    let chains = Wired { data, account };
    let on = chains.on(chain).map_err(|why| (R_UNREAD.to_string(), why))?;
    let got = on.receipt(&tx)?.ok_or_else(|| (R_FIND_PENDING.to_string(), tx.clone()))?;
    let from = on.sender_of(&tx)?;
    if !from.eq_ignore_ascii_case(&me) {
        return Err((R_FIND_OTHER.to_string(), format!("{tx} {from}")));
    }
    let kind_no = || (R_FIND_KIND.to_string(), tx.clone());
    if got.status != 1 {
        return Err(kind_no());
    }
    let known = flows(data, account)?;
    if let Some(f) = known.iter().find(|f| f.steps.iter().any(|x| x.tx.eq_ignore_ascii_case(&tx))) {
        return Ok(f.id.clone());
    }
    for to in eb::withdraw_targets(chain) {
        if let Some(f) = ws::found::<Value>(&Dec, &me, chain, to, &tx, &got, now) {
            if !home.contains(&to) {
                return Err((R_NOT_HOME.to_string(), to.to_string()));
            }
            let id = f.id.clone();
            Kept { data, account, mine: None }.found(eb::STEP_INITIATE, &tx, f)?;
            return Ok(id);
        }
    }
    let lane = match lane_of(&home, chain) {
        Ok(l) => l,
        Err(Gate::NotHome { to }) => {
            let l = eb::lane(chain, to).ok_or_else(kind_no)?;
            let deposit: Option<Flow> = find::find_one(&on, &Dec, &l, &got, &me, &tx, now)?;
            return Err(if deposit.is_some() { (R_NOT_HOME.to_string(), to.to_string()) } else { kind_no() });
        }
        Err(_) => return Err(kind_no()),
    };
    let f: Flow = find::find_one(&on, &Dec, &lane, &got, &me, &tx, now)?.ok_or_else(kind_no)?;
    let id = f.id.clone();
    Kept { data, account, mine: None }.found(eb::STEP_DEPOSIT, &tx, f)?;
    Ok(id)
}

pub const DECIMALS: u8 = 18;

pub fn amount_asked(typed: &str, all: bool) -> Result<Option<Amount>, &'static str> {
    if all {
        return Ok(Some(Amount::All));
    }
    if typed.trim().is_empty() {
        return Ok(None);
    }
    wei_of(typed).map(|w| Some(Amount::Wei(w)))
}

pub fn wei_of(text: &str) -> Result<u128, &'static str> {
    galeed_cli::units::units_of(text, DECIMALS)?.parse().map_err(|_| galeed_cli::units::AMOUNT_TOO_LARGE)
}

pub fn eth_text(wei: u128) -> String {
    galeed_cli::units::units_text(&wei.to_string(), DECIMALS, false)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub account: String,
    pub rows: Result<Vec<Row>, String>,
    pub gates: Vec<(u64, Gate)>,
    pub at: u64,
    pub chains: Vec<u64>,
}

pub const REREAD_SECS: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reread {
    Now,
    In(u64),
    No,
}

pub fn reread(shown: Option<&Shown>, reading: bool, now: u64, chains: &[u64]) -> Reread {
    if reading {
        return Reread::No;
    }
    let Some(s) = shown else { return Reread::Now };
    if s.chains != chains {
        return Reread::Now;
    }
    if s.rows.as_ref().is_ok_and(|r| r.is_empty()) {
        return Reread::No;
    }
    match REREAD_SECS.saturating_sub(now.abs_diff(s.at)) {
        0 => Reread::Now,
        left => Reread::In(left),
    }
}

impl Shown {
    pub fn gate(&self, chain: u64) -> Option<&Gate> {
        self.gates.iter().find(|(c, _)| *c == chain).map(|(_, g)| g)
    }

    pub fn on(&self, chain: u64) -> Vec<&Row> {
        self.rows.as_ref().map(|r| r.iter().filter(|x| x.flow.from == chain || x.flow.to == chain).collect()).unwrap_or_default()
    }
}

pub fn seen(data: &Path, account: &str, now: u64) -> Shown {
    let rows = judge_all(data, account, now).map(|r| r.rows).map_err(|(n, d)| crate::lang::with_detail(&n, d));
    let home = home_of(data, account);
    let live: Vec<Flow> = rows.as_ref().map(|r| r.iter().map(|x| x.flow.clone()).collect()).unwrap_or_default();
    let _acting = galeed_cli::net::acting_as(Some((data, account)));
    let chains = Wired { data, account };
    let gates = home
        .iter()
        .map(|from| {
            if goes_back_from(*from) {
                let g = match (back_lane(&home, *from), &rows) {
                    (Err(g), _) => g,
                    (Ok(lane), Err(why)) => Gate::Unread { to: lane.to, why: why.clone() },
                    (Ok(lane), Ok(_)) => Gate::Open { to: lane.to },
                };
                return (*from, g);
            }
            let g = match (gate_here(&home, *from, &live), &rows) {
                (Err(g), _) => g,
                (Ok(lane), Err(why)) => Gate::Unread { to: lane.to, why: why.clone() },
                (Ok(lane), Ok(_)) => match chains.on(*from) {
                    Ok(on) => gate_on(&on, &lane),
                    Err(why) => Gate::Unread { to: lane.to, why },
                },
            };
            (*from, g)
        })
        .filter(|(_, g)| *g != Gate::NoLane)
        .collect();
    Shown { account: account.to_ascii_lowercase(), rows, gates, at: now, chains: home }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub from: u64,
    pub to: u64,
    pub typed: String,
    pub all: bool,
    pub trial: Option<(Amount, Result<Trial, String>)>,
    pub said: Option<String>,
}

impl Sheet {
    pub fn new(from: u64, to: u64) -> Sheet {
        Sheet { from, to, typed: String::new(), all: false, trial: None, said: None }
    }

    pub fn asked(&self) -> Result<Option<Amount>, &'static str> {
        amount_asked(&self.typed, self.all)
    }

    pub fn tried(&self) -> Option<&Result<Trial, String>> {
        let asked = self.asked().ok().flatten()?;
        self.trial.as_ref().filter(|(a, _)| *a == asked).map(|(_, t)| t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_at(rows: Result<Vec<Row>, String>, at: u64) -> Shown {
        Shown { account: "0xaa".to_string(), rows, gates: Vec::new(), at, chains: vec![1] }
    }

    fn in_flight() -> Vec<Row> {
        vec![Row::of(eb::deposit("ab12", 1, 10, "0xAA", "5", 7), Stage::In(State::Sent), None)]
    }

    #[test]
    fn an_in_flight_deposit_is_judged_again_once_the_interval_has_passed_and_not_before() {
        let s = shown_at(Ok(in_flight()), 1000);
        assert_eq!(reread(Some(&s), false, 1000 + REREAD_SECS, &[1]), Reread::Now);
        assert_eq!(reread(Some(&s), false, 1000 + REREAD_SECS + 500, &[1]), Reread::Now);
        assert_eq!(reread(Some(&s), false, 1000 + 10, &[1]), Reread::In(REREAD_SECS - 10), "victim: a user watching an arrived deposit that never leaves the list");
        assert_eq!(reread(Some(&s), false, 1000, &[1]), Reread::In(REREAD_SECS));
    }

    #[test]
    fn with_no_deposit_in_flight_nothing_is_read_on_a_timer() {
        let s = shown_at(Ok(Vec::new()), 1000);
        assert_eq!(reread(Some(&s), false, 1000 + 10 * REREAD_SECS, &[1]), Reread::No);
        assert_eq!(reread(Some(&s), false, 1001, &[1, 10]), Reread::Now, "victim: one who just added the chain and is still told it is not among theirs");
    }

    #[test]
    fn a_read_still_running_is_not_started_again() {
        let s = shown_at(Ok(in_flight()), 1000);
        assert_eq!(reread(Some(&s), true, 1000 + REREAD_SECS, &[1]), Reread::No);
        assert_eq!(reread(None, true, 1000, &[1]), Reread::No);
    }

    #[test]
    fn nothing_read_yet_reads_now_and_a_failed_read_is_tried_again_on_the_timer() {
        assert_eq!(reread(None, false, 1000, &[1]), Reread::Now);
        let s = shown_at(Err("unread".to_string()), 1000);
        assert_eq!(reread(Some(&s), false, 1000 + 5, &[1]), Reread::In(REREAD_SECS - 5));
        assert_eq!(reread(Some(&s), false, 1000 + REREAD_SECS, &[1]), Reread::Now);
    }

    #[test]
    fn a_flow_record_reads_back_as_written_and_a_row_missing_a_member_does_not_read() {
        let mut f: Flow = eb::deposit("ab12", 1, 10, "0xAA", "5", 7);
        eb::sent(&mut f, "0xBB");
        f.put("note", "x");
        assert_eq!(flow_of(&flow_face(&f)), Some(f.clone()));
        let Value::Obj(mut m) = flow_face(&f) else { panic!() };
        m.retain(|(k, _)| k != key::BEGAN);
        assert_eq!(flow_of(&Value::Obj(m)), None, "缺一员即读不成,不当成别的");
    }

    #[test]
    fn an_amount_typed_in_eth_is_exact_to_the_wei_and_anything_else_is_refused_by_name() {
        use galeed_cli::units::{AMOUNT_EMPTY, AMOUNT_FORM, AMOUNT_TOO_LARGE, AMOUNT_TOO_PRECISE};
        assert_eq!(wei_of("1"), Ok(1_000_000_000_000_000_000));
        assert_eq!(wei_of("0.000000000000000001"), Ok(1));
        assert_eq!(wei_of(".5"), Ok(500_000_000_000_000_000));
        assert_eq!(wei_of(" 2.25 "), Ok(2_250_000_000_000_000_000));
        assert_eq!(wei_of(""), Err(AMOUNT_EMPTY));
        assert_eq!(wei_of("1.0000000000000000001"), Err(AMOUNT_TOO_PRECISE));
        assert_eq!(wei_of("340282366920938463463.374607431768211455"), Ok(u128::MAX), "u128 的上界恰好收");
        assert_eq!(wei_of("340282366920938463463.374607431768211456"), Err(AMOUNT_TOO_LARGE), "上界加一即超");
        for bad in [".", "-1", "1e3", "1,5", "abc"] {
            assert_eq!(wei_of(bad), Err(AMOUNT_FORM), "{bad}");
        }
        assert_eq!(eth_text(1_500_000_000_000_000_000), "1.5");
        assert_eq!(Amount::of("all"), Ok(Amount::All));
        assert_eq!(Amount::of("1.5"), Ok(Amount::Wei(1_500_000_000_000_000_000)));
        assert_eq!(Amount::of("ALL"), Err(AMOUNT_FORM));
        let mut sh = Sheet::new(1, 10);
        assert_eq!(sh.asked(), Ok(None), "空着不试算");
        sh.typed = "0.1".into();
        assert_eq!(sh.asked(), Ok(Some(Amount::Wei(100_000_000_000_000_000))));
        sh.trial = Some((Amount::Wei(1), Err("x".into())));
        assert_eq!(sh.tried(), None, "改了金额,旧的试算不算数");
        sh.all = true;
        assert_eq!(sh.asked(), Ok(Some(Amount::All)));
    }

    #[test]
    fn the_entry_is_lit_only_down_a_lane_to_a_chain_in_the_home_with_nothing_in_flight() {
        assert_eq!(lane_of(&[10], 10), Err(Gate::NoLane), "没有从 L2 出去的通道");
        assert_eq!(lane_of(&[1], 1), Err(Gate::NotHome { to: 10 }));
        assert_eq!(lane_of(&[1, 10], 1).map(|l| l.to), Ok(10));
        assert_eq!(lane_to(&[1, 10, 42_161], 1, Some(42_161)).map(|l| l.to), Ok(42_161), "victim: one whose deposit to Arbitrum was refused because OP comes first in the table");
        assert_eq!(lane_to(&[1, 10], 1, Some(42_161)), Err(Gate::NotHome { to: 42_161 }));
        assert_eq!(lane_to(&[1, 10], 1, Some(5)), Err(Gate::NoLane));
        assert_eq!(lane_of(&[11_155_111], 11_155_111), Err(Gate::NotHome { to: 11_155_420 }));
        let mut f: Flow = eb::deposit("x", 1, 10, "0xaa", "5", 7);
        assert_eq!(gate_here(&[1, 10], 1, std::slice::from_ref(&f)).map(|l| l.to), Err(Gate::InFlight { to: 10 }), "已有在途即灰");
        f.handed = true;
        assert!(gate_here(&[1, 10], 1, &[f]).is_ok());
        assert_eq!(Gate::NoBridge { to: 10 }.refusal().as_deref(), Some(crate::lang::with_detail(R_NO_BRIDGE, 10).as_str()));
    }

    const ME: &str = "0x00000000000000000000000000000000000000aa";

    struct Floor(PathBuf);

    impl Drop for Floor {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn floor(name: &str) -> Floor {
        let d = std::env::temp_dir().join(format!("gl-bridge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Floor(d)
    }

    fn tx_of(data: &Path, id: &str) -> Option<String> {
        flows(data, ME).unwrap().into_iter().find(|f| f.id == id).map(|f| eb::step(&f, eb::STEP_DEPOSIT).map(|x| x.tx.clone()).unwrap_or_default())
    }

    #[derive(Clone, Default)]
    struct Node {
        receipts: Vec<(String, Receipt)>,
        logs: Vec<Seen>,
    }

    impl Reads for Node {
        fn receipt(&self, tx: &str) -> Result<Option<Receipt>, Said> {
            Ok(self.receipts.iter().find(|(t, _)| t == tx).map(|(_, r)| r.clone()))
        }
        fn value(&self, _tx: &str) -> Result<Option<[u8; 32]>, Said> {
            Ok(None)
        }
        fn logs(&self, _at: &str, _topics: Vec<Vec<String>>, _index: usize, _from: u64, _to: u64) -> Result<Vec<Seen>, Said> {
            Ok(self.logs.clone())
        }
    }

    struct Two(Node, Node);

    impl Chains for Two {
        type On = Node;
        fn on(&self, chain: u64) -> Result<Node, String> {
            Ok(if chain == 1 { self.0.clone() } else { self.1.clone() })
        }
    }

    struct Last;

    impl Decimal for Last {
        fn decimal(&self, word: &[u8; 32]) -> String {
            word[31].to_string()
        }
    }

    fn word(n: u64) -> [u8; 32] {
        let mut w = [0u8; 32];
        w[24..].copy_from_slice(&n.to_be_bytes());
        w
    }

    fn landed_on(lane: &EthLane, value: u64) -> Receipt {
        let me = {
            let mut w = [0u8; 32];
            w[12..].copy_from_slice(&galeed::hexform::decode(ME).unwrap());
            w
        };
        let mut opaque = Vec::new();
        opaque.extend_from_slice(&word(value));
        opaque.extend_from_slice(&word(value));
        opaque.extend_from_slice(&200_000u64.to_be_bytes());
        opaque.push(0);
        let mut data = word(32).to_vec();
        data.extend_from_slice(&word(opaque.len() as u64));
        data.extend_from_slice(&opaque);
        data.resize(data.len().div_ceil(32) * 32, 0);
        let portal = Log { address: lane.bridge.log.to_string(), topics: vec![abi::TRANSACTION_DEPOSITED.topic0(), me, me, [0u8; 32]], data, index: 3, block_hash: [7u8; 32] };
        Receipt { status: 1, block: 9, logs: vec![portal] }
    }

    #[test]
    fn a_writer_that_read_before_the_tx_was_noted_never_writes_the_tx_away() {
        let d = floor("cas");
        let book = Kept { data: &d.0, account: ME, mine: None };
        book.begin(eb::deposit("a1", 1, 10, ME, "5", 7)).unwrap();
        let mut first = true;
        rewrite(&d.0, ME, |rows| {
            if std::mem::take(&mut first) {
                book.change("a1", &mut |x| eb::sent(x, "0xbb")).unwrap();
            }
            rows.push(eb::deposit("a2", 1, 10, ME, "6", 8));
        })
        .unwrap();
        assert_eq!(tx_of(&d.0, "a1").as_deref(), Some("0xbb"), "victim: a deposit on its way whose record forgets the tx and stays signing for ever");
        assert_eq!(tx_of(&d.0, "a2").as_deref(), Some(""), "the other writer's row is kept too");
        std::thread::scope(|s| {
            for t in 0..2u64 {
                let at = &d.0;
                s.spawn(move || (0..15u64).for_each(|i| Kept { data: at, account: ME, mine: None }.begin(eb::deposit(&format!("t{t}-{i}"), 1, 10, ME, "1", i)).unwrap()));
            }
        });
        assert_eq!(flows(&d.0, ME).unwrap().len(), 32, "two writers at once lose no row");
    }

    #[test]
    fn a_raised_send_is_followed_on_whichever_step_it_was() {
        let d = floor("follow");
        let _acting = galeed_cli::net::acting_as(Some((&d.0, ME)));
        let book = Kept { data: &d.0, account: ME, mine: None };
        let mut back: Flow = eb::withdraw("w1", eb::KIND_ETH_WITHDRAW, 10, 1, ME, eb::COIN_NATIVE, "900", 7);
        eb::step_sent(&mut back, eb::STEP_INITIATE, "0xa1");
        book.begin(back).unwrap();
        let mut there: Flow = eb::deposit("d1", 1, 10, ME, "500", 7);
        eb::sent(&mut there, "0xb1");
        book.begin(there).unwrap();
        let tell = |chain: u64, was: &str, now: &str, rest: Option<u128>| follow(&galeed_cli::net::Landing { chain, sender: ME, hashes: &[was.to_string(), now.to_string()], landed: now, rest: rest.map(|value| galeed_cli::net::Rest { value, kept_back: 1 }) });
        let read = |id: &str, step: &str| {
            let f = flows(&d.0, ME).unwrap().into_iter().find(|f| f.id == id).unwrap();
            (eb::step(&f, step).map(|s| s.tx.clone()).unwrap_or_default(), f.amount.clone(), f.steps.len())
        };
        tell(10, "0xa1", "0xa2", Some(880));
        assert_eq!(read("w1", eb::STEP_INITIATE), ("0xa2".into(), "880".into(), 3), "victim: one whose withdrawal went through at a higher price and who can never prove or claim it, its record still waiting for the first");
        book.change("w1", &mut |x| eb::step_sent(x, eb::STEP_PROVE, "0xc1")).unwrap();
        tell(1, "0xc1", "0xc2", None);
        assert_eq!(read("w1", eb::STEP_PROVE), ("0xc2".into(), "880".into(), 3));
        tell(1, "0xb1", "0xb2", None);
        assert_eq!(read("d1", eb::STEP_DEPOSIT), ("0xb2".into(), "500".into(), 2));
        tell(10, "0xb2", "0xb3", None);
        assert_eq!(read("d1", eb::STEP_DEPOSIT).0, "0xb2", "another chain's is not this one");
    }

    struct Quiet(bool);

    impl ws::Unsigned for Quiet {
        fn signing_here(&self, id: &str) -> bool {
            signing_here(id)
        }
        fn pending(&self, _chain: u64, _from: &str) -> bool {
            self.0
        }
    }

    #[test]
    fn a_record_left_signing_is_numbered_from_the_chain_found_deposit_or_taken_away_and_never_while_signing() {
        let lane = eb::lane(1, 10).unwrap();
        let mut known: Flow = eb::deposit("k", 1, 10, ME, "9", 1);
        eb::sent(&mut known, "0xold");
        let orphan: Flow = eb::deposit("o", 1, 10, ME, "9", 2);
        let all = vec![known.clone(), orphan.clone()];
        let seen = |t: &str| Seen { tx: t.to_string(), data: word(9).to_vec() };
        let mut l1 = Node { logs: vec![seen("0xold"), seen("0xdone"), seen("0xnew")], ..Node::default() };
        l1.receipts = vec![("0xdone".into(), landed_on(&lane, 3)), ("0xnew".into(), landed_on(&lane, 9))];
        let done_arrive = judge::arrival_of(&l1.receipts[0].1, judge::way_of(&lane).portal, judge::way_of(&lane).kind).unwrap();
        let l2 = Node { receipts: vec![(done_arrive, Receipt { status: 1, block: 4, logs: vec![Log { address: lane.bridge.arrive.unwrap_or_default().to_string(), topics: vec![abi::finalized_topic(true)], data: Vec::new(), index: 0, block_hash: [0u8; 32] }] })], ..Node::default() };
        let chains = Two(l1.clone(), l2.clone());
        let got = ws::settle(&chains, &Last, &Quiet(false), &orphan, &all, Some(9), 3);
        let ws::Settled::Fill(g) = &got else { panic!("victim: a deposit that reached the chain shown as signing for ever: {got:?}") };
        assert_eq!((g.id.as_str(), g.amount.as_str(), g.began, eb::step(g, eb::STEP_DEPOSIT).map(|x| x.tx.clone())), ("o", "9", 2, Some("0xnew".to_string())), "the record left signing takes the deposit still on its way, not the one already home");
        let five: Flow = eb::deposit("o", 1, 10, ME, "5", 2);
        assert_eq!(ws::settle(&chains, &Last, &Quiet(false), &five, &all, Some(9), 3), ws::Settled::Drop, "the chain's deposit of 9 is not this record's 5: the record is not numbered from it");
        assert_eq!(ws::settle(&chains, &Last, &Quiet(true), &orphan, &all, Some(9), 3), ws::Settled::Wait, "a send of this key still without its receipt: wait a round");
        let old_only = Node { logs: vec![seen("0xold"), seen("0xdone")], ..l1.clone() };
        assert_eq!(ws::settle(&Two(old_only, l2), &Last, &Quiet(false), &orphan, &all, Some(9), 3), ws::Settled::Drop, "victim: a send killed before the node took it keeps the lane dark for ever");

        let d = floor("orphan");
        let book = Kept { data: &d.0, account: ME, mine: None };
        book.begin(known).unwrap();
        book.begin(orphan.clone()).unwrap();
        apply_settled(&d.0, ME, "o", got.clone());
        assert_eq!(tx_of(&d.0, "o").as_deref(), Some("0xnew"));
        apply_settled(&d.0, ME, "o", ws::Settled::Drop);
        assert_eq!(tx_of(&d.0, "o").as_deref(), Some("0xnew"), "a record that has its tx is never taken away as left signing");

        let lost: Flow = eb::deposit("l", 1, 10, ME, "5", 3);
        book.begin(lost.clone()).unwrap();
        {
            let _signing = Signing::now("l");
            assert_eq!(ws::settle(&chains, &Last, &Quiet(false), &lost, &all, Some(9), 3), ws::Settled::Wait, "being signed in this process: left alone");
            apply_settled(&d.0, ME, "l", ws::Settled::Drop);
            assert_eq!(tx_of(&d.0, "l").as_deref(), Some(""), "victim: a send being signed here loses its record and its tx");
        }
        let only_l = || flows(&d.0, ME).unwrap().into_iter().filter(|f| f.id == "l").collect::<Vec<Flow>>();
        assert_eq!(gate_here(&[1, 10], 1, &only_l()).map(|l| l.to), Err(Gate::InFlight { to: 10 }));
        apply_settled(&d.0, ME, "l", ws::Settled::Drop);
        assert_eq!(tx_of(&d.0, "l"), None);
        assert!(gate_here(&[1, 10], 1, &only_l()).is_ok(), "the lane lights again once the record left signing is gone");

        let signer = Kept { data: &d.0, account: ME, mine: Some(lost.clone()) };
        signer.begin(lost).unwrap();
        rewrite(&d.0, ME, |rows| rows.retain(|x| x.id != "l")).unwrap();
        signer.change("l", &mut |x| eb::sent(x, "0xcc")).unwrap();
        assert_eq!(tx_of(&d.0, "l").as_deref(), Some("0xcc"), "victim: another process took the record away while this one signed; the tx comes back with the record");
    }

    #[test]
    fn the_way_back_is_lit_only_from_a_chain_with_a_withdrawal_lane_to_a_chain_in_the_home() {
        assert_eq!(back_lane(&[1, 10], 10).map(|l| l.to), Ok(1));
        assert_eq!(back_lane(&[10], 10), Err(Gate::NotHome { to: 1 }), "victim: a judge offered a way back to a mainnet the home does not hold");
        assert_eq!(back_lane(&[1, 10], 1), Err(Gate::NoLane), "no way back leaves mainnet");
        assert!(goes_back_from(10) && !goes_back_from(1) && goes_back_from(8453), "victim: ETH moved to Base with no way back to mainnet");
        assert_eq!(back_lane(&[1, 8453], 8453).map(|l| l.to), Ok(1));
        assert_eq!(crate::ethbridge::targets(&[1, 10], 1), vec![10], "victim: a deposit offered to a chain in the table the home does not hold (Base, Arbitrum)");
        let w: Flow = eb::withdraw("w", eb::KIND_ETH_WITHDRAW, 10, 1, ME, eb::COIN_NATIVE, "5", 7);
        let row = Row::of(w, Stage::Back(ws::State::Provable), None);
        assert_eq!(row.face().get("state").and_then(Value::as_str), Some("provable"));
        assert_eq!(row.face().get("kind").and_then(Value::as_str), Some(eb::KIND_ETH_WITHDRAW));
        assert!(row.face().get("withdrawalHash").is_some() && row.face().get("claimAt").is_some());
    }

    fn stub_on(tag: &str, per: &[(&str, Vec<String>)]) -> (On, std::path::PathBuf) {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let dir = std::env::temp_dir().join(format!("galeed-bridge-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        let of = |node: &str| per.iter().filter(|(n, _)| *n == node).flat_map(|(_, e)| e.clone()).collect::<Vec<_>>().join(",");
        std::fs::write(&file, format!(r#"{{"rpc":{{"rpc-1":[{}],"rpc-2":[{}]}}}}"#, of("rpc-1"), of("rpc-2"))).unwrap();
        let args: Vec<std::ffi::OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(std::ffi::OsString::from).collect();
        let (net, eps) = crate::publish::net_with(&args, 10).unwrap();
        (On { net, eps, chain: 10 }, dir)
    }

    fn asked(method: &str, params: &Value, answer: &str) -> String {
        format!(r#"{{"method":"{method}","params":{},{answer}}}"#, galeed::json::canonical_text(params))
    }

    fn both_languages(said: &Said) -> (String, String) {
        let r = crate::actions::Refusal::named(crate::lang::with_detail(&said.0, &said.1));
        crate::lang::set(crate::lang::Lang::Zh);
        let zh = crate::deskcore::refusal_sentence(&r);
        crate::lang::set(crate::lang::Lang::En);
        let en = crate::deskcore::refusal_sentence(&r);
        crate::lang::set(crate::lang::Lang::Zh);
        (zh, en)
    }

    fn proof_params(n: u64, slot: &[u8; 32]) -> Value {
        Value::Arr(vec![s(eb::OP_WITHDRAW.passer), Value::Arr(vec![s(&galeed::hexform::encode(slot))]), galeed_chain::consensus::block_tag(n)])
    }

    fn sample_head(n: u64) -> String {
        let sample = galeed::json::read_open(include_bytes!("../../galeed-ethbridge/tests/samples/op-withdraw.json")).unwrap();
        let header = sample.get("headers").and_then(|h| h.get(&n.to_string())).unwrap();
        let mut block: Vec<(String, Value)> = match header.get("fields") {
            Some(Value::Obj(m)) => m.clone(),
            _ => panic!("the sample header"),
        };
        block.push(("hash".into(), header.get("hash").cloned().unwrap()));
        let block = galeed::json::canonical_text(&Value::Obj(block));
        let bp = Value::Arr(galeed_chain::chaintime::block_params(n).as_arr().cloned().unwrap_or_default());
        asked(M_BLOCK, &bp, &format!(r#""result":{block}"#))
    }

    #[test]
    fn a_proof_no_node_gives_is_refused_as_unread_with_each_nodes_own_words() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let n = 160_830_743u64;
        let p = proof_params(n, &wd::slot(&[7u8; 32]));
        let refuses = |words: &str| asked(M_PROOF, &p, &format!(r#""error":{{"code":-32000,"message":"{words}"}}"#));
        let (l2, dir) = stub_on("proof-unread", &[("rpc-1", vec![sample_head(n), refuses("missing trie node")]), ("rpc-2", vec![sample_head(n), refuses("eth_getProof is limited to a 10,000 range")])]);
        let pv = Pv { l1: Err("no mainnet".into()), l2: &l2 };
        assert!(pv.l2_proof(2, eb::OP_WITHDRAW.passer, &[7u8; 32], n).is_none(), "the host gives one node at a time and no third");
        let got = wd::proof_at(&pv, &eb::OP_WITHDRAW, n, &[7u8; 32], false).err().expect("neither node gives a proof");
        assert_eq!(got.0, wd::E_FLOW_PROOF_UNREAD);
        assert!(got.1.contains("missing trie node") && got.1.contains("10,000 range"), "each node's own words: {}", got.1);
        let (zh, en) = both_languages(&got);
        assert!(zh.contains("无法读取提取证明") && zh.contains("节点未返回证明"), "victim: a user told nothing about why the withdrawal cannot be proven: {zh}");
        assert!(en.contains("The withdrawal proof could not be read") && en.contains("no node returned it"), "{en}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_proof_one_node_gives_that_does_not_walk_to_the_blocks_state_root_is_refused_as_bad() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let n = 160_830_743u64;
        let head = sample_head(n);
        let bad = asked(M_PROOF, &proof_params(n, &wd::slot(&[7u8; 32])), r#""result":{"accountProof":["0xc0"],"storageProof":[{"proof":[]}]}"#);
        let (l2, dir) = stub_on("proof-bad", &[("rpc-1", vec![head.clone(), bad]), ("rpc-2", vec![head])]);
        let pv = Pv { l1: Err("no mainnet".into()), l2: &l2 };
        let got = wd::proof_at(&pv, &eb::OP_WITHDRAW, n, &[7u8; 32], false).err().expect("a proof that does not hash to the root");
        assert_eq!(got.0, wd::E_FLOW_PROOF_BAD, "{got:?}");
        let (zh, en) = both_languages(&got);
        assert!(zh.contains("没有一台节点给出与区块相符的证明"), "victim: a user sent to prove with a proof the portal would refuse: {zh}");
        assert!(en.contains("No node gave a proof that matches the block"), "{en}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
