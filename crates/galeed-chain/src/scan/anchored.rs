use super::*;
use crate::tx::Tx;
use galeed::audit::Verdict;
use galeed::cryptox;

pub const ANCHORED_SIGNATURE: &str = "Anchored(address,bytes32)";

pub fn topic0() -> [u8; 32] {
    cryptox::keccak256(ANCHORED_SIGNATURE.as_bytes())
}

#[derive(Clone, Debug)]
pub struct Basis {
    pub windows: Vec<Window>,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub struct AnchorRec {
    pub chain_id: u64,
    pub block_number: u64,
    pub block_timestamp: u64,
    pub tx: [u8; 32],
    pub sender: [u8; 20],
    pub hash: [u8; 32],
    pub verdict: Verdict,
}

pub struct Scanned {
    pub anchors: Vec<AnchorRec>,
    pub basis: Value,
    pub candidates: Vec<Claim>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Claim {
    pub chain_id: u64,
    pub block_number: u64,
    pub tx: [u8; 32],
    pub log_index: u64,
    pub sender: [u8; 20],
    pub hash: [u8; 32],
}

#[derive(Clone)]
pub enum Pick {
    All,
    Only(std::sync::Arc<dyn Fn(&[u8; 32]) -> bool + Send + Sync>),
}

impl Pick {
    pub fn only(choose: impl Fn(&[u8; 32]) -> bool + Send + Sync + 'static) -> Pick {
        Pick::Only(std::sync::Arc::new(choose))
    }

    fn tests(&self, chain: u64, w: &Window, log: &W, t0: &[u8; 32]) -> bool {
        match self {
            Pick::All => true,
            Pick::Only(f) => anchored_log(log, t0).is_some_and(|x| f(&x.hash) || claim_of(chain, w, log, t0).is_none()),
        }
    }
}

impl std::fmt::Debug for Pick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Pick::All => "Pick::All",
            Pick::Only(_) => "Pick::Only",
        })
    }
}

fn claim_of(chain: u64, w: &Window, log: &W, t0: &[u8; 32]) -> Option<Claim> {
    let f = anchored_log(log, t0)?;
    if f.block_number < w.from_block || f.block_number > w.to_block || !window_admits(w, &f.claimed) {
        return None;
    }
    let emitter = emitter_of(log)?;
    if !w.registries.iter().any(|r| *r == emitter) {
        return None;
    }
    let log_index = log.member("logIndex").and_then(tx::hex_qty)?;
    Some(Claim { chain_id: chain, block_number: f.block_number, tx: f.tx, log_index, sender: f.claimed, hash: f.hash })
}

pub fn candidates_in(fragment: &Value) -> Vec<Claim> {
    let Some(Value::Arr(xs)) = fragment.member("candidates") else { return Vec::new() };
    xs.iter()
        .filter_map(|c| {
            let int = |k: &str| match c.member(k) {
                Some(Value::Int(n)) => Some(*n),
                _ => None,
            };
            let h32s = |k: &str| c.member(k).and_then(Value::as_str).and_then(hexform::decode).and_then(|b| <[u8; 32]>::try_from(b).ok());
            Some(Claim {
                chain_id: int("chainId")?,
                block_number: int("blockNumber")?,
                tx: h32s("tx")?,
                log_index: int("logIndex")?,
                sender: c.member("sender").and_then(addr_of)?,
                hash: h32s("hash")?,
            })
        })
        .collect()
}

fn claim_value(c: &Claim) -> Value {
    Value::Obj(vec![
        ("blockNumber".into(), Value::Int(c.block_number)),
        ("chainId".into(), Value::Int(c.chain_id)),
        ("hash".into(), Value::Str(hexform::encode(&c.hash))),
        ("logIndex".into(), Value::Int(c.log_index)),
        ("sender".into(), Value::Str(hex20(&c.sender))),
        ("tx".into(), Value::Str(hexform::encode(&c.tx))),
    ])
}

