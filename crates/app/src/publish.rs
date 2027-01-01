use crate::actions::Refusal;
use crate::amanah;
use galeed::cryptox::Privkey;
use galeed::json::{self, Value};
use galeed_cli::cmd::{Opts, Spec};
use galeed_cli::names as n;
use galeed_cli::net::Net;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub mod covered;
pub mod payout;
pub mod referral;
pub mod settling;

pub fn key_gate(who: &crate::account::Signer) -> Result<(), Refusal> {
    if who.handed().is_some() {
        return Ok(());
    }
    let port = galeed_cli::vault_own::port();
    if port.is_open() && port.identities().map_err(refusal_of)?.iter().any(|i| i.retired_of(who.key())) {
        return Err(retired(who.key()));
    }
    Ok(())
}

fn retired(key: &str) -> Refusal {
    Refusal::named(crate::lang::with_detail(n::R_KEY_RETIRED, key.to_ascii_lowercase()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Write,
    HandOff,
    KeyOwn,
}

impl Effect {
    pub fn writes(self) -> bool {
        self != Effect::KeyOwn
    }
}

pub fn key_for(data: &Path, who: &crate::account::Signer, effect: Effect) -> Result<Privkey, Refusal> {
    match effect {
        Effect::Write => return signing_key(data, who),
        Effect::HandOff => return handing_key(data, who),
        Effect::KeyOwn => {}
    }
    if let Some(h) = who.handed() {
        return h.key().ok_or_else(|| Refusal::named(R_DERIVE.into()));
    }
    let port = galeed_cli::vault_own::port();
    if !port.is_open() {
        return Err(Refusal::ScreenLocked);
    }
    let k = port.own_key(who.key()).map_err(refusal_of)?;
    galeed::cryptox::Privkey::from_bytes(&k.0).ok_or_else(|| Refusal::named(R_DERIVE.into()))
}

pub fn signing_key(data: &Path, who: &crate::account::Signer) -> Result<Privkey, Refusal> {
    signing_key_of(data, who, false)
}

pub fn handing_key(data: &Path, who: &crate::account::Signer) -> Result<Privkey, Refusal> {
    signing_key_of(data, who, true)
}

fn signing_key_of(data: &Path, who: &crate::account::Signer, hand_off: bool) -> Result<Privkey, Refusal> {
    let address = who.account();
    if let Some(r) = crate::audit::write_blocked(crate::audit::last(data, address).as_ref()) {
        return Err(r);
    }
    if crate::exit::behind(data, address) {
        return Err(Refusal::named(crate::exit::R_BEHIND.into()));
    }
    if let Some(h) = who.handed() {
        let key = h.key().ok_or_else(|| Refusal::named(R_DERIVE.into()))?;
        let signer = galeed::hexform::encode(&key.address());
        if !hand_off && ledger_at(data, address).is_some_and(|(_, dir)| galeed_cli::ledger::retired_here(&dir, &signer)) {
            return Err(retired(&signer));
        }
        return Ok(key);
    }
    let port = galeed_cli::vault_own::port();
    if !port.is_open() {
        return Err(Refusal::ScreenLocked);
    }
    key_gate(who)?;
    let k = port.key(who.key()).map_err(refusal_of)?;
    galeed::cryptox::Privkey::from_bytes(&k.0).ok_or_else(|| Refusal::named(R_DERIVE.into()))
}

pub fn sending_key(data: &Path, who: &crate::account::Signer) -> Result<Privkey, Refusal> {
    if let Some(r) = crate::audit::write_blocked(crate::audit::last(data, who.account()).as_ref()) {
        return Err(r);
    }
    if let Some(h) = who.handed() {
        return h.key().ok_or_else(|| Refusal::named(R_DERIVE.into()));
    }
    let port = galeed_cli::vault_own::port();
    if !port.is_open() {
        return Err(Refusal::ScreenLocked);
    }
    let k = port.key(who.key()).map_err(refusal_of)?;
    galeed::cryptox::Privkey::from_bytes(&k.0).ok_or_else(|| Refusal::named(R_DERIVE.into()))
}

fn refusal_of(face: Value) -> Refusal {
    Refusal::named(galeed_cli::codes::said_by(&face).unwrap_or_else(|| "other".to_string()))
}

pub fn ledger_at(data: &Path, address: &str) -> Option<(String, PathBuf)> {
    let dir = galeed_store::places::ledger_dir(data, address)?;
    Some((galeed_cli::ledger::account_root(data, address), dir))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub ok: bool,
    pub says: String,
    pub entry_id: String,
}

pub(crate) fn step_of(face: &Value) -> Step {
    let ok = face.get(n::K_OK) == Some(&Value::Bool(true));
    Step { ok, says: if ok { String::new() } else { says_of(face) }, entry_id: face.get(n::K_ENTRY_ID).and_then(Value::as_str).unwrap_or_default().to_string() }
}

pub fn says_of(face: &Value) -> String {
    let head = why_of(face);
    match detail_of(face) {
        Some(d) => crate::lang::with_detail(&head, d),
        None => head,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedAsk {
    pub contract: String,
    pub case_id: String,
    pub from_block: u64,
    pub page_blocks: Option<u64>,
}

impl CommittedAsk {
    pub fn of(seat: &crate::watch::Seat, item: &crate::watch::Item) -> CommittedAsk {
        CommittedAsk { contract: seat.venue_at(item).to_string(), case_id: seat.case_id.clone(), from_block: committed_from(item), page_blocks: None }
    }
}

pub fn committed_from(item: &crate::watch::Item) -> u64 {
    if item.standard { item.from_block } else { 0 }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub address: String,
    pub topic0: String,
    pub topic1: String,
    pub by: Vec<String>,
    pub from_block: u64,
    pub to_block: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommittedRead {
    pub rows: Vec<crate::verdict::Committed>,
    pub every: Vec<crate::verdict::Committed>,
    pub sourcing: &'static str,
    pub asked: Vec<Asked>,
    pub strays: usize,
}

impl CommittedRead {
    pub fn green(&self) -> bool {
        self.sourcing == galeed_chain::consensus::SOURCING_AGREED
    }
}

pub const SOURCING_EMPTY_SET: &str = "empty-set";

pub const COMMITTED_DISAGREED: &str = "verdict.committed.disagreed";
pub const COMMITTED_UNAVAILABLE: &str = "verdict.committed.unavailable";
pub const COMMITTED_SHAPE: &str = "verdict.committed.shape";
pub const COMMITTED_HEAD: &str = "verdict.committed.head";
pub const COMMITTED_FROM_PAST_HEAD: &str = "verdict.committed.from-past-head";
pub const COMMITTED_NO_SEAT: &str = "verdict.committed.no-seat";
pub const COMMITTED_NOT_OURS: &str = "verdict.committed.not-ours";
pub const NOT_OURS_ROW: &str = "cases.not-ours";
pub const COMMITTED_REFUSALS: [&str; 7] = [COMMITTED_DISAGREED, COMMITTED_UNAVAILABLE, COMMITTED_SHAPE, COMMITTED_HEAD, COMMITTED_FROM_PAST_HEAD, COMMITTED_NO_SEAT, COMMITTED_NOT_OURS];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedRefused {
    pub name: &'static str,
    pub who: Vec<(String, String)>,
    pub said: Option<String>,
}

impl CommittedRefused {
    pub fn says(&self) -> String {
        if let Some(said) = &self.said {
            return said.clone();
        }
        if self.who.is_empty() { self.name.to_string() } else { crate::lang::with_detail(self.name, crate::lang::who_detail(&self.who)) }
    }
}

impl From<&'static str> for CommittedRefused {
    fn from(name: &'static str) -> CommittedRefused {
        CommittedRefused { name, who: Vec::new(), said: None }
    }
}

fn committed_why(e: &galeed_venue::read::ReadError) -> CommittedRefused {
    let who = match e {
        galeed_venue::read::ReadError::Unread { who, .. } => who.clone(),
        _ => Vec::new(),
    };
    let name = match e {
        galeed_venue::read::ReadError::Shape { .. } => COMMITTED_SHAPE,
        galeed_venue::read::ReadError::Refused { said, .. } => *said,
        galeed_venue::read::ReadError::Unread { what: galeed_venue::read::HEAD, .. } => COMMITTED_HEAD,
        galeed_venue::read::ReadError::Unread { reading, .. } if reading == galeed_chain::consensus::SOURCING_DISAGREED => COMMITTED_DISAGREED,
        galeed_venue::read::ReadError::Unread { .. } => COMMITTED_UNAVAILABLE,
        galeed_venue::read::ReadError::Undeployed { .. } => galeed_chain::logs::UNDEPLOYED,
    };
    CommittedRefused { name, who, said: None }
}

fn committed_query<'a>(contract: &'a str, case_id: &'a str, by: &'a [String], whole: bool, from: u64, to: Option<u64>) -> galeed_venue::read::LogQuery<'a> {
    galeed_venue::read::LogQuery {
        contract,
        signature: galeed_venue::abi::COMMITTED,
        others: &[],
        first: Some(case_id),
        firsts: &[],
        second: by,
        subject: if whole { galeed_venue::read::Position::Wide(galeed_chain::logs::Wide::WholeCase) } else { galeed_venue::read::Position::Second },
        from_block: from,
        to_block: to,
        page_blocks: None,
    }
}

pub fn submissions_ahead(w: &Wire, asks: &[(CommittedAsk, crate::verdict::Submitters)]) {
    let Ok((net, eps)) = net_of(w) else { return };
    let bys: Vec<(&CommittedAsk, Vec<String>)> = asks.iter().filter_map(|(a, set)| {
        let members = set.union();
        (!members.is_empty()).then(|| (a, by_topics(&members)))
    }).collect();
    let qs: Vec<galeed_venue::read::LogQuery> = bys.iter().map(|(a, by)| committed_query(&a.contract, &a.case_id, by, false, a.from_block, None)).collect();
    galeed_venue::read::events_ahead(&net.wire, &committed_eps(&eps, w.chain_id), w.chain_id, &qs.iter().collect::<Vec<_>>());
}

pub fn submissions(w: &Wire, ask: &CommittedAsk, set: &crate::verdict::Submitters) -> Result<CommittedRead, CommittedRefused> {
    let (net, eps) = net_of(w).map_err(|_| crate::endpoints::BAD_SHAPE)?;
    committed_default(&net, &eps, w.chain_id, ask, set)
}

pub fn submissions_all(w: &Wire, ask: &CommittedAsk) -> Result<CommittedRead, CommittedRefused> {
    let (net, eps) = net_of(w).map_err(|_| crate::endpoints::BAD_SHAPE)?;
    committed_all(&net, &eps, w.chain_id, ask)
}

pub fn committed_default(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, ask: &CommittedAsk, set: &crate::verdict::Submitters) -> Result<CommittedRead, CommittedRefused> {
    let members = set.union();
    if members.is_empty() {
        return Ok(CommittedRead { sourcing: SOURCING_EMPTY_SET, ..CommittedRead::default() });
    }
    let by = by_topics(&members);
    let mut g = Gather::new(net, committed_eps(eps, chain_id), chain_id, &ask.contract, &ask.case_id, by);
    g.span(ask.from_block, None)?;
    let (rows, every) = g.rows()?;
    let (inside, strays): (Vec<_>, Vec<_>) = rows.into_iter().partition(|c| members.contains(&crate::amanah::canon_addr(&c.by)));
    let every = every.into_iter().filter(|c| members.contains(&crate::amanah::canon_addr(&c.by))).collect();
    Ok(CommittedRead { rows: inside, every, sourcing: g.sourcing, asked: g.asked, strays: strays.len() })
}

pub fn committed_all(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, ask: &CommittedAsk) -> Result<CommittedRead, CommittedRefused> {
    if ask.page_blocks == Some(0) {
        return Err(COMMITTED_SHAPE.into());
    }
    let mut g = Gather::new(net, committed_eps(eps, chain_id), chain_id, &ask.contract, &ask.case_id, Vec::new());
    let head = g.head()?;
    if ask.from_block > head {
        return Err(COMMITTED_FROM_PAST_HEAD.into());
    }
    match ask.page_blocks {
        Some(page) => {
            for (a, b) in galeed_venue::read::page_spans(ask.from_block, head, page) {
                g.span(a, Some(b))?;
            }
        }
        None => g.span(ask.from_block, Some(head))?,
    }
    let (rows, every) = g.rows()?;
    Ok(CommittedRead { rows, every, sourcing: g.sourcing, asked: g.asked, strays: 0 })
}

fn by_topics(members: &[String]) -> Vec<String> {
    members.iter().filter_map(|a| galeed_venue::read::address_topic(a)).collect()
}


fn committed_eps(eps: &galeed_chain::endpoints::Endpoints, chain_id: u64) -> galeed_chain::endpoints::Endpoints {
    let _ = chain_id;
    eps.clone()
}


struct Gather<'a> {
    net: &'a Net,
    eps: galeed_chain::endpoints::Endpoints,
    chain_id: u64,
    contract: &'a str,
    case_id: &'a str,
    by: Vec<String>,
    logs: Vec<Value>,
    not_ours: usize,
    sourcing: &'static str,
    asked: Vec<Asked>,
    head: Option<u64>,
    whole: bool,
}

impl<'a> Gather<'a> {
    fn new(net: &'a Net, eps: galeed_chain::endpoints::Endpoints, chain_id: u64, contract: &'a str, case_id: &'a str, by: Vec<String>) -> Gather<'a> {
        let whole = by.is_empty();
        Gather { net, eps, chain_id, contract, case_id, by, logs: Vec::new(), not_ours: 0, sourcing: galeed_chain::consensus::SOURCING_AGREED, asked: Vec::new(), head: None, whole }
    }

    fn head(&mut self) -> Result<u64, &'static str> {
        if let Some(h) = self.head {
            return Ok(h);
        }
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        let h = self
            .net
            .read_value(&self.eps, self.chain_id, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)
            .ok()
            .and_then(|v| v.as_str().and_then(galeed_chain::chaintime::hex_quantity))
            .ok_or(COMMITTED_HEAD)?;
        self.sourcing = galeed_venue::read::weaker(self.sourcing, weakest);
        self.head = Some(h);
        Ok(h)
    }

    fn span(&mut self, from: u64, to: Option<u64>) -> Result<(), CommittedRefused> {
        let q = committed_query(self.contract, self.case_id, &self.by, self.whole, from, to);
        let (address, topic1, by) = (self.contract.to_string(), self.case_id.to_string(), self.by.clone());
        let topic0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::COMMITTED));
        let mut asked: Vec<Asked> = Vec::new();
        let got = galeed_venue::read::events_observed(&self.net.wire, &self.eps, self.chain_id, &q, &mut |a, b| {
            asked.push(Asked { address: address.clone(), topic0: topic0.clone(), topic1: topic1.clone(), by: by.clone(), from_block: a, to_block: b })
        });
        self.asked.extend(asked);
        let got = got.map_err(|e| committed_why(&e))?;
        self.sourcing = galeed_venue::read::weaker(self.sourcing, got.sourcing);
        self.not_ours += got.value.not_ours;
        self.logs.extend(got.value.ours);
        Ok(())
    }

    fn rows(&self) -> Result<(Vec<crate::verdict::Committed>, Vec<crate::verdict::Committed>), &'static str> {
        if self.not_ours > 0 {
            return Err(COMMITTED_NOT_OURS);
        }
        let raw: Vec<(crate::verdict::Committed, u64)> = self
            .logs
            .iter()
            .filter_map(|l| {
                let (case, by, manifest, block) = galeed_venue::read::committed_row(l)?;
                let index = l.get(LOG_INDEX).and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity).unwrap_or(u64::MAX);
                case.eq_ignore_ascii_case(self.case_id).then(|| (crate::verdict::Committed { chain: 0, case_id: case, at: self.contract.to_ascii_lowercase(), manifest, by, block, log_index: index, verifier: None, note_hash: None, produced: false }, index))
            })
            .collect();
        let mut every: Vec<crate::verdict::Committed> = raw.iter().map(|(c, _)| c.clone()).collect();
        every.sort_by_key(|c| (c.block, c.log_index));
        Ok((dedup_committed(raw), every))
    }
}

const LOG_INDEX: &str = "logIndex";

fn dedup_committed(mut raw: Vec<(crate::verdict::Committed, u64)>) -> Vec<crate::verdict::Committed> {
    raw.sort_by(|a, b| (a.0.block, a.1).cmp(&(b.0.block, b.1)));
    let mut out: Vec<crate::verdict::Committed> = Vec::new();
    for (c, _) in raw {
        if !out.iter().any(|x| x.manifest.eq_ignore_ascii_case(&c.manifest)) {
            out.push(c);
        }
    }
    out
}


fn code_unread(face: &Value) -> Option<&Value> {
    let unavailable = galeed_anchor::codehash::CodeCheck::Unavailable { reading: String::new(), who: Vec::new() };
    face.get(n::K_CODE_HASH).filter(|c| c.get(n::K_CODE_HASH).and_then(Value::as_str) == Some(unavailable.kind()))
}

fn detail_of(face: &Value) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(h) = face.get(n::K_CODE_HASH).and_then(|c| c.get(n::K_CODE_HASH)).and_then(Value::as_str).filter(|_| code_unread(face).is_none()) {
        parts.push(h.to_string());
    }
    let who = galeed_chain::consensus::who_in(face);
    if !who.is_empty() {
        parts.push(crate::lang::who_detail(&who));
    }
    if let Some(k) = crate::desk_chainx::key_in(face) {
        parts.push(k.to_string());
    }
    node_words_in(face, &mut parts);
    let tx_of = |v: &Value| if v.get(n::K_REASON).and_then(Value::as_str) == Some(galeed_scan::scan::RECEIPT_UNREADABLE) { v.get(galeed::tokens::Key::Tx.as_str()).cloned() } else { v.get(n::K_TX_HASH).cloned() };
    if let Some(h) = first_in(face, &|v| tx_of(v).as_ref().and_then(Value::as_str).filter(|h| !h.is_empty()).map(str::to_string)) {
        parts.push(h);
    }
    (!parts.is_empty()).then(|| parts.join(crate::lang::DETAIL_JOIN))
}

pub fn gap_said(detail: &str) -> Option<(u64, u64)> {
    let (next, nonce) = detail.strip_prefix("nextNonce=")?.split_once(" nonce=")?;
    Some((next.parse().ok()?, nonce.parse().ok()?))
}

fn node_words_in(face: &Value, out: &mut Vec<String>) {
    use galeed_chain::errors;
    match face {
        Value::Obj(_) if face.get(errors::K_KIND).and_then(Value::as_str) == Some(errors::KIND_NODE) => {
            if let (Some(e), Some(w)) = (face.get(errors::K_ENDPOINT).and_then(Value::as_str), face.get(errors::K_WORDS).and_then(Value::as_str)) {
                out.push(format!("{} \u{b7} {w}", galeed_net::sayable(e)));
            }
        }
        Value::Obj(m) => m.iter().for_each(|(_, v)| node_words_in(v, out)),
        Value::Arr(a) => a.iter().for_each(|v| node_words_in(v, out)),
        _ => {}
    }
}

fn first_in(face: &Value, pick: &dyn Fn(&Value) -> Option<String>) -> Option<String> {
    pick(face).or_else(|| match face {
        Value::Obj(m) => m.iter().find_map(|(_, v)| first_in(v, pick)),
        Value::Arr(a) => a.iter().find_map(|v| first_in(v, pick)),
        _ => None,
    })
}

pub fn annotate(data: &Path, address: &str, key: Privkey, note_md: &str, subject: Option<String>) -> Step {
    let Some((root, dir)) = ledger_at(data, address) else {
        return Step { ok: false, says: "no-key".into(), entry_id: String::new() };
    };
    let body = galeed_cli::v1::annotation_body(note_md.to_string(), subject);
    step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::ANNOTATION, body }))
}


pub fn rooted_at(dir: &Path) -> bool {
    galeed_store::local::pile(dir).is_ok_and(|p| !p.items.is_empty())
}

pub fn mint_amanah(data: &Path, address: &str, key: Privkey, draft: &amanah::Draft, publishing: Option<&Wire>) -> Step {
    let Some((root, dir)) = ledger_at(data, address) else {
        return Step { ok: false, says: "no-key".into(), entry_id: String::new() };
    };
    let rooted = match galeed_store::local::pile(&dir) {
        Ok(p) => !p.items.is_empty(),
        Err(_) => return Step { ok: false, says: amanah::R_UNREADABLE.into(), entry_id: String::new() },
    };
    if let Some(b) = amanah::publish_blockers(draft, rooted).first() {
        return Step { ok: false, says: b.why.to_string(), entry_id: String::new() };
    }
    let Some(templates) = amanah::templates_read(data, address) else {
        return Step { ok: false, says: amanah::R_UNREADABLE.into(), entry_id: String::new() };
    };
    if let Some(w) = publishing {
        let registry_text = if w.registry.trim().is_empty() {
            match crate::endpoints::registry_read(data, address) {
                Ok(r) => r.map(|(_, a)| a).unwrap_or_default(),
                Err(e) => return Step { ok: false, says: e, entry_id: String::new() },
            }
        } else {
            w.registry.clone()
        };
        let (Some(registry), Some(want)) = (word20(&registry_text), word32(&registry_code_hash())) else {
            return Step { ok: false, says: SHAPE.into(), entry_id: String::new() };
        };
        match net_of(w) {
            Ok((net, eps)) => {
                if let Some(face) = galeed_cli::v3::registry_confirmed(&net, &eps, w.chain_id, &registry, &want) {
                    return Step { ok: false, says: says_of(&face), entry_id: String::new() };
                }
            }
            Err(e) => return Step { ok: false, says: e, entry_id: String::new() },
        }
        if let Err(says) = venue_codes_checked(data, address, w, &registry_text, draft) {
            return Step { ok: false, says, entry_id: String::new() };
        }
    }
    let numbered = if draft.version == 0 {
        let versions = match crate::ledger::read(data, address).rows() {
            Ok(rows) => amanah::versions(rows),
            Err(why) => return Step { ok: false, says: why, entry_id: String::new() },
        };
        amanah::Draft { version: amanah::next_version(&versions), ..draft.clone() }
    } else {
        draft.clone()
    };
    step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::AMANAH, body: numbered.body_with(&templates) }))
}

pub use galeed_cli::v3::{R_VENUE_CODE, R_VENUE_NO_CODE};

pub fn venue_codes_checked(data: &Path, address: &str, publishing: &Wire, registry: &str, draft: &amanah::Draft) -> Result<(), String> {
    let here: Vec<String> = draft.items.iter().filter(|i| i.chain_id == publishing.chain_id).map(|i| amanah::canon_addr(i.reads_at())).filter(|a| !a.is_empty()).collect();
    if let Ok((net, eps)) = net_of(publishing) {
        galeed_venue::deployment::codes_ahead(&net.wire, &eps, publishing.chain_id, &here);
    }
    for item in &draft.items {
        let at = amanah::canon_addr(item.reads_at());
        if at.is_empty() {
            continue;
        }
        let w = if item.chain_id == publishing.chain_id { publishing.clone() } else { crate::endpoints::line(data, address, item.chain_id, registry) };
        let (net, eps) = net_of(&w)?;
        code_verdict(&at, galeed_venue::deployment::recognise(&net.wire, &eps, item.chain_id, &at, &amanah::canon_addr(&item.code_hash)))?;
    }
    Ok(())
}

pub fn code_verdict(at: &str, got: galeed_venue::deployment::Recognised) -> Result<(), String> {
    match galeed_cli::v3::code_refusal(at, got) {
        None => Ok(()),
        Some((name, Some(detail))) => Err(crate::lang::with_detail(&name, &detail)),
        Some((name, None)) => Err(name),
    }
}


#[cfg(test)]
mod code_verdict_tests {
    use galeed_venue::deployment::Recognised;

    #[test]
    fn a_venue_whose_code_is_not_the_declared_one_refuses_the_mint() {
        let at = "0xabababababababababababababababababababab";
        let s = galeed_chain::consensus::SOURCING_AGREED;
        assert_eq!(super::code_verdict(at, Recognised::Yes { code_hash: "0xaa".into(), sourcing: s }), Ok(()));
        let red = super::code_verdict(at, Recognised::RedLine { want: "0xaa".into(), got: "0xbb".into(), sourcing: s }).expect_err("another code");
        assert!(red.starts_with(super::R_VENUE_CODE) && red.contains(at) && red.contains("0xaa") && red.contains("0xbb"), "{red}");
        assert!(super::code_verdict(at, Recognised::NoCode { sourcing: s }).is_err_and(|e| e.starts_with(super::R_VENUE_NO_CODE)));
        assert_eq!(super::code_verdict(at, Recognised::Unavailable { reading: "unreachable".into(), who: Vec::new() }).err().as_deref(), Some("unreachable"));
    }
}

