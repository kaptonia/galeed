use super::{net_with_wire, read_failure, reading_failure, says_of, Wire, CHAIN_UNREAD};
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_cli::cmd;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_cli::v4::payout::{self as pr, Cause, Item, Pinned, Place, Unread};
use galeed_payout::answer;
use galeed_payout::doc::{m, Share};
use galeed_payout::check::{self, At, Case, Ledgers};
pub use galeed_payout::check::{Facts, GuildAsked, Judged};
use galeed_payout::reads::Cases;
use galeed_payout::law::{self, Cover, Destination, Seat, Verdict};
use galeed_payout::register::{self, Asked, To};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

pub const NAMED: &str = "named";

pub fn said(u: &Unread) -> String {
    let why = match &u.cause {
        Cause::Read(e) => read_failure(e),
        Cause::Face(f) => says_of(f),
        Cause::Reading(r) => reading_failure(r),
        Cause::Said(s) => s.clone(),
    };
    crate::lang::with_detail(&crate::lang::with_detail(n::R_PAYOUT_UNREAD, u.item.word()), why)
}

pub fn unread_of(why: &str) -> Option<(&str, &str)> {
    let rest = why.strip_prefix(n::R_PAYOUT_UNREAD)?.strip_prefix(crate::lang::DETAIL_JOIN)?;
    Some(rest.split_once(crate::lang::DETAIL_JOIN).unwrap_or((rest, "")))
}

fn unread_face(why: &str) -> Value {
    let (item, why) = unread_of(why).unwrap_or(("", why));
    cmd::obj(vec![(n::K_ITEM, cmd::s(item)), (n::K_WHY, cmd::s(why))])
}

pub type Home<'a> = Option<(&'a Path, &'a str)>;

fn other_lines(home: Home, chain: u64) -> Vec<Wire> {
    let Some((data, addr)) = home else { return Vec::new() };
    crate::endpoints::home_chains(data, addr).unwrap_or_default().into_iter().filter(|c| *c != chain).filter_map(|c| crate::endpoints::chain_line(data, addr, c)).collect()
}

fn office_key(home: Home, chain: u64, own: &[String], address: &str) -> Result<Option<(u64, String)>, Unread> {
    if own.len() > 1 {
        return Ok(None);
    }
    for w in other_lines(home, chain) {
        let (net, eps) = net_with_wire(&w).map_err(|e| Unread::said(Item::Book, e))?;
        let now = galeed_cli::v4::current_of(&net, &eps, w.chain_id, address).map_err(Unread::face(Item::Book))?.to_ascii_lowercase();
        if now != address {
            return Ok(Some((w.chain_id, now)));
        }
    }
    Ok(None)
}


type Kept = BTreeMap<String, Vec<u8>>;

pub struct Elsewhere<'a> {
    home: Home<'a>,
    chain: u64,
    kept: OnceCell<Kept>,
    read: OnceCell<Result<Kept, Unread>>,
}

impl<'a> Elsewhere<'a> {
    pub fn of(home: Home<'a>, chain: u64) -> Elsewhere<'a> {
        Elsewhere { home, chain, kept: OnceCell::new(), read: OnceCell::new() }
    }

    fn on_disk(&self) -> Kept {
        let Some((data, addr)) = self.home else { return Kept::new() };
        crate::ledger::read(data, addr).rows().map(|rows| rows.iter().map(|r| (r.entry_id.to_ascii_lowercase(), r.bytes.clone())).collect()).unwrap_or_default()
    }

    fn on_chains(&self) -> Result<Kept, Unread> {
        let mut out = Kept::new();
        for w in other_lines(self.home, self.chain) {
            let (net, eps) = net_with_wire(&w).map_err(|e| Unread::said(Item::Root, e))?;
            let there = pr::pinned(&net, &eps, w.chain_id, &w.registry)?;
            for s in pr::sent_by_everyone(&net, &eps, &there.place).map_err(|u| Unread { item: Item::Root, ..u })? {
                if let Some(b) = s.bytes {
                    out.insert(s.hash, b);
                }
            }
        }
        Ok(out)
    }

    pub fn bytes(&self, id: &str) -> Result<Option<Vec<u8>>, Unread> {
        if let Some(b) = self.kept.get_or_init(|| self.on_disk()).get(id) {
            return Ok(Some(b.clone()));
        }
        match self.read.get_or_init(|| self.on_chains()) {
            Ok(b) => Ok(b.get(id).cloned()),
            Err(u) => Err(u.clone()),
        }
    }
}

fn hex32_bytes(s: &str) -> Option<[u8; 32]> {
    let a = s.trim().to_ascii_lowercase();
    hexform::is_hex32(&a).then(|| hexform::decode_form(&a).try_into().ok()).flatten()
}

pub struct Desk<'a> {
    home: Home<'a>,
    elsewhere: Elsewhere<'a>,
}

