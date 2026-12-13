use crate::lang::{fill1, fill2, t, Key};
use crate::publish::referral::{self as rr, ClientAsk, DeclarationAsk, Draft, DuesAsk, Figures};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_cli::v4::referral as rf;
use galeed_ui::button::Role;
use galeed_ui::own::formrow::{block, num_box, reason, BlockFace, KvVal, BLK, NUM_W};
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::{c, Tone, C};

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

#[derive(Clone, Debug, Default)]
pub struct Local {
    pub company: Option<String>,
    pub version: Option<Result<crate::amanah::Version, String>>,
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
pub struct Listing {
    pub decls: Vec<Decl>,
    pub dues: Vec<DuesRow>,
    pub now: u64,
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

fn text_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn int_of(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_int).unwrap_or(0)
}

fn opt_text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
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

pub fn page_now(s: &Shell) -> u64 {
    let mine = s.desk.referral.mine.as_ref().and_then(|m| m.as_ref().ok()).map_or(0, |l| l.now);
    let guilds = s.desk.referral.guilds.as_ref().and_then(|g| g.as_ref().ok()).map_or(0, |g| g.iter().map(|(_, l)| l.now).max().unwrap_or(0));
    s.chain_now.secs().max(mine).max(guilds)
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

pub fn read_mine(s: &mut Shell, pressed: bool) {
    let Some(addr) = s.account() else { return };
    if s.reading_now(crate::desk_task::Read::ReferralList) {
        return;
    }
    let (data, wire) = (s.data.clone(), s.line_first());
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::ReferralList, move || {
        let got = rr::registry_net(&wire).and_then(|(net, eps)| {
            let now = galeed_chain::chaintime::chain_time(&net.wire, &eps, wire.chain_id).seconds.ok_or_else(|| crate::publish::CHAIN_UNREAD.to_string())?;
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
        if !pressed && !s.reading_now(crate::window::desk::cases::READ_CHAIN) {
            if let Some(why) = s.chain_says.clone().filter(|w| !crate::window::desk::cases::is_state(w)) {
                s.desk.referral.cases = Some(Err(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), &why)));
                s.desk.referral.cases_chain_failed = true;
                return;
            }
        }
        crate::window::desk::cases::read_chain_then(s, None, pressed, Some(|s: &mut Shell, _ctx, pressed| read_cases(s, pressed)));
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

pub fn read_guilds(s: &mut Shell, pressed: bool) {
    let Some(addr) = s.account() else { return };
    if s.reading_now(crate::desk_task::Read::GuildFollow) {
        return;
    }
    let versions = s.ledger.as_ref().and_then(|l| l.rows().ok().map(|r| crate::amanah::versions(r)));
    let Some(versions) = versions else {
        s.read_ledger();
        return;
    };
    let pointers: Vec<String> = crate::guild::memberships(&versions).into_iter().map(|m| m.pointer).collect();
    let wire = s.line_first();
    let _ = addr;
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::GuildFollow, move || {
        let got: Result<Vec<(String, Listing)>, String> = rr::registry_net(&wire).and_then(|(net, eps)| {
            let now = galeed_chain::chaintime::chain_time(&net.wire, &eps, wire.chain_id).seconds.ok_or_else(|| crate::publish::CHAIN_UNREAD.to_string())?;
            pointers.iter().map(|p| rr::issuer_of(&net, &eps, wire.chain_id, &wire.registry, p).map(|(_, i)| (p.clone(), build_listing(&i, now)))).collect()
        });
        Box::new(move |s: &mut Shell| {
            said_if_failed(s, &got);
            s.desk.referral.guilds = Some(got);
        })
    });
}

fn said_if_failed<T>(s: &mut Shell, got: &Result<T, String>) {
    if let Err(why) = got {
        if s.landing_auto && why == galeed_chain::logs::UNDEPLOYED {
            return;
        }
        s.fail(crate::actions::Refusal::named(why.clone()));
    }
}

pub fn empty_words<T>(got: Option<&Result<T, String>>, none: Key) -> String {
    match got {
        None => t(Key::SetNotRead).to_string(),
        Some(Err(why)) => super::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
        Some(Ok(_)) => t(none).to_string(),
    }
}

fn read_code(s: &mut Shell, lower: &str) {
    if s.desk.referral.code.iter().any(|(a, _)| a == lower) || s.reading_now(crate::desk_task::Read::PayoutCode) {
        return;
    }
    let (wire, a) = (s.line_first(), lower.to_string());
    crate::desk_action::read(s, None, false, crate::desk_task::Read::PayoutCode, move || {
        let got = crate::publish::net_with_wire(&wire).and_then(|(net, eps)| rr::payout_code(&net, &eps, wire.chain_id, &a)).map(|v| v.get(n::S_CODE_HASH).and_then(Value::as_str).map(str::to_string));
        Box::new(move |s: &mut Shell| s.desk.referral.code.push((a, got)))
    });
}

fn read_figures(s: &mut Shell, d: Draft) {
    let (data, wire, judge) = (s.data.clone(), s.line_first(), s.seat == crate::state::SEATS[0] && !matches!(d, Draft::Dues(_)));
    let (Some(who), Some(addr)) = (s.signer(), s.account()) else { return };
    s.desk.referral.figures = None;
    crate::desk_action::read(s, None, false, crate::desk_task::Read::ReferralEstimate, move || {
        let got = if judge { rr::judge_figures(&data, &who, &wire, &d) } else { rr::guild_figures(&data, &addr, &wire, &d) };
        Box::new(move |s: &mut Shell| s.desk.referral.figures = Some(got))
    });
}

fn read_verify(s: &mut Shell, issuer: String, deployment: String) {
    let wire = s.line_first();
    crate::desk_action::read(s, None, true, crate::desk_task::Read::PayoutVerify, move || {
        let got = rr::registry_net(&wire).and_then(|(net, eps)| {
            rr::verify(&net, &eps, wire.chain_id, &wire.registry, &issuer, &deployment, None, None)
        });
        Box::new(move |s: &mut Shell| s.desk.referral.verified = Some(got))
    });
}

pub fn enter_reads(s: &mut Shell) {
    let owner = (s.seat.to_string(), s.account().unwrap_or_default());
    if owner.1.is_empty() {
        return;
    }
    if s.desk.referral.owner != owner {
        s.desk.referral = Page { owner, ..Page::default() };
    }
    if s.desk.referral.local.is_none() {
        let judge = s.seat == crate::state::SEATS[0];
        let a = s.account();
        let company = a.as_ref().filter(|_| !judge).and_then(|a| matches!(crate::company::mode_read(&s.data, a), Ok(Some(_))).then(|| crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(n::R_REFERRAL_COMPANY.to_string()))));
        let version = a.as_ref().filter(|_| judge).map(|a| rr::version_in_force(&s.data, a));
        s.desk.referral.local = Some(Local { company, version });
    }
    if s.desk.referral.mine.is_none() {
        read_mine(s, false);
    }
    if s.desk.referral.cases_chain_failed && s.cases_read {
        s.desk.referral.cases_chain_failed = false;
        s.desk.referral.cases = None;
    }
    if s.desk.referral.cases.is_none() {
        read_cases(s, false);
    }
    if s.seat == crate::state::SEATS[0] && s.desk.referral.guilds.is_none() {
        read_guilds(s, false);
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

pub fn pct(bps: u64) -> String {
    let (w, f) = (bps / 100, bps % 100);
    if f == 0 {
        format!("{w}%")
    } else if f % 10 == 0 {
        format!("{w}.{}%", f / 10)
    } else {
        format!("{w}.{f:02}%")
    }
}

pub fn bps_typed(raw: &str) -> Option<u64> {
    let v = raw.trim();
    let (w, f) = v.split_once('.').unwrap_or((v, ""));
    if w.is_empty() || w.len() > 3 || f.len() > 2 || !w.bytes().all(|b| b.is_ascii_digit()) || !f.bytes().all(|b| b.is_ascii_digit()) || (v.contains('.') && f.is_empty()) {
        return None;
    }
    let bps = w.parse::<u64>().ok()? * 100 + format!("{f:0<2}").parse::<u64>().ok()?;
    (1..=10_000).contains(&bps).then_some(bps)
}

pub fn days_typed(raw: &str) -> Option<u64> {
    let v = raw.trim();
    (!v.is_empty() && v.len() <= 5 && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.parse::<u64>().ok()).flatten().filter(|d| (1..=rf::CLIENT_DAYS_MAX).contains(d))
}

pub fn shown(a: &str) -> String {
    let low = a.trim().trim_start_matches("0x").to_ascii_lowercase();
    if low.len() == 40 { rf::checksum(&low) } else { a.to_string() }
}

pub fn short(a: &str) -> String {
    crate::window::desk::rail::short(&shown(a))
}

pub fn issuer_says(raw: &str, chain: u64) -> Result<String, &'static str> {
    match crate::publish::referral::issuer_given(raw, chain) {
        Ok(crate::publish::referral::IssuerGiven::Pointer(a) | crate::publish::referral::IssuerGiven::Address(a)) => Ok(a),
        Err(crate::publish::referral::IssuerFault::OtherChain) => Err(t(Key::RefusalRosterUnresolved)),
        Err(crate::publish::referral::IssuerFault::Address(f)) => Err(address_fault_words(f)),
    }
}

fn address_fault_words(f: rf::AddressFault) -> &'static str {
    match f {
        rf::AddressFault::Empty => "",
        rf::AddressFault::Shape => t(Key::RefAddrShape),
        rf::AddressFault::NoChecksum => t(Key::RefAddrNoSum),
        rf::AddressFault::Checksum => t(Key::RefAddrSum),
        rf::AddressFault::Zero => t(Key::RefAddrZero),
    }
}

pub fn address_says(raw: &str) -> Result<String, &'static str> {
    rf::read_address(raw, true).map_err(address_fault_words)
}

pub fn status_words(st: &str, now: u64, zone: crate::clock::Zone) -> (Tone, String) {
    match st {
        "live" => (Tone::Ok, t(Key::RefLive).to_string()),
        "not-yet" => (Tone::Grey, t(Key::RefNotYet).to_string()),
        "ended" => (Tone::Grey, t(Key::RefEnded).to_string()),
        "replaced" => (Tone::Grey, t(Key::RefReplacedState).to_string()),
        crate::publish::referral::STATUS_VOID => (Tone::Grey, t(Key::RefVoidState).to_string()),
        "unplaced" => (Tone::Blue, t(Key::ItemUnanchored).to_string()),
        "sent" => (Tone::Blue, t(Key::RefSending).to_string()),
        "unread" => (Tone::Bad, t(Key::RefUnreadDoc).to_string()),
        s if s.starts_with("from:") => (Tone::Warn, fill1(Key::RefFromDay, &crate::clock::day_text(zone, s[5..].parse().unwrap_or(now)))),
        _ => (Tone::Grey, st.to_string()),
    }
}

pub fn verdict_words(v: &str) -> (Tone, &'static str) {
    match v {
        "registered-as-declared" => (Tone::Ok, t(Key::RefVerdictOk)),
        "broken" => (Tone::Bad, t(Key::RefVerdictBroken)),
        "not-as-declared" => (Tone::Bad, t(Key::RefVerdictOff)),
        "pending" => (Tone::Warn, t(Key::RefVerdictPending)),
        "undetermined" => (Tone::Grey, t(Key::RefVerdictUnd)),
        _ => (Tone::Grey, t(Key::RefVerdictOut)),
    }
}

pub fn why_words(w: &str) -> String {
    match w {
        galeed_cli::v4::payrule::WHY_UNPLACED => t(Key::RefWhyUnplaced).to_string(),
        galeed_cli::v4::payrule::WHY_SEATED_AT => t(Key::RefWhySeatedAt).to_string(),
        galeed_cli::v4::payrule::WHY_EARLIER_SEAT => t(Key::RefWhyEarlier).to_string(),
        "" => t(Key::RefWhyUnread).to_string(),
        other => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(other.to_string())),
    }
}