pub fn basis_of_chains(mut chains: Vec<Value>) -> Value {
    let at = |c: &Value, k: &str| match c.member(k) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    chains.sort_by_key(|c| (at(c, "chainId"), at(c, "fromBlock")));
    Value::Obj(vec![("chains".to_string(), Value::Arr(chains))])
}

pub fn joined(parts: &[Value], basis: Value) -> Value {
    let mut anchors = Vec::new();
    let mut candidates = Vec::new();
    for p in parts {
        if let Some(Value::Arr(xs)) = p.member("anchors") {
            anchors.extend(xs.iter().cloned());
        }
        if let Some(Value::Arr(xs)) = p.member("candidates") {
            candidates.extend(xs.iter().cloned());
        }
    }
    let mut members = vec![("anchors".to_string(), Value::Arr(anchors)), ("basis".to_string(), basis)];
    if !candidates.is_empty() {
        members.push(("candidates".to_string(), Value::Arr(candidates)));
    }
    Value::Obj(members)
}

pub fn ask_core_about_basis(basis_bytes: &[u8]) -> Option<Value> {
    let mut doc = Vec::new();
    doc.extend_from_slice(b"{\"anchors\":[],\"basis\":");
    doc.extend_from_slice(basis_bytes);
    doc.extend_from_slice(b",\"pile\":[],\"root\":\"0x0000000000000000000000000000000000000000\"}");
    let v = zikaron_core::json::parse_tests_1_3(&doc).ok()?;
    zikaron_core::v2::audit::audit_full(&v)?;
    galeed::json::parse(&zikaron_core::json::canon_bytes(v.member("basis")?)).ok()
}

pub fn no_label() -> Value {
    galeed::json::parse(&zikaron_core::json::canon_bytes(&zikaron_core::v2::audit::no_label())).unwrap_or(Value::Null)
}

fn addr_of(v: &Value) -> Option<[u8; 20]> {
    let b = hexform::decode(v.as_str()?)?;
    if b.len() != 20 {
        return None;
    }
    let mut a = [0u8; 20];
    a.copy_from_slice(&b);
    Some(a)
}

pub(super) fn h32(v: &W) -> Option<[u8; 32]> {
    let b = hexform::decode(v.as_str()?)?;
    if b.len() != 32 {
        return None;
    }
    let mut a = [0u8; 32];
    a.copy_from_slice(&b);
    Some(a)
}

pub fn read_basis(basis: &Value) -> Option<Basis> {
    let mut windows = Vec::new();
    for c in basis.member("chains")?.as_arr()? {
        windows.push(Window {
            chain_id: c.member("chainId")?.as_int()?,
            from_block: c.member("fromBlock")?.as_int()?,
            to_block: c.member("toBlock")?.as_int()?,
            registries: c.member("registries")?.as_arr()?.iter().map(addr_of).collect::<Option<_>>()?,
            senders: c.member("senders")?.as_arr()?.iter().map(addr_of).collect::<Option<_>>()?,
        });
    }
    Some(Basis { windows, value: basis.clone() })
}

