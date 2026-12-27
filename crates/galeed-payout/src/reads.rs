use crate::law::Split;
use galeed::audit;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_roster as ro;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    Head,
    Book,
    Documents,
    Consents,
    Times,
    Anchors,
    Proofs,
    Root,
    Venue,
    Seats,
    Seat,
    Judge,
    Split,
}

impl Item {
    pub fn word(self) -> &'static str {
        match self {
            Item::Head => "head",
            Item::Book => "book",
            Item::Documents => "documents",
            Item::Consents => "consents",
            Item::Times => "block-times",
            Item::Anchors => "anchors",
            Item::Proofs => "anchor-proofs",
            Item::Root => "ledger-root",
            Item::Venue => "venue-code",
            Item::Seats => "seated-logs",
            Item::Seat => "seat",
            Item::Judge => "seat-judge",
            Item::Split => "split",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub chain: u64,
    pub registry: String,
    pub book: Option<String>,
    pub block: u64,
}

pub type Txs = BTreeMap<(u64, u64), String>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sent {
    pub sender: String,
    pub hash: String,
    pub bytes: Option<Vec<u8>>,
    pub block: u64,
    pub tx: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    pub judge: String,
    pub case_id: [u8; 32],
    pub seat: u64,
    pub block: u64,
}

impl Seated {
    pub fn case(&self) -> String {
        hexform::encode(&self.case_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatRead {
    pub judge: String,
    pub amanah_hash: String,
    pub parties: Vec<String>,
    pub token: String,
    pub accepted: u64,
    pub standby_credited: String,
    pub ruling_credited: String,
}

pub trait Docs {
    type Stop: Clone;

    fn place(&self) -> &Place;
    fn stop(&self, item: Item, why: String) -> Self::Stop;
    fn waits(&self, stop: &Self::Stop) -> bool {
        let _ = stop;
        false
    }
    fn identity(&self, address: &str) -> Result<(ro::Logs, Txs), Self::Stop>;
    fn consents(&self, brokers: &[String]) -> Result<(ro::Logs, Txs), Self::Stop>;
    fn times_ahead(&self, blocks: &[u64]) {
        let _ = blocks;
    }
    fn time(&self, block: u64) -> Result<u64, Self::Stop>;
    fn everyone(&self) -> Result<Vec<Sent>, Self::Stop>;
    fn ledger(&self, root: &str, senders: &[String], sent: &[Sent]) -> Result<audit::Input, Self::Stop>;
}

pub trait Cases: Docs {
    fn elsewhere(&self, id: &str) -> Result<Option<Vec<u8>>, Self::Stop>;
    fn office(&self, own: &[String], address: &str) -> Result<Option<(u64, String)>, Self::Stop>;
    fn record_of(&self, judge: &str) -> Result<Vec<String>, Self::Stop>;
    fn seats_ahead(&self, contract: &str, seats: &[&Seated]) {
        let _ = (contract, seats);
    }
    fn seat(&self, contract: &str, at: &Seated) -> Result<SeatRead, Self::Stop>;
    fn payout(&self, contract: &str, judge: &str, token: &str) -> Result<Option<String>, Self::Stop>;
    fn split(&self, payout: &str) -> Result<Split, Self::Stop>;
}

pub fn quantity(s: &str) -> Option<u64> {
    let d = s.strip_prefix("0x")?;
    (!d.is_empty() && d.len() <= 16).then(|| u64::from_str_radix(d, 16).ok()).flatten().filter(|n| *n <= json::INT_MAX)
}

pub fn bytes_of(v: &Value) -> Option<Vec<u8>> {
    hexform::decode_digits(v.as_str()?.strip_prefix("0x")?.to_ascii_lowercase().as_bytes())
}

pub fn position(l: &Value) -> Option<(u64, u64)> {
    Some((quantity(l.get("blockNumber")?.as_str()?)?, quantity(l.get("logIndex")?.as_str()?)?))
}

pub fn topics(l: &Value) -> Option<Vec<[u8; 32]>> {
    l.get("topics")?.as_arr()?.iter().map(|t| bytes_of(t)?.try_into().ok()).collect()
}

pub fn address_in(word: &[u8]) -> Option<String> {
    (word.len() == 32 && word[..12].iter().all(|x| *x == 0)).then(|| hexform::encode(&word[12..]))
}

fn small(word: &[u8]) -> Option<u64> {
    (word.len() == 32 && word[..24].iter().all(|b| *b == 0)).then(|| word[24..].iter().fold(0, |a, b| (a << 8) | u64::from(*b)))
}

fn tx_of(l: &Value) -> Option<String> {
    l.get("transactionHash")?.as_str().map(str::to_ascii_lowercase).filter(|t| hexform::is_hex32(t))
}

pub fn one_bytes(data: &[u8]) -> Option<Vec<u8>> {
    let word = |i: usize| data.get(i * 32..(i + 1) * 32);
    if small(word(0)?)? != 32 {
        return None;
    }
    let len = usize::try_from(small(word(1)?)?).ok()?;
    let end = 64usize.checked_add(len)?;
    let rest = data.get(end..)?;
    (rest.len() == len.div_ceil(32) * 32 - len && rest.iter().all(|b| *b == 0)).then(|| data[64..end].to_vec())
}

pub fn publication(l: &Value) -> Option<ro::Publication> {
    let (block_number, log_index) = position(l)?;
    let t = topics(l)?;
    Some(ro::Publication { emitter: address_in(t.get(1)?)?, block_number, log_index, document: one_bytes(&bytes_of(l.get("data")?)?)?, word: hexform::encode(t.get(2)?) })
}

pub fn standing(l: &Value) -> Option<ro::Status> {
    let (block_number, log_index) = position(l)?;
    let t = topics(l)?;
    let active = match small(&bytes_of(l.get("data")?)?)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    Some(ro::Status { emitter: address_in(t.get(1)?)?, block_number, log_index, active })
}

pub fn declared(l: &Value) -> Option<ro::Declaration> {
    let (block_number, log_index) = position(l)?;
    let t = topics(l)?;
    Some(ro::Declaration { emitter: address_in(t.get(1)?)?, block_number, log_index, to: address_in(t.get(2)?)? })
}

pub fn acceded(l: &Value) -> Option<ro::Accession> {
    let (block_number, log_index) = position(l)?;
    let t = topics(l)?;
    Some(ro::Accession { emitter: address_in(t.get(2)?)?, block_number, log_index, holder: address_in(t.get(1)?)?, root: address_in(t.get(3)?)? })
}

pub fn sent(l: &Value) -> Option<Sent> {
    let (block, _) = position(l)?;
    let t = topics(l)?;
    let hash = t.get(2)?;
    Some(Sent { sender: address_in(t.get(1)?)?, hash: hexform::encode(hash), bytes: galeed::kit::carried_anchor(&bytes_of(l.get("data")?)?, hash), block, tx: tx_of(l)? })
}

pub fn seated(l: &Value) -> Option<Seated> {
    let (block, _) = position(l)?;
    let t = topics(l)?;
    Some(Seated { judge: address_in(t.get(1)?)?, case_id: *t.get(2)?, seat: small(&bytes_of(l.get("data")?)?)?, block })
}

pub fn txs(logs: &[Value]) -> Txs {
    logs.iter().filter_map(|l| Some((position(l)?, tx_of(l)?))).collect()
}

pub fn join(logs: &mut ro::Logs, more: ro::Logs) {
    let mut at: BTreeSet<(u64, u64)> = logs.publications.iter().map(|p| (p.block_number, p.log_index)).chain(logs.statuses.iter().map(|s| (s.block_number, s.log_index))).chain(logs.declarations.iter().map(|d| (d.block_number, d.log_index))).chain(logs.accessions.iter().map(|a| (a.block_number, a.log_index))).collect();
    logs.publications.extend(more.publications.into_iter().filter(|p| at.insert((p.block_number, p.log_index))));
    logs.statuses.extend(more.statuses.into_iter().filter(|p| at.insert((p.block_number, p.log_index))));
    logs.declarations.extend(more.declarations.into_iter().filter(|p| at.insert((p.block_number, p.log_index))));
    logs.accessions.extend(more.accessions.into_iter().filter(|p| at.insert((p.block_number, p.log_index))));
}

pub fn book_closure<E>(addresses: &[String], mut ask: impl FnMut(&[String]) -> Result<ro::Logs, E>) -> Result<ro::Logs, E> {
    let mut logs = ro::Logs::default();
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut next: Vec<String> = addresses.iter().map(|a| a.to_ascii_lowercase()).collect();
    loop {
        next.retain(|a| asked.insert(a.clone()));
        if next.is_empty() {
            return Ok(logs);
        }
        let more = ask(&next)?;
        next = more.declarations.iter().map(|d| d.to.clone()).chain(more.accessions.iter().flat_map(|a| [a.holder.clone(), a.emitter.clone()])).collect();
        join(&mut logs, more);
    }
}

pub fn uint_of(raw: &str) -> Option<String> {
    let v = raw.trim();
    if crate::num::is_uint(v) {
        return Some(v.to_string());
    }
    let bytes = hexform::decode_digits(v.strip_prefix("0x")?.to_ascii_lowercase().as_bytes()).filter(|b| b.len() == 32)?;
    Some(crate::num::of_be(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(topics: &[&str], data: &str) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        Value::Obj(vec![("blockNumber".into(), s("0x10")), ("logIndex".into(), s("0x2")), ("data".into(), s(data)), ("topics".into(), Value::Arr(topics.iter().map(|t| s(t)).collect())), ("transactionHash".into(), s(&format!("0x{}", "ab".repeat(32))))])
    }

    fn word(tail: &str) -> String {
        format!("0x{tail:0>64}")
    }

    #[test]
    fn a_log_that_is_not_the_events_own_shape_is_read_as_nothing() {
        let (sig, judge, case) = (word("1"), word(&"e1".repeat(20)), word("ca5e"));
        let good = log(&[&sig, &judge, &case], &word("3"));
        assert_eq!(seated(&good).map(|s| (s.seat, s.block, s.judge)), Some((3, 16, format!("0x{}", "e1".repeat(20)))));
        for bad in [log(&[&sig, &format!("0x{}", "ff".repeat(32)), &case], &word("3")), log(&[&sig, &judge], &word("3")), log(&[&sig, &judge, &case], "0x03"), log(&[&sig, &judge, &case], &format!("0x{}", "ff".repeat(32)))] {
            assert_eq!(seated(&bad), None, "victim: a broker shown a seat that no venue seated: {bad:?}");
        }
        let doc = format!("0x{}{}{}", &word("20")[2..], &word("2")[2..], format!("6869{}", "00".repeat(30)));
        assert_eq!(publication(&log(&[&sig, &judge, &case], &doc)).map(|p| (p.document, p.log_index)), Some((b"hi".to_vec(), 2)));
        assert!(publication(&log(&[&sig, &judge, &case], &format!("{doc}00"))).is_none());
    }

    #[test]
    fn an_amount_in_words_and_in_digits_is_the_same_amount() {
        assert_eq!(uint_of(&word("ff")).as_deref(), Some("255"));
        assert_eq!(uint_of("255").as_deref(), Some("255"));
        assert_eq!(uint_of(&format!("0x{}", "ff".repeat(32))).map(|s| s.len()), Some(78));
        assert_eq!((uint_of("0x01"), uint_of("-1")), (None, None));
    }
}
