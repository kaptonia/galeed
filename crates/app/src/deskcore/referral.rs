use crate::publish::referral::{self as rr, Draft, Figures};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_cli::v4::referral as rf;

pub fn refused(s: &mut Shell, r: crate::actions::Refusal) {
    let dues = match &s.desk.referral.pressed {
        Some(Draft::Declaration(a)) => Some((false, a.payout.clone())),
        Some(Draft::Dues(a)) if !a.stop => Some((true, a.payout.clone())),
        _ => None,
    };
    match dues {
        Some((d, payout)) if r.name() == n::R_PAYOUT_SIGNING_KEY => {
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
            dues: text_of(r, n::K_KIND) == n::K_DUES,
            contract: text_of(r, n::K_CONTRACT),
            case: text_of(r, n::K_CASE),
            seat: int_of(r, n::O_SEAT),
            judge: text_of(r, "judge"),
            client: text_of(r, rf::m::CLIENT),
            at: r.get("at").and_then(Value::as_int),
            token: text_of(r, n::K_TOKEN),
            verdict: text_of(r, n::K_VERDICT),
            credited: big(r, n::K_CREDITED),
            due: if r.get(n::K_DUES_DUE).is_some() { big(r, n::K_DUES_DUE) } else { big(r, n::K_BROKER_DUE) },
            declaration: text_of(r, rf::m::DECLARATION),
            why: text_of(r, n::K_UNDETERMINED),
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    pub broker: String,
    pub pct: String,
    pub payout: String,
    pub from: String,
    pub until: String,
    pub days: String,
    pub md: String,
    pub tx: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaseRow {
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
    let seats = rr::seats_on(&s.seats, &s.seat_items);
    let found_off: Vec<(u64, String)> = if judge { s.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect() } else { Vec::new() };
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::PayoutCases, move || {
        let got = if judge { rr::judge_cases_on(&data, &addr, &wire, &seats).map(|c| (c.rows, seats.iter().map(|(_, _, x)| x.parties.clone()).collect(), c.unread)) } else { rr::guild_cases_read(&data, &addr, &wire).map(|(rows, parties)| (rows, parties, Vec::new())) };
        let (got, parties, unread) = match got {
            Ok((rows, parties, unread)) => (Ok(build_cases(&rows)), Some(parties), rr::unread_with(found_off, unread)),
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
        let got = rr::registry_net(&wire).and_then(|(net, eps)| {
            let now = crate::publish::chain_now(&net, &eps, wire.chain_id)?;
            rr::own_or_guild(&data, &addr, &net, &eps, wire.chain_id, &wire.registry).map(|i| build_listing(&i, now))
        });
        Box::new(move |s: &mut Shell| {
            if let Ok(l) = &got {
                s.desk.referral.sent.retain(|(w, ..)| !l.decls.iter().any(|d| d.id.eq_ignore_ascii_case(w)) && !l.dues.iter().any(|d| d.id.eq_ignore_ascii_case(w)));
            }
            said_if_failed(s, &got);
            if got.is_ok() {
                s.desk.referral.cases = None;
            }
            s.desk.referral.mine = Some(got);
            s.desk.referral.local = None;
        })
    });
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub form: Form,
    pub replacing: Option<String>,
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
    pub verified: Option<Result<Value, String>>,
    pub mine: Option<Result<Listing, String>>,
    pub guilds: Option<Result<Vec<(String, Listing)>, String>>,
    pub cases: Option<Result<Vec<CaseRow>, String>>,
    pub cases_chain_failed: bool,
    pub cases_unread: Vec<(u64, String)>,
    pub code: Vec<(String, Result<Option<String>, String>)>,
    pub ask: Option<Draft>,
    pub figures: Option<Result<Figures, String>>,
    pub sent: Vec<(String, Draft, Option<String>)>,
    pub pressed: Option<Draft>,
    pub pressed_was: Option<Draft>,
    pub payout_said: Option<(bool, String, String)>,
    pub local: Option<Local>,
    pub parties: Option<Vec<Vec<String>>>,
    pub owner: (String, String),
}

pub fn build_listing(i: &rf::Issued, now: u64) -> Listing {
    let lines = galeed_cli::v4::payrule::lines(i);
    let note_of = |id: &str| i.notes.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)).map(|(_, n)| n.clone()).unwrap_or_default();
    let mut decls = Vec::new();
    for (k, v) in rr::listing(i, now, None) {
        if k != n::K_DECLARATIONS {
            continue;
        }
        let Value::Arr(faces) = v else { continue };
        for f in faces {
            let id = text_of(&f, n::K_ID);
            let line = galeed_cli::v4::payrule::line_of(&lines, &id).map(|(l, _)| l.versions.iter().map(|x| x.id.clone()).collect()).unwrap_or_else(|| vec![id.clone()]);
            let clients = rr::listing(i, now, Some(&id))
                .into_iter()
                .filter(|(k, _)| *k == n::K_CLIENTS)
                .flat_map(|(_, v)| match v {
                    Value::Arr(a) => a,
                    _ => Vec::new(),
                })
                .map(|c| ClientRow { id: text_of(&c, n::K_ID), addr: text_of(&c, rf::m::CLIENT), until: int_of(&c, rf::m::UNTIL), at: c.get("at").and_then(Value::as_int), tx: opt_text(&c, "tx"), status: text_of(&c, n::K_STATUS) })
                .collect();
            decls.push(Decl {
                note: note_of(&id),
                broker: text_of(&f, rf::m::BROKER),
                bps: int_of(&f, rf::m::BROKER_BPS),
                payout: text_of(&f, rf::m::PAYOUT),
                from: int_of(&f, rf::m::FROM),
                until: int_of(&f, rf::m::UNTIL),
                days: int_of(&f, rf::m::CLIENT_DAYS),
                status: text_of(&f, n::K_STATUS),
                live: int_of(&f, n::K_LIVE),
                block: int_of(&f, "block"),
                at: f.get("at").and_then(Value::as_int),
                tx: opt_text(&f, "tx"),
                replaces: opt_text(&f, rf::m::REPLACES),
                consent: opt_text(&f, rf::m::CONSENT_TX),
                replaced_by: opt_text(&f, n::K_REPLACED_BY),
                line,
                clients,
                id,
            });
        }
    }
    let mut dues = Vec::new();
    for (k, v) in rr::dues_listing(i, now) {
        if k != n::K_DUES {
            continue;
        }
        let Value::Arr(faces) = v else { continue };
        for f in faces {
            let id = text_of(&f, n::K_ID);
            dues.push(DuesRow { note: note_of(&id), current: f.get(n::K_CURRENT) == Some(&Value::Bool(true)), status: text_of(&f, n::K_STATUS), payout: text_of(&f, rf::m::PAYOUT), bps: int_of(&f, rf::m::DUES_BPS), from: int_of(&f, rf::m::FROM), until: int_of(&f, rf::m::UNTIL), at: f.get("at").and_then(Value::as_int), tx: opt_text(&f, "tx"), id });
        }
    }
    Listing { decls, dues, now }
}

pub(crate) fn opt_text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub decls: Vec<Decl>,
    pub dues: Vec<DuesRow>,
    pub now: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Local {
    pub company: Option<String>,
    pub version: Option<Result<crate::amanah::Version, String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuesRow {
    pub id: String,
    pub current: bool,
    pub status: String,
    pub payout: String,
    pub bps: u64,
    pub from: u64,
    pub until: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decl {
    pub id: String,
    pub broker: String,
    pub bps: u64,
    pub payout: String,
    pub from: u64,
    pub until: u64,
    pub days: u64,
    pub status: String,
    pub live: u64,
    pub block: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub replaces: Option<String>,
    pub consent: Option<String>,
    pub replaced_by: Option<String>,
    pub note: String,
    pub line: Vec<String>,
    pub clients: Vec<ClientRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientRow {
    pub id: String,
    pub addr: String,
    pub until: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
    pub status: String,
}