pub fn clear_delegation(data: &Path, who: &crate::account::Signer, w: &Wire) -> Step {
    let bad = |says: String| Step { ok: false, says, entry_id: String::new() };
    let key = match key_for(data, who, Effect::KeyOwn) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let face = galeed_cli::v1::clear_delegation_on(&net, &eps, w.chain_id, &key);
    match (face.get(n::K_OK), face.get(n::K_CLEARED)) {
        (Some(Value::Bool(true)), Some(Value::Bool(true))) => Step { ok: true, says: face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string(), entry_id: String::new() },
        (Some(Value::Bool(true)), _) => Step { ok: true, says: NOTHING_DELEGATED.to_string(), entry_id: String::new() },
        _ => bad(says_of(&face)),
    }
}

pub fn router_deploy(data: &Path, who: &crate::account::Signer, w: &Wire, table: &[u8]) -> Step {
    let bad = |says: String| Step { ok: false, says, entry_id: String::new() };
    let key = match key_for(data, who, Effect::Write) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let face = galeed_cli::v4::router::router_deploy_on(&net, &eps, w.chain_id, &key, table);
    match (face.get(n::K_OK), face.get(n::K_ROUTER).and_then(Value::as_str)) {
        (Some(Value::Bool(true)), Some(at)) => Step { ok: true, says: at.to_string(), entry_id: String::new() },
        _ => bad(token_says(&face)),
    }
}

pub fn token_says(face: &Value) -> String {
    match face.get(n::K_TOKEN).and_then(Value::as_str) {
        Some(tok) => face.get(n::K_DETAIL).and_then(Value::as_str).map_or_else(|| tok.to_string(), |d| crate::lang::with_detail(tok, d)),
        None => says_of(face),
    }
}

pub const NOTHING_DELEGATED: &str = "nothing-delegated";

pub const R_NOTE_CONFLICT: &str = "note-conflict";

pub const R_HOLDER_NOT_HERE: &str = "holder-key-not-here";

pub use crate::endpoints::Wire;

pub fn registry_code_hash() -> String {
    galeed::literals::datum_text(galeed::literals::DATA_REGISTRY_CODE_HASH).unwrap_or_default()
}

const NET_SPEC: Spec = Spec { single: &[n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD, n::O_SENDS_OUT, n::O_KITS], multi: &[n::O_RPC], dirs: &[], switches: &[] };

pub(crate) fn asking() {
    #[cfg(test)]
    crate::window::desk_frames::off_the_window();
}

pub fn net_with(args: &[OsString], chain_id: u64) -> Result<(Net, galeed_chain::endpoints::Endpoints), String> {
    galeed_cli::net::reader_rows_by(crate::endpoints::reader_rows);
    let net = net_only(args)?;
    let eps = net.endpoints(&[chain_id]).map_err(|e| e.text())?;
    Ok((net, eps))
}

pub fn net_only(args: &[OsString]) -> Result<Net, String> {
    asking();
    const SPEC: Spec = Spec { single: &[n::O_REPLAY, n::O_RECORD, n::O_SENDS_OUT, n::O_START_BLOCK], multi: &[n::O_RPC], dirs: &[], switches: &[] };
    let o = Opts::parse(args, &SPEC).map_err(|e| e.text())?;
    Net::from(&o).map_err(|e| e.text())
}

pub enum Line<'a> {
    Wire(&'a Wire),
    Flags(&'a [OsString]),
}

impl Line<'_> {
    pub fn open(&self, chain_id: u64) -> Result<(Net, galeed_chain::endpoints::Endpoints), String> {
        match self {
            Line::Wire(w) => net_of(w),
            Line::Flags(f) => net_with(f, chain_id),
        }
    }
}

pub fn net_with_wire(w: &Wire) -> Result<(Net, galeed_chain::endpoints::Endpoints), String> {
    net_of(w)
}

pub fn net_on(w: &Wire, rows: &[galeed_cli::net::Row]) -> Result<(Net, galeed_chain::endpoints::Endpoints), String> {
    asking();
    galeed_cli::net::reader_rows_by(crate::endpoints::reader_rows);
    let args = line_args(w)?;
    let shape = |e: String| crate::lang::with_detail(crate::endpoints::BAD_SHAPE, e);
    let o = Opts::parse(&args, &NET_SPEC).map_err(|e| shape(e.text()))?;
    let net = Net::from(&o).map_err(|e| shape(e.text()))?.started(rows);
    let chains: Vec<u64> = rows.iter().map(|r| r.chain).collect();
    let eps = net.endpoints(&chains).map_err(|e| shape(e.text()))?;
    Ok((net, eps))
}

pub(crate) fn net_of(w: &Wire) -> Result<(Net, galeed_chain::endpoints::Endpoints), String> {
    asking();
    galeed_cli::net::reader_rows_by(crate::endpoints::reader_rows);
    let args = line_args(w)?;
    let shape = |e: String| crate::lang::with_detail(crate::endpoints::BAD_SHAPE, e);
    let o = Opts::parse(&args, &NET_SPEC).map_err(|e| shape(e.text()))?;
    let net = Net::from(&o).map_err(|e| shape(e.text()))?;
    let eps = net.endpoints(&[w.chain_id]).map_err(|e| shape(e.text()))?;
    Ok((net, eps))
}

static GIVEN_INDEXES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn given_indexes(specs: Vec<String>) {
    *GIVEN_INDEXES.lock().unwrap_or_else(|e| e.into_inner()) = specs;
}

pub fn indexes_for(w: &Wire) -> Vec<String> {
    let mut out: Vec<String> = w.log_indexes().to_vec();
    let prefix = format!("{}=", w.chain_id);
    for g in GIVEN_INDEXES.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|g| g.trim_start().starts_with(&prefix)) {
        if !out.contains(g) {
            out.push(g.clone());
        }
    }
    out
}

pub fn line_args(w: &Wire) -> Result<Vec<OsString>, String> {
    if w.chain_id == 0 {
        return Err(crate::endpoints::NO_CHAIN.to_string());
    }
    if !w.held() && galeed_cli::chain::row(w.chain_id).is_none() {
        return Err(crate::endpoints::OTHER_CHAIN.to_string());
    }
    if w.endpoint.trim().is_empty() {
        return Err(crate::endpoints::NO_SECTION.to_string());
    }
    let mut args: Vec<OsString> = Vec::new();
    for one in w.endpoint.split([',', ' ', '\t', '\n']).map(str::trim).filter(|x| !x.is_empty()) {
        args.push(OsString::from(format!("{}{}", n::OPTION_PREFIX, n::O_RPC)));
        args.push(OsString::from(one));
    }
    if args.is_empty() {
        return Err(crate::endpoints::NO_SECTION.to_string());
    }
    if let Some(start) = w.start() {
        args.push(OsString::from(format!("{}{}", n::OPTION_PREFIX, n::O_START_BLOCK)));
        args.push(OsString::from(start.to_string()));
    }
    for spec in indexes_for(w) {
        args.push(OsString::from(format!("{}{}", n::OPTION_PREFIX, n::O_LOG_INDEX)));
        args.push(OsString::from(spec));
    }
    for (flag, value) in w.tape() {
        args.push(OsString::from(format!("{}{flag}", n::OPTION_PREFIX)));
        args.push(OsString::from(value));
    }
    Ok(args)
}

pub fn net_for(w: &Wire) -> Result<Net, String> {
    net_of(w).map(|(net, _)| net)
}

fn word20(s: &str) -> Option<[u8; 20]> {
    let a = crate::amanah::canon_addr(s);
    galeed::hexform::is_hex20(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten()
}

fn withdraw_payout(data: &Path, who: &crate::account::Signer, registered: &str, signer: &str, declared: Option<&str>) -> Result<[u8; 20], String> {
    let kept = galeed_store::settings::read(data, who.account()).ok().and_then(|x| x.payout).unwrap_or_default();
    match payout_to(galeed_cli::v3::already_registered(registered), declared, &kept)? {
        None => Ok([0u8; 20]),
        Some(to) => {
            crate::actions::payout_gate(&to, signer)?;
            word20(&to).ok_or_else(|| SHAPE.to_string())
        }
    }
}

pub fn payout_to(registered: bool, declared: Option<&str>, kept: &str) -> Result<Option<String>, String> {
    if registered {
        return Ok(None);
    }
    if let Some(d) = declared {
        return Ok(Some(d.to_string()));
    }
    let kept = crate::amanah::canon_addr(kept);
    if word20(&kept).is_some() { Ok(Some(kept)) } else { Err(n::R_NO_PAYOUT.to_string()) }
}


fn resign_word(id: [u8; 32]) -> [u8; 32] {
    id
}


fn word32(s: &str) -> Option<[u8; 32]> {
    let a = crate::amanah::canon_addr(s);
    galeed::hexform::is_hex32(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten()
}

pub fn anchor(data: &Path, address: &str, key: &Privkey, w: &Wire, entry_id: &str) -> (Step, Vec<Value>) {
    anchor_ids(data, address, key, w, entry_id, &[entry_id.to_string()], false)
}

fn anchor_ids(data: &Path, address: &str, key: &Privkey, w: &Wire, entry_id: &str, ids: &[String], gated: bool) -> (Step, Vec<Value>) {
    let bad = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: entry_id.to_string() }, Vec::new());
    let words: Option<Vec<[u8; 32]>> = ids.iter().map(|i| word32(i)).collect();
    let local = || if word20(&w.registry).is_some() && word32(&registry_code_hash()).is_some() && words.as_ref().is_some_and(|v| !v.is_empty()) { Ok(()) } else { Err(Refusal::named(SHAPE.into())) };
    let passed = if gated { local() } else { crate::exit::gate(data, address, crate::exit::Act::Anchor, &crate::exit::of(w), &local) };
    if let Err(r) = passed {
        return bad(&r.name());
    }
    let (Some(registry), Some(want), Some(hashes)) = (word20(&w.registry), word32(&registry_code_hash()), words.clone()) else {
        return bad(SHAPE);
    };
    let Some(dir) = galeed_store::places::ledger_dir(data, address) else {
        return bad("no-key");
    };
    let entries = match galeed_cli::v1::entries_for(&dir, &hashes) {
        Ok(e) => e,
        Err(face) => return bad(&says_of(&face)),
    };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let Ok(kits) = galeed_cli::ledger::kits_dir(&dir) else {
        return bad("no-key");
    };
    if galeed_store::local::create_dir_all(&kits).is_err() {
        return bad("io");
    }
    let kit_dir = OsString::from(&kits);
    match galeed_cli::v1::anchor_send(key, w.chain_id, &net, &eps, &registry, Some(want), &entries, Some(&kit_dir)) {
        Ok(face) => {
            let step = Step { entry_id: entry_id.to_string(), ..step_of(&face) };
            if step.ok {
                crate::exit::recheck(data, address, &crate::exit::of(w));
                crate::placing::after_anchored(data, address, ids, w.chain_id);
            }
            let _ = galeed_cli::v3::dequeue(&dir, &[], Some(&face));
            (step, anchors_of(&face))
        }
        Err(e) => bad(&e.text()),
    }
}

pub fn anchor_with_owed(data: &Path, address: &str, key: &Privkey, w: &Wire, entry_id: &str) -> (Step, Vec<Value>) {
    anchor_owed(data, address, key, w, entry_id, false)
}

fn anchor_owed(data: &Path, address: &str, key: &Privkey, w: &Wire, entry_id: &str, again: bool) -> (Step, Vec<Value>) {
    let bad = |says: String| (Step { ok: false, says, entry_id: entry_id.to_string() }, Vec::new());
    let Owed { owed, left_out, gated, itself_held } = match owed_plan_of(data, address, &key.address(), w, Some(entry_id), None, again) {
        Ok(p) => p,
        Err(says) => return bad(says),
    };
    if owed.is_empty() && itself_held.is_none() {
        let _ = crate::audit::once_kept(data, address, w);
        crate::exit::recheck(data, address, &crate::exit::of(w));
    }
    let mut step = if owed.is_empty() { Step { ok: true, says: String::new(), entry_id: entry_id.to_string() } } else { bad(SHAPE.to_string()).0 };
    let mut anchors = Vec::new();
    for batch in batches(&owed) {
        let ids: Vec<String> = batch.iter().map(|(id, _)| id.clone()).collect();
        let (got, rows) = anchor_ids(data, address, key, w, entry_id, &ids, gated || !anchors.is_empty());
        anchors.extend(rows);
        step = got;
        if !step.ok {
            return (step, anchors);
        }
    }
    if let Some(tx) = itself_held {
        match fetch_kit(data, address, w, entry_id, &tx) {
            Ok(rows) => {
                step = Step { ok: true, says: String::new(), entry_id: entry_id.to_string() };
                anchors.extend(rows);
            }
            Err(says) => return (Step { ok: false, says, entry_id: entry_id.to_string() }, anchors),
        }
    }
    if !left_out.is_empty() {
        step.says = format!("{} {}", crate::retire::NOT_OWED, left_out.join(" "));
    }
    (step, anchors)
}

pub fn fetch_kit(data: &Path, address: &str, w: &Wire, entry_id: &str, tx: &[u8; 32]) -> Result<Vec<Value>, String> {
    let (_, dir) = ledger_at(data, address).ok_or_else(|| n::R_NO_KEY.to_string())?;
    let net = net_for(w)?;
    let registry = word20(&w.registry).ok_or_else(|| crate::endpoints::R_NO_NODES.to_string())?;
    let entry = word32(entry_id).ok_or_else(|| SHAPE.to_string())?;
    let kits = galeed_cli::ledger::kits_dir(&dir).map_err(|m| m.lines().0)?;
    let face = galeed_cli::v1::kit_fetch_at(&net, w.chain_id, &registry, &dir, tx, &[entry], Some(&OsString::from(kits))).map_err(|m| m.lines().0)?;
    let anchors = anchors_of(&face);
    if face.get(n::K_OK) != Some(&Value::Bool(true)) {
        return Err(galeed::answer::name_of(&face).unwrap_or_else(|| says_of(&face)));
    }
    if !captured(&anchors) {
        return Err(n::R_ANCHOR_UNCAPTURED.to_string());
    }
    Ok(anchors)
}

pub fn mint_and_anchor(data: &Path, address: &str, anchoring: &Privkey, w: &Wire, same: &dyn Fn(&crate::ledger::Row) -> bool, mint: impl FnOnce() -> Step) -> (Step, Step, Vec<Value>) {
    let again = match pressed_again(data, address, same) {
        Ok(a) => a,
        Err(why) => return (Step { ok: false, says: why, entry_id: String::new() }, Step::default(), Vec::new()),
    };
    let taken = again.is_some();
    let minted = match again {
        Some(entry_id) => Step { ok: true, says: String::new(), entry_id },
        None => mint(),
    };
    if !minted.ok {
        return (minted, Step::default(), Vec::new());
    }
    let (anchored, anchors) = anchor_pressed(data, address, anchoring, w, &minted.entry_id, taken);
    (minted, anchored, anchors)
}

pub fn pressed_again(data: &Path, address: &str, same: &dyn Fn(&crate::ledger::Row) -> bool) -> Result<Option<String>, String> {
    Ok(crate::ledger::read(data, address).rows()?.iter().filter(|r| !r.proven && same(r)).max_by_key(|r| r.seq).map(|r| r.entry_id.clone()))
}

pub fn anchor_pressed(data: &Path, address: &str, key: &Privkey, w: &Wire, entry_id: &str, again: bool) -> (Step, Vec<Value>) {
    anchor_owed(data, address, key, w, entry_id, again)
}

pub fn same_body(r: &crate::ledger::Row, entry_type: &str, want: &Value) -> bool {
    let Ok(want) = galeed::json::canonical(want) else { return false };
    body_of(r, entry_type).and_then(|b| galeed::json::canonical(&b).ok()).as_ref() == Some(&want)
}

pub fn body_of(r: &crate::ledger::Row, entry_type: &str) -> Option<Value> {
    galeed::envelope::accept(&r.bytes).ok().and_then(|e| e.body_of_type(entry_type).cloned())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnchorEstimate {
    pub earlier: usize,
    pub sends: usize,
    pub wei: u128,
    pub fell_back: bool,
}

pub fn anchor_estimate(data: &Path, address: &str, sender: &[u8; 20], w: &Wire, bytes: Vec<u8>) -> Result<AnchorEstimate, String> {
    const NEW: &str = "";
    let (owed, _) = owed_plan(data, address, sender, w, None, Some(&bytes))?;
    let rows = crate::ledger::read(data, address).rows()?.to_vec();
    let registry = word20(&w.registry).ok_or_else(|| SHAPE.to_string())?;
    let (net, eps) = net_of(w)?;
    let mut out = AnchorEstimate { earlier: owed.len().saturating_sub(1), ..AnchorEstimate::default() };
    for batch in batches(&owed) {
        let entries: Vec<Vec<u8>> = batch.iter().map(|(id, _)| if id == NEW { bytes.clone() } else { rows.iter().find(|r| r.entry_id.eq_ignore_ascii_case(id)).map(|r| r.bytes.clone()).unwrap_or_default() }).collect();
        let (to, data) = galeed_anchor::tx::Call::Anchor { registry, entries }.to_and_data(sender);
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        let fees = net.plan_fees(&eps, w.chain_id, sender, &to, &data, &mut weakest).map_err(|f| says_of(&f))?;
        out.sends += 1;
        out.wei = out.wei.saturating_add(fees.cap_wei());
        out.fell_back |= !fees.from_chain;
    }
    Ok(out)
}

fn owed_plan(data: &Path, address: &str, sender: &[u8; 20], w: &Wire, entry_id: Option<&str>, draft: Option<&[u8]>) -> Result<(Vec<(String, usize)>, Vec<String>), String> {
    owed_plan_of(data, address, sender, w, entry_id, draft, false).map(|p| (p.owed, p.left_out))
}

struct Owed {
    owed: Vec<(String, usize)>,
    left_out: Vec<String>,
    gated: bool,
    itself_held: Option<[u8; 32]>,
}

fn owed_plan_of(data: &Path, address: &str, sender: &[u8; 20], w: &Wire, entry_id: Option<&str>, draft: Option<&[u8]>, again: bool) -> Result<Owed, String> {
    let read = crate::ledger::read(data, address);
    let ledger = read.rows()?;
    let rows: Vec<(u64, String, usize, bool)> = ledger.iter().map(|r| (r.seq, r.entry_id.clone(), r.bytes.len(), r.proven)).collect();
    let items: Vec<Vec<u8>> = ledger.iter().map(|x| x.bytes.clone()).collect();
    let itself: Option<(String, usize)> = entry_id.filter(|_| again).and_then(|id| rows.iter().find(|r| r.1.eq_ignore_ascii_case(id))).map(|r| (r.1.clone(), r.2));
    let itself_row = entry_id.and_then(|id| ledger.iter().find(|r| r.entry_id.eq_ignore_ascii_case(id)));
    let after_moves = match (itself_row, draft) {
        (Some(r), _) => rests_on_moves(&r.kind).then_some(r.seq),
        (None, Some(b)) => json::read_open(b).and_then(|v| v.get(galeed::envelope::KEYS[1]).and_then(Value::as_str).map(rests_on_moves)).unwrap_or(false).then_some(u64::MAX),
        (None, None) => None,
    };
    let mut earlier = match entry_id {
        Some(id) => before(&rows, id),
        None => {
            let mut all: Vec<&(u64, String, usize, bool)> = rows.iter().filter(|r| !r.3).collect();
            all.sort_by_key(|r| r.0);
            all.into_iter().map(|(_, id, n, _)| (id.clone(), *n)).collect()
        }
    };
    for r in ledger.iter().filter(|r| after_moves.is_some_and(|at| r.seq < at) && hands_on(&r.kind)) {
        if !earlier.iter().any(|(id, _)| *id == r.entry_id) {
            earlier.push((r.entry_id.clone(), r.bytes.len()));
        }
    }
    let place = |id: &str| ledger.iter().position(|r| r.entry_id == id);
    earlier.retain(|(id, _)| place(id).and_then(|i| crate::placing::chain_named(&items[i], &items)).is_none_or(|c| c == w.chain_id));
    earlier.sort_by_key(|(id, _)| place(id).map(|i| ledger[i].seq));
    let entry_id = entry_id.unwrap_or_default();
    let not_owed = crate::retire::signed_after_hand_off(&items);
    let (Some(registry), Some(hashes)) = (word20(&w.registry), earlier.iter().chain(itself.iter()).map(|(id, _)| word32(id)).collect::<Option<Vec<_>>>()) else {
        return Err(SHAPE.to_string());
    };
    let bad = |says: String| -> Result<Owed, String> { Err(says) };
    let held_at: Vec<(String, [u8; 32])> = if hashes.is_empty() {
        Vec::new()
    } else {
        let local = || if (entry_id.is_empty() || word32(entry_id).is_some()) && word32(&registry_code_hash()).is_some() { Ok(()) } else { Err(Refusal::named(SHAPE.into())) };
        if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::Anchor, &crate::exit::of(w), &local) {
            return bad(r.name().to_string());
        }
        let (net, eps) = match net_of(w) {
            Ok(x) => x,
            Err(e) => return bad(e),
        };
        let mut senders: Vec<[u8; 20]> = vec![*sender];
        if let Some((root, dir)) = ledger_at(data, address) {
            for k in galeed_cli::ledger::lineage_keys(&dir, &root) {
                if let Some(a) = word20(&k) {
                    if !senders.contains(&a) {
                        senders.push(a);
                    }
                }
            }
        }
        galeed_cli::v1::ahead_of_anchor(&net, &eps, w.chain_id, &registry, true, sender, &hashes);
        match crate::retire::held_on_chain(&net, &eps, w.chain_id, &registry, sender, &senders, &items, &hashes, Some((data, address))) {
            Ok(h) => h,
            Err(says) => return bad(says),
        }
    };
    let held: Vec<String> = held_at.iter().map(|(id, _)| id.clone()).collect();
    if let Some((_, dir)) = ledger_at(data, address).filter(|_| !entry_id.is_empty()) {
        let _ = galeed_cli::v3::dequeue(&dir, &held, None);
    }
    let size = if entry_id.is_empty() { draft.map_or(0, <[u8]>::len) } else { rows.iter().find(|(_, id, ..)| id.eq_ignore_ascii_case(entry_id)).map_or(0, |r| r.2) };
    let mut owed = owed_first(&earlier, &held, &not_owed);
    let left_out: Vec<String> = earlier.iter().map(|(id, _)| id.clone()).filter(|id| not_owed.iter().any(|x| x.eq_ignore_ascii_case(id)) && !held.iter().any(|h| h.eq_ignore_ascii_case(id))).collect();
    let itself_held = itself.as_ref().and_then(|_| held_at.iter().find(|(h, _)| h.eq_ignore_ascii_case(entry_id)).map(|(_, tx)| *tx));
    if itself_held.is_none() {
        owed.push((entry_id.to_string(), size));
    }
    Ok(Owed { owed, left_out, gated: !hashes.is_empty(), itself_held })
}

fn hands_on(kind: &str) -> bool {
    [galeed::body::AMANAH, galeed::body::SUCCESSION, galeed::body::MIGRATION].contains(&kind)
}

fn rests_on_moves(kind: &str) -> bool {
    kind == galeed_payout::KIND || kind == galeed::body::SUCCESSION
}


fn before(rows: &[(u64, String, usize, bool)], entry_id: &str) -> Vec<(String, usize)> {
    let Some(at) = rows.iter().find(|(_, id, ..)| id.eq_ignore_ascii_case(entry_id)).map(|r| r.0) else { return Vec::new() };
    let mut out: Vec<&(u64, String, usize, bool)> = rows.iter().filter(|(seq, _, _, proven)| *seq < at && !proven).collect();
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|(_, id, n, _)| (id.clone(), *n)).collect()
}

fn owed_first(earlier: &[(String, usize)], held: &[String], not_owed: &[String]) -> Vec<(String, usize)> {
    let among = |list: &[String], id: &str| list.iter().any(|h| h.eq_ignore_ascii_case(id));
    earlier.iter().filter(|(id, _)| !among(held, id) && !among(not_owed, id)).cloned().collect()
}


fn batches(owed: &[(String, usize)]) -> Vec<&[(String, usize)]> {
    let mut out = Vec::new();
    let mut rest = owed;
    while !rest.is_empty() {
        let sizes: Vec<usize> = rest.iter().map(|(_, n)| *n).collect();
        let n = galeed_chain::send::batch_len(&sizes).max(1);
        out.push(&rest[..n]);
        rest = &rest[n..];
    }
    out
}