fn day_of(s: &Shell, secs: u64) -> String {
    crate::clock::day_text(s.zone(), secs)
}

fn term(s: &Shell, a: u64, b: u64) -> String {
    format!("{} {} {}", day_of(s, a), t(Key::RefTo), day_of(s, b))
}

fn money(s: &Shell, token: &str, units: u128) -> String {
    crate::money::show(&s.token_rows, token, &crate::money::Raw::units(units))
}

fn money_or_unread(s: &Shell, token: &str, units: Option<u128>) -> String {
    units.map_or_else(|| t(Key::SetNotRead).to_string(), |u| money(s, token, u))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub broker: Option<(String, bool)>,
    pub pct: Option<(String, bool)>,
    pub payout: Option<(String, bool)>,
    pub until: Option<(String, bool)>,
    pub days: Option<(String, bool)>,
    pub tx: Option<(String, bool)>,
    pub left: usize,
}

pub fn judge_form(f: &Form, dues: bool, replacing: bool, today_end: u64, zone: crate::clock::Zone) -> Says {
    let mut o = Says::default();
    let bad = |w: &str| Some((w.to_string(), true));
    if replacing {
        if rf::consent_tx_of(&f.tx).is_none() {
            o.tx = bad(if f.tx.trim().is_empty() { "" } else { t(Key::RefTxBad) });
            o.left += 1;
        }
    }
    if !dues {
        if let Err(w) = address_says(&f.broker) {
            o.broker = bad(w);
            o.left += 1;
        }
    }
    if bps_typed(&f.pct).is_none() {
        o.pct = bad(if f.pct.trim().is_empty() { "" } else { t(Key::RefPctBad) });
        o.left += 1;
    }
    if let Err(w) = address_says(&f.payout) {
        o.payout = bad(w);
        o.left += 1;
    }
    match galeed_ui::datepick::parse(&f.until).and_then(|d| crate::clock::day_last(zone, d)) {
        None => {
            o.until = bad("");
            o.left += 1;
        }
        Some(u) if u < today_end => {
            o.until = bad(t(Key::RefUntilPast));
            o.left += 1;
        }
        Some(_) => {}
    }
    if !dues && days_typed(&f.days).is_none() {
        o.days = bad(if f.days.trim().is_empty() { "" } else { t(Key::RefDaysBad) });
        o.left += 1;
    }
    o
}

fn said_on_payout(held: &mut Option<(bool, String, String)>, dues: bool, typed: &str, says: &mut Says) {
    match held {
        Some((d, at, why)) if *d == dues && at.trim() == typed.trim() => {
            if says.payout.is_none() {
                says.left += 1;
            }
            says.payout = Some((why.clone(), true));
        }
        Some((d, ..)) if *d == dues => *held = None,
        _ => {}
    }
}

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

fn term_secs(f: &Form, zone: crate::clock::Zone) -> (Option<u64>, Option<u64>) {
    let first = galeed_ui::datepick::parse(&f.from).and_then(|d| crate::clock::day_first(zone, d));
    let last = galeed_ui::datepick::parse(&f.until).and_then(|d| crate::clock::day_last(zone, d));
    (first, last)
}

pub fn declaration_ask(f: &Form, replaces: Option<&str>, zone: crate::clock::Zone) -> DeclarationAsk {
    let (from, until) = term_secs(f, zone);
    DeclarationAsk {
        broker: f.broker.trim().to_string(),
        share_bps: bps_typed(&f.pct),
        payout: f.payout.trim().to_string(),
        from,
        until,
        client_days: days_typed(&f.days),
        note_md: f.md.clone(),
        replaces: replaces.map(str::to_string),
        consent_tx: replaces.map(|_| f.tx.trim().to_string()),
        strict: true,
    }
}

pub fn dues_ask(f: &Form, zone: crate::clock::Zone) -> DuesAsk {
    let (from, until) = term_secs(f, zone);
    DuesAsk { payout: f.payout.trim().to_string(), dues_bps: bps_typed(&f.pct), from, until, note_md: f.md.clone(), stop: false, strict: true }
}

fn with_words<R>(zone: crate::clock::Zone, first: &str, go: impl FnOnce(&galeed_ui::datepick::Words, galeed_ui::datepick::Day) -> R) -> R {
    let words = galeed_ui::datepick::Words {
        weekdays: super::WEEKDAYS.map(|k| t(k)),
        month: |y, m| crate::lang::filln(Key::DateMonth, &[&(y).to_string(), &format!("{:02}", m)]),
        year: |y| fill1(Key::DateYearAlone, &y.to_string()),
        month_alone: |m| fill1(Key::DateMonthAlone, &m.to_string()),
        today: first,
        clear: t(Key::ToastClose),
    };
    go(&words, crate::clock::today(zone, super::now()))
}

