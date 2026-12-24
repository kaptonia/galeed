use crate::doc::{self, Body, Referral, Share};
use crate::guild::{self, Guild};
use crate::law::{self, Answer, Cover, Seat, Split, Verdict};
use crate::publisher::{Dated, Placed, Position, Publisher};
use crate::reads::{join, Cases, Docs, Item, SeatRead, Seated, Sent, Txs};
use crate::root::{self, Stopped, Trail};
use galeed::{audit, body, envelope};
use galeed::json::Value;
use galeed_roster as ro;
use std::collections::{BTreeMap, BTreeSet};

pub const UNREADABLE: &str = "cases.chain-unread";

pub fn declares(sent: &[Sent]) -> bool {
    sent.iter().filter_map(|s| s.bytes.as_deref()).any(|b| envelope::accept(b).is_ok_and(|e| e.body_of_type(crate::KIND).is_some()))
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str()
}

fn signed_by(b: &[u8]) -> Option<String> {
    let e = envelope::accept(b).ok()?;
    text(&e.value, envelope::KEY_JUDGE).map(str::to_string)
}

pub fn family(root: &str, sent: &[Sent]) -> BTreeSet<String> {
    let handed: Vec<(String, String)> = sent
        .iter()
        .filter_map(|s| s.bytes.as_deref())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| Some((text(&e.value, envelope::KEY_JUDGE)?.to_string(), text(e.body_of_type(body::SUCCESSION)?, ro::key::TO)?.to_string())))
        .collect();
    let mut keys = BTreeSet::from([root.to_string()]);
    while let Some((_, to)) = handed.iter().find(|(by, to)| keys.contains(by) && !keys.contains(to)) {
        keys.insert(to.clone());
    }
    keys
}

pub fn senders_of(keys: &BTreeSet<String>, sent: &[Sent]) -> Vec<String> {
    let theirs: BTreeSet<&String> = sent.iter().filter(|s| s.bytes.as_deref().and_then(signed_by).is_some_and(|j| keys.contains(&j))).map(|s| &s.hash).collect();
    let mut out: BTreeSet<String> = sent.iter().filter(|s| theirs.contains(&s.hash)).map(|s| s.sender.clone()).collect();
    out.extend(keys.iter().cloned());
    out.into_iter().collect()
}

pub fn covenant_here<'a>(sent: &'a [Sent], word: &str) -> Option<&'a Vec<u8>> {
    sent.iter().filter(|s| s.hash == word).find_map(|s| s.bytes.as_ref()).filter(|b| envelope::accept(b).is_ok())
}

pub fn entry_of_key<'a>(sent: &'a [Sent], key: &str) -> Option<&'a str> {
    let mut theirs: Vec<(u64, &str)> = Vec::new();
    for s in sent {
        let Some(e) = s.bytes.as_deref().and_then(|b| envelope::accept(b).ok()) else { continue };
        let seq = e.value.get(envelope::KEY_SEQ).and_then(Value::as_int).unwrap_or(0);
        let named = e.body_of_type(body::SUCCESSION).and_then(|b| text(b, ro::key::TO)) == Some(key);
        if named || text(&e.value, envelope::KEY_JUDGE) == Some(key) {
            theirs.push((seq, s.hash.as_str()));
        }
    }
    theirs.into_iter().min().map(|(_, h)| h)
}

fn dated<D: Docs>(r: &D, logs: ro::Logs) -> Result<Dated, D::Stop> {
    let blocks: BTreeSet<u64> = logs.publications.iter().filter(|p| doc::of_kind(&p.document)).map(|p| p.block_number).collect();
    r.times_ahead(&blocks.iter().copied().collect::<Vec<_>>());
    let mut known: BTreeMap<u64, u64> = BTreeMap::new();
    let mut held = None;
    for b in blocks {
        match r.time(b) {
            Ok(t) => {
                known.insert(b, t);
            }
            Err(e) if r.waits(&e) => held = Some(e),
            Err(e) => return Err(e),
        }
    }
    held.map_or(Ok(()), Err)?;
    Dated::of(logs, |p| known.get(&p.block_number).copied().ok_or_else(|| r.stop(Item::Times, p.block_number.to_string())))
}

