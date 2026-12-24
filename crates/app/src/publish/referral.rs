use super::{ledger_at, net_with_wire, says_of, signing_key, step_of, Step, Wire};
use galeed::hexform;
use galeed::json::Value;
use galeed_cli::cmd;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_cli::v4::payrule::{self as pr, Cover, SeatFacts, Target, Track};
use galeed_cli::v4::referral::{self as rf, Client, Dues, Issued, Placed, Terms};
use galeed_chain::endpoints::Endpoints;
use galeed_roster as ro;
use std::path::Path;

pub const R_PAUSED: &str = "payout-paused";

pub fn paused(verb: &str) -> Option<&'static str> {
    [n::V_REFERRAL_DECLARE, n::V_REFERRAL_PUBLISH, n::V_REFERRAL_CLIENT_ADD, n::V_DUES_DECLARE].contains(&verb).then_some(R_PAUSED)
}

pub fn refused(name: &str, detail: &str) -> String {
    if detail.is_empty() {
        name.to_string()
    } else {
        crate::lang::with_detail(name, detail)
    }
}

fn incomplete(member: &str) -> String {
    refused(n::R_REFERRAL_INCOMPLETE, member)
}

fn until_past() -> String {
    incomplete(&format!("{}:past", rf::m::UNTIL))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclarationAsk {
    pub broker: String,
    pub share_bps: Option<u64>,
    pub payout: String,
    pub from: Option<u64>,
    pub until: Option<u64>,
    pub client_days: Option<u64>,
    pub note_md: String,
    pub replaces: Option<String>,
    pub consent_tx: Option<String>,
    pub strict: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientAsk {
    pub declaration: String,
    pub client: String,
    pub until: Option<u64>,
    pub strict: bool,
}

fn address(raw: &str, member: &str, strict: bool) -> Result<String, String> {
    rf::read_address(raw, strict).map_err(|f| incomplete(&format!("{member}:{}", f.word())))
}


pub fn terms_of(ask: &DeclarationAsk, chain: u64, now: u64, own: &Issued) -> Result<Terms, String> {
    let broker = address(&ask.broker, rf::m::BROKER, ask.strict)?;
    let bps = ask.share_bps.filter(|b| share_bound(*b)).ok_or_else(|| incomplete(rf::m::BROKER_BPS))?;
    let payout = address(&ask.payout, rf::m::PAYOUT, ask.strict)?;
    let from = ask.from.ok_or_else(|| incomplete(rf::m::FROM))?;
    let until = ask.until.filter(|u| *u > from).ok_or_else(|| incomplete(rf::m::UNTIL))?;
    if until <= now {
        return Err(until_past());
    }
    let client_days = ask.client_days.filter(|d| (1..=rf::CLIENT_DAYS_MAX).contains(d)).ok_or_else(|| incomplete(rf::m::CLIENT_DAYS))?;
    let (replaces, consent_tx) = match (ask.replaces.as_deref().map(str::trim).filter(|s| !s.is_empty()), ask.consent_tx.as_deref().map(str::trim).filter(|s| !s.is_empty())) {
        (None, None) => (None, None),
        (Some(_), None) => return Err(incomplete(rf::m::CONSENT_TX)),
        (None, Some(_)) => return Err(incomplete(rf::m::REPLACES)),
        (Some(r), Some(t)) => {
            let tx = rf::consent_tx_of(t).ok_or_else(|| refused(n::R_REFERRAL_CONSENT_TX, ""))?;
            let r = r.to_ascii_lowercase();
            let lines = pr::lines(own);
            match pr::line_of(&lines, &r) {
                Some((line, i)) if line.versions[i].block != 0 => {
                    if replaced_already(line, i) {
                        return Err(refused(n::R_REFERRAL_REPLACED, &r));
                    }
                }
                _ => return Err(refused(n::R_REFERRAL_UNKNOWN, &r)),
            }
            (Some(r), Some(tx))
        }
    };
    Ok(Terms { chain_id: chain, broker, bps, from, until, client_days, payout, replaces, consent_tx })
}

fn share_bound(bps: u64) -> bool {
    (1..=rf::BPS_MAX).contains(&bps)
}


fn replaced_already(line: &pr::Line, i: usize) -> bool {
    line.replaced_at[i].is_some()
}


fn held_already<'a>(own: &'a Issued, asked: &Client) -> Option<&'a Placed<Client>> {
    let chain_of = |id: &str| own.declarations.iter().find(|d| d.id.eq_ignore_ascii_case(id)).map(|d| d.item.chain_id);
    let here = chain_of(&asked.declaration);
    own.clients.iter().filter(|c| c.item.client.eq_ignore_ascii_case(&asked.client)).filter(|c| here.is_none() || chain_of(&c.item.declaration) == here).filter(|c| !(c.block == 0 && one_note(&c.item, asked))).find(|c| c.item.until >= asked.until)
}


pub fn client_of(ask: &ClientAsk, now: u64, own: &Issued) -> Result<Client, String> {
    let id = ask.declaration.trim().to_ascii_lowercase();
    if !hexform::is_hex32(&id) {
        return Err(incomplete(rf::m::DECLARATION));
    }
    let lines = pr::lines(own);
    let (line, i) = match pr::line_of(&lines, &id) {
        Some((l, i)) if l.versions[i].block != 0 => (l, i),
        _ => return Err(refused(n::R_REFERRAL_UNKNOWN, &id)),
    };
    if replaced_already(line, i) {
        return Err(refused(n::R_REFERRAL_REPLACED, &id));
    }
    let t = &line.versions[i].item;
    if now < t.from || now > t.until {
        return Err(refused(n::R_REFERRAL_EXPIRED, &id));
    }
    let client = address(&ask.client, rf::m::CLIENT, ask.strict)?;
    let least = now.saturating_add(t.client_days.saturating_mul(rf::DAY));
    let until = ask.until.unwrap_or(least);
    if until < least {
        return Err(refused(n::R_REFERRAL_TERM, &least.to_string()));
    }
    let asked = Client { declaration: id, client, until };
    if let Some(held) = held_already(own, &asked) {
        return Err(refused(n::R_REFERRAL_OVERLAP, &format!("{} {}", held.id, held.item.until)));
    }
    Ok(asked)
}

fn placed_here(report: Option<&Value>, kits: Option<&Path>, entry_id: &str, chain: u64) -> Option<(u64, u64, Option<String>)> {
    if let Some(r) = report {
        if let Some(p) = placed_in_report(r, entry_id, chain) {
            return Some(p);
        }
    }
    let shown = kits.map(|k| crate::onchain::kit_kept(k, entry_id))?;
    let s = shown.of(entry_id)?;
    (s.chain_id == chain).then(|| (s.block_number, s.block_timestamp, Some(hexform::encode(&s.tx))))
}

pub fn placed_in_report(report: &Value, entry_id: &str, chain: u64) -> Option<(u64, u64, Option<String>)> {
    let key = |k: galeed::tokens::Key| k.as_str();
    let Some(Value::Arr(rows)) = report.get(key(galeed::tokens::Key::Anchored)) else { return None };
    let row = rows.iter().find(|r| r.get(key(galeed::tokens::Key::EntryId)).and_then(Value::as_str).is_some_and(|i| i.eq_ignore_ascii_case(entry_id)))?;
    let Some(Value::Arr(anchors)) = row.get(key(galeed::tokens::Key::Anchors)) else { return None };
    anchors
        .iter()
        .filter(|a| a.get(key(galeed::tokens::Key::ChainId)).and_then(Value::as_int) == Some(chain))
        .filter_map(|a| Some((a.get(key(galeed::tokens::Key::BlockNumber))?.as_int()?, a.get(key(galeed::tokens::Key::BlockTimestamp))?.as_int()?, a.get(key(galeed::tokens::Key::Tx)).and_then(Value::as_str).map(str::to_string))))
        .min_by_key(|(b, _, _)| *b)
}

pub fn own_issued(data: &Path, addr: &str, chain: u64) -> Result<Issued, String> {
    let read = crate::ledger::read(data, addr);
    let rows: Vec<&crate::ledger::Row> = read.rows()?.iter().filter(|r| is_referral(&r.kind, &r.bytes)).collect();
    if rows.is_empty() {
        return Ok(Issued::default());
    }
    let report = crate::audit::last(data, addr);
    let kits = ledger_at(data, addr).and_then(|(_, dir)| galeed_cli::ledger::kits_dir(&dir).ok()).map(std::path::PathBuf::from);
    let notes: Vec<(String, rf::JudgeNote)> = rows.iter().filter_map(|r| super::body_of(r, galeed::body::ANNOTATION).and_then(|b| rf::judge_note(&b)).and_then(Result::ok).map(|n| (r.entry_id.to_ascii_lowercase(), n))).collect();
    let entries: Vec<(Vec<u8>, Option<(u64, u64)>, Option<String>)> = rows
        .iter()
        .map(|r| {
            let p = placed_here(report.as_ref(), kits.as_deref(), &r.entry_id, note_chain(&notes, &r.entry_id).unwrap_or(chain));
            (r.bytes.clone(), p.as_ref().map(|(b, t, _)| (*b, *t)), p.and_then(|(_, _, tx)| tx))
        })
        .collect();
    Ok(rf::judge_issued(&entries))
}

pub fn seen_on(mut i: Issued, chain: u64) -> Issued {
    i.declarations.retain(|d| d.item.chain_id == chain);
    let kept: Vec<String> = i.declarations.iter().map(|d| d.id.to_ascii_lowercase()).collect();
    i.clients.retain(|c| kept.contains(&c.item.declaration.to_ascii_lowercase()));
    i
}

pub fn note_chain(notes: &[(String, rf::JudgeNote)], id: &str) -> Option<u64> {
    let of = |id: &str| notes.iter().find(|(x, _)| x.eq_ignore_ascii_case(id)).map(|(_, n)| n);
    match of(id)? {
        rf::JudgeNote::Declaration(t) => Some(t.chain_id),
        rf::JudgeNote::Client(c) => match of(&c.declaration)? {
            rf::JudgeNote::Declaration(t) => Some(t.chain_id),
            rf::JudgeNote::Client(_) => None,
        },
    }
}

fn is_referral(kind: &str, bytes: &[u8]) -> bool {
    kind == galeed::body::ANNOTATION && galeed::envelope::accept(bytes).ok().and_then(|e| e.body_of_type(galeed::body::ANNOTATION).map(|b| b.get(rf::B_REFERRAL).is_some() || b.get(rf::B_REFERRAL_CLIENT).is_some())).unwrap_or(false)
}

pub fn may_be_covered(data: &Path, addr: &str) -> Result<bool, String> {
    let read = crate::ledger::read(data, addr);
    let rows = read.rows()?;
    let guild = crate::amanah::versions(rows).iter().any(|v| v.track != n::TRACK_PERSONAL);
    let declared = rows.iter().any(|r| galeed::envelope::accept(&r.bytes).ok().and_then(|e| e.body_of_type(galeed::body::ANNOTATION).map(|b| b.get(rf::B_REFERRAL).is_some())).unwrap_or(false));
    Ok(guild || declared)
}

pub fn version_in_force(data: &Path, addr: &str) -> Result<crate::amanah::Version, String> {
    let read = crate::ledger::read(data, addr);
    crate::amanah::versions(read.rows()?).into_iter().filter(|v| v.track == n::TRACK_PERSONAL).max_by_key(|v| v.seq).ok_or_else(|| super::R_NO_VERSION.to_string())
}

pub fn declaration_line(t: &Terms) -> String {
    crate::lang::filln(crate::lang::Key::ReferralDeclarationLine, &[&t.broker, &format!("{}", t.bps), &t.from.to_string(), &t.until.to_string(), &t.client_days.to_string()])
}

