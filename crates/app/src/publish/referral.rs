use super::payout::{self, Home, Sources};
use super::{ledger_at, net_with_wire, says_of, signing_key, step_of, Step, Wire};
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_cli::addressing::{read_address, AddressFault};
use galeed_cli::cmd;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_cli::v4::payout::{self as pr, Item, Place, Unread};
use galeed_payout::doc::{self, m, Body, Client, Dues, DuesTo, Fault, Issue, Referral, ReferralTo, Segment, Share};
use galeed_payout::law::{Held, Lines, Running, State, self};
use galeed_payout::publisher::{Kind, Placed, Publisher};
use galeed_payout::KIND;
use galeed_roster as ro;
use std::collections::BTreeMap;
use std::path::Path;

pub fn refused(name: &str, detail: &str) -> String {
    if detail.is_empty() {
        name.to_string()
    } else {
        crate::lang::with_detail(name, detail)
    }
}

pub(super) fn incomplete(member: &str) -> String {
    refused(n::R_REFERRAL_INCOMPLETE, member)
}

fn until_past() -> String {
    incomplete(&format!("{}:past", m::UNTIL))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclarationAsk {
    pub broker: String,
    pub schedule: Vec<Segment>,
    pub payout: String,
    pub split: bool,
    pub guild_share: Option<(String, Option<u64>)>,
    pub from: Option<u64>,
    pub until: Option<u64>,
    pub note_md: String,
    pub replaces: Option<String>,
    pub strict: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientAsk {
    pub declaration: String,
    pub client: String,
    pub until: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuesAsk {
    pub payout: String,
    pub split: bool,
    pub dues_bps: Option<u64>,
    pub from: Option<u64>,
    pub until: Option<u64>,
    pub note_md: String,
    pub stop: bool,
    pub strict: bool,
}

fn address(raw: &str, member: &str, strict: bool) -> Result<String, String> {
    read_address(raw, strict).map_err(|f| incomplete(&format!("{member}:{}", f.word())))
}


fn noted(md: &str) -> Option<String> {
    (!md.trim().is_empty()).then(|| md.to_string())
}

fn unread(f: Fault) -> String {
    refused(n::R_REFERRAL_UNREAD, f.name())
}

fn within(from: Option<u64>, until: Option<u64>, now: u64) -> Result<(u64, u64), String> {
    let (from, until) = (from.ok_or_else(|| incomplete(m::FROM))?, until.ok_or_else(|| incomplete(m::UNTIL))?);
    if until <= from {
        return Err(unread(Fault::Period));
    }
    if past(until, now) { Err(until_past()) } else { Ok((from, until)) }
}

fn past(until: u64, now: u64) -> bool {
    until <= now
}


pub fn referral_of(ask: &DeclarationAsk, chain: u64, now: u64, own: &Issued) -> Result<Referral, String> {
    let broker = address(&ask.broker, m::BROKER, ask.strict)?;
    let to = match (&ask.guild_share, ask.split) {
        (_, false) => ReferralTo::Address(address(&ask.payout, m::PAYOUT, ask.strict)?),
        (None, true) => ReferralTo::Split { guild: None },
        (Some((payee, bps)), true) => ReferralTo::Split { guild: Some(Share { payee: address(payee, m::GUILD_PAYEE, ask.strict)?, bps: bps.ok_or_else(|| incomplete(m::GUILD_BPS))? }) },
    };
    let (from, until) = within(ask.from, ask.until, now)?;
    let replaces = match ask.replaces.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(r) => Some(own.standing(&r.to_ascii_lowercase(), now)?.id.clone()),
    };
    Ok(Referral { chain_id: chain, broker, from, until, schedule: ask.schedule.clone(), to, replaces, note_md: noted(&ask.note_md) })
}

fn taken_over(own: &Issued, id: &str) -> bool {
    own.lines.replaced_by(id).is_some()
}


fn in_term(v: &Placed<Referral>, now: u64) -> Result<(), String> {
    if now < v.doc.from {
        Err(refused(n::R_REFERRAL_EARLY, &v.id))
    } else if now > v.doc.until {
        Err(refused(n::R_REFERRAL_EXPIRED, &v.id))
    } else {
        Ok(())
    }
}


pub fn earlier_notes(own: &Issued, now: u64) -> Vec<Running> {
    law::running_now(&own.publisher, &own.lines, now)
}


pub fn client_of(ask: &ClientAsk, now: u64, own: &Issued) -> Result<Client, String> {
    let id = ask.declaration.trim().to_ascii_lowercase();
    if !hexform::is_hex32(&id) {
        return Err(incomplete(m::DECLARATION));
    }
    in_term(own.standing(&id, now)?, now)?;
    let client = address(&ask.client, m::CLIENT, false)?;
    Ok(Client { declaration: id, client, until: ask.until })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    pub publisher: Publisher,
    pub lines: Lines,
    pub unplaced: Vec<(String, Body)>,
    pub txs: BTreeMap<String, String>,
}

impl Issued {
    pub fn nothing(kind: Kind, chain: u64) -> Issued {
        Issued::of(Publisher::nothing(kind, chain))
    }

    pub fn of(publisher: Publisher) -> Issued {
        Issued { lines: Lines::of(&publisher), publisher, unplaced: Vec::new(), txs: BTreeMap::new() }
    }

    fn with(mut self, tx: impl Fn(&str, &galeed_payout::publisher::Position) -> Option<String>) -> Issued {
        let p = &self.publisher;
        let placed = p.declarations.iter().map(|d| (&d.id, &d.position)).chain(p.notes.iter().map(|d| (&d.id, &d.position))).chain(p.dues.iter().map(|d| (&d.id, &d.position)));
        self.txs = placed.filter_map(|(id, at)| tx(id, at).map(|t| (id.clone(), t))).collect();
        self
    }

    pub fn of_guild(read: &pr::GuildRead) -> Issued {
        Issued::of(read.guild.first().publisher.clone()).with(|_, at| read.txs.get(&(at.0, at.1)).cloned())
    }

    pub fn of_judge(read: &pr::JudgeRead) -> Issued {
        Issued::of(read.publisher.clone()).with(|id, at| read.input.anchors.iter().filter(|a| a.hash == id && a.block_number == at.0).map(|a| a.tx.clone()).min())
    }

    pub fn running(&self, x: &Placed<Client>, now: u64) -> Option<Running> {
        law::running(&self.publisher, &self.lines, x, now, law::AFTER_ALL)
    }

    pub fn version_of(&self, x: &Placed<Client>) -> Option<&Placed<Referral>> {
        law::version_of(&self.publisher, &self.lines, x)
    }

    pub fn clients_under<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Placed<Client>> {
        self.publisher.notes.iter().filter(move |x| self.version_of(x).map_or(x.doc.declaration.as_str(), |v| v.id.as_str()) == id)
    }

    pub fn ends_of(&self, x: &Placed<Client>) -> Option<u64> {
        self.version_of(x).map_or(x.doc.until, |v| law::runs_until(&v.doc.schedule, x.time, x.doc.until))
    }

    pub fn once_replaced(&self, d: &Placed<Referral>, now: u64) -> Vec<law::Moved> {
        d.doc.replaces.as_deref().map(|old| law::once_replaced(&self.publisher, old, law::Next::Placed(&d.id), now)).unwrap_or_default()
    }

    fn standing(&self, id: &str, now: u64) -> Result<&Placed<Referral>, String> {
        let Some(d) = self.publisher.declarations.iter().find(|d| d.id == id) else { return Err(refused(n::R_REFERRAL_UNKNOWN, id)) };
        match declaration_status(d, self, now) {
            STATUS_AWAITING => Err(refused(n::R_REFERRAL_AWAITING, id)),
            STATUS_NOT_STANDING => Err(refused(n::R_REFERRAL_VOID, id)),
            _ if taken_over(self, id) => Err(refused(n::R_REFERRAL_REPLACED, id)),
            _ => Ok(d),
        }
    }

    pub fn placed(&self, id: &str) -> bool {
        let p = &self.publisher;
        p.declarations.iter().any(|d| d.id == id) || p.notes.iter().any(|d| d.id == id) || p.dues.iter().any(|d| d.id == id)
    }
}

pub struct LocalDoc {
    pub id: String,
    pub seq: u64,
    pub body: Body,
}

pub fn local_docs(rows: &[crate::ledger::Row]) -> Vec<LocalDoc> {
    let mut out: Vec<LocalDoc> = rows.iter().filter(|r| r.kind == KIND).filter_map(|r| Some(LocalDoc { id: r.entry_id.to_ascii_lowercase(), seq: r.seq, body: doc::read_body(&super::body_of(r, KIND)?).ok()? })).collect();
    out.sort_by_key(|d| d.seq);
    out
}

pub fn chain_of_doc(docs: &[LocalDoc], id: &str) -> Option<u64> {
    let of = |id: &str| docs.iter().find(|d| d.id == id).map(|d| &d.body);
    match of(id)? {
        Body::Referral(r) => Some(r.chain_id),
        Body::Client(c) => match of(&c.declaration)? {
            Body::Referral(r) => Some(r.chain_id),
            _ => None,
        },
        _ => None,
    }
}

pub fn own_issued(src: &Sources, data: &Path, addr: &str) -> Result<Issued, String> {
    let ledger = crate::ledger::read(data, addr);
    let docs = local_docs(ledger.rows()?);
    let chain = src.place.chain;
    let mut out = src.own()?.map_or_else(|| Issued::nothing(Kind::Judge, chain), |own| Issued::of_judge(&own));
    out.unplaced = docs.iter().filter(|d| chain_of_doc(&docs, &d.id) == Some(chain) && !out.placed(&d.id)).map(|d| (d.id.clone(), d.body.clone())).collect();
    Ok(out)
}

pub fn may_be_covered(data: &Path, addr: &str) -> Result<bool, String> {
    let read = crate::ledger::read(data, addr);
    let rows = read.rows()?;
    let guild = crate::amanah::versions(rows).iter().any(|v| v.track != n::TRACK_PERSONAL);
    Ok(guild || declared_here(rows) || beyond_here(data, addr, rows))
}

fn beyond_here(data: &Path, addr: &str, rows: &[crate::ledger::Row]) -> bool {
    let Some(report) = crate::audit::last(data, addr) else { return false };
    crate::onchain::anchored(&report).iter().any(|id| !rows.iter().any(|r| r.entry_id.eq_ignore_ascii_case(id)))
}

fn declared_here(rows: &[crate::ledger::Row]) -> bool {
    rows.iter().any(|r| r.kind == KIND)
}

pub fn version_in_force(data: &Path, addr: &str) -> Result<crate::amanah::Version, String> {
    let read = crate::ledger::read(data, addr);
    crate::amanah::versions(read.rows()?).into_iter().filter(|v| v.track == n::TRACK_PERSONAL).max_by_key(|v| v.seq).ok_or_else(|| super::R_NO_VERSION.to_string())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    pub step: Step,
    pub facts: Vec<(&'static str, Value)>,
}

pub fn payout_code(net: &Net, eps: &Endpoints, chain: u64, payout: &str) -> Result<Value, String> {
    let at = galeed_chain::chaintime::chain_time(&net.wire, eps, chain).seconds;
    let hash = galeed_venue::deployment::contract_hash(&net.wire, eps, chain, payout).map_err(|_| super::CHAIN_UNREAD.to_string())?;
    Ok(cmd::obj(vec![(n::S_CODE_HASH, hash.map_or(Value::Null, |h| cmd::s(&h))), ("readAt", at.map_or(Value::Null, Value::Int))]))
}

pub fn registry_here(w: &Wire) -> Result<(), String> {
    if galeed_chain::nodes::undeployed(w.chain_id, w.registry.trim()) { Err(galeed_chain::logs::UNDEPLOYED.to_string()) } else { Ok(()) }
}

pub fn registry_net(w: &Wire) -> Result<(Net, Endpoints), String> {
    registry_here(w)?;
    net_with_wire(w)
}

fn failed(says: String) -> Sent {
    Sent { step: Step { ok: false, says, entry_id: String::new() }, facts: Vec::new() }
}

#[derive(Clone, Copy)]
enum Carrier<'a> {
    Judge,
    Guild(&'a str),
}

struct Bench<'a> {
    net: &'a Net,
    eps: &'a Endpoints,
    chain: u64,
    now: u64,
    own: Issued,
    signer: String,
    carrier: Carrier<'a>,
    reaches: Option<bool>,
}

struct Ready {
    body: Body,
    code: Option<Value>,
    earlier: Vec<Running>,
    replaced: Option<String>,
    moved: Vec<law::Moved>,
}

fn takes_fees(body: &Body, now: u64) -> bool {
    match body {
        Body::Referral(_) => true,
        Body::Dues(d) => d.until > now.saturating_add(STOP_MARGIN),
        Body::Client(_) | Body::Consent(_) => false,
    }
}

fn reaches(b: &Bench, body: &Body) -> Result<(), String> {
    if takes_fees(body, b.now) && b.reaches != Some(true) { Err(n::R_COVENANT_NO_VENUE.to_string()) } else { Ok(()) }
}


impl Bench<'_> {
    fn reads(&self, body: &Body) -> Result<(), String> {
        match self.carrier {
            Carrier::Judge => doc::entry_body(body).map(|_| ()).map_err(unread),
            Carrier::Guild(at) => guild_doc(at, self.now, body).map(|_| ()),
        }
    }

    fn ready_body(&self, body: Body) -> Result<Ready, String> {
        self.reads(&body)?;
        reaches(self, &body)?;
        let (payee, payout, split) = match &body {
            Body::Referral(r) => (referral_payee(r), referral_address(r), matches!(r.to, ReferralTo::Split { .. })),
            Body::Dues(d) => (Some(dues_payee(d)), dues_address(d), matches!(d.to, DuesTo::Split { .. })),
            Body::Client(_) | Body::Consent(_) => (None, String::new(), false),
        };
        if split {
            payout::standard_here(self.net, self.eps, self.chain)?;
        }
        signs_nothing_there(payee, &self.signer)?;
        let code = if payout.is_empty() || !takes_fees(&body, self.now) { None } else { Some(self.contract_at(&payout)?) };
        let earlier = if matches!(body, Body::Client(_)) { earlier_notes(&self.own, self.now) } else { Vec::new() };
        let replaced = match &body {
            Body::Referral(Referral { replaces: Some(old), .. }) => self.own.publisher.declarations.iter().find(|d| d.id == *old).map(|d| d.doc.broker.clone()),
            _ => None,
        };
        let moved = match &body {
            Body::Referral(r) => r.replaces.as_deref().map(|old| law::once_replaced(&self.own.publisher, old, law::Next::Draft(r), self.now)).unwrap_or_default(),
            _ => Vec::new(),
        };
        Ok(Ready { body, code, earlier, replaced, moved })
    }

    fn contract_at(&self, payout: &str) -> Result<Value, String> {
        let code = payout_code(self.net, self.eps, self.chain, payout)?;
        if code.get(n::S_CODE_HASH) == Some(&Value::Null) { Err(refused(n::R_PAYOUT_NO_CONTRACT, payout)) } else { Ok(code) }
    }

    fn ready(&self, draft: &Draft) -> Result<Ready, String> {
        let body = match draft {
            Draft::Declaration(ask) => Body::Referral(referral_of(ask, self.chain, self.now, &self.own)?),
            Draft::Client(ask) => Body::Client(client_of(ask, self.now, &self.own)?),
            Draft::Dues(ask) if ask.stop => {
                let body = Body::Dues(dues_of(ask, self.chain, self.now, &self.own)?);
                self.reads(&body)?;
                return Ok(Ready { body, code: None, earlier: Vec::new(), replaced: None, moved: Vec::new() });
            }
            Draft::Dues(ask) => Body::Dues(dues_of(ask, self.chain, self.now, &self.own)?),
        };
        self.ready_body(body)
    }
}

fn judge_bench<'a>(data: &Path, who: &crate::account::Signer, w: &Wire, net: &'a Net, eps: &'a Endpoints) -> Result<Bench<'a>, String> {
    let addr = who.account();
    let version = version_in_force(data, addr)?;
    let now = super::chain_now(net, eps, w.chain_id)?;
    let own = own_issued(&Sources::open(data, addr, net, eps, w.chain_id, &w.registry)?, data, addr)?;
    Ok(Bench { net, eps, chain: w.chain_id, now, own, signer: who.key().to_ascii_lowercase(), carrier: Carrier::Judge, reaches: Some(galeed_payout::publisher::covenant_reaches(&version.body, w.chain_id)) })
}

fn guild_bench<'a>(data: &Path, guild: &str, at: &'a str, signer: String, w: &Wire, net: &'a Net, eps: &'a Endpoints) -> Result<Bench<'a>, String> {
    let now = super::chain_now(net, eps, w.chain_id)?;
    let own = guild_issued_now(Some((data, guild)), net, eps, w.chain_id, &w.registry, at)?;
    Ok(Bench { net, eps, chain: w.chain_id, now, reaches: own.publisher.reaches(), own, signer, carrier: Carrier::Guild(at) })
}

