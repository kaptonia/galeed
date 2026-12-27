use crate::wire::{obj, s, why, Failed, Stop, Wire};
use galeed::audit::{self, VERDICT_COUNTED, VERDICT_VOID};
use galeed::hexform;
use galeed::json::Value;
use galeed_anchor::{abi as registry, split};
use galeed_payout::doc::Share;
use galeed_payout::law::Split;
use galeed_payout::reads::{self, Cases, Docs, Item, Place, SeatRead, Seated, Sent, Txs};
use galeed_roster as ro;
use galeed_venue::{abi, seat};
use std::collections::BTreeMap;

pub struct Reader<'a> {
    pub wire: &'a Wire,
    pub place: Place,
    pub from: u64,
    pub entries: &'a BTreeMap<String, Vec<u8>>,
}

pub fn topic(address: &str) -> Value {
    Value::Str(format!("0x{}{}", "0".repeat(24), address.trim_start_matches("0x")))
}

pub fn any_of(addresses: &[String]) -> Value {
    Value::Arr(addresses.iter().map(|a| topic(a)).collect())
}

pub fn twenty(a: &str) -> Option<[u8; 20]> {
    hexform::decode(a)?.try_into().ok()
}

fn word_of(a: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    out[12..].copy_from_slice(&twenty(a)?);
    Some(out)
}

fn held<T>(all: impl IntoIterator<Item = Result<T, Stop>>) -> Result<Vec<T>, Stop> {
    let (mut out, mut wait) = (Vec::new(), false);
    for x in all {
        match x {
            Ok(x) => out.push(x),
            Err(Stop::Wait) => wait = true,
            Err(e) => return Err(e),
        }
    }
    if wait { Err(Stop::Wait) } else { Ok(out) }
}