pub const FLD_W: f32 = 432.0;
pub const SUF_GAP: f32 = 8.0;
pub const BLK_GAP: f32 = 10.0;
pub const BETWEEN_MIN: f32 = 48.0;

fn at_right(room: egui::Rect, w: f32, top: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(room.right() - w, top), egui::vec2(w, galeed_ui::tokens::INPUT_H))
}

fn form_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, title: &str, draw: impl FnOnce(&mut egui::Ui, egui::Rect, f32) -> f32) {
    use galeed_ui::tokens as tk;
    fm.field_tall(ui, "", None, |ui, w| {
        let cx = ui.max_rect().left();
        let tx = cx - (tk::LABEL_W - tk::FORM_PAD_X) - tk::S4;
        let g = galeed_ui::paint::galley(ui, title, tk::Type::Strong, c(C::Ink));
        let top = ui.cursor().min.y;
        let from = tx + g.size().x + tk::S4;
        let room = egui::Rect::from_min_max(egui::pos2(cx.max(from), top), egui::pos2(cx + w, top + tk::INPUT_H));
        let h = draw(ui, room, from).max(tk::INPUT_H);
        ui.allocate_rect(egui::Rect::from_min_max(egui::pos2(cx, top), egui::pos2(cx + w, top + h)), egui::Sense::hover());
        ui.painter().galley(egui::pos2(tx, top + h / 2.0 - g.size().y / 2.0), g, c(C::Ink));
    });
}

#[allow(clippy::too_many_arguments)]
fn box_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, title: &str, value: &mut String, hint: &str, mono: bool, said: &Option<(String, bool)>, show_bad: bool, unit: Option<&str>) {
    let bad = said.as_ref().is_some_and(|(_, b)| *b) && (show_bad || !value.trim().is_empty());
    let why = said.as_ref().filter(|_| bad).map(|(w, _)| w.clone()).unwrap_or_default();
    form_row(fm, ui, title, |ui, room, from| {
        let top = room.top();
        let (r, resp) = match unit {
            None => {
                let r = at_right(room, FLD_W.min(room.width()), top);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                (r, galeed_ui::fields::line(&mut child, value, hint, r.width(), galeed_ui::fields::Look { mono, bad, ..Default::default() }))
            }
            Some(u) => {
                let g = galeed_ui::paint::galley(ui, u, galeed_ui::tokens::Type::Body, c(C::Ink2));
                let uw = g.size().x;
                let r = egui::Rect::from_min_size(egui::pos2(room.right() - uw - SUF_GAP - NUM_W, top), egui::vec2(NUM_W, galeed_ui::tokens::INPUT_H));
                let resp = num_box(ui, r, title, value, hint, bad);
                ui.painter().galley(egui::pos2(room.right() - uw, r.center().y - g.size().y / 2.0), g, c(C::Ink2));
                (r, resp)
            }
        };
        reason(ui, from, r, &why, &resp);
        galeed_ui::tokens::INPUT_H
    });
}

fn ro_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, title: &str, value: &str) {
    form_row(fm, ui, title, |ui, room, _| {
        let g = ui.painter().layout(value.to_string(), galeed_ui::tokens::Type::Note.font(), c(C::Ink2), room.width());
        let h = g.size().y.max(galeed_ui::tokens::INPUT_H);
        ui.painter().galley(egui::pos2(room.right() - g.size().x, room.top() + (h - g.size().y) / 2.0), g, c(C::Ink2));
        h
    });
}

fn key_words(touched: bool, rows: &[(&Option<(String, bool)>, bool)]) -> String {
    let empty = rows.iter().filter(|(s, filled)| !filled && s.as_ref().is_some_and(|(_, b)| *b)).count();
    if touched && empty > 0 {
        fill1(Key::RefLeft, &empty.to_string())
    } else {
        String::new()
    }
}

fn key_line(ui: &mut egui::Ui, words: &str) {
    if words.is_empty() {
        return;
    }
    let ink = c(C::Ink2);
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_string(), galeed_ui::tokens::Type::Small.font(), ink);
    job.wrap = egui::text::TextWrapping { max_width: (ui.available_width() - 260.0).max(80.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.painter().layout_job(job);
    let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
    ui.painter().galley(r.min, g, ink);
}

fn face_of<'a>(day: Option<&'a (String, String)>) -> BlockFace<'a> {
    match day {
        Some((m, d)) => BlockFace::Day { month: m, day: d },
        None => BlockFace::Pick(t(Key::KitPickOpen)),
    }
}

fn between_at(ui: &mut egui::Ui, r: egui::Rect, words: &str) {
    let g = ui.painter().layout_no_wrap(words.to_string(), galeed_ui::tokens::Type::Note.font(), c(C::Ink2));
    ui.painter().galley(r.center() - g.size() / 2.0, g, c(C::Ink2));
}

fn between_w(ui: &egui::Ui, words: &str) -> f32 {
    ui.painter().layout_no_wrap(words.to_string(), galeed_ui::tokens::Type::Note.font(), egui::Color32::BLACK).size().x.ceil().max(BETWEEN_MIN)
}

fn span(ui: &mut egui::Ui, room: egui::Rect, salt: &str, f: &mut Form, zone: crate::clock::Zone, open_end: &mut bool, bad: bool) -> (egui::Rect, egui::Response) {
    let today = crate::clock::today(zone, super::now());
    if f.from.is_empty() {
        f.from = galeed_ui::datepick::fmt(today);
    }
    let from = galeed_ui::datepick::parse(&f.from).unwrap_or(today);
    let until = galeed_ui::datepick::parse(&f.until);
    let from_words = crate::clock::block_words(from, today.0);
    let until_words = until.map(|d| crate::clock::block_words(d, today.0));
    let between = match until {
        Some(u) => crate::clock::days_say(crate::clock::days_spanned(from, u)),
        None => t(Key::RefTo).to_string(),
    };
    let mid_w = between_w(ui, &between);
    let total = BLK.x + BLK_GAP + mid_w + BLK_GAP + BLK.x;
    let top = ui.cursor().min.y;
    let left = room.right() - total;
    let r0 = egui::Rect::from_min_size(egui::pos2(left, top), BLK);
    let r1 = egui::Rect::from_min_size(egui::pos2(room.right() - BLK.x, top), BLK);
    let a = block(ui, salt, 0, r0, face_of(Some(&from_words)));
    let b = block(ui, salt, 1, r1, face_of(until_words.as_ref()));
    between_at(ui, egui::Rect::from_min_max(egui::pos2(r0.right() + BLK_GAP, top), egui::pos2(r1.left() - BLK_GAP, top + BLK.y)), &between);
    if bad {
        ui.painter().rect_stroke(r1, galeed_ui::tokens::Radius::Tag.egui(), egui::Stroke::new(1.5_f32, c(C::Bad)), egui::StrokeKind::Outside);
    }
    let before = |d: galeed_ui::datepick::Day| crate::clock::day_first(zone, d).and_then(|s| s.checked_sub(1)).map(|s| crate::clock::day_of(zone, s));
    with_words(zone, t(Key::DateToday), |w, today| {
        galeed_ui::datepick::hang(ui, &galeed_ui::datepick::block_salt(salt, 0), &a, &mut f.from, None, today, w);
        if *open_end {
            *open_end = false;
            galeed_ui::menu::toggle(ui.ctx(), ui.id().with(("galeed-date", galeed_ui::datepick::block_salt(salt, 1).as_str())));
        }
        galeed_ui::datepick::hang(ui, &galeed_ui::datepick::block_salt(salt, 1), &b, &mut f.until, before(from), today, w);
    });
    if let Some(u) = galeed_ui::datepick::parse(&f.until) {
        if u < galeed_ui::datepick::parse(&f.from).unwrap_or(today) {
            f.until.clear();
        }
    }
    (r0.union(r1), b)
}

#[allow(clippy::too_many_arguments)]
fn term_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, title: &str, salt: &str, f: &mut Form, zone: crate::clock::Zone, open_end: &mut bool, touched: bool, said: &Option<(String, bool)>) {
    let bad = said.as_ref().is_some_and(|(_, b)| *b) && (touched || !f.until.is_empty());
    let why = said.as_ref().filter(|_| bad).map(|(w, _)| w.clone()).unwrap_or_default();
    form_row(fm, ui, title, |ui, room, from| {
        let (pair, end) = span(ui, room, salt, f, zone, open_end, bad);
        reason(ui, from, pair, &why, &end);
        BLK.y
    });
}