type Making<'a> = &'a dyn Fn(&Bench) -> Result<Ready, String>;

fn judge_send(data: &Path, who: &crate::account::Signer, w: &Wire, make: Making) -> Sent {
    let (net, eps) = match registry_net(w) {
        Ok(x) => x,
        Err(e) => return failed(e),
    };
    match judge_bench(data, who, w, &net, &eps).and_then(|b| make(&b)) {
        Ok(r) => mint_and_anchor(data, who, w, &r),
        Err(e) => failed(e),
    }
}

fn signs_nothing_there(to: Option<&str>, signer: &str) -> Result<(), String> {
    to.map_or(Ok(()), |a| crate::actions::payout_gate(a, signer).map(|_| ()))
}

fn referral_payee(r: &Referral) -> Option<&str> {
    match &r.to {
        ReferralTo::Address(a) => Some(a),
        ReferralTo::Split { guild } => guild.as_ref().map(|g| g.payee.as_str()),
    }
}

fn referral_address(r: &Referral) -> String {
    match &r.to {
        ReferralTo::Address(a) => a.clone(),
        ReferralTo::Split { .. } => String::new(),
    }
}

fn dues_address(d: &Dues) -> String {
    match &d.to {
        DuesTo::Address(a) => a.clone(),
        DuesTo::Split { .. } => String::new(),
    }
}