fn kept_cells(data: &Path, account: &str) -> [bool; 3] {
    let kept = galeed_store::places::seat_file(data, account, galeed_store::places::fixed::STUDIO_CARD).and_then(|p| galeed_store::local::read(&p).ok()).and_then(|b| json::read_open(&b));
    let has = |k: &str| kept.as_ref().is_some_and(|v| v.get(k).is_some());
    [has(amanah::doc::NAME), has(amanah::doc::HOME), has(amanah::doc::NOTE_MD)]
}

pub fn card_kept(data: &Path, account: &str) -> bool {
    kept_cells(data, account).iter().any(|x| *x)
}

pub fn card_over(data: &Path, account: &str, typed: &amanah::Card, now: Option<&crate::namecard::Reading>) -> Result<amanah::Card, String> {
    let kept = kept_cells(data, account);
    let (name, home, note) = match now {
        Some(crate::namecard::Reading::Card { name, home, note_md, .. }) => (name.clone(), home.clone(), note_md.clone()),
        Some(crate::namecard::Reading::Unread(token)) => return Err(token.clone()),
        Some(crate::namecard::Reading::None) | None => (None, None, None),
    };
    Ok(merge_card(typed, kept, [name, home, note]))
}

fn merge_card(typed: &amanah::Card, kept: [bool; 3], chain: [Option<String>; 3]) -> amanah::Card {
    let [name, home, note] = chain;
    let cell = |typed: &str, kept: bool, chain: Option<String>| if !typed.trim().is_empty() { typed.to_string() } else if kept { String::new() } else { chain.unwrap_or_default() };
    amanah::Card { name: cell(&typed.name, kept[0], name), home: cell(&typed.home, kept[1], home), note_md: cell(&typed.note_md, kept[2], note) }
}


#[cfg(test)]
mod card_tests {
    use super::*;

    #[test]
    fn a_card_never_typed_here_keeps_the_registry_cells() {
        let chain = || [Some("本席".to_string()), Some("https://x".to_string()), Some("联络".to_string())];
        let none = amanah::Card::default();
        assert_eq!(merge_card(&none, [false; 3], chain()), amanah::Card { name: "本席".into(), home: "https://x".into(), note_md: "联络".into() }, "从没在这里填过:全照登记簿");
        let typed = amanah::Card { name: "新名".into(), ..amanah::Card::default() };
        assert_eq!(merge_card(&typed, [true, false, false], chain()).name, "新名", "填了的照填的");
        assert_eq!(merge_card(&none, [true, true, false], chain()), amanah::Card { name: String::new(), home: String::new(), note_md: "联络".into() }, "页上存了空格即清空,没存的照登记簿");
        assert_eq!(merge_card(&none, [false; 3], [None, None, None]), none, "登记簿上也没有:空");
    }

    #[test]
    fn only_the_cells_an_edit_changed_are_kept() {
        let data = std::env::temp_dir().join(format!("gd-card-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let acct = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        galeed_store::identity::bed(&data, acct).unwrap();
        let none = amanah::Card::default();
        let typed = amanah::Card { home: "https://x".into(), ..none.clone() };
        typed.write(&data, acct, &none).unwrap();
        assert_eq!(kept_cells(&data, acct), [false, true, false], "只填了一格");
        let chain = [Some("本席".to_string()), None, Some("联络".to_string())];
        assert_eq!(merge_card(&typed, kept_cells(&data, acct), chain.clone()), amanah::Card { name: "本席".into(), home: "https://x".into(), note_md: "联络".into() });
        let cleared = amanah::Card { home: String::new(), ..typed.clone() };
        cleared.write(&data, acct, &typed).unwrap();
        assert_eq!(kept_cells(&data, acct), [false, true, false], "清空的那一格记作本机清过");
        assert_eq!(merge_card(&cleared, kept_cells(&data, acct), chain).home, "");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn an_unread_registry_card_refuses_the_card_by_its_token() {
        let data = std::env::temp_dir().join(format!("gd-card-unread-{}", std::process::id()));
        let acct = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        let unread = crate::namecard::Reading::Unread("E_JUDGEDOC_SHAPE".into());
        assert_eq!(card_over(&data, acct, &amanah::Card::default(), Some(&unread)), Err("E_JUDGEDOC_SHAPE".to_string()));
        assert_eq!(card_over(&data, acct, &amanah::Card::default(), Some(&crate::namecard::Reading::None)), Ok(amanah::Card::default()), "登记簿上没有名片:空格照发");
    }
}

fn extra_gate(extra_type: &str, extra: &[u8]) -> Result<(), &'static str> {
    crate::verdict::extra_fits(extra_type, extra)
}


fn card_now(w: &Wire, account: &str) -> Result<crate::namecard::Reading, String> {
    crate::namecard::read(w, account)
}

pub fn build_doc(data: &Path, who: &crate::account::Signer, draft: &amanah::Draft, card: &amanah::Card, w: &Wire, entry_id: &str, anchors: Vec<Value>) -> Result<(Vec<u8>, String), String> {
    let (net, eps) = net_of(w)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let head = net
        .read_value(&eps, w.chain_id, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)
        .ok()
        .and_then(|v| v.as_str().and_then(galeed_chain::chaintime::hex_quantity))
        .map(crate::chaintime::BlockHeight)
        .ok_or_else(|| n::M_BLOCK_NUMBER.to_string())?;
    let _ = draft;
    let read = crate::ledger::read(data, who.account());
    let _entry_body = read
        .rows()?
        .iter()
        .find(|r| r.entry_id.eq_ignore_ascii_case(entry_id))
        .and_then(|r| json::read_open(&r.bytes))
        .and_then(|v| v.get(galeed::envelope::KEY_BODY).cloned())
        .ok_or_else(|| amanah::R_UNREADABLE.to_string())?;
    if !captured(&anchors) {
        return Err(n::R_ANCHOR_UNCAPTURED.to_string());
    }
    let entries: Vec<Vec<u8>> = read.rows()?.iter().map(|r| r.bytes.clone()).collect();

    let set = crate::endpoints::home_chains(data, who.account()).filter(|s| s.len() > 1);
    let (basis, issued) = match set {
        Some(set) => crate::align::basis_over(data, who.account(), &set)?,
        None => (galeed_cli::basisgen::SeatMaterial::of(who.account(), &entries).window(w.chain_id, Some(&w.registry), head.0), crate::chaintime::ChainNow::read_said(&net.wire, &eps, w.chain_id)?.secs()),
    };
    let card = card_over(data, who.account(), card, Some(&card_now(w, who.account())?))?;
    let doc = amanah::judge_doc(who.key(), issued, entry_id, who.account(), basis, &card).map_err(|t| t.name().to_string())?;
    let hash = galeed::hexform::encode(&galeed::cryptox::keccak256(&doc));
    amanah::keep_doc(data, who.account(), entry_id, &doc)?;
    Ok((doc, hash))
}

pub fn register(data: &Path, address: &str, key: &Privkey, w: &Wire, doc: &[u8]) -> Step {
    register_on(data, address, key, &crate::exit::of(w), doc)
}

pub fn judge_doc_refused(data: &Path, account: &str, sender: &str, doc: &[u8]) -> Option<String> {
    let sender = sender.to_ascii_lowercase();
    let published = galeed_roster::Publication::of(&sender, 0, 0, doc);
    if galeed_roster::kind_read(&published).ok().as_deref() != Some(galeed_roster::KIND_JUDGE) {
        return None;
    }
    let entry = match galeed_roster::decode(&published) {
        Ok(galeed_roster::Doc::Judge(d)) => d.entry_id,
        _ => String::new(),
    };
    let Some((root, dir)) = ledger_at(data, account) else { return Some("no-key".to_string()) };
    let lineage = galeed_cli::v3::doc_lineage(&dir, &root, &sender);
    let face = galeed_cli::v3::doc_face(doc, &galeed_cli::v3::doc_checks(doc, &sender, &entry, &lineage, None));
    (face.get(n::K_OK) != Some(&Value::Bool(true))).then(|| says_of(&face))
}

pub fn register_on(data: &Path, address: &str, key: &Privkey, x: &crate::exit::Wire<'_>, doc: &[u8]) -> Step {
    if let Some(why) = judge_doc_refused(data, address, &galeed::hexform::encode(&key.address()), doc) {
        return Step { ok: false, says: why, entry_id: String::new() };
    }
    let local = || if word20(x.registry).is_some() && !doc.is_empty() { Ok(()) } else { Err(Refusal::named(SHAPE.into())) };
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::Register, x, &local) {
        return Step { ok: false, says: r.name(), entry_id: String::new() };
    }
    let Some(registry) = word20(x.registry) else {
        return Step { ok: false, says: SHAPE.into(), entry_id: String::new() };
    };
    let (net, eps) = match x.line.open(x.chain) {
        Ok(x) => x,
        Err(e) => return Step { ok: false, says: e, entry_id: String::new() },
    };
    let (call, amanah_hash) = amanah::register_call(doc, registry);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match net.send_call(&eps, x.chain, key, &call, &mut weakest).map(|(signed, receipt)| (galeed_cli::net::receipt_face(&signed, &receipt), signed)) {
        Ok((face, signed)) if face.get(n::K_OK) == Some(&Value::Bool(true)) => {
            crate::exit::recheck(data, address, x);
            Step { ok: true, says: galeed::hexform::encode(&signed.tx_hash), entry_id: galeed::hexform::encode(&amanah_hash) }
        }
        Ok((face, _)) | Err(face) => step_of(&face),
    }
}

pub fn republish_doc(data: &Path, who: &crate::account::Signer, w: &Wire) -> Step {
    let Some((root, dir)) = ledger_at(data, who.account()) else { return Step { ok: false, says: "no-key".into(), entry_id: String::new() } };
    let entry = match republish_entry(data, who.account()) {
        Ok(e) => e,
        Err(why) => return Step { ok: false, says: why, entry_id: String::new() },
    };
    if let Some(set) = crate::endpoints::home_chains(data, who.account()).filter(|s| s.len() > 1) {
        return republish_over(data, who, w, &set, entry.as_deref());
    }
    match signing_key(data, who) {
        Ok(key) => republish_doc_as(data, who.account(), &key, &root, &dir, w, entry.as_deref()),
        Err(r) => Step { ok: false, says: r.name(), entry_id: String::new() },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignFigures {
    pub chains: Vec<u64>,
    pub sends: usize,
    pub wei: u128,
    pub fell_back: bool,
}

pub fn doc_over(data: &Path, account: &str, sender: &str, chains: &[u64]) -> Result<Vec<u8>, String> {
    let entry = match republish_entry(data, account)? {
        Some(e) => e,
        None => doc_entry_of(data, account, galeed_cli::v3::DocPick::Kept(None))?,
    };
    crate::align::doc_built(data, account, sender, chains, &entry, &amanah::Card::read(data, account))
}

pub fn doc_figures(data: &Path, who: &crate::account::Signer, w: &Wire) -> Result<SignFigures, String> {
    let (account, sender) = (who.account(), who.key().to_ascii_lowercase());
    let chains = crate::endpoints::home_chains(data, account).filter(|s| !s.is_empty()).unwrap_or_else(|| vec![w.chain_id]);
    let doc = doc_over(data, account, &sender, &chains)?;
    let lines = chains.iter().map(|c| (*c, if *c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, account, *c) })).collect();
    let got = crate::endpoints::together(lines, move |_, w: Option<Wire>| crate::roster::estimate_bytes(&w.ok_or_else(|| crate::align::R_NO_NODE.to_string())?, &sender, doc.clone()).map_err(str::to_string));
    let mut out = SignFigures { sends: chains.len(), chains, wei: 0, fell_back: false };
    for (_, one) in got {
        match one {
            crate::endpoints::Got::Read((_, wei, fell)) => (out.wei, out.fell_back) = (out.wei.saturating_add(wei), out.fell_back || fell),
            other => return Err(crate::endpoints::said_of(&other).unwrap_or_default()),
        }
    }
    Ok(out)
}

pub(crate) const BINDING_BYTES: usize = 700;

pub fn bind_figures(data: &Path, who: &crate::account::Signer, w: &Wire) -> Result<SignFigures, String> {
    let sender = word20(who.key()).ok_or_else(|| SHAPE.to_string())?;
    let e = anchor_estimate(data, who.account(), &sender, w, vec![b' '; BINDING_BYTES])?;
    Ok(SignFigures { chains: vec![w.chain_id], sends: e.sends, wei: e.wei, fell_back: e.fell_back })
}

fn republish_over(data: &Path, who: &crate::account::Signer, w: &Wire, set: &[u64], entry: Option<&str>) -> Step {
    let bad = |says: String| Step { ok: false, says, entry_id: String::new() };
    let entry = match entry {
        Some(e) => e.to_string(),
        None => match doc_entry_of(data, who.account(), galeed_cli::v3::DocPick::Kept(None)) {
            Ok(e) => e,
            Err(why) => return bad(why),
        },
    };
    let now = match card_now(w, who.account()) {
        Ok(r) => r,
        Err(e) => return bad(e),
    };
    let card = match card_over(data, who.account(), &amanah::Card::read(data, who.account()), Some(&now)) {
        Ok(c) => c,
        Err(e) => return bad(e),
    };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    match crate::align::doc_over(data, who.account(), who.key(), set, &entry, &card) {
        Ok(doc) => register(data, who.account(), &key, w, &doc),
        Err(e) => bad(e),
    }
}

pub fn republish_entry(data: &Path, account: &str) -> Result<Option<String>, String> {
    amanah::read_doc(data, account).map(|d| d.map(|d| d.entry_id.to_ascii_lowercase()))
}


pub struct DocUnseen {
    pub judge: String,
    pub entry: String,
    pub hash: String,
    pub doc: Vec<u8>,
}

fn doc_block(w: &Wire, judge: &str, word: &str) -> Option<u64> {
    let (w, judge, word) = (w.clone(), judge.to_string(), word.to_string());
    let read = crate::desk_task::start_named("doc-seen", move || {
        let (net, eps) = net_of(&w).ok()?;
        let (logs, _) = galeed_cli::v4::registry_docs(&net, &eps, w.chain_id, &w.registry.trim().to_ascii_lowercase(), std::slice::from_ref(&judge), 0).ok()?;
        logs.publications.iter().find(|p| p.emitter.eq_ignore_ascii_case(&judge) && p.word.eq_ignore_ascii_case(&word)).map(|p| p.block_number)
    });
    read.ok()?.join().ok()?
}

pub fn doc_seen(data: &Path, account: &str, w: &Wire, sent: (Step, Option<DocUnseen>)) -> (Step, Option<DocUnseen>) {
    let (st, unseen) = sent;
    let Some(u) = unseen else { return (st, None) };
    let Some(block) = doc_block(w, &u.judge, &galeed::hexform::encode(&galeed::cryptox::keccak256(&u.doc))) else { return (st, Some(u)) };
    galeed_chain::phase::landed(w.chain_id, block);
    if let Err(e) = amanah::keep_doc(data, account, &u.entry, &u.doc) {
        return (Step { ok: false, says: e, entry_id: st.entry_id }, None);
    }
    crate::exit::recheck(data, account, &crate::exit::of(w));
    (Step { ok: true, says: u.hash, entry_id: st.entry_id }, None)
}

pub fn republish_doc_as(data: &Path, account: &str, key: &Privkey, root: &str, dir: &Path, w: &Wire, entry: Option<&str>) -> Step {
    doc_seen(data, account, w, send_doc_as(data, account, key, root, dir, w, entry)).0
}

fn send_doc_as(data: &Path, account: &str, key: &Privkey, root: &str, dir: &Path, w: &Wire, entry: Option<&str>) -> (Step, Option<DocUnseen>) {
    let bad = |says: String| (Step { ok: false, says, entry_id: String::new() }, None);
    let x = crate::exit::of(w);
    let local = || if word20(x.registry).is_some() { Ok(()) } else { Err(Refusal::named(SHAPE.into())) };
    if let Err(r) = crate::exit::gate(data, account, crate::exit::Act::Register, &x, &local) {
        return bad(r.name());
    }
    let (Some(registry), Some(want)) = (word20(x.registry), word32(&registry_code_hash())) else { return bad(SHAPE.into()) };
    let entry = match entry {
        Some(e) => e.to_ascii_lowercase(),
        None => {
            let kept = republish_entry(data, account).ok().flatten();
            match galeed_cli::ledger::pile(&dir.to_path_buf()).map(|p| galeed_cli::v3::doc_entry(&p.entries, galeed_cli::v3::DocPick::Kept(kept.as_deref()))) {
                Ok(Ok(e)) => e,
                Ok(Err(why)) => return bad(doc_entry_said(&why)),
                Err(face) => return bad(says_of(&face)),
            }
        }
    };
    let wide = match home_doc_basis(data, account, w.chain_id) {
        Some(Ok(w)) => Some(w),
        Some(Err(why)) => return bad(why),
        None => None,
    };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let now = match card_now(w, account) {
        Ok(r) => r,
        Err(e) => return bad(e),
    };
    let card = match card_over(data, account, &amanah::Card::read(data, account), Some(&now)) {
        Ok(c) => c.to_v3(),
        Err(e) => return bad(e),
    };
    match galeed_cli::v3::doc_publish(&net, &eps, w.chain_id, key, dir, root, &registry, &want, &entry, &card, wide.as_ref()) {
        Ok((face, doc)) => {
            let ok = face.get(n::K_OK) == Some(&Value::Bool(true));
            if let (true, Some(doc)) = (ok, &doc) {
                if let Err(e) = amanah::keep_doc(data, account, &entry, doc) {
                    return bad(e);
                }
                crate::exit::recheck(data, account, &x);
            }
            let hash = face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string();
            let unseen = doc.filter(|_| !ok && !hash.is_empty()).map(|doc| DocUnseen { judge: galeed::hexform::encode(&key.address()), entry: entry.clone(), hash: hash.clone(), doc });
            (Step { ok, says: if ok { hash } else { says_of(&face) }, entry_id: face.get(n::K_WORD).and_then(Value::as_str).unwrap_or_default().to_string() }, unseen)
        }
        Err(m) => bad(m.text()),
    }
}

pub(crate) fn seat_key<'a>(data: &'a Path) -> impl Fn(&str) -> Option<Privkey> + 'a {
    move |judge: &str| {
        let held = galeed_cli::vault_own::port().identities().ok().is_some_and(|v| v.iter().any(|i| i.address == judge.to_ascii_lowercase()));
        held.then(|| signing_key(data, &crate::account::Signer::of(data, judge)).ok()).flatten()
    }
}

