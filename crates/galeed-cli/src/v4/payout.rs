use super::*;
pub use galeed_payout::check::{covenant_here, declares, entry_of_key, family, publishes as publishes_payouts, senders_of, GuildRead, JudgeRead};
use galeed_payout::check;
use galeed_payout::doc;
use galeed_payout::law;
pub use galeed_payout::reads::{uint_of, Item, Place, SeatRead, Seated, Sent, Txs};
use galeed_payout::reads::{self, Cases, Docs};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    Read(read::ReadError),
    Face(Value),
    Reading(galeed_chain::consensus::Reading),
    Said(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub item: Item,
    pub cause: Cause,
}

impl Unread {
    pub fn said(item: Item, why: impl Into<String>) -> Unread {
        Unread { item, cause: Cause::Said(why.into()) }
    }

    pub fn face(item: Item) -> impl Fn(Value) -> Unread {
        move |f| Unread { item, cause: Cause::Face(f) }
    }

    pub fn read(item: Item) -> impl Fn(read::ReadError) -> Unread {
        move |e| Unread { item, cause: Cause::Read(e) }
    }
}

pub struct Pinned {
    pub place: Place,
    _round: galeed_chain::phase::Round,
}

pub fn pinned(net: &Net, eps: &Endpoints, chain: u64, registry: &str) -> Result<Pinned, Unread> {
    let round = galeed_chain::phase::open();
    let (block, _) = galeed_chain::consensus::head_block(&net.wire, eps, chain).map_err(|e| Unread { item: Item::Head, cause: Cause::Reading(e.reading()) })?;
    pin_here(chain, block);
    Ok(Pinned { place: Place { chain, registry: lower(registry), book: crate::chain::book_at(chain).map(|(b, _)| lower(&b)), block }, _round: round })
}

fn pin_here(chain: u64, block: u64) {
    galeed_chain::phase::landed(chain, block);
}


fn consents_of(net: &Net, eps: &Endpoints, place: &Place, brokers: &[String]) -> Result<ro::Logs, Unread> {
    if brokers.is_empty() {
        return Ok(ro::Logs::default());
    }
    registry_docs(net, eps, place.chain, &place.registry, brokers, eps.start(place.chain)).map(|(l, _)| l).map_err(Unread::face(Item::Consents))
}


pub type Bytes<'a> = &'a dyn Fn(&str) -> Result<Option<Vec<u8>>, Unread>;
pub type Offices<'a> = &'a dyn Fn(&[String], &str) -> Result<Option<(u64, String)>, Unread>;

#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub net: &'a Net,
    pub eps: &'a Endpoints,
    pub place: &'a Place,
    pub bytes: Option<Bytes<'a>>,
    pub offices: Option<Offices<'a>>,
}

impl<'a> Line<'a> {
    pub fn of(net: &'a Net, eps: &'a Endpoints, place: &'a Place) -> Line<'a> {
        Line { net, eps, place, bytes: None, offices: None }
    }
}

impl Docs for Line<'_> {
    type Stop = Unread;

    fn place(&self) -> &Place {
        self.place
    }

    fn stop(&self, item: Item, why: String) -> Unread {
        Unread::said(item, why)
    }

    fn identity(&self, address: &str) -> Result<(ro::Logs, Txs), Unread> {
        let (chain, registry) = (self.place.chain, &self.place.registry);
        let (got, txs) = with_txs(|| identity_logs(self.net, self.eps, chain, registry, self.eps.start(chain), std::slice::from_ref(&address.to_string())));
        Ok((got.map_err(Unread::face(Item::Documents))?.0, txs))
    }

    fn consents(&self, brokers: &[String]) -> Result<(ro::Logs, Txs), Unread> {
        let (got, txs) = with_txs(|| consents_of(self.net, self.eps, self.place, brokers));
        Ok((got?, txs))
    }

    fn times_ahead(&self, blocks: &[u64]) {
        galeed_chain::chaintime::times_ahead(&self.net.wire, self.eps, self.place.chain, blocks);
    }

    fn time(&self, block: u64) -> Result<u64, Unread> {
        crate::papers::kept_block_time(self.net, self.eps, self.place.chain, block, &[]).ok_or_else(|| Unread::said(Item::Times, block.to_string()))
    }

    fn everyone(&self) -> Result<Vec<Sent>, Unread> {
        sent_by_everyone(self.net, self.eps, self.place)
    }