pub fn declare(data: &Path, who: &crate::account::Signer, w: &Wire, ask: &DeclarationAsk) -> Sent {
    judge_send(data, who, w, &|b| b.ready(&Draft::Declaration(ask.clone())))
}

pub fn judge_send_body(data: &Path, who: &crate::account::Signer, w: &Wire, body: &Body) -> Sent {
    judge_send(data, who, w, &|b| b.ready_body(body.clone()))
}

pub fn guild_send_body(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, body: &Body) -> Sent {
    guild_send(data, guild, key, w, &|b| b.ready_body(body.clone()))
}

pub fn add_client(data: &Path, who: &crate::account::Signer, w: &Wire, ask: &ClientAsk) -> Sent {
    judge_send(data, who, w, &|b| b.ready(&Draft::Client(ask.clone())))
}

pub fn earlier_face(all: &[Running]) -> Value {
    Value::Arr(all.iter().map(|r| cmd::obj(vec![(m::BROKER, cmd::s(&r.broker)), (m::CLIENT, cmd::s(&r.client)), (m::DECLARATION, cmd::s(&r.declaration)), (n::K_ENDS, r.ends.map_or(Value::Null, Value::Int)), (n::K_ID, cmd::s(&r.note)), (n::K_SEGMENT, Value::Int(r.segment as u64))])).collect())
}