fn seat_call_ok(contract: &str, case_id: &str) -> Result<(), Refusal> {
    if word32(case_id).is_some() && word20(contract).is_some() {
        Ok(())
    } else {
        Err(Refusal::named(SHAPE.into()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ruling {
    pub rung: u64,
    pub verdict_md: String,
    pub settled: bool,
    pub extra: Vec<u8>,
    pub at: u64,
}

pub struct RulingIn {
    pub committed: Vec<crate::verdict::Committed>,
    pub stored: Vec<String>,
    pub names: Vec<(String, String)>,
    pub loaded_all: bool,
}

pub fn ruling_in(data: &Path, address: &str, (net, eps, chain): (&Net, &galeed_chain::endpoints::Endpoints, u64), ask: &CommittedAsk, parties: &[String], submitters: &crate::verdict::Submitters, cites: &[crate::verdict::Cite]) -> Result<RulingIn, CommittedRefused> {
    use crate::exhibits as ex;
    let said = |why: String| CommittedRefused { name: COMMITTED_UNAVAILABLE, who: Vec::new(), said: Some(why) };
    let here = |mut rows: Vec<crate::verdict::Committed>| {
        for r in &mut rows {
            crate::verdict::backfill(data, address, r);
        }
        rows
    };
    let read = committed_default(net, eps, chain, ask, submitters)?;
    let (default, mut every, mut loaded_all) = (here(read.rows.clone()), ex::submitted(&read), false);
    let committed = crate::verdict::cite_set(cites, &default, || {
        loaded_all = true;
        committed_all(net, eps, chain, ask).map(|r| {
            every = ex::submitted(&r);
            here(r.rows)
        }).map_err(|r| r.name)
    })?;
    let chips = cites.iter().any(|c| c.class.is_empty());
    let roles = if chips {
        match galeed_venue::read::party_roles(&net.wire, eps, chain, &ask.contract) {
            Ok(r) => r.value,
            Err(e @ galeed_venue::read::ReadError::Unread { .. }) => return Err(said(read_failure(&e))),
            Err(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let added = ex::added_in(data, address, chain, &ask.contract, &ask.case_id);
    let rows_with = |lineage: bool| -> Result<Vec<ex::Row>, CommittedRefused> {
        let mut all: Vec<(String, String)> = Vec::new();
        for (i, p) in parties.iter().enumerate() {
            let role = roles.get(i).cloned().unwrap_or_default();
            let keys = if lineage { galeed_cli::v4::chain_record_keys(net, eps, chain, p).map_err(|face| said(says_of(&face)))? } else { Vec::new() };
            all.extend(ex::party_keys(p, &keys).into_iter().map(|k| (k, role.clone())));
        }
        Ok(ex::rows(&ex::ins_for(data, address, &ask.contract, &ask.case_id, every.clone(), all, added.clone())))
    };
    let mut rows = rows_with(chips)?;
    if !chips && !crate::verdict::unresolved(cites, &ex::stored_in(&rows)).is_empty() {
        rows = rows_with(true)?;
    }
    Ok(RulingIn { committed: ex::entered(&rows, &here(every), &committed), stored: ex::stored_in(&rows), names: ex::names_in(&rows), loaded_all })
}

fn seat_waited(data: &Path, address: &str, (net, eps, chain): (&Net, &galeed_chain::endpoints::Endpoints, u64), contract: &str, call: &galeed_venue::write::Write) -> Result<(), Value> {
    crate::moves::record_of(data, &crate::account::root_of(data, address)).iter().try_for_each(|k| galeed_cli::v3::seat_waited(net, eps, chain, contract, k, call))
}

pub fn rule_on(data: &Path, who: &crate::account::Signer, x: &crate::exit::Wire<'_>, contract: &str, case_id: &str, seat: u64, ruling: &Ruling) -> (Step, Step, String, Vec<String>) {
    let address = who.account();
    let stored = crate::endpoints::registry_read(data, address).ok().flatten().map(|(_, r)| r).unwrap_or_default();
    let x = &x.or_registry(&stored);
    let nowhere = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: String::new() }, Step::default(), String::new(), Vec::new());
    let Some((root, dir)) = ledger_at(data, address) else { return nowhere("no-key") };
    let contract = crate::amanah::canon_addr(contract);
    let local = || seat_call_ok(&contract, case_id);
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::RuleSeat, x, &local) {
        return nowhere(&r.name());
    }
    let (minting, sending) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return nowhere(&r.name()),
    };
    let Some(case) = word32(case_id) else { return nowhere(SHAPE) };
    let queue = match galeed_cli::v3::queue_path(&dir).map(|_| galeed_cli::v3::queue_ready(&dir)) {
        Ok(Ok(Ok(q))) => q,
        Ok(Ok(Err(face))) => return nowhere(&says_of(&face)),
        Ok(Err(m)) | Err(m) => return nowhere(&m.text()),
    };
    let (net, eps) = match x.line.open(x.chain) {
        Ok(n) => n,
        Err(e) => return nowhere(&e),
    };
    if let Err(face) = seat_waited(data, address, (&net, &eps, x.chain), &contract, &galeed_venue::write::Write::Rule { case_id: case, seat, entry_id: [0; 32], rung: 0, entry: Vec::new(), extra: Vec::new() }) {
        return nowhere(&says_of(&face));
    }
    galeed_venue::read::seat_and_types_together(&net.wire, &eps, x.chain, &contract, &case, seat);
    let now = match galeed_venue::read::seat_of(&net.wire, &eps, x.chain, &contract, &case, seat) {
        Ok(r) => crate::watch::Seat::of(&r.value, case_id),
        Err(e) => return nowhere(&says_of(&e.face())),
    };
    if let Err(f) = galeed_cli::v4::current_of(&net, &eps, x.chain, &now.judge).and_then(|c| galeed_cli::v3::standing_gate(&dir, &root, &c)) {
        return nowhere(&says_of(&f));
    }
    let ruled = now.state_name == galeed_venue::seat::STATES[2];
    if let Some(why) = (!ruled).then(|| unrulable(&net, &eps, x.chain, &now)).flatten() {
        return nowhere(&why);
    }
    match galeed_venue::read::type_strings(&net.wire, &eps, x.chain, &contract) {
        Ok(t) => {
            if let Err(name) = extra_gate(&t.value.1, &ruling.extra) {
                return nowhere(name);
            }
        }
        Err(e) => return nowhere(&read_failure(&e)),
    }
    let read = crate::ledger::read(data, address);
    let rows = match read.rows() {
        Ok(r) => r.to_vec(),
        Err(why) => return nowhere(&why),
    };
    let versions = crate::amanah::versions(&rows);
    let offered = match crate::resolve::offered_here(data, address) {
        Ok(o) => o,
        Err(why) => return nowhere(&why),
    };
    let index = crate::resolve::index(&versions, &offered, &|_| None);
    if crate::resolve::carried(&index, &now.amanah_hash).is_err() {
        return nowhere(n::R_VERSION);
    }
    let mut covered = match covered_here(data, who, &net, &eps, x.chain, &contract) {
        Ok((c, _)) => c,
        Err(says) => return nowhere(&says),
    };
    let terms = crate::resolve::terms_of(&now.read, x.chain, &contract, &covered.code_hash);
    let rested = crate::resolve::rested(&index, &now.amanah_hash, &terms);
    let Some(hit) = rested.hit().cloned() else { return nowhere(n::R_VERSION) };
    let unplaced = unplaced_said(&net, &eps, x, &index, &rested, &terms);
    let own = AtSeat { chain: x.chain, at: &contract, code_hash: &covered.code_hash, standard: covered.item == n::ITEM_STANDARD, case_id, seat, face: &now.read };
    if !ruled {
        let binding = Binding { index: &index, body: &Value::Null, quotes: &[], registry: Some(x.registry) };
        let (resolved, pool_unread) = resolved_at(&net, &eps, &own, &binding, &mut Vec::new());
        if let Some(why) = pool_unread.or_else(|| resolved.not_ready().map(str::to_string)) {
            return nowhere(&why);
        }
    }
    covered.track = hit.track.clone();
    covered.in_basis = galeed_cli::v3::in_public_basis(None, &dir, &root, x.chain, &contract, &covered.code_hash);
    let standard = covered.item == n::ITEM_STANDARD;
    if ruled {
        return kit_of_the_ruling(data, address, &net, &eps, x.chain, &contract, &case, case_id, seat, &rows, standard);
    }
    let item = crate::watch::subscribed(&rows)
        .into_iter()
        .find(|it| it.chain_id == x.chain && if standard { it.code_hash.eq_ignore_ascii_case(&covered.code_hash) } else { it.contract.eq_ignore_ascii_case(&contract) })
        .unwrap_or(crate::watch::Item { chain_id: x.chain, contract: contract.clone(), code_hash: covered.code_hash.clone(), standard, from_block: 0, track: hit.track.clone() });
    let ask = CommittedAsk { contract: contract.clone(), case_id: case_id.to_string(), from_block: committed_from(&item), page_blocks: None };
    let unread: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let keys_of = |v: &str| match galeed_cli::v4::chain_record_keys(&net, &eps, x.chain, v) {
        Ok(keys) => keys,
        Err(face) => {
            unread.borrow_mut().get_or_insert_with(|| says_of(&face));
            Vec::new()
        }
    };
    let submitters = crate::verdict::submitters_for(data, address, &rows, &now, &item, &keys_of);
    if let Some(why) = unread.take() {
        return nowhere(&why);
    }
    let cites = crate::verdict::cites_in(&ruling.verdict_md);
    let RulingIn { committed, stored, names, .. } = match ruling_in(data, address, (&net, &eps, x.chain), &ask, &now.parties, &submitters, &cites) {
        Ok(got) => got,
        Err(why) => return nowhere(why.said.as_deref().unwrap_or(why.name)),
    };
    let rungs = crate::verdict::Rungs { rungs: now.rungs, min: now.rung_min, max: now.rung_max };
    let rung = if rungs.has_ladder() { ruling.rung } else { 0 };
    let verdict_md = if ruling.settled { ruling.verdict_md.clone() } else { crate::verdict::named(&ruling.verdict_md, &names) };
    let draft = crate::verdict::Draft {
        verdict_md: &verdict_md,
        committed: &committed,
        stored: &stored,
        rungs,
        rung,
        amanah: &hit.entry_id,
        signers_checked: crate::verdict::cited_signers(data, address, case_id, &ruling.verdict_md),
        subject_id: case_id,
        subject_seat: seat,
        case_id,
        seat,
        chain_id: x.chain,
        contract: &contract,
        code_hash: &covered.code_hash,
        governed: crate::governing::received_at(data, address, &contract, case_id, seat, now.terms_hash()),
    };
    let checked = crate::verdict::checkout(&draft);
    if !checked.ok() {
        return nowhere(checked.missing.first().copied().unwrap_or("checkout"));
    }
    let warnings: Vec<String> = checked.warnings.iter().map(|w| w.to_string()).chain(unplaced).collect();
    let (papers, line) = crate::dossier::dispatch_papers(data, address, &rows, case_id);
    let bundle = match crate::dossier::assemble(case_id, seat, &crate::verdict::cited_manifests(&cites), &verdict_md, &papers, &line) {
        Ok(b) => b,
        Err(t) => return nowhere(t.name()),
    };
    let body = crate::verdict::verdict_body(&draft, &cites, Some(&ruling.extra), Some(&crate::dossier::bundle_hash(&bundle)));
    let ledger_dir = dir.clone();
    let seat_signer = seat_key(data);
    let taken = |bytes: &[u8]| {
        let call = galeed_venue::write::Write::Rule { case_id: case, seat, entry_id: galeed::cryptox::sha256(bytes), rung, entry: bytes.to_vec(), extra: ruling.extra.clone() };
        galeed_cli::v3::seat_trial(&net, &eps, x.chain, &contract, &sending, &call, &seat_signer)
    };
    let face = galeed_cli::v1::mint(galeed_cli::v1::Tried(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::JUDGMENT, body }, &taken));
    let mut minted = step_of(&face);
    if !minted.ok {
        return (minted, Step::default(), String::new(), warnings);
    }
    let (Some(id), Some(entry)) = (word32(&minted.entry_id), face.get(n::K_ENTRY).and_then(Value::as_str).map(galeed::hexform::decode_form).filter(|b| !b.is_empty())) else {
        let id = minted.entry_id.clone();
        return (minted, Step { ok: false, says: SHAPE.into(), entry_id: id }, String::new(), warnings);
    };
    if let Err(e) = crate::verdict::record_signed(data, address, case_id, &minted.entry_id, ruling.at) {
        minted.says = format!("{}{e}", crate::verdict::SIGNED_BOOK_UNWRITTEN);
    }
    let call = galeed_venue::write::Write::Rule { case_id: case, seat, entry_id: id, rung, entry: entry.clone(), extra: ruling.extra.clone() };
    let tail = galeed_cli::v3::after_venue_entry(&net, &eps, x.chain, &contract, &sending, &seat_key(data), (&queue, &ledger_dir), &covered, call, &minted.entry_id, &entry, face);
    let sent_face = tail.get(n::K_SENT).cloned().unwrap_or(Value::Null);
    let (ok, landed) = entered_of(&tail);
    if landed {
        crate::placing::after_venue(data, address, &minted.entry_id, x.chain, tail.get(n::K_ANCHORED) == Some(&Value::Bool(true)));
    }
    let mut sent = Step { ok, says: entered_says(&tail, &sent_face, landed), entry_id: minted.entry_id.clone() };
    if landed {
        crate::exit::recheck(data, address, x);
        let tx = sent_face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string();
        if let Err(why) = keep_venue_kit(data, address, &net, &eps, x.chain, &tx, &contract, standard, &entry)
           
        {
            sent.says = format!("{} · {}{why}", sent.says, KIT_NOT_KEPT);
        }
    }
    if minted.says.starts_with(crate::verdict::SIGNED_BOOK_UNWRITTEN) {
        sent.says = format!("{} · {}", sent.says, minted.says);
    }
    (minted, sent, state_now(&net, &eps, x.chain, &contract, &case, seat), warnings)
}

pub fn unplaced_said(net: &Net, eps: &galeed_chain::endpoints::Endpoints, x: &crate::exit::Wire<'_>, index: &[crate::resolve::Indexed], rested: &crate::resolve::Rested, terms: &crate::resolve::Terms) -> Option<String> {
    let (true, Some(pointer), Some(hit)) = (rested.unplaced(), rested.pool(), rested.hit()) else { return None };
    let copy = index.iter().find(|i| i.entry_id == hit.entry_id).and_then(|i| galeed_cli::v3::version_of_entry(i.body.as_ref()?, &i.entry_id))?;
    let current = galeed_cli::v7::Pool::read(net, eps, x.chain, x.registry, pointer).ok().and_then(|p| p.quotes);
    Some(if current.is_some_and(|q| terms.quoted_by(&copy, &q)) { crate::lang::with_detail(n::D_VERSION_UNPLACED, pointer) } else { n::D_VERSION_UNPLACED.to_string() })
}

pub const KIT_NOT_KEPT: &str = "kit-not-kept:";
pub const K_NEEDS: &str = "needs";

fn unrulable(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, now: &crate::watch::Seat) -> Option<String> {
    if galeed_venue::seat::is_final(&now.state_name) {
        return Some(crate::lang::with_detail(n::R_FINAL, &now.state_name));
    }
    if !now.disputed() {
        return Some(n::R_NOT_DISPUTED.to_string());
    }
    if now.window_end == 0 {
        return None;
    }
    match galeed_cli::v3::accept_clock(net, eps, chain) {
        Ok((at, _)) if galeed_venue::seat::past_window(now.window_end, at) => Some(n::D_PAST_WINDOW.to_string()),
        Ok(_) => None,
        Err(face) => Some(says_of(&face)),
    }
}

fn judged_here(rows: &[crate::ledger::Row], case_id: &str, seat: u64) -> Vec<String> {
    let names = |r: &crate::ledger::Row| {
        let body = galeed::json::read_open(&r.bytes)?.get(galeed::envelope::KEYS[5])?.clone();
        let at = body.get(crate::verdict::body::SUBJECT_REF)?.clone();
        Some(at.get(crate::verdict::body::ID)?.as_str()?.eq_ignore_ascii_case(case_id) && at.get(crate::verdict::body::SEAT)?.as_int()? == seat)
    };
    rows.iter().filter(|r| r.kind == galeed::body::JUDGMENT && names(r) == Some(true)).map(|r| r.entry_id.to_ascii_lowercase()).collect()
}

#[allow(clippy::too_many_arguments)]
fn kit_of_the_ruling(data: &Path, address: &str, net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, contract: &str, case: &[u8; 32], case_id: &str, seat: u64, rows: &[crate::ledger::Row], standard: bool) -> (Step, Step, String, Vec<String>) {
    let nowhere = |says: String| (Step { ok: false, says, entry_id: String::new() }, Step::default(), String::new(), Vec::new());
    let ours = judged_here(rows, case_id, seat);
    let ruled_elsewhere = || nowhere(crate::lang::with_detail(n::R_FINAL, galeed_venue::seat::STATES[2]));
    if ours.is_empty() {
        return ruled_elsewhere();
    }
    let q = galeed_venue::read::LogQuery { second: &ours, subject: galeed_venue::read::Position::Second, ..galeed_venue::read::LogQuery::of(contract, galeed_venue::abi::ANCHORED, None, 0) };
    let logs = match galeed_venue::read::events(&net.wire, eps, chain, &q) {
        Ok(l) => l.value.ours,
        Err(e) => return nowhere(read_failure(&e)),
    };
    let taken = logs.iter().rev().find_map(|l| {
        let (hash, entry) = galeed_venue::read::anchored_row(l)?;
        let tx = l.get("transactionHash")?.as_str()?.to_string();
        ours.contains(&hash).then_some((hash, entry?, tx))
    });
    let Some((entry_id, entry, tx)) = taken else { return ruled_elsewhere() };
    let minted = Step { ok: true, says: String::new(), entry_id: entry_id.clone() };
    let says = match keep_venue_kit(data, address, net, eps, chain, &tx, contract, standard, &entry) {
        Ok(()) => tx,
        Err(why) => format!("{tx} · {KIT_NOT_KEPT}{why}"),
    };
    (minted, Step { ok: true, says, entry_id }, state_now(net, eps, chain, contract, case, seat), Vec::new())
}

pub fn rule_left(says: &str) -> Option<&str> {
    says.split_once(" · ").map(|(_, rest)| rest.split(" · ").next().unwrap_or(rest))
}

#[allow(clippy::too_many_arguments)]
pub fn kit_unkept(e: &galeed_anchor::kitcap::CaptureError) -> String {
    match e {
        galeed_anchor::kitcap::CaptureError::Unread { what, reading, who } => {
            let said = crate::lang::with_detail(&crate::lang::with_detail(e.kind(), what), reading);
            let said = match galeed_anchor::kitcap::method_of(what).filter(|_| reading == galeed_chain::consensus::SOURCING_UNAVAILABLE) {
                Some(method) => crate::lang::with_detail(&said, format!("{K_NEEDS}={method}")),
                None => said,
            };
            if who.is_empty() { said } else { crate::lang::with_detail(&said, crate::lang::who_detail(who)) }
        }
        _ => crate::roster::reason_of(&e.face()),
    }
}

pub fn keep_venue_kit(data: &Path, address: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, tx: &str, venue: &str, by_class: bool, entry: &[u8]) -> Result<(), String> {
    let (Some(tx), Some(venue)) = (word32(tx), word20(venue)) else { return Err(SHAPE.to_string()) };
    let emitter = galeed_anchor::kitcap::Emitter { address: venue, by_class };
    let captured = galeed_anchor::kitcap::capture(&net.wire, eps, chain, &tx, &emitter, entry).map_err(|e| kit_unkept(&e))?;
    let (_, kits, _) = crate::ledger::dirs(data, address).ok_or_else(|| crate::audit::NO_KEY.to_string())?;
    galeed_store::local::create_dir_all(&kits).map_err(|e| e.to_string())?;
    let id = galeed::hexform::encode(&galeed::cryptox::sha256(entry));
    let bytes = galeed::json::canonical(&captured.kit).map_err(|t| t.name().to_string())?;
    galeed_store::local::write(&kits.join(n::kit_file(&id)), &bytes).map_err(|e| e.to_string())
}

pub fn keep_owed_kits(data: &Path, address: &str, w: &Wire, owed: &[crate::onchain::KitOwed]) -> Result<(usize, Option<String>), String> {
    let (mut kept, mut first) = (0, None);
    for o in owed {
        let line = if o.chain == 0 || o.chain == w.chain_id { w.clone() } else { crate::endpoints::read_line(data, address, o.chain) };
        let (net, eps) = match net_of(&line) {
            Ok(x) => x,
            Err(why) => {
                first.get_or_insert(why);
                continue;
            }
        };
        let by_class = match covered_at(data, address, &net, &eps, line.chain_id, &o.venue) {
            Ok((c, _)) => c.item == n::ITEM_STANDARD,
            Err(why) => {
                first.get_or_insert(why);
                continue;
            }
        };
        let mut why = None;
        for tx in &o.txs {
            match keep_venue_kit(data, address, &net, &eps, line.chain_id, tx, &o.venue, by_class, &o.bytes) {
                Ok(()) => {
                    why = None;
                    kept += 1;
                    break;
                }
                Err(e) => why = Some(e),
            }
        }
        if first.is_none() {
            first = why;
        }
    }
    Ok((kept, first))
}

fn keep_landed_kits(data: &Path, address: &str) {
    let (Some(queue), Some(home)) = (crate::ledger::family_queue(data, address), crate::endpoints::family_home(data, address)) else { return };
    let Ok(ground) = crate::settings::Settings::read(&home).map(|s| s.ground()) else { return };
    let read = crate::ledger::read(data, address);
    for r in read.rows().unwrap_or_default().iter().filter(|r| !r.proven) {
        for b in queue.blocks.iter().filter(|b| b.id.trim_start_matches("0x").eq_ignore_ascii_case(r.entry_id.trim_start_matches("0x"))) {
            let Some((registry, _)) = ground.window_of(b.chain) else { continue };
            let line = crate::endpoints::read_line(data, address, b.chain);
            let Ok((net, eps)) = net_of(&line) else { continue };
            if keep_venue_kit(data, address, &net, &eps, b.chain, &b.tx, &galeed::hexform::encode(&registry), false, &r.bytes).is_ok() {
                break;
            }
        }
    }
}

pub struct KitsKept {
    pub kept: usize,
    pub owed: usize,
    pub detail: Option<String>,
}

pub fn kits_keep(data: &Path, address: &str, rows: &[crate::ledger::Row], w: &Wire) -> Result<KitsKept, String> {
    let owed = crate::onchain::owed_of(data, address, rows);
    if owed.is_empty() {
        return Ok(KitsKept { kept: 0, owed: 0, detail: None });
    }
    match keep_owed_kits(data, address, w, &owed)? {
        (kept, None) => Ok(KitsKept { kept, owed: owed.len() - kept, detail: None }),
        (kept, Some(why)) if kept > 0 => Ok(KitsKept { kept, owed: owed.len() - kept, detail: Some(why) }),
        (_, Some(why)) => Err(why),
    }
}

pub fn set_status(data: &Path, who: &crate::account::Signer, w: &Wire, active: bool) -> Step {
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(&r.name()),
    };
    let Some(registry) = word20(&w.registry) else { return bad(SHAPE) };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match net.send_call(&eps, w.chain_id, &key, &galeed_anchor::tx::Call::SetStatus { active, registry }, &mut weakest).map(|(signed, receipt)| galeed_cli::net::receipt_face(&signed, &receipt)) {
        Ok(face) if face.get(n::K_OK) == Some(&Value::Bool(true)) => Step { ok: true, says: face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string(), entry_id: String::new() },
        Ok(face) | Err(face) => bad(&says_of(&face)),
    }
}

pub fn stuck_check(w: &Wire, sender: &str, tx: &str) -> Value {
    match net_of(w) {
        Ok((net, eps)) => net.check_stuck(&eps, w.chain_id, sender, tx),
        Err(e) => Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false)), (n::K_REASON.to_string(), Value::Str(e))]),
    }
}

pub fn offered_cap(face: &Value) -> Option<u128> {
    let r = face.get(n::K_RESEND)?;
    matches!(r.get(n::K_OFFER).and_then(Value::as_str), Some(n::OFFER_RESEND) | Some(n::OFFER_AGAIN)).then_some(())?;
    r.get(n::K_CAP)?.as_str()?.parse().ok()
}

pub fn resend(data: &Path, who: &crate::account::Signer, w: &Wire, tx: &str, cap: u128) -> Step {
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let from = crate::moves::sender_of(data, who.account(), tx).filter(|k| !k.eq_ignore_ascii_case(who.key())).map(|k| crate::account::Signer::of(data, &k));
    let key = match from.map_or_else(|| sending_key(data, who), |old| key_for(data, &old, Effect::KeyOwn)) {
        Ok(k) => k,
        Err(r) => return bad(&r.name()),
    };
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    match net.resend(&eps, w.chain_id, &key, tx, cap).map(|(signed, receipt)| galeed_cli::net::receipt_face(&signed, &receipt)) {
        Ok(face) if face.get(n::K_OK) == Some(&Value::Bool(true)) => Step { ok: true, says: face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string(), entry_id: String::new() },
        Ok(face) | Err(face) => bad(&says_of(&face)),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Leaving {
    pub category: String,
    pub clause: String,
    pub statement_md: String,
}

pub fn resign_on(data: &Path, who: &crate::account::Signer, x: &crate::exit::Wire<'_>, contract: &str, case_id: &str, seat: u64, leaving: &Leaving) -> (Step, Step, String, Vec<String>) {
    let address = who.account();
    let stored = crate::endpoints::registry_read(data, address).ok().flatten().map(|(_, r)| r).unwrap_or_default();
    let x = &x.or_registry(&stored);
    let nowhere = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: String::new() }, Step::default(), String::new(), Vec::new());
    let Some((root, dir)) = ledger_at(data, address) else { return nowhere("no-key") };
    let contract = crate::amanah::canon_addr(contract);
    let local = || {
        seat_call_ok(&contract, case_id)?;
        match crate::seat_desk::leaving_missing(&leaving.category, &leaving.statement_md, &leaving.clause).first() {
            Some(miss) => Err(Refusal::named((*miss).to_string())),
            None => Ok(()),
        }
    };
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::ResignSeat, x, &local) {
        return nowhere(&r.name());
    }
    let (minting, sending) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return nowhere(&r.name()),
    };
    let Some(case) = word32(case_id) else { return nowhere(SHAPE) };
    let queue = match galeed_cli::v3::queue_path(&dir).map(|_| galeed_cli::v3::queue_ready(&dir)) {
        Ok(Ok(Ok(q))) => q,
        Ok(Ok(Err(face))) => return nowhere(&says_of(&face)),
        Ok(Err(m)) | Err(m) => return nowhere(&m.text()),
    };
    let (net, eps) = match x.line.open(x.chain) {
        Ok(n) => n,
        Err(e) => return nowhere(&e),
    };
    if let Err(face) = seat_waited(data, address, (&net, &eps, x.chain), &contract, &galeed_venue::write::Write::Resign { case_id: case, seat, entry_id: [0; 32], entry: Vec::new() }) {
        return nowhere(&says_of(&face));
    }
    let now = match galeed_venue::read::seat_of(&net.wire, &eps, x.chain, &contract, &case, seat) {
        Ok(r) => crate::watch::Seat::of(&r.value, case_id),
        Err(e) => return nowhere(&says_of(&e.face())),
    };
    if let Err(f) = galeed_cli::v4::current_of(&net, &eps, x.chain, &now.judge).and_then(|c| galeed_cli::v3::standing_gate(&dir, &root, &c)) {
        return nowhere(&says_of(&f));
    }
    let read = crate::ledger::read(data, address);
    let versions = match read.rows() {
        Ok(rows) => crate::amanah::versions(rows),
        Err(why) => return nowhere(&why),
    };
    let offered = match crate::resolve::offered_here(data, address) {
        Ok(o) => o,
        Err(why) => return nowhere(&why),
    };
    let index = crate::resolve::index(&versions, &offered, &|_| None);
    if crate::resolve::carried(&index, &now.amanah_hash).is_err() {
        return nowhere(n::R_VERSION);
    }
    if crate::seat_desk::venue_form_of(&now, "").is_none() {
        return nowhere(n::R_FINAL);
    }
    let mut covered = match covered_here(data, who, &net, &eps, x.chain, &contract) {
        Ok((c, _)) => c,
        Err(says) => return nowhere(&says),
    };
    let terms = crate::resolve::terms_of(&now.read, x.chain, &contract, &covered.code_hash);
    let rested = crate::resolve::rested(&index, &now.amanah_hash, &terms);
    let Some(hit) = rested.hit().cloned() else { return nowhere(n::R_VERSION) };
    let Some(form) = crate::seat_desk::venue_form_of(&now, &hit.track) else { return nowhere(n::R_FINAL) };
    let unplaced = unplaced_said(&net, &eps, x, &index, &rested, &terms);
    covered.track = hit.track.clone();
    covered.in_basis = galeed_cli::v3::in_public_basis(None, &dir, &root, x.chain, &contract, &covered.code_hash);
    let body = crate::seat_desk::resignation_body(&crate::seat_desk::Resignation {
        case_id: case_id.to_string(),
        seat,
        chain_id: x.chain,
        contract: contract.clone(),
        code_hash: covered.code_hash.clone(),
        amanah: hit.entry_id.clone(),
        category: leaving.category.clone(),
        statement_md: leaving.statement_md.clone(),
        clause: leaving.clause.clone(),
        venue_form: form.to_string(),
    });
    let ledger_dir = dir.clone();
    let seat_signer = seat_key(data);
    let taken = |bytes: &[u8]| {
        let call = galeed_venue::write::Write::Resign { case_id: case, seat, entry_id: resign_word(galeed::cryptox::sha256(bytes)), entry: bytes.to_vec() };
        galeed_cli::v3::seat_trial(&net, &eps, x.chain, &contract, &sending, &call, &seat_signer)
    };
    let face = galeed_cli::v1::mint(galeed_cli::v1::Tried(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::RESIGNATION, body }, &taken));
    let minted = step_of(&face);
    if !minted.ok {
        return (minted, Step::default(), String::new(), Vec::new());
    }
    let (Some(id), Some(entry)) = (word32(&minted.entry_id), face.get(n::K_ENTRY).and_then(Value::as_str).map(galeed::hexform::decode_form).filter(|b| !b.is_empty())) else {
        return (minted, Step { ok: false, says: SHAPE.into(), entry_id: String::new() }, String::new(), Vec::new());
    };
    let call = galeed_venue::write::Write::Resign { case_id: case, seat, entry_id: resign_word(id), entry: entry.clone() };
    let tail = galeed_cli::v3::after_venue_entry(&net, &eps, x.chain, &contract, &sending, &seat_key(data), (&queue, &ledger_dir), &covered, call, &minted.entry_id, &entry, face);
    let sent_face = tail.get(n::K_SENT).cloned().unwrap_or(Value::Null);
    let (ok, landed) = entered_of(&tail);
    if landed {
        crate::placing::after_venue(data, address, &minted.entry_id, x.chain, tail.get(n::K_ANCHORED) == Some(&Value::Bool(true)));
    }
    let sent = Step { ok, says: entered_says(&tail, &sent_face, landed), entry_id: minted.entry_id.clone() };
    if landed {
        crate::exit::recheck(data, address, x);
    }
    (minted, sent, state_now(&net, &eps, x.chain, &contract, &case, seat), unplaced.into_iter().collect())
}