fn declaration_form(ui: &mut egui::Ui, s: &mut Shell, judge: bool) -> bool {
    let zone = s.zone();
    let payout = rf::read_address(&s.desk.referral.form.payout, true).ok();
    if let Some(p) = &payout {
        read_code(s, p);
    }
    let today_end = crate::clock::day_last(zone, crate::clock::today(zone, super::now())).unwrap_or(0);
    let replacing = s.desk.referral.replacing.clone();
    let mut says = judge_form(&s.desk.referral.form, false, replacing.is_some(), today_end.saturating_sub(86_399), zone);
    let payout_typed = s.desk.referral.form.payout.clone();
    said_on_payout(&mut s.desk.referral.payout_said, false, &payout_typed, &mut says);
    let over = crate::amanah::char_count(&s.desk.referral.form.md) > NOTE_MAX;
    let version = if judge { version_now(s) } else { None };
    let touched = s.desk.referral.touched;
    let replaced = replacing.as_ref().and_then(|id| mine_decl(s, id));
    let p = &mut s.desk.referral;
    crate::window::desk::common::section(ui, t(if replacing.is_some() { Key::RefReplace } else { Key::RefNew }), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if let Some(d) = &replaced {
                ro_row(fm, ui, t(Key::RefReplaced), &format!("{} · {}", crate::window::desk::rail::short(&d.id), fill2(Key::RefDetailSub, &short(&d.broker), &pct(d.bps))));
                box_row(fm, ui, t(Key::RefConsentTx), &mut p.form.tx, "0x…", true, &says.tx, touched, None);
            }
            box_row(fm, ui, t(Key::RefBroker), &mut p.form.broker, "0x…", true, &says.broker, touched, None);
            box_row(fm, ui, t(Key::RefShare), &mut p.form.pct, PCT_HINT, false, &says.pct, touched, Some("%"));
            box_row(fm, ui, t(Key::RefPayout), &mut p.form.payout, "0x…", true, &says.payout, touched, None);
            term_row(fm, ui, t(Key::RefTerm), "referral.term", &mut p.form, zone, &mut p.open_until, touched, &says.until);
            box_row(fm, ui, t(Key::RefClientDays), &mut p.form.days, "0", false, &says.days, touched, Some(t(Key::CliLastsDays)));
            if let Some(v) = &version {
                let words = match v {
                    Ok(v) => fill2(Key::RefCovenantIs, &v.seq.to_string(), &crate::window::desk::rail::short(&v.entry_id)),
                    Err(_) => t(Key::RefCovenantNone).to_string(),
                };
                ro_row(fm, ui, t(Key::RefCovenant), &words);
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    note_card(ui, "referral.note", &mut p.form.md, t(Key::RefNoteHint), judge);
    let f = &p.form;
    let mut boxes: Vec<(&Option<(String, bool)>, bool)> = Vec::new();
    if replacing.is_some() {
        boxes.push((&says.tx, !f.tx.trim().is_empty()));
    }
    boxes.extend([(&says.broker, !f.broker.trim().is_empty()), (&says.pct, !f.pct.trim().is_empty()), (&says.payout, !f.payout.trim().is_empty()), (&says.until, !f.until.is_empty()), (&says.days, !f.days.trim().is_empty())]);
    let say = key_words(touched, &boxes);
    let mut keys: Vec<(Role, &str)> = Vec::new();
    if replacing.is_some() {
        keys.push((Role::Secondary, t(Key::RefReplaceCancel)));
    }
    keys.push((Role::Guide, t(if replacing.is_some() { Key::RefReplace } else { Key::RefPublish })));
    let hit = crate::window::desk::common::row_keys(ui, |ui| key_line(ui, &say), &keys, &[]);
    match hit {
        Some(0) if replacing.is_some() => {
            p.replacing = None;
            p.form = Form::default();
            p.touched = false;
            false
        }
        Some(_) => {
            p.touched = true;
            if says.left > 0 {
                if says.until.is_some() {
                    p.open_until = true;
                }
                return false;
            }
            !over
        }
        None => false,
    }
}

pub fn read_code_pub(s: &mut Shell, lower: &str) {
    read_code(s, lower);
}

pub fn code_words(s: &mut Shell, addr: &str) -> String {
    let lower = addr.trim().to_ascii_lowercase();
    read_code(s, &lower);
    match s.desk.referral.code.iter().find(|(a, _)| *a == lower).map(|(_, r)| r) {
        Some(Ok(Some(h))) => fill1(Key::RefCodeHash, &crate::window::desk::rail::short(h)),
        Some(Ok(None)) => t(Key::RefNoCode).to_string(),
        Some(Err(w)) => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(w.clone())),
        None => t(Key::PeekReading).to_string(),
    }
}

pub fn dues_form(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    let zone = s.zone();
    let payout = rf::read_address(&s.desk.referral.dues.payout, true).ok();
    if let Some(p) = &payout {
        read_code(s, p);
    }
    let today_start = crate::clock::day_first(zone, crate::clock::today(zone, super::now())).unwrap_or(0);
    let mut says = judge_form(&s.desk.referral.dues, true, false, today_start, zone);
    let payout_typed = s.desk.referral.dues.payout.clone();
    said_on_payout(&mut s.desk.referral.payout_said, true, &payout_typed, &mut says);
    let touched = s.desk.referral.dues_touched;
    let p = &mut s.desk.referral;
    crate::window::desk::common::section(ui, t(Key::RefNew), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            box_row(fm, ui, t(Key::RefPayout), &mut p.dues.payout, "0x…", true, &says.payout, touched, None);
            box_row(fm, ui, t(Key::DuesRate), &mut p.dues.pct, PCT_HINT, false, &says.pct, touched, Some("%"));
            term_row(fm, ui, t(Key::DuesTerm), "dues.term", &mut p.dues, zone, &mut p.dues_open_until, touched, &says.until);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    note_card(ui, "dues.note", &mut p.dues.md, t(Key::DuesNoteHint), false);
    let f = &p.dues;
    let boxes = [(&says.payout, !f.payout.trim().is_empty()), (&says.pct, !f.pct.trim().is_empty()), (&says.until, !f.until.is_empty())];
    let say = key_words(touched, &boxes);
    let hit = crate::window::desk::common::row_keys(ui, |ui| key_line(ui, &say), &[(Role::Guide, t(Key::RefPublish))], &[]);
    if hit.is_none() {
        return false;
    }
    p.dues_touched = true;
    if says.left > 0 {
        if says.until.is_some() {
            p.dues_open_until = true;
        }
        return false;
    }
    crate::amanah::char_count(&p.dues.md) <= NOTE_MAX
}

pub fn note_card(ui: &mut egui::Ui, id: &str, md: &mut String, hint: &str, judge: bool) {
    let optional = if judge { "" } else { t(Key::CommonOptional) };
    crate::window::desk::common::section(ui, &if optional.is_empty() { t(Key::RefNote).to_string() } else { format!("{} · {}", t(Key::RefNote), optional) }, "", |ui| {
        super::studio::note_editor_with(ui, id, md, 160.0, Key::RefChars, Some(NOTE_MAX), hint, |_| {});
    });
}

pub const NOTE_MAX: usize = 4000;

const PCT_HINT: &str = "0.00";

fn mine_decl(s: &Shell, id: &str) -> Option<Decl> {
    s.desk.referral.mine.as_ref()?.as_ref().ok()?.decls.iter().find(|d| d.id.eq_ignore_ascii_case(id)).cloned()
}

fn any_decl(s: &Shell, id: &str) -> Option<(Decl, bool)> {
    if let Some(d) = mine_decl(s, id) {
        return Some((d, true));
    }
    let gs = s.desk.referral.guilds.as_ref()?.as_ref().ok()?;
    gs.iter().flat_map(|(_, l)| l.decls.iter()).find(|d| d.id.eq_ignore_ascii_case(id)).cloned().map(|d| (d, false))
}

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    enter_reads(s);
    let judge = s.seat == crate::state::SEATS[0];
    if let Some(crate::desk_nav::Frame::Referral(id)) = s.nav.top(crate::state::Page::Tools).cloned() {
        return match any_decl(s, &id) {
            Some((d, mine)) => detail(ui, s, &d, mine, judge),
            None => super::gone(ui),
        };
    }
    if let Some(company) = company_line(s) {
        crate::window::desk::common::section(ui, t(Key::RefNew), "", |ui| galeed_ui::paint::text(ui, &company, galeed_ui::tokens::Type::Body, c(C::Ink2)));
    } else if declaration_form(ui, s, judge) {
        let zone = s.zone();
        let ask = declaration_ask(&s.desk.referral.form, s.desk.referral.replacing.as_deref(), zone);
        open_card(s, Draft::Declaration(ask));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let rows = published_rows(s);
    let now = page_now(s);
    let mine = s.desk.referral.mine.clone();
    let hit = crate::window::desk::common::section(ui, t(Key::RefPublished), "", |ui| decl_table(ui, s, "referral.mine", &rows, false, &empty_words(mine.as_ref(), Key::RefNoDecls), now));
    if let Some(i) = hit {
        if let Some(d) = rows.get(i) {
            s.push(crate::desk_nav::Frame::Referral(d.1.id.clone()));
            return;
        }
    }
    if judge {
        guild_groups(ui, s);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    verify_card(ui, s);
    card(ui.ctx(), s);
}

pub fn company_line(s: &Shell) -> Option<String> {
    s.desk.referral.local.as_ref().and_then(|l| l.company.clone())
}

fn version_now(s: &Shell) -> Option<Result<crate::amanah::Version, String>> {
    s.desk.referral.local.as_ref().and_then(|l| l.version.clone())
}

fn published_rows(s: &Shell) -> Vec<(String, Decl)> {
    let mut out: Vec<(String, Decl)> = s.desk.referral.mine.as_ref().and_then(|m| m.as_ref().ok()).map(|l| l.decls.iter().rev().map(|d| (String::new(), d.clone())).collect()).unwrap_or_default();
    for (word, d, _) in s.desk.referral.sent.iter().rev() {
        if let Draft::Declaration(a) = d {
            let row = Decl { id: word.clone(), broker: a.broker.to_ascii_lowercase(), bps: a.share_bps.unwrap_or(0), payout: a.payout.to_ascii_lowercase(), from: a.from.unwrap_or(0), until: a.until.unwrap_or(0), days: a.client_days.unwrap_or(0), status: "sent".into(), line: vec![word.clone()], ..Decl::default() };
            out.insert(0, (String::new(), row));
        }
    }
    out
}

fn decl_table(ui: &mut egui::Ui, s: &Shell, id: &str, rows: &[(String, Decl)], with_guild: bool, empty: &str, now: u64) -> Option<usize> {
    let mut cols = Vec::new();
    if with_guild {
        cols.push(Col::new(t(Key::IdSeatGrantee)));
    }
    cols.extend([Col::new(t(Key::ToolsReferral)), Col::new(t(Key::RefShare)), Col::new(t(Key::WalletPayoutCol)), Col::new(t(Key::RefTerm)), Col::new(t(Key::RefClientDays)), Col::new(t(Key::ColState)), Col::new(t(Key::RefColClients)), Col::new(t(Key::QualityColSeats))]);
    let cases = s.desk.referral.cases.as_ref().and_then(|c| c.as_ref().ok());
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let table: Vec<Vec<Cell>> = rows
        .iter()
        .map(|(g, d)| {
            let (tone, word) = status_words(&d.status, now, s.zone());
            let n_cases = cases.map_or_else(|| "\u{2014}".to_string(), |cs| cs.iter().filter(|c| d.line.iter().any(|v| v.eq_ignore_ascii_case(&c.declaration))).count().to_string());
            let mut row = Vec::new();
            if with_guild {
                row.push(Cell::Text(g.clone()));
            }
            row.extend([crate::window::desk::cases::party_cell(&labels, &d.broker), Cell::Text(pct(d.bps)), Cell::Mono(short(&d.payout)), Cell::Mono(term(s, d.from, d.until)), Cell::Text(crate::clock::days_say(d.days)), Cell::Pill(tone, word), Cell::Text(d.live.to_string()), Cell::Text(n_cases)]);
            row
        })
        .collect();
    galeed_ui::own::table::stacked_wide(ui, id, &cols, &table, true, true, empty)
}

fn guild_groups(ui: &mut egui::Ui, s: &mut Shell) {
    let got = s.desk.referral.guilds.clone();
    let now = page_now(s);
    let listings: Vec<(String, Listing)> = got.as_ref().and_then(|g| g.as_ref().ok()).cloned().unwrap_or_default();
    let dues: Vec<(String, DuesRow)> = listings.iter().filter_map(|(p, l)| l.dues.iter().find(|d| d.current).map(|d| (crate::window::desk::guild::guild_name(p), d.clone()))).collect();
    if !dues.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::RefGuildDues), "", |ui| {
            let cols = [Col::new(t(Key::IdSeatGrantee)), Col::new(t(Key::WalletPayoutCol)), Col::new(t(Key::DuesRate)), Col::new(t(Key::DuesTerm)), Col::new(t(Key::ColState))];
            let rows: Vec<Vec<Cell>> = dues.iter().map(|(g, d)| {
                let (tone, word) = status_words(&d.status, now, s.zone());
                vec![Cell::Text(g.clone()), Cell::Mono(short(&d.payout)), Cell::Text(pct(d.bps)), Cell::Mono(term(s, d.from, d.until)), Cell::Pill(tone, word)]
            }).collect();
            galeed_ui::own::table::stacked_wide(ui, "referral.guild-dues", &cols, &rows, true, false, "");
        });
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let rows: Vec<(String, Decl)> = listings.iter().flat_map(|(p, l)| l.decls.iter().rev().map(move |d| (crate::window::desk::guild::guild_name(p), d.clone()))).collect();
    let hit = crate::window::desk::common::section(ui, t(Key::RefGuildDecls), t(Key::RefGuildDeclsFoot), |ui| decl_table(ui, s, "referral.guilds", &rows, true, &empty_words(got.as_ref(), Key::RefNoDecls), now));
    if let Some(i) = hit {
        if let Some((_, d)) = rows.get(i) {
            s.push(crate::desk_nav::Frame::Referral(d.id.clone()));
        }
    }
}

fn detail(ui: &mut egui::Ui, s: &mut Shell, d: &Decl, mine: bool, judge: bool) {
    let now = page_now(s);
    let (tone, word) = status_words(&d.status, now, s.zone());
    galeed_ui::card::hero(ui, t(Key::RefDetailTitle), &fill2(Key::RefDetailSub, &crate::window::addrbook_own::book_name(s, &d.broker), &pct(d.bps)), false, &[galeed_ui::card::HeroPill { words: word, tone, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let code = s.desk.referral.code.iter().find(|(a, _)| a.eq_ignore_ascii_case(&d.payout)).map(|(_, r)| r.clone());
    if code.is_none() {
        read_code(s, &d.payout.to_ascii_lowercase());
    }
    let replace = crate::window::desk::common::section(ui, t(Key::RefDeclGroup), "", |ui| {
        let mono = |k: Key, v: &str| (t(k).to_string(), KvVal::mono(v));
        let text = |k: Key, v: String| (t(k).to_string(), KvVal::text(v));
        let mut rows: Vec<(String, KvVal)> = vec![mono(Key::RefId, &d.id)];
        rows.push(match &d.tx {
            Some(tx) => mono(Key::SendTx, tx),
            None => text(Key::SendTx, status_words(&d.status, now, s.zone()).1),
        });
        if let Some(at) = d.at {
            rows.push(text(Key::RosterColIssued, s.time_text(at)));
        }
        if let (Some(r), Some(cx)) = (&d.replaces, &d.consent) {
            rows.push(mono(Key::RefReplacesWas, r));
            rows.push(mono(Key::RefConsentTx, cx));
        }
        if let Some(b) = &d.replaced_by {
            rows.push(mono(Key::RefReplacedBy, b));
        }
        rows.push(text(Key::RefShare, pct(d.bps)));
        let code_words = match &code {
            Some(Ok(Some(h))) => fill1(Key::RefCodeHash, &crate::window::desk::rail::short(h)),
            Some(Ok(None)) => t(Key::RefNoCode).to_string(),
            Some(Err(w)) => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(w.clone())),
            None => t(Key::PeekReading).to_string(),
        };
        rows.push((t(Key::RefPayout).to_string(), KvVal::mono(shown(&d.payout)).under(code_words)));
        rows.push(text(Key::RefTerm, term(s, d.from, d.until)));
        rows.push(text(Key::RefClientDays, crate::clock::days_say(d.days)));
        if !d.note.is_empty() {
            rows.push(text(Key::RefNote, d.note.clone()));
        }
        galeed_ui::card::form(ui, |ui, fm| crate::window::addrbook_own::party_line(ui, fm, s, t(Key::RefBroker), &d.broker));
        ui.add_space(galeed_ui::tokens::S2);
        galeed_ui::own::formrow::kv_card(ui, &rows);
        let can_replace = mine && d.block != 0 && d.replaced_by.is_none() && d.status != "sent" && company_line(s).is_none();
        can_replace && crate::window::desk::common::row_keys(ui, |_| {}, &[(Role::Secondary, t(Key::RefReplace))], &[]).is_some()
    });
    if replace {
        let zone = s.zone();
        s.desk.referral.form = Form { broker: shown(&d.broker), pct: pct(d.bps).trim_end_matches('%').to_string(), payout: shown(&d.payout), from: day_of(s, d.from.max(now)), until: day_of(s, d.until), days: d.days.to_string(), md: d.note.clone(), tx: String::new() };
        let _ = zone;
        s.desk.referral.replacing = Some(d.id.clone());
        s.desk.referral.touched = false;
        s.back();
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    client_group(ui, s, d, mine, judge, now);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, &format!("{} {}", t(Key::RefColClients), if d.clients.is_empty() { String::new() } else { d.clients.len().to_string() }), "", |ui| {
        let cols = [Col::new(t(Key::Address)), Col::new(t(Key::RefColAdded)), Col::new(t(Key::RefColUntil)), Col::new(t(Key::SendTx)), Col::new(t(Key::ColState)), Col::new(t(Key::QualityColSeats))];
        let cases = s.desk.referral.cases.as_ref().and_then(|c| c.as_ref().ok());
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let rows: Vec<Vec<Cell>> = d.clients.iter().map(|c| {
            let (tone, word) = if c.status == "ended" { (Tone::Grey, t(Key::RefExpired).to_string()) } else { status_words(&c.status, now, s.zone()) };
            let n_cases = cases.map_or(0, |cs| cs.iter().filter(|x| x.client.eq_ignore_ascii_case(&c.addr) && d.line.iter().any(|v| v.eq_ignore_ascii_case(&x.declaration))).count());
            vec![crate::window::desk::cases::party_cell(&labels, &c.addr), Cell::Mono(c.at.map(|a| s.time_text(a)).unwrap_or_default()), Cell::Mono(day_of(s, c.until)), Cell::Mono(c.tx.as_deref().map(crate::window::desk::rail::short).unwrap_or_default()), Cell::Pill(tone, word), Cell::Mono(n_cases.to_string())]
        }).collect();
        galeed_ui::own::table::stacked_wide(ui, "referral.clients", &cols, &rows, true, false, t(Key::RefNoClients));
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    covered_cases(ui, s, d, !judge);
    card(ui.ctx(), s);
}

fn covered_cases(ui: &mut egui::Ui, s: &Shell, d: &Decl, with_judge: bool) {
    let got = s.desk.referral.cases.clone();
    let rows: Vec<CaseRow> = got.as_ref().and_then(|c| c.as_ref().ok()).map(|cs| cs.iter().filter(|c| !c.dues && d.line.iter().any(|v| v.eq_ignore_ascii_case(&c.declaration))).cloned().collect()).unwrap_or_default();
    crate::window::desk::common::section(ui, &format!("{} {}", t(Key::RefCoveredGroup), if rows.is_empty() { String::new() } else { rows.len().to_string() }), "", |ui| {
        cases_unread(ui, s);
        cases_table(ui, s, "referral.cases", &rows, with_judge, false, &empty_words(got.as_ref(), Key::CasesTableNone));
    });
}

pub fn cases_unread(ui: &mut egui::Ui, s: &Shell) {
    let acct = s.account().unwrap_or_default();
    for (c, why) in &s.desk.referral.cases_unread {
        galeed_ui::states::hint(ui, &crate::lang::fill2(Key::CasesChainOff, &crate::own::chain_word(&s.data, &acct, *c), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))));
    }
}

pub fn cases_table(ui: &mut egui::Ui, s: &Shell, id: &str, rows: &[CaseRow], with_judge: bool, dues: bool, empty: &str) {
    let several = |c: &CaseRow| rows.iter().filter(|o| o.contract.eq_ignore_ascii_case(&c.contract)).count() > 1;
    let mut cols = Vec::new();
    if dues {
        cols.push(Col::new(t(Key::IdSeatAuthor)));
    }
    cols.push(Col::new(t(Key::ColCase)));
    if with_judge && !dues {
        cols.push(Col::new(t(Key::IdSeatAuthor)));
    }
    if !dues {
        cols.push(Col::new(t(Key::RefColClients)));
    }
    cols.extend([Col::new(t(Key::GcasesSeatedAt)), Col::new(t(Key::RefColFees)), Col::new(t(if dues { Key::DuesColDue } else { Key::RefColBrokerDue })), Col::new(t(Key::RefColVerdict))]);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let table: Vec<Vec<Cell>> = rows
        .iter()
        .map(|c| {
            let (tone, word) = verdict_words(&c.verdict);
            let case = if several(c) { format!("{} · {} · {}", short(&c.contract), crate::window::desk::rail::short(&c.case), c.seat) } else { short(&c.contract) };
            let mut row = Vec::new();
            if dues {
                row.push(crate::window::desk::cases::party_cell(&labels, &c.judge));
            }
            row.push(Cell::Mono(case));
            if with_judge && !dues {
                row.push(crate::window::desk::cases::party_cell(&labels, &c.judge));
            }
            if !dues {
                row.push(crate::window::desk::cases::party_cell(&labels, &c.client));
            }
            let verdict = if c.verdict == "undetermined" { Cell::Two(word.to_string(), why_words(&c.why)) } else { Cell::Pill(tone, word.to_string()) };
            row.extend([Cell::Mono(c.at.map(|a| s.time_text(a)).unwrap_or_default()), Cell::Text(money_or_unread(s, &c.token, c.credited)), Cell::Text(money_or_unread(s, &c.token, c.due)), verdict]);
            row
        })
        .collect();
    galeed_ui::own::table::stacked_wide(ui, id, &cols, &table, true, false, empty);
}

fn client_group(ui: &mut egui::Ui, s: &mut Shell, d: &Decl, mine: bool, judge: bool, now: u64) {
    let zone = s.zone();
    let closed = if !mine {
        Some(t(Key::RefGuildOnly).to_string())
    } else if let Some(line) = company_line(s) {
        Some(line)
    } else if d.replaced_by.is_some() {
        Some(t(Key::RefReplacedNoAdd).to_string())
    } else if d.block == 0 || d.status == "sent" {
        Some(t(Key::RefAfterChain).to_string())
    } else if now < d.from {
        Some(fill1(Key::RefStartsOn, &day_of(s, d.from)))
    } else if now > d.until {
        Some(t(Key::RefTermOver).to_string())
    } else {
        None
    };
    let _ = judge;
    let pressed = crate::window::desk::common::section(ui, t(Key::RefAddClient), "", |ui| {
        if let Some(line) = &closed {
            galeed_ui::paint::text(ui, line, galeed_ui::tokens::Type::Body, c(C::Ink2));
            return false;
        }
        let today = crate::clock::today(zone, now.max(1));
        let least = crate::clock::day_of(zone, now.saturating_add(d.days.saturating_mul(rf::DAY)));
        let p = &mut s.desk.referral;
        if galeed_ui::datepick::parse(&p.client_until).is_none_or(|u| u < least) {
            p.client_until = galeed_ui::datepick::fmt(least);
        }
        let until = galeed_ui::datepick::parse(&p.client_until).unwrap_or(least);
        let held = d.clients.iter().chain(mine_clients(&p.mine).iter()).filter(|c| !p.client.trim().is_empty() && c.addr.eq_ignore_ascii_case(&rf::read_address(&p.client, true).unwrap_or_default())).map(|c| c.until).max();
        let end_secs = crate::clock::day_last(zone, until).unwrap_or(0);
        let says: Option<(String, bool)> = match address_says(&p.client) {
            Err(w) if !p.client.trim().is_empty() || p.client_touched => Some((w.to_string(), true)),
            Err(_) => None,
            Ok(_) => held.filter(|h| *h >= end_secs).map(|h| (fill1(Key::RefHeldUntil, &day_of_zone(zone, h)), true)),
        };
        let mut go = false;
        galeed_ui::card::form(ui, |ui, fm| {
            box_row(fm, ui, t(Key::RefClientAddr), &mut p.client, "0x…", true, &says, p.client_touched, None);
            let words = crate::clock::block_words(until, today.0);
            let span_words = fill1(Key::RefDaysTotal, &crate::clock::days_until(today, until).to_string());
            form_row(fm, ui, t(Key::RefClientUntil), |ui, room, _| {
                let top = room.top();
                let r = egui::Rect::from_min_size(egui::pos2(room.right() - BLK.x, top), BLK);
                let resp = block(ui, "referral.client", 0, r, face_of(Some(&words)));
                let mid_w = between_w(ui, &span_words);
                between_at(ui, egui::Rect::from_min_size(egui::pos2(r.left() - BLK_GAP - mid_w, top), egui::vec2(mid_w, BLK.y)), &span_words);
                let before = crate::clock::day_first(zone, least).and_then(|x| x.checked_sub(1)).map(|x| crate::clock::day_of(zone, x));
                with_words(zone, t(Key::RefEarliest), |w, _| {
                    galeed_ui::datepick::hang(ui, &galeed_ui::datepick::block_salt("referral.client", 0), &resp, &mut p.client_until, before, least, w);
                });
                BLK.y
            });
        });
        let say = key_words(p.client_touched, &[(&says, !p.client.trim().is_empty())]);
        if crate::window::desk::common::row_keys(ui, |ui| key_line(ui, &say), &[(Role::Guide, t(Key::RefAddClient))], &[]).is_some() {
            p.client_touched = true;
            go = says.is_none() && address_says(&p.client).is_ok();
        }
        go
    });
    if pressed {
        let until = galeed_ui::datepick::parse(&s.desk.referral.client_until).and_then(|u| crate::clock::day_last(zone, u));
        let ask = ClientAsk { declaration: d.id.clone(), client: s.desk.referral.client.trim().to_string(), until, strict: true };
        open_card(s, Draft::Client(ask));
    }
}

fn day_of_zone(zone: crate::clock::Zone, secs: u64) -> String {
    crate::clock::day_text(zone, secs)
}

fn mine_clients(m: &Option<Result<Listing, String>>) -> Vec<ClientRow> {
    m.as_ref().and_then(|m| m.as_ref().ok()).map(|l| l.decls.iter().flat_map(|d| d.clients.clone()).collect()).unwrap_or_default()
}

fn verify_card(ui: &mut egui::Ui, s: &mut Shell) {
    let (mut issuer, mut deployment) = (s.desk.referral.issuer.clone(), s.desk.referral.deployment.clone());
    let res = s.desk.referral.verified.clone();
    let (ia, da) = (issuer_says(&issuer, s.wire.chain_id), address_says(&deployment));
    let pressed_once = res.is_some();
    crate::window::desk::common::section(ui, t(Key::DoorCheck), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let said = |r: &Result<String, &str>, v: &str| r.as_ref().err().filter(|_| pressed_once || !v.trim().is_empty()).map(|w| (w.to_string(), true));
            let (si, sd) = (said(&ia, &issuer), said(&da, &deployment));
            box_row(fm, ui, t(Key::RefIssuer), &mut issuer, t(Key::RefIssuerHint), true, &si, pressed_once, None);
            box_row(fm, ui, t(Key::RefCaseAddr), &mut deployment, t(Key::RefCaseHint), true, &sd, pressed_once, None);
            if let Some(r) = &res {
                for (k, v) in verify_rows(s, r) {
                    ro_row(fm, ui, &k, &v);
                }
            }
        });
    });
    s.desk.referral.issuer = issuer.clone();
    s.desk.referral.deployment = deployment.clone();
    let said = |r: &Result<String, &str>, v: &str| r.as_ref().err().filter(|_| pressed_once || !v.trim().is_empty()).map(|w| (w.to_string(), true));
    let (si, sd) = (said(&ia, &issuer), said(&da, &deployment));
    let say = key_words(pressed_once, &[(&si, !issuer.trim().is_empty()), (&sd, !deployment.trim().is_empty())]);
    if crate::window::desk::common::row_keys(ui, |ui| key_line(ui, &say), &[(Role::Secondary, t(Key::DoorCheck))], &[]).is_some() {
        verify_now(s);
    }
}