fn facts_of(r: &Ready) -> Vec<(&'static str, Value)> {
    let mut facts: Vec<(&'static str, Value)> = r.code.iter().map(|c| (n::K_PAYOUT_CODE, c.clone())).collect();
    if matches!(r.body, Body::Client(_)) {
        facts.push((n::K_EARLIER_NOTES, earlier_face(&r.earlier)));
    }
    facts
}

fn consent_wanted(w: &Wire, r: &Ready, id: &str) -> Option<(&'static str, Value)> {
    let (Body::Referral(Referral { replaces: Some(old), .. }), Some(broker)) = (&r.body, &r.replaced) else { return None };
    Some((n::K_CONSENT, cmd::obj(vec![(m::BY, cmd::s(id)), (n::K_CHAIN, Value::Int(w.chain_id)), (n::K_FROM, cmd::s(broker)), (n::K_REGISTRY, cmd::s(&w.registry.to_ascii_lowercase())), (m::REPLACES, cmd::s(old))])))
}

fn mint_and_anchor(data: &Path, who: &crate::account::Signer, w: &Wire, ready: &Ready) -> Sent {
    let address = who.account();
    let body = match doc::entry_body(&ready.body) {
        Ok(b) => b,
        Err(f) => return failed(unread(f)),
    };
    let Some((root, dir)) = ledger_at(data, address) else { return failed("no-key".to_string()) };
    let local = || if hexform::is_hex20(&w.registry.to_ascii_lowercase()) { Ok(()) } else { Err(crate::actions::Refusal::named(super::SHAPE.into())) };
    if let Err(r) = crate::exit::gate(data, address, crate::exit::Act::Anchor, &crate::exit::of(w), &local) {
        return failed(r.name());
    }
    let (minting, anchoring) = match (signing_key(data, who), signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return failed(r.name()),
    };
    let mut facts = facts_of(ready);
    let same = |r: &crate::ledger::Row| super::same_body(r, KIND, &body);
    let again = match super::pressed_again(data, address, &same) {
        Ok(a) => a,
        Err(why) => return failed(why),
    };
    let taken = again.is_some();
    let entry_id = match again {
        Some(id) => id,
        None => {
            let minted = step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: KIND, body: body.clone() }));
            if !minted.ok {
                return Sent { step: minted, facts };
            }
            minted.entry_id
        }
    };
    let owed = super::owed_plan(data, address, &anchoring.address(), w, Some(&entry_id), None).map(|(plan, _)| plan.iter().filter(|(id, _)| !id.eq_ignore_ascii_case(&entry_id)).count()).unwrap_or(0);
    facts.insert(0, (n::K_OWED, Value::Int(owed as u64)));
    facts.extend(consent_wanted(w, ready, &entry_id));
    let (anchored, _) = super::anchor_pressed(data, address, &anchoring, w, &entry_id, taken);
    if !anchored.ok {
        crate::onchain::queue_own(data, address, &entry_id);
    }
    Sent { step: crate::work::two_steps(Step { ok: true, says: String::new(), entry_id: entry_id.clone() }, anchored), facts }
}