impl Reader<'_> {
    pub fn rows<T>(&self, item: Item, logs: &[Value], read: fn(&Value) -> Option<T>) -> Result<Vec<T>, Stop> {
        logs.iter().map(read).collect::<Option<_>>().ok_or_else(|| Stop::Unread(Failed::error(item, "a log that does not read")))
    }

    fn logs(&self, item: Item, address: Option<&str>, signature: &str, more: Vec<Value>) -> Result<Vec<Value>, Stop> {
        self.wire.logs(item, address, signature, more, self.from, self.place.block)
    }

    fn book(&self) -> Result<Option<&str>, Stop> {
        let Some(book) = self.place.book.as_deref() else { return Ok(None) };
        let Some(got) = self.wire.code_hash(Item::Book, book, self.place.block)? else { return Ok(None) };
        let want = galeed::literals::datum_text(galeed::literals::DATA_BOOK_CODE_HASH);
        if want.as_deref() == Some(got.as_str()) { Ok(Some(book)) } else { Err(Stop::Unread(Failed::error(Item::Book, got))) }
    }

    pub fn records(&self, addresses: &[String]) -> Result<ro::Logs, Stop> {
        let Some(book) = self.book()? else { return Ok(ro::Logs::default()) };
        let logs = reads::book_closure(addresses, |keys| {
            let all = any_of(keys);
            let ask = |sig: &str, more: Vec<Value>| self.logs(Item::Book, Some(book), sig, more);
            let got = held([ask(registry::BOOK_DECLARED, vec![all.clone()]), ask(registry::BOOK_ACCEDED, vec![all.clone()]), ask(registry::BOOK_ACCEDED, vec![Value::Null, all])])?;
            let mut out = ro::Logs { declarations: self.rows(Item::Book, &got[0], reads::declared)?, ..ro::Logs::default() };
            for rows in &got[1..] {
                reads::join(&mut out, ro::Logs { accessions: self.rows(Item::Book, rows, reads::acceded)?, ..ro::Logs::default() });
            }
            Ok(out)
        })?;
        match ro::Book::of(&logs).idle().first() {
            Some((b, i)) => Err(Stop::Unread(Failed::error(Item::Book, format!("{b}:{i}")))),
            None => Ok(logs),
        }
    }

    pub fn published(&self, item: Item, by: &[String]) -> Result<(ro::Logs, Txs), Stop> {
        if by.is_empty() {
            return Ok((ro::Logs::default(), Txs::new()));
        }
        let logs = self.logs(item, Some(&self.place.registry), registry::PUBLISHED, vec![any_of(by)])?;
        Ok((ro::Logs { publications: self.rows(item, &logs, reads::publication)?, ..ro::Logs::default() }, reads::txs(&logs)))
    }

    pub fn standing(&self, of: &str) -> Result<Vec<ro::Status>, Stop> {
        let logs = self.logs(Item::Documents, Some(&self.place.registry), registry::STATUS_CHANGED, vec![topic(of)])?;
        self.rows(Item::Documents, &logs, reads::standing)
    }

    pub fn seated_by(&self, keys: &[String], contract: Option<&str>) -> Result<Vec<(String, Seated)>, Stop> {
        let more = if keys.is_empty() { Vec::new() } else { vec![any_of(keys)] };
        if keys.is_empty() && contract.is_none() {
            return Ok(Vec::new());
        }
        let row = |l: &Value| Some((l.get("address")?.as_str()?.to_ascii_lowercase(), reads::seated(l)?));
        self.rows(Item::Seats, &self.logs(Item::Seats, contract, abi::SEATED, more)?, row)
    }

    pub fn account(&self, contract: &str, judge: &str, token: &str) -> Result<(String, String), Stop> {
        let bad = || Stop::Unread(Failed::error(Item::Seat, contract));
        let data = abi::call_words(abi::ACCOUNT_OF, &[word_of(judge).ok_or_else(bad)?, word_of(token).ok_or_else(bad)?]);
        let (to, amount) = seat::decode_account(&self.wire.call(Item::Seat, contract, &data, self.place.block)?).ok_or_else(bad)?;
        Ok((to.to_ascii_lowercase(), reads::uint_of(&amount).ok_or_else(bad)?))
    }

    pub fn standard(&self) -> Result<String, Stop> {
        Ok(self.wire.code_hash(Item::Split, galeed::literals::SPLIT_STANDARD, self.place.block)?.unwrap_or_else(split::no_code_hash))
    }

    pub fn terms(&self, at: &str) -> Result<(Vec<Share>, String), Stop> {
        let bad = || Stop::Unread(Failed::error(Item::Split, at));
        let data = split::terms_of_data(&twenty(at).ok_or_else(bad)?);
        let (rows, rest) = split::terms_answer(&self.wire.call(Item::Split, galeed::literals::SPLIT_STANDARD, &data, self.place.block)?).ok_or_else(bad)?;
        Ok((rows.iter().map(|(p, b)| Share { payee: hexform::encode(p), bps: u64::from(*b) }).collect(), hexform::encode(&rest)))
    }

    fn amount(&self, to: &str, data: &[u8]) -> Result<String, Stop> {
        let got = self.wire.call(Item::Split, to, data, self.place.block)?;
        reads::uint_of(&hexform::encode(&got)).ok_or_else(|| Stop::Unread(Failed::error(Item::Split, to)))
    }

    pub fn balance(&self, token: &str, who: &str) -> Result<String, Stop> {
        self.amount(token, &split::balance_data(&twenty(who).unwrap_or_default()))
    }

    pub fn owed(&self, at: &str, payee: &str, token: &str) -> Result<String, Stop> {
        self.amount(at, &split::owed_data(&twenty(payee).unwrap_or_default(), &twenty(token).unwrap_or_default()))
    }

    pub fn paid(&self, at: &str, token: &str, payee: &str) -> Result<String, Stop> {
        let logs = self.logs(Item::Split, Some(at), split::PAID, vec![topic(token), topic(payee)])?;
        let one = |l: &Value| reads::uint_of(l.get("data")?.as_str()?);
        Ok(self.rows(Item::Split, &logs, one)?.iter().fold(galeed_payout::num::ZERO.to_string(), |a, b| galeed_payout::num::sum(&a, b)))
    }

    fn anchor_row(&self, x: &Sent) -> Result<Value, Stop> {
        let (time, now) = (self.wire.block(x.block), self.wire.code(Item::Proofs, &x.sender, x.block));
        let before = if x.block == 0 { Ok(Vec::new()) } else { self.wire.code(Item::Proofs, &x.sender, x.block - 1) };
        let ((_, time), now, before) = (time?, now?, before?);
        let verdict = if now.is_empty() && before.is_empty() { VERDICT_COUNTED } else { VERDICT_VOID };
        let mut row = vec![("blockNumber", Value::Int(x.block)), ("blockTimestamp", Value::Int(time)), ("chainId", Value::Int(self.place.chain)), ("hash", s(&x.hash)), ("sender", s(&x.sender)), ("tx", s(&x.tx)), ("verdict", s(verdict))];
        row.extend(x.bytes.as_deref().map(|b| ("entry", s(&hexform::encode(b)))));
        Ok(obj(row))
    }
}