pub fn client_line(c: &Client) -> String {
    crate::lang::filln(crate::lang::Key::ReferralClientLine, &[&c.client, &c.until.to_string(), &c.declaration])
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    pub step: Step,
    pub facts: Vec<(&'static str, Value)>,
}

pub fn payout_code(net: &Net, eps: &Endpoints, chain: u64, payout: &str) -> Result<Value, String> {
    let at = galeed_chain::chaintime::chain_time(&net.wire, eps, chain).seconds;
    let r = galeed_venue::deployment::recognise(&net.wire, eps, chain, payout, "");
    let hash = match &r {
        galeed_venue::deployment::Recognised::NoCode { .. } => Value::Null,
        galeed_venue::deployment::Recognised::RedLine { got, .. } => cmd::s(got),
        galeed_venue::deployment::Recognised::Unavailable { .. } => return Err(super::CHAIN_UNREAD.to_string()),
        _ => return Err(super::CHAIN_UNREAD.to_string()),
    };
    Ok(cmd::obj(vec![(n::S_CODE_HASH, hash), ("readAt", at.map_or(Value::Null, Value::Int))]))
}

pub fn registry_here(w: &Wire) -> Result<(), String> {
    if galeed_chain::nodes::undeployed(w.chain_id, w.registry.trim()) { Err(galeed_chain::logs::UNDEPLOYED.to_string()) } else { Ok(()) }
}

pub fn registry_net(w: &Wire) -> Result<(Net, Endpoints), String> {
    registry_here(w)?;
    net_with_wire(w)
}

pub fn declare(data: &Path, who: &crate::account::Signer, w: &Wire, ask: &DeclarationAsk) -> Sent {
    let address = who.account();
    let bad = |says: String| Sent { step: Step { ok: false, says, entry_id: String::new() }, facts: Vec::new() };
    if let Err(e) = registry_here(w) {
        return bad(e);
    }
    let version = match version_in_force(data, address) {
        Ok(v) => v,
        Err(r) => return bad(r),
    };
    let (net, eps) = match net_with_wire(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let now = match super::chain_now(&net, &eps, w.chain_id) {
        Ok(t) => t,
        Err(why) => return bad(why),
    };
    let own = match own_issued(data, address, w.chain_id).map(|i| seen_on(i, w.chain_id)) {
        Ok(i) => i,
        Err(r) => return bad(r),
    };
    let terms = match terms_of(ask, w.chain_id, now, &own) {
        Ok(t) => t,
        Err(r) => return bad(r),
    };
    let key = match signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return bad(r.name()),
    };
    if let Err(says) = crate::actions::payout_gate(&terms.payout, &hexform::encode(&key.address())) {
        return bad(says);
    }
    let body = rf::declaration_body(rf::note_first_line(&declaration_line(&terms), &ask.note_md), &version.entry_id, &terms);
    let same = |r: &crate::ledger::Row| super::same_body(r, galeed::body::ANNOTATION, &body);
    mint_and_anchor(data, who, w, body.clone(), &same, &terms.payout, &net, &eps)
}

pub fn add_client(data: &Path, who: &crate::account::Signer, w: &Wire, ask: &ClientAsk) -> Sent {
    let address = who.account();
    let bad = |says: String| Sent { step: Step { ok: false, says, entry_id: String::new() }, facts: Vec::new() };
    if let Err(e) = registry_here(w) {
        return bad(e);
    }
    let (net, eps) = match net_with_wire(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let now = match super::chain_now(&net, &eps, w.chain_id) {
        Ok(t) => t,
        Err(why) => return bad(why),
    };
    let own = match own_issued(data, address, w.chain_id).map(|i| seen_on(i, w.chain_id)) {
        Ok(i) => i,
        Err(r) => return bad(r),
    };
    let c = match client_of(ask, now, &own) {
        Ok(c) => c,
        Err(r) => return bad(r),
    };
    let body = rf::client_body(client_line(&c), &c);
    mint_and_anchor(data, who, w, body, &|r| same_note(r, &c), "", &net, &eps)
}

fn same_note(r: &crate::ledger::Row, c: &Client) -> bool {
    matches!(super::body_of(r, galeed::body::ANNOTATION).and_then(|b| rf::judge_note(&b)), Some(Ok(rf::JudgeNote::Client(k))) if one_note(&k, c))
}

fn one_note(a: &Client, b: &Client) -> bool {
    a.declaration.eq_ignore_ascii_case(&b.declaration) && a.client.eq_ignore_ascii_case(&b.client) && a.until == b.until
}

#[allow(clippy::too_many_arguments)]
fn mint_and_anchor(data: &Path, who: &crate::account::Signer, w: &Wire, body: Value, same: &dyn Fn(&crate::ledger::Row) -> bool, payout: &str, net: &Net, eps: &Endpoints) -> Sent {
    let address = who.account();
    let bad = |says: String| Sent { step: Step { ok: false, says, entry_id: String::new() }, facts: Vec::new() };
    let Some((root, dir)) = ledger_at(data, address) else { return bad("no-key".to_string()) };
    let local = || if hexform::is_hex20(&w.registry.to_ascii_lowercase()) { Ok(()) } else { Err(crate::actions::Refusal::named(super::SHAPE.into())) };
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::Anchor, &crate::exit::of(w), &local) {
        return bad(r.name());
    }
    let (minting, anchoring) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return bad(r.name()),
    };
    let mut facts: Vec<(&'static str, Value)> = Vec::new();
    if !payout.is_empty() {
        match payout_code(net, eps, w.chain_id, payout) {
            Ok(v) => facts.push((n::K_PAYOUT_CODE, v)),
            Err(e) => return bad(e),
        }
    }
    let again = match super::pressed_again(data, address, same) {
        Ok(a) => a,
        Err(why) => return bad(why),
    };
    let taken = again.is_some();
    let entry_id = match again {
        Some(id) => id,
        None => {
            let minted = step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::ANNOTATION, body }));
            if !minted.ok {
                return Sent { step: minted, facts };
            }
            minted.entry_id
        }
    };
    let owed = super::owed_plan(data, address, &anchoring.address(), w, Some(&entry_id), 0).map(|(plan, _)| plan.iter().filter(|(id, _)| !id.eq_ignore_ascii_case(&entry_id)).count()).unwrap_or(0);
    facts.insert(0, (n::K_OWED, Value::Int(owed as u64)));
    let (anchored, _) = super::anchor_pressed(data, address, &anchoring, w, &entry_id, taken);
    if !anchored.ok {
        crate::onchain::queue_own(data, address, &entry_id);
    }
    Sent { step: crate::work::two_steps(Step { ok: true, says: String::new(), entry_id: entry_id.clone() }, anchored), facts }
}