fn guild_send(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, make: Making) -> Sent {
    match crate::company::mode_read(data, guild) {
        Ok(Some(_)) => return failed(n::R_REFERRAL_COMPANY.to_string()),
        Ok(None) => {}
        Err(e) => return failed(e),
    }
    let (net, eps) = match registry_net(w) {
        Ok(x) => x,
        Err(e) => return failed(e),
    };
    let made = || -> Result<(String, Vec<u8>, Ready), String> {
        let at = crate::roster::written_address(&crate::roster::on_chain(data, guild, Some(key))?);
        let b = guild_bench(data, guild, &at, hexform::encode(&key.address()), w, &net, &eps)?;
        let ready = make(&b)?;
        let bytes = guild_doc(&at, b.now, &ready.body)?;
        Ok((at, bytes, ready))
    };
    let (at, bytes, ready) = match made() {
        Ok(x) => x,
        Err(e) => return failed(e),
    };
    let mut facts = facts_of(&ready);
    match crate::roster::document_publish_on(&net, &eps, data, &at, key, w, bytes) {
        Ok(sent) => {
            let word = sent.face.get(n::K_WORD).and_then(Value::as_str).unwrap_or_default().to_string();
            facts.push((n::K_WORD, cmd::s(&word)));
            facts.extend(consent_wanted(w, &ready, &word));
            Sent { step: Step { ok: true, says: crate::roster::sent_line(&sent), entry_id: word }, facts }
        }
        Err(face) => Sent { step: Step { ok: false, says: says_of(&face), entry_id: String::new() }, facts },
    }
}

pub const K_TWINS: &str = "twins";
const K_ALREADY: &str = "already";

pub fn with_twins(facts: &[u8], begun: &crate::align::Begin, id: &str, got: &crate::align::Followed) -> Vec<u8> {
    let row = |chain: u64, id: &str, already: bool| {
        let mut m = vec![(n::K_CHAIN, Value::Int(chain)), (n::K_ID, cmd::s(id))];
        if already {
            m.push((K_ALREADY, Value::Bool(true)));
        }
        cmd::obj(m)
    };
    let rows = std::iter::once(row(begun.chain, id, begun.had.is_some())).chain(got.twins.iter().map(|(c, x)| row(*c, x, !got.sent.contains(c)))).collect();
    let face = galeed::json::read_open(facts).unwrap_or(Value::Obj(Vec::new()));
    galeed::json::canonical(&cmd::with(face, K_TWINS, Value::Arr(rows))).unwrap_or_else(|_| facts.to_vec())
}

pub fn chains_face(face: Value) -> Value {
    let rows = |k: &str| match face.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let twins = rows(K_TWINS);
    if twins.is_empty() {
        return face;
    }
    let on = |r: &Value| r.get(n::K_CHAIN).and_then(Value::as_int);
    let carried = rows(crate::moves::K_CHAINS);
    let mut out: Vec<Value> = twins
        .iter()
        .map(|x| match carried.iter().find(|r| on(r) == on(x)) {
            Some(r) => [n::K_ID, K_ALREADY].iter().filter_map(|k| Some((*k, x.get(k)?.clone()))).fold(r.clone(), |r, (k, v)| cmd::with(r, k, v)),
            None => cmd::with(x.clone(), "state", cmd::s(crate::moves::Carried::Landed.word())),
        })
        .collect();
    out.extend(carried.into_iter().filter(|r| !twins.iter().any(|x| on(x) == on(r))));
    let owed: Vec<Value> = match face.get(crate::moves::K_OWED_ON) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let Value::Obj(m) = face else { return face };
    let mut m: Vec<(String, Value)> = m.into_iter().filter(|(k, _)| k != K_TWINS && k != crate::moves::K_CHAINS && k != crate::moves::K_OWED_ON).collect();
    m.push((crate::moves::K_CHAINS.to_string(), Value::Arr(out)));
    if !owed.is_empty() {
        m.push((n::K_NEXT.to_string(), cmd::s(n::NEXT_ALIGN)));
    }
    m.push((crate::moves::K_OWED_ON.to_string(), Value::Arr(owed)));
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub fn guild_doc(at: &str, now: u64, body: &Body) -> Result<Vec<u8>, String> {
    doc::document_bytes(Some(&Issue { guild: at.to_ascii_lowercase(), issued: now }), body).map_err(unread)
}

pub fn guild_declare(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &DeclarationAsk) -> Sent {
    guild_send(data, guild, key, w, &|b| b.ready(&Draft::Declaration(ask.clone())))
}

pub fn guild_add_client(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &ClientAsk) -> Sent {
    guild_send(data, guild, key, w, &|b| b.ready(&Draft::Client(ask.clone())))
}

pub const STOP_MARGIN: u64 = 60;

fn stop_until(now: u64, current: &Dues) -> u64 {
    let _ = current;
    now.saturating_add(STOP_MARGIN)
}


pub fn no_dues() -> String {
    refused(n::R_REFERRAL_UNKNOWN, n::K_DUES)
}

pub fn dues_of(ask: &DuesAsk, chain: u64, now: u64, own: &Issued) -> Result<Dues, String> {
    if ask.stop {
        return match law::dues_current(&own.publisher, None).and_then(|d| d.doc.as_ref()) {
            Some(d) if d.chain_id == chain && now <= d.until => Ok(Dues { from: now, until: stop_until(now, d), note_md: None, ..d.clone() }),
            _ => Err(no_dues()),
        };
    }
    let payee = address(&ask.payout, if ask.split { m::PAYEE } else { m::PAYOUT }, ask.strict)?;
    let bps = ask.dues_bps.ok_or_else(|| incomplete(m::BPS))?;
    let (from, until) = within(ask.from, ask.until, now)?;
    let to = if ask.split { DuesTo::Split { payee } } else { DuesTo::Address(payee) };
    Ok(Dues { chain_id: chain, bps, from, until, to, note_md: noted(&ask.note_md) })
}

fn dues_payee(d: &Dues) -> &str {
    match &d.to {
        DuesTo::Address(a) | DuesTo::Split { payee: a } => a,
    }
}

pub fn guild_dues_declare(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &Wire, ask: &DuesAsk) -> Sent {
    guild_send(data, guild, key, w, &|b| b.ready(&Draft::Dues(ask.clone())))
}

fn placed_members(i: &Issued, id: &str, block: u64, at: u64) -> Vec<(&'static str, Value)> {
    vec![("block", Value::Int(block)), ("at", if block == 0 { Value::Null } else { Value::Int(at) }), ("tx", i.txs.get(id).map_or(Value::Null, |t| cmd::s(t)))]
}

pub const STATUS_LIVE: &str = "live";
pub const STATUS_AWAITING: &str = "awaiting-consent";
pub const STATUS_NOT_STANDING: &str = "not-standing";
pub const STATUS_UNPLACED: &str = "unplaced";
pub const STATUS_REPLACED: &str = "replaced";

pub fn term_status(from: u64, until: u64, now: u64) -> &'static str {
    if now < from {
        "not-yet"
    } else if now > until {
        "ended"
    } else {
        "live"
    }
}