pub(crate) fn entered_of(tail: &Value) -> (bool, bool) {
    let ok = tail.get(n::K_OK) == Some(&Value::Bool(true));
    (ok, ok || tail.get(n::K_LANDED) == Some(&Value::Bool(true)))
}

pub(crate) fn entered_says(tail: &Value, sent_face: &Value, landed: bool) -> String {
    let tx = sent_face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default();
    match (tail.get(n::K_OK) == Some(&Value::Bool(true)), landed) {
        (true, _) => tx.to_string(),
        (false, true) => crate::lang::with_detail(n::R_QUEUE, tx),
        (false, false) => says_of(sent_face),
    }
}

pub fn account_of(w: &Wire, contract: &str, who: &str, token: &str) -> Result<(String, String), &'static str> {
    let (net, eps) = net_of(w).map_err(|_| crate::endpoints::BAD_SHAPE)?;
    galeed_venue::read::account_of(&net.wire, &eps, w.chain_id, contract, who, token).map(|x| x.value).map_err(|e| match e {
        galeed_venue::read::ReadError::Unread { reading, .. } if reading == galeed_chain::consensus::SOURCING_SINGLE => SINGLE_SOURCE,
        _ => CHAIN_UNREAD,
    })
}

pub fn accounts_ahead(w: &Wire, accounts: &[(String, String, String)]) {
    if let Ok((net, eps)) = net_of(w) {
        galeed_venue::read::accounts_together(&net.wire, &eps, w.chain_id, accounts);
    }
}

pub fn waiting_of(w: &Wire, who: &str) -> Result<bool, &'static str> {
    let (net, eps) = net_of(w).map_err(|_| crate::endpoints::BAD_SHAPE)?;
    let from = crate::key::Address::parse(who).ok_or(crate::endpoints::BAD_SHAPE)?.0;
    let latest = Value::Arr(vec![Value::Str(who.to_ascii_lowercase()), Value::Str(galeed_chain::settle::LATEST.into())]);
    let count = |params: &Value| {
        galeed_chain::settle::first_answer(&net.wire, &eps, w.chain_id, galeed_chain::settle::NONCE_METHOD, params).ok().and_then(|v| v.as_str().and_then(galeed_chain::settle::wei))
    };
    match (count(&latest), count(&galeed_chain::settle::nonce_params(&from))) {
        (Some(on_chain), Some(pending)) => Ok(pending > on_chain),
        _ => Err(CHAIN_UNREAD),
    }
}

pub fn gas_of(w: &Wire, who: &str) -> Result<u128, &'static str> {
    let (net, eps) = net_of(w).map_err(|_| crate::endpoints::BAD_SHAPE)?;
    galeed_chain::settle::balance_first(&net.wire, &eps, w.chain_id, who).map_err(|_| CHAIN_UNREAD)
}

pub fn decimal_of_word(hex: &str) -> Result<String, &'static str> {
    let w: [u8; 32] = galeed::hexform::decode_digits(hex.trim().strip_prefix("0x").unwrap_or(hex.trim()).as_bytes()).and_then(|b| b.try_into().ok()).ok_or(CHAIN_UNREAD)?;
    match galeed_venue::abi::decode_word("uint256", &w) {
        Some(Value::Str(d)) => Ok(d),
        _ => Err(CHAIN_UNREAD),
    }
}

fn covered_here(data: &Path, who: &crate::account::Signer, net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, contract: &str) -> Result<(galeed_cli::v3::Covered, Vec<crate::amanah::Version>), String> {
    covered_at(data, who.account(), net, eps, chain, contract)
}

fn covered_at(data: &Path, account: &str, net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, contract: &str) -> Result<(galeed_cli::v3::Covered, Vec<crate::amanah::Version>), String> {
    let read = crate::ledger::read(data, account);
    let versions = crate::amanah::versions(read.rows()?);
    let declared = galeed_cli::v3::declared_by(versions.iter().map(|v| (&v.body, v.track.as_str())));
    galeed_cli::v3::coverage(net, eps, chain, contract, &declared).map(|c| (c, versions)).map_err(|face| says_of(&face))
}

pub const R_COVENANT_BEHIND: &str = "covenant-behind";

#[allow(clippy::too_many_arguments)]
fn copy_behind(data: &Path, who: &crate::account::Signer, net: &Net, eps: &galeed_chain::endpoints::Endpoints, line: &Line, chain: u64, contract: &str, says: &str) -> Option<String> {
    if !says.starts_with(n::R_NOT_DECLARED) {
        return None;
    }
    let account = who.account();
    let read = crate::ledger::read(data, account);
    let rows = read.rows().ok()?;
    let w = match line {
        Line::Wire(w) => (*w).clone(),
        Line::Flags(_) => crate::endpoints::read_line(data, account, chain),
    };
    crate::guild::memberships(&crate::amanah::following(&crate::amanah::versions(rows), rows)).into_iter().find_map(|m| {
        let now = read_guild(&guild_wire(data, account, &m.pointer, &w), &m.pointer);
        let behind = crate::guild::follow_state(Some(&now), Some(&m), who.key(), |_| true) == crate::guild::FollowState::Behind;
        let g = now.ok().filter(|_| behind)?;
        let body = crate::guild::copy_body(&m.pointer, g.version, g.text_md, g.venues, g.quotes, chain, 0);
        galeed_cli::v3::coverage(net, eps, chain, contract, &galeed_cli::v3::declared_by([(&body, m.pointer.as_str())])).ok().map(|_| m.pointer.clone())
    })
}

pub const R_NOTHING_CLAIMABLE: &str = "wallet.nothing-claimable";

pub fn record_keys_here(data: &Path, account: &str) -> Vec<String> {
    galeed_store::places::ledger_dir(data, account).and_then(|d| galeed_store::local::pile(&d).ok()).map(|p| galeed_cli::ledger::family_of(&p.items)).unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn register_target(data: &Path, who: &crate::account::Signer, net: &Net, eps: &galeed_chain::endpoints::Endpoints, w: &Wire, contract: &str, holder: &str, earned: bool) -> Result<payout::Target, String> {
    let held_here = holder != crate::amanah::canon_addr(who.account()) && crate::ledger::read(data, holder).rows().is_ok();
    let src = payout::Sources::open(data, who.account(), net, eps, w.chain_id, &w.registry)?;
    let src = if held_here { src.beside(holder)? } else { src };
    Ok(src.target(contract, holder, earned))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Went {
    pub declared: Option<Value>,
    pub paid_to: String,
    pub paid: Option<Value>,
    pub earlier: bool,
}

pub fn account_call(data: &Path, who: &crate::account::Signer, line: &Line, chain: u64, contract: &str, what: &str, withdraw: bool, holder: &str) -> Step {
    account_call_declared(data, who, line, chain, contract, what, withdraw, holder).0
}

#[allow(clippy::too_many_arguments)]
pub fn account_call_declared(data: &Path, who: &crate::account::Signer, line: &Line, chain: u64, contract: &str, what: &str, withdraw: bool, holder: &str) -> (Step, Went) {
    let mut went = Went::default();
    let step = account_call_on(data, who, line, chain, contract, what, withdraw, holder, &mut went);
    (step, went)
}

#[allow(clippy::too_many_arguments)]
fn account_call_on(data: &Path, who: &crate::account::Signer, line: &Line, chain: u64, contract: &str, what: &str, withdraw: bool, holder: &str, went: &mut Went) -> Step {
    let bad = |says: String| Step { ok: false, says, entry_id: String::new() };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    let (contract, what) = (crate::amanah::canon_addr(contract), crate::amanah::canon_addr(what));
    let (Some(_), Some(what_bytes)) = (word20(&contract), word20(&what)) else { return bad(SHAPE.to_string()) };
    let holder = if holder.trim().is_empty() { who.key().to_ascii_lowercase() } else { crate::amanah::canon_addr(holder) };
    let Some(holder_bytes) = word20(&holder) else { return bad(SHAPE.to_string()) };
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let held_here = holder != crate::amanah::canon_addr(who.account()) && crate::ledger::read(data, &holder).rows().is_ok();
    if let Err(says) = covered_here(data, who, &net, &eps, chain, &contract) {
        if !held_here || covered_at(data, &holder, &net, &eps, chain, &contract).is_err() {
            return bad(says);
        }
    }
    if let Err(f) = galeed_cli::v3::book_gate(&net, &eps, chain, &contract) {
        return bad(says_of(&f));
    }
    let current = match galeed_cli::v4::current_of(&net, &eps, chain, &holder) {
        Ok(c) => c,
        Err(f) => return bad(says_of(&f)),
    };
    let key = if current.eq_ignore_ascii_case(&galeed::hexform::encode(&key.address())) {
        key
    } else {
        match seat_key(data)(&current) {
            Some(k) => k,
            None => return bad(crate::lang::with_detail(R_HOLDER_NOT_HERE, &current)),
        }
    };
    let signer = galeed::hexform::encode(&key.address());
    let token = if withdraw { what.clone() } else { galeed::hexform::encode(&[0u8; 20]) };
    let (payout, claimable) = match galeed_venue::read::account_of(&net.wire, &eps, chain, &contract, &holder, &token) {
        Ok(acc) => (acc.value.0, acc.value.1),
        Err(e) => return bad(says_of(&e.face())),
    };
    let target = |line: &Line| -> Result<Option<payout::Goes>, String> {
        let w = match line {
            Line::Wire(w) => (*w).clone(),
            Line::Flags(_) => crate::endpoints::unset(chain).with_registry(&crate::endpoints::registry_read(data, who.account()).ok().flatten().map(|(_, r)| r).unwrap_or_default()),
        };
        goes_to(register_target(data, who, &net, &eps, &w, &contract, &holder, withdraw)?)
    };
    let kept = covered::wallet_of(data, who.account());
    let call = if withdraw {
        if claimable.trim_start_matches("0x").trim_start_matches('0').is_empty() {
            return bad(R_NOTHING_CLAIMABLE.to_string());
        }
        let to = if galeed_cli::v3::already_registered(&payout) {
            None
        } else {
            match target(line) {
                Ok(t) => t,
                Err(says) => return bad(says),
            }
        };
        let settled = to.map(|g| settle_to(&net, &eps, chain, &key, &g, &kept, None)).transpose();
        let settled = match settled {
            Ok(s) => s,
            Err(says) => return bad(says),
        };
        let was = payout;
        let payout = match withdraw_payout(data, who, &was, &signer, settled.as_ref().map(|s| s.at.as_str())) {
            Ok(p) => p,
            Err(says) => return bad(says),
        };
        went.paid_to = if payout == [0u8; 20] { was.to_ascii_lowercase() } else { galeed::hexform::encode(&payout) };
        went.declared = settled.map(|s| s.face);
        galeed_venue::write::Account::Withdraw { token: what_bytes, key: holder_bytes, payout }
    } else {
        if let Err(says) = crate::actions::payout_gate(&what, &signer) {
            return bad(says);
        }
        if galeed_cli::v3::already_registered(&payout) {
            return bad(n::D_ALREADY_REGISTERED.to_string());
        }
        match target(line).and_then(|t| t.map(|g| settle_to(&net, &eps, chain, &key, &g, &kept, Some(&what))).transpose()) {
            Ok(s) => went.declared = s.map(|s| s.face),
            Err(says) => return bad(says),
        }
        galeed_venue::write::Account::SetPayout { key: holder_bytes, payout: what_bytes }
    };
    let (face, receipt) = galeed_cli::v3::account_write(&net, &eps, chain, &key, &contract, &call);
    let ok = face.get(n::K_OK) == Some(&Value::Bool(true));
    went.earlier = ok && withdraw && face.get(n::K_EARLIER) == Some(&Value::Bool(true));
    went.paid = receipt.filter(|_| ok && withdraw).map(|r| settling::paid_face(&r, &went.paid_to, &token));
    Step { ok, says: if ok { face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string() } else { says_of(&face) }, entry_id: String::new() }
}

fn goes_to(t: payout::Target) -> Result<Option<payout::Goes>, String> {
    use payout::Target;
    match t {
        Target::Own => Ok(None),
        Target::Declared(g) => Ok(Some(*g)),
        Target::Undetermined(why) => Err(if why.starts_with(n::R_PAYOUT_UNDETERMINED) { why } else { crate::lang::with_detail(n::R_PAYOUT_UNDETERMINED, why) }),
        Target::Mixed(a, b) => Err(payout::mixed_said(&a, &b)),
    }
}


struct Settled {
    at: String,
    face: Value,
}

fn settle_to(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, key: &Privkey, g: &payout::Goes, wallet: &str, asked: Option<&str>) -> Result<Settled, String> {
    use galeed_payout::law::Destination;
    let signer = galeed::hexform::encode(&key.address());
    let same = |at: &str| if asked.is_none_or(|a| a.eq_ignore_ascii_case(at)) { Ok(()) } else { Err(crate::lang::with_detail(n::R_PAYOUT_DECLARED, g.cover.named().0)) };
    match &g.to {
        Destination::Address(a) => {
            crate::actions::payout_gate(a, &signer)?;
            same(a)?;
            Ok(Settled { at: a.clone(), face: payout::declared_face(g, None, None, None) })
        }
        Destination::Table(rows) => {
            let terms = payout::terms_with(rows, wallet).ok_or_else(|| n::R_NO_PAYOUT.to_string())?;
            let (rest, at) = (galeed::hexform::encode(&terms.rest()), galeed::hexform::encode(&terms.instance()));
            crate::actions::payout_gate(&rest, &signer)?;
            same(&at)?;
            let opened = payout::opened(net, eps, chain, key, &terms)?;
            Ok(Settled { face: payout::declared_face(g, Some(&rest), Some(&at), opened.as_deref()), at })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatCall {
    Accept,
    Auto,
    Advance,
}

pub fn seat_call(data: &Path, who: &crate::account::Signer, line: &Line, chain: u64, contract: &str, case_id: &str, seat: u64, how: SeatCall) -> (Step, String) {
    let advance = how == SeatCall::Advance;
    let bad = |says: String| (Step { ok: false, says, entry_id: String::new() }, String::new());
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    let (Some(case), Some(_)) = (word32(case_id), word20(contract)) else { return bad(SHAPE.to_string()) };
    let contract = crate::amanah::canon_addr(contract);
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    if let Ok((head, _)) = galeed_chain::consensus::head_block(&net.wire, &eps, chain) {
        let mut asks = vec![
            galeed_venue::deployment::code_ask(&contract, head),
            galeed_chain::chaintime::latest_ask(),
            (galeed_chain::settle::BLOCK_METHOD.to_string(), galeed::json::Value::Arr(vec![galeed_chain::consensus::block_tag(head), galeed::json::Value::Bool(false)])),
        ];
        if !advance {
            asks.push(galeed_venue::read::seat_ask(&contract, &case, seat, head));
        }
        net.ask_layer(&eps, chain, &asks);
    }
    let (covered, versions) = match covered_here(data, who, &net, &eps, chain, &contract) {
        Ok(x) => x,
        Err(says) => return bad(copy_behind(data, who, &net, &eps, line, chain, &contract, &says).map_or(says, |pointer| crate::lang::with_detail(R_COVENANT_BEHIND, pointer))),
    };
    if !advance {
        let read = match galeed_venue::read::seat_of(&net.wire, &eps, chain, &contract, &case, seat) {
            Ok(x) => x.value,
            Err(e) => return bad(says_of(&e.face())),
        };
        let face = read.face();
        let token = crate::watch::Seat::of(&read, case_id).token;
        let window_end = match face.get(galeed_venue::seat::field::WINDOW_END) {
            Some(Value::Int(e)) => *e,
            _ => 0,
        };
        if window_end != 0 {
            match galeed_cli::v3::accept_clock(&net, &eps, chain) {
                Ok((now, _)) if galeed_venue::seat::past_window(window_end, now) => return bad(n::D_PAST_WINDOW.to_string()),
                Ok((now, i)) if galeed_cli::v3::lands_late(window_end, now, i.secs) => return bad(crate::lang::with_detail(n::D_LANDS_LATE, interval_said(&i))),
                Ok(_) => {}
                Err(face) => return bad(says_of(&face)),
            }
        }
        let standard = covered.item == n::ITEM_STANDARD;
        let word = face.get(galeed_venue::seat::field::AMANAH_HASH).and_then(Value::as_str).unwrap_or_default();
        let registry = match line {
            Line::Wire(w) => w.registry.clone(),
            Line::Flags(_) => crate::endpoints::registry_read(data, who.account()).ok().flatten().map(|(_, r)| r).unwrap_or_default(),
        };
        let index = crate::resolve::index(&versions, &Default::default(), &|_| None);
        let at = AtSeat { chain, at: &contract, code_hash: &covered.code_hash, standard, case_id, seat, face: &read };
        let mut pools = Vec::new();
        let resolved = weighed_at(&net, &eps, &at, &Binding { index: &index, body: &Value::Null, quotes: &[], registry: Some(&registry) }, None, &mut pools).0;
        let covenant = |pointer: &str| match pools.iter().find(|(p, _)| p == pointer) {
            Some((_, quotes)) => quotes.clone(),
            None => galeed_cli::v7::Pool::read(&net, &eps, chain, &registry, pointer).map(|p| p.quotes).map_err(|f| says_of(&f)),
        };
        let quote_hash = read.quote_hash.clone();
        let terms = crate::resolve::Terms { quote_hash: &quote_hash, token: &token, chain, contract: &contract, code_hash: &covered.code_hash };
        let quoted = match crate::offers::frozen_material(&versions, word, &terms, &covenant) {
            Ok(Some((body, quotes))) => crate::offers::frozen_quotes_token(&body, &quotes, chain, &contract, &covered.code_hash, standard, &token),
            Ok(None) => false,
            Err(says) => return bad(says),
        };
        if !quoted {
            return bad(crate::offers::SAYS_NO_QUOTE.to_string());
        }
        if resolved.apart() {
            return bad(crate::offers::SAYS_QUOTE_APART.to_string());
        }
        if how == SeatCall::Auto {
            let locked = resolved.locked();
            let form = match locked {
                galeed_cli::v3::Locked::NoQuote => match galeed_venue::read::type_strings(&net.wire, &eps, chain, &contract) {
                    Ok(t) => Some(t.value.0),
                    Err(e) => return bad(says_of(&e.face())),
                },
                _ => None,
            };
            if let Some(why) = crate::offers::not_own(locked, form.as_deref()) {
                return bad(why.to_string());
            }
        }
    }
    let call = if advance { galeed_venue::write::Write::Advance { case_id: case, seat } } else { galeed_venue::write::Write::Accept { case_id: case, seat } };
    send_write_on(&key, line, chain, &contract, &call, &seat_key(data))
}

#[allow(clippy::too_many_arguments)]
pub fn declared_cell(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, contract: &str, decl: &galeed_venue::read::ViewDecl, case: &[u8; 32], seat: u64, at: usize) -> Option<String> {
    let got = galeed_venue::read::declared_view(&net.wire, eps, chain_id, contract, decl, case, seat).ok()?;
    match got.value.get(galeed_venue::read::view_key::VALUES) {
        Some(Value::Arr(cells)) => cells.get(at).and_then(|c| c.get(galeed_venue::read::view_key::VALUE)).and_then(Value::as_str).filter(|c| galeed_cli::v7::amount_word(c).is_some()).map(str::to_string),
        _ => None,
    }
}

pub fn guild_wire(data: &Path, addr: &str, pointer: &str, w: &Wire) -> Wire {
    let set = crate::endpoints::home_chains(data, addr).unwrap_or_default();
    match galeed_roster::pointer(pointer) {
        Some((c, _)) if c != w.chain_id && set.contains(&c) => crate::endpoints::read_line(data, addr, c),
        _ => w.clone(),
    }
}

pub fn read_guild(w: &Wire, pointer: &str) -> Result<galeed_cli::v4::GuildRead, String> {
    read_guild_logs(w, pointer).map(|(g, _)| g)
}

pub fn read_guild_logs(w: &Wire, pointer: &str) -> Result<(galeed_cli::v4::GuildRead, galeed_roster::Logs), String> {
    read_guild_seen(w, pointer).map_err(|m| m.says)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuildMiss {
    Pointer,
    NoRoster,
    NoCovenant,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildUnread {
    pub miss: GuildMiss,
    pub says: String,
}

pub fn guild_miss(face: &Value) -> GuildMiss {
    use galeed_cli::codes::Reason;
    let member = |k: &str| face.get(k).and_then(Value::as_str);
    let reason = member(n::K_REASON);
    if reason == Some(Reason::RosterUnresolved.as_str()) {
        return match member(n::K_ERROR) {
            None => GuildMiss::Pointer,
            Some(e) if e == galeed_roster::PointerResult::E_POINTER_CHAIN || e == galeed_roster::PointerResult::E_POINTER => GuildMiss::Pointer,
            Some(e) if e == galeed_roster::Refusal::NoDocument.name() => GuildMiss::NoRoster,
            Some(_) => GuildMiss::Other,
        };
    }
    if reason == Some(Reason::NoCovenant.as_str()) && member(n::K_TOKEN).is_none() {
        return GuildMiss::NoCovenant;
    }
    GuildMiss::Other
}

pub fn read_guild_seen(w: &Wire, pointer: &str) -> Result<(galeed_cli::v4::GuildRead, galeed_roster::Logs), GuildUnread> {
    let (net, eps) = net_of(w).map_err(|says| GuildUnread { miss: GuildMiss::Other, says })?;
    galeed_cli::v4::read_guild_logs(&net, &eps, w.chain_id, &w.registry, pointer, 0).map_err(|face| GuildUnread { miss: guild_miss(&face), says: says_of(&face) })
}

pub fn join_guild_on(data: &Path, who: &crate::account::Signer, w: &Wire, pointer: &str) -> (Step, Step, Option<Value>) {
    let (minted, anchored, _, doc) = join_guild_anchors(data, who, w, pointer);
    (minted, anchored, doc)
}

pub fn join_guild_anchors(data: &Path, who: &crate::account::Signer, w: &Wire, pointer: &str) -> (Step, Step, Vec<Value>, Option<Value>) {
    let (minted, anchored, anchors) = join_guild_steps(data, who, w, pointer);
    let doc = (minted.ok && anchored.ok && minted.says != n::K_CURRENT).then(|| doc_after_join(data, who, w, pointer)).flatten();
    (minted, anchored, anchors, doc)
}

pub const K_OWED_ON: &str = "owedOn";

pub fn join_doc_owed(doc: &[u8]) -> Option<(Vec<u64>, String)> {
    let face = json::read_open(doc)?;
    let owed: Vec<(u64, String)> = match face.get(K_OWED_ON) {
        Some(Value::Arr(a)) => a.iter().filter_map(|r| Some((match r.get(n::K_CHAIN)? { Value::Int(c) => *c, _ => return None }, r.get(n::K_WHY).and_then(Value::as_str).unwrap_or_default().to_string()))).collect(),
        _ => Vec::new(),
    };
    let first = owed.first().map(|(_, w)| w.clone()).or_else(|| (face.get(n::K_OK) == Some(&Value::Bool(false))).then(|| face.get(K_SAYS).and_then(Value::as_str).unwrap_or_default().to_string()))?;
    Some((owed.iter().map(|(c, _)| *c).collect(), first))
}

pub fn doc_join_chains(data: &Path, account: &str, chain: u64) -> Option<Vec<u64>> {
    let entries: Vec<Vec<u8>> = crate::ledger::read(data, account).rows().ok()?.iter().map(|r| r.bytes.clone()).collect();
    if galeed_cli::v3::latest_personal(&entries).is_some() {
        return None;
    }
    let mut set = crate::endpoints::home_chains(data, account).unwrap_or_default();
    if !set.contains(&chain) {
        set.insert(0, chain);
    }
    Some(set)
}

fn doc_after_join(data: &Path, who: &crate::account::Signer, w: &Wire, pointer: &str) -> Option<Value> {
    let account = who.account();
    let set = doc_join_chains(data, account, w.chain_id)?;
    let entries: Vec<Vec<u8>> = crate::ledger::read(data, account).rows().ok()?.iter().map(|r| r.bytes.clone()).collect();
    let entry = galeed_cli::v3::doc_entry(&entries, galeed_cli::v3::DocPick::Joined(pointer)).ok()?;
    let face = |ok: bool, says: String, owed: Vec<(u64, String)>| {
        let owed = Value::Arr(owed.into_iter().map(|(c, why)| Value::Obj(vec![(n::K_CHAIN.to_string(), Value::Int(c)), (n::K_WHY.to_string(), Value::Str(why))])).collect());
        Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(ok)), (K_OWED_ON.to_string(), owed), (K_SAYS.to_string(), Value::Str(says))])
    };
    let Some((root, dir)) = ledger_at(data, account) else { return Some(face(false, "no-key".into(), set.iter().map(|c| (*c, "no-key".to_string())).collect())) };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return Some(face(false, r.name(), set.iter().map(|c| (*c, r.name())).collect())),
    };
    let first = republish_doc_as(data, account, &key, &root, &dir, w, Some(&entry));
    if !first.ok {
        return Some(face(false, first.says.clone(), set.iter().map(|c| (*c, first.says.clone())).collect()));
    }
    let Some(doc) = crate::align::doc_bytes(data, account) else { return Some(face(true, first.says, Vec::new())) };
    let mut owed = Vec::new();
    for c in set.iter().filter(|c| **c != w.chain_id) {
        let step = match crate::endpoints::chain_line(data, account, *c) {
            Some(line) => register(data, account, &key, &line, &doc),
            None => Step { ok: false, says: crate::align::R_NO_NODE.to_string(), entry_id: String::new() },
        };
        if !step.ok {
            owed.push((*c, step.says));
        }
    }
    Some(face(true, first.says, owed))
}

fn join_guild_steps(data: &Path, who: &crate::account::Signer, w: &Wire, pointer: &str) -> (Step, Step, Vec<Value>) {
    let address = who.account();
    let nowhere = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: String::new() }, Step::default(), Vec::new());
    let Some((root, dir)) = ledger_at(data, address) else { return nowhere("no-key") };
    let (minting, anchoring) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return nowhere(&r.name()),
    };
    let mut w = w.clone();
    if w.registry.trim().is_empty() {
        w.registry = match crate::endpoints::registry_read(data, address) {
            Ok(r) => r.map(|(_, a)| a).unwrap_or_default(),
            Err(e) => return nowhere(&e),
        };
    }
    if let Ok((net, eps)) = net_of(&w) {
        let mut codes: Vec<String> = galeed_cli::chain::book_at(w.chain_id).map(|(b, _)| b.to_ascii_lowercase()).into_iter().collect();
        codes.push(w.registry.trim().to_ascii_lowercase());
        galeed_venue::deployment::codes_ahead(&net.wire, &eps, w.chain_id, &codes);
    }
    let guild = match read_guild(&guild_wire(data, address, pointer, &w), pointer) {
        Ok(g) => g,
        Err(why) => return nowhere(&why),
    };
    let read = crate::ledger::read(data, address);
    let rows = match read.rows() {
        Ok(rows) => rows,
        Err(why) => return nowhere(&why),
    };
    let mine = crate::guild::memberships(&crate::amanah::following(&crate::amanah::versions(rows), rows)).into_iter().find(|m| m.pointer == pointer);
    let proven = |id: &str| rows.iter().any(|r| r.entry_id.eq_ignore_ascii_case(id) && r.proven);
    match crate::guild::follow_state(Some(&Ok(guild.clone())), mine.as_ref(), who.key(), proven) {
        crate::guild::FollowState::NotListed => return nowhere(n::R_NOT_LISTED),
        crate::guild::FollowState::Current => {
            let current = Step { ok: true, says: n::K_CURRENT.to_string(), entry_id: mine.map(|m| m.entry_id).unwrap_or_default() };
            return (current.clone(), current, Vec::new());
        }
        crate::guild::FollowState::Minted => {
            let id = mine.map(|m| m.entry_id).unwrap_or_default();
            let unminted = || Step { ok: false, says: n::K_CURRENT.to_string(), entry_id: String::new() };
            return mint_and_anchor(data, address, &anchoring, &w, &|r| r.entry_id.eq_ignore_ascii_case(&id), unminted);
        }
        crate::guild::FollowState::Behind | crate::guild::FollowState::Unread(_) => {}
    }
    let (net, eps) = match net_of(&w) {
        Ok(x) => x,
        Err(e) => return nowhere(&e),
    };
    let (Some(registry), Some(want)) = (word20(&w.registry), word32(&registry_code_hash())) else { return nowhere(SHAPE) };
    if let Some(face) = galeed_cli::v3::registry_confirmed(&net, &eps, w.chain_id, &registry, &want) {
        return nowhere(&says_of(&face));
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let Some(head) = net
        .read_value(&eps, w.chain_id, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)
        .ok()
        .and_then(|v| v.as_str().and_then(galeed_chain::chaintime::hex_quantity))
    else {
        return nowhere(CHAIN_UNREAD);
    };
    let body = crate::guild::copy_body(pointer, guild.version, guild.text_md.clone(), guild.venues.clone(), guild.quotes.clone(), w.chain_id, head);
    let mint = || step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::AMANAH, body }));
    mint_and_anchor(data, address, &anchoring, &w, &|_| false, mint)
}