pub fn verify_now(s: &mut Shell) {
    match (issuer_says(&s.desk.referral.issuer, s.wire.chain_id), address_says(&s.desk.referral.deployment)) {
        (Ok(_), Ok(d)) => read_verify(s, s.desk.referral.issuer.trim().to_string(), d),
        _ => s.desk.referral.verified = Some(Err(String::new())),
    }
}

pub fn verify_rows(s: &Shell, r: &Result<Value, String>) -> Vec<(String, String)> {
    let v = match r {
        Err(why) if why.is_empty() => return Vec::new(),
        Err(why) => return vec![(t(Key::ReviewConclusion).to_string(), super::refusal_sentence(&crate::actions::Refusal::named(why.clone())))],
        Ok(v) => v,
    };
    let head = text_of(v, n::K_VERDICT);
    let mut out = vec![(t(Key::ReviewConclusion).to_string(), verdict_words(&head).1.to_string())];
    let seats: Vec<Value> = match v.get(n::K_SEATS) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    if seats.len() > 1 {
        let counts: Vec<String> = galeed_cli::v4::payrule::WORST_FIRST
            .iter()
            .filter_map(|w| {
                let k = seats.iter().filter(|x| text_of(x, n::K_VERDICT) == *w).count();
                (k > 0).then(|| format!("{} {k}", verdict_words(w).1))
            })
            .collect();
        out.push((String::new(), fill2(Key::RefSeatsOf, &seats.len().to_string(), &counts.join(" · "))));
    }
    let seat = seats.iter().find(|x| text_of(x, n::K_VERDICT) == head).or_else(|| seats.first()).cloned();
    let Some(seat) = seat else {
        if head == "undetermined" {
            out.push((t(Key::U3NoEstimateWhy).to_string(), why_words(&text_of(v, n::K_UNDETERMINED))));
        } else {
            out.push((String::new(), t(Key::RefOutNone).to_string()));
        }
        return out;
    };
    let verdict = text_of(&seat, n::K_VERDICT);
    if verdict == "undetermined" {
        out.push((t(Key::U3NoEstimateWhy).to_string(), why_words(&text_of(&seat, n::K_UNDETERMINED))));
        return out;
    }
    if seat.get(rf::m::PAYOUT).is_none() {
        out.push((String::new(), t(Key::RefOutNone).to_string()));
        return out;
    }
    let dues = text_of(&seat, n::K_KIND) == n::K_DUES;
    out.push((t(if dues { Key::RefDuesDecl } else { Key::RefBasis }).to_string(), crate::window::desk::rail::short(&text_of(&seat, rf::m::DECLARATION))));
    if !dues {
        out.push((t(Key::RefColClients).to_string(), short(&text_of(&seat, rf::m::CLIENT))));
    }
    out.push((t(Key::RefDeclaredPayout).to_string(), short(&text_of(&seat, rf::m::PAYOUT))));
    let reg = text_of(&seat, "registered");
    out.push((t(Key::RefActualPayout).to_string(), if galeed_cli::v3::already_registered(&reg) { short(&reg) } else { t(Key::WalletPayoutNo).to_string() }));
    if let Some(code) = seat.get(n::K_PAYOUT_CODE) {
        let w = match code.get(n::S_CODE_HASH).and_then(Value::as_str) {
            Some(h) => fill1(Key::RefCodeHash, &crate::window::desk::rail::short(h)),
            None => t(Key::RefNoCode).to_string(),
        };
        out.push((t(Key::RefPayoutCode).to_string(), w));
    }
    let big = |k: &str| seat.get(k).and_then(Value::as_str).and_then(|x| x.parse::<u128>().ok());
    let token = text_of(&seat, n::K_TOKEN);
    let fees = money_or_unread(s, &token, big(n::K_CREDITED));
    out.push((t(Key::RefColFees).to_string(), if dues { fill2(Key::RefFeesDues, &fees, &money_or_unread(s, &token, big(n::K_DUES_DUE))) } else { fill2(Key::RefFeesDue, &fees, &money_or_unread(s, &token, big(n::K_BROKER_DUE))) }));
    let last = match verdict.as_str() {
        "registered-as-declared" => t(Key::RefOnlyAddr),
        "broken" | "not-as-declared" => t(Key::RefFinal),
        _ => t(Key::RefNotYetReg),
    };
    out.push((String::new(), last.to_string()));
    out
}

