use crate::publish::referral::{self as rr, Draft, Figures};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use crate::publish::covered as cd;
use galeed_payout::doc::{m, Body, Dues, DuesTo, Referral, ReferralTo, Segment, Share};

pub fn refused(s: &mut Shell, r: crate::actions::Refusal) {
    let dues = match &s.desk.referral.pressed {
        Some(Draft::Declaration(a)) => Some((false, if a.split { a.guild_share.as_ref().map(|g| g.0.clone()).unwrap_or_default() } else { a.payout.clone() })),
        Some(Draft::Dues(a)) if !a.stop => Some((true, a.payout.clone())),
        _ => None,
    };
    match dues {
        Some((d, payout)) if [n::R_PAYOUT_SIGNING_KEY, n::R_PAYOUT_NO_CONTRACT].contains(&r.name().split(crate::lang::DETAIL_JOIN).next().unwrap_or_default()) => {
            s.desk.referral.payout_said = Some((d, payout, super::refusal_sentence(&r)));
            s.refusal = Some(r);
            s.refusal_seq += 1;
        }
        _ => s.fail(r),
    }
}

pub fn landed(s: &mut Shell, word: &str, ok: bool) {
    let pressed = s.desk.referral.pressed.take();
    s.desk.referral.pressed_was = pressed.clone();
    if ok {
        if let (Some(d), false) = (pressed, word.is_empty()) {
            if s.seat == crate::state::SEATS[1] {
                s.desk.referral.sent.push((word.to_string(), d, None));
            }
        }
        match &s.desk.referral.pressed_was {
            Some(Draft::Declaration(_)) => {
                s.desk.referral.form = Form::default();
                s.desk.referral.replacing = None;
                s.desk.referral.replacing_on = 0;
                s.desk.referral.touched = false;
            }
            Some(Draft::Client(_)) => {
                s.desk.referral.client.clear();
                s.desk.referral.client_until.clear();
                s.desk.referral.client_touched = false;
            }
            Some(Draft::Dues(a)) if !a.stop => {
                s.desk.referral.dues = Form::default();
                s.desk.referral.dues_touched = false;
            }
            _ => {}
        }
        read_mine(s, false);
        read_cases(s, false);
    }
}

pub fn build_cases(rows: &[Value]) -> Vec<CaseRow> {
    let big = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).and_then(|s| s.parse::<u128>().ok());
    rows.iter()
        .map(|r| CaseRow {
            chain: int_of(r, n::K_CHAIN),
            dues: cover_text(r, m::ACT) == n::K_DUES,
            contract: text_of(r, n::K_CONTRACT),
            case: text_of(r, n::K_CASE),
            seat: int_of(r, n::O_SEAT),
            judge: text_of(r, "judge"),
            client: text_of(r, m::CLIENT),
            at: r.get("at").and_then(Value::as_int),
            token: text_of(r, n::K_TOKEN),
            verdict: text_of(r, n::K_VERDICT),
            credited: big(r, n::K_CREDITED),
            due: big(r, n::K_DUE),
            declaration: if cover_text(r, m::ACT) == n::K_DUES { cover_text(r, m::DECLARATION) } else { cover_text(r, n::K_IN_FORCE) },
            why: why_of(r),
            segment: cover_int(r, n::K_SEGMENT),
            bps: cover_int(r, m::BPS),
        })
        .collect()
}

pub fn cover_text(r: &Value, k: &str) -> String {
    r.get(n::K_COVER).map(|c| text_of(c, k)).unwrap_or_default()
}

pub fn cover_int(r: &Value, k: &str) -> Option<u64> {
    r.get(n::K_COVER)?.get(k)?.as_int()
}