pub fn anchor_txs(anchors: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tx in anchors.iter().filter_map(|a| a.get(n::K_JUDGMENT)?.get("tx")?.as_str()) {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(tx)) {
            out.push(tx.to_string());
        }
    }
    out
}


pub fn leave_guild(data: &Path, who: &crate::account::Signer, w: &Wire, pointer: &str, note_md: &str) -> (Step, Step) {
    let address = who.account();
    let nowhere = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: String::new() }, Step::default());
    if galeed_roster::pointer(pointer).is_none() {
        return nowhere(n::R_ROSTER_UNRESOLVED);
    }
    let Some((root, dir)) = ledger_at(data, address) else { return nowhere("no-key") };
    let (minting, anchoring) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return nowhere(&r.name()),
    };
    let body = galeed_cli::v7::leave_body(note_md.to_string(), pointer);
    let same = |r: &crate::ledger::Row| same_body(r, galeed::body::ANNOTATION, &body);
    let mint = || step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::ANNOTATION, body: body.clone() }));
    let (minted, anchored, _) = mint_and_anchor(data, address, &anchoring, w, &same, mint);
    (minted, anchored)
}


pub fn sign_note(data: &Path, who: &crate::account::Signer, d: &crate::dispatching::Draft, issued: u64, w: &crate::exit::Wire<'_>) -> Step {
    let address = who.account();
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let local = || if word32(&d.case_id).is_some() && word20(&d.verifier).is_some() { Ok(()) } else { Err(Refusal::named(SHAPE.into())) };
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::SignNote, w, &local) {
        return bad(&r.name());
    }
    if let Err(r) = local() {
        return bad(&r.name());
    }
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(&r.name()),
    };
    let members = crate::dispatching::note_members(d, who.key(), issued);
    let case = members.iter().find(|(k, _)| *k == n::D_CASE).map(|(_, v)| v.clone()).unwrap_or(Value::Null);
    let own = match crate::ledger::seat_lineage(data, address, who.key()) {
        Ok(k) => k,
        Err(why) => return bad(&why),
    };
    let there = d.chain_id != 0 && d.chain_id != w.chain;
    let named = |why: &str| if there { crate::lang::with_detail(why, format!("{}={}", n::K_CHAIN, d.chain_id)) } else { why.to_string() };
    let line = if there { crate::endpoints::chain_line(data, address, d.chain_id) } else { None };
    let (opened, registry) = match &line {
        Some(l) => (net_of(l), l.registry.as_str()),
        None if there => return bad(&named(crate::endpoints::R_NO_NODES)),
        None => (w.line.open(w.chain), w.registry),
    };
    let net = match opened {
        Ok((net, _)) => net,
        Err(e) => return bad(&e),
    };
    match galeed_cli::papers::note_conflict(&net, &case, &d.verifier, &own, registry) {
        Ok(Ok(None)) => {}
        Ok(Ok(Some(c))) => return bad(&crate::lang::with_detail(R_NOTE_CONFLICT, c.name())),
        Ok(Err(face)) if there => return bad(&named(&why_of(&face))),
        Ok(Err(face)) => return bad(&says_of(&face)),
        Err(m) => return bad(&m.text()),
    }
    let bytes = match galeed_cli::papers::sign_doc(galeed_papers::doc::Kind::Note, &key, galeed::literals::SEAT_JUDGE, members) {
        Ok(b) => b,
        Err(face) => return bad(&says_of(&face)),
    };
    let id = match galeed_papers::doc::check(galeed_papers::doc::Kind::Note, &bytes) {
        Ok(id) => galeed::hexform::encode(&id),
        Err(r) => return bad(&galeed_papers::face::rejected(&r).get(n::K_TOKEN).and_then(Value::as_str).unwrap_or("note").to_string()),
    };
    match galeed_cli::papers::keep_note(data, address, &bytes) {
        Ok(_) => Step { ok: true, says: String::new(), entry_id: id },
        Err(galeed_cli::papers::KeepFault::NoPlace) => bad("no-key"),
        Err(galeed_cli::papers::KeepFault::Store(_)) => bad("io"),
    }
}

pub fn mint_dispatch(data: &Path, who: &crate::account::Signer, note_hash: &str) -> Step {
    let address = who.account();
    let refused = |says: String| Step { ok: false, says, entry_id: String::new() };
    let Some((root, dir)) = ledger_at(data, address) else { return refused("no-key".into()) };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return refused(r.name()),
    };
    let Some(note) = crate::dossier::note_bytes(data, address, note_hash) else { return refused(crate::kept::UNREADABLE.into()) };
    let body = match galeed_cli::papers::dispatch_body(&note) {
        Ok(b) => b,
        Err(face) => return refused(says_of(&face)),
    };
    step_of(&galeed_cli::v1::dispatch_mint(key, root, dir, body))
}

pub fn rotate_refusal(reason: &str, statement: &str) -> Option<&'static str> {
    if !galeed_cli::v3::succession_reason_in_set(reason) {
        return Some(n::R_SUCCEED_REASON);
    }
    statement.trim().is_empty().then_some(n::R_SUCCEED_STATEMENT)
}

pub const ROTATE_STEPS: [crate::lang::Key; 5] = [crate::lang::Key::RotateStepCheck, crate::lang::Key::RotateStepEntry, crate::lang::Key::RotateStepAnchor, crate::lang::Key::RotateStepBook, crate::lang::Key::RotateStepJudgeDoc];

pub const GUILD_STEPS: [crate::lang::Key; 5] = [crate::lang::Key::RotateStepCheck, crate::lang::Key::RotateStepBook, crate::lang::Key::RotateStepGuildRepublish, crate::lang::Key::RotateStepGuildCard, crate::lang::Key::RotateStepGuildCovenant];
pub const VERIFIER_STEPS: [crate::lang::Key; 3] = [crate::lang::Key::RotateStepCheck, crate::lang::Key::RotateStepBook, crate::lang::Key::RotateStepVerifierList];

pub const R_POOL_NO_REGISTRY: &str = "pool-no-registry";

pub fn write_succession(data: &Path, who: &crate::account::Signer, to: &str, reason: &str, statement: &str, w: &Wire, now: u64) -> Step {
    let refused = |says: String| Step { ok: false, says, entry_id: String::new() };
    if let Some(why) = rotate_refusal(reason, statement) {
        return refused(why.into());
    }
    let address = who.account();
    let Some((root, dir)) = ledger_at(data, address) else { return refused("no-key".into()) };
    let key = match handing_key(data, who) {
        Ok(k) => k,
        Err(r) => return refused(r.name()),
    };
    let from = galeed::hexform::encode(&key.address());
    let to = to.trim().to_ascii_lowercase();
    if galeed_cli::succession::to_itself(&from, &to) {
        return refused(crate::tenure::R_CYCLE.into());
    }
    keep_landed_kits(data, address);
    let net = net_of(w).ok();
    let chain = net.as_ref().filter(|_| !w.registry.trim().is_empty()).map(|(n, _)| (n, w.chain_id, w.registry.as_str()));
    match galeed_cli::succession::to_check(&dir, &root, &from, &to, Some(data), chain, None) {
        Ok(None) => {}
        Ok(Some(stop)) => return refused(says_of(stop.face())),
        Err(m) => return refused(m.text()),
    }
    let body = Value::Obj(vec![
        (n::B_EFFECTIVE.to_string(), Value::Int(now)),
        (n::B_KIND.to_string(), Value::Str(reason.to_string())),
        (n::B_STATEMENT_MD.to_string(), Value::Str(statement.to_string())),
        (n::B_TO.to_string(), Value::Str(to)),
    ]);
    step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::SUCCESSION, body }))
}

#[allow(clippy::too_many_arguments)]
pub fn rotate_judge(data: &Path, who: &crate::account::Signer, new: &crate::moves::NewKey, reason: &str, statement: &str, w: &Wire, now: u64, steps: Option<&crate::work::Steps>) -> (Step, Option<Value>) {
    let step = |n: u8| if let Some(s) = steps { s.at(n) };
    step(0);
    let address = who.account();
    let refused = |says: String| (Step { ok: false, says, entry_id: String::new() }, None);
    if let Some(why) = rotate_refusal(reason, statement) {
        return refused(why.into());
    }
    let Some((root, dir)) = ledger_at(data, address) else { return refused("no-key".into()) };
    let key = match handing_key(data, who) {
        Ok(k) => k,
        Err(r) => return refused(r.name()),
    };
    let from = galeed::hexform::encode(&key.address());
    if new.address().is_some_and(|a| galeed_cli::succession::to_itself(&from, &a)) {
        return refused(crate::tenure::R_CYCLE.into());
    }
    if let Err(face) = crate::moves::own(new, galeed::literals::SEAT_JUDGE) {
        return refused(says_of(&face));
    }
    let taker = match crate::moves::ready(data, new, w.chain_id) {
        Ok(t) => t,
        Err(why) => return refused(why),
    };
    let to = taker.to();
    if galeed_cli::succession::to_itself(&from, &to) {
        return refused(crate::tenure::R_CYCLE.into());
    }
    let (net, eps) = match net_of(w) {
        Ok(x) => x,
        Err(e) => return refused(e),
    };
    let read = crate::ledger::read(data, address);
    let rows = match read.rows() {
        Ok(r) => r,
        Err(why) => return refused(why),
    };
    let carried = rows.iter().find(|r| r.kind == galeed::body::SUCCESSION && succession_names(&r.bytes, &from, &to));
    let landed = match galeed_cli::v4::landed(&net, &eps, w.chain_id, &from, &to) {
        Ok(l) => l,
        Err(face) => return unread_chain(face, key, root, dir, reason, statement, &to, now),
    };
    if !landed {
        let registry_text = if w.registry.trim().is_empty() {
            match crate::endpoints::registry_read(data, address) {
                Ok(r) => r.map(|(_, a)| a).unwrap_or_default(),
                Err(e) => return refused(e),
            }
        } else {
            w.registry.clone()
        };
        keep_landed_kits(data, address);
        let stop = galeed_cli::succession::to_check(&dir, &root, &from, &to, Some(data), Some((&net, w.chain_id, &crate::amanah::canon_addr(&registry_text))), carried.map(|r| r.entry_id.as_str()));
        match stop {
            Ok(None) => {}
            Ok(Some(galeed_cli::succession::Stop::Book(face))) if carried.is_none() => return unread_chain(face, key, root, dir, reason, statement, &to, now),
            Ok(Some(stop)) => return refused(says_of(stop.face())),
            Err(m) => return refused(m.text()),
        }
    }
    step(1);
    let minted = match carried {
        Some(r) => Step { ok: true, says: String::new(), entry_id: r.entry_id.clone() },
        None if landed => Step { ok: true, says: String::new(), entry_id: String::new() },
        None => {
            let body = Value::Obj(vec![
                (n::B_EFFECTIVE.to_string(), Value::Int(now)),
                (n::B_KIND.to_string(), Value::Str(reason.to_string())),
                (n::B_STATEMENT_MD.to_string(), Value::Str(statement.to_string())),
                (n::B_TO.to_string(), Value::Str(to.clone())),
            ]);
            let minting = match handing_key(data, who) {
                Ok(k) => k,
                Err(r) => return refused(r.name()),
            };
            let m = step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root: root.clone(), dir: dir.clone(), entry_type: galeed::body::SUCCESSION, body }));
            if !m.ok {
                return (m, None);
            }
            m
        }
    };
    let kept = rows.iter().any(|r| r.entry_id.eq_ignore_ascii_case(&minted.entry_id) && r.proven);
    step(2);
    if !landed && !kept && !minted.entry_id.is_empty() {
        let (anchored, _) = anchor(data, address, &key, w, &minted.entry_id);
        if !anchored.ok {
            return (minted, Some(galeed::answer::refused(&anchored.says, vec![])));
        }
    }
    step(3);
    let mut face = galeed_cli::v4::move_record(&net, &eps, w.chain_id, &from, Some(&key), &taker.taker());
    if crate::moves::landed(&face) {
        let carried = crate::moves::carry_on(data, address, w.chain_id, &from, &key, &taker.taker());
        let carried = succession_on_each(data, address, &key, &minted.entry_id, carried);
        if let Err(why) = crate::moves::keep_carry(data, address, &from, &to, &carried) {
            face = galeed_cli::cmd::with(face, galeed::answer::REFUSED, Value::Str(why));
        }
        face = crate::moves::carried_face(face, &carried);
        let held = match new {
            crate::moves::NewKey::Held(s) => Some(s),
            crate::moves::NewKey::Request(_) | crate::moves::NewKey::Declared(_) => None,
        };
        let swept = held.is_some().then(|| crate::moves::swept_said(crate::moves::sweep_on_move(data, &root, &Line::Wire(w), w.chain_id, &key, &to)));
        step(4);
        face = galeed_cli::cmd::with(face, K_AFTER, after_judge_move(data, address, (&from, &to), held, (&root, &dir), w, now));
        if let Some(swept) = swept {
            face = galeed_cli::cmd::with(face, crate::moves::K_SWEPT, swept);
        }
    }
    crate::desk_trace::mark(galeed::marks::Feature::V3);
    (minted, Some(face))
}

fn succession_on_each(data: &Path, address: &str, key: &Privkey, entry_id: &str, carried: Vec<(u64, crate::moves::Carried)>) -> Vec<(u64, crate::moves::Carried)> {
    use crate::moves::Carried;
    if entry_id.is_empty() {
        return carried;
    }
    let anchored = |c: u64| match crate::endpoints::chain_line(data, address, c) {
        Some(w) => anchor_pressed(data, address, key, &w, entry_id, true).0,
        None => Step { ok: false, says: crate::endpoints::R_NO_NODES.to_string(), entry_id: String::new() },
    };
    carried
        .into_iter()
        .map(|(c, state)| {
            let step = anchored(c);
            (c, if step.ok || matches!(state, Carried::Owed(_)) { state } else { Carried::Owed(step.says) })
        })
        .collect()
}


fn succession_names(bytes: &[u8], from: &str, to: &str) -> bool {
    galeed::entry::check(bytes).ok().is_some_and(|e| e.author.eq_ignore_ascii_case(from) && e.body.get(n::B_TO).and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case(to)))
}

fn closing_said(st: &Step, had: bool, nothing: &str) -> Value {
    if !had && !st.ok && st.says == nothing {
        return Value::Null;
    }
    Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(st.ok)), (K_SAYS.to_string(), Value::Str(st.says.clone()))])
}

#[cfg(test)]
mod closing_tests {
    use super::*;

    #[test]
    fn a_key_change_with_nothing_of_the_old_key_to_carry_on_is_done_and_one_that_left_something_undone_is_not() {
        let not = |says: &str| Step { ok: false, says: says.into(), entry_id: String::new() };
        let face = |bound: Value, republished: Value| crate::cli_app::finished(Value::Obj(vec![(n::K_OK.into(), Value::Bool(true)), ("move".into(), Value::Obj(vec![(K_AFTER.into(), Value::Obj(vec![("bound".into(), bound), (K_REPUBLISHED.into(), republished)]))]))]));
        let ok = |v: &Value| v.get(n::K_OK) == Some(&Value::Bool(true));
        let (no_id, no_doc) = (not(crate::keybind::R_NO_IDENTITY), not(R_NO_VERSION));
        assert!(ok(&face(closing_said(&no_id, false, crate::keybind::R_NO_IDENTITY), closing_said(&no_doc, false, R_NO_VERSION))), "victim: a judge with no covenant and no receiving key, told the key change failed when it landed");
        assert!(!ok(&face(closing_said(&no_id, true, crate::keybind::R_NO_IDENTITY), Value::Null)), "a receiving key was bound and the new key binds none: said");
        assert!(!ok(&face(Value::Null, closing_said(&not("E_UNREACHABLE"), false, R_NO_VERSION))), "a document that could not be sent again: said");
        assert_eq!(closing_said(&Step { ok: true, says: "0xab".into(), entry_id: String::new() }, false, R_NO_VERSION).get(n::K_OK), Some(&Value::Bool(true)));
    }
}

#[allow(clippy::too_many_arguments)]
fn after_judge_move(data: &Path, account: &str, (from, to): (&str, &str), held: Option<&crate::account::Signer>, (root, dir): (&str, &Path), w: &Wire, now: u64) -> Value {
    let said = |st: &Step| closing_said(st, true, "");
    let retired = crate::moves::settle_landed(data, root, from, to).unwrap_or_else(|e| galeed::answer::refused(&e, vec![]));
    let Some(new) = held else {
        let elsewhere = Value::Str(R_NEW_KEY_ELSEWHERE.to_string());
        return Value::Obj(vec![("bound".into(), elsewhere.clone()), (K_REPUBLISHED.into(), elsewhere.clone()), ("retired".into(), retired), (n::K_STATUS.into(), elsewhere)]);
    };
    let new = &new.again(data);
    let republished = match signing_key(data, new) {
        Ok(k) => doc_seen(data, account, w, send_doc_as(data, account, &k, root, dir, w, None)),
        Err(r) => (Step { ok: false, says: r.name(), entry_id: String::new() }, None),
    };
    let had_binding = crate::ledger::read(data, account).rows().map_or(true, |rows| rows.iter().any(|r| r.kind == galeed::body::KEYBINDING));
    let standing = net_of(w).and_then(|(net, eps)| galeed_cli::v4::registry_logs(&net, &eps, w.chain_id, &w.registry.trim().to_ascii_lowercase(), &[from.to_string()], 0).map_err(|face| says_of(&face)));
    let status = match standing {
        Ok((l, _)) if !l.active(from) => said(&set_status(data, new, w, false)),
        Ok(_) => Value::Null,
        Err(why) => Value::Str(why),
    };
    let (bm, ba) = crate::keybind::bind(data, new, w, now);
    let bound = closing_said(&if bm.ok { ba } else { bm }, had_binding, crate::keybind::R_NO_IDENTITY);
    let republished = doc_seen(data, account, w, republished).0;
    if republished.says != R_NO_VERSION {
        let rest = if republished.ok { crate::align::follow(data, new, crate::roles::Role::Judge, crate::align::Thing::Doc, now, None).on } else { Vec::new() };
        crate::owed::doc_sent(data, account, &republished, w.chain_id, &rest);
    }
    Value::Obj(vec![("bound".into(), bound), (K_REPUBLISHED.into(), closing_said(&republished, false, R_NO_VERSION)), ("retired".into(), retired), (n::K_STATUS.into(), status)])
}

pub const K_AFTER: &str = "after";

pub const R_NO_VERSION: &str = "doc.no-version";

fn doc_entry_said(why: &galeed_cli::v3::NoDocEntry) -> String {
    match why {
        galeed_cli::v3::NoDocEntry::Nothing => R_NO_VERSION.to_string(),
        other => galeed_cli::v3::no_doc_entry_said(other).to_string(),
    }
}

pub fn doc_entry_of(data: &Path, account: &str, pick: galeed_cli::v3::DocPick<'_>) -> Result<String, String> {
    let entries: Vec<Vec<u8>> = crate::ledger::read(data, account).rows()?.iter().map(|r| r.bytes.clone()).collect();
    galeed_cli::v3::doc_entry(&entries, pick).map_err(|why| doc_entry_said(&why))
}

pub fn home_doc_basis(data: &Path, account: &str, chain: u64) -> Option<Result<galeed_cli::app_own::Wide, String>> {
    let set = crate::endpoints::home_chains(data, account).filter(|s| s.len() > 1 && s.contains(&chain))?;
    Some(crate::align::basis_over(data, account, &set).map(|(basis, issued)| galeed_cli::app_own::Wide { basis, issued, rows: crate::endpoints::reader_rows(data, account) }))
}