impl Chain<'_> {
    fn tx_by_hash(&mut self, h: &[u8; 32]) -> Result<Option<Tx>, Refusal> {
        let v = self.ask("eth_getTransactionByHash", vec![Value::Str(hexform::encode(h))])?;
        if v.is_null() {
            return Ok(None);
        }
        match tx::read(&v) {
            Ok(t) if t.hash != *h => Err(Refusal::TxNotItself(hexform::encode(h))),
            Ok(t) => Ok(Some(t)),
            Err(tx::Bad::HashMismatch) => Err(Refusal::TxNotItself(hexform::encode(h))),
            Err(tx::Bad::Shape(w)) => Err(Refusal::Malformed(Shape::TxLacks { part: w.to_string(), tx: hexform::encode(h) })),
        }
    }

    fn status_one(&mut self, h: &[u8; 32]) -> Result<bool, Refusal> {
        if let Some(one) = crate::ahead::status_at(self.id, h) {
            return Ok(one);
        }
        let v = self.ask("eth_getTransactionReceipt", vec![Value::Str(hexform::encode(h))])?;
        if v.is_null() {
            return Err(Refusal::Unanswered { chain: self.id, asked: Asked::NoReceipt(hexform::encode(h)) });
        }
        Ok(tx::qty_u64(&v, "status") == Some(1))
    }

    fn block_timestamp(&mut self, n: u64) -> Result<u64, Refusal> {
        if let Some(t) = crate::ahead::time_at(self.id, n) {
            return Ok(t);
        }
        let v = self.ask("eth_getBlockByNumber", block_params(n))?;
        tx::qty_u64(&v, "timestamp").ok_or(Refusal::Malformed(Shape::NoTimestamp(n)))
    }

    fn verdict_at(&mut self, who: &[u8; 20], block: u64) -> Result<Verdict, Refusal> {
        let mut coded = false;
        if block > 0 {
            match self.code_at(who, block - 1)? {
                None => return Ok(Verdict::Unproven),
                Some(c) => coded |= c,
            }
        }
        match self.code_at(who, block)? {
            None => return Ok(Verdict::Unproven),
            Some(c) => coded |= c,
        }
        Ok(if coded { Verdict::Void } else { Verdict::Counted })
    }

    fn code_at(&mut self, who: &[u8; 20], block: u64) -> Result<Option<bool>, Refusal> {
        if let Some(coded) = crate::ahead::code_at(self.id, who, block) {
            return Ok(Some(coded));
        }
        code_at(self.ep, self.id, who, block)
    }
}

pub fn code_at(ep: &mut dyn Endpoint, chain: u64, who: &[u8; 20], block: u64) -> Result<Option<bool>, Refusal> {
    let params = vec![Value::Str(hex20(who)), Value::Str(hex_quantity(block))];
    match crate::patience::ask(ep, "eth_getCode", &Value::Arr(params)) {
        Ok(v) => {
            let b = v.as_str().and_then(hexform::decode).ok_or(Refusal::Malformed(Shape::CodeNotBytes))?;
            Ok(Some(!b.is_empty()))
        }
        Err(Trouble::Node(_)) => Ok(None),
        Err(Trouble::NotServed(k)) => Err(Refusal::Unanswered { chain, asked: Asked::NotServed(k) }),
        Err(Trouble::Transport(b)) => Err(Refusal::Unanswered { chain, asked: Asked::Broke { method: "eth_getCode".into(), broke: b } }),
        Err(Trouble::Contradiction(k)) => Err(Refusal::Malformed(Shape::Contradiction(k))),
    }
}

pub type RecordKey = (u64, u64, [u8; 32], [u8; 32]);