fn brokers_of<'a>(declarations: impl IntoIterator<Item = &'a Placed<Referral>> + Clone) -> Vec<String> {
    let replaced: BTreeSet<&String> = declarations.clone().into_iter().filter_map(|d| d.doc.replaces.as_ref()).collect();
    declarations.into_iter().filter(|d| replaced.contains(&d.id)).map(|d| d.doc.broker.clone()).collect::<BTreeSet<_>>().into_iter().collect()
}

#[derive(Clone, Debug)]
pub struct GuildRead {
    pub guild: Guild,
    pub dated: Dated,
    pub txs: Txs,
}

pub fn read_guild<D: Docs>(r: &D, address: &str) -> Result<GuildRead, D::Stop> {
    let (address, chain) = (address.to_ascii_lowercase(), r.place().chain);
    let (mut logs, mut txs) = r.identity(&address)?;
    let first = Guild::of(&Dated { logs: logs.clone(), times: BTreeMap::new() }, &address, chain);
    let brokers = brokers_of(first.keys.iter().flat_map(|k| &k.publisher.declarations).collect::<Vec<_>>());
    if !brokers.is_empty() {
        let (more, more_txs) = r.consents(&brokers)?;
        join(&mut logs, more);
        txs.extend(more_txs);
    }
    let dated = dated(r, logs)?;
    Ok(GuildRead { guild: Guild::of(&dated, &address, chain), dated, txs })
}

pub fn members(d: &Dated) -> BTreeSet<String> {
    d.logs
        .publications
        .iter()
        .filter_map(|p| match ro::decode(p) {
            Ok(ro::Doc::Roster(r)) if r.guild == p.emitter => Some(r.judges),
            _ => None,
        })
        .flatten()
        .collect()
}

pub struct GuildAsked {
    pub read: GuildRead,
    pub apart: Option<(u64, GuildRead)>,
}

pub fn ask_guild<C: Cases>(r: &C, address: &str) -> Result<GuildAsked, C::Stop> {
    let address = address.to_ascii_lowercase();
    let read = read_guild(r, &address)?;
    let own: Vec<String> = read.guild.keys.iter().map(|k| k.address.clone()).collect();
    Ok(match r.office(&own, &address)? {
        None => GuildAsked { read, apart: None },
        Some((on, now)) => GuildAsked { read: read_guild(r, &now)?, apart: Some((on, read)) },
    })
}

pub struct JudgeRead {
    pub root: String,
    pub keys: BTreeSet<String>,
    pub input: audit::Input,
    pub publisher: Publisher,
    pub dated: Dated,
}

pub fn read_judge<D: Docs>(r: &D, root: &str, sent: &[Sent]) -> Result<JudgeRead, D::Stop> {
    let (keys, chain) = (family(root, sent), r.place().chain);
    let input = r.ledger(root, &senders_of(&keys, sent), sent)?;
    if let Some(x) = input.anchors.iter().find(|x| x.verdict == audit::Verdict::Unproven && keys.contains(&x.sender)) {
        return Err(r.stop(Item::Proofs, format!("{}:{}", audit::VERDICT_UNPROVEN, x.hash)));
    }
    let brokers = brokers_of(&Publisher::judge(&Dated::default(), &input, chain).declarations);
    let consents = if brokers.is_empty() { ro::Logs::default() } else { r.consents(&brokers)?.0 };
    let dated = dated(r, consents)?;
    let publisher = Publisher::judge(&dated, &input, chain);
    Ok(JudgeRead { root: root.to_string(), keys, input, publisher, dated })
}

pub fn walk<C: Cases>(r: &C, covenant: &str, sent: &[Sent]) -> Result<Trail, C::Stop> {
    let here: BTreeMap<&str, &Vec<u8>> = sent.iter().filter_map(|s| Some((s.hash.as_str(), s.bytes.as_ref()?))).collect();
    let got = root::walk(covenant, |id| match here.get(id) {
        Some(b) => Ok(Some((*b).clone())),
        None => r.elsewhere(id),
    });
    got.map_err(|e| match e {
        Stopped::Missing(id) => r.stop(Item::Root, id),
        Stopped::Unread(_, u) => u,
    })
}

#[derive(Clone, Debug)]
pub struct Facts {
    pub case: String,
    pub number: u64,
    pub token: String,
    pub seat: Seat,
}

pub struct At<'a> {
    pub contract: &'a str,
    pub code: &'a str,
}