pub fn why_of(r: &Value) -> String {
    match r.get(n::K_UNREAD) {
        Some(u) => crate::lang::with_detail(&crate::lang::with_detail(n::R_PAYOUT_UNREAD, text_of(u, n::K_ITEM)), text_of(u, n::K_WHY)),
        None => text_of(r, n::K_REASON),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SegForm {
    pub days: String,
    pub pct: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub broker: String,
    pub own: bool,
    pub payout: String,
    pub guild_pct: String,
    pub payee: String,
    pub pct: String,
    pub from: String,
    pub until: String,
    pub segs: Vec<SegForm>,
    pub forever: bool,
    pub md: String,
}

impl Default for Form {
    fn default() -> Form {
        Form { broker: String::new(), own: false, payout: String::new(), guild_pct: String::new(), payee: String::new(), pct: String::new(), from: String::new(), until: String::new(), segs: vec![SegForm::default()], forever: false, md: String::new() }
    }
}

impl Form {
    pub fn rows(&self) -> &[SegForm] {
        &self.segs[..if self.own { 1 } else { self.segs.len() }]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaseRow {
    pub chain: u64,
    pub dues: bool,
    pub contract: String,
    pub case: String,
    pub seat: u64,
    pub judge: String,
    pub client: String,
    pub at: Option<u64>,
    pub token: String,
    pub verdict: String,
    pub credited: Option<u128>,
    pub due: Option<u128>,
    pub declaration: String,
    pub why: String,
    pub segment: Option<u64>,
    pub bps: Option<u64>,
}

pub(crate) fn int_of(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_int).unwrap_or(0)
}

pub fn read_cases(s: &mut Shell, pressed: bool) {
    let Some(addr) = s.account() else { return };
    if s.reading_now(crate::desk_task::Read::PayoutCases) {
        return;
    }
    let (data, wire, judge) = (s.data.clone(), s.line_first(), s.seat == crate::state::SEATS[0]);
    if let Err(why) = rr::registry_here(&wire) {
        if pressed {
            s.fail(crate::actions::Refusal::named(why.clone()));
        }
        s.desk.referral.cases = Some(Err(why));
        return;
    }
    if judge && !s.cases_read {
        if !pressed && !s.reading_now(crate::deskcore::cases::READ_CHAIN) {
            if let Some(why) = s.chain_says.clone().filter(|w| !crate::deskcore::cases::is_state(w)) {
                s.desk.referral.cases = Some(Err(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), &why)));
                s.desk.referral.cases_chain_failed = true;
                return;
            }
        }
        crate::deskcore::cases::read_chain_then(s, None, pressed, Some(|s: &mut Shell, _ctx, pressed| read_cases(s, pressed)));
        return;
    }
    let (seats, items) = crate::deskcore::cases::seats_read(s);
    let seats = cd::seats_on(&seats, &items);
    let found_off: Vec<(u64, String)> = if judge { s.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect() } else { Vec::new() };
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::PayoutCases, move || {
        let got = if judge { cd::judge_cases_on(&data, &addr, &wire, &seats).map(|c| (c.rows, seats.iter().map(|(_, _, x)| x.parties.clone()).collect(), c.unread)) } else { cd::guild_cases_read(&data, &addr, &wire).map(|(c, parties)| (c.rows, parties, c.unread)) };
        let (got, parties, unread) = match got {
            Ok((rows, parties, unread)) => (Ok(build_cases(&rows)), Some(parties), cd::unread_with(found_off, unread)),
            Err(why) => (Err(why), None, Vec::new()),
        };
        Box::new(move |s: &mut Shell| {
            said_if_failed(s, &got);
            s.desk.referral.cases = Some(got);
            s.desk.referral.parties = parties;
            s.desk.referral.cases_unread = unread;
        })
    });
}

pub(crate) fn text_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub(crate) fn said_if_failed<T>(s: &mut Shell, got: &Result<T, String>) {
    if let Err(why) = got {
        if s.landing_auto && why == galeed_chain::logs::UNDEPLOYED {
            return;
        }
        s.fail(crate::actions::Refusal::named(why.clone()));
    }
}

pub fn read_mine(s: &mut Shell, pressed: bool) {
    let Some(addr) = s.account() else { return };
    if s.reading_now(crate::desk_task::Read::ReferralList) {
        return;
    }
    let (data, wire) = (s.data.clone(), s.line_first());
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::ReferralList, move || {
        let (got, unread) = listings_over(&data, &addr, &wire);
        Box::new(move |s: &mut Shell| {
            if let Ok(l) = &got {
                s.desk.referral.sent.retain(|(w, ..)| !l.decls.iter().any(|d| d.id.eq_ignore_ascii_case(w)) && !l.dues.iter().any(|d| d.id.eq_ignore_ascii_case(w)));
            }
            said_if_failed(s, &got);
            if got.is_ok() {
                s.desk.referral.cases = None;
            }
            s.desk.referral.mine = Some(got);
            s.desk.referral.mine_unread = unread;
            s.desk.referral.local = None;
        })
    });
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verified {
    pub issuer: String,
    pub deployment: String,
    pub got: Result<Value, String>,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub form: Form,
    pub replacing: Option<String>,
    pub replacing_on: u64,
    pub touched: bool,
    pub open_until: bool,
    pub client: String,
    pub client_until: String,
    pub client_touched: bool,
    pub dues: Form,
    pub dues_touched: bool,
    pub dues_open_until: bool,
    pub issuer: String,
    pub deployment: String,
    pub verified: Option<Verified>,
    pub at: Option<(crate::state::ReadAt, std::time::Instant, u64)>,
    pub looked: Option<std::time::Instant>,
    pub mine: Option<Result<Listing, String>>,
    pub mine_unread: Vec<(u64, String)>,
    pub guilds: Option<Result<Vec<(String, Listing)>, String>>,
    pub guilds_unread: Vec<(String, String)>,
    pub cases: Option<Result<Vec<CaseRow>, String>>,
    pub cases_chain_failed: bool,
    pub cases_unread: Vec<(u64, String)>,
    pub code: Vec<(u64, String, Result<Option<String>, String>)>,
    pub ask: Option<Draft>,
    pub ask_on: u64,
    pub figures: Option<Result<Figures, String>>,
    pub sent: Vec<(String, Draft, Option<String>)>,
    pub pressed: Option<Draft>,
    pub pressed_was: Option<Draft>,
    pub payout_said: Option<(bool, String, String)>,
    pub local: Option<Local>,
    pub parties: Option<Vec<Vec<String>>>,
    pub owner: (String, String),
}