impl Docs for Reader<'_> {
    type Stop = Stop;

    fn place(&self) -> &Place {
        &self.place
    }

    fn stop(&self, item: Item, said: String) -> Stop {
        let entry = (item == Item::Root).then(|| said.clone());
        Stop::Unread(Failed { why: if entry.is_some() { why::ENTRY } else { why::ERROR }, entry, ..Failed::error(item, said) })
    }

    fn waits(&self, stop: &Stop) -> bool {
        *stop == Stop::Wait
    }

    fn identity(&self, address: &str) -> Result<(ro::Logs, Txs), Stop> {
        let mut logs = self.records(&[address.to_string()])?;
        let (docs, txs) = self.published(Item::Documents, &ro::record_keys(&logs, address))?;
        reads::join(&mut logs, docs);
        Ok((logs, txs))
    }

    fn consents(&self, brokers: &[String]) -> Result<(ro::Logs, Txs), Stop> {
        self.published(Item::Consents, brokers)
    }

    fn time(&self, block: u64) -> Result<u64, Stop> {
        self.wire.block(block).map(|b| b.1)
    }

    fn everyone(&self) -> Result<Vec<Sent>, Stop> {
        self.rows(Item::Anchors, &self.logs(Item::Anchors, Some(&self.place.registry), registry::ANCHORED, Vec::new())?, reads::sent)
    }

    fn ledger(&self, root: &str, senders: &[String], sent: &[Sent]) -> Result<audit::Input, Stop> {
        let rows = held(sent.iter().filter(|x| senders.contains(&x.sender)).map(|x| self.anchor_row(x)))?;
        let window = obj(vec![("chainId", Value::Int(self.place.chain)), ("fromBlock", Value::Int(0)), ("registries", Value::Arr(vec![s(&self.place.registry)])), ("senders", Value::Arr(senders.iter().map(|x| s(x)).collect())), ("toBlock", Value::Int(self.place.block))]);
        let input = obj(vec![("anchors", Value::Arr(rows)), ("basis", obj(vec![(audit::BASIS_CHAINS, Value::Arr(vec![window]))])), ("root", s(root))]);
        audit::read_input(&input).ok_or_else(|| self.stop(Item::Proofs, audit::NO_LABEL.to_string()))
    }
}

impl Cases for Reader<'_> {
    fn elsewhere(&self, id: &str) -> Result<Option<Vec<u8>>, Stop> {
        Ok(self.entries.get(id).cloned())
    }

    fn office(&self, _own: &[String], _address: &str) -> Result<Option<(u64, String)>, Stop> {
        Ok(None)
    }

    fn record_of(&self, judge: &str) -> Result<Vec<String>, Stop> {
        Ok(ro::record_keys(&self.records(&[judge.to_string()])?, judge))
    }

    fn seat(&self, contract: &str, at: &Seated) -> Result<SeatRead, Stop> {
        let data = abi::call_words(abi::SEAT_OF, &[at.case_id, abi::word_u64(at.seat)]);
        let x = seat::decode(&self.wire.call(Item::Seat, contract, &data, self.place.block)?);
        x.and_then(|x| {
            Some(SeatRead {
                judge: x.judge.to_ascii_lowercase(),
                amanah_hash: x.amanah_hash.to_ascii_lowercase(),
                parties: x.parties.iter().map(|p| p.to_ascii_lowercase()).collect(),
                token: x.token.to_ascii_lowercase(),
                accepted: x.accepted,
                standby_credited: reads::uint_of(&x.standby_credited)?,
                ruling_credited: reads::uint_of(&x.ruling_credited)?,
            })
        })
        .ok_or_else(|| Stop::Unread(Failed::error(Item::Seat, contract)))
    }

    fn payout(&self, contract: &str, judge: &str, token: &str) -> Result<Option<String>, Stop> {
        match self.account(contract, judge, token) {
            Ok((to, _)) => Ok(Some(to)),
            Err(Stop::Wait) => Err(Stop::Wait),
            Err(Stop::Unread(_)) => Ok(None),
        }
    }

    fn split(&self, payout: &str) -> Result<Split, Stop> {
        let code_hash = match self.standard() {
            Err(Stop::Wait) => return Err(Stop::Wait),
            got => got.ok(),
        };
        let fixed = match code_hash.as_deref().filter(|h| *h == galeed::literals::SPLIT_CODE_HASH).map(|_| self.terms(payout)) {
            Some(Err(Stop::Wait)) => return Err(Stop::Wait),
            got => got.and_then(Result::ok).map(|t| t.0),
        };
        Ok(Split { code_hash, fixed })
    }
}