pub fn law_seat(at: &At, read: &SeatRead, block: u64, others: Vec<u64>) -> Seat {
    Seat {
        contract: at.contract.to_ascii_lowercase(),
        code_hash: at.code.to_ascii_lowercase(),
        judge: read.judge.clone(),
        amanah_hash: read.amanah_hash.clone(),
        parties: read.parties.clone(),
        standby_credited: read.standby_credited.clone(),
        ruling_credited: read.ruling_credited.clone(),
        block_number: block,
        block_timestamp: 0,
        accepted: read.accepted,
        payout: None,
        others,
    }
}

pub fn others_of(all: &[Seated], s: &Seated) -> Vec<u64> {
    all.iter().filter(|o| o.judge == s.judge && *o != s).map(|o| o.block).collect()
}

pub fn outline<C: Cases>(r: &C, at: &At, s: &Seated, others: Vec<u64>) -> Result<Facts, C::Stop> {
    let read = r.seat(at.contract, s)?;
    if read.judge != s.judge {
        return Err(r.stop(Item::Judge, format!("{} {}", read.judge, s.judge)));
    }
    Ok(Facts { case: s.case(), number: s.seat, token: read.token.clone(), seat: law_seat(at, &read, s.block, others) })
}

fn whole<C: Cases>(r: &C, f: &mut Facts) -> Result<(), C::Stop> {
    let (time, payout) = (r.time(f.seat.block_number), r.payout(&f.seat.contract, &f.seat.judge, &f.token));
    (f.seat.block_timestamp, f.seat.payout) = (time?, payout?);
    Ok(())
}

pub struct Judged {
    pub facts: Facts,
    pub answer: Answer,
    pub under: Option<String>,
    pub on_roster: Option<bool>,
    pub txs: (Option<String>, Option<String>),
    pub split: Split,
}

fn split_for<C: Cases>(r: &C, covers: &[&Cover], payout: Option<&str>) -> Result<Split, C::Stop> {
    let asks = covers.iter().any(|c| c.destinations().iter().any(|d| matches!(d, law::Destination::Table(_))));
    match payout.filter(|p| asks && *p != ro::ZERO) {
        Some(p) => r.split(p),
        None => Ok(Split::default()),
    }
}

pub fn judged_guild<C: Cases>(r: &C, g: &GuildRead, f: Facts, record: &[String]) -> Result<Judged, C::Stop> {
    let covers: Vec<Cover> = g.guild.covers(&f.seat).into_iter().map(|(_, c)| c).collect();
    let split = split_for(r, &covers.iter().collect::<Vec<_>>(), f.seat.payout.as_deref())?;
    let Some(u) = g.guild.worst(&f.seat, &split) else {
        let answer = law::verdict(&g.guild.first().publisher, &f.seat, &split);
        return Ok(Judged { facts: f, answer, under: None, on_roster: None, txs: (None, None), split });
    };
    let at = |p: &Position| g.txs.get(&(p.0, p.1)).cloned();
    let txs = match &u.answer.cover {
        Some(Cover::Referral { note, in_force, .. }) => (at(&in_force.position), at(&note.position)),
        Some(Cover::Dues { declaration, .. }) => (at(&declaration.position), None),
        None => (None, None),
    };
    Ok(Judged { on_roster: guild::listed(&g.dated, &u.key.address, f.seat.block_number, record), under: Some(u.key.address.clone()), answer: u.answer, facts: f, txs, split })
}

pub fn judged_named<C: Cases>(r: &C, read: &JudgeRead, f: Facts) -> Result<Judged, C::Stop> {
    let cover = law::cover(&read.publisher, &f.seat);
    let split = split_for(r, &cover.iter().collect::<Vec<_>>(), f.seat.payout.as_deref())?;
    let at = |id: &str, block: u64| read.input.anchors.iter().filter(|a| a.hash == id && a.block_number == block).map(|a| a.tx.clone()).min();
    let txs = match &cover {
        Some(Cover::Referral { note, in_force, .. }) => (at(&in_force.id, in_force.position.0), at(&note.id, note.position.0)),
        _ => (None, None),
    };
    let answer = law::verdict(&read.publisher, &f.seat, &split);
    Ok(Judged { facts: f, answer, under: None, on_roster: None, txs, split })
}