impl<'a> Desk<'a> {
    pub fn of(home: Home<'a>, chain: u64) -> Desk<'a> {
        Desk { home, elsewhere: Elsewhere::of(home, chain) }
    }

    pub fn on<T>(&self, net: &Net, eps: &Endpoints, place: &Place, ask: impl FnOnce(&pr::Line) -> T) -> T {
        let bytes = |id: &str| self.elsewhere.bytes(id);
        let offices = |own: &[String], address: &str| office_key(self.home, place.chain, own, address);
        ask(&pr::Line { bytes: Some(&bytes), offices: Some(&offices), ..pr::Line::of(net, eps, place) })
    }
}

pub fn ask_guild(home: Home, net: &Net, eps: &Endpoints, place: &Place, address: &str) -> Result<GuildAsked, Unread> {
    Desk::of(home, place.chain).on(net, eps, place, |r| check::ask_guild(r, address))
}

fn timed(net: &Net, eps: &Endpoints, chain: u64, f: &mut Facts) -> Result<(), Unread> {
    let at = galeed_cli::papers::kept_block_time(net, eps, chain, f.seat.block_number, &[]);
    f.seat.block_timestamp = at.ok_or_else(|| Unread::said(Item::Times, f.seat.block_number.to_string()))?;
    Ok(())
}

pub(super) fn venue_code(net: &Net, eps: &Endpoints, chain: u64, contract: &str) -> Result<Option<String>, Unread> {
    use galeed_venue::deployment::Recognised;
    match galeed_venue::deployment::recognise(&net.wire, eps, chain, contract, "") {
        Recognised::NoCode { .. } => Ok(None),
        Recognised::Yes { code_hash, .. } | Recognised::RedLine { got: code_hash, .. } => Ok(Some(code_hash)),
        Recognised::Unavailable { reading, who } => Err(Unread { item: Item::Venue, cause: Cause::Read(galeed_venue::read::ReadError::Unread { what: "code", reading, who }) }),
    }
}

struct Held<'a> {
    account: &'a str,
    ids: Vec<String>,
    versions: Vec<crate::amanah::Version>,
    own: OnceCell<Result<Option<Rc<pr::JudgeRead>>, String>>,
}

impl<'a> Held<'a> {
    fn of(data: &Path, account: &'a str) -> Result<Held<'a>, String> {
        let ledger = crate::ledger::read(data, account);
        let rows = ledger.rows()?;
        Ok(Held { account, ids: rows.iter().map(|r| r.entry_id.to_ascii_lowercase()).collect(), versions: crate::amanah::versions(rows), own: OnceCell::new() })
    }

    fn personal(&self, word: &str) -> Option<&crate::amanah::Version> {
        self.versions.iter().find(|v| v.track == n::TRACK_PERSONAL && v.entry_id.eq_ignore_ascii_case(word))
    }

    fn guilds(&self) -> impl Iterator<Item = (&crate::amanah::Version, String)> {
        self.versions.iter().filter(|v| v.track != n::TRACK_PERSONAL).filter_map(|v| Some((v, galeed_roster::pointer(&v.track)?.1.to_ascii_lowercase())))
    }
}

pub struct Sources<'a> {
    data: &'a Path,
    net: &'a Net,
    eps: &'a Endpoints,
    pub place: Place,
    _pinned: Pinned,
    ledgers: Vec<Held<'a>>,
    guilds: RefCell<BTreeMap<String, Result<Rc<GuildAsked>, String>>>,
}

fn unknown_covenant(seat: &Seat) -> Result<(), String> {
    if seat.accepted == 0 { Ok(()) } else { Err(crate::lang::with_detail(n::R_PAYOUT_UNDETERMINED, n::R_COVENANT_UNKNOWN)) }
}