pub fn open_card(s: &mut Shell, d: Draft) {
    s.desk.referral.ask = Some(d.clone());
    read_figures(s, d);
}

fn fee_words(f: &Option<Result<Figures, String>>, chain: u64) -> String {
    match f {
        None => t(Key::PeekReading).to_string(),
        Some(Ok(x)) => {
            let fee = fill1(Key::RefFeeAbout, &crate::own::gas_said(Some(chain), &crate::window::common::eth_cap(x.wei)));
            if x.earlier > 0 { format!("{fee} · {}", fill1(Key::RefEarlier, &x.earlier.to_string())) } else { fee }
        }
        Some(Err(why)) => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
    }
}

pub fn card(ctx: &egui::Context, s: &mut Shell) {
    let Some(d) = s.desk.referral.ask.clone() else { return };
    let figures = s.desk.referral.figures.clone();
    let judge = s.seat == crate::state::SEATS[0];
    let code_of = |p: &str| s.desk.referral.code.iter().find(|(a, _)| a.eq_ignore_ascii_case(&p.to_ascii_lowercase())).map(|(_, r)| match r {
        Ok(Some(h)) => fill1(Key::RefCodeHash, &crate::window::desk::rail::short(h)),
        Ok(None) => t(Key::RefNoCode).to_string(),
        Err(w) => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(w.clone())),
    }).unwrap_or_else(|| t(Key::PeekReading).to_string());
    let mut rows: Vec<(String, String)> = Vec::new();
    let (title, note, go) = match &d {
        Draft::Declaration(a) => {
            if let Some(r) = &a.replaces {
                rows.push((t(Key::RefReplaced).to_string(), crate::window::desk::rail::short(r)));
                rows.push((t(Key::RefConsentTx).to_string(), crate::window::desk::rail::short(a.consent_tx.as_deref().unwrap_or_default())));
            }
            rows.push((t(Key::RefBroker).to_string(), shown(&a.broker)));
            rows.push((t(Key::RefShare).to_string(), pct(a.share_bps.unwrap_or(0))));
            rows.push((t(Key::RefPayout).to_string(), format!("{}\n{}", shown(&a.payout), code_of(&a.payout))));
            rows.push((t(Key::RefTerm).to_string(), term(s, a.from.unwrap_or(0), a.until.unwrap_or(0))));
            rows.push((t(Key::RefClientDays).to_string(), crate::clock::days_say(a.client_days.unwrap_or(0))));
            if judge {
                if let Some(Ok(v)) = version_now(s) {
                    rows.push((t(Key::RefCovenant).to_string(), fill2(Key::RefCovenantIs, &v.seq.to_string(), &crate::window::desk::rail::short(&v.entry_id))));
                }
            }
            let chars = crate::amanah::char_count(&a.note_md);
            rows.push((t(Key::RefNote).to_string(), if chars == 0 { t(Key::Nothing).to_string() } else { fill1(Key::StudioTextChars, &chars.to_string()) }));
            let replacing = a.replaces.is_some();
            (t(if replacing { Key::RefCardReplace } else { Key::RefCardPublish }), t(if replacing { Key::RefReplaceSays } else { Key::RefPublishSays }).to_string(), t(if replacing { Key::RefReplace } else { Key::RefPublish }))
        }
        Draft::Client(a) => {
            let cases = cases_here(s, &a.client);
            let under = match cases {
                Some(0) => String::new(),
                Some(k) => fill1(Key::RefCasesHere, &k.to_string()),
                None => t(Key::RefCasesUnread).to_string(),
            };
            rows.push((t(Key::RefClientAddr).to_string(), if under.is_empty() { shown(&a.client) } else { format!("{}\n{}", shown(&a.client), under) }));
            let until = a.until.unwrap_or(0);
            rows.push((t(Key::RefClientUntil).to_string(), format!("{}\n{}", day_of(s, until), fill1(Key::RefDaysTotal, &crate::clock::days_until(crate::clock::today(s.zone(), s.chain_now.secs().max(super::now())), crate::clock::day_of(s.zone(), until)).to_string()))));
            let decl = any_decl(s, &a.declaration).map(|(x, _)| format!("{}\n{}", crate::window::desk::rail::short(&x.id), fill2(Key::RefDetailSub, &short(&x.broker), &pct(x.bps)))).unwrap_or_default();
            rows.push((t(Key::RefBelongs).to_string(), decl));
            (t(Key::RefAddClient), t(Key::RefClientSays).to_string(), t(Key::RefAddClient))
        }
        Draft::Dues(a) if a.stop => {
            let cur = current_dues(s);
            rows.push((t(Key::RefPayout).to_string(), cur.as_ref().map(|c| shown(&c.payout)).unwrap_or_default()));
            rows.push((t(Key::DuesRate).to_string(), cur.as_ref().map(|c| pct(c.bps)).unwrap_or_default()));
            (t(Key::DuesCardStop), t(Key::DuesStopSays).to_string(), t(Key::DuesStop))
        }
        Draft::Dues(a) => {
            rows.push((t(Key::RefPayout).to_string(), format!("{}\n{}", shown(&a.payout), code_of(&a.payout))));
            rows.push((t(Key::DuesRate).to_string(), pct(a.dues_bps.unwrap_or(0))));
            rows.push((t(Key::DuesTerm).to_string(), term(s, a.from.unwrap_or(0), a.until.unwrap_or(0))));
            let chars = crate::amanah::char_count(&a.note_md);
            rows.push((t(Key::RefNote).to_string(), if chars == 0 { t(Key::Nothing).to_string() } else { fill1(Key::StudioTextChars, &chars.to_string()) }));
            let live = current_dues(s).is_some_and(|c| c.status == "live");
            let says = format!("{}{}{}", t(Key::DuesPublishSays), if live { t(Key::DuesReplacesSays) } else { "" }, t(Key::DuesContractSays));
            (t(Key::DuesCardPublish), says, t(Key::RefPublish))
        }
    };
    rows.push((t(Key::RefFeeEst).to_string(), fee_words(&figures, s.line_first().chain_id)));
    let c = crate::window::desk::sheets::Confirm { id: "referral.card", title, rows: &rows, note: Some((&note, false)), ack: Some(t(Key::RefAck)), cancel: t(Key::CfBack), go, enabled: !s.worker.busy() && matches!(figures, Some(Ok(_))), aligned: true, ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &c) {
        Some(true) => {
            s.desk.referral.ask = None;
            press(ctx, s, d);
        }
        Some(false) => s.desk.referral.ask = None,
        None => {}
    }
}