pub fn declaration_status(d: &Placed<Referral>, i: &Issued, now: u64) -> &'static str {
    match law::state(&i.publisher, &i.lines, d, now) {
        State::Awaiting => STATUS_AWAITING,
        State::OtherChain | State::Dead(_) => STATUS_NOT_STANDING,
        State::Replaced => STATUS_REPLACED,
        State::Standing | State::NotStarted | State::TermOver => term_status(d.doc.from, d.doc.until, now),
    }
}

fn doc_members(id: &str, status: &str, body: &Body) -> Vec<(&'static str, Value)> {
    let mut out = vec![(n::K_ID, cmd::s(id)), (n::K_STATUS, cmd::s(status))];
    out.extend(body.members());
    out
}

pub fn declaration_face(d: &Placed<Referral>, i: &Issued, now: u64) -> Value {
    let live = i.clients_under(&d.id).filter(|x| client_status(x, i, now) == STATUS_LIVE).count();
    let mut out = doc_members(&d.id, declaration_status(d, i, now), &Body::Referral(d.doc.clone()));
    out.extend(placed_members(i, &d.id, d.position.0, d.time));
    out.push((n::K_LIVE, Value::Int(live as u64)));
    if declaration_status(d, i, now) == STATUS_AWAITING {
        out.push((n::K_AFTER_CONSENT, moved_face(&i.once_replaced(d, now))));
    }
    out.extend(i.lines.replaced_by(&d.id).map(|by| (n::K_REPLACED_BY, cmd::s(by))));
    cmd::obj(out)
}

pub fn client_status(x: &Placed<Client>, i: &Issued, now: u64) -> String {
    match law::held(&i.publisher, &i.lines, x, now) {
        Held::Loose(_) => STATUS_NOT_STANDING.to_string(),
        Held::Ended => "ended".to_string(),
        Held::Live(_) => STATUS_LIVE.to_string(),
        Held::Behind(own, first) => match first.ends {
            Some(u) if own.ends.is_none_or(|e| e > u) => format!("from:{}", u + 1),
            _ => "behind".to_string(),
        },
    }
}

pub fn client_face(x: &Placed<Client>, i: &Issued, now: u64) -> Value {
    let mut out = doc_members(&x.id, &client_status(x, i, now), &Body::Client(x.doc.clone()));
    out.extend(placed_members(i, &x.id, x.position.0, x.time));
    if let Some(r) = i.running(x, now) {
        out.extend([(n::K_SEGMENT, Value::Int(r.segment as u64)), (m::BPS, Value::Int(r.bps)), (n::K_ENDS, r.ends.map_or(Value::Null, Value::Int))]);
    }
    cmd::obj(out)
}

pub fn dues_status(d: &Placed<Option<Dues>>, current: Option<&str>, now: u64) -> &'static str {
    match &d.doc {
        None => "unread",
        Some(_) if current != Some(d.id.as_str()) => STATUS_REPLACED,
        Some(x) => term_status(x.from, x.until, now),
    }
}