#[allow(clippy::too_many_arguments)]
pub fn guild_send(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, kind: &'static str, make: &dyn Fn(&str, u64, &Issued) -> Result<Vec<u8>, String>, payout: &str) -> Sent {
    let bad = |says: String| Sent { step: Step { ok: false, says, entry_id: String::new() }, facts: Vec::new() };
    match crate::company::mode_read(data, guild) {
        Ok(Some(_)) => return bad(n::R_REFERRAL_COMPANY.to_string()),
        Ok(None) => {}
        Err(e) => return bad(e),
    }
    if let Err(e) = registry_here(w) {
        return bad(e);
    }
    let (net, eps) = match net_with_wire(w) {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let at = match crate::roster::on_chain(data, guild, Some(key)) {
        Ok(a) => crate::roster::written_address(&a),
        Err(e) => return bad(e),
    };
    let now = match super::chain_now(&net, &eps, w.chain_id) {
        Ok(t) => t,
        Err(why) => return bad(why),
    };
    let own = match guild_issued_now(&net, &eps, w.chain_id, &w.registry, &at) {
        Ok(i) => i,
        Err(e) => return bad(e),
    };
    let bytes = match make(&at, now, &own) {
        Ok(b) => b,
        Err(r) => return bad(r),
    };
    if let Some(name) = rf::doc_refusal(&bytes, &at, kind) {
        return bad(refused(n::R_REFERRAL_UNREAD, name));
    }
    let mut facts: Vec<(&'static str, Value)> = Vec::new();
    if !payout.is_empty() {
        match payout_code(&net, &eps, w.chain_id, payout) {
            Ok(v) => facts.push((n::K_PAYOUT_CODE, v)),
            Err(e) => return bad(e),
        }
    }
    match crate::roster::document_publish_on(&net, &eps, data, &at, key, w, bytes) {
        Ok(sent) => {
            let word = sent.face.get(n::K_WORD).and_then(Value::as_str).unwrap_or_default().to_string();
            facts.push((n::K_WORD, cmd::s(&word)));
            Sent { step: Step { ok: true, says: crate::roster::sent_line(&sent), entry_id: word }, facts }
        }
        Err(face) => Sent { step: Step { ok: false, says: says_of(&face), entry_id: String::new() }, facts },
    }
}

pub fn guild_declaration_doc(at: &str, now: u64, t: &Terms, ask: &DeclarationAsk) -> Result<Vec<u8>, String> {
    rf::declaration_doc(at, now, t, Some(&ask.note_md)).map_err(|t| t.name().to_string())
}

pub fn guild_dues_doc(at: &str, now: u64, d: &Dues, ask: &DuesAsk) -> Result<Vec<u8>, String> {
    rf::dues_doc(at, now, d, (!ask.stop).then_some(ask.note_md.as_str())).map_err(|t| t.name().to_string())
}

pub fn guild_declare(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &DeclarationAsk) -> Sent {
    let make = |at: &str, now: u64, own: &Issued| -> Result<Vec<u8>, String> {
        let t = terms_of(ask, w.chain_id, now, own)?;
        crate::actions::payout_gate(&t.payout, &hexform::encode(&key.address()))?;
        guild_declaration_doc(at, now, &t, ask)
    };
    let payout = rf::read_address(&ask.payout, ask.strict).unwrap_or_default();
    guild_send(data, guild, key, w, rf::KIND_REFERRAL, &make, &payout)
}

pub fn guild_add_client(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &ClientAsk) -> Sent {
    let make = |at: &str, now: u64, own: &Issued| -> Result<Vec<u8>, String> {
        let c = client_of(ask, now, own)?;
        rf::client_doc(at, now, &c).map_err(|t| t.name().to_string())
    };
    guild_send(data, guild, key, w, rf::KIND_CLIENT, &make, "")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuesAsk {
    pub payout: String,
    pub dues_bps: Option<u64>,
    pub from: Option<u64>,
    pub until: Option<u64>,
    pub note_md: String,
    pub stop: bool,
    pub strict: bool,
}

pub const STOP_MARGIN: u64 = 60;

fn dues_bound(bps: u64) -> bool {
    (1..=rf::BPS_MAX).contains(&bps)
}


fn stop_until(now: u64, current: &Dues) -> u64 {
    let _ = current;
    now.saturating_add(STOP_MARGIN)
}


pub fn dues_of(ask: &DuesAsk, chain: u64, now: u64, own: &Issued) -> Result<Dues, String> {
    if ask.stop {
        return match pr::dues_current(own, None) {
            Ok(Some(Placed { item: Ok(d), .. })) if d.chain_id == chain && now <= d.until => Ok(Dues { chain_id: chain, payout: d.payout.clone(), bps: d.bps, from: now, until: stop_until(now, d) }),
            _ => Err(refused(n::R_REFERRAL_UNKNOWN, n::K_DUES)),
        };
    }
    let payout = address(&ask.payout, rf::m::PAYOUT, ask.strict)?;
    let bps = ask.dues_bps.filter(|b| dues_bound(*b)).ok_or_else(|| incomplete(rf::m::DUES_BPS))?;
    let from = ask.from.ok_or_else(|| incomplete(rf::m::FROM))?;
    let until = ask.until.filter(|u| *u > from).ok_or_else(|| incomplete(rf::m::UNTIL))?;
    if until <= now {
        return Err(until_past());
    }
    Ok(Dues { chain_id: chain, payout, bps, from, until })
}

pub fn guild_dues_declare(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &DuesAsk) -> Sent {
    let make = |at: &str, now: u64, own: &Issued| -> Result<Vec<u8>, String> {
        let d = dues_of(ask, w.chain_id, now, own)?;
        crate::actions::payout_gate(&d.payout, &hexform::encode(&key.address()))?;
        guild_dues_doc(at, now, &d, ask)
    };
    let payout = if ask.stop { String::new() } else { rf::read_address(&ask.payout, ask.strict).unwrap_or_default() };
    guild_send(data, guild, key, w, rf::KIND_DUES, &make, &payout)
}

pub fn dues_face(d: &Placed<Result<Dues, rf::Unread>>, current: Option<&str>, now: u64) -> Value {
    let mut m: Vec<(&str, Value)> = vec![(n::K_ID, cmd::s(&d.id)), (n::K_CURRENT, Value::Bool(current.is_some_and(|c| c.eq_ignore_ascii_case(&d.id))))];
    match &d.item {
        Ok(x) => {
            let status = if now < x.from { "not-yet" } else if now > x.until { "ended" } else { "live" };
            m.push((n::K_STATUS, cmd::s(status)));
            m.push((rf::m::PAYOUT, cmd::s(&x.payout)));
            m.push((rf::m::DUES_BPS, Value::Int(x.bps)));
            m.push((rf::m::FROM, Value::Int(x.from)));
            m.push((rf::m::UNTIL, Value::Int(x.until)));
            m.push((rf::m::CHAIN_ID, Value::Int(x.chain_id)));
        }
        Err(name) => {
            m.push((n::K_STATUS, cmd::s("unread")));
            m.push((n::K_UNDETERMINED, cmd::s(name)));
        }
    }
    m.push(("block", Value::Int(d.block)));
    m.push(("at", d.at.map_or(Value::Null, Value::Int)));
    m.push(("tx", d.tx.as_deref().map_or(Value::Null, cmd::s)));
    cmd::obj(m)
}

pub fn dues_listing(i: &Issued, now: u64) -> Vec<(&'static str, Value)> {
    let current = pr::dues_current(i, None).ok().flatten().map(|d| d.id.clone());
    let faces: Vec<Value> = i.dues.iter().map(|d| dues_face(d, current.as_deref(), now)).collect();
    vec![(n::K_DUES, Value::Arr(faces)), (n::K_CURRENT, current.map_or(Value::Null, |c| cmd::s(&c)))]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Draft {
    Declaration(DeclarationAsk),
    Client(ClientAsk),
    Dues(DuesAsk),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    pub earlier: usize,
    pub sends: usize,
    pub wei: u128,
    pub fell_back: bool,
}

pub fn judge_figures(data: &Path, who: &crate::account::Signer, w: &Wire, draft: &Draft) -> Result<Figures, String> {
    let address = who.account();
    let (net, eps) = registry_net(w)?;
    let now = super::chain_now(&net, &eps, w.chain_id)?;
    let own = seen_on(own_issued(data, address, w.chain_id)?, w.chain_id);
    let body = match draft {
        Draft::Declaration(ask) => {
            let version = version_in_force(data, address)?;
            let terms = terms_of(ask, w.chain_id, now, &own)?;
            rf::declaration_body(rf::note_first_line(&declaration_line(&terms), &ask.note_md), &version.entry_id, &terms)
        }
        Draft::Client(ask) => {
            let c = client_of(ask, now, &own)?;
            rf::client_body(client_line(&c), &c)
        }
        Draft::Dues(_) => return Err(n::R_REFERRAL_UNKNOWN.to_string()),
    };
    let sender: [u8; 20] = hexform::decode_form(&who.key().to_ascii_lowercase()).try_into().map_err(|_| super::SHAPE.to_string())?;
    let (root, dir) = ledger_at(data, address).ok_or_else(|| "no-key".to_string())?;
    let bytes = galeed_cli::v1::draft_entry(&sender, &root, &dir, galeed::body::ANNOTATION, body).ok_or_else(|| super::SHAPE.to_string())?;
    let e = super::anchor_estimate(data, address, &sender, w, bytes)?;
    Ok(Figures { earlier: e.earlier, sends: e.sends, wei: e.wei, fell_back: e.fell_back })
}

pub fn guild_figures(data: &Path, guild: &str, w: &Wire, draft: &Draft) -> Result<Figures, String> {
    let (net, eps) = registry_net(w)?;
    let at = crate::roster::written_address(&crate::roster::on_chain(data, guild, None)?);
    let now = super::chain_now(&net, &eps, w.chain_id)?;
    let own = guild_issued_now(&net, &eps, w.chain_id, &w.registry, &at)?;
    let bytes = match draft {
        Draft::Declaration(ask) => rf::declaration_doc(&at, now, &terms_of(ask, w.chain_id, now, &own)?, Some(&ask.note_md)),
        Draft::Client(ask) => rf::client_doc(&at, now, &client_of(ask, now, &own)?),
        Draft::Dues(ask) => rf::dues_doc(&at, now, &dues_of(ask, w.chain_id, now, &own)?, (!ask.stop).then_some(ask.note_md.as_str())),
    }
    .map_err(|t| t.name().to_string())?;
    let (_, wei, fell_back) = crate::roster::estimate_bytes(w, &at, bytes).map_err(str::to_string)?;
    Ok(Figures { earlier: 0, sends: 1, wei, fell_back })
}

pub fn guild_issued_now(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<Issued, String> {
    let (got, txs) = galeed_cli::v4::with_txs(|| galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[guild.to_ascii_lowercase()]));
    let (logs, _) = got.map_err(|f| says_of(&f))?;
    Ok(placed_times(net, eps, chain, rf::guild_issued(&logs, guild, &txs)))
}

pub fn guild_issued_of(logs: &ro::Logs, guild: &str, txs: &std::collections::BTreeMap<(u64, u64), String>) -> Issued {
    rf::guild_issued(logs, guild, txs)
}

pub fn placed_times(net: &Net, eps: &Endpoints, chain: u64, mut i: Issued) -> Issued {
    let blocks: Vec<u64> = i.declarations.iter().map(|d| (d.at, d.block)).chain(i.clients.iter().map(|c| (c.at, c.block))).chain(i.dues.iter().map(|d| (d.at, d.block))).filter(|(at, b)| at.is_none() && *b != 0).map(|(_, b)| b).collect();
    galeed_chain::chaintime::times_ahead(&net.wire, eps, chain, &blocks);
    let mut known: std::collections::BTreeMap<u64, Option<u64>> = std::collections::BTreeMap::new();
    let mut at = |b: u64| *known.entry(b).or_insert_with(|| galeed_chain::chaintime::block_time(&net.wire, eps, chain, b).seconds);
    for d in &mut i.declarations {
        if d.at.is_none() && d.block != 0 {
            d.at = at(d.block);
        }
    }
    for c in &mut i.clients {
        if c.at.is_none() && c.block != 0 {
            c.at = at(c.block);
        }
    }
    for d in &mut i.dues {
        if d.at.is_none() && d.block != 0 {
            d.at = at(d.block);
        }
    }
    i
}

fn fact_key(contract: &str, holder: &str) -> String {
    format!("referral-cover/{}/{}", contract.to_ascii_lowercase(), holder.to_ascii_lowercase())
}

pub struct Cov {
    entry_id: String,
    text_sha256: String,
    track: String,
    body: Value,
}

fn covs_of(versions: &[crate::amanah::Version]) -> Vec<Cov> {
    versions.iter().map(|v| Cov { entry_id: v.entry_id.clone(), text_sha256: v.text_sha256.clone(), track: v.track.clone(), body: v.body.clone() }).collect()
}

fn covs_of_entries(entries: &[Vec<u8>]) -> Vec<Cov> {
    entries
        .iter()
        .filter_map(|b| galeed::envelope::accept(b).ok())
        .filter_map(|e| {
            let body = e.body_of_type(galeed::body::AMANAH)?.clone();
            let v = galeed_cli::v3::version_of_entry(&body, &hexform::encode(&e.entry_id))?;
            Some(Cov { entry_id: v.entry_id, text_sha256: v.text_sha256, track: v.track, body })
        })
        .collect()
}

fn rule_one(covs: &[Cov], word: &str, chain: u64, contract: &str, code_hash: &str) -> (Result<bool, String>, Track) {
    let word = word.to_ascii_lowercase();
    let Some(v) = covs.iter().find(|v| v.entry_id.eq_ignore_ascii_case(&word) || (v.track != n::TRACK_PERSONAL && v.text_sha256.eq_ignore_ascii_case(&word))) else {
        return (Ok(false), Track::Unmatched);
    };
    let declared = galeed_cli::v3::declared_by(std::iter::once((&v.body, v.track.as_str())));
    let track = if v.track == n::TRACK_PERSONAL { Track::Named } else { Track::Guild(guild_of_pointer(&v.track)) };
    (Ok(pr::accepts(&declared, chain, contract, code_hash)), track)
}

fn issuer_word(t: &Track) -> String {
    match t {
        Track::Guild(g) => g.clone(),
        _ => "named".to_string(),
    }
}

const K_THROUGH: &str = "through";
const K_CODE: &str = "code";

fn target_fact(seats: &[(SeatFacts, Cover)], code: &str) -> Value {
    let mut f = target_fact_of(seats);
    if let Value::Obj(m) = &mut f {
        if !m.iter().any(|(k, _)| k == n::K_UNDETERMINED) {
            let through = seats.iter().map(|(s, _)| s.block).max().unwrap_or(0);
            m.push((K_THROUGH.to_string(), Value::Int(through)));
            m.push((K_CODE.to_string(), cmd::s(&code.to_ascii_lowercase())));
            m.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
    f
}

fn target_fact_of(seats: &[(SeatFacts, Cover)]) -> Value {
    match pr::target(seats) {
        Target::Own => cmd::obj(vec![(n::K_LEVEL, Value::Int(4))]),
        Target::Undetermined(w) => cmd::obj(vec![(n::K_UNDETERMINED, cmd::s(&w))]),
        Target::Mixed => cmd::obj(vec![(n::K_UNDETERMINED, cmd::s(n::R_PAYOUT_MIXED))]),
        Target::Dues(d) => {
            let issuer = seats.iter().find(|(_, c)| matches!(c, Cover::Dues(_))).map(|(f, _)| issuer_word(&f.track)).unwrap_or_default();
            let basis: Vec<Value> = seats.iter().filter_map(|(f, c)| match c {
                Cover::Dues(x) => Some(cmd::obj(vec![(n::K_CASE, cmd::s(&f.case_id)), (n::O_SEAT, Value::Int(f.seat)), (n::K_BLOCK, Value::Int(f.block)), (rf::m::DECLARATION, cmd::s(&x.id)), ("note", cmd::s(""))])),
                _ => None,
            }).collect();
            cmd::obj(vec![(n::K_LEVEL, Value::Int(2)), (n::K_ISSUER, cmd::s(&issuer)), (n::K_LINE, cmd::s(&d.id)), (n::K_SEATS, Value::Arr(basis)), (rf::m::PAYOUT, cmd::s(&d.item.payout)), (rf::m::DUES_BPS, Value::Int(d.item.bps))])
        }
        Target::Declared { level, hit } => {
            let issuer = seats.iter().find(|(_, c)| matches!(c, Cover::By(_))).map(|(f, _)| issuer_word(&f.track)).unwrap_or_default();
            let basis: Vec<Value> = seats.iter().filter_map(|(f, c)| match c {
                Cover::By(h) => Some(cmd::obj(vec![(n::K_CASE, cmd::s(&f.case_id)), (n::O_SEAT, Value::Int(f.seat)), (n::K_BLOCK, Value::Int(f.block)), (rf::m::DECLARATION, cmd::s(&h.line.versions[h.in_force].id)), ("note", cmd::s(&h.note.id))])),
                _ => None,
            }).collect();
            cmd::obj(vec![(n::K_LEVEL, Value::Int(u64::from(level))), (n::K_ISSUER, cmd::s(&issuer)), (n::K_LINE, cmd::s(hit.line.root())), (n::K_SEATS, Value::Arr(basis)), (rf::m::PAYOUT, cmd::s(&hit.line.latest().item.payout)), (rf::m::BROKER, cmd::s(&hit.line.latest().item.broker)), (rf::m::BROKER_BPS, Value::Int(hit.line.latest().item.bps)), (rf::m::CLIENT, cmd::s(&hit.note.item.client)), (rf::m::DECLARATION, cmd::s(&hit.line.latest().id))])
        }
    }
}

pub fn basis_of(f: &Value) -> Vec<(String, u64, u64, String, String)> {
    let Some(Value::Arr(rows)) = f.get(n::K_SEATS) else { return Vec::new() };
    rows.iter()
        .filter_map(|r| {
            let t = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_string);
            Some((t(n::K_CASE)?, r.get(n::O_SEAT)?.as_int()?, r.get(n::K_BLOCK)?.as_int()?, t(rf::m::DECLARATION)?, t("note")?))
        })
        .collect()
}

pub fn hit_of(f: &Value, issued: &Issued) -> Option<pr::Hit> {
    let (_, _, _, decl, note) = basis_of(f).into_iter().next()?;
    let note = issued.clients.iter().find(|c| c.id.eq_ignore_ascii_case(&note))?.clone();
    let lines = pr::lines(issued);
    let (line, under) = pr::line_of(&lines, &note.item.declaration)?;
    let in_force = line.index_of(&decl)?;
    let root = f.get(n::K_LINE).and_then(Value::as_str)?;
    line.root().eq_ignore_ascii_case(root).then(|| pr::Hit { line: line.clone(), under, in_force, note })
}

pub fn keep_found(data: &Path, addr: &str, chain: u64, net_eps: Option<(&Net, &Endpoints)>, found: &super::Found, known: &crate::blocktime::Known) {
    if found.seats.is_empty() || !may_be_covered(data, addr).unwrap_or(false) {
        return;
    }
    if found.unqueried > 0 {
        return;
    }
    let Ok(covs) = crate::ledger::read(data, addr).rows().map(|r| covs_of(&crate::amanah::versions(r))) else { return };
    let record = crate::checked::Checked::open(data, addr);
    let own = own_issued(data, addr, chain);
    let from = GuildFrom::Found(found, net_eps);
    let mut groups: std::collections::BTreeMap<(String, String), (String, Vec<(SeatFacts, Cover)>)> = std::collections::BTreeMap::new();
    for (item, seat, _) in &found.seats {
        if item.chain_id != chain {
            continue;
        }
        let facts = seat_facts(chain, seat, &item.code_hash, &covs, seat.block.and_then(|b| known.of(chain, b)).map(|m| m.secs));
        let issued = issued_for(&facts.track, &own, &from, chain);
        let c = pr::cover(&facts, &issued);
        groups.entry((seat.at.to_ascii_lowercase(), seat.judge.to_ascii_lowercase())).or_insert_with(|| (item.code_hash.clone(), Vec::new())).1.push((facts, c));
    }
    for ((contract, holder), (code, seats)) in groups {
        record.put(&fact_key(&contract, &holder), target_fact(&seats, &code));
    }
    record.save_said();
}

fn seat_facts(chain: u64, seat: &crate::watch::Seat, code_hash: &str, covs: &[Cov], at: Option<u64>) -> SeatFacts {
    let (venue, track) = rule_one(covs, &seat.amanah_hash, chain, &seat.at, code_hash);
    let block = seat.block.unwrap_or(0);
    SeatFacts { chain, contract: seat.at.to_ascii_lowercase(), case_id: seat.case_id.clone(), seat: seat.seat, judge: seat.judge.to_ascii_lowercase(), parties: seat.parties.clone(), block, at, venue, track, credited: crate::wallet::credited(seat).sum().unwrap_or(0) }
}

fn guild_of_pointer(pointer: &str) -> String {
    ro::pointer(pointer).map(|(_, a)| a.to_ascii_lowercase()).unwrap_or_default()
}

enum GuildFrom<'a> {
    Found(&'a super::Found, Option<(&'a Net, &'a Endpoints)>),
    Now(&'a Net, &'a Endpoints, &'a str, std::cell::RefCell<std::collections::BTreeMap<String, Result<Issued, String>>>),
    Given(&'a Result<Issued, String>),
}

impl<'a> GuildFrom<'a> {
    fn now(net: &'a Net, eps: &'a Endpoints, registry: &'a str) -> GuildFrom<'a> {
        GuildFrom::Now(net, eps, registry, std::cell::RefCell::new(std::collections::BTreeMap::new()))
    }
}

fn issued_for(track: &Track, own: &Result<Issued, String>, from: &GuildFrom, chain: u64) -> Result<Issued, String> {
    match track {
        Track::Named => own.clone(),
        Track::Unmatched => Ok(Issued::default()),
        Track::Guild(g) => match from {
            GuildFrom::Found(found, net_eps) => match (found.guilds.iter().find(|(addr, _)| addr.eq_ignore_ascii_case(g)), net_eps) {
                (Some((_, Ok((logs, txs)))), Some((net, eps))) => Ok(placed_times(net, eps, chain, guild_issued_of(logs, g, txs))),
                (Some((_, Ok((logs, txs)))), None) => Ok(guild_issued_of(logs, g, txs)),
                (Some((_, Err(why))), _) => Err(why.clone()),
                (None, _) => Err(n::R_PAYOUT_UNDETERMINED.to_string()),
            },
            GuildFrom::Now(net, eps, registry, memo) => memo.borrow_mut().entry(g.clone()).or_insert_with(|| guild_issued_now(net, eps, chain, registry, g)).clone(),
            GuildFrom::Given(issued) => (*issued).clone(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub fn account_target(data: &Path, addr: &str, net: &Net, eps: &Endpoints, chain: u64, registry: &str, contract: &str, holder: &str, sending: bool) -> Target {
    match may_be_covered(data, addr) {
        Ok(false) => return Target::Own,
        Ok(true) => {}
        Err(why) => return Target::Undetermined(why),
    }
    let record = crate::checked::Checked::open(data, addr);
    let kept = galeed_scan::kept::Record::fact(&record, &fact_key(contract, holder));
    if let Some(f) = kept.filter(|f| f.get(n::K_UNDETERMINED).is_none()) {
        let fresh = if sending { seated_since(net, eps, chain, contract, holder, &f) } else { Ok(false) };
        match fresh {
            Err(why) => return Target::Undetermined(why),
            Ok(true) => {}
            Ok(false) => {
                if let Some(t) = kept_target(data, addr, net, eps, chain, registry, &f) {
                    return t;
                }
            }
        }
    }
    match account_seats(data, addr, net, eps, chain, registry, contract, holder) {
        Ok((code, seats)) => {
            record.put(&fact_key(contract, holder), target_fact(&seats, &code));
            record.save_said();
            pr::target(&seats)
        }
        Err(why) => Target::Undetermined(why),
    }
}

fn seated_since(net: &Net, eps: &Endpoints, chain: u64, contract: &str, holder: &str, f: &Value) -> Result<bool, String> {
    let (Some(through), Some(code)) = (f.get(K_THROUGH).and_then(Value::as_int), f.get(K_CODE).and_then(Value::as_str)) else { return Ok(true) };
    if code.is_empty() {
        return Ok(true);
    }
    let from = through.saturating_add(1).max(eps.start(chain));
    let record = net.record_for(holder);
    let got = galeed_venue::read::discover_in(&net.wire, eps, chain, holder, Some(contract), code, from, record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)).map_err(|e| super::read_failure(&e))?;
    if let Some(r) = &record {
        r.save_said();
    }
    Ok(got.value.unread > 0 || got.value.instances.iter().any(|x| x.address.eq_ignore_ascii_case(contract)))
}

#[allow(clippy::too_many_arguments)]
fn kept_target(data: &Path, addr: &str, net: &Net, eps: &Endpoints, chain: u64, registry: &str, f: &Value) -> Option<Target> {
    let level = f.get(n::K_LEVEL).and_then(Value::as_int)?;
    if level == 4 {
        return Some(Target::Own);
    }
    let issuer = f.get(n::K_ISSUER).and_then(Value::as_str).unwrap_or_default();
    let issued = if issuer == "named" { own_issued(data, addr, chain) } else { guild_issued_now(net, eps, chain, registry, issuer) };
    match issued {
        Err(why) => Some(Target::Undetermined(why)),
        Ok(i) if level == 2 => dues_of_fact(f, &i).map(|d| Target::Dues(Box::new(d))),
        Ok(i) => hit_of(f, &i).map(|hit| Target::Declared { level: level as u8, hit: Box::new(hit) }),
    }
}

pub fn dues_of_fact(f: &Value, issued: &Issued) -> Option<Placed<Dues>> {
    let id = f.get(n::K_LINE).and_then(Value::as_str)?;
    issued.dues.iter().find(|d| d.id.eq_ignore_ascii_case(id)).and_then(|d| d.item.clone().ok().map(|item| Placed { item, id: d.id.clone(), block: d.block, order: d.order, at: d.at, tx: d.tx.clone() }))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowCover {
    pub level: u8,
    pub undetermined: Option<String>,
    pub payout: String,
    pub declaration: String,
    pub broker: String,
    pub bps: u64,
    pub client: String,
    pub dues: bool,
    pub issuer: String,
}

impl RowCover {
    fn undetermined(why: &str) -> RowCover {
        RowCover { undetermined: Some(why.to_string()), ..RowCover::default() }
    }

    fn of_fact(f: &Value) -> Option<RowCover> {
        if let Some(w) = f.get(n::K_UNDETERMINED).and_then(Value::as_str) {
            return Some(RowCover::undetermined(w));
        }
        let level = f.get(n::K_LEVEL).and_then(Value::as_int)? as u8;
        if level == 4 {
            return None;
        }
        let t = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let dues = level == 2;
        Some(RowCover {
            level,
            undetermined: None,
            payout: t(rf::m::PAYOUT),
            declaration: if dues { t(n::K_LINE) } else { t(rf::m::DECLARATION) },
            broker: t(rf::m::BROKER),
            bps: f.get(if dues { rf::m::DUES_BPS } else { rf::m::BROKER_BPS }).and_then(Value::as_int).unwrap_or(0),
            client: t(rf::m::CLIENT),
            dues,
            issuer: t(n::K_ISSUER),
        })
    }

    fn of_target(t: &Target, issuer: &str) -> Option<RowCover> {
        match t {
            Target::Own => None,
            Target::Undetermined(w) => Some(RowCover::undetermined(w)),
            Target::Mixed => Some(RowCover::undetermined(n::R_PAYOUT_MIXED)),
            Target::Dues(d) => Some(RowCover { level: 2, payout: d.item.payout.clone(), declaration: d.id.clone(), bps: d.item.bps, dues: true, issuer: issuer.to_string(), ..RowCover::default() }),
            Target::Declared { level, hit } => {
                let latest = hit.line.latest();
                Some(RowCover { level: *level, payout: latest.item.payout.clone(), declaration: latest.id.clone(), broker: latest.item.broker.clone(), bps: latest.item.bps, client: hit.note.item.client.clone(), issuer: issuer.to_string(), ..RowCover::default() })
            }
        }
    }


    pub fn covered(&self) -> bool {
        self.undetermined.is_none() && (1..=3).contains(&self.level)
    }
}

pub fn cover_of_row(data: &Path, addr: &str, w: &Wire, contract: &str, holder: &str, payout: &str, may: &Result<bool, String>) -> Option<RowCover> {
    row_cover(data, addr, w, contract, holder, galeed_cli::v3::already_registered(payout), may)
}

#[allow(clippy::too_many_arguments)]
pub fn row_cover(data: &Path, addr: &str, w: &Wire, contract: &str, holder: &str, registered: bool, may: &Result<bool, String>) -> Option<RowCover> {
    match may {
        Ok(false) => return None,
        Err(why) => return Some(RowCover::undetermined(why)),
        Ok(true) => {}
    }
    let record = crate::checked::Checked::open(data, addr);
    let kept = || galeed_scan::kept::Record::fact(&record, &fact_key(contract, holder));
    if registered {
        return kept().and_then(|f| RowCover::of_fact(&f));
    }
    let (net, eps) = match net_with_wire(w) {
        Ok(x) => x,
        Err(why) => return Some(RowCover::undetermined(&why)),
    };
    let t = account_target(data, addr, &net, &eps, w.chain_id, &w.registry, contract, holder, false);
    let issuer = galeed_scan::kept::Record::fact(&crate::checked::Checked::open(data, addr), &fact_key(contract, holder)).and_then(|f| f.get(n::K_ISSUER).and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
    RowCover::of_target(&t, &issuer)
}

fn deployment_code(net: &Net, eps: &Endpoints, chain: u64, contract: &str) -> Result<Option<String>, String> {
    match galeed_venue::deployment::recognise(&net.wire, eps, chain, contract, "") {
        galeed_venue::deployment::Recognised::NoCode { .. } => Ok(None),
        galeed_venue::deployment::Recognised::RedLine { got, .. } => Ok(Some(got)),
        galeed_venue::deployment::Recognised::Unavailable { .. } => Err(super::CHAIN_UNREAD.to_string()),
        _ => Err(super::CHAIN_UNREAD.to_string()),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn account_seats(data: &Path, addr: &str, net: &Net, eps: &Endpoints, chain: u64, registry: &str, contract: &str, holder: &str) -> Result<(String, Vec<(SeatFacts, Cover)>), String> {
    let covs = covs_of(&crate::ledger::read(data, addr).rows().map(crate::amanah::versions)?);
    let Some(code) = deployment_code(net, eps, chain, contract)? else { return Ok((String::new(), Vec::new())) };
    let record = net.record_for(holder);
    let got = galeed_venue::read::discover_in(&net.wire, eps, chain, holder, Some(contract), &code, eps.start(chain), record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)).map_err(|e| super::read_failure(&e))?;
    if let Some(r) = &record {
        r.save_said();
    }
    if got.value.unread > 0 {
        return Err(super::CHAIN_UNREAD.to_string());
    }
    let own = own_issued(data, addr, chain);
    let from = GuildFrom::now(net, eps, registry);
    let mut out = Vec::new();
    let mine: Vec<&galeed_venue::read::Instance> = got.value.instances.iter().filter(|x| x.address.eq_ignore_ascii_case(contract)).collect();
    let faces: Vec<(String, [u8; 32], u64)> = mine.iter().filter_map(|inst| Some((contract.to_string(), hex32_bytes(&inst.case_id)?, inst.seat))).collect();
    galeed_venue::read::faces_together(&net.wire, eps, chain, &faces);
    galeed_chain::chaintime::times_ahead(&net.wire, eps, chain, &mine.iter().filter_map(|inst| inst.block).collect::<Vec<u64>>());
    for inst in mine {
        let case = hex32_bytes(&inst.case_id).ok_or_else(|| super::CHAIN_UNREAD.to_string())?;
        let read = galeed_venue::read::seat_of(&net.wire, eps, chain, contract, &case, inst.seat).map_err(|e| super::read_failure(&e))?.value;
        let seat = crate::watch::Seat { at: contract.to_ascii_lowercase(), seat: inst.seat, block: inst.block, ..crate::watch::Seat::of(&read, &inst.case_id) };
        let at = seat.block.and_then(|b| galeed_cli::papers::kept_block_time(net, eps, chain, b, std::slice::from_ref(&inst.log)));
        let facts = seat_facts(chain, &seat, &code, &covs, at);
        let issued = issued_for(&facts.track, &own, &from, chain);
        let c = pr::cover(&facts, &issued);
        out.push((facts, c));
    }
    Ok((code, out))
}

fn hex32_bytes(s: &str) -> Option<[u8; 32]> {
    let a = s.trim().to_ascii_lowercase();
    hexform::is_hex32(&a).then(|| hexform::decode_form(&a).try_into().ok()).flatten()
}

pub fn declared_face(t: &Target) -> Option<Value> {
    if let Target::Dues(d) = t {
        return Some(cmd::obj(vec![(n::K_LEVEL, Value::Int(2)), (n::K_LINE, cmd::s(&d.id)), (rf::m::DECLARATION, cmd::s(&d.id)), (rf::m::PAYOUT, cmd::s(&d.item.payout)), (n::K_CONSENT_UNCHECKED, Value::Bool(false)), (n::K_KIND, cmd::s(n::K_DUES))]));
    }
    let Target::Declared { level, hit } = t else { return None };
    let latest = hit.line.latest();
    Some(cmd::obj(vec![
        (n::K_LEVEL, Value::Int(u64::from(*level))),
        (n::K_LINE, cmd::s(hit.line.root())),
        (rf::m::DECLARATION, cmd::s(&latest.id)),
        (rf::m::PAYOUT, cmd::s(&latest.item.payout)),
        (n::K_CONSENT_UNCHECKED, Value::Bool(latest.item.consent_tx.is_some())),
    ]))
}

pub enum IssuerGiven {
    Pointer(String),
    Address(String),
}

pub enum IssuerFault {
    OtherChain,
    Address(rf::AddressFault),
}

pub fn issuer_given(issuer: &str, chain: u64) -> Result<IssuerGiven, IssuerFault> {
    match ro::pointer(issuer.trim()) {
        Some((c, a)) if c == chain => Ok(IssuerGiven::Pointer(a.to_ascii_lowercase())),
        Some(_) => Err(IssuerFault::OtherChain),
        None => rf::read_address(issuer, false).map(IssuerGiven::Address).map_err(IssuerFault::Address),
    }
}

pub enum IssuerOf {
    Guild(String),
    Judge(String),
}

pub fn issuer_of(net: &Net, eps: &Endpoints, chain: u64, registry: &str, issuer: &str) -> Result<(IssuerOf, Issued), String> {
    issuer_read(net, eps, chain, registry, issuer).map(|(w, i, _)| (w, i))
}

fn issuer_read(net: &Net, eps: &Endpoints, chain: u64, registry: &str, issuer: &str) -> Result<(IssuerOf, Issued, Option<Vec<Vec<u8>>>), String> {
    let addr = match issuer_given(issuer, chain) {
        Ok(IssuerGiven::Pointer(a)) => return Ok((IssuerOf::Guild(a.clone()), guild_issued_now(net, eps, chain, registry, &a)?, None)),
        Ok(IssuerGiven::Address(a)) => a,
        Err(IssuerFault::OtherChain) => return Err(n::R_ROSTER_UNRESOLVED.to_string()),
        Err(IssuerFault::Address(f)) => return Err(incomplete(&format!("{}:{}", n::O_ISSUER, f.word()))),
    };
    let (got, txs) = galeed_cli::v4::with_txs(|| galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[addr.clone()]));
    let (logs, _) = got.map_err(|f| says_of(&f))?;
    let id = ro::resolve_identity(&logs, &addr);
    if matches!(ro::judge_of(&logs, &id.final_addr), ro::JudgeReading::Judge { .. }) {
        let wants: galeed_cli::v4::Wants = std::rc::Rc::new(|_: &str, b: Option<&[u8]>| b.is_some_and(|b| is_referral(galeed::body::ANNOTATION, b) || is_covenant(b)));
        let ml = galeed_cli::v4::member_fast(net, &logs, chain, registry, &addr, &id, wants).map_err(|m| m.text())?.map_err(|f| says_of(&f))?.ledger;
        let entries: Vec<(Vec<u8>, Option<(u64, u64)>, Option<String>)> = ml
            .entries
            .iter()
            .filter(|b| is_referral(galeed::body::ANNOTATION, b))
            .map(|b| {
                let eid = hexform::encode(&galeed::cryptox::sha256(b));
                let p = placed_in_report(&ml.report, &eid, chain);
                (b.clone(), p.as_ref().map(|(bn, t, _)| (*bn, *t)), p.and_then(|(_, _, tx)| tx))
            })
            .collect();
        return Ok((IssuerOf::Judge(addr), rf::judge_issued(&entries), Some(ml.entries)));
    }
    Ok((IssuerOf::Guild(addr.clone()), placed_times(net, eps, chain, guild_issued_of(&logs, &addr, &txs)), None))
}

pub const STATUS_VOID: &str = "void";

pub fn declaration_face(d: &Placed<Terms>, i: &Issued, lines: &[pr::Line], now: u64) -> Value {
    let (replaced_by, replaced) = match pr::line_of(lines, &d.id) {
        Some((l, k)) if l.replaced_at[k].is_some() => (l.versions.get(k + 1).map(|v| v.id.clone()), true),
        _ => (None, false),
    };
    let void = d.block != 0 && d.item.replaces.is_some() && pr::line_of(lines, &d.id).is_none();
    let status = if d.block == 0 {
        "unplaced"
    } else if void {
        STATUS_VOID
    } else if replaced {
        "replaced"
    } else if now < d.item.from {
        "not-yet"
    } else if now > d.item.until {
        "ended"
    } else {
        "live"
    };
    let live = i.clients.iter().filter(|c| pr::line_of(lines, &c.item.declaration).is_some_and(|(l, _)| l.versions.iter().any(|v| v.id == d.id)) && c.item.until >= now).count();
    let mut m: Vec<(&str, Value)> = vec![
        (n::K_ID, cmd::s(&d.id)),
        (n::K_STATUS, cmd::s(status)),
        (rf::m::BROKER, cmd::s(&d.item.broker)),
        (rf::m::BROKER_BPS, Value::Int(d.item.bps)),
        (rf::m::PAYOUT, cmd::s(&d.item.payout)),
        (rf::m::FROM, Value::Int(d.item.from)),
        (rf::m::UNTIL, Value::Int(d.item.until)),
        (rf::m::CLIENT_DAYS, Value::Int(d.item.client_days)),
        (rf::m::CHAIN_ID, Value::Int(d.item.chain_id)),
        ("block", Value::Int(d.block)),
        ("at", d.at.map_or(Value::Null, Value::Int)),
        ("tx", d.tx.as_deref().map_or(Value::Null, cmd::s)),
        (n::K_LIVE, Value::Int(live as u64)),
    ];
    if let Some(r) = &d.item.replaces {
        m.push((rf::m::REPLACES, cmd::s(r)));
        m.push((rf::m::CONSENT_TX, d.item.consent_tx.as_deref().map_or(Value::Null, cmd::s)));
        m.push((n::K_CONSENT_UNCHECKED, Value::Bool(true)));
        if !replaced && pr::line_of(lines, &d.id).is_none() {
            m.push((n::K_REPLACED_BY, Value::Null));
        }
    }
    if let Some(by) = replaced_by {
        m.push((n::K_REPLACED_BY, cmd::s(&by)));
    }
    cmd::obj(m)
}

pub fn client_face(c: &Placed<Client>, i: &Issued, now: u64) -> Value {
    let chain_of = |x: &Placed<Client>| i.declarations.iter().find(|d| d.id.eq_ignore_ascii_case(&x.item.declaration)).map(|d| d.item.chain_id);
    let earlier = i.clients.iter().filter(|o| o.id != c.id && o.item.client.eq_ignore_ascii_case(&c.item.client) && chain_of(o) == chain_of(c) && (o.block, o.order) < (c.block, c.order)).map(|o| o.item.until).max();
    let status = if c.block == 0 {
        "unplaced".to_string()
    } else if c.item.until < now {
        "ended".to_string()
    } else if let Some(u) = earlier.filter(|u| *u >= now) {
        format!("from:{}", u + 1)
    } else {
        "live".to_string()
    };
    cmd::obj(vec![(n::K_ID, cmd::s(&c.id)), (rf::m::CLIENT, cmd::s(&c.item.client)), (rf::m::UNTIL, Value::Int(c.item.until)), (rf::m::DECLARATION, cmd::s(&c.item.declaration)), ("block", Value::Int(c.block)), ("at", c.at.map_or(Value::Null, Value::Int)), ("tx", c.tx.as_deref().map_or(Value::Null, cmd::s)), (n::K_STATUS, cmd::s(&status))])
}

#[allow(clippy::too_many_arguments)]
pub fn verify(net: &Net, eps: &Endpoints, chain: u64, registry: &str, issuer: &str, contract: &str, case: Option<&str>, seat: Option<u64>) -> Result<Value, String> {
    let contract = rf::read_address(contract, false).map_err(|f| incomplete(&format!("{}:{}", n::O_CONTRACT, f.word())))?;
    let (who, issued, own_entries) = match issuer_read(net, eps, chain, registry, issuer) {
        Ok(x) => x,
        Err(why) => return Ok(undetermined_face(&why)),
    };
    let mut ledgers: std::collections::BTreeMap<String, Result<Vec<Cov>, String>> = std::collections::BTreeMap::new();
    if let (IssuerOf::Judge(a), Some(e)) = (&who, own_entries) {
        ledgers.insert(a.clone(), Ok(covs_of_entries(&e)));
    }
    let mut same: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    let judges = match &who {
        IssuerOf::Judge(a) => {
            let (logs, _) = galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[a.clone()]).map_err(|f| says_of(&f))?;
            let mut keys = ro::record_keys(&logs, a);
            if !keys.iter().any(|k| k.eq_ignore_ascii_case(a)) {
                keys.push(a.clone());
            }
            keys
        }
        IssuerOf::Guild(g) => guild_judges(net, eps, chain, registry, g)?,
    };
    let _round = galeed_chain::phase::open();
    galeed_scan::scan::expect(&judges);
    let code = match deployment_code(net, eps, chain, &contract) {
        Ok(Some(c)) => c,
        Ok(None) => return Ok(cmd::obj(vec![(n::K_VERDICT, cmd::s(pr::Verdict::OutOfScope.word())), (n::K_SEATS, Value::Arr(Vec::new()))])),
        Err(why) => return Ok(undetermined_face(&why)),
    };
    let mut rows = Vec::new();
    let start = eps.start(chain);
    galeed_venue::read::discover_ahead(&net.wire, eps, chain, &judges.iter().map(|j| (j.as_str(), Some(contract.as_str()), start)).collect::<Vec<_>>());
    for j in &judges {
        let record = net.record_for(j);
        let got = galeed_venue::read::discover_in(&net.wire, eps, chain, j, Some(&contract), &code, eps.start(chain), record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record));
        if let Some(r) = &record {
            r.save_said();
        }
        let got = match got {
            Ok(g) => g,
            Err(e) => return Ok(undetermined_face(&super::read_failure(&e))),
        };
        if got.value.unread > 0 {
            return Ok(undetermined_face(super::CHAIN_UNREAD));
        }
        let mine: Vec<&galeed_venue::read::Instance> = got.value.instances.iter().filter(|x| x.address.eq_ignore_ascii_case(&contract)).collect();
        let asked: Vec<&&galeed_venue::read::Instance> = mine.iter().filter(|inst| !(case.is_some_and(|c| !c.eq_ignore_ascii_case(&inst.case_id)) || seat.is_some_and(|s| s != inst.seat))).collect();
        let faces: Vec<(String, [u8; 32], u64)> = asked.iter().filter_map(|inst| Some((contract.clone(), hex32_bytes(&inst.case_id)?, inst.seat))).collect();
        galeed_venue::read::faces_together(&net.wire, eps, chain, &faces);
        galeed_chain::chaintime::times_ahead(&net.wire, eps, chain, &asked.iter().filter_map(|inst| inst.block).collect::<Vec<u64>>());
        let accounts: Vec<(String, String, String)> = faces
            .iter()
            .filter_map(|(at, case, s)| galeed_venue::read::seat_of(&net.wire, eps, chain, at, case, *s).ok())
            .map(|f| crate::watch::Seat::of(&f.value, ""))
            .map(|seat| (contract.clone(), seat.judge, seat.token))
            .collect();
        galeed_venue::read::accounts_together(&net.wire, eps, chain, &accounts);
        for inst in asked {
            let others: Option<Vec<u64>> = mine.iter().filter(|o| !(o.case_id == inst.case_id && o.seat == inst.seat)).map(|o| o.block).collect();
            rows.push(match others {
                Some(others) => verify_seat(net, eps, chain, registry, &who, &issued, &contract, &code, inst, &others, &mut ledgers, &mut same),
                None => cmd::obj(vec![(n::K_CASE, cmd::s(&inst.case_id)), (n::O_SEAT, Value::Int(inst.seat)), (n::K_UNDETERMINED, cmd::s(pr::WHY_SEATED_AT)), (n::K_VERDICT, cmd::s(pr::Verdict::Undetermined(String::new()).word()))]),
            });
        }
    }
    if rows.is_empty() {
        return Ok(cmd::obj(vec![(n::K_VERDICT, cmd::s(pr::Verdict::OutOfScope.word())), (n::K_SEATS, Value::Arr(Vec::new()))]));
    }
    let head = pr::worst(rows.iter().filter_map(|r| r.get(n::K_VERDICT).and_then(Value::as_str)));
    Ok(cmd::obj(vec![(n::K_VERDICT, cmd::s(head)), (n::K_SEATS, Value::Arr(rows))]))
}

fn undetermined_face(why: &str) -> Value {
    cmd::obj(vec![(n::K_VERDICT, cmd::s(pr::Verdict::Undetermined(String::new()).word())), (n::K_UNDETERMINED, cmd::s(why))])
}

fn guild_judges(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<Vec<String>, String> {
    let (logs, _) = galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[guild.to_string()]).map_err(|f| says_of(&f))?;
    let record = ro::record_keys(&logs, guild);
    let mut listed: Vec<String> = Vec::new();
    for p in logs.publications.iter().filter(|p| record.iter().any(|k| k.eq_ignore_ascii_case(&p.emitter))) {
        if let Ok(ro::Doc::Roster(r)) = ro::decode(p) {
            for j in r.judges {
                let a = j.to_ascii_lowercase();
                if !listed.contains(&a) {
                    listed.push(a);
                }
            }
        }
    }
    let (more, _) = galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &listed).map_err(|f| says_of(&f))?;
    let mut keys: Vec<String> = Vec::new();
    for a in &listed {
        for k in ro::record_keys(&more, a) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    Ok(keys)
}

#[allow(clippy::too_many_arguments)]
fn verify_seat(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &IssuerOf, issued: &Issued, contract: &str, code: &str, inst: &galeed_venue::read::Instance, others: &[u64], ledgers: &mut std::collections::BTreeMap<String, Result<Vec<Cov>, String>>, same: &mut std::collections::BTreeMap<String, bool>) -> Value {
    let base = |verdict: &pr::Verdict, more: Vec<(&str, Value)>| {
        let mut m = vec![(n::K_CASE, cmd::s(&inst.case_id)), (n::O_SEAT, Value::Int(inst.seat)), (n::K_VERDICT, cmd::s(verdict.word()))];
        if let pr::Verdict::Undetermined(w) = verdict {
            m.push((n::K_UNDETERMINED, cmd::s(w)));
        }
        m.extend(more);
        cmd::obj(m)
    };
    let Some(case) = hex32_bytes(&inst.case_id) else { return base(&pr::Verdict::Undetermined(super::CHAIN_UNREAD.into()), vec![]) };
    let read = match galeed_venue::read::seat_of(&net.wire, eps, chain, contract, &case, inst.seat) {
        Ok(f) => f.value,
        Err(e) => return base(&pr::Verdict::Undetermined(super::read_failure(&e)), vec![]),
    };
    let seat = crate::watch::Seat { at: contract.to_string(), seat: inst.seat, block: inst.block, ..crate::watch::Seat::of(&read, &inst.case_id) };
    let judge = seat.judge.to_ascii_lowercase();
    let covs = ledgers.entry(judge.clone()).or_insert_with(|| judge_covs(net, eps, chain, registry, &judge));
    let covs = match covs {
        Ok(c) => c,
        Err(why) => return base(&pr::Verdict::Undetermined(why.clone()), vec![]),
    };
    let at = seat.block.and_then(|b| galeed_cli::papers::kept_block_time(net, eps, chain, b, std::slice::from_ref(&inst.log)));
    let mut facts = seat_facts(chain, &seat, code, covs, at);
    let fits = match (&facts.track, who) {
        (Track::Named, IssuerOf::Judge(_)) => true,
        (Track::Guild(g), IssuerOf::Guild(i)) => g.eq_ignore_ascii_case(i) || *same.entry(g.clone()).or_insert_with(|| guild_same_record(net, eps, chain, registry, g, i)),
        _ => false,
    };
    if !fits {
        facts.track = Track::Unmatched;
    }
    let c = pr::cover(&facts, &Ok(issued.clone()));
    let registered = galeed_venue::read::account_of(&net.wire, eps, chain, contract, &seat.judge, &seat.token).map(|a| a.value.0).map_err(|e| super::read_failure(&e));
    let v = pr::verdict(&facts, &c, registered.as_deref().map_err(|s| s.as_str()), others);
    let mut more: Vec<(&str, Value)> = vec![(n::K_CREDITED, cmd::s(&facts.credited.to_string()))];
    if let Cover::Dues(d) = &c {
        more.push((n::K_KIND, cmd::s(n::K_DUES)));
        more.push((rf::m::DECLARATION, cmd::s(&d.id)));
        more.push(("declarationTx", d.tx.as_deref().map_or(Value::Null, cmd::s)));
        more.push((rf::m::PAYOUT, cmd::s(&d.item.payout)));
        more.push((n::K_DUES_DUE, pr::due(&c, facts.credited).map_or(Value::Null, |d| cmd::s(&d.to_string()))));
        if let Ok(p) = &registered {
            more.push(("registered", cmd::s(p)));
            if galeed_cli::v3::already_registered(p) {
                if let Ok(code) = payout_code(net, eps, chain, p) {
                    more.push((n::K_PAYOUT_CODE, code));
                }
            }
        }
    }
    if let Cover::By(h) = &c {
        let terms = h.terms();
        more.push((rf::m::DECLARATION, cmd::s(&h.line.versions[h.in_force].id)));
        more.push((n::K_LINE, cmd::s(h.line.root())));
        more.push((rf::m::CLIENT, cmd::s(&h.note.item.client)));
        more.push(("note", cmd::s(&h.note.id)));
        more.push(("noteTx", h.note.tx.as_deref().map_or(Value::Null, cmd::s)));
        more.push(("declarationTx", h.line.versions[h.in_force].tx.as_deref().map_or(Value::Null, cmd::s)));
        more.push((rf::m::PAYOUT, cmd::s(&terms.payout)));
        more.push((n::K_BROKER_DUE, cmd::s(&pr::broker_due(h, facts.credited).to_string())));
        if let Some(t) = &h.line.versions[h.in_force].item.consent_tx {
            more.push((rf::m::CONSENT_TX, cmd::s(t)));
            more.push((n::K_CONSENT_UNCHECKED, Value::Bool(true)));
        }
        if let Ok(p) = &registered {
            more.push(("registered", cmd::s(p)));
            if galeed_cli::v3::already_registered(p) {
                if let Ok(code) = payout_code(net, eps, chain, p) {
                    more.push((n::K_PAYOUT_CODE, code));
                }
            }
        }
    }
    base(&v, more)
}

fn guild_same_record(net: &Net, eps: &Endpoints, chain: u64, registry: &str, a: &str, b: &str) -> bool {
    galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[a.to_string()]).is_ok_and(|(logs, _)| ro::record_keys(&logs, a).iter().any(|k| k.eq_ignore_ascii_case(b)))
}

fn judge_covs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, judge: &str) -> Result<Vec<Cov>, String> {
    let (logs, _) = galeed_cli::v4::identity_logs(net, eps, chain, registry, eps.start(chain), &[judge.to_string()]).map_err(|f| says_of(&f))?;
    let id = ro::resolve_identity(&logs, judge);
    let wants: galeed_cli::v4::Wants = std::rc::Rc::new(|_: &str, b: Option<&[u8]>| b.is_some_and(is_covenant));
    let ml = galeed_cli::v4::member_fast(net, &logs, chain, registry, judge, &id, wants).map_err(|m| m.text())?.map_err(|f| says_of(&f))?.ledger;
    Ok(covs_of_entries(&ml.entries))
}

fn is_covenant(bytes: &[u8]) -> bool {
    galeed::envelope::accept(bytes).ok().is_some_and(|e| e.body_of_type(galeed::body::AMANAH).is_some())
}

fn case_row(facts: &SeatFacts, c: &Cover, registered: Result<&str, &str>, others: &[u64], token: &str) -> Option<Value> {
    if let Cover::Undetermined(w) = c {
        return Some(cmd::obj(vec![
            (n::K_CONTRACT, cmd::s(&facts.contract)),
            (n::K_CASE, cmd::s(&facts.case_id)),
            (n::O_SEAT, Value::Int(facts.seat)),
            ("judge", cmd::s(&facts.judge)),
            ("block", Value::Int(facts.block)),
            ("at", facts.at.map_or(Value::Null, Value::Int)),
            (n::K_TOKEN, cmd::s(token)),
            (n::K_VERDICT, cmd::s(pr::Verdict::Undetermined(String::new()).word())),
            (n::K_UNDETERMINED, cmd::s(w)),
            (n::K_CREDITED, cmd::s(&facts.credited.to_string())),
        ]));
    }
    if let Cover::Dues(d) = c {
        let v = pr::verdict(facts, c, registered, others);
        let mut m = vec![
            (n::K_KIND, cmd::s(n::K_DUES)),
            (n::K_CONTRACT, cmd::s(&facts.contract)),
            (n::K_CASE, cmd::s(&facts.case_id)),
            (n::O_SEAT, Value::Int(facts.seat)),
            ("judge", cmd::s(&facts.judge)),
            ("block", Value::Int(facts.block)),
            ("at", facts.at.map_or(Value::Null, Value::Int)),
            (n::K_TOKEN, cmd::s(token)),
            (n::K_VERDICT, cmd::s(v.word())),
            (rf::m::DECLARATION, cmd::s(&d.id)),
            (n::K_CREDITED, cmd::s(&facts.credited.to_string())),
            (n::K_DUES_DUE, pr::due(c, facts.credited).map_or(Value::Null, |d| cmd::s(&d.to_string()))),
        ];
        if let pr::Verdict::Undetermined(w) = &v {
            m.push((n::K_UNDETERMINED, cmd::s(w)));
        }
        return Some(cmd::obj(m));
    }
    let Cover::By(h) = c else { return None };
    let v = pr::verdict(facts, c, registered, others);
    let mut m = vec![
        (n::K_CONTRACT, cmd::s(&facts.contract)),
        (n::K_CASE, cmd::s(&facts.case_id)),
        (n::O_SEAT, Value::Int(facts.seat)),
        ("judge", cmd::s(&facts.judge)),
        (rf::m::CLIENT, cmd::s(&h.note.item.client)),
        ("block", Value::Int(facts.block)),
        ("at", facts.at.map_or(Value::Null, Value::Int)),
        (n::K_TOKEN, cmd::s(token)),
        (n::K_VERDICT, cmd::s(v.word())),
        (rf::m::DECLARATION, cmd::s(&h.line.versions[h.in_force].id)),
        (n::K_CREDITED, cmd::s(&facts.credited.to_string())),
        (n::K_BROKER_DUE, cmd::s(&pr::broker_due(h, facts.credited).to_string())),
    ];
    if let pr::Verdict::Undetermined(w) = &v {
        m.push((n::K_UNDETERMINED, cmd::s(w)));
    }
    Some(cmd::obj(m))
}

pub fn own_or_guild(d: &Path, a: &str, net: &Net, eps: &Endpoints, chain: u64, registry: &str) -> Result<Issued, String> {
    match crate::ledger::read(d, a).rows() {
        Ok(rows) if !rows.is_empty() => own_issued(d, a, chain),
        Err(why) if ledger_here(d, a) => Err(why),
        _ => {
            let at = crate::roster::written_address(&crate::roster::on_chain(d, a, None)?);
            guild_issued_now(net, eps, chain, registry, &at)
        }
    }
}

fn ledger_here(data: &Path, addr: &str) -> bool {
    galeed_store::places::ledger_dir(data, addr).is_some_and(|l| galeed_store::local::is_dir(&l))
}

pub fn listing(i: &Issued, now: u64, declaration: Option<&str>) -> Vec<(&'static str, Value)> {
    let lines = pr::lines(i);
    let decls: Vec<Value> = i.declarations.iter().map(|d| declaration_face(d, i, &lines, now)).collect();
    let mut out = vec![(n::K_DECLARATIONS, Value::Arr(decls))];
    if let Some(d) = declaration.map(|v| v.trim().to_ascii_lowercase()) {
        let line = pr::line_of(&lines, &d).map(|(l, _)| l.versions.iter().map(|v| v.id.clone()).collect::<Vec<_>>()).unwrap_or_else(|| vec![d.clone()]);
        let clients: Vec<Value> = i.clients.iter().filter(|c| line.iter().any(|v| v.eq_ignore_ascii_case(&c.item.declaration))).map(|c| client_face(c, i, now)).collect();
        out.push((n::K_CLIENTS, Value::Arr(clients)));
    }
    out
}

pub fn is_judge(data: &Path, addr: &str) -> bool {
    crate::ledger::read(data, addr).rows().is_ok_and(|r| !r.is_empty())
}

pub fn cases_of(sh: &mut crate::state::Shell, w: &Wire) -> Result<Cases, String> {
    registry_here(w)?;
    let set = sh.account().and_then(|a| crate::endpoints::home_chains(&sh.data, &a)).unwrap_or_default();
    let was = sh.desk.reading_only;
    sh.desk.reading_only = true;
    if set.len() > 1 && set.contains(&w.chain_id) {
        crate::deskcore::cases::read_chain(sh);
    } else {
        crate::deskcore::cases::read_chain_over(sh, w.clone());
    }
    sh.desk.reading_only = was;
    let unqueried = sh.cases_unqueried.saturating_sub(sh.cases_unqueried_off);
    if unqueried > 0 {
        return Err(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), unqueried));
    }
    if let Some(why) = sh.chain_says.clone().filter(|w| sh.seats.is_empty() && !crate::deskcore::cases::is_state(w)) {
        return Err(why);
    }
    let Some(addr) = sh.account() else { return Err(crate::ledger::REFUSED_KEY.to_string()) };
    let mut got = judge_cases_on(&sh.data, &addr, w, &seats_on(&sh.seats, &sh.seat_items))?;
    got.unread = unread_with(sh.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect(), got.unread);
    Ok(got)
}

pub fn unread_with(mut found: Vec<(u64, String)>, more: Vec<(u64, String)>) -> Vec<(u64, String)> {
    for (c, why) in more {
        if !found.iter().any(|(x, _)| *x == c) {
            found.push((c, why));
        }
    }
    found.sort_by_key(|(c, _)| *c);
    found
}

pub type OnChain = (u64, String, crate::watch::Seat);

pub fn seats_on(seats: &[crate::watch::Seat], items: &[crate::watch::Item]) -> Vec<OnChain> {
    seats.iter().zip(items).map(|(x, i)| (i.chain_id, i.code_hash.clone(), x.clone())).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cases {
    pub rows: Vec<Value>,
    pub unread: Vec<(u64, String)>,
    pub judges: Option<Vec<(String, String)>>,
}

impl Cases {
    pub fn face(&self) -> Vec<(&'static str, Value)> {
        let unread = self.unread.iter().map(|(c, why)| cmd::obj(vec![(n::K_CHAIN, Value::Int(*c)), (n::K_WHY, cmd::s(why))])).collect();
        let mut out = vec![(n::K_SEATS, Value::Arr(self.rows.clone())), (n::K_UNREAD_ON, Value::Arr(unread))];
        if let Some(judges) = &self.judges {
            out.push((K_UNREAD_JUDGES, Value::Arr(judges.iter().map(|(j, why)| cmd::obj(vec![(n::K_JUDGE, cmd::s(j)), (n::K_WHY, cmd::s(why))])).collect())));
        }
        out
    }
}

pub fn judge_cases_on(data: &Path, addr: &str, w: &Wire, seats: &[OnChain]) -> Result<Cases, String> {
    let set = crate::endpoints::home_chains(data, addr).unwrap_or_default();
    let of = |c: Option<u64>| -> Vec<(String, crate::watch::Seat)> { seats.iter().filter(|(on, _, _)| c.is_none_or(|c| *on == c)).map(|(_, h, x)| (h.clone(), x.clone())).collect() };
    if !(set.len() > 1 && set.contains(&w.chain_id)) {
        return judge_cases(data, addr, w, &of(None)).map(|rows| Cases { rows, ..Cases::default() });
    }
    let mut out = Cases::default();
    for c in &set {
        let these = of(Some(*c));
        if these.is_empty() {
            continue;
        }
        let line = if *c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, addr, *c) };
        match line.ok_or_else(|| crate::align::R_NO_NODE.to_string()).and_then(|l| judge_cases(data, addr, &l, &these)) {
            Ok(rows) => out.rows.extend(rows),
            Err(why) => out.unread.push((*c, why)),
        }
    }
    Ok(out)
}

pub fn client_signing(data: &Path, addr: &str, wire: Wire, ask: ClientAsk) -> crate::work::Signing {
    let judge = match own_issued(data, addr, wire.chain_id) {
        Ok(i) => i.declarations.iter().any(|x| x.id.eq_ignore_ascii_case(ask.declaration.trim())),
        Err(_) => ledger_here(data, addr),
    };
    if judge {
        crate::work::Signing::ReferralClient { wire, ask }
    } else {
        crate::work::Signing::ReferralClientPublish { wire, ask }
    }
}

pub fn judge_cases(data: &Path, addr: &str, w: &Wire, seats: &[(String, crate::watch::Seat)]) -> Result<Vec<Value>, String> {
    if !may_be_covered(data, addr)? {
        return Ok(Vec::new());
    }
    let (net, eps) = registry_net(w)?;
    let chain = w.chain_id;
    let covs = covs_of(&crate::ledger::read(data, addr).rows().map(crate::amanah::versions)?);
    let own = own_issued(data, addr, chain);
    let from = GuildFrom::now(&net, &eps, &w.registry);
    let blocks: Vec<u64> = seats.iter().filter_map(|(_, seat)| seat.block).collect();
    let known = crate::blocktime::settle(data, addr, &net.wire, &eps, chain, &blocks);
    let judged: Vec<(&crate::watch::Seat, SeatFacts, Cover)> = seats
        .iter()
        .map(|(code, seat)| {
            let at = seat.block.and_then(|block| known.of(chain, block)).map(|m| m.secs);
            let facts = seat_facts(chain, seat, code, &covs, at);
            let c = pr::cover(&facts, &issued_for(&facts.track, &own, &from, chain));
            (seat, facts, c)
        })
        .collect();
    let covered: Vec<(String, String, String)> = judged.iter().filter(|(_, _, c)| !matches!(c, Cover::Out | Cover::Undetermined(_))).map(|(seat, _, _)| (seat.at.clone(), seat.judge.clone(), seat.token.clone())).collect();
    galeed_venue::read::accounts_together(&net.wire, &eps, chain, &covered);
    let mut rows = Vec::new();
    for (seat, facts, c) in judged {
        match c {
            Cover::Out => continue,
            Cover::Undetermined(_) => {
                rows.extend(case_row(&facts, &c, Err(""), &[], &seat.token));
                continue;
            }
            _ => {}
        }
        let registered = galeed_venue::read::account_of(&net.wire, &eps, chain, &seat.at, &seat.judge, &seat.token).map(|a| a.value.0).map_err(|e| super::read_failure(&e));
        let others: Option<Vec<u64>> = seats.iter().filter(|(_, o)| o.at.eq_ignore_ascii_case(&seat.at) && o.judge.eq_ignore_ascii_case(&seat.judge) && !(o.case_id == seat.case_id && o.seat == seat.seat)).map(|(_, o)| o.block).collect();
        match others {
            Some(others) => rows.extend(case_row(&facts, &c, registered.as_deref().map_err(|s| s.as_str()), &others, &seat.token)),
            None => rows.extend(case_row(&facts, &c, Err(pr::WHY_SEATED_AT), &[], &seat.token)),
        }
    }
    Ok(rows)
}

pub const K_UNREAD_JUDGES: &str = "unreadJudges";

pub fn guild_cases(data: &Path, guild: &str, w: &Wire) -> Result<Cases, String> {
    guild_cases_read(data, guild, w).map(|(cases, _)| cases)
}

pub fn guild_cases_read(data: &Path, guild: &str, w: &Wire) -> Result<(Cases, Vec<Vec<String>>), String> {
    let (net, eps) = registry_net(w)?;
    let chain = w.chain_id;
    let at = crate::roster::written_address(&crate::roster::on_chain(data, guild, None)?);
    let pointer = format!("{}{}:{}", ro::POINTER_PREFIX, chain, at);
    let reading = crate::gstats::guild_now(data, guild, w, &pointer, &at);
    let (facts, _) = match reading.got.clone() {
        Err(why) if why == ro::Refusal::NoDocument.name() => return Ok((Cases { judges: Some(Vec::new()), ..Cases::default() }, Vec::new())),
        got => got?,
    };
    let judges = reading.profiles.iter().filter(|p| !p.whole()).map(|p| (p.listed.to_ascii_lowercase(), p.says.clone().unwrap_or_else(|| super::CHAIN_UNREAD.to_string()))).collect();
    let issued = guild_issued_now(&net, &eps, chain, &w.registry, &at);
    let from = GuildFrom::Given(&issued);
    let mut judged = Vec::new();
    for f in &facts {
        let facts_one = match member_seat(&reading.profiles, f) {
            Some((item, seat, entries)) => {
                let seat = crate::watch::Seat { at: f.venue.to_ascii_lowercase(), judge: if seat.judge.trim().is_empty() { f.member.to_ascii_lowercase() } else { seat.judge.to_ascii_lowercase() }, ..seat.clone() };
                seat_facts(chain, &seat, &item.code_hash, &covs_of_entries(entries), seat.block.and_then(|b| reading.known.of(chain, b)).map(|m| m.secs))
            }
            None => {
                let credited = f.fees.and_then(|x| Some(x.standby?.saturating_add(x.litigation?))).unwrap_or(0);
                SeatFacts { chain, contract: f.venue.to_ascii_lowercase(), case_id: f.case_id.clone(), seat: f.seat, judge: f.member.to_ascii_lowercase(), parties: f.parties.clone(), block: f.block.unwrap_or(0), at: None, venue: Err(super::CHAIN_UNREAD.to_string()), track: Track::Guild(at.clone()), credited }
            }
        };
        let c = pr::cover(&facts_one, &issued_for(&facts_one.track, &Ok(Issued::default()), &from, chain));
        judged.push((f, facts_one, c));
    }
    let covered: Vec<(String, String, String)> = judged.iter().filter(|(_, _, c)| !matches!(c, Cover::Out | Cover::Undetermined(_))).map(|(f, one, _)| (f.venue.clone(), one.judge.clone(), f.token.clone())).collect();
    galeed_venue::read::accounts_together(&net.wire, &eps, chain, &covered);
    let mut rows = Vec::new();
    for (f, facts_one, c) in judged {
        match c {
            Cover::Out => continue,
            Cover::Undetermined(_) => {
                rows.extend(case_row(&facts_one, &c, Err(""), &[], &f.token));
                continue;
            }
            _ => {}
        }
        let registered = galeed_venue::read::account_of(&net.wire, &eps, chain, &f.venue, &facts_one.judge, &f.token).map(|a| a.value.0).map_err(|e| super::read_failure(&e));
        let got = match others_seated(&reading.profiles, f) {
            Ok(others) => case_row(&facts_one, &c, registered.as_deref().map_err(|s| s.as_str()), &others, &f.token),
            Err(why) => case_row(&facts_one, &c, Err(why.as_str()), &[], &f.token),
        };
        rows.extend(got);
    }
    Ok((Cases { rows, judges: Some(judges), ..Cases::default() }, facts.iter().map(|f| f.parties.clone()).collect()))
}

fn member_seat<'a>(profiles: &'a [crate::quality::Profile], f: &crate::gstats::Fact) -> Option<(&'a crate::watch::Item, &'a crate::watch::Seat, &'a [Vec<u8>])> {
    profiles.iter().filter(|p| p.listed.eq_ignore_ascii_case(&f.member)).find_map(|p| {
        let entries = p.case.ledger.as_ref().map(|(e, _)| e.as_slice())?;
        p.seats.iter().find(|(item, s)| s.case_id.eq_ignore_ascii_case(&f.case_id) && s.seat == f.seat && s.venue_at(item).eq_ignore_ascii_case(&f.venue)).map(|(item, s)| (item, s, entries))
    })
}

fn others_seated(profiles: &[crate::quality::Profile], f: &crate::gstats::Fact) -> Result<Vec<u64>, String> {
    profiles
        .iter()
        .filter(|p| p.listed.eq_ignore_ascii_case(&f.member))
        .flat_map(|p| p.seats.iter())
        .filter(|(item, s)| s.venue_at(item).eq_ignore_ascii_case(&f.venue) && (s.judge.trim().is_empty() || s.judge.eq_ignore_ascii_case(&f.member)) && !(s.case_id.eq_ignore_ascii_case(&f.case_id) && s.seat == f.seat))
        .map(|(_, s)| s.block.ok_or_else(|| super::CHAIN_UNREAD.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_coverage_reads_back_as_judged() {
        let d = placed_decl(1, 10, 0, 1000, None);
        let other = Placed { item: Client { declaration: d.id.clone(), client: "0x00000000000000000000000000000000000000c9".into(), until: 900 }, id: format!("0x{}", "98".repeat(32)), block: 11, order: 0, at: Some(11), tx: None };
        let note = Placed { item: Client { declaration: d.id.clone(), client: "0x00000000000000000000000000000000000000c1".into(), until: 900 }, id: format!("0x{}", "99".repeat(32)), block: 12, order: 0, at: Some(12), tx: None };
        let issued = Issued { declarations: vec![d.clone()], clients: vec![other, note.clone()], ..Issued::default() };
        let facts = SeatFacts { chain: 1, contract: "0x00000000000000000000000000000000000000d1".into(), case_id: format!("0x{}", "aa".repeat(32)), seat: 0, judge: "0x00000000000000000000000000000000000000e1".into(), parties: vec![note.item.client.clone()], block: 30, at: Some(30), venue: Ok(true), track: Track::Named, credited: 0 };
        let c = pr::cover(&facts, &Ok(issued.clone()));
        let Cover::By(hit) = c.clone() else { panic!("覆盖:{c:?}") };
        let f = target_fact(&[(facts.clone(), c)], "0xC0DE");
        assert_eq!((f.get(K_THROUGH).and_then(Value::as_int), f.get(K_CODE).and_then(Value::as_str)), (Some(30), Some("0xc0de")));
        assert_eq!(basis_of(&f), vec![(facts.case_id.clone(), 0, 30, d.id.clone(), note.id.clone())], "每席所依照判定交的");
        assert_eq!(f.get(n::K_ISSUER).and_then(Value::as_str), Some("named"));
        assert_eq!(hit_of(&f, &issued), Some(*hit), "重读之后照留存的那一条注记与在力版本重建");
        assert_eq!(hit_of(&f, &Issued { declarations: vec![d], clients: vec![], ..Issued::default() }), None, "留存的注记读不到即重判");
    }

    #[test]
    fn an_unread_ledger_keeps_the_client_note_on_the_seats_own_road() {
        let data = std::env::temp_dir().join(format!("gd-t123-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let judge = "0x00000000000000000000000000000000000000e1";
        let ask = || ClientAsk { declaration: format!("0x{}", "01".repeat(32)), client: "0x00000000000000000000000000000000000000c1".into(), until: Some(900), strict: false };
        let wire = crate::endpoints::unset(1);
        assert!(matches!(client_signing(&data, judge, wire.clone(), ask()), crate::work::Signing::ReferralClientPublish { .. }), "no ledger folder: the guild's road");
        let dir = galeed_store::places::ledger_dir(&data, judge).expect("its place");
        std::fs::create_dir_all(&dir).expect("the ledger folder");
        std::fs::write(dir.join("0.json"), b"not an entry").expect("a file that does not read");
        assert!(crate::ledger::read(&data, judge).rows().is_err(), "the ledger does not read");
        assert!(matches!(client_signing(&data, judge, wire, ask()), crate::work::Signing::ReferralClient { .. }), "an unread ledger: this seat's own road");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_replacement_that_does_not_stand_is_void_not_replaced() {
        let stray = placed_decl(2, 20, 0, 1000, Some(format!("0x{}", "77".repeat(32))));
        let first = placed_decl(1, 10, 0, 1000, None);
        let issued = Issued { declarations: vec![first.clone(), stray.clone()], ..Issued::default() };
        let lines = pr::lines(&issued);
        let face = declaration_face(&stray, &issued, &lines, 500);
        assert_eq!(face.get(n::K_STATUS).and_then(Value::as_str), Some(STATUS_VOID), "{face:?}");
        assert_eq!(face.get(n::K_REPLACED_BY), Some(&Value::Null), "nothing replaced it: {face:?}");
        let face = declaration_face(&first, &issued, &lines, 500);
        assert_eq!(face.get(n::K_STATUS).and_then(Value::as_str), Some("live"), "{face:?}");
    }

    #[test]
    fn each_note_is_placed_on_its_own_chain_and_a_chain_reads_only_its_own_notes() {
        let first = placed_decl(1, 10, 0, 1000, None);
        let twin = Placed { item: Terms { chain_id: 10, ..first.item.clone() }, id: format!("0x{}", "0a".repeat(32)), ..first.clone() };
        let client = "0x00000000000000000000000000000000000000c1";
        let note = |id: u8, under: &str, block: u64| Placed { item: Client { declaration: under.to_string(), client: client.into(), until: 900 }, id: format!("0x{}", format!("{id:02x}").repeat(32)), block, order: 0, at: Some(block), tx: None };
        let (on_one, on_ten) = (note(0x51, &first.id, 400), note(0x5a, &twin.id, 20));
        let notes = vec![(first.id.clone(), rf::JudgeNote::Declaration(first.item.clone())), (twin.id.clone(), rf::JudgeNote::Declaration(twin.item.clone())), (on_ten.id.clone(), rf::JudgeNote::Client(on_ten.item.clone()))];
        assert_eq!(note_chain(&notes, &twin.id), Some(10), "a declaration is placed on the chain it names");
        assert_eq!(note_chain(&notes, &on_ten.id), Some(10), "a client note on the chain of the declaration it is under");
        assert_eq!(note_chain(&notes, &first.id.to_ascii_uppercase().replace("0X", "0x")), Some(1));
        assert_eq!(note_chain(&notes, "0xffff"), None, "not one of these notes: the caller's chain stands");
        let i = Issued { declarations: vec![first.clone(), twin.clone()], clients: vec![on_one.clone(), on_ten.clone()], ..Issued::default() };
        let ten = seen_on(i.clone(), 10);
        assert_eq!((ten.declarations.iter().map(|d| d.id.clone()).collect::<Vec<_>>(), ten.clients.iter().map(|c| c.id.clone()).collect::<Vec<_>>()), (vec![twin.id.clone()], vec![on_ten.id.clone()]), "the checks on chain 10 see chain 10's notes, as before");
        let face = client_face(&on_one, &i, 500);
        assert_ne!(face.get(n::K_STATUS).and_then(Value::as_str), Some("from:901"), "the twin note on chain 10 (block 20) is not earlier than chain 1's note (block 400): blocks of two chains are not compared: {face:?}");
    }

    #[test]
    fn chains_found_unread_and_chains_failed_on_the_cases_are_named_once_each() {
        let got = unread_with(vec![(10, "a".into())], vec![(1, "b".into()), (10, "c".into())]);
        assert_eq!(got, vec![(1, "b".to_string()), (10, "a".to_string())]);
        let face = cmd::obj(Cases { unread: got, ..Cases::default() }.face());
        assert_eq!(galeed::json::canonical_text(&face), r#"{"seats":[],"unreadOn":[{"chain":1,"why":"b"},{"chain":10,"why":"a"}]}"#);
    }

    fn placed_decl(id: u8, block: u64, from: u64, until: u64, replaces: Option<String>) -> Placed<Terms> {
        Placed {
            item: Terms { chain_id: 1, broker: "0x00000000000000000000000000000000000000b1".into(), bps: 100, from, until, client_days: 10, payout: "0x00000000000000000000000000000000000000a1".into(), consent_tx: replaces.as_ref().map(|_| format!("0x{}", "ee".repeat(32))), replaces },
            id: format!("0x{}", format!("{id:02x}").repeat(32)),
            block,
            order: 0,
            at: Some(block),
            tx: None,
        }
    }

    const BROKER: &str = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
    const PAYOUT: &str = "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359";

    fn ask() -> DeclarationAsk {
        DeclarationAsk { broker: BROKER.into(), share_bps: Some(1250), payout: PAYOUT.into(), from: Some(100), until: Some(200), client_days: Some(30), strict: true, ..DeclarationAsk::default() }
    }

    #[test]
    fn a_declarations_refusals() {
        let none = Issued::default();
        assert!(terms_of(&ask(), 1, 150, &none).is_ok());
        let said = |a: DeclarationAsk, now: u64, own: &Issued| terms_of(&a, 1, now, own).unwrap_err();
        assert_eq!(said(DeclarationAsk { broker: String::new(), ..ask() }, 150, &none), incomplete("broker:empty"));
        assert_eq!(said(DeclarationAsk { broker: BROKER.to_ascii_lowercase(), ..ask() }, 150, &none), incomplete("broker:no-checksum"));
        assert!(terms_of(&DeclarationAsk { broker: BROKER.to_ascii_lowercase(), strict: false, ..ask() }, 1, 150, &none).is_ok(), "the command line takes lowercase");
        assert_eq!(said(DeclarationAsk { broker: "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD".into(), strict: false, ..ask() }, 150, &none), incomplete("broker:checksum"));
        assert_eq!(said(DeclarationAsk { payout: "0x0000000000000000000000000000000000000000".into(), ..ask() }, 150, &none), incomplete("payout:zero"));
        assert_eq!(said(DeclarationAsk { payout: "0x12".into(), ..ask() }, 150, &none), incomplete("payout:shape"));
        for bps in [None, Some(0), Some(10_001)] {
            assert_eq!(said(DeclarationAsk { share_bps: bps, ..ask() }, 150, &none), incomplete(rf::m::BROKER_BPS));
        }
        assert!(terms_of(&DeclarationAsk { share_bps: Some(10_000), ..ask() }, 1, 150, &none).is_ok());
        assert_eq!(said(DeclarationAsk { until: Some(100), ..ask() }, 50, &none), incomplete(rf::m::UNTIL));
        assert_eq!(said(ask(), 200, &none), incomplete("until:past"));
        for d in [None, Some(0), Some(36_501)] {
            assert_eq!(said(DeclarationAsk { client_days: d, ..ask() }, 150, &none), incomplete(rf::m::CLIENT_DAYS));
        }
        let old = placed_decl(1, 10, 0, 1000, None);
        let own = Issued { declarations: vec![old.clone()], ..Issued::default() };
        let rep = |r: &str, t: &str| DeclarationAsk { replaces: Some(r.into()), consent_tx: Some(t.into()), ..ask() };
        let tx = format!("0x{}", "ab".repeat(32));
        assert!(terms_of(&rep(&old.id, &tx), 1, 150, &own).is_ok());
        assert_eq!(said(rep(&format!("0x{}", "77".repeat(32)), &tx), 150, &own), refused(n::R_REFERRAL_UNKNOWN, &format!("0x{}", "77".repeat(32))));
        assert_eq!(said(rep(&old.id, "0x12"), 150, &own), refused(n::R_REFERRAL_CONSENT_TX, ""));
        assert_eq!(said(DeclarationAsk { replaces: Some(old.id.clone()), ..ask() }, 150, &own), incomplete(rf::m::CONSENT_TX));
        let replaced = Issued { declarations: vec![old.clone(), placed_decl(2, 20, 0, 1000, Some(old.id.clone()))], ..Issued::default() };
        assert_eq!(said(rep(&old.id, &tx), 150, &replaced), refused(n::R_REFERRAL_REPLACED, &old.id));
        let unplaced = Issued { declarations: vec![placed_decl(3, 0, 0, 1000, None)], ..Issued::default() };
        assert_eq!(said(rep(&placed_decl(3, 0, 0, 1000, None).id, &tx), 150, &unplaced), refused(n::R_REFERRAL_UNKNOWN, &placed_decl(3, 0, 0, 1000, None).id));
    }

    #[test]
    fn a_dues_declarations_refusals() {
        let ask = DuesAsk { payout: PAYOUT.into(), dues_bps: Some(500), from: Some(100), until: Some(200), strict: true, ..DuesAsk::default() };
        let none = Issued::default();
        let d = dues_of(&ask, 1, 150, &none).unwrap();
        assert_eq!((d.bps, d.from, d.until, d.payout.as_str()), (500, 100, 200, PAYOUT.to_ascii_lowercase().as_str()));
        for bps in [None, Some(0), Some(10_001)] {
            assert_eq!(dues_of(&DuesAsk { dues_bps: bps, ..ask.clone() }, 1, 150, &none).unwrap_err(), incomplete(rf::m::DUES_BPS));
        }
        assert_eq!(dues_of(&DuesAsk { payout: PAYOUT.to_ascii_lowercase(), ..ask.clone() }, 1, 150, &none).unwrap_err(), incomplete("payout:no-checksum"));
        assert_eq!(dues_of(&DuesAsk { until: Some(100), ..ask.clone() }, 1, 50, &none).unwrap_err(), incomplete(rf::m::UNTIL));
        assert_eq!(dues_of(&ask, 1, 200, &none).unwrap_err(), incomplete("until:past"));
        let stop = DuesAsk { stop: true, ..DuesAsk::default() };
        assert_eq!(dues_of(&stop, 1, 150, &none).unwrap_err(), refused(n::R_REFERRAL_UNKNOWN, n::K_DUES));
        let current = Issued { dues: vec![Placed { item: Ok(Dues { chain_id: 1, payout: "0x00000000000000000000000000000000000000a1".into(), bps: 500, from: 0, until: 1000 }), id: format!("0x{}", "d1".repeat(32)), block: 9, order: 0, at: Some(9), tx: None }], ..Issued::default() };
        let s = dues_of(&stop, 1, 150, &current).unwrap();
        assert_eq!((s.bps, s.from, s.until, s.payout.as_str()), (500, 150, 150 + STOP_MARGIN, "0x00000000000000000000000000000000000000a1"));
        assert_eq!(dues_of(&stop, 1, 1001, &current).unwrap_err(), refused(n::R_REFERRAL_UNKNOWN, n::K_DUES), "期限已过的那一条不能再停用");
    }

    #[test]
    fn a_client_notes_refusals() {
        let d = placed_decl(1, 10, 100, 1000, None);
        let own = Issued { declarations: vec![d.clone()], ..Issued::default() };
        let base = ClientAsk { declaration: d.id.clone(), client: BROKER.into(), until: None, strict: true };
        let c = client_of(&base, 200, &own).unwrap();
        assert_eq!(c.until, 200 + 10 * rf::DAY);
        assert_eq!(client_of(&ClientAsk { declaration: format!("0x{}", "77".repeat(32)), ..base.clone() }, 200, &own).unwrap_err(), refused(n::R_REFERRAL_UNKNOWN, &format!("0x{}", "77".repeat(32))));
        assert_eq!(client_of(&base, 50, &own).unwrap_err(), refused(n::R_REFERRAL_EXPIRED, &d.id));
        assert_eq!(client_of(&base, 1001, &own).unwrap_err(), refused(n::R_REFERRAL_EXPIRED, &d.id));
        assert_eq!(client_of(&ClientAsk { until: Some(200 + 10 * rf::DAY - 1), ..base.clone() }, 200, &own).unwrap_err(), refused(n::R_REFERRAL_TERM, &(200 + 10 * rf::DAY).to_string()));
        assert_eq!(client_of(&ClientAsk { client: "0x0000000000000000000000000000000000000000".into(), ..base.clone() }, 200, &own).unwrap_err(), incomplete("client:zero"));
        let held = Placed { item: Client { declaration: d.id.clone(), client: BROKER.to_ascii_lowercase(), until: 900_000_000 }, id: format!("0x{}", "99".repeat(32)), block: 11, order: 0, at: Some(11), tx: None };
        let with = Issued { declarations: vec![d.clone()], clients: vec![held.clone()], ..Issued::default() };
        assert_eq!(client_of(&ClientAsk { until: Some(900_000_000), ..base.clone() }, 200, &with).unwrap_err(), refused(n::R_REFERRAL_OVERLAP, &format!("{} {}", held.id, held.item.until)));
        assert!(client_of(&ClientAsk { until: Some(900_000_001), ..base.clone() }, 200, &with).is_ok());
        let unplaced = Issued { clients: vec![Placed { block: 0, at: None, ..held.clone() }], ..with.clone() };
        assert_eq!(client_of(&ClientAsk { until: Some(900_000_000), ..base.clone() }, 200, &unplaced).unwrap().until, 900_000_000);
        assert!(client_of(&ClientAsk { until: Some(899_999_999), ..base.clone() }, 200, &unplaced).is_err(), "未上链的另一条照样占着");
        let replaced = Issued { declarations: vec![d.clone(), placed_decl(2, 20, 100, 1000, Some(d.id.clone()))], ..Issued::default() };
        assert_eq!(client_of(&base, 200, &replaced).unwrap_err(), refused(n::R_REFERRAL_REPLACED, &d.id));
        let mut on10 = placed_decl(3, 30, 100, 1000, None);
        on10.item.chain_id = 10;
        let both = Issued { declarations: vec![d.clone(), on10.clone()], clients: vec![held.clone()], ..Issued::default() };
        assert!(client_of(&ClientAsk { declaration: on10.id.clone(), until: Some(900_000_000), ..base.clone() }, 200, &both).is_ok(), "the same client under the declaration on another chain is not an overlap");
        assert!(client_of(&ClientAsk { until: Some(900_000_000), ..base.clone() }, 200, &both).is_err(), "on the same chain it still is");
    }
}