pub const R_NEW_KEY_ELSEWHERE: &str = "rotate.new-key-elsewhere";
pub const R_DOC_NOT_REPUBLISHED: &str = "rotate.doc-not-republished";
pub const K_REPUBLISHED: &str = "republished";
const K_SAYS: &str = "says";

#[allow(clippy::too_many_arguments)]
fn unread_chain(face: Value, _key: Privkey, _root: String, _dir: PathBuf, _reason: &str, _statement: &str, _to: &str, _now: u64) -> (Step, Option<Value>) {
    (Step { ok: false, says: says_of(&face), entry_id: String::new() }, None)
}


pub fn mint_note(data: &Path, who: &crate::account::Signer, body: Value) -> Step {
    let address = who.account();
    let Some((root, dir)) = ledger_at(data, address) else { return Step { ok: false, says: "no-key".into(), entry_id: String::new() } };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return Step { ok: false, says: r.name(), entry_id: String::new() },
    };
    step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::ANNOTATION, body }))
}

pub fn send_write_on(key: &Privkey, line: &Line, chain_id: u64, contract: &str, call: &galeed_venue::write::Write, seat_key: &galeed_cli::v3::SeatKey) -> (Step, String) {
    let bad = |says: String| (Step { ok: false, says, entry_id: String::new() }, String::new());
    let (net, eps) = match line.open(chain_id) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let (case_id, seat) = call.seat_key();
    match galeed_cli::v3::seat_write(&net, &eps, chain_id, contract, key, call, seat_key) {
        Ok((face, after, landed)) => {
            let state = after
                .as_ref()
                .and_then(|a| a.get(galeed_venue::seat::field::STATE_NAME))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| state_now(&net, &eps, chain_id, contract, &case_id, seat));
            (
                Step {
                    ok: landed,
                    says: if landed { face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string() } else { says_of(&face) },
                    entry_id: String::new(),
                },
                state,
            )
        }
        Err(face) => (
            Step { ok: false, says: says_of(&face), entry_id: String::new() },
            state_now(&net, &eps, chain_id, contract, &case_id, seat),
        ),
    }
}

pub fn interval_said(i: &galeed_chain::chaintime::Interval) -> String {
    format!("{}s {}", i.secs, if i.fallback { galeed_chain::chaintime::INTERVAL_FALLBACK } else { galeed_chain::chaintime::INTERVAL_CHAIN })
}

fn state_now(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, contract: &str, case_id: &[u8; 32], seat: u64) -> String {
    galeed_venue::read::seat_of(&net.wire, eps, chain_id, contract, case_id, seat)
        .map(|x| x.value.face().get(galeed_venue::seat::field::STATE_NAME).and_then(Value::as_str).unwrap_or_default().to_string())
        .unwrap_or_default()
}


fn why_of(face: &Value) -> String {
    if galeed_cli::codes_own::one_node(face) {
        return SINGLE_SOURCE.to_string();
    }
    if code_unread(face).is_some() {
        return CHAIN_UNREAD.to_string();
    }
    if let Some(kind) = face.get(PRECHECK).and_then(Value::as_str) {
        if face.get(WOULD_SEND) == Some(&Value::Bool(false)) {
            return kind.to_string();
        }
    }
    if let Some(said) = revert_said(face) {
        return said;
    }
    if face.get(n::K_TOKEN).and_then(Value::as_str) == Some(n::R_IN_THE_WAY) {
        return n::R_IN_THE_WAY.to_string();
    }
    match galeed_cli::codes::said_by(face) {
        Some(r) => r,
        None => json::canonical_text(face),
    }
}

pub fn revert_said(face: &Value) -> Option<String> {
    galeed_chain::errors::revert_reason(&json::canonical_text(face))
}

pub const PRECHECK: &str = "precheck";
pub const WOULD_SEND: &str = "wouldSend";

pub const SHAPE: &str = "shape";
pub const R_DERIVE: &str = "derive";

pub fn venue_code_at(w: &Wire, at: &str) -> Result<Option<String>, String> {
    let (net, eps) = net_of(w)?;
    match galeed_venue::deployment::recognise(&net.wire, &eps, w.chain_id, &amanah::canon_addr(at), "") {
        galeed_venue::deployment::Recognised::Yes { code_hash, .. } | galeed_venue::deployment::Recognised::RedLine { got: code_hash, .. } => Ok(Some(code_hash)),
        galeed_venue::deployment::Recognised::NoCode { .. } => Ok(None),
        galeed_venue::deployment::Recognised::Unavailable { .. } => Err(CHAIN_UNREAD.to_string()),
    }
}

pub fn first_code_at(w: &Wire, at: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
    let (net, eps) = net_of(w).map_err(|_| galeed_venue::deployment::NoFirst::Head)?;
    galeed_venue::deployment::first_code(&net.wire, &eps, w.chain_id, &amanah::canon_addr(at), None)
}

pub fn read_type_strings(w: &Wire, at: &str) -> Result<(String, String), String> {
    let (net, eps) = net_of(w)?;
    galeed_venue::read::type_strings(&net.wire, &eps, w.chain_id, at).map(|s| s.value).map_err(|e| read_failure(&e))
}

pub struct Binding<'a> {
    pub index: &'a [crate::resolve::Indexed],
    pub body: &'a Value,
    pub quotes: &'a [crate::amanah::Quote],
    pub registry: Option<&'a str>,
}

pub struct AtSeat<'a> {
    pub chain: u64,
    pub at: &'a str,
    pub code_hash: &'a str,
    pub standard: bool,
    pub case_id: &'a str,
    pub seat: u64,
    pub face: &'a galeed_venue::seat::Seat,
}

type PoolQuotes = Vec<(String, Result<Option<Value>, String>)>;

pub fn resolved_at(net: &Net, eps: &galeed_chain::endpoints::Endpoints, f: &AtSeat<'_>, b: &Binding, pools: &mut PoolQuotes) -> (crate::resolve::Resolved, Option<String>) {
    let rested = crate::resolve::rested(b.index, &f.face.amanah_hash, &crate::resolve::terms_of(f.face, f.chain, f.at, f.code_hash));
    let types = rested.hit().and_then(|_| galeed_venue::read::type_strings(&net.wire, eps, f.chain, f.at).ok()).map(|t| t.value);
    weighed_at(net, eps, f, b, types, pools)
}

fn weighed_at(net: &Net, eps: &galeed_chain::endpoints::Endpoints, f: &AtSeat<'_>, b: &Binding, types: Option<(String, String)>, pools: &mut PoolQuotes) -> (crate::resolve::Resolved, Option<String>) {
    let rested = crate::resolve::rested(b.index, &f.face.amanah_hash, &crate::resolve::terms_of(f.face, f.chain, f.at, f.code_hash));
    let read = match (rested.pool().filter(|_| rested.own.is_none()), b.registry) {
        (Some(p), Some(reg)) => match pools.iter().find(|(q, _)| q == p) {
            Some((_, q)) => q.clone(),
            None => {
                let q = galeed_cli::v7::Pool::read(net, eps, f.chain, reg, p).map(|pool| pool.quotes).map_err(|face| says_of(&face));
                pools.push((p.to_string(), q.clone()));
                q
            }
        },
        (Some(_), None) => Err(R_POOL_NO_REGISTRY.to_string()),
        (None, _) => Ok(None),
    };
    let (covenant, unread) = match read {
        Ok(q) => (q, None),
        Err(why) => (None, Some(why)),
    };
    let quote_type = types.as_ref().map(|t| t.0.as_str());
    let r = crate::resolve::resolve(b.index, b.body, b.quotes, covenant.as_ref(), quote_type, f.case_id, f.seat, &f.face.face(), f.chain, f.at, f.code_hash, f.standard);
    let quote = if unread.is_some() && r.quote.disagrees() { crate::resolve::Quote::Unproven } else { r.quote.clone() };
    (crate::resolve::Resolved { extra_type: types.map(|t| t.1), quote, ..r }, unread)
}

pub struct Found {
    pub now: crate::chaintime::ChainNow,
    pub seats: Vec<(crate::watch::Item, crate::watch::Seat, crate::resolve::Resolved)>,
    pub caps: Vec<Option<String>>,
    pub rows: Vec<crate::watch::Row>,
    pub unqueried: usize,
    pub unread: Vec<(crate::watch::Item, String, String)>,
    pub not_ours: usize,
}