pub fn dues_face(d: &Placed<Option<Dues>>, i: &Issued, current: Option<&str>, now: u64) -> Value {
    let mut out = match &d.doc {
        Some(x) => doc_members(&d.id, dues_status(d, current, now), &Body::Dues(x.clone())),
        None => vec![(n::K_ID, cmd::s(&d.id)), (n::K_STATUS, cmd::s(dues_status(d, current, now))), (n::K_REASON, i.publisher.unread.iter().find(|(id, _)| *id == d.id).map_or(Value::Null, |(_, f)| cmd::s(f.name())))],
    };
    out.push((n::K_CURRENT, Value::Bool(current == Some(d.id.as_str()))));
    out.extend(placed_members(i, &d.id, d.position.0, d.time));
    cmd::obj(out)
}

pub fn dues_listing(i: &Issued, now: u64) -> Vec<(&'static str, Value)> {
    let current = law::dues_current(&i.publisher, None).map(|d| d.id.clone());
    let faces: Vec<Value> = i.publisher.dues.iter().map(|d| dues_face(d, i, current.as_deref(), now)).collect();
    vec![(n::K_DUES, Value::Arr(faces)), (n::K_CURRENT, current.map_or(Value::Null, |c| cmd::s(&c)))]
}

pub fn listing(i: &Issued, now: u64, declaration: Option<&str>) -> Vec<(&'static str, Value)> {
    let mut decls: Vec<Value> = i.publisher.declarations.iter().map(|d| declaration_face(d, i, now)).collect();
    decls.extend(i.unplaced.iter().filter(|(_, b)| matches!(b, Body::Referral(_))).map(|(id, b)| cmd::obj(doc_members(id, STATUS_UNPLACED, b).into_iter().chain(placed_members(i, id, 0, 0)).collect())));
    let mut out = vec![(n::K_DECLARATIONS, Value::Arr(decls))];
    if let Some(d) = declaration.map(|v| v.trim().to_ascii_lowercase()) {
        let mut clients: Vec<Value> = i.clients_under(&d).map(|x| client_face(x, i, now)).collect();
        clients.extend(i.unplaced.iter().filter(|(_, b)| matches!(b, Body::Client(c) if c.declaration == d)).map(|(id, b)| cmd::obj(doc_members(id, STATUS_UNPLACED, b).into_iter().chain(placed_members(i, id, 0, 0)).collect())));
        out.push((n::K_CLIENTS, Value::Arr(clients)));
    }
    out
}