impl<'a> Sources<'a> {
    pub fn open(data: &'a Path, addr: &'a str, net: &'a Net, eps: &'a Endpoints, chain: u64, registry: &str) -> Result<Sources<'a>, String> {
        let own = Held::of(data, addr)?;
        let pinned = pr::pinned(net, eps, chain, registry).map_err(|u| said(&u))?;
        Ok(Sources { data, net, eps, place: pinned.place.clone(), _pinned: pinned, ledgers: vec![own], guilds: RefCell::new(BTreeMap::new()) })
    }

    pub fn beside(mut self, holder: &'a str) -> Result<Sources<'a>, String> {
        self.ledgers.push(Held::of(self.data, holder)?);
        Ok(self)
    }

    fn read_of(&self, h: &Held) -> Result<Option<Rc<pr::JudgeRead>>, String> {
        h.own
            .get_or_init(|| {
                let (root, _) = super::ledger_at(self.data, h.account).ok_or_else(|| "no-key".to_string())?;
                let root = root.to_ascii_lowercase();
                let sent = pr::sent_of_ledger(self.net, self.eps, &self.place, &root, &h.ids).map_err(|u| said(&u))?;
                if !pr::declares(&sent) {
                    return Ok(None);
                }
                pr::read_judge_payouts(self.net, self.eps, &self.place, &root, &sent).map(|r| Some(Rc::new(r))).map_err(|u| said(&u))
            })
            .clone()
    }

    pub fn own(&self) -> Result<Option<Rc<pr::JudgeRead>>, String> {
        self.read_of(&self.ledgers[0])
    }

    pub fn guild(&self, address: &str) -> Result<Rc<GuildAsked>, String> {
        let address = address.to_ascii_lowercase();
        if let Some(got) = self.guilds.borrow().get(&address) {
            return got.clone();
        }
        let got = ask_guild(Some((self.data, self.ledgers[0].account)), self.net, self.eps, &self.place, &address).map(Rc::new).map_err(|u| said(&u));
        self.guilds.borrow_mut().insert(address, got.clone());
        got
    }

    fn guilds_for(&self, word: &str) -> (bool, BTreeSet<String>) {
        let theirs = || self.ledgers.iter().flat_map(Held::guilds);
        let named: BTreeSet<String> = theirs().filter(|(v, _)| v.text_sha256.eq_ignore_ascii_case(word)).map(|(_, g)| g).collect();
        if named.is_empty() { (false, theirs().map(|(_, g)| g).collect()) } else { (true, named) }
    }

    pub fn covers(&self, seat: &Seat) -> Result<Vec<(String, Cover)>, String> {
        if let Some((held, v)) = self.ledgers.iter().find_map(|h| Some((h, h.personal(&seat.amanah_hash)?))) {
            let Some(own) = self.read_of(held)? else { return Ok(Vec::new()) };
            if !own.publisher.on_track(seat) && galeed_payout::publisher::covenant_names(&v.body, self.place.chain, &seat.contract, &seat.code_hash) {
                return Err(crate::lang::with_detail(n::R_PAYOUT_UNDETERMINED, n::R_COVENANT_NOT_HERE));
            }
            return Ok(law::cover(&own.publisher, seat).map(|c| (NAMED.to_string(), c)).into_iter().collect());
        }
        let (mut known, guilds) = self.guilds_for(&seat.amanah_hash);
        let mut out = Vec::new();
        for g in guilds {
            let read = self.guild(&g)?;
            known |= read.read.guild.on_track(seat);
            out.extend(read.read.guild.covers(seat).into_iter().map(|(_, c)| (g.clone(), c)));
        }
        if !known {
            unknown_covenant(seat)?;
        }
        Ok(out)
    }

    pub fn account_seats(&self, contract: &str, holder: &str) -> Result<Vec<Facts>, String> {
        let chain = self.place.chain;
        let Some(code) = venue_code(self.net, self.eps, chain, contract).map_err(|u| said(&u))? else { return Ok(Vec::new()) };
        let record = self.net.record_for(holder);
        let got = galeed_venue::read::discover_in(&self.net.wire, self.eps, chain, holder, Some(contract), &code, self.eps.start(chain), record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)).map_err(|e| said(&Unread::read(Item::Seats)(e)))?;
        if let Some(r) = &record {
            r.save_said();
        }
        let unread = || said(&Unread::said(Item::Seats, CHAIN_UNREAD));
        if !got.value.unread.is_empty() {
            return Err(unread());
        }
        let mut seated: Vec<pr::Seated> = Vec::new();
        for i in got.value.instances.iter().filter(|x| x.address.eq_ignore_ascii_case(contract)) {
            seated.push(pr::Seated { judge: holder.to_ascii_lowercase(), case_id: hex32_bytes(&i.case_id).ok_or_else(unread)?, seat: i.seat, block: i.block.ok_or_else(unread)? });
        }
        seated.sort_by_key(|s| (s.block, s.case_id, s.seat));
        galeed_venue::read::faces_together(&self.net.wire, self.eps, chain, &seated.iter().map(|s| (contract.to_string(), s.case_id, s.seat)).collect::<Vec<_>>());
        galeed_chain::chaintime::times_ahead(&self.net.wire, self.eps, chain, &seated.iter().map(|s| s.block).collect::<Vec<_>>());
        let mut out = Vec::new();
        for s in &seated {
            let mut f = check::outline(&pr::Line::of(self.net, self.eps, &self.place), &At { contract, code: &code }, s, check::others_of(&seated, s)).map_err(|u| said(&u))?;
            timed(self.net, self.eps, chain, &mut f).map_err(|u| said(&u))?;
            out.push(f);
        }
        Ok(out)
    }

    pub fn target(&self, contract: &str, holder: &str, earned: bool) -> Target {
        self.weigh(contract, holder, earned).target
    }

    pub fn weigh(&self, contract: &str, holder: &str, earned: bool) -> Weighed {
        let seats = match self.account_seats(contract, holder) {
            Ok(seats) if earned && seats.is_empty() => Err(said(&Unread::said(Item::Seats, n::R_NO_SEAT_FOUND))),
            other => other,
        };
        let seats = match seats {
            Ok(s) => s,
            Err(why) => return Weighed { seats: Vec::new(), target: Target::Undetermined(why) },
        };
        let covers: Vec<Result<Vec<(String, Cover)>, String>> = seats.iter().map(|f| self.covers(&f.seat)).collect();
        let target = target_of(&seats, &covers);
        Weighed { seats: seats.into_iter().map(|f| (f.case, f.number)).zip(covers).map(|(at, c)| Seated { case: at.0, seat: at.1, cover: c.map(|c| c.into_iter().next()) }).collect(), target }
    }
}