pub fn decl_of(id: &str, r: &Referral) -> Decl {
    let (payout, split, guild) = match &r.to {
        ReferralTo::Address(a) => (a.clone(), false, None),
        ReferralTo::Split { guild } => (String::new(), true, guild.clone()),
    };
    Decl { chain: r.chain_id, id: id.to_string(), broker: r.broker.clone(), schedule: r.schedule.clone(), payout, split, guild, from: r.from, until: r.until, replaces: r.replaces.clone(), note: r.note_md.clone().unwrap_or_default(), ..Decl::default() }
}

fn dues_row(id: &str, d: &Dues) -> DuesRow {
    let (payout, split) = match &d.to {
        DuesTo::Address(a) => (a.clone(), false),
        DuesTo::Split { payee } => (payee.clone(), true),
    };
    DuesRow { chain: d.chain_id, id: id.to_string(), payout, split, bps: d.bps, from: d.from, until: d.until, note: d.note_md.clone().unwrap_or_default(), ..DuesRow::default() }
}

pub fn build_listing(i: &rr::Issued, now: u64) -> Listing {
    let p = &i.publisher;
    let rows_under = |id: &str| -> Vec<ClientRow> {
        let placed = i.clients_under(id).map(|x| ClientRow { id: x.id.clone(), addr: x.doc.client.clone(), until: i.ends_of(x), at: Some(x.time), tx: i.txs.get(&x.id).cloned(), status: rr::client_status(x, i, now), segment: i.running(x, now).map(|r| (r.segment as u64, r.bps)) });
        let waiting = i.unplaced.iter().filter_map(|(at, b)| match b {
            Body::Client(c) if c.declaration == id => Some(ClientRow { id: at.clone(), addr: c.client.clone(), until: c.until, status: rr::STATUS_UNPLACED.into(), ..ClientRow::default() }),
            _ => None,
        });
        placed.chain(waiting).collect()
    };
    let mut decls: Vec<Decl> = p
        .declarations
        .iter()
        .map(|d| {
            let clients = rows_under(&d.id);
            Decl { status: rr::declaration_status(d, i, now).into(), live: clients.iter().filter(|c| c.status == rr::STATUS_LIVE).count() as u64, block: d.position.0, at: Some(d.time), tx: i.txs.get(&d.id).cloned(), replaced_by: i.lines.replaced_by(&d.id).map(str::to_string), clients, ..decl_of(&d.id, &d.doc) }
        })
        .collect();
    decls.extend(i.unplaced.iter().filter_map(|(id, b)| match b {
        Body::Referral(r) => Some(Decl { status: rr::STATUS_UNPLACED.into(), clients: rows_under(id), ..decl_of(id, r) }),
        _ => None,
    }));
    let current = galeed_payout::law::dues_current(p, None).map(|d| d.id.clone());
    let dues = p
        .dues
        .iter()
        .map(|d| {
            let status = rr::dues_status(d, current.as_deref(), now);
            DuesRow { current: current.as_deref() == Some(d.id.as_str()), status: status.into(), at: Some(d.time), tx: i.txs.get(&d.id).cloned(), ..d.doc.as_ref().map_or_else(|| DuesRow { id: d.id.clone(), ..DuesRow::default() }, |x| dues_row(&d.id, x)) }
        })
        .collect();
    Listing { decls, dues, now, issued: vec![std::sync::Arc::new(i.clone())] }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub decls: Vec<Decl>,
    pub dues: Vec<DuesRow>,
    pub now: u64,
    pub issued: Vec<std::sync::Arc<rr::Issued>>,
}

impl Listing {
    fn joined(mut self, more: Listing) -> Listing {
        self.decls.splice(0..0, more.decls);
        self.dues.splice(0..0, more.dues);
        self.issued.extend(more.issued);
        self
    }
}