pub fn listing_across(i: &Issued, now: u64, declaration: Option<&str>, all: &[&Issued]) -> Vec<(&'static str, Value)> {
    let Some(d) = declaration.map(|v| v.trim().to_ascii_lowercase()) else { return listing(i, now, None) };
    let noted = |row: &Value| -> Value {
        let id = row.get(n::K_ID).and_then(Value::as_str).unwrap_or_default();
        let text = |v: &Option<String>| v.as_deref().map_or(Value::Null, cmd::s);
        let int = |v: Option<u64>| v.map_or(Value::Null, Value::Int);
        Value::Arr(crate::align::noted_on(all, &d, id).iter().map(|x| cmd::obj(vec![("at", int(x.at)), ("block", int(x.block)), (n::K_CHAIN, Value::Int(x.chain)), (n::K_ID, text(&x.id)), ("tx", text(&x.tx))])).collect())
    };
    listing(i, now, Some(&d))
        .into_iter()
        .map(|(k, v)| match v {
            Value::Arr(rows) if k == n::K_CLIENTS => (k, Value::Arr(rows.into_iter().map(|r| cmd::with(r.clone(), n::K_CHAINS, noted(&r))).collect())),
            v => (k, v),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Draft {
    Declaration(DeclarationAsk),
    Client(ClientAsk),
    Dues(DuesAsk),
}

pub fn moved_face(all: &[law::Moved]) -> Value {
    let at = |r: &Running| cmd::obj(vec![(m::BPS, Value::Int(r.bps)), (n::K_ENDS, r.ends.map_or(Value::Null, Value::Int)), (n::K_SEGMENT, Value::Int(r.segment as u64))]);
    Value::Arr(all.iter().map(|x| cmd::obj(vec![("after", x.after.as_ref().map_or(Value::Null, at)), ("before", at(&x.before)), (m::CLIENT, cmd::s(&x.client))])).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    pub earlier: usize,
    pub sends: usize,
    pub wei: u128,
    pub fell_back: bool,
    pub notes: Vec<Running>,
    pub moved: Vec<law::Moved>,
}

pub fn judge_figures(data: &Path, who: &crate::account::Signer, w: &Wire, draft: &Draft) -> Result<Figures, String> {
    let address = who.account();
    let (net, eps) = registry_net(w)?;
    let ready = judge_bench(data, who, w, &net, &eps)?.ready(draft)?;
    let body = doc::entry_body(&ready.body).map_err(unread)?;
    let sender: [u8; 20] = hexform::decode_form(&who.key().to_ascii_lowercase()).try_into().map_err(|_| super::SHAPE.to_string())?;
    let (root, dir) = ledger_at(data, address).ok_or_else(|| "no-key".to_string())?;
    let bytes = galeed_cli::v1::draft_entry(&sender, &root, &dir, KIND, body).ok_or_else(|| super::SHAPE.to_string())?;
    let e = super::anchor_estimate(data, address, &sender, w, bytes)?;
    Ok(Figures { earlier: e.earlier, sends: e.sends, wei: e.wei, fell_back: e.fell_back, notes: ready.earlier, moved: ready.moved })
}

pub fn guild_figures(data: &Path, guild: &str, w: &Wire, draft: &Draft) -> Result<Figures, String> {
    let (net, eps) = registry_net(w)?;
    let at = crate::roster::written_address(&crate::roster::on_chain(data, guild, None)?);
    let b = guild_bench(data, guild, &at, at.to_ascii_lowercase(), w, &net, &eps)?;
    let ready = b.ready(draft)?;
    let bytes = guild_doc(&at, b.now, &ready.body)?;
    let (_, wei, fell_back) = crate::roster::estimate_bytes(w, &at, bytes).map_err(str::to_string)?;
    Ok(Figures { earlier: 0, sends: 1, wei, fell_back, notes: ready.earlier, moved: ready.moved })
}

pub fn guild_issued_now(home: Home, net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<Issued, String> {
    let read = || {
        let pinned = pr::pinned(net, eps, chain, registry)?;
        payout::ask_guild(home, net, eps, &pinned.place, guild)
    };
    read().map(|g| Issued::of_guild(&g.read)).map_err(|u| payout::said(&u))
}

pub enum IssuerGiven {
    Pointer(String),
    Address(String),
}

pub enum IssuerFault {
    OtherChain,
    Address(AddressFault),
}

pub fn issuer_given(issuer: &str, chain: u64) -> Result<IssuerGiven, IssuerFault> {
    match ro::pointer(issuer.trim()) {
        Some((c, a)) if c == chain => Ok(IssuerGiven::Pointer(a.to_ascii_lowercase())),
        Some(_) => Err(IssuerFault::OtherChain),
        None => read_address(issuer, false).map(IssuerGiven::Address).map_err(IssuerFault::Address),
    }
}

pub fn issuer_address(issuer: &str, chain: u64) -> Result<IssuerGiven, String> {
    issuer_given(issuer, chain).map_err(|f| match f {
        IssuerFault::OtherChain => n::R_ROSTER_UNRESOLVED.to_string(),
        IssuerFault::Address(f) => incomplete(&format!("{}:{}", n::O_ISSUER, f.word())),
    })
}

pub enum IssuerOf {
    Guild(String),
    Judge(String),
}

pub fn issuer_kind(net: &Net, eps: &Endpoints, place: &Place, given: IssuerGiven) -> Result<IssuerOf, Unread> {
    let address = match given {
        IssuerGiven::Pointer(a) => return Ok(IssuerOf::Guild(a)),
        IssuerGiven::Address(a) => a,
    };
    let (logs, _) = galeed_cli::v4::identity_logs(net, eps, place.chain, &place.registry, eps.start(place.chain), std::slice::from_ref(&address)).map_err(Unread::face(Item::Documents))?;
    let judge = matches!(ro::judge_of(&logs, &ro::resolve_identity(&logs, &address).final_addr), ro::JudgeReading::Judge { .. });
    let guild = ro::record_keys(&logs, &address).iter().any(|k| pr::publishes_payouts(&logs, k) || logs.candidate_of(k, ro::Kind::Roster).is_some());
    Ok(if guild && !judge { IssuerOf::Guild(address) } else { IssuerOf::Judge(address) })
}

pub fn issuer_of(home: Home, net: &Net, eps: &Endpoints, chain: u64, registry: &str, issuer: &str) -> Result<(IssuerOf, Issued), String> {
    let given = issuer_address(issuer, chain)?;
    let said = |u: Unread| payout::said(&u);
    let pinned = pr::pinned(net, eps, chain, registry).map_err(said)?;
    match issuer_kind(net, eps, &pinned.place, given).map_err(said)? {
        IssuerOf::Guild(a) => {
            let g = payout::ask_guild(home, net, eps, &pinned.place, &a).map_err(said)?;
            Ok((IssuerOf::Guild(a), Issued::of_guild(&g.read)))
        }
        IssuerOf::Judge(a) => {
            let sent = pr::sent_by_everyone(net, eps, &pinned.place).map_err(said)?;
            let Some(id) = pr::entry_of_key(&sent, &a) else { return Ok((IssuerOf::Judge(a), Issued::nothing(Kind::Judge, chain))) };
            let root = payout::Desk::of(home, chain).on(net, eps, &pinned.place, |r| galeed_payout::check::walk(r, id, &sent)).map_err(said)?.root;
            let read = pr::read_judge_payouts(net, eps, &pinned.place, &root, &sent).map_err(said)?;
            Ok((IssuerOf::Judge(a), Issued::of_judge(&read)))
        }
    }
}

pub fn own_or_guild(d: &Path, a: &str, net: &Net, eps: &Endpoints, chain: u64, registry: &str) -> Result<Issued, String> {
    match crate::ledger::read(d, a).rows() {
        Ok(rows) if !rows.is_empty() => own_issued(&Sources::open(d, a, net, eps, chain, registry)?, d, a),
        Err(why) if ledger_here(d, a) => Err(why),
        _ => {
            let at = crate::roster::written_address(&crate::roster::on_chain(d, a, None)?);
            guild_issued_now(Some((d, a)), net, eps, chain, registry, &at)
        }
    }
}

fn ledger_here(data: &Path, addr: &str) -> bool {
    galeed_store::places::ledger_dir(data, addr).is_some_and(|l| galeed_store::local::is_dir(&l))
}

pub fn is_judge(data: &Path, addr: &str) -> bool {
    crate::ledger::read(data, addr).rows().is_ok_and(|r| !r.is_empty())
}

pub fn client_signing(data: &Path, addr: &str, wire: Wire, ask: ClientAsk) -> crate::work::Signing {
    let judge = match crate::ledger::read(data, addr).rows() {
        Ok(rows) => local_docs(rows).iter().any(|d| d.id.eq_ignore_ascii_case(ask.declaration.trim())),
        Err(_) => ledger_here(data, addr),
    };
    if judge {
        crate::work::Signing::ReferralClient { wire, ask }
    } else {
        crate::work::Signing::ReferralClientPublish { wire, ask }
    }
}