pub fn cases_here(s: &Shell, client: &str) -> Option<usize> {
    s.desk.referral.parties.as_ref().map(|all| all.iter().filter(|ps| ps.iter().any(|p| p.eq_ignore_ascii_case(client.trim()))).count())
}

pub fn current_dues(s: &Shell) -> Option<DuesRow> {
    s.desk.referral.mine.as_ref()?.as_ref().ok()?.dues.iter().find(|d| d.current).cloned()
}

pub fn press_now(ctx: &egui::Context, s: &mut Shell, d: Draft) {
    s.desk.referral.ask = None;
    press(ctx, s, d);
}

fn press(ctx: &egui::Context, s: &mut Shell, d: Draft) {
    let (Some(addr), wire) = (s.account(), s.line_first()) else { return };
    let judge = s.seat == crate::state::SEATS[0];
    let what = match d.clone() {
        Draft::Declaration(a) if judge => crate::work::Signing::ReferralDeclare { wire, ask: Box::new(a) },
        Draft::Declaration(a) => crate::work::Signing::ReferralPublish { wire, ask: Box::new(a) },
        Draft::Client(a) => rr::client_signing(&s.data, &addr, wire, a),
        Draft::Dues(a) => crate::work::Signing::DuesPublish { wire, ask: Box::new(a) },
    };
    s.desk.referral.pressed = Some(d);
    super::studio::sign_job(ctx, s, what);
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_referral.rs"]
mod tests;