pub fn discover(w: &Wire, judges: &[String], subs: &[crate::watch::Item], b: &Binding, record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<Found, String> {
    let (net, eps) = net_of(w)?;
    discover_on(&net, &eps, w.chain_id, judges, subs, b, record)
}

pub fn discovery_ahead(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, who: &[(&[String], &[crate::watch::Item])]) {
    let mut places: Vec<String> = who.iter().flat_map(|(_, subs)| subs.iter().filter(|i| i.chain_id == chain_id && !i.standard).map(|i| i.contract.clone())).collect();
    places.sort();
    places.dedup();
    galeed_venue::deployment::codes_ahead(&net.wire, eps, chain_id, &places);
    let mut discoveries: Vec<(&str, Option<&str>, u64)> = who
        .iter()
        .flat_map(|(judges, subs)| subs.iter().filter(|i| i.chain_id == chain_id).flat_map(move |i| judges.iter().map(move |j| (j.as_str(), (!i.standard).then_some(i.contract.as_str()), i.from_block))))
        .collect();
    discoveries.dedup();
    galeed_venue::read::discover_ahead(&net.wire, eps, chain_id, &discoveries);
}

pub fn discover_on(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, judges: &[String], subs: &[crate::watch::Item], b: &Binding, record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<Found, String> {
    let now = crate::chaintime::ChainNow::read_said(&net.wire, eps, chain_id);
    discover_at(net, eps, chain_id, judges, subs, b, record, now)
}

#[allow(clippy::too_many_arguments)]
pub fn discover_at(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain_id: u64, judges: &[String], subs: &[crate::watch::Item], b: &Binding, record: Option<&dyn galeed_chain::endpoints::Record>, now: Result<crate::chaintime::ChainNow, String>) -> Result<Found, String> {
    let w = crate::endpoints::unset(chain_id);
    let (net, eps) = (net, eps.clone());
    let now = now?;
    let mut out = Found { now, seats: Vec::new(), caps: Vec::new(), rows: Vec::new(), unqueried: 0, unread: Vec::new(), not_ours: 0 };
    let mut covenants: PoolQuotes = Vec::new();
    discovery_ahead(net, &eps, w.chain_id, &[(judges, subs)]);
    let addresses: Vec<String> = subs.iter().filter(|i| i.chain_id == w.chain_id && !i.standard).map(|i| i.contract.clone()).collect();
    galeed_venue::deployment::codes_ahead(&net.wire, &eps, w.chain_id, &addresses);
    for declared in subs.iter().filter(|i| i.chain_id == w.chain_id) {
        let mut item = declared.clone();
        let at = if item.standard { item.code_hash.clone() } else { item.contract.clone() };
        if !item.standard {
            let got = galeed_venue::deployment::recognise(&net.wire, &eps, w.chain_id, &item.contract, &item.code_hash);
            if matches!(got, galeed_venue::deployment::Recognised::Unavailable { .. }) {
                out.unqueried += 1;
                out.rows.push(crate::watch::Row { group: crate::watch::Group::Disagreements, about: at.clone(), says: CHAIN_UNREAD.to_string(), item: Some(item.clone()), case: None });
                continue;
            }
            let unpinned = item.code_hash.is_empty();
            if let (true, galeed_venue::deployment::Recognised::RedLine { got: found, .. }) = (unpinned, &got) {
                item.code_hash = found.clone();
            }
            let has_code = got.ok() || (unpinned && !item.code_hash.is_empty());
            let d = crate::watch::Deployment { address: item.contract.clone(), code_hash: if has_code { item.code_hash.clone() } else { String::new() }, item: item.clone() };
            if !d.obliged() {
                out.rows.push(crate::watch::Row { group: crate::watch::Group::Disagreements, about: at.clone(), says: CODE_MISMATCH.to_string(), item: Some(item.clone()), case: None });
                continue;
            }
        }
        let mut instances: Vec<galeed_venue::read::Instance> = Vec::new();
        let mut not_ours = 0;
        for judge in judges {
            let Ok(list) = galeed_venue::read::discover_in(&net.wire, &eps, w.chain_id, judge, (!item.standard).then_some(item.contract.as_str()), &item.code_hash, item.from_block, record) else {
                out.unqueried += 1;
                continue;
            };
            out.unqueried += list.value.unread.len() + if item.standard { 0 } else { list.value.malformed };
            out.unread.extend(list.value.unread.iter().map(|u| (item.clone(), u.address.clone(), u.case_id.clone())));
            not_ours += list.value.not_ours;
            instances.extend(list.value.instances);
        }
        if not_ours > 0 {
            out.not_ours += not_ours;
            out.rows.push(crate::watch::Row { group: crate::watch::Group::Disagreements, about: at.clone(), says: NOT_OURS_ROW.to_string(), item: Some(item.clone()), case: None });
        }
        let instances: Vec<galeed_venue::read::Instance> = instances.into_iter().filter(|x| item.standard || x.address.eq_ignore_ascii_case(&item.contract)).collect();
        let recorded = |out: &Found, inst: &galeed_venue::read::Instance| out.seats.iter().any(|(_, x, _)| x.at.eq_ignore_ascii_case(&inst.address) && x.case_id.eq_ignore_ascii_case(&inst.case_id) && x.seat == inst.seat);
        let rested_of = |s: &galeed_venue::seat::Seat, at: &str| crate::resolve::rested(b.index, &s.amanah_hash, &crate::resolve::terms_of(s, w.chain_id, at, &item.code_hash));
        if galeed_venue::multi::active(w.chain_id) || galeed_chain::action::current().is_some() {
            let mut typed: Vec<String> = Vec::new();
            let mut views: Vec<(String, Vec<u8>)> = Vec::new();
            for inst in instances.iter().filter(|inst| !recorded(&out, inst)) {
                let (at, Some(case)) = (&inst.address, word32(&inst.case_id)) else { continue };
                let rested = rested_of(&inst.face.value, at);
                let Some(hit) = rested.hit() else { continue };
                if !typed.contains(at) {
                    typed.push(at.clone());
                }
                let published = b.index.iter().find(|x| x.entry_id == hit.entry_id).and_then(|x| x.body.as_ref());
                if let Some(data) = published.and_then(|body| cap_view(body, &item)).and_then(|(decl, _)| galeed_venue::read::declared_call(&decl, &galeed_venue::read::ViewArgs { case_id: &case, seat: inst.seat, guild: None })) {
                    views.push((at.clone(), data));
                }
            }
            galeed_venue::read::types_and_views_together(&net.wire, &eps, w.chain_id, &typed, &views);
        }
        for inst in instances {
            if recorded(&out, &inst) {
                continue;
            }
            let Some(case) = word32(&inst.case_id) else {
                out.unqueried += 1;
                continue;
            };
            let face = &inst.face;
            let seat = crate::watch::Seat { at: inst.address.clone(), seat: inst.seat, block: inst.block, sourcing: Some(face.sourcing), code: item.code_hash.clone(), ..crate::watch::Seat::of(&face.value, &inst.case_id) };
            let own = AtSeat { chain: w.chain_id, at: &inst.address, code_hash: &item.code_hash, standard: item.standard, case_id: &inst.case_id, seat: inst.seat, face: &face.value };
            let (r, pool_unread) = resolved_at(net, &eps, &own, b, &mut covenants);
            if let Some(why) = pool_unread {
                out.rows.push(crate::watch::Row { group: crate::watch::Group::Disagreements, about: inst.case_id.clone(), says: why, item: Some(item.clone()), case: Some((inst.case_id.clone(), inst.seat)) });
            }
            let group = crate::watch::group_of(&seat, &r);
            out.rows.push(crate::watch::Row { group, about: inst.case_id.clone(), says: r.says().or_else(|| r.note()).unwrap_or_else(|| group.key()).to_string(), item: Some(item.clone()), case: Some((inst.case_id.clone(), inst.seat)) });
            let published = r.hit.as_ref().and_then(|h| b.index.iter().find(|x| x.entry_id == h.entry_id)).and_then(|x| x.body.as_ref());
            let cap = published.and_then(|body| cap_view(body, &item)).map(|(decl, at)| declared_cell(net, &eps, w.chain_id, &inst.address, &decl, &case, inst.seat, at));
            if matches!(cap, Some(None)) {
                out.rows.push(crate::watch::Row { group: crate::watch::Group::Disagreements, about: inst.case_id.clone(), says: CAP_UNREAD.to_string(), item: Some(item.clone()), case: Some((inst.case_id.clone(), inst.seat)) });
            }
            out.seats.push((item.clone(), seat, r));
            out.caps.push(cap.flatten());
        }
    }
    Ok(out)
}

fn cap_view(body: &Value, item: &crate::watch::Item) -> Option<(galeed_venue::read::ViewDecl, usize)> {
    crate::resolve::view_of(body, item.chain_id, &item.contract, &item.code_hash, item.standard, n::ROLE_AMOUNT_CAP)
}


pub const CAP_UNREAD: &str = "cases.cap-unread";

pub const CHAIN_UNREAD: &str = "cases.chain-unread";

pub const SINGLE_SOURCE: &str = n::R_SINGLE_SOURCE;

pub fn read_failure(e: &galeed_venue::read::ReadError) -> String {
    match e {
        galeed_venue::read::ReadError::Unread { reading, .. } if reading == galeed_chain::consensus::SOURCING_SINGLE => SINGLE_SOURCE.to_string(),
        galeed_venue::read::ReadError::Unread { who, .. } => said_unread(who),
        galeed_venue::read::ReadError::Refused { said, .. } => said.to_string(),
        galeed_venue::read::ReadError::Undeployed { .. } => galeed_chain::logs::UNDEPLOYED.to_string(),
        galeed_venue::read::ReadError::Shape { .. } => CHAIN_UNREAD.to_string(),
    }
}

pub fn reading_failure(reading: &galeed_chain::consensus::Reading) -> String {
    match reading {
        galeed_chain::consensus::Reading::SingleSource { .. } => SINGLE_SOURCE.to_string(),
        _ => said_unread(&reading.who()),
    }
}

pub fn chain_now(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64) -> Result<u64, String> {
    let t = galeed_chain::chaintime::chain_time(&net.wire, eps, chain);
    t.seconds.ok_or_else(|| match &t.reading {
        galeed_chain::consensus::Reading::SingleSource { .. } => SINGLE_SOURCE.to_string(),
        _ => CHAIN_UNREAD.to_string(),
    })
}

pub(crate) fn said_unread(who: &[(String, String)]) -> String {
    if who.is_empty() { CHAIN_UNREAD.to_string() } else { crate::lang::with_detail(CHAIN_UNREAD, crate::lang::who_detail(who)) }
}

pub const CODE_MISMATCH: &str = "cases.code-mismatch";

pub fn captured(anchors: &[Value]) -> bool {
    let judgments: Vec<&Value> = anchors.iter().filter_map(|r| r.get(n::K_JUDGMENT)).collect();
    !judgments.is_empty() && judgments.iter().all(|j| j.get(n::K_OK) == Some(&Value::Bool(true)))
}

pub fn kit_anchor(data: &Path, address: &str, entry_id: &str) -> Option<Value> {
    let path = galeed_store::places::papers_dir(data, address)?.join(crate::ledger::KITS_DIR).join(n::kit_file(entry_id));
    let kit = json::read_open(&galeed_store::local::read(&path).ok()?)?;
    Some(Value::Obj(vec![
        (n::K_CAPTURED.to_string(), Value::Bool(true)),
        (n::K_HASH.to_string(), Value::Str(entry_id.to_string())),
        (n::K_JUDGMENT.to_string(), galeed::kit::judgment_value(&galeed::kit::judge(&kit))),
    ]))
}

pub fn anchors_of(face: &Value) -> Vec<Value> {
    match face.get(n::K_ANCHORS) {
        Some(Value::Arr(rows)) => rows.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn a_line_that_cannot_open_is_said_by_a_worded_name() {
        let line = |endpoint: &str, chain_id: u64| crate::endpoints::door(&crate::endpoints::Typed { endpoint: endpoint.into(), chain_id, ..Default::default() }, None);
        let why = |w: Wire| net_of(&w).err().expect("refused");
        assert_eq!(why(line("http://127.0.0.1:1", 0)), crate::endpoints::NO_CHAIN);
        for p in &galeed_cli::chain::ROWS {
            assert_eq!(why(line(" ", p.id)), crate::endpoints::NO_SECTION);
        }
        assert_eq!(why(line("http://127.0.0.1:1", 31337)), crate::endpoints::OTHER_CHAIN, "链表之外的链在开线处具名拒");
        for k in [crate::endpoints::NO_CHAIN, crate::endpoints::NO_SECTION, crate::endpoints::BAD_SHAPE, crate::endpoints::OTHER_CHAIN] {
            assert!(crate::lang::Key::of_said(k).is_some(), "{k} 无句");
        }
    }

    #[test]
    fn owed_and_earlier_entries_read_the_one_proven_reading() {
        let pile = galeed::json::read_open(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/member-pile.json")).unwrap()).unwrap();
        let first = match pile.get("pile") {
            Some(galeed::json::Value::Arr(a)) => a[0].as_str().unwrap().to_string(),
            _ => panic!("the pile fixture"),
        };
        let bytes = galeed::hexform::decode(&first).unwrap();
        let from = galeed::entry::check(&bytes).unwrap().author;
        let row = |seq: u64, proven: bool| crate::ledger::Row { entry_id: format!("0x{seq:064x}"), kind: String::new(), seq, prev: None, lamp: crate::ledger::Lamp::Warn, bytes: bytes.clone(), anchor_tx: None, anchor_chain: None, included: false, proven, at: None };
        let id = galeed::hexform::encode(&galeed::cryptox::sha256(&bytes));
        let none = std::collections::BTreeSet::new();
        let proven: std::collections::BTreeSet<String> = std::iter::once(id.clone()).collect();
        let owed = |p: &std::collections::BTreeSet<String>, holder: &str, carried: Option<&str>| galeed_cli::succession::owed_among(std::slice::from_ref(&bytes), holder, p, carried);
        assert_eq!(owed(&none, &from, None), Some(1), "the entry this machine does not prove anchored is owed");
        assert_eq!(owed(&proven, &from, None), None, "every entry proven: nothing owed");
        assert_eq!(owed(&none, "0x00000000000000000000000000000000000000c1", None), None, "another key's entries are not this key's to owe");
        assert_eq!(owed(&none, &from, Some(&id)), None, "the succession carried is anchored with the move, not owed before it");
        let tuples: Vec<(u64, String, usize, bool)> = [row(0, true), row(1, false), row(2, false)].iter().map(|r| (r.seq, r.entry_id.clone(), 7, r.proven)).collect();
        assert_eq!(before(&tuples, &tuples[2].1), vec![(tuples[1].1.clone(), 7)], "a proven earlier entry is not asked of the chain again");
    }

    fn recording(file: &std::path::Path, both: &[String], apart: &[(&str, String)]) {
        let of = |node: &str| both.iter().cloned().chain(apart.iter().filter(|(n, _)| *n == node).map(|(_, e)| e.clone())).collect::<Vec<_>>().join(",");
        std::fs::write(file, format!(r#"{{"rpc":{{"rpc-1":[{}],"rpc-2":[{}]}}}}"#, of("rpc-1"), of("rpc-2"))).unwrap();
    }

    fn exchange(method: &str, params: &str, answer: &str) -> String {
        format!(r#"{{"method":"{method}","params":{params},{answer}}}"#)
    }

    #[test]
    fn a_chain_time_no_node_gives_is_refused_and_a_disagreement_names_each() {
        let (_turn, _) = crate::desk_port::bench::empty();
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let judge = "0x1111111111111111111111111111111111111111";
        let dir = std::env::temp_dir().join(format!("galeed-time-unread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        let refuses = |words: &str| exchange("eth_getBlockByNumber", r#"["latest",false]"#, &format!(r#""error":{{"code":-32000,"message":"{words}"}}"#));
        recording(&file, &[], &[("rpc-1", refuses("header not found")), ("rpc-2", refuses("pruned"))]);
        let args: Vec<OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let (net, eps) = net_with(&args, 1).unwrap();
        let item = crate::watch::Item { chain_id: 1, standard: true, code_hash: format!("0x{}", "cc".repeat(32)), track: n::TRACK_PERSONAL.to_string(), ..crate::watch::Item::default() };
        let body = Value::Null;
        let why = discover_on(&net, &eps, 1, &[judge.to_string()], std::slice::from_ref(&item), &Binding { index: &[], body: &body, quotes: &[], registry: None }, None).err().expect("两家都不给链时即拒");
        let said = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone()));
        assert!(why.starts_with(CHAIN_UNREAD), "{why} → {said}");
        let apart = galeed_chain::consensus::Reading::Disagreed { answers: vec![("rpc-1".into(), Some(Value::Str("0x9".into()))), ("rpc-2".into(), Some(Value::Str("0xa".into())))] };
        let named = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(reading_failure(&apart)));
        assert!(named.contains("端点 1") && named.contains("端点 2"), "{named}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_registry_code_that_could_not_be_read_is_said_as_a_read_and_only_a_code_that_differs_as_a_mismatch() {
        let face = |c: galeed_anchor::codehash::CodeCheck| galeed_cli::cmd::registry_code(c).expect_err("refused");
        let single = face(galeed_anchor::codehash::CodeCheck::Unavailable { reading: galeed_chain::consensus::SOURCING_SINGLE.into(), who: Vec::new() });
        assert_eq!(says_of(&single), SINGLE_SOURCE, "one node answering is not a contract that does not match");
        let split = face(galeed_anchor::codehash::CodeCheck::Unavailable { reading: "disagree".into(), who: Vec::new() });
        assert_eq!(says_of(&split), CHAIN_UNREAD);
        let differs = face(galeed_anchor::codehash::CodeCheck::Differs { want: [1; 32], got: [2; 32] });
        assert_eq!(why_of(&differs), galeed_cli::names::R_CODE_HASH);
    }

    #[test]
    fn a_reading_one_node_bore_is_said_by_its_own_name_never_the_exit_gates() {
        let one = galeed_chain::consensus::Reading::SingleSource { value: Value::Str("0x1".into()), endpoint: "rpc-2".into(), errors: Vec::new() };
        let why = reading_failure(&one);
        assert_eq!(why, SINGLE_SOURCE);
        let said = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone()));
        assert!(said.contains(crate::lang::t(crate::lang::Key::CasesSingleSource)) && !said.contains(crate::lang::t(crate::lang::Key::ExitOneWitness)), "{said}");
        assert!(crate::desk_fault::Fault::of(why).is_network());
    }

    #[test]
    fn a_discovery_answer_that_is_not_ours_shows_up_on_the_watch() {
        let judge = "0x1111111111111111111111111111111111111111";
        let other = "0x2222222222222222222222222222222222222222";
        let t0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::SEATED));
        let topic = |a: &str| format!("0x{}{}", "0".repeat(24), &a[2..]);
        let log = |who: &str| format!(r#"{{"address":"0xab","data":"0x{}","topics":["{t0}","{}","0x{}"]}}"#, "0".repeat(64), topic(who), "ca".repeat(32));
        let params = format!(r#"[{{"fromBlock":"0x0","toBlock":"0x9","topics":["{t0}","{}"]}}]"#, topic(judge));
        let both = [
            exchange("eth_getLogs", &params, &format!(r#""result":[{}]"#, log(other))),
            exchange("eth_getBlockByNumber", r#"["latest",false]"#, r#""result":{"number":"0x9","timestamp":"0x64"}"#),
            exchange("eth_blockNumber", "[]", r#""result":"0x9""#),
        ];
        let dir = std::env::temp_dir().join(format!("galeed-not-ours-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        recording(&file, &both, &[]);
        let args: Vec<OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let (net, eps) = net_with(&args, 31337).unwrap();
        let item = crate::watch::Item { chain_id: 31337, standard: true, code_hash: format!("0x{}", "cc".repeat(32)), track: n::TRACK_PERSONAL.to_string(), ..crate::watch::Item::default() };
        let body = Value::Null;
        let got = discover_on(&net, &eps, 31337, &[judge.to_string()], std::slice::from_ref(&item), &Binding { index: &[], body: &body, quotes: &[], registry: None }, None).expect("问过了");
        assert!(got.seats.is_empty(), "别人的席位不进席列");
        assert_eq!(got.not_ours, 1, "过滤位对不上那一条数出来");
        assert_eq!(got.rows.iter().filter(|r| r.says == NOT_OURS_ROW).count(), 1, "值守上照实多一行");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_seat_its_contract_refuses_is_no_case_and_counts_as_nothing_unread() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let judge = "0x1111111111111111111111111111111111111111";
        let code = "0x363d3d373d3d3d363d73aabe2b547b555d08c26ad09cec4d9436bd5c2f805af43d82803e903d91602b57fd5bf3";
        let hash = galeed::hexform::encode(&galeed::cryptox::keccak256(&galeed::hexform::decode(code).unwrap()));
        let (forged, real, silent, garbled) = (format!("0x{}", "f1".repeat(20)), format!("0x{}", "a1".repeat(20)), format!("0x{}", "c1".repeat(20)), format!("0x{}", "e1".repeat(20)));
        let t0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::SEATED));
        let topic = |a: &str| format!("0x{}{}", "0".repeat(24), &a[2..]);
        let case = format!("0x{}", "ca".repeat(32));
        let log = |at: &str, data: String, i: usize| format!(r#"{{"address":"{at}","blockNumber":"0x5","data":"{data}","logIndex":"0x{i:x}","topics":["{t0}","{}","{case}"]}}"#, topic(judge));
        let zero = format!("0x{}", "0".repeat(64));
        let logs = [log(&forged, zero.clone(), 0), log(&real, zero.clone(), 1), log(&silent, zero.clone(), 2), log(&garbled, "0x00".into(), 3)].join(",");
        let params = format!(r#"[{{"fromBlock":"0x0","toBlock":"0x9","topics":["{t0}","{}"]}}]"#, topic(judge));
        let word: [u8; 32] = galeed::hexform::decode(&case).unwrap().try_into().unwrap();
        let ask = galeed::hexform::encode(&galeed_venue::abi::call_words(galeed_venue::abi::SEAT_OF, &[word, galeed_venue::abi::word_u64(0)]));
        let call = |at: &str, said: &str| exchange("eth_call", &format!(r#"[{{"data":"{ask}","to":"{at}"}},"0x9"]"#), said);
        let n = |x: u64| format!("{x:064x}");
        let a = |x: &str| format!("{:0>64}", x.trim_start_matches("0x"));
        let mut w = vec![n(32), a(judge), "11".repeat(32), "22".repeat(32), "33".repeat(32)];
        w.extend([1u64, 0, 1, 0, 3, 0, 2].map(n));
        w.push(a(&format!("0x{}", "cc".repeat(20))));
        w.extend([5_000u64, 0, 0, 16 * 32, 0].map(n));
        let seat = format!(r#""result":"0x{}""#, w.concat());
        let refused = r#""error":{"code":3,"message":"execution reverted","data":"0x29e8fbc5"}"#;
        let mut both = vec![
            exchange("eth_getLogs", &params, &format!(r#""result":[{logs}]"#)),
            exchange("eth_getBlockByNumber", r#"["latest",false]"#, r#""result":{"number":"0x9","timestamp":"0x64"}"#),
            exchange("eth_blockNumber", "[]", r#""result":"0x9""#),
            call(&forged, refused),
            call(&real, &seat),
            call(&silent, r#""error":{"code":-32603,"message":"internal server fault"}"#),
        ];
        both.extend([&forged, &real, &silent].map(|at| exchange("eth_getCode", &format!(r#"["{at}","0x9"]"#), &format!(r#""result":"{code}""#))));
        both.push(exchange("eth_getCode", &format!(r#"["{garbled}","0x9"]"#), r#""result":"0x6001""#));
        let dir = std::env::temp_dir().join(format!("galeed-forged-seat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        recording(&file, &both, &[]);
        let args: Vec<OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let (net, eps) = net_with(&args, 31337).unwrap();
        let item = crate::watch::Item { chain_id: 31337, standard: true, code_hash: hash, track: n::TRACK_PERSONAL.to_string(), ..crate::watch::Item::default() };
        let body = Value::Null;
        let got = discover_on(&net, &eps, 31337, &[judge.to_string()], std::slice::from_ref(&item), &Binding { index: &[], body: &body, quotes: &[], registry: None }, None).expect("asked");
        assert_eq!(got.seats.iter().map(|(_, s, _)| s.at.as_str()).collect::<Vec<_>>(), [real.as_str()]);
        assert_eq!(got.unqueried, 1, "the one not read is owed; victim: a judge whose case page says for good that some seats were not read, for a log anyone writes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_committed_set_narrows_dedups_and_never_truncates() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let t0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::COMMITTED));
        let case = format!("0x{}", "ca".repeat(32));
        let (p1, s) = ("0x1111111111111111111111111111111111111111", "0xdddddddddddddddddddddddddddddddddddddddd");
        let topic = |a: &str| format!("0x{}{}", "0".repeat(24), &a[2..]);
        let log = |by: &str, m: &str, block: u64, idx: u64| format!(r#"{{"address":"0xabababababababababababababababababababab","blockNumber":"0x{block:x}","data":"0x{}","logIndex":"0x{idx:x}","topics":["{t0}","{case}","{}"]}}"#, m.repeat(64), topic(by));
        let params = |from: u64, to: u64, by: bool| {
            let second = if by { format!(r#",["{}"]"#, topic(p1)) } else { String::new() };
            format!(r#"[{{"address":"0xabababababababababababababababababababab","fromBlock":"0x{from:x}","toBlock":"0x{to:x}","topics":["{t0}","{case}"{second}]}}]"#)
        };
        let too_wide = r#""error":{"code":-32000,"message":"maximum block range: 5"}"#;
        let logs = |p: String, answer: String| exchange("eth_getLogs", &p, &answer);
        let both = [
            exchange("eth_blockNumber", "[]", r#""result":"0x9""#),
            logs(params(0, 9, true), format!(r#""result":[{},{},{},{}]"#, log(p1, "1", 3, 2), log(p1, "1", 5, 0), log(p1, "2", 3, 1), log(s, "3", 6, 0))),
            logs(params(0, 9, false), too_wide.to_string()),
            logs(params(0, 4, false), too_wide.to_string()),
            logs(params(0, 1, false), too_wide.to_string()),
            logs(params(0, 0, false), too_wide.to_string()),
        ];
        let dir = std::env::temp_dir().join(format!("galeed-committed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        recording(&file, &both, &[]);
        let args: Vec<OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let (net, eps) = net_with(&args, 31337).unwrap();
        let ask = CommittedAsk { contract: "0xabababababababababababababababababababab".into(), case_id: case.clone(), from_block: 0, page_blocks: Some(100) };
        let set = crate::verdict::default_set(&[p1.into()], &[], &[], &[]);
        let got = committed_default(&net, &eps, 31337, &ask, &set).expect("整窗一问");
        assert_eq!(got.asked.iter().map(|q| (q.from_block, q.to_block)).collect::<Vec<_>>(), vec![(0, Some(9))], "整窗一问,不拆小");
        assert!(got.asked.iter().all(|q| q.by.len() == 1), "默认视图每一问都带 by");
        assert_eq!(got.rows.iter().map(|c| (c.manifest[2..4].to_string(), c.block)).collect::<Vec<_>>(), vec![("22".into(), 3), ("11".into(), 3)], "同一份清单留块号最早那一条(清单 11 留块 3 那一条);次序按块号再按 logIndex");
        assert_eq!(got.strays, 1, "集合外的那一条不进默认视图,数出来");
        assert!(got.green());
        let none = committed_default(&net, &eps, 31337, &ask, &crate::verdict::Submitters::default()).unwrap();
        assert!(none.asked.is_empty() && none.rows.is_empty());
        assert_eq!(none.sourcing, SOURCING_EMPTY_SET, "集合空是它自己那一态");
        assert!(!none.green(), "一问也没发的集合不出绿");
        assert_eq!(committed_all(&net, &eps, 31337, &ask).map_err(|e| e.name), Err(COMMITTED_UNAVAILABLE));
        let foreign = log(p1, "9", 3, 9).replace(r#""address":"0xabababababababababababababababababababab""#, r#""address":"0xc9""#);
        let file2 = dir.join("replay-foreign.json");
        recording(&file2, &[exchange("eth_blockNumber", "[]", r#""result":"0x9""#), logs(params(0, 9, true), format!(r#""result":[{},{foreign}]"#, log(p1, "1", 3, 2)))], &[]);
        let args2: Vec<OsString> = ["--replay", file2.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let (net2, eps2) = net_with(&args2, 31337).unwrap();
        assert_eq!(committed_default(&net2, &eps2, 31337, &ask, &set).map_err(|e| e.name), Err(COMMITTED_NOT_OURS));
        assert_eq!(committed_all(&net, &eps, 31337, &CommittedAsk { page_blocks: Some(0), ..ask.clone() }).map_err(|e| e.name), Err(COMMITTED_SHAPE), "每页零块即具名拒,不答一份空的全集");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stranger_committing_a_partys_manifest_first_takes_nothing_from_the_party() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let t0 = galeed::hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::COMMITTED));
        let venue = "0xabababababababababababababababababababab";
        let case = format!("0x{}", "ca".repeat(32));
        let (stranger, party, judge) = ("0x9999999999999999999999999999999999999999", "0x1111111111111111111111111111111111111111", "0xdddddddddddddddddddddddddddddddddddddddd");
        let topic = |a: &str| format!("0x{}{}", "0".repeat(24), &a[2..]);
        let log = |by: &str, m: &str, block: u64, idx: u64| format!(r#"{{"address":"{venue}","blockNumber":"0x{block:x}","data":"0x{}","logIndex":"0x{idx:x}","topics":["{t0}","{case}","{}"]}}"#, m.repeat(64), topic(by));
        let whole = format!(r#"[{{"address":"{venue}","fromBlock":"0x0","toBlock":"0x9","topics":["{t0}","{case}"]}}]"#);
        let both = [
            exchange("eth_blockNumber", "[]", r#""result":"0x9""#),
            exchange("eth_getLogs", &whole, &format!(r#""result":[{},{},{},{}]"#, log(stranger, "1", 3, 0), log(party, "1", 5, 0), log(stranger, "2", 4, 0), log(judge, "2", 6, 0))),
        ];
        let dir = std::env::temp_dir().join(format!("galeed-front-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        recording(&file, &both, &[]);
        let args: Vec<OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(OsString::from).collect();
        let w = net_with(&args, 31337).unwrap();
        let (m1, m2) = (format!("0x{}", "1".repeat(64)), format!("0x{}", "2".repeat(64)));
        let ask = CommittedAsk { contract: venue.into(), case_id: case.clone(), from_block: 0, page_blocks: None };
        let view = committed_all(&w.0, &w.1, 31337, &ask).expect("全集一问");
        assert_eq!(view.rows.iter().map(|c| (c.by.clone(), c.block)).collect::<Vec<_>>(), vec![(stranger.to_string(), 3), (stranger.to_string(), 4)], "承诺视图照旧:同一份清单只留最早那一笔");
        let c = galeed_casepost::post::CaseRef { case: galeed_casepost::letter::Case { chain: 31337, venue: venue.into(), case_id: case.clone() }, title: String::new(), seat: String::new() };
        let chain = crate::exhibits::committed_on(&w, &c);
        assert_eq!(crate::exhibits::chain_verdict(chain.clone(), &m1, &[party.to_string()]), None, "当事人交过这一份即相符,别人先交了也一样");
        let ins = crate::exhibits::Ins { chain: chain.expect("读到了"), landed: Vec::new(), parties: vec![(party.into(), "buyer".into())], selves: vec![judge.into()], ..crate::exhibits::Ins::default() };
        let rows = crate::exhibits::rows(&ins);
        assert_eq!(rows.iter().map(|r| (r.class, r.manifest.clone(), r.by.clone(), r.block)).collect::<Vec<_>>(), vec![(crate::exhibits::CLASS_PARTY, m1, party.to_string(), Some(5)), (crate::exhibits::CLASS_SEAT, m2, judge.to_string(), Some(6))], "认不得的地址不占这一份;归类按认得的提交人里最早那一笔");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_net_table_takes_exactly_the_endpoint_the_judge_typed() {
        let w = crate::endpoints::door(&crate::endpoints::Typed { endpoint: "http://127.0.0.1:8545/".into(), chain_id: galeed_cli::chain::first().id, ..Default::default() }, None);
        let (_, eps) = net_of(&w).expect("一条链一个入口装得出来");
        assert_eq!(eps.of(galeed_cli::chain::first().id).len(), 1);
        assert!(net_of(&crate::endpoints::unset(0)).is_err());
    }

    #[test]
    fn a_shape_that_is_not_an_address_never_reaches_the_wire() {
        let w = crate::endpoints::door(&crate::endpoints::Typed { endpoint: "http://127.0.0.1:8545/".into(), chain_id: 31337, registry: "不是地址".into() }, None);
        let key = Privkey::from_bytes(&[7u8; 32]).unwrap();
        assert_eq!(register(std::path::Path::new("/nonexistent"), "0x00", &key, &w, b"{}").says, "shape", "形不合当场拒,一笔也不发(过闸之前)");
    }

    #[test]
    fn an_annotation_is_minted_through_the_one_door_that_already_exists() {
        let _turn = crate::desk_port::bench::turn();
        let d = std::env::temp_dir().join(format!("galeed-pub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let key = Privkey::from_bytes(&[9u8; 32]).unwrap();
        let addr = galeed::hexform::encode(&key.address());
        galeed_store::identity::bed(&d, &addr).unwrap();
        let got = annotate(&d, &addr, key, "更正一句", None);
        assert!(if got.ok { !got.entry_id.is_empty() } else { !got.says.is_empty() }, "成或败都有一句话,不静默:{got:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod node_words_tests {
    use galeed::json::Value;

    #[test]
    fn a_node_refusing_a_send_is_named_with_its_words_in_the_details() {
        const SAID: &str = "{\"code\":-32000,\"message\":\"nonce too low\"}";
        let at = "http://127.0.0.1:8545/";
        let e = galeed_chain::errors::ChainError::of(at, galeed_chain::judge::Missing::Trouble(galeed_chain::rpc::Trouble::Node(SAID.into())));
        let face = galeed_cli::cmd::refused(galeed_cli::codes::Reason::Send, vec![(galeed_cli::names::K_SEND, Value::Arr(vec![e.face()]))]);
        let says = super::says_of(&face);
        assert!(says.contains("nonce too low") && says.contains(&galeed_net::sayable(at)), "{says}");
        let shown = crate::window::desk::refusal_details(&crate::actions::Refusal::named(says.clone()));
        assert!(shown.contains("nonce too low"), "the details carry the node's words: {shown}");
        let broke = galeed_chain::errors::ChainError::of(at, galeed_chain::judge::Missing::Trouble(galeed_chain::rpc::Trouble::Transport(galeed_chain::rpc::Broke::Closed { node: at.into() })));
        let face = galeed_cli::cmd::refused(galeed_cli::codes::Reason::Send, vec![(galeed_cli::names::K_SEND, Value::Arr(vec![broke.face()]))]);
        assert!(!super::says_of(&face).contains('\u{b7}'), "only what a node answered is a node's words");
    }
}

#[cfg(test)]
mod owed_tests {
    fn ids(v: &[(String, usize)]) -> Vec<&str> {
        v.iter().map(|(id, _)| id.as_str()).collect()
    }

    #[test]
    fn what_lies_below_unanchored_goes_first_in_ledger_order() {
        let row = |seq: u64, id: &str| (seq, id.to_string(), 10usize, false);
        let rows = vec![row(2, "0x02"), row(0, "0x00"), row(1, "0x01"), row(3, "0x03"), row(4, "0x04")];
        let earlier = super::before(&rows, "0x03");
        assert_eq!(ids(&earlier), vec!["0x00", "0x01", "0x02"]);
        let mut kept = rows.clone();
        kept[1].3 = true;
        assert_eq!(ids(&super::before(&kept, "0x03")), vec!["0x01", "0x02"], "one whose kit is here is not asked again");
        assert!(super::before(&rows, "0x09").is_empty(), "an entry not in the ledger has nothing below");
        let owed = super::owed_first(&earlier, &["0X01".to_string()], &[]);
        assert_eq!(ids(&owed), vec!["0x00", "0x02"], "the genesis first; what the chain holds is not sent again");
        assert_eq!(ids(&super::owed_first(&earlier, &[], &["0x01".to_string()])), vec!["0x00", "0x02"], "what a ceding key signed past its handing off is owed by nobody (§5.7)");
        let big = galeed::entry::CARRIED_MAX + 1;
        let list = vec![("a".to_string(), 10), ("b".to_string(), big), ("c".to_string(), 10)];
        let cut = super::batches(&list);
        assert!(cut.iter().all(|b| !b.is_empty()));
        assert_eq!(cut.concat(), list, "every entry once, in order");
        assert!(cut.iter().any(|b| b.len() == 1 && b[0].1 == big), "too large to carry goes alone");
    }
}

#[cfg(test)]
mod stop_tests {
    use galeed::json::Value;
    use galeed_cli::names as n;

    #[test]
    fn a_succession_checks_refusal_is_said_by_the_name_it_carries() {
        let (_turn, _) = crate::desk_port::bench::empty();
        crate::lang::set(crate::lang::Lang::Zh);
        let face = galeed_cli::cmd::refused_by(galeed_cli::codes::Reason::SuccessionRefused, n::R_OWED_ANCHORS, vec![(n::K_DETAIL, galeed_cli::cmd::s("1"))]);
        let said = super::says_of(&face);
        assert!(said.starts_with(n::R_SUCCESSION_REFUSED), "the contract string stays: {said}");
        let r = crate::actions::Refusal::named(said);
        assert_eq!(crate::window::desk::refusal_sentence(&r), "尚有 1 条未上链,先上链再换");
        for name in [n::R_TO_SERVED, n::R_TO_OPENED_HERE, n::R_TO_OPENED_ON_CHAIN, n::R_TO_ENTERED, n::R_TO_ZERO, n::R_BOOK_ABSENT, n::R_OWED_ANCHORS] {
            let face = galeed_cli::cmd::refused_by(galeed_cli::codes::Reason::SuccessionRefused, name, vec![(n::B_TO, Value::Str("0x01".into()))]);
            let words = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(super::says_of(&face)));
            assert_eq!(words, crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(name.to_string())), "{name} is said by its own sentence");
            assert_ne!(words, crate::lang::t(crate::lang::Key::RefusalOther), "{name} has its sentence");
        }
    }
}

#[cfg(test)]
mod given_index_tests {
    #[test]
    fn a_log_index_given_on_the_command_line_reaches_every_line_of_its_chain() {
        let mut w = crate::endpoints::unset(11_155_111);
        w.endpoint = "http://127.0.0.1:8545/".into();
        super::given_indexes(vec!["11155111=https://logs.example/sepolia".into(), "10=https://logs.example/op".into()]);
        let args: Vec<String> = super::line_args(&w).unwrap_or_default().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let at = args.iter().position(|a| a == "--log-index").expect("victim: a desk verb that read every log from the public nodes though a log index was given");
        assert_eq!(args[at + 1], "11155111=https://logs.example/sepolia");
        assert!(!args.iter().any(|a| a.contains("logs.example/op")), "another chain's index stays off this line");
        super::given_indexes(Vec::new());
    }
}

#[cfg(test)]
mod judge_doc_sent {
    use super::*;

    fn basis(senders: &[&str]) -> Value {
        let s: Vec<String> = senders.iter().map(|x| format!("\"{x}\"")).collect();
        json::read_open(format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":5,"registries":["0x{}"],"senders":[{}]}}]}}"#, "42".repeat(20), s.join(",")).as_bytes()).expect("a basis")
    }

    #[test]
    fn a_judge_document_naming_another_key_or_missing_a_key_of_the_lineage_is_never_sent_by_the_desktop() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5b; 16], "judge");
        let key = signing_key(&d, &crate::account::Signer::of(&d, &me)).expect("the seat's key");
        let entry = format!("0x{}", "ab".repeat(32));
        let card = amanah::Card::default();
        let other = format!("0x{}", "11".repeat(20));
        let lawful = amanah::judge_doc(&me, 1, &entry, &me, basis(&[&me]), &card).expect("a document");
        assert_eq!(judge_doc_refused(&d, &me, &me, &lawful), None, "the document the law asks for is sent");
        let w = Wire::of_nodes(galeed_cli::chain::first().id, &["http://127.0.0.1:9"]).with_registry(format!("0x{}", "42".repeat(20)));
        for (doc, part) in [(amanah::judge_doc(&other, 1, &entry, &me, basis(&[&me]), &card).expect("a document"), n::J_JUDGE), (amanah::judge_doc(&me, 1, &entry, &me, basis(&[]), &card).expect("a document"), n::K_LINEAGE)] {
            let step = register(&d, &me, &key, &w, &doc);
            let named = galeed::answer::first_failed(n::R_DOC_FAMILY, part);
            assert!(!step.ok && step.says.contains(&named), "victim: a buyer who reads a judge document the judge's own desk should never have sent: {part} {step:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