pub struct Case<S> {
    pub contract: String,
    pub at: Seated,
    pub root: Option<String>,
    pub apart: Option<(u64, Judged)>,
    pub got: Result<Judged, S>,
}

pub fn guild_cases<C: Cases>(r: &C, g: &GuildAsked, at: &At, all: &[Seated], asked: &[&Seated], every: bool) -> Vec<Case<C::Stop>> {
    r.seats_ahead(at.contract, asked);
    let one = |s: &Seated| -> Result<Option<(Judged, Option<(u64, Judged)>)>, C::Stop> {
        let mut f = outline(r, at, s, others_of(all, s))?;
        let apart = g.apart.as_ref().filter(|(_, x)| x.guild.on_track(&f.seat));
        if !every && !g.read.guild.on_track(&f.seat) && apart.is_none() {
            return Ok(None);
        }
        let record = r.record_of(&f.seat.judge);
        whole(r, &mut f)?;
        let record = record?;
        let there = apart.map(|(on, x)| judged_guild(r, x, f.clone(), &record).map(|j| (*on, j))).transpose()?;
        let j = judged_guild(r, &g.read, f, &record)?;
        Ok((every || j.answer.verdict != Verdict::OutOfScope || there.is_some()).then_some((j, there)))
    };
    let mut out = Vec::new();
    for s in asked {
        let (got, apart) = match one(s) {
            Ok(None) => continue,
            Ok(Some((j, there))) => (Ok(j), there),
            Err(u) => (Err(u), None),
        };
        out.push(Case { contract: at.contract.to_string(), at: (*s).clone(), root: None, apart, got });
    }
    out
}

pub struct Ledgers<'a> {
    pub sent: &'a [Sent],
    pub read: BTreeMap<String, JudgeRead>,
}

pub fn judge_keys<C: Cases>(r: &C, address: &str, sent: &[Sent]) -> Result<BTreeSet<String>, C::Stop> {
    let mut keys: BTreeSet<String> = r.record_of(address)?.into_iter().collect();
    if let Some(id) = entry_of_key(sent, address) {
        keys.extend(family(&walk(r, id, sent)?.root, sent));
    }
    Ok(keys)
}

pub fn judge_cases<C: Cases>(r: &C, l: &mut Ledgers, at: &At, all: &[Seated], asked: &[&Seated]) -> Vec<Case<C::Stop>> {
    r.seats_ahead(at.contract, asked);
    let mut out = Vec::new();
    for s in asked {
        let mut root = None;
        let mut one = || -> Result<Judged, C::Stop> {
            let mut f = outline(r, at, s, others_of(all, s))?;
            whole(r, &mut f)?;
            if covenant_here(l.sent, &f.seat.amanah_hash).is_none() {
                let answer = Answer { verdict: Verdict::OutOfScope, reason: None, cover: None, credited: String::new() };
                return Ok(Judged { facts: f, answer, under: None, on_roster: None, txs: (None, None), split: Split::default() });
            }
            let at = walk(r, &f.seat.amanah_hash, l.sent)?.root;
            if !l.read.contains_key(&at) {
                l.read.insert(at.clone(), read_judge(r, &at, l.sent)?);
            }
            root = Some(at.clone());
            judged_named(r, &l.read[&at], f)
        };
        let got = one();
        out.push(Case { contract: at.contract.to_string(), at: (*s).clone(), root, apart: None, got });
    }
    out
}

pub fn overall(verdicts: impl IntoIterator<Item = Option<Verdict>> + Clone) -> Option<Verdict> {
    let worst = law::overall(verdicts.clone().into_iter().flatten());
    if verdicts.into_iter().any(|v| v.is_none()) && worst != Verdict::Broken { None } else { Some(worst) }
}

pub fn publishes(logs: &ro::Logs, address: &str) -> bool {
    logs.publications.iter().filter(|p| p.emitter == address).any(|p| {
        let payout = doc::read_document(p).map(|d| !matches!(d.body, Body::Consent(_))).unwrap_or_else(|u| u.act.is_some_and(|a| a != doc::Act::Consent));
        payout || matches!(ro::kind_read(p), Ok(k) if k.starts_with(ro::Kind::Guildamanah.prefix()))
    })
}

pub fn terms(split: &Split) -> Option<&[Share]> {
    split.fixed.as_deref()
}