pub type FactKey = (u64, [u8; 32], [u8; 32], u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fact {
    pub block_number: u64,
    pub sender: [u8; 20],
    pub hash: [u8; 32],
    pub emitter: [u8; 20],
    pub block_timestamp: u64,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known(pub std::collections::BTreeMap<FactKey, Fact>, pub std::collections::BTreeMap<FactKey, Fact>);

pub type Sightings = Vec<(FactKey, Fact)>;

fn fact_key(chain: u64, log: &W, tx: &[u8; 32]) -> Option<FactKey> {
    let block = log.member("blockHash").and_then(h32)?;
    let index = log.member("logIndex").and_then(tx::hex_qty)?;
    Some((chain, block, *tx, index))
}

pub type Emitters = std::collections::BTreeMap<RecordKey, std::collections::BTreeSet<[u8; 20]>>;

pub fn record_key(a: &AnchorRec) -> RecordKey {
    (a.chain_id, a.block_number, a.tx, a.hash)
}

pub fn run_picked(
    basis_bytes: &[u8],
    endpoints: &mut Vec<(u64, &mut (dyn Endpoint + Send))>,
    known: &Known,
    nodes: &[(u64, String)],
    pick: &Pick,
) -> Result<Result<(Scanned, Emitters, Sightings, Vec<crate::settled::Settling>), Value>, Refusal> {
    crate::seam();
    let mut out = Vec::new();
    noting(basis_bytes, endpoints, known, nodes, &mut out, pick).map(|r| r.map(|(s, e, k)| (s, e, k, out)))
}

fn noting(
    basis_bytes: &[u8],
    endpoints: &mut Vec<(u64, &mut (dyn Endpoint + Send))>,
    known: &Known,
    nodes: &[(u64, String)],
    settling: &mut Vec<crate::settled::Settling>,
    pick: &Pick,
) -> Result<Result<(Scanned, Emitters, Sightings), Value>, Refusal> {
    let Some(basis_value) = ask_core_about_basis(basis_bytes) else {
        return Ok(Err(no_label()));
    };
    let basis = read_basis(&basis_value).ok_or(Refusal::Malformed(Shape::Basis))?;

    let mut chains: Vec<u64> = basis.windows.iter().map(|w| w.chain_id).collect();
    chains.sort_unstable();
    chains.dedup();

    let t0 = topic0();
    let mut handed: Vec<(u64, &mut (dyn Endpoint + Send))> = Vec::new();
    for (c, ep) in endpoints.iter_mut() {
        if chains.contains(c) && !handed.iter().any(|(x, _)| x == c) {
            handed.push((*c, &mut **ep));
        }
    }
    if let Some(id) = chains.iter().find(|c| !handed.iter().any(|(x, _)| x == *c)) {
        return Err(Refusal::NoEndpoint(*id));
    }
    handed.sort_by_key(|(c, _)| *c);
    let read = crate::endpoints::each_chain_here(handed, |id, ep| chain_part(&basis, id, ep, known, nodes, pick, &t0), |_, _| {});
    let mut anchors: Vec<AnchorRec> = Vec::new();
    let mut candidates: Vec<Claim> = Vec::new();
    let mut emitters = Emitters::new();
    let mut seen = Sightings::new();
    for (id, got) in read {
        let part = match got {
            crate::endpoints::Got::Read(p) => p,
            crate::endpoints::Got::Failed(r) => return Err(r),
            crate::endpoints::Got::Late | crate::endpoints::Got::Lost => return Err(Refusal::Unanswered { chain: id, asked: Asked::Short }),
        };
        anchors.extend(part.anchors);
        candidates.extend(part.candidates);
        for (k, v) in part.emitters {
            emitters.entry(k).or_default().extend(v);
        }
        seen.extend(part.seen);
        settling.extend(part.settling);
    }

    let anchors = galeed::audit::ordered(anchors, |a, b| {
        (a.chain_id, a.block_number, a.tx, a.hash).cmp(&(b.chain_id, b.block_number, b.tx, b.hash))
    });
    let deduped = dedupe(anchors);
    candidates.sort();
    candidates.dedup();

    Ok(Ok((Scanned { anchors: deduped, basis: basis_value, candidates }, emitters, seen)))
}

struct ChainPart {
    anchors: Vec<AnchorRec>,
    candidates: Vec<Claim>,
    emitters: Emitters,
    seen: Sightings,
    settling: Vec<crate::settled::Settling>,
}

fn chain_part(basis: &Basis, id: u64, ep: &mut (dyn Endpoint + Send), known: &Known, nodes: &[(u64, String)], pick: &Pick, t0: &[u8; 32]) -> Result<ChainPart, Refusal> {
    let mut anchors: Vec<AnchorRec> = Vec::new();
    let mut candidates: Vec<Claim> = Vec::new();
    let mut emitters = Emitters::new();
    let mut seen = Sightings::new();
    let mut settled: Vec<crate::settled::Settling> = Vec::new();
    let settling = &mut settled;
    let t0 = *t0;
    let mut chain = Chain { id, ep };
    let served = chain.ask("eth_chainId", vec![])?;
    if !endpoint_serves(&served, id) {
        return Err(Refusal::ChainIdMismatch { declared: id, served: crate::wire::write(&served) });
    }

    let list = nodes.iter().find(|(c, _)| *c == id).map(|(_, l)| l.as_str());
    let filters: Vec<(LogFilter, u64, u64)> =
        basis.windows.iter().filter(|w| w.chain_id == id && !w.registries.is_empty() && !w.senders.is_empty()).map(|w| (anchor_filter(w, &t0), w.from_block, w.to_block)).collect();
    let reads: Vec<(&LogFilter, u64, u64)> = filters.iter().map(|(f, a, b)| (f, *a, *b)).collect();
    if reads.len() >= 2 {
        let asks = logs_ahead_asks(&*chain.ep, id, &reads, list);
        crate::ahead::ask_ahead(&mut *chain.ep, &asks);
    }

    for w in basis.windows.iter().filter(|w| w.chain_id == id) {
        if w.registries.is_empty() || w.senders.is_empty() {
            continue;
        }
        let over = match nodes.iter().find(|(c, _)| *c == id) {
            Some((_, list)) => Over::Agreed { nodes: list, out: &mut *settling },
            None => Over::Alone,
        };
        let logs = paged(&mut chain, &anchor_filter(w, &t0), w.from_block, w.to_block, over)?;
        let (logs, untested): (Vec<W>, Vec<W>) = logs.into_iter().partition(|l| pick.tests(id, w, l, &t0));
        candidates.extend(untested.iter().filter_map(|l| claim_of(id, w, l, &t0)));
        let (mut wants, mut receipts): (Vec<crate::ahead::Want>, Vec<[u8; 32]>) = (Vec::new(), Vec::new());
        for l in &logs {
            match wanted(chain.id, w, l, &t0, known) {
                Some(Wanted::All(x)) => wants.push(x),
                Some(Wanted::Receipt(tx)) if !receipts.contains(&tx) => receipts.push(tx),
                _ => {}
            }
        }
        let share = crate::ahead::Share::of(&chain.ep.place(), list);
        crate::ahead::read_ahead_receipts(&mut *chain.ep, chain.id, &wants, &receipts, share);
        for log in &logs {
            let Some(rec) = registry_record(&mut chain, w, log, &t0, known, &mut seen)? else { continue };
            if let Some(at) = emitter_of(log) {
                emitters.entry(record_key(&rec)).or_default().insert(at);
            }
            anchors.push(rec);
        }
    }
    Ok(ChainPart { anchors, candidates, emitters, seen, settling: settled })
}

pub fn served_single_chains(basis_bytes: &[u8], nodes: &[(u64, String)]) -> Vec<u64> {
    if !crate::settled::keeps() {
        return Vec::new();
    }
    let Some(basis) = galeed::json::parse(basis_bytes).ok().as_ref().and_then(read_basis) else { return Vec::new() };
    let t0 = topic0();
    let mut out: Vec<u64> = basis
        .windows
        .iter()
        .filter(|w| !w.registries.is_empty() && !w.senders.is_empty())
        .filter_map(|w| {
            let (_, list) = nodes.iter().find(|(c, _)| *c == w.chain_id)?;
            subject_groups(&anchor_filter(w, &t0))
                .iter()
                .any(|g| {
                    let key = crate::settled::Key { chain: w.chain_id, nodes: crate::settled::spell_nodes(list), filter: filter_key(g) };
                    crate::settled::entry(&key).is_some_and(|e| e.single_source && e.from <= w.from_block)
                })
                .then_some(w.chain_id)
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn emitter_of(log: &W) -> Option<[u8; 20]> {
    let b = log.member("address").and_then(|a| a.as_str()).and_then(hexform::decode)?;
    b.try_into().ok()
}

fn anchor_filter(w: &Window, t0: &[u8; 32]) -> LogFilter {
    LogFilter { addresses: w.registries.clone(), topics: vec![Topic::One(*t0), Topic::AnyOf(w.senders.iter().map(padded).collect())] }
}

#[derive(Clone, Debug)]
pub struct LogFacts {
    pub claimed: [u8; 20],
    pub hash: [u8; 32],
    pub tx: [u8; 32],
    pub block_number: u64,
}

pub fn anchored_log(log: &W, t0: &[u8; 32]) -> Option<LogFacts> {
    let topics = log.member("topics")?.as_arr()?;
    if topics.len() != 3 {
        return None;
    }
    if log.member("data")?.as_str()? != "0x" {
        return None;
    }
    let (a, b, c) = (h32(&topics[0])?, h32(&topics[1])?, h32(&topics[2])?);
    if &a != t0 || b[..12].iter().any(|x| *x != 0) {
        return None;
    }
    let mut claimed = [0u8; 20];
    claimed.copy_from_slice(&b[12..]);
    Some(LogFacts {
        claimed,
        hash: c,
        tx: log.member("transactionHash").and_then(h32)?,
        block_number: log.member("blockNumber").and_then(tx::hex_qty)?,
    })
}

pub fn window_admits(w: &Window, claimed: &[u8; 20]) -> bool {
    w.senders.contains(claimed)
}

enum Wanted {
    All(crate::ahead::Want),
    Receipt([u8; 32]),
}

fn wanted(chain: u64, w: &Window, log: &W, t0: &[u8; 32], known: &Known) -> Option<Wanted> {
    let f = anchored_log(log, t0)?;
    if f.block_number < w.from_block || f.block_number > w.to_block || !window_admits(w, &f.claimed) {
        return None;
    }
    let emitter: [u8; 20] = emitter_of(log)?;
    if !w.registries.iter().any(|r| *r == emitter) {
        return None;
    }
    let key = fact_key(chain, log, &f.tx);
    let said_then = |k: &Fact| k.block_number == f.block_number && k.sender == f.claimed && k.hash == f.hash && k.emitter == emitter;
    if key.and_then(|k| known.0.get(&k)).is_some_and(said_then) {
        return None;
    }
    if key.and_then(|k| known.1.get(&k)).is_some_and(said_then) {
        return Some(Wanted::Receipt(f.tx));
    }
    let block = log.member("blockHash").and_then(h32)?;
    Some(Wanted::All(crate::ahead::Want { tx: f.tx, block, number: f.block_number, who: f.claimed, hash: f.hash }))
}

fn registry_record(
    chain: &mut Chain,
    w: &Window,
    log: &W,
    t0: &[u8; 32],
    known: &Known,
    seen: &mut Sightings,
) -> Result<Option<AnchorRec>, Refusal> {
    let Some(f) = anchored_log(log, t0) else { return Ok(None) };
    let (claimed, hash, txh, bn) = (f.claimed, f.hash, f.tx, f.block_number);
    if bn < w.from_block || bn > w.to_block {
        return Ok(None);
    }
    let Some(addr) = log.member("address").and_then(|a| a.as_str()).and_then(hexform::decode) else {
        return Ok(None);
    };
    if addr.len() != 20 || !w.registries.iter().any(|r| r[..] == addr[..]) {
        return Ok(None);
    }
    let mut emitter = [0u8; 20];
    emitter.copy_from_slice(&addr);
    let key = fact_key(chain.id, log, &txh);
    let said_then = |f: &&Fact| f.block_number == bn && f.sender == claimed && f.hash == hash && f.emitter == emitter;
    if let Some(f) = key.and_then(|k| known.0.get(&k)).filter(said_then) {
        if !window_admits(w, &claimed) {
            return Ok(None);
        }
        return Ok(Some(AnchorRec { chain_id: chain.id, block_number: bn, block_timestamp: f.block_timestamp, tx: txh, sender: claimed, hash, verdict: f.verdict }));
    }
    if let Some((k, f)) = key.and_then(|k| known.1.get(&k).filter(said_then).map(|f| (k, *f))) {
        if !window_admits(w, &claimed) || !chain.status_one(&txh)? {
            return Ok(None);
        }
        crate::ahead::note_proved(k);
        seen.push((k, f));
        return Ok(Some(AnchorRec { chain_id: chain.id, block_number: bn, block_timestamp: f.block_timestamp, tx: txh, sender: claimed, hash, verdict: f.verdict }));
    }

    let _at = crate::ahead::reading_at(log.member("blockHash").and_then(h32));
    let id = chain.id;
    let Some(t) = crate::action::proven(id, &txh, || chain.tx_by_hash(&txh))? else { return Ok(None) };
    if !chain.status_one(&txh)? {
        return Ok(None);
    }
    if !window_admits(w, &claimed) {
        return Ok(None);
    }
    if !calldata_carries(&t.input, &hash) {
        return Ok(None);
    }
    if t.sender != Some(claimed) || t.chain_id != Some(chain.id) || t.to.is_none() {
        return Ok(None);
    }
    let block_timestamp = chain.block_timestamp(bn)?;
    let verdict = chain.verdict_at(&claimed, bn)?;
    if let (Some(k), false) = (key, verdict == Verdict::Unproven) {
        if crate::ahead::proved_here(chain.id, &claimed, bn) {
            crate::ahead::note_proved(k);
        }
        seen.push((k, Fact { block_number: bn, sender: claimed, hash, emitter, block_timestamp, verdict }));
    }
    Ok(Some(AnchorRec {
        chain_id: chain.id,
        block_number: bn,
        block_timestamp,
        tx: txh,
        sender: claimed,
        hash,
        verdict,
    }))
}

pub(super) fn by_hash(h: &[u8; 32]) -> Value {
    Value::Arr(vec![Value::Str(hexform::encode(h))])
}

pub fn dedupe(anchors: Vec<AnchorRec>) -> Vec<AnchorRec> {
    let mut out: Vec<AnchorRec> = Vec::new();
    for a in anchors {
        let key = (a.chain_id, a.block_number, a.tx, a.hash);
        if out.last().map(|p| (p.chain_id, p.block_number, p.tx, p.hash)) == Some(key) {
            continue;
        }
        out.push(a);
    }
    out
}

pub fn fragment(s: &Scanned) -> Value {
    crate::seam();
    let anchors = s
        .anchors
        .iter()
        .map(|a| {
            Value::Obj(vec![
                ("blockNumber".into(), Value::Int(a.block_number)),
                ("blockTimestamp".into(), Value::Int(a.block_timestamp)),
                ("chainId".into(), Value::Int(a.chain_id)),
                ("hash".into(), Value::Str(hexform::encode(&a.hash))),
                ("sender".into(), Value::Str(hex20(&a.sender))),
                ("tx".into(), Value::Str(hexform::encode(&a.tx))),
                ("verdict".into(), Value::Str(a.verdict.as_str().into())),
            ])
        })
        .collect();
    let mut members = vec![("anchors".into(), Value::Arr(anchors)), ("basis".into(), s.basis.clone())];
    if !s.candidates.is_empty() {
        members.push(("candidates".into(), Value::Arr(s.candidates.iter().map(claim_value).collect())));
    }
    Value::Obj(members)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Node<F: FnMut(&str) -> Result<W, Trouble>> {
        rule: F,
        methods: Vec<String>,
    }

    impl<F: FnMut(&str) -> Result<W, Trouble>> Endpoint for Node<F> {
        fn call(&mut self, method: &str, _params: &Value) -> Result<W, Trouble> {
            self.methods.push(method.to_string());
            (self.rule)(method)
        }
        fn name(&self) -> String {
            "anchored".into()
        }
        fn place(&self) -> String {
            "anchored".into()
        }
    }

    fn node<F: FnMut(&str) -> Result<W, Trouble>>(rule: F) -> Node<F> {
        Node { rule, methods: Vec::new() }
    }

    fn wire(text: &str) -> W {
        crate::wire::parse(text.as_bytes()).expect("json")
    }

    fn window(from: u64, to: u64) -> Window {
        Window { chain_id: 1, from_block: from, to_block: to, registries: vec![[0x11; 20]], senders: vec![[0x22; 20]] }
    }

    fn chain_window(chain: u64) -> Value {
        Value::Obj(vec![
            ("chainId".to_string(), Value::Int(chain)),
            ("fromBlock".to_string(), Value::Int(1)),
            ("registries".to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "11".repeat(20)))])),
            ("senders".to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "22".repeat(20)))])),
            ("toBlock".to_string(), Value::Int(100)),
        ])
    }

    #[test]
    fn a_transaction_that_is_not_the_one_asked_is_refused_as_not_itself() {
        let asked = [0x01u8; 32];
        let unsigned = |hash: String| move |_: &str| -> Result<W, Trouble> { Ok(wire(&format!(r#"{{"hash":"{hash}","input":"0x","r":"0x0","s":"0x0","type":"0x0"}}"#))) };
        let mut n = node(unsigned(format!("0x{}", "02".repeat(32))));
        let got = Chain { id: 1, ep: &mut n }.tx_by_hash(&asked);
        assert!(matches!(got, Err(Refusal::TxNotItself(_))), "another transaction: {got:?}");
        let mut n = node(unsigned(hexform::encode(&asked)));
        let got = Chain { id: 1, ep: &mut n }.tx_by_hash(&asked);
        assert!(matches!(got, Ok(Some(_))), "its own: {got:?}");
    }

    #[test]
    fn a_receipt_is_each_nodes_own_word() {
        let h = [0x03u8; 32];
        let mut n = node(|_| Ok(wire(r#"{"blockNumber":"0x5","status":"0x0"}"#)));
        assert_eq!(Chain { id: 1, ep: &mut n }.status_one(&h).ok(), Some(false), "status 0: did not succeed, its own word");
        let mut n = node(|_| Ok(wire("null")));
        let got = Chain { id: 1, ep: &mut n }.status_one(&h);
        assert!(matches!(got, Err(Refusal::Unanswered { asked: Asked::NoReceipt(_), .. })), "no receipt: {got:?}");
    }

    #[test]
    fn the_scans_other_questions_are_asked_once_when_refused() {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let busy = |_: &str| Err(Trouble::Node("{\"code\":-32603,\"message\":\"service temporarily unavailable\"}".to_string()));
        let mut n = node(busy);
        assert_eq!(code_at(&mut n, 1, &[0x22; 20], 5), Ok(None));
        assert_eq!(n.methods, vec!["eth_getCode".to_string()]);
        let mut n = node(busy);
        assert!(Chain { id: 1, ep: &mut n }.tx_by_hash(&[0x44; 32]).is_err());
        assert_eq!(n.methods, vec!["eth_getTransactionByHash".to_string()]);
    }

    #[test]
    fn a_transaction_the_node_does_not_have_is_no_anchor() {
        let t0 = topic0();
        let mut padded = [0u8; 32];
        padded[12..].copy_from_slice(&[0x22; 20]);
        let log = wire(&format!(
            "{{\"address\":\"{}\",\"blockNumber\":\"0x5\",\"data\":\"0x\",\"logIndex\":\"0x0\",\"topics\":[\"{}\",\"{}\",\"0x{}\"],\"transactionHash\":\"0x{}\"}}",
            hexform::encode(&[0x11; 20]),
            hexform::encode(&t0),
            hexform::encode(&padded),
            "33".repeat(32),
            "44".repeat(32)
        ));
        let mut n = node(|_| Ok(W::of(crate::wire::Body::Null)));
        let mut chain = Chain { id: 1, ep: &mut n };
        let got = registry_record(&mut chain, &window(1, 10), &log, &t0, &Known::default(), &mut Vec::new());
        assert!(matches!(got, Ok(None)));
        assert_eq!(n.methods, vec!["eth_getTransactionByHash".to_string()]);
    }

    #[test]
    fn a_basis_whose_writing_chain_has_the_larger_id_reaches_the_core_in_its_order() {
        let written_first = Value::Obj(vec![("chains".to_string(), Value::Arr(vec![chain_window(11_155_111), chain_window(560_048)]))]);
        assert!(ask_core_about_basis(&galeed::json::canon_bytes(&written_first)).is_none(), "the core takes chains in order only");
        let joined = basis_of_chains(vec![chain_window(11_155_111), chain_window(560_048)]);
        assert!(ask_core_about_basis(&galeed::json::canon_bytes(&joined)).is_some(), "the writing chain first, an earlier chain of a smaller id after: read");
    }
}