    fn ledger(&self, root: &str, senders: &[String], _sent: &[Sent]) -> Result<audit::Input, Unread> {
        let basis = crate::basisgen::reader_window(self.place.chain, &self.place.registry, senders, self.place.block);
        match ledger::scan_input(self.net, &basis, root).map_err(|m| Unread::said(Item::Proofs, m.text()))? {
            ledger::Scanned::Input { value, .. } => audit::read_input(&value).ok_or_else(|| Unread::said(Item::Proofs, audit::NO_LABEL)),
            ledger::Scanned::Failed(face) => Err(Unread::face(Item::Proofs)(face)),
        }
    }
}

impl Cases for Line<'_> {
    fn elsewhere(&self, id: &str) -> Result<Option<Vec<u8>>, Unread> {
        self.bytes.map_or(Ok(None), |b| from_elsewhere(b, id))
    }

    fn office(&self, own: &[String], address: &str) -> Result<Option<(u64, String)>, Unread> {
        self.offices.map_or(Ok(None), |o| o(own, address))
    }

    fn record_of(&self, judge: &str) -> Result<Vec<String>, Unread> {
        let (net, eps, chain) = (self.net, self.eps, self.place.chain);
        let Some((book, from)) = crate::chain::book_at(chain) else { return Ok(vec![judge.to_string()]) };
        if !book_present(net, eps, chain, &book).map_err(Unread::face(Item::Book))? {
            return Ok(vec![judge.to_string()]);
        }
        let (logs, _) = book_records(net, eps, chain, &book, &[judge.to_string()], from).map_err(Unread::face(Item::Book))?;
        Ok(ro::record_keys(&logs, judge))
    }

    fn seats_ahead(&self, contract: &str, seats: &[&Seated]) {
        read::faces_together(&self.net.wire, self.eps, self.place.chain, &seats.iter().map(|s| (contract.to_string(), s.case_id, s.seat)).collect::<Vec<_>>());
    }

    fn seat(&self, contract: &str, at: &Seated) -> Result<SeatRead, Unread> {
        let x = read::seat_of(&self.net.wire, self.eps, self.place.chain, contract, &at.case_id, at.seat).map_err(Unread::read(Item::Seat))?.value;
        seat_read(&x).ok_or_else(|| Unread::said(Item::Seat, check::UNREADABLE))
    }

    fn payout(&self, contract: &str, judge: &str, token: &str) -> Result<Option<String>, Unread> {
        Ok(read::account_of(&self.net.wire, self.eps, self.place.chain, contract, judge, token).ok().map(|a| lower(&a.value.0)))
    }

    fn split(&self, payout: &str) -> Result<law::Split, Unread> {
        Ok(split_read(self.net, self.eps, self.place.chain, payout))
    }
}

pub fn seat_read(x: &galeed_venue::seat::Seat) -> Option<SeatRead> {
    Some(SeatRead {
        judge: lower(&x.judge),
        amanah_hash: lower(&x.amanah_hash),
        parties: x.parties.iter().map(|p| lower(p)).collect(),
        token: lower(&x.token),
        accepted: x.accepted,
        standby_credited: uint_of(&x.standby_credited)?,
        ruling_credited: uint_of(&x.ruling_credited)?,
    })
}

pub fn read_guild_payouts(net: &Net, eps: &Endpoints, place: &Place, address: &str) -> Result<GuildRead, Unread> {
    check::read_guild(&Line::of(net, eps, place), address)
}

pub fn read_judge_payouts(net: &Net, eps: &Endpoints, place: &Place, root: &str, sent: &[Sent]) -> Result<JudgeRead, Unread> {
    check::read_judge(&Line::of(net, eps, place), root, sent)
}

fn anchored_ask<'a>(eps: &Endpoints, place: &'a Place) -> read::LogQuery<'a> {
    read::LogQuery { contract: &place.registry, signature: rabi::ANCHORED, from_block: eps.start(place.chain), to_block: Some(place.block), ..read::LogQuery::default() }
}

fn anchored(net: &Net, eps: &Endpoints, place: &Place, q: &read::LogQuery) -> Result<Vec<Sent>, Unread> {
    let got = read::events(&net.wire, eps, place.chain, q).map_err(Unread::read(Item::Anchors))?;
    if super::fetch::round_stops(&got.value) {
        return Err(Unread::said(Item::Anchors, n::REGISTRY_LOG_UNREADABLE));
    }
    got.value.ours.iter().map(reads::sent).collect::<Option<Vec<_>>>().ok_or_else(|| Unread::said(Item::Anchors, n::REGISTRY_LOG_UNREADABLE))
}

pub fn sent_by_everyone(net: &Net, eps: &Endpoints, place: &Place) -> Result<Vec<Sent>, Unread> {
    anchored(net, eps, place, &read::LogQuery { subject: read::Position::Wide(galeed_chain::logs::Wide::OneEvent), ..anchored_ask(eps, place) })
}