pub fn issued_over(data: &std::path::Path, addr: &str, first: &crate::publish::Wire) -> Vec<(u64, Result<(rr::Issued, u64), String>)> {
    let mut lines = vec![(first.chain_id, Ok(first.clone()))];
    let set = crate::endpoints::home_chains(data, addr).filter(|s| s.contains(&first.chain_id)).unwrap_or_default();
    lines.extend(set.into_iter().filter(|c| *c != first.chain_id).map(|c| (c, crate::endpoints::chain_line(data, addr, c).ok_or_else(|| crate::align::R_NO_NODE.to_string()))));
    let (d, a) = (data.to_path_buf(), addr.to_string());
    let got = crate::endpoints::together(lines, move |_, w: Result<crate::publish::Wire, String>| {
        let w = w?;
        let (net, eps) = rr::registry_net(&w)?;
        let now = crate::publish::chain_now(&net, &eps, w.chain_id)?;
        rr::own_or_guild(&d, &a, &net, &eps, w.chain_id, &w.registry).map(|i| (i, now))
    });
    got.into_iter()
        .map(|(c, g)| match g {
            crate::endpoints::Got::Read(x) => (c, Ok(x)),
            other => (c, Err(crate::endpoints::said_of(&other).unwrap_or_default())),
        })
        .collect()
}

pub type Face = Vec<(&'static str, Value)>;

pub fn faces_over(data: &std::path::Path, addr: &str, first: &crate::publish::Wire, face: impl Fn(&rr::Issued, u64, &[&rr::Issued]) -> Face) -> Result<Face, String> {
    let (mut out, mut unread): (Option<Face>, Vec<(u64, String)>) = (None, Vec::new());
    let read = issued_over(data, addr, first);
    let all: Vec<&rr::Issued> = read.iter().filter_map(|(_, got)| got.as_ref().ok().map(|(i, _)| i)).collect();
    for (c, got) in &read {
        let c = *c;
        let (i, now) = match got {
            Ok(x) => x,
            Err(why) => {
                unread.push((c, why.clone()));
                continue;
            }
        };
        let said = face(i, *now, &all).into_iter().map(|(k, v)| match v {
            Value::Arr(rows) => (k, Value::Arr(crate::publish::covered::on_chain(rows, c))),
            v => (k, if c == first.chain_id { v } else { Value::Null }),
        });
        let Some(all) = out.as_mut() else {
            out = Some(said.collect());
            continue;
        };
        for (k, v) in said {
            if let (Value::Arr(more), Some((_, Value::Arr(rows)))) = (v, all.iter_mut().find(|(x, _)| *x == k)) {
                rows.extend(more);
            }
        }
    }
    let Some(mut all) = out else { return Err(unread.into_iter().next().map_or_else(|| crate::publish::CHAIN_UNREAD.to_string(), |(_, why)| why)) };
    all.push((galeed_cli::names::K_UNREAD_ON, crate::publish::covered::unread_face(&unread)));
    Ok(all)
}

pub fn listings_over(data: &std::path::Path, addr: &str, first: &crate::publish::Wire) -> (Result<Listing, String>, Vec<(u64, String)>) {
    let mut root: Result<Listing, String> = Err(crate::publish::CHAIN_UNREAD.to_string());
    let (mut more, mut unread) = (Vec::new(), Vec::new());
    for (c, got) in issued_over(data, addr, first) {
        match got.map(|(i, now)| build_listing(&i, now)) {
            got if c == first.chain_id => root = got,
            Ok(l) => more.push(l),
            Err(why) => unread.push((c, why)),
        }
    }
    (root.map(|l| more.into_iter().fold(l, Listing::joined)), unread)
}

#[derive(Clone, Debug, Default)]
pub struct Local {
    pub company: Option<String>,
    pub version: Option<Result<crate::amanah::Version, String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuesRow {
    pub chain: u64,
    pub id: String,
    pub current: bool,
    pub status: String,
    pub payout: String,
    pub split: bool,
    pub bps: u64,
    pub from: u64,
    pub until: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decl {
    pub chain: u64,
    pub id: String,
    pub broker: String,
    pub schedule: Vec<Segment>,
    pub payout: String,
    pub split: bool,
    pub guild: Option<Share>,
    pub from: u64,
    pub until: u64,
    pub status: String,
    pub live: u64,
    pub block: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub replaces: Option<String>,
    pub replaced_by: Option<String>,
    pub note: String,
    pub clients: Vec<ClientRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientRow {
    pub id: String,
    pub addr: String,
    pub until: Option<u64>,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub status: String,
    pub segment: Option<(u64, u64)>,
}