pub struct Seated {
    pub case: String,
    pub seat: u64,
    pub cover: Result<Option<(String, Cover)>, String>,
}

pub struct Weighed {
    pub seats: Vec<Seated>,
    pub target: Target,
}

fn target_of(seats: &[Facts], covers: &[Result<Vec<(String, Cover)>, String>]) -> Target {
    let taken = |f: &Facts| crate::stage::taken_on(f.seat.accepted);
    let any = seats.iter().any(taken);
    let weighed: Vec<_> = seats.iter().zip(covers).filter(|(f, _)| !any || taken(f)).collect();
    let mut asked: Vec<Asked<(String, u64)>> = Vec::new();
    for (f, c) in &weighed {
        match c {
            Ok(c) => asked.push(Asked { seat: (f.case.clone(), f.number), answers: c.iter().map(|(_, c)| c.destinations().to_vec()).collect() }),
            Err(why) => return Target::Undetermined(why.clone()),
        }
    }
    match register::to(&asked) {
        To::Own => Target::Own,
        To::Mixed(a, b) => Target::Mixed(a, b),
        To::Declared(to) => match weighed.iter().filter_map(|(_, c)| c.as_ref().ok()).flatten().find(|(_, c)| c.destinations().contains(&to)) {
            Some((issuer, cover)) => Target::Declared(Box::new(Goes { to, cover: cover.clone(), issuer: issuer.clone() })),
            None => Target::Own,
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goes {
    pub to: Destination,
    pub cover: Cover,
    pub issuer: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Own,
    Declared(Box<Goes>),
    Undetermined(String),
    Mixed((String, u64), (String, u64)),
}

pub fn mixed_said(a: &(String, u64), b: &(String, u64)) -> String {
    crate::lang::with_detail(n::R_PAYOUT_MIXED, format!("{}#{} {}#{}", a.0, a.1, b.0, b.1))
}

pub fn terms_with(rows: &[Share], rest: &str) -> Option<galeed_anchor::split::Terms> {
    let at = |a: &str| hexform::is_hex20(a).then(|| hexform::decode_form(a).try_into().ok()).flatten();
    galeed_anchor::split::Terms::new(rows.iter().map(|r| Some((at(&r.payee)?, u16::try_from(r.bps).ok()?))).collect::<Option<_>>()?, at(&rest.trim().to_ascii_lowercase())?)
}

pub fn same_rows(terms: &galeed_anchor::split::Terms, rows: &[Share]) -> bool {
    terms_with(rows, &hexform::encode(&terms.rest())).is_some_and(|t| t.shares() == terms.shares())
}

pub fn shares_face(rows: &[Share]) -> Value {
    Value::Arr(rows.iter().map(|r| cmd::obj(vec![(m::BPS, Value::Int(r.bps)), (m::PAYEE, cmd::s(&r.payee))])).collect())
}

pub fn destination_face(d: &Destination) -> Value {
    match d {
        Destination::Address(a) => cmd::obj(vec![(m::PAYOUT, cmd::s(a))]),
        Destination::Table(rows) => cmd::obj(vec![(n::K_SPLIT, shares_face(rows))]),
    }
}

pub fn declared_face(g: &Goes, rest: Option<&str>, instance: Option<&str>, opened: Option<&str>) -> Value {
    let mut out = vec![(n::K_COVER, answer::cover(&g.cover)), (n::K_ISSUER, cmd::s(&g.issuer))];
    match &g.to {
        Destination::Address(a) => out.push((m::PAYOUT, cmd::s(a))),
        Destination::Table(rows) => {
            out.push((n::K_SPLIT, shares_face(rows)));
            out.extend(rest.map(|r| ("rest", cmd::s(r))));
            out.extend(instance.map(|r| (n::K_INSTANCE, cmd::s(r))));
            out.push((n::K_OPENED, opened.map_or(Value::Null, cmd::s)));
        }
    }
    cmd::obj(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standard {
    Here,
    Absent,
    Other(String),
    Unread(String),
}

impl Standard {
    pub fn word(&self) -> &'static str {
        match self {
            Standard::Here => "here",
            Standard::Absent => "absent",
            Standard::Other(_) => "other-code",
            Standard::Unread(_) => "unread",
        }
    }
}

pub(super) fn standard_at(net: &Net, eps: &Endpoints, chain: u64) -> Standard {
    match galeed_venue::split::standard_code(&net.wire, eps, chain).map(|s| s.value) {
        Err(e) => Standard::Unread(said(&Unread::read(Item::Split)(e))),
        Ok(h) if h == galeed::literals::SPLIT_CODE_HASH => Standard::Here,
        Ok(h) if h == galeed_anchor::split::no_code_hash() => Standard::Absent,
        Ok(h) => Standard::Other(h),
    }
}

pub fn standard_on(w: &Wire) -> Standard {
    match net_with_wire(w) {
        Ok((net, eps)) => standard_at(&net, &eps, w.chain_id),
        Err(why) => Standard::Unread(why),
    }
}

pub(super) fn standard_here(net: &Net, eps: &Endpoints, chain: u64) -> Result<(), String> {
    match standard_at(net, eps, chain) {
        Standard::Here => Ok(()),
        Standard::Absent => Err(n::R_SPLIT_ABSENT.to_string()),
        Standard::Other(h) => Err(crate::lang::with_detail(n::R_SPLIT_CODE, h)),
        Standard::Unread(why) => Err(why),
    }
}

pub type Answered = (Vec<galeed_anchor::split::Row>, [u8; 20]);

pub fn confirmed(terms: &galeed_anchor::split::Terms, got: &Answered) -> Result<(), String> {
    if got.0.is_empty() {
        return Err(n::R_SPLIT_UNOPENED.to_string());
    }
    if got.0 == terms.shares() && got.1 == terms.rest() { Ok(()) } else { Err(n::R_SPLIT_TERMS.to_string()) }
}


fn terms_there(net: &Net, eps: &Endpoints, chain: u64, instance: &[u8; 20]) -> Result<Answered, String> {
    galeed_venue::split::terms_of(&net.wire, eps, chain, instance).map(|s| s.value).map_err(|e| said(&Unread::read(Item::Split)(e)))
}

pub fn unopened(net: &Net, eps: &Endpoints, chain: u64, terms: &galeed_anchor::split::Terms) -> Result<bool, String> {
    standard_here(net, eps, chain)?;
    terms_there(net, eps, chain, &terms.instance()).map(|t| t.0.is_empty())
}

pub fn opened(net: &Net, eps: &Endpoints, chain: u64, key: &galeed::cryptox::Privkey, terms: &galeed_anchor::split::Terms) -> Result<Option<String>, String> {
    standard_here(net, eps, chain)?;
    let instance = terms.instance();
    let mut sent = None;
    if terms_there(net, eps, chain, &instance)?.0.is_empty() {
        let call = galeed_anchor::tx::Call::Split(galeed_anchor::split::SplitCall::Open(terms.clone()));
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        let (signed, receipt) = net.send_call(eps, chain, key, &call, &mut weakest).map_err(|f| says_of(&f))?;
        let face = galeed_cli::net::receipt_face(&signed, &receipt);
        if face.get(n::K_OK) != Some(&Value::Bool(true)) {
            return Err(says_of(&face));
        }
        sent = Some(hexform::encode(&signed.tx_hash));
    }
    confirmed(terms, &terms_there(net, eps, chain, &instance)?)?;
    Ok(sent)
}

pub fn row_face(j: &Judged) -> Value {
    let (f, a) = (&j.facts, &j.answer);
    let mut out = vec![
        (n::K_CONTRACT, cmd::s(&f.seat.contract)),
        (n::K_CASE, cmd::s(&f.case)),
        (n::O_SEAT, Value::Int(f.number)),
        (n::K_JUDGE, cmd::s(&f.seat.judge)),
        (n::K_BLOCK, Value::Int(f.seat.block_number)),
        ("at", if f.seat.block_timestamp == 0 { Value::Null } else { Value::Int(f.seat.block_timestamp) }),
        (n::K_TOKEN, cmd::s(&f.token)),
        (n::K_REGISTERED, f.seat.payout.as_deref().map_or(Value::Null, cmd::s)),
    ];
    out.push((n::K_VERDICT, cmd::s(a.verdict.word())));
    out.extend(a.reason.map(|r| (n::K_REASON, cmd::s(r.word()))));
    if let Some(c) = &a.cover {
        out.extend([(n::K_COVER, answer::cover(c)), (n::K_CREDITED, cmd::s(&a.credited)), (n::K_DUE, a.due().map_or(Value::Null, |d| cmd::s(&d)))]);
        out.push((n::K_DESTINATIONS, Value::Arr(c.destinations().iter().map(destination_face).collect())));
        if let Cover::Referral { note, in_force, .. } = c {
            out.extend([(m::CLIENT, cmd::s(&note.doc.client)), (m::BROKER, cmd::s(&in_force.doc.broker)), ("noteTx", j.txs.1.as_deref().map_or(Value::Null, cmd::s))]);
        }
        out.push((n::K_REGISTERED_TERMS, j.split.fixed.as_deref().map_or(Value::Null, shares_face)));
        out.push(("declarationTx", j.txs.0.as_deref().map_or(Value::Null, cmd::s)));
    }
    out.extend(j.under.as_deref().map(|u| (n::K_UNDER, cmd::s(u))));
    if j.under.is_some() {
        out.push((n::K_ON_ROSTER, j.on_roster.map_or(Value::Null, Value::Bool)));
    }
    cmd::obj(out)
}

pub fn overall_face(rows: &[Result<Verdict, ()>]) -> Value {
    check::overall(rows.iter().map(|r| r.ok())).map_or(Value::Null, |v| cmd::s(v.word()))
}

pub fn judged_guild(net: &Net, eps: &Endpoints, place: &Place, g: &GuildAsked, f: Facts, record: &[String]) -> Result<Judged, String> {
    check::judged_guild(&pr::Line::of(net, eps, place), &g.read, f, record).map_err(|u| said(&u))
}

pub fn judged_named(net: &Net, eps: &Endpoints, place: &Place, read: &pr::JudgeRead, f: Facts) -> Result<Judged, String> {
    check::judged_named(&pr::Line::of(net, eps, place), read, f).map_err(|u| said(&u))
}

struct Verifying<'a> {
    line: &'a pr::Line<'a>,
    contract: String,
    code: String,
    only: Option<(String, Option<u64>)>,
}

impl Verifying<'_> {
    fn wanted(&self, s: &pr::Seated) -> bool {
        self.only.as_ref().is_none_or(|(case, seat)| (case.is_empty() || s.case() == *case) && seat.is_none_or(|n| n == s.seat))
    }

    fn at(&self) -> At<'_> {
        At { contract: &self.contract, code: &self.code }
    }

    fn unread_row(&self, s: &pr::Seated, u: &Unread) -> Value {
        cmd::obj(vec![
            (n::K_CONTRACT, cmd::s(&self.contract)),
            (n::K_CASE, cmd::s(&s.case())),
            (n::O_SEAT, Value::Int(s.seat)),
            (n::K_JUDGE, cmd::s(&s.judge)),
            (n::K_BLOCK, Value::Int(s.block)),
            (n::K_VERDICT, Value::Null),
            (n::K_UNREAD, unread_face(&said(u))),
        ])
    }

    fn found(&self, cases: Vec<Case<Unread>>, first: Option<String>) -> Found {
        let mut out = Found { first, ..Found::default() };
        for c in cases {
            match &c.got {
                Err(u) => out.push(Err(()), self.unread_row(&c.at, u)),
                Ok(j) if self.only.is_none() && c.apart.is_some() && j.answer.verdict == Verdict::OutOfScope => {}
                Ok(j) => out.push(Ok(j.answer.verdict), c.root.as_deref().map_or_else(|| row_face(j), |r| cmd::with(row_face(j), "root", cmd::s(r)))),
            }
            out.apart.extend(c.apart.iter().map(|(on, j)| cmd::with(row_face(j), n::K_CHAIN, Value::Int(*on))));
        }
        out
    }

    fn guild(&self, address: &str) -> Result<Found, Unread> {
        let g = check::ask_guild(self.line, address)?;
        let all = pr::seated_on(self.line.net, self.line.eps, self.line.place, &self.contract)?;
        let asked: Vec<&pr::Seated> = all.iter().filter(|s| self.wanted(s)).collect();
        let cases = check::guild_cases(self.line, &g, &self.at(), &all, &asked, self.only.is_some());
        Ok(self.found(cases, Some(g.read.guild.first().address.clone())))
    }

    fn judge(&self, address: &str) -> Result<Found, Unread> {
        let sent = pr::sent_by_everyone(self.line.net, self.line.eps, self.line.place)?;
        let keys = check::judge_keys(self.line, address, &sent)?;
        let all = pr::seated_on(self.line.net, self.line.eps, self.line.place, &self.contract)?;
        let asked: Vec<&pr::Seated> = all.iter().filter(|s| keys.contains(&s.judge) && self.wanted(s)).collect();
        let cases = check::judge_cases(self.line, &mut Ledgers { sent: &sent, read: BTreeMap::new() }, &self.at(), &all, &asked);
        Ok(self.found(cases, None))
    }
}

#[derive(Default)]
struct Found {
    first: Option<String>,
    verdicts: Vec<Result<Verdict, ()>>,
    rows: Vec<Value>,
    apart: Vec<Value>,
}

impl Found {
    fn push(&mut self, v: Result<Verdict, ()>, row: Value) {
        self.verdicts.push(v);
        self.rows.push(row);
    }
}

fn asked_face(place: &Place, who: &super::referral::IssuerOf) -> Value {
    let (k, a) = match who {
        super::referral::IssuerOf::Guild(a) => (m::GUILD, a),
        super::referral::IssuerOf::Judge(a) => (n::K_JUDGE, a),
    };
    cmd::obj(vec![(k, cmd::s(a)), (n::K_CHAIN, Value::Int(place.chain)), (n::K_REGISTRY, cmd::s(&place.registry)), (n::K_BOOK, place.book.as_deref().map_or(Value::Null, cmd::s)), (n::K_BLOCK, Value::Int(place.block))])
}

fn unconcluded(asked: Option<Value>, u: &Unread) -> Value {
    let mut out = vec![(n::K_VERDICT, Value::Null), (n::K_SEATS, Value::Arr(Vec::new())), (n::K_UNREAD, unread_face(&said(u)))];
    out.extend(asked.map(|a| (n::K_ASKED, a)));
    cmd::obj(out)
}

#[allow(clippy::too_many_arguments)]
pub fn verify(home: Home, net: &Net, eps: &Endpoints, chain: u64, registry: &str, issuer: &str, contract: &str, case: Option<&str>, seat: Option<u64>) -> Result<Value, String> {
    let contract = galeed_cli::addressing::read_address(contract, false).map_err(|f| super::referral::incomplete(&format!("{}:{}", n::O_CONTRACT, f.word())))?;
    let given = super::referral::issuer_address(issuer, chain)?;
    let pinned = match pr::pinned(net, eps, chain, registry) {
        Ok(p) => p,
        Err(u) => return Ok(unconcluded(None, &u)),
    };
    let who = match super::referral::issuer_kind(net, eps, &pinned.place, given) {
        Ok(w) => w,
        Err(u) => return Ok(unconcluded(None, &u)),
    };
    let asked = asked_face(&pinned.place, &who);
    let code = match venue_code(net, eps, chain, &contract) {
        Ok(Some(c)) => c,
        Ok(None) => return Ok(cmd::obj(vec![(n::K_VERDICT, cmd::s(Verdict::OutOfScope.word())), (n::K_SEATS, Value::Arr(Vec::new())), (n::K_ASKED, asked)])),
        Err(u) => return Ok(unconcluded(Some(asked), &u)),
    };
    let only = (case.is_some() || seat.is_some()).then(|| (case.unwrap_or_default().trim().to_ascii_lowercase(), seat));
    let found = Desk::of(home, chain).on(net, eps, &pinned.place, |line| {
        let v = Verifying { line, contract, code, only };
        match &who {
            super::referral::IssuerOf::Guild(a) => v.guild(a),
            super::referral::IssuerOf::Judge(a) => v.judge(a),
        }
    });
    let found = match found {
        Ok(f) => f,
        Err(u) => return Ok(unconcluded(Some(asked), &u)),
    };
    let asked = found.first.as_deref().map_or_else(|| asked.clone(), |k| cmd::with(asked.clone(), n::K_FIRST, cmd::s(k)));
    let mut out = vec![(n::K_VERDICT, overall_face(&found.verdicts)), (n::K_SEATS, Value::Arr(found.rows)), (n::K_ASKED, asked)];
    if !found.apart.is_empty() {
        out.push((n::K_APART, Value::Arr(found.apart)));
    }
    Ok(cmd::obj(out))
}

pub fn verify_over(home: Home, first: &Wire, issuer: &str, contract: &str, case: Option<&str>, seat: Option<u64>) -> Result<Value, String> {
    let set = home.and_then(|(d, a)| crate::endpoints::home_chains(d, a)).unwrap_or_default();
    let guild = galeed_roster::pointer(issuer.trim()).filter(|(c, _)| set.contains(c)).map(|(_, a)| a.to_ascii_lowercase());
    let on = |w: &Wire| -> Result<Value, String> {
        let (net, eps) = super::referral::registry_net(w)?;
        let there = guild.as_deref().filter(|_| set.contains(&w.chain_id)).map(|a| galeed_roster::pointer_string(w.chain_id, a));
        verify(home, &net, &eps, w.chain_id, &w.registry, there.as_deref().unwrap_or(issuer), contract, case, seat)
    };
    let others = home.into_iter().flat_map(|(d, a)| set.iter().filter(|c| **c != first.chain_id).map(move |c| crate::endpoints::read_line(d, a, *c)));
    let lines: Vec<Wire> = std::iter::once(first.clone()).chain(others).collect();
    if let [only] = lines.as_slice() {
        return on(only);
    }
    let at = galeed_cli::addressing::read_address(contract, false).map_err(|f| super::referral::incomplete(&format!("{}:{}", n::O_CONTRACT, f.word())))?;
    let code = |w: &Wire| net_with_wire(w).map_err(|e| Unread::said(Item::Venue, e)).and_then(|(net, eps)| venue_code(&net, &eps, w.chain_id, &at));
    let read: Vec<(&Wire, Result<Option<String>, Unread>)> = lines.iter().map(|w| (w, code(w))).collect();
    let there: Vec<&Wire> = read.iter().filter(|(_, c)| matches!(c, Ok(Some(_)))).map(|(w, _)| *w).collect();
    if there.is_empty() {
        return on(read.iter().find(|(_, c)| c.is_err()).map_or(first, |(w, _)| *w));
    }
    let rank = |v: &Value| match v.get(n::K_VERDICT).and_then(Value::as_str).and_then(Verdict::of_word) {
        Some(Verdict::Broken) => 0,
        None => 1,
        Some(v) => 2 + Verdict::WORST_FIRST.iter().position(|x| *x == v).unwrap_or_default(),
    };
    let mut got: Vec<Value> = there.into_iter().map(on).collect::<Result<_, _>>()?;
    got.sort_by_key(rank);
    Ok(got.swap_remove(0))
}

pub fn facts_of_watched(code: &str, s: &crate::watch::Seat, at: Option<u64>, others: Option<Vec<u64>>) -> Result<Facts, String> {
    let bad = |item: Item, why: String| said(&Unread::said(item, why));
    let block = s.block.ok_or_else(|| bad(Item::Seats, CHAIN_UNREAD.to_string()))?;
    let others = others.ok_or_else(|| bad(Item::Seats, CHAIN_UNREAD.to_string()))?;
    let read = pr::seat_read(&s.read).ok_or_else(|| bad(Item::Seat, CHAIN_UNREAD.to_string()))?;
    let mut seat = check::law_seat(&At { contract: &s.at, code }, &read, block, others);
    seat.block_timestamp = at.ok_or_else(|| bad(Item::Times, block.to_string()))?;
    Ok(Facts { case: s.case_id.to_ascii_lowercase(), number: s.seat, token: s.token.to_ascii_lowercase(), seat })
}

pub fn registered_here(net: &Net, eps: &Endpoints, place: &Place, f: &mut Facts) {
    f.seat.payout = pr::Line::of(net, eps, place).payout(&f.seat.contract, &f.seat.judge, &f.token).ok().flatten();
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_anchor::split::Terms;

    #[test]
    fn terms_that_differ_by_one_row_or_in_who_takes_the_rest_are_never_registered() {
        let t = Terms::new(vec![([0xb1; 20], 1_000), ([0xc1; 20], 500)], [0xe1; 20]).unwrap();
        let same = (t.shares().to_vec(), t.rest());
        assert_eq!(confirmed(&t, &same), Ok(()));
        let mut one = same.clone();
        one.0[1].1 = 501;
        let mut more = same.clone();
        more.0.push(([0xd1; 20], 1));
        for other in [one, more, (same.0.clone(), [0xe2; 20]), (vec![same.0[1], same.0[0]], same.1)] {
            assert_eq!(confirmed(&t, &other), Err(n::R_SPLIT_TERMS.to_string()), "victim: a judge registered for good to a split that pays by other terms: {other:?}");
        }
        assert_eq!(confirmed(&t, &(Vec::new(), [0; 20])), Err(n::R_SPLIT_UNOPENED.to_string()));
    }

    #[test]
    fn a_seat_not_read_leaves_no_conclusion_unless_another_is_broken() {
        let said = |rows: &[Result<Verdict, ()>]| overall_face(rows);
        assert_eq!(said(&[Ok(Verdict::Declared), Err(())]), Value::Null, "victim: a broker told all is as declared while one seat was never read");
        assert_eq!(said(&[Err(()), Ok(Verdict::Broken)]), cmd::s("broken"), "a breach that is read stands whatever else is not");
        assert_eq!(said(&[Ok(Verdict::Declared), Ok(Verdict::Pending)]), cmd::s("pending"));
        assert_eq!(said(&[]), cmd::s("out-of-scope"));
    }

    #[test]
    fn two_seats_that_go_two_ways_are_both_named() {
        let (a, b) = ((format!("0x{}", "0a".repeat(32)), 0), (format!("0x{}", "0b".repeat(32)), 3));
        let why = mixed_said(&a, &b);
        assert!(why.starts_with(n::R_PAYOUT_MIXED) && why.contains(&format!("{}#0", a.0)) && why.contains(&format!("{}#3", b.0)), "{why}");
        assert_eq!(unread_of("payout-unread:seat:cases.chain-unread"), Some(("seat", "cases.chain-unread")));
        assert_eq!(unread_of("payout-undetermined:x"), None);
    }
}