pub fn sent_of_entries(net: &Net, eps: &Endpoints, place: &Place, ids: &[String]) -> Result<Vec<Sent>, Unread> {
    let ids: Vec<String> = ids.iter().map(|i| lower(i)).collect::<BTreeSet<_>>().into_iter().collect();
    let asks: Vec<read::LogQuery> = ids.chunks(galeed_chain::scan::SUBJECT_GROUP).map(|group| read::LogQuery { second: group, subject: read::Position::Second, ..anchored_ask(eps, place) }).collect();
    read::events_ahead(&net.wire, eps, place.chain, &asks.iter().collect::<Vec<_>>());
    let mut out = Vec::new();
    for q in &asks {
        out.extend(anchored(net, eps, place, q)?);
    }
    Ok(out)
}

fn sent_by(net: &Net, eps: &Endpoints, place: &Place, keys: &[String]) -> Result<Vec<Sent>, Unread> {
    let topics: Vec<String> = keys.iter().filter_map(|k| read::address_topic(k)).collect();
    let mut out = Vec::new();
    for group in topics.chunks(galeed_chain::scan::SUBJECT_GROUP) {
        out.extend(anchored(net, eps, place, &read::LogQuery { firsts: group, ..anchored_ask(eps, place) })?);
    }
    Ok(out)
}

pub fn sent_of_ledger(net: &Net, eps: &Endpoints, place: &Place, root: &str, ids: &[String]) -> Result<Vec<Sent>, Unread> {
    let mut out = sent_of_entries(net, eps, place, ids)?;
    let mut asked: BTreeSet<String> = BTreeSet::new();
    loop {
        let fresh: Vec<String> = family(root, &out).into_iter().filter(|k| asked.insert(k.clone())).collect();
        if fresh.is_empty() {
            break;
        }
        out.extend(sent_by(net, eps, place, &fresh)?);
    }
    let known: BTreeSet<String> = ids.iter().map(|i| lower(i)).collect();
    let new: Vec<String> = out.iter().map(|s| s.hash.clone()).filter(|h| !known.contains(h)).collect::<BTreeSet<_>>().into_iter().collect();
    out.extend(sent_of_entries(net, eps, place, &new)?);
    out.sort();
    out.dedup();
    Ok(out)
}


pub fn from_elsewhere(elsewhere: &dyn Fn(&str) -> Result<Option<Vec<u8>>, Unread>, id: &str) -> Result<Option<Vec<u8>>, Unread> {
    elsewhere(id)
}


pub fn seated_on(net: &Net, eps: &Endpoints, place: &Place, contract: &str) -> Result<Vec<Seated>, Unread> {
    let q = read::LogQuery { contract, signature: galeed_venue::abi::SEATED, subject: read::Position::Wide(galeed_chain::logs::Wide::OneEvent), from_block: eps.start(place.chain), to_block: Some(place.block), ..read::LogQuery::default() };
    let got = read::events(&net.wire, eps, place.chain, &q).map_err(Unread::read(Item::Seats))?;
    if super::fetch::round_stops(&got.value) {
        return Err(Unread::said(Item::Seats, n::REGISTRY_LOG_UNREADABLE));
    }
    got.value.ours.iter().map(reads::seated).collect::<Option<Vec<_>>>().ok_or_else(|| Unread::said(Item::Seats, n::REGISTRY_LOG_UNREADABLE))
}


pub fn split_code(net: &Net, eps: &Endpoints, chain: u64) -> Option<String> {
    galeed_venue::split::standard_code(&net.wire, eps, chain).ok().map(|s| s.value)
}

pub fn split_fixed(net: &Net, eps: &Endpoints, chain: u64, payout: &str) -> Option<Vec<doc::Share>> {
    let at: [u8; 20] = hexform::decode(&lower(payout))?.try_into().ok()?;
    let (rows, _) = galeed_venue::split::terms_of(&net.wire, eps, chain, &at).ok()?.value;
    Some(rows.iter().map(|(p, b)| doc::Share { payee: hexform::encode(p), bps: u64::from(*b) }).collect())
}

pub fn split_read(net: &Net, eps: &Endpoints, chain: u64, payout: &str) -> law::Split {
    let code_hash = split_code(net, eps, chain);
    let fixed = code_hash.as_deref().filter(|h| *h == galeed::literals::SPLIT_CODE_HASH).and_then(|_| split_fixed(net, eps, chain, payout));
    law::Split { code_hash, fixed }
}
