use crate::lang::{fill1, fill2, t, Key};
use crate::publish::referral::{self as rr, ClientAsk, DeclarationAsk, Draft, DuesAsk, Figures};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_cli::addressing::{checksum, read_address, AddressFault};
use galeed_payout::doc::{self, m, Segment, BPS_MAX, SEGMENTS_MAX};
use galeed_payout::law::{Reason, Verdict};
use galeed_ui::button::Role;
use galeed_ui::own::formrow::{block, num_box, reason, BlockFace, BLK, NUM_W};
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::{c, Tone, C};

pub use crate::deskcore::referral::{Form, SegForm, Verified};

pub use crate::deskcore::referral::Page;

pub use crate::deskcore::referral::Local;

pub use crate::deskcore::referral::Decl;

pub use crate::deskcore::referral::ClientRow;

pub use crate::deskcore::referral::DuesRow;

pub use crate::deskcore::referral::Listing;

pub use crate::deskcore::referral::CaseRow;

pub(crate) use crate::deskcore::referral::{cover_int, cover_text, text_of, why_of};



pub use crate::deskcore::referral::build_listing;

pub fn page_now(s: &Shell) -> u64 {
    let mine = s.desk.referral.mine.as_ref().and_then(|m| m.as_ref().ok()).map_or(0, |l| l.now);
    let guilds = s.desk.referral.guilds.as_ref().and_then(|g| g.as_ref().ok()).map_or(0, |g| g.iter().map(|(_, l)| l.now).max().unwrap_or(0));
    s.chain_now.secs().max(mine).max(guilds)
}

pub use crate::deskcore::referral::build_cases;

pub use crate::deskcore::referral::read_mine;

pub use crate::deskcore::referral::read_cases;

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
    let (wire, data) = (s.line_first(), s.data.clone());
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::GuildFollow, move || {
        let one = |p: &String| -> Result<Listing, String> {
            let w = crate::publish::guild_wire(&data, &addr, p, &wire);
            let (net, eps) = rr::registry_net(&w)?;
            let now = crate::publish::chain_now(&net, &eps, w.chain_id)?;
            rr::issuer_of(Some((&data, &addr)), &net, &eps, w.chain_id, &w.registry, p).map(|(_, i)| build_listing(&i, now))
        };
        let (mut read, mut unread) = (Vec::new(), Vec::new());
        for p in &pointers {
            match one(p) {
                Ok(l) => read.push((p.clone(), l)),
                Err(why) => unread.push((p.clone(), why)),
            }
        }
        let got = match unread.first() {
            Some((_, why)) if read.is_empty() => Err(why.clone()),
            _ => Ok(read),
        };
        Box::new(move |s: &mut Shell| {
            said_if_failed(s, &got);
            s.desk.referral.guilds = Some(got);
            s.desk.referral.guilds_unread = unread;
        })
    });
}

pub(crate) use crate::deskcore::referral::said_if_failed;

pub fn empty_words<T>(got: Option<&Result<T, String>>, none: Key) -> String {
    match got {
        None => t(Key::SetNotRead).to_string(),
        Some(Err(why)) => super::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
        Some(Ok(_)) => t(none).to_string(),
    }
}

fn read_code(s: &mut Shell, chain: u64, lower: &str) {
    if s.desk.referral.code.iter().any(|(c, a, _)| *c == chain && a == lower) || s.reading_now(crate::desk_task::Read::PayoutCode) {
        return;
    }
    let (wire, a) = (s.line_on(chain), lower.to_string());
    crate::desk_action::read(s, None, false, crate::desk_task::Read::PayoutCode, move || {
        let got = crate::publish::net_with_wire(&wire).and_then(|(net, eps)| rr::payout_code(&net, &eps, wire.chain_id, &a)).map(|v| v.get(n::S_CODE_HASH).and_then(Value::as_str).map(str::to_string));
        Box::new(move |s: &mut Shell| s.desk.referral.code.push((chain, a, got)))
    });
}

fn read_figures(s: &mut Shell, d: Draft) {
    let (data, wire, judge) = (s.data.clone(), s.line_on(s.desk.referral.ask_on), s.seat == crate::state::SEATS[0] && !matches!(d, Draft::Dues(_)));
    let (Some(who), Some(addr)) = (s.signer(), s.account()) else { return };
    s.desk.referral.figures = None;
    crate::desk_action::read(s, None, false, crate::desk_task::Read::ReferralEstimate, move || {
        let got = if judge { rr::judge_figures(&data, &who, &wire, &d) } else { rr::guild_figures(&data, &addr, &wire, &d) };
        Box::new(move |s: &mut Shell| s.desk.referral.figures = Some(got))
    });
}

fn read_verify(s: &mut Shell, issuer: String, deployment: String) {
    let (wire, data, addr) = (s.line_first(), s.data.clone(), s.account());
    let asked = (s.desk.referral.issuer.clone(), s.desk.referral.deployment.clone());
    s.desk.referral.verified = None;
    crate::desk_action::read(s, None, true, crate::desk_task::Read::PayoutVerify, move || {
        let got = crate::publish::payout::verify_over(addr.as_deref().map(|a| (data.as_path(), a)), &wire, &issuer, &deployment, None, None);
        Box::new(move |s: &mut Shell| s.desk.referral.verified = Some(Verified { issuer: asked.0, deployment: asked.1, got }))
    });
}

pub fn split_due(s: &mut Shell, at: &'static str, frame: u64, on: &[u64]) -> Vec<u64> {
    use crate::publish::payout::Standard;
    if s.split_ask.at != at || frame > s.split_ask.frame + 1 {
        s.split_ask.asked.clear();
    }
    (s.split_ask.at, s.split_ask.frame) = (at, frame);
    let here = |c: &u64| s.split_standards.iter().any(|(x, v)| x == c && *v == Standard::Here);
    on.iter().copied().filter(|c| !here(c) && !s.split_ask.asked.contains(c)).collect()
}

pub fn split_landed(s: &mut Shell, got: Vec<(u64, crate::publish::payout::Standard)>) {
    s.split_standards.retain(|(c, _)| !got.iter().any(|(x, _)| x == c));
    s.split_standards.extend(got);
}

pub fn standards(ctx: &egui::Context, s: &mut Shell, at: &'static str) -> Vec<(u64, Option<crate::publish::payout::Standard>)> {
    let first = s.line_first().chain_id;
    let mut on: Vec<u64> = crate::endpoints::listed(&s.data, &s.account().unwrap_or_default()).iter().map(|(c, _)| *c).collect();
    if !on.contains(&first) {
        on.insert(0, first);
    }
    let left = split_due(s, at, ctx.cumulative_frame_nr(), &on);
    if !left.is_empty() && !s.reading_now(crate::desk_task::Read::SplitStandard) {
        let (data, account, over, ask) = (s.data.clone(), s.account().unwrap_or_default(), s.line_first(), left.clone());
        let started = crate::desk_action::read(s, None, false, crate::desk_task::Read::SplitStandard, move || {
            let line = |c: u64| if c == first { over.clone() } else { crate::endpoints::read_line(&data, &account, c) };
            let got: Vec<(u64, crate::publish::payout::Standard)> = ask.iter().map(|c| (*c, crate::publish::payout::standard_on(&line(*c)))).collect();
            Box::new(move |s: &mut Shell| split_landed(s, got))
        });
        if started {
            s.split_ask.asked.extend(left);
        }
    }
    on.into_iter().map(|c| (c, s.split_standards.iter().find(|(x, _)| *x == c).map(|(_, v)| v.clone()))).collect()
}

fn no_standard(s: &Shell, on: u64) -> Option<&'static str> {
    use crate::publish::payout::Standard;
    let chain = s.line_on(on).chain_id;
    match s.split_standards.iter().find(|(c, _)| *c == chain).map(|(_, x)| x) {
        Some(Standard::Absent) => Some(t(Key::RefNoStandard)),
        Some(Standard::Other(_)) => Some(t(Key::RefOtherStandard)),
        _ => None,
    }
}

const READ_AGAIN: std::time::Duration = std::time::Duration::from_secs(60);

fn awaits_the_chain(p: &Page) -> bool {
    let waits = |l: &Listing| l.decls.iter().any(|d| [rr::STATUS_AWAITING, "sent"].contains(&d.status.as_str()));
    let mine = matches!(&p.mine, Some(Ok(l)) if waits(l));
    mine || !p.sent.is_empty() || matches!(&p.guilds, Some(Ok(g)) if g.iter().any(|(_, l)| waits(l)))
}

fn look_while_waiting(ctx: &egui::Context, s: &mut Shell) {
    if !awaits_the_chain(&s.desk.referral) {
        s.desk.referral.looked = None;
        return;
    }
    let at = *s.desk.referral.looked.get_or_insert_with(std::time::Instant::now);
    if at.elapsed() >= READ_AGAIN {
        s.desk.referral.looked = Some(std::time::Instant::now());
        s.duty_chain_time(Some(ctx));
    }
    ctx.request_repaint_after(READ_AGAIN.saturating_sub(at.elapsed()).max(std::time::Duration::from_secs(1)));
}

fn read_again(s: &mut Shell) {
    let (now, synced) = (s.read_at(), s.synced);
    let p = &mut s.desk.referral;
    let Some((at, since, seen)) = p.at.as_ref() else {
        p.at = Some((now, std::time::Instant::now(), synced));
        return;
    };
    if p.mine.is_none() || p.cases.is_none() || !at.stale(&now) || (*seen == synced && since.elapsed() < READ_AGAIN) {
        return;
    }
    p.at = Some((now, std::time::Instant::now(), synced));
    read_mine(s, false);
    read_cases(s, false);
    if s.seat == crate::state::SEATS[0] {
        read_guilds(s, false);
    }
}

pub fn enter_reads(s: &mut Shell) {
    let owner = (s.seat.to_string(), s.account().unwrap_or_default());
    if owner.1.is_empty() {
        return;
    }
    if s.desk.referral.owner != owner {
        s.desk.referral = Page { owner, ..Page::default() };
    }
    read_again(s);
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

pub use crate::deskcore::referral::landed;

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
    (!v.is_empty() && v.len() <= 5 && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.parse::<u64>().ok()).flatten().filter(|d| (1..=doc::DAYS_MAX).contains(d))
}

pub fn shown(a: &str) -> String {
    let low = a.trim().trim_start_matches("0x").to_ascii_lowercase();
    if low.len() == 40 { checksum(&low) } else { a.to_string() }
}

pub fn short(a: &str) -> String {
    crate::window::desk::rail::short(&a.trim().to_ascii_lowercase())
}

pub fn issuer_says(raw: &str, chains: &[u64]) -> Result<String, &'static str> {
    let on = galeed_roster::pointer(raw.trim()).map(|(c, _)| c).filter(|c| chains.contains(c)).or(chains.first().copied()).unwrap_or(0);
    match crate::publish::referral::issuer_given(raw, on) {
        Ok(crate::publish::referral::IssuerGiven::Pointer(a) | crate::publish::referral::IssuerGiven::Address(a)) => Ok(a),
        Err(crate::publish::referral::IssuerFault::OtherChain) => Err(t(Key::RefusalRosterUnresolved)),
        Err(crate::publish::referral::IssuerFault::Address(f)) => Err(address_fault_words(f)),
    }
}

fn home_set(s: &Shell) -> Vec<u64> {
    let first = s.line_first().chain_id;
    let rest = crate::endpoints::home_chains(&s.data, &s.account().unwrap_or_default()).unwrap_or_default();
    std::iter::once(first).chain(rest.into_iter().filter(|c| *c != first)).collect()
}

fn address_fault_words(f: AddressFault) -> &'static str {
    match f {
        AddressFault::Empty => "",
        AddressFault::Shape => t(Key::RefAddrShape),
        AddressFault::NoChecksum => t(Key::RefAddrNoSum),
        AddressFault::Checksum => t(Key::RefAddrSum),
        AddressFault::Zero => t(Key::RefAddrZero),
    }
}

pub fn address_says(raw: &str) -> Result<String, &'static str> {
    read_address(raw, true).map_err(address_fault_words)
}

fn case_address_says(raw: &str) -> Result<String, &'static str> {
    read_address(raw, false).map_err(address_fault_words)
}

pub fn status_words(st: &str, now: u64, zone: crate::clock::Zone) -> (Tone, String) {
    match st {
        "live" => (Tone::Ok, t(Key::RefLive).to_string()),
        "not-yet" => (Tone::Grey, t(Key::RefNotYet).to_string()),
        "ended" => (Tone::Grey, t(Key::RefEnded).to_string()),
        "replaced" => (Tone::Grey, t(Key::RefReplacedState).to_string()),
        rr::STATUS_AWAITING => (Tone::Warn, t(Key::RefAwaitConsent).to_string()),
        rr::STATUS_NOT_STANDING => (Tone::Grey, t(Key::RefNotStanding).to_string()),
        "behind" => (Tone::Grey, t(Key::RefBehind).to_string()),
        "unplaced" => (Tone::Blue, t(Key::ItemUnanchored).to_string()),
        "sent" => (Tone::Blue, t(Key::RefSending).to_string()),
        "unread" => (Tone::Bad, t(Key::RefUnreadDoc).to_string()),
        s if s.starts_with("from:") => (Tone::Warn, fill1(Key::RefFromDay, &crate::clock::day_text(zone, s[5..].parse().unwrap_or(now)))),
        _ => (Tone::Grey, st.to_string()),
    }
}

pub fn verdict_words(v: &str) -> (Tone, &'static str) {
    match Verdict::of_word(v) {
        Some(Verdict::Declared) => (Tone::Ok, t(Key::RefVerdictOk)),
        Some(Verdict::Broken) => (Tone::Bad, t(Key::RefVerdictBroken)),
        Some(Verdict::NotAsDeclared) => (Tone::Warn, t(Key::RefVerdictOff)),
        Some(Verdict::Pending) => (Tone::Warn, t(Key::RefVerdictPending)),
        Some(Verdict::Undetermined) => (Tone::Grey, t(Key::RefVerdictUnd)),
        Some(Verdict::OutOfScope) => (Tone::Grey, t(Key::RefVerdictOut)),
        None => (Tone::Grey, t(Key::RefNoConclusion)),
    }
}

pub fn why_words(w: &str) -> String {
    match Reason::ALL.into_iter().find(|r| r.word() == w) {
        Some(Reason::EarlierSeat) => t(Key::RefWhyEarlier).to_string(),
        Some(Reason::NotAccepted) => t(Key::RefWhyNotAccepted).to_string(),
        Some(Reason::SplitAbsent) => t(Key::RefNoStandard).to_string(),
        Some(Reason::SplitUnread) => fill1(Key::RefUnreadItem, t(Key::RefItemSplit)),
        Some(Reason::PayoutUnread) => fill1(Key::RefUnreadItem, t(Key::RefActualPayout)),
        None if w.is_empty() => t(Key::RefWhyUnread).to_string(),
        None => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(w.to_string())),
    }
}

const DOT: &str = " \u{b7} ";
const SHOWN_SEGMENTS: usize = 3;

fn brief(all: Vec<String>) -> String {
    match all.as_slice() {
        [first, .., last] if all.len() > SHOWN_SEGMENTS => format!("{first}{DOT}\u{2026}{DOT}{last}"),
        _ => all.join(DOT),
    }
}

pub fn share_words(schedule: &[Segment]) -> String {
    brief(schedule.iter().map(|s| pct(s.bps)).collect())
}

pub fn period_words(schedule: &[Segment]) -> String {
    if schedule.len() > SHOWN_SEGMENTS {
        return fill1(Key::RefSegments, &schedule.len().to_string());
    }
    schedule.iter().map(|s| s.days.map_or_else(|| t(Key::RefNoEnd).to_string(), crate::clock::days_say)).collect::<Vec<_>>().join(DOT)
}

fn segment_words(at: Option<(u64, u64)>) -> String {
    at.map_or_else(|| t(Key::RefNoSegment).to_string(), |(i, bps)| fill2(Key::RefSegAt, &(i + 1).to_string(), &pct(bps)))
}

fn spans(schedule: &[Segment]) -> Vec<String> {
    let mut at = 1;
    schedule
        .iter()
        .map(|s| match s.days {
            Some(d) => {
                let from = at;
                at += d;
                fill2(Key::RefDaysSpan, &from.to_string(), &(at - 1).to_string())
            }
            None => fill1(Key::RefDaysFrom, &at.to_string()),
        })
        .collect()
}

fn parts_words(broker: u64, guild: Option<u64>) -> String {
    let mut out = vec![fill1(Key::RefBrokerGets, &pct(broker))];
    out.extend(guild.map(|g| fill1(Key::RefGuildGets, &pct(g))));
    out.push(fill1(Key::RefJudgeGets, &pct(BPS_MAX.saturating_sub(broker + guild.unwrap_or(0)))));
    out.join(DOT)
}

fn method_cell(split: bool, payout: &str) -> Cell {
    if split { Cell::Text(t(Key::RefSplitWord).to_string()) } else { Cell::Two(t(Key::RefOwn).to_string(), short(payout)) }
}

fn named_cell(labels: &[(String, String)], addr: &str) -> Cell {
    let a = crate::roster::written_address(addr);
    Cell::Text(labels.iter().find(|(k, _)| *k == a).map_or_else(|| short(addr), |(_, l)| l.clone()))
}

fn day_time_cell(s: &Shell, at: Option<u64>) -> Cell {
    let v = at.map(|a| s.time_text(a)).unwrap_or_default();
    let (day, time) = v.split_once(' ').unwrap_or((v.as_str(), ""));
    Cell::Two(day.to_string(), time.to_string())
}

fn term_cell(s: &Shell, a: u64, b: u64) -> Cell {
    Cell::Two(day_of(s, a), format!("{} {}", t(Key::RefTo), day_of(s, b)))
}

fn day_of(s: &Shell, secs: u64) -> String {
    crate::clock::day_text(s.zone(), secs)
}

fn term(s: &Shell, a: u64, b: u64) -> String {
    format!("{} {} {}", day_of(s, a), t(Key::RefTo), day_of(s, b))
}

fn money(s: &Shell, chain: u64, token: &str, units: u128) -> String {
    crate::money::show(&s.tokens_on(chain), token, &crate::money::Raw::units(units))
}

fn money_or_unread(s: &Shell, chain: u64, token: &str, units: Option<u128>) -> String {
    units.map_or_else(|| t(Key::SetNotRead).to_string(), |u| money(s, chain, token, u))
}

type Say = Option<(String, bool)>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub broker: Say,
    pub payout: Say,
    pub guild_pct: Say,
    pub payee: Say,
    pub pct: Say,
    pub until: Say,
    pub segs: Vec<(Say, Say)>,
    pub left: usize,
}

impl Says {
    fn fill(&mut self) {
        let one = |x: &Say| usize::from(x.is_some());
        self.left = [&self.broker, &self.payout, &self.guild_pct, &self.payee, &self.pct, &self.until].into_iter().map(one).sum::<usize>() + self.segs.iter().map(|(d, p)| one(d) + one(p)).sum::<usize>();
    }
}

fn bad(w: &str) -> Say {
    Some((w.to_string(), true))
}

fn pct_says(v: &str) -> Say {
    if bps_typed(v).is_some() { None } else { bad(if v.trim().is_empty() { "" } else { t(Key::RefPctBad) }) }
}

pub fn judge_form(f: &Form, dues: bool, today_end: u64, zone: crate::clock::Zone) -> Says {
    let mut o = Says::default();
    if !dues {
        o.broker = address_says(&f.broker).err().and_then(bad);
        let guild = if f.own { None } else { bps_typed(&f.guild_pct) };
        for (i, row) in f.rows().iter().enumerate() {
            let open = f.forever && i + 1 == f.rows().len();
            let days = if open || days_typed(&row.days).is_some() { None } else { bad(if row.days.trim().is_empty() { "" } else { t(Key::RefSegDaysBad) }) };
            let share = pct_says(&row.pct).or_else(|| bps_typed(&row.pct).filter(|b| b + guild.unwrap_or(0) > BPS_MAX).and_then(|_| bad(t(Key::RefShareOver))));
            o.segs.push((days, share));
        }
        if !f.own && !(f.guild_pct.trim().is_empty() && f.payee.trim().is_empty()) {
            (o.guild_pct, o.payee) = (pct_says(&f.guild_pct), address_says(&f.payee).err().and_then(bad));
        }
    } else {
        o.pct = pct_says(&f.pct);
        o.payee = if f.own { None } else { address_says(&f.payee).err().and_then(bad) };
    }
    if f.own {
        o.payout = address_says(&f.payout).err().and_then(bad);
    }
    o.until = match galeed_ui::datepick::parse(&f.until).and_then(|d| crate::clock::day_last(zone, d)) {
        None => bad(""),
        Some(u) if u < today_end => bad(t(Key::RefUntilPast)),
        Some(_) => None,
    };
    o.fill();
    o
}

fn said_on_payout(held: &mut Option<(bool, String, String)>, dues: bool, own: bool, typed: &str, says: &mut Says) {
    match held {
        Some((d, at, why)) if *d == dues && at.trim() == typed.trim() => {
            let on = if own { &mut says.payout } else { &mut says.payee };
            *on = Some((why.clone(), true));
            says.fill();
        }
        Some((d, ..)) if *d == dues => *held = None,
        _ => {}
    }
}

pub use crate::deskcore::referral::refused;

fn term_secs(f: &Form, zone: crate::clock::Zone) -> (Option<u64>, Option<u64>) {
    let first = galeed_ui::datepick::parse(&f.from).and_then(|d| crate::clock::day_first(zone, d));
    let last = galeed_ui::datepick::parse(&f.until).and_then(|d| crate::clock::day_last(zone, d));
    (first, last)
}

pub fn schedule_of(f: &Form) -> Vec<Segment> {
    let rows = f.rows();
    rows.iter().enumerate().map(|(i, r)| Segment { bps: bps_typed(&r.pct).unwrap_or(0), days: if f.forever && i + 1 == rows.len() { None } else { days_typed(&r.days) } }).collect()
}

pub fn declaration_ask(f: &Form, replaces: Option<&str>, zone: crate::clock::Zone) -> DeclarationAsk {
    let (from, until) = term_secs(f, zone);
    let guild = !f.own && !(f.guild_pct.trim().is_empty() && f.payee.trim().is_empty());
    DeclarationAsk {
        broker: f.broker.trim().to_string(),
        schedule: schedule_of(f),
        payout: if f.own { f.payout.trim().to_string() } else { String::new() },
        split: !f.own,
        guild_share: guild.then(|| (f.payee.trim().to_string(), bps_typed(&f.guild_pct))),
        from,
        until,
        note_md: f.md.clone(),
        replaces: replaces.map(str::to_string),
        strict: true,
    }
}

pub fn dues_ask(f: &Form, zone: crate::clock::Zone) -> DuesAsk {
    let (from, until) = term_secs(f, zone);
    DuesAsk { payout: if f.own { &f.payout } else { &f.payee }.trim().to_string(), split: !f.own, dues_bps: bps_typed(&f.pct), from, until, note_md: f.md.clone(), strict: true, ..DuesAsk::default() }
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
    let value_empty = value.is_empty();
    let bad = said.as_ref().is_some_and(|(_, b)| *b) && (show_bad || !value.trim().is_empty());
    let why = said.as_ref().filter(|_| bad).map(|(w, _)| w.clone()).unwrap_or_default();
    form_row(fm, ui, title, |ui, room, from| {
        let top = room.top();
        let (r, resp) = match unit {
            None => {
                let r = at_right(room, FLD_W.min(room.width()), top);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                (r, galeed_ui::fields::line(&mut child, value, hint, r.width(), galeed_ui::fields::Look { mono: mono && (hint.starts_with("0x") || !value_empty), bad, ..Default::default() }))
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

fn method_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, salt: &str, own: &mut bool, absent: Option<&str>) {
    form_row(fm, ui, t(Key::RefMethod), |ui, room, _| {
        let cells = [galeed_ui::seg::Cell::from(t(Key::RefSplitWord)), galeed_ui::seg::Cell::from(t(Key::RefOwn))];
        let dim: Vec<(usize, &str)> = absent.map(|w| (0, w)).into_iter().collect();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = galeed_ui::tokens::S3;
        if let Some(i) = galeed_ui::own::segdim::seg_dim(&mut child, salt, &cells, usize::from(*own), &dim) {
            *own = i == 1;
        }
        if let Some(w) = absent {
            child.add(egui::Label::new(egui::RichText::new(w).font(galeed_ui::tokens::Type::Small.font()).color(c(C::Ink2))).truncate());
        }
        galeed_ui::tokens::INPUT_H
    });
}

const DROP_W: f32 = 28.0;

fn seg_row(fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, i: usize, row: &mut SegForm, open: bool, says: &(Say, Say), touched: bool, can_drop: bool) -> bool {
    use galeed_ui::tokens as tk;
    let title = fill1(Key::RefSegment, &(i + 1).to_string());
    let mut dropped = false;
    form_row(fm, ui, &title, |ui, room, from| {
        let top = room.top();
        let unit = |ui: &egui::Ui, w: &str| galeed_ui::paint::galley(ui, w, tk::Type::Body, c(C::Ink2));
        let (gp, gd) = (unit(ui, "%"), unit(ui, &t(Key::CliLastsDays).to_lowercase()));
        let shown = |say: &Say, v: &str| say.as_ref().filter(|(_, b)| *b && (touched || !v.trim().is_empty())).map(|(w, _)| w.clone());
        let (day_bad, pct_bad) = (shown(&says.0, &row.days), shown(&says.1, &row.pct));
        let pr = egui::Rect::from_min_size(egui::pos2(room.right() - gp.size().x - SUF_GAP - NUM_W, top), egui::vec2(NUM_W, tk::INPUT_H));
        let dr = egui::Rect::from_min_size(egui::pos2(pr.left() - tk::S5 - gd.size().x - SUF_GAP - NUM_W, top), egui::vec2(NUM_W, tk::INPUT_H));
        let share = num_box(ui, pr, &format!("{title}.pct"), &mut row.pct, PCT_HINT, pct_bad.is_some());
        ui.painter().galley(egui::pos2(pr.right() + SUF_GAP, pr.center().y - gp.size().y / 2.0), gp, c(C::Ink2));
        let mut said_by = share;
        if open {
            let g = galeed_ui::paint::galley(ui, t(Key::RefNoEnd), tk::Type::Body, c(C::Ink2));
            ui.painter().galley(egui::pos2(dr.left() + 12.0, dr.center().y - g.size().y / 2.0), g, c(C::Ink2));
        } else {
            let days = num_box(ui, dr, &format!("{title}.days"), &mut row.days, "0", day_bad.is_some());
            ui.painter().galley(egui::pos2(dr.right() + SUF_GAP, dr.center().y - gd.size().y / 2.0), gd, c(C::Ink2));
            if day_bad.as_ref().is_some_and(|w| !w.is_empty()) {
                said_by = days;
            }
        }
        let mut left = dr;
        if can_drop {
            let r = egui::Rect::from_min_size(egui::pos2(dr.left() - tk::S3 - DROP_W, top + (tk::INPUT_H - DROP_W) / 2.0), egui::vec2(DROP_W, DROP_W));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            dropped = galeed_ui::button::icon_key(&mut child, galeed_ui::icons::Glyph::No, DROP_W, true, t(Key::KitRemove)).clicked();
            left = r.union(dr);
        }
        let why = day_bad.filter(|w| !w.is_empty()).or(pct_bad).unwrap_or_default();
        reason(ui, from, left, &why, &said_by);
        tk::INPUT_H
    });
    dropped
}

fn segments_card(ui: &mut egui::Ui, f: &mut Form, says: &Says, touched: bool) {
    crate::window::desk::common::section(ui, t(Key::RefShare), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let (n, last) = (f.rows().len(), f.rows().len().saturating_sub(1));
            let mut gone = None;
            for i in 0..n {
                let none = (None, None);
                let open = f.forever && i == last;
                if seg_row(fm, ui, i, &mut f.segs[i], open, says.segs.get(i).unwrap_or(&none), touched, n > 1) {
                    gone = Some(i);
                }
            }
            if let Some(i) = gone {
                f.segs.remove(i);
            }
            if !f.own && n < SEGMENTS_MAX && fm.add_row(ui, t(Key::RefAddSegment)).clicked() {
                f.segs.push(SegForm::default());
            }
            if fm.switch(ui, t(Key::RefForever), "", f.forever, true) {
                f.forever = !f.forever;
            }
        });
    });
}

fn empties(f: &Form, says: &Says) -> usize {
    let blank = |say: &Say, v: &str| usize::from(say.is_some() && v.trim().is_empty());
    let rows: usize = f.rows().iter().zip(&says.segs).map(|(r, (d, p))| blank(d, &r.days) + blank(p, &r.pct)).sum();
    blank(&says.broker, &f.broker) + blank(&says.payout, &f.payout) + blank(&says.guild_pct, &f.guild_pct) + blank(&says.payee, &f.payee) + blank(&says.pct, &f.pct) + blank(&says.until, &f.until) + rows
}

fn left_words(touched: bool, empty: usize) -> String {
    if touched && empty > 0 { fill1(Key::RefLeft, &empty.to_string()) } else { String::new() }
}

pub fn keys_with(ui: &mut egui::Ui, say: &str, list: &[(Role, &str)], hidden: &[usize]) -> Option<usize> {
    crate::window::desk::common::row_keys(ui, |ui| key_line(ui, say), list, hidden)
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

fn optional(k: Key) -> String {
    format!("{}{DOT}{}", t(k), t(Key::CommonOptional))
}

fn code_of(s: &mut Shell, on: u64, typed: &str, says: &mut Says) -> Option<String> {
    let p = read_address(typed, true).ok()?;
    let words = code_words(s, on, &p);
    if !matches!(code_read(s, on, &p.to_ascii_lowercase()), Some(Ok(None))) {
        return Some(words);
    }
    if says.payout.is_none() {
        says.payout = bad(t(Key::RefNoCode));
        says.fill();
    }
    None
}

fn code_read<'a>(s: &'a Shell, chain: u64, lower: &str) -> Option<&'a Result<Option<String>, String>> {
    s.desk.referral.code.iter().find(|(c, a, _)| *c == chain && a == lower).map(|(_, _, r)| r)
}

fn declaration_form(ui: &mut egui::Ui, s: &mut Shell, judge: bool) -> bool {
    let zone = s.zone();
    let absent = no_standard(s, s.desk.referral.replacing_on);
    if absent.is_some() {
        s.desk.referral.form.own = true;
    }
    let typed = s.desk.referral.form.payout.clone();
    let today_end = crate::clock::day_last(zone, crate::clock::today(zone, super::now())).unwrap_or(0);
    let replacing = s.desk.referral.replacing.clone();
    if judge {
        s.desk.referral.form.guild_pct.clear();
        s.desk.referral.form.payee.clear();
    }
    let mut says = judge_form(&s.desk.referral.form, false, today_end.saturating_sub(86_399), zone);
    let own = s.desk.referral.form.own;
    let named = if own { typed } else { s.desk.referral.form.payee.clone() };
    said_on_payout(&mut s.desk.referral.payout_said, false, own, &named, &mut says);
    let code = if own { code_of(s, s.desk.referral.replacing_on, &named, &mut says) } else { None };
    let over = crate::amanah::char_count(&s.desk.referral.form.md) > NOTE_MAX;
    let version = if judge { version_now(s) } else { None };
    let touched = s.desk.referral.touched;
    let replaced = replacing.as_ref().and_then(|id| mine_decl(s, id));
    let p = &mut s.desk.referral;
    crate::window::desk::common::section(ui, t(if replacing.is_some() { Key::RefReplace } else { Key::RefNew }), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if let Some(d) = &replaced {
                ro_row(fm, ui, t(Key::RefReplaced), &format!("{}{DOT}{}", crate::window::desk::rail::short(&d.id), fill2(Key::RefDetailSub, &short(&d.broker), &share_words(&d.schedule))));
            }
            box_row(fm, ui, t(Key::RefBroker), &mut p.form.broker, "0x…", true, &says.broker, touched, None);
            term_row(fm, ui, t(Key::RefTerm), "referral.term", &mut p.form, zone, &mut p.open_until, touched, &says.until);
            method_row(fm, ui, "referral.method", &mut p.form.own, absent);
            if own {
                box_row(fm, ui, t(Key::RefPayout), &mut p.form.payout, "0x…", true, &says.payout, touched, None);
                if let Some(w) = &code {
                    ro_row(fm, ui, t(Key::RefPayoutCode), w);
                }
            } else if !judge {
                box_row(fm, ui, &optional(Key::RefGuildShare), &mut p.form.guild_pct, PCT_HINT, false, &says.guild_pct, touched, Some("%"));
                box_row(fm, ui, &optional(Key::RefGuildPayee), &mut p.form.payee, "0x…", true, &says.payee, touched, None);
            }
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
    segments_card(ui, &mut p.form, &says, touched);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    note_card(ui, "referral.note", &mut p.form.md, t(Key::RefNoteHint), judge);
    let say = left_words(touched, empties(&p.form, &says));
    let go = t(if replacing.is_some() { Key::RefReplace } else { Key::RefPublish });
    let mut leave = false;
    let hit = crate::window::desk::common::row_keys(
        ui,
        |ui| {
            if replacing.is_some() {
                leave = crate::window::desk::keys::key(ui, t(Key::RefReplaceCancel), Role::Secondary, true).clicked();
            }
            key_line(ui, &say);
        },
        &[(Role::Guide, go)],
        &[],
    );
    if leave {
        p.replacing = None;
        p.replacing_on = 0;
        p.form = Form::default();
        p.touched = false;
        return false;
    }
    if hit.is_none() {
        return false;
    }
    p.touched = true;
    p.code.retain(|(_, _, r)| matches!(r, Ok(Some(_))));
    if says.left > 0 {
        p.open_until = says.until.is_some();
        return false;
    }
    !over
}

pub fn read_code_pub(s: &mut Shell, lower: &str) {
    read_code(s, s.first_chain(), lower);
}

pub fn code_words(s: &mut Shell, chain: u64, addr: &str) -> String {
    let lower = addr.trim().to_ascii_lowercase();
    read_code(s, chain, &lower);
    match code_read(s, chain, &lower) {
        Some(Ok(Some(h))) => fill1(Key::RefCodeHash, &crate::window::desk::rail::short(h)),
        Some(Ok(None)) => t(Key::RefNoCode).to_string(),
        Some(Err(w)) => crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(w.clone())),
        None => t(Key::PeekReading).to_string(),
    }
}

pub fn dues_form(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    let zone = s.zone();
    let absent = no_standard(s, 0);
    if absent.is_some() {
        s.desk.referral.dues.own = true;
    }
    let own = s.desk.referral.dues.own;
    let named = if own { s.desk.referral.dues.payout.clone() } else { s.desk.referral.dues.payee.clone() };
    let today_start = crate::clock::day_first(zone, crate::clock::today(zone, super::now())).unwrap_or(0);
    let mut says = judge_form(&s.desk.referral.dues, true, today_start, zone);
    said_on_payout(&mut s.desk.referral.payout_said, true, own, &named, &mut says);
    let code = if own { code_of(s, 0, &named, &mut says) } else { None };
    let touched = s.desk.referral.dues_touched;
    let p = &mut s.desk.referral;
    crate::window::desk::common::section(ui, t(Key::RefNew), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            method_row(fm, ui, "dues.method", &mut p.dues.own, absent);
            if own {
                box_row(fm, ui, t(Key::RefPayout), &mut p.dues.payout, "0x…", true, &says.payout, touched, None);
                if let Some(w) = &code {
                    ro_row(fm, ui, t(Key::RefPayoutCode), w);
                }
            } else {
                box_row(fm, ui, t(Key::RefGuildPayee), &mut p.dues.payee, "0x…", true, &says.payee, touched, None);
            }
            box_row(fm, ui, t(Key::DuesRate), &mut p.dues.pct, PCT_HINT, false, &says.pct, touched, Some("%"));
            term_row(fm, ui, t(Key::DuesTerm), "dues.term", &mut p.dues, zone, &mut p.dues_open_until, touched, &says.until);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    note_card(ui, "dues.note", &mut p.dues.md, t(Key::DuesNoteHint), false);
    let say = left_words(touched, empties(&p.dues, &says));
    if keys_with(ui, &say, &[(Role::Guide, t(Key::RefPublish))], &[]).is_none() {
        return false;
    }
    p.dues_touched = true;
    p.code.retain(|(_, _, r)| matches!(r, Ok(Some(_))));
    if says.left > 0 {
        p.dues_open_until = says.until.is_some();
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
    look_while_waiting(ui.ctx(), s);
    let _ = standards(ui.ctx(), s, "declare");
    let judge = s.seat == crate::state::SEATS[0];
    if let Some(crate::desk_nav::Frame::Referral(id)) = s.nav.top(crate::state::Page::Tools).cloned() {
        return match any_decl(s, &id) {
            Some((d, mine)) => detail(ui, s, &d, mine, judge),
            None => super::gone(ui),
        };
    }
    if let Some(crate::desk_nav::Frame::ReferralClient(at)) = s.nav.top(crate::state::Page::Tools).cloned() {
        let held = at.split_once('/').and_then(|(d, c)| any_decl(s, d).and_then(|(d, _)| d.clients.iter().find(|x| x.id.eq_ignore_ascii_case(c)).cloned().map(|c| (d, c))));
        return match held {
            Some((d, c)) => client_detail(ui, s, &d, &c),
            None => super::gone(ui),
        };
    }
    if let Some(company) = company_line(s) {
        crate::window::desk::common::section(ui, t(Key::RefNew), "", |ui| galeed_ui::paint::text(ui, &company, galeed_ui::tokens::Type::Body, c(C::Ink2)));
    } else if declaration_form(ui, s, judge) {
        let zone = s.zone();
        let ask = declaration_ask(&s.desk.referral.form, s.desk.referral.replacing.as_deref(), zone);
        open_card_on(s, s.desk.referral.replacing_on, Draft::Declaration(ask));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let rows = published_rows(s);
    let now = page_now(s);
    let mine = s.desk.referral.mine.clone();
    let hit = crate::window::desk::common::section(ui, t(Key::RefPublished), "", |ui| {
        unread_on(ui, s, &s.desk.referral.mine_unread);
        decl_table(ui, s, "referral.mine", &rows, false, &empty_words(mine.as_ref(), Key::RefNoDecls), now)
    });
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
            let guild = a.guild_share.as_ref().and_then(|(p, b)| Some(galeed_payout::doc::Share { payee: p.to_ascii_lowercase(), bps: (*b)? }));
            let row = Decl { id: word.clone(), broker: a.broker.to_ascii_lowercase(), schedule: a.schedule.clone(), payout: a.payout.to_ascii_lowercase(), split: a.split, guild, from: a.from.unwrap_or(0), until: a.until.unwrap_or(0), status: "sent".into(), replaces: a.replaces.clone(), ..Decl::default() };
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
    let nets = several_chains(rows.iter().map(|(_, d)| d.chain));
    if nets {
        cols.push(Col::new(t(Key::SetChain)));
    }
    cols.extend([Col::new(t(Key::ToolsReferral)), Col::new(t(Key::RefShare))]);
    if with_guild {
        cols.push(Col::new(t(Key::RefGuildShare)));
    }
    cols.extend([Col::new(t(Key::RefMethod)), Col::new(t(Key::RefTerm)), Col::pill(t(Key::ColState))]);
    if !with_guild {
        cols.extend([Col::new(t(Key::RefColClients)), Col::new(t(Key::QualityColSeats))]);
    }
    let cases = s.desk.referral.cases.as_ref().and_then(|c| c.as_ref().ok());
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let table: Vec<Vec<Cell>> = rows
        .iter()
        .map(|(g, d)| {
            let (tone, word) = status_words(&d.status, now, s.zone());
            let mut row = Vec::new();
            if with_guild {
                row.push(Cell::Text(g.clone()));
            }
            if nets {
                row.push(Cell::Text(chain_word(s, d.chain)));
            }
            row.extend([named_cell(&labels, &d.broker), Cell::Two(share_words(&d.schedule), period_words(&d.schedule))]);
            if with_guild {
                row.push(Cell::Text(d.guild.as_ref().map(|x| pct(x.bps)).unwrap_or_default()));
            }
            row.extend([method_cell(d.split, &d.payout), term_cell(s, d.from, d.until), Cell::Pill(tone, word)]);
            if !with_guild {
                let n_cases = cases.map_or_else(|| "\u{2014}".to_string(), |cs| covered_by(cs, d).count().to_string());
                row.extend([Cell::Text(d.live.to_string()), Cell::Text(n_cases)]);
            }
            row
        })
        .collect();
    galeed_ui::own::table::stacked_wide(ui, id, &cols, &table, true, true, empty)
}

fn covered_by<'a>(cases: &'a [CaseRow], d: &'a Decl) -> impl Iterator<Item = &'a CaseRow> {
    cases.iter().filter(|c| !c.dues && c.declaration.eq_ignore_ascii_case(&d.id))
}

fn guild_groups(ui: &mut egui::Ui, s: &mut Shell) {
    let got = s.desk.referral.guilds.clone();
    let now = page_now(s);
    let listings: Vec<(String, Listing)> = got.as_ref().and_then(|g| g.as_ref().ok()).cloned().unwrap_or_default();
    let dues: Vec<(String, DuesRow)> = listings.iter().filter_map(|(p, l)| l.dues.iter().find(|d| d.current).map(|d| (crate::window::desk::guild::guild_name(p), d.clone()))).collect();
    if !dues.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::RefGuildDues), "", |ui| {
            let cols = [Col::new(t(Key::IdSeatGrantee)), Col::new(t(Key::DuesRate)), Col::new(t(Key::RefMethod)), Col::new(t(Key::DuesTerm)), Col::pill(t(Key::ColState))];
            let rows: Vec<Vec<Cell>> = dues.iter().map(|(g, d)| {
                let (tone, word) = status_words(&d.status, now, s.zone());
                vec![Cell::Text(g.clone()), Cell::Text(pct(d.bps)), method_cell(d.split, &d.payout), term_cell(s, d.from, d.until), Cell::Pill(tone, word)]
            }).collect();
            galeed_ui::own::table::stacked_wide(ui, "referral.guild-dues", &cols, &rows, true, false, "");
        });
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let rows: Vec<(String, Decl)> = listings.iter().flat_map(|(p, l)| l.decls.iter().rev().map(move |d| (crate::window::desk::guild::guild_name(p), d.clone()))).collect();
    let hit = crate::window::desk::common::section(ui, t(Key::RefGuildDecls), "", |ui| {
        for (p, why) in &s.desk.referral.guilds_unread {
            galeed_ui::states::hint(ui, &crate::lang::fill2(Key::RefGuildUnread, &crate::window::desk::guild::guild_name(p), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))));
        }
        decl_table(ui, s, "referral.guilds", &rows, true, &empty_words(got.as_ref(), Key::RefNoDecls), now)
    });
    if let Some(i) = hit {
        if let Some((_, d)) = rows.get(i) {
            s.push(crate::desk_nav::Frame::Referral(d.id.clone()));
        }
    }
}

fn seg_table(ui: &mut egui::Ui, d: &Decl) {
    let mut cols = vec![Col::new(t(Key::RefColSegment)), Col::new(t(Key::RefColDays)), Col::new(t(Key::ToolsReferral))];
    if !d.split {
        cols.truncate(3);
    } else {
        if d.guild.is_some() {
            cols.push(Col::new(t(Key::IdSeatGrantee)));
        }
        cols.push(Col::new(t(Key::RefCaseJudge)));
    }
    let guild = d.guild.as_ref().map(|g| g.bps);
    let rows: Vec<Vec<Cell>> = d
        .schedule
        .iter()
        .zip(spans(&d.schedule))
        .enumerate()
        .map(|(i, (x, span))| {
            let mut r = vec![Cell::Text(fill1(Key::RefSegment, &(i + 1).to_string())), Cell::Text(span), Cell::Text(pct(x.bps))];
            if d.split {
                r.extend(guild.map(|g| Cell::Text(pct(g))));
                r.push(Cell::Text(pct(BPS_MAX.saturating_sub(x.bps + guild.unwrap_or(0)))));
            }
            r
        })
        .collect();
    let _ = galeed_ui::own::table::stacked_wide(ui, "referral.segments", &cols, &rows, true, false, "");
}

fn waiting(ui: &mut egui::Ui, s: &Shell, d: &Decl) {
    use galeed_ui::card::Show;
    let old = d.replaces.clone().unwrap_or_default();
    let from = any_decl(s, &old).map_or_else(|| d.broker.clone(), |(o, _)| o.broker);
    let line = s.line_on(d.chain);
    crate::window::desk::common::section(ui, t(Key::RefAwaitConsent), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::SetChain), Show::Text(&chain_word(s, d.chain)));
            let _ = fm.info(ui, t(Key::SetRegistry), Show::Copy(&shown(&line.registry)));
            let _ = fm.info(ui, t(Key::RefConsentFrom), Show::Copy(&shown(&from)));
            let _ = fm.info(ui, t(Key::RefOldId), Show::Copy(&old));
            let _ = fm.info(ui, t(Key::RefNewId), Show::Copy(&d.id));
        });
    });
}

fn chain_word(s: &Shell, on: u64) -> String {
    crate::own::chain_word(&s.data, &s.account().unwrap_or_default(), s.line_on(on).chain_id)
}

fn several_chains(on: impl Iterator<Item = u64>) -> bool {
    let mut seen: Vec<u64> = on.filter(|c| *c != 0).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len() > 1
}

fn cases_of<'a>(s: &'a Shell, d: &'a Decl) -> Option<Vec<&'a CaseRow>> {
    s.desk.referral.cases.as_ref()?.as_ref().ok().map(|cs| covered_by(cs, d).collect())
}

pub fn moved_rows(s: &Shell, d: &Decl) -> Vec<galeed_payout::law::Moved> {
    let mine = s.desk.referral.mine.as_ref().and_then(|m| m.as_ref().ok());
    let theirs = s.desk.referral.guilds.as_ref().and_then(|g| g.as_ref().ok()).into_iter().flatten().map(|(_, l)| l);
    let of = |i: &std::sync::Arc<rr::Issued>| i.publisher.declarations.iter().find(|x| x.id == d.id).map(|x| i.once_replaced(x, page_now(s)));
    mine.into_iter().chain(theirs).flat_map(|l| l.issued.iter()).find_map(of).unwrap_or_default()
}

fn effects(ui: &mut egui::Ui, s: &Shell, d: &Decl) {
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let old = d.replaces.clone().unwrap_or_default();
    let cases = s.desk.referral.cases.as_ref().and_then(|c| c.as_ref().ok());
    let at = |r: &galeed_payout::law::Running| Some((r.segment as u64, r.bps));
    let rows: Vec<Vec<Cell>> = moved_rows(s, d)
        .iter()
        .map(|x| {
            let kept = x.after.is_some();
            let n = cases.map_or_else(|| "\u{2014}".to_string(), |cs| cs.iter().filter(|c| !c.dues && c.declaration.eq_ignore_ascii_case(&old) && c.client.eq_ignore_ascii_case(&x.client)).count().to_string());
            vec![named_cell(&labels, &x.client), Cell::Text(segment_words(at(&x.before))), Cell::Text(segment_words(x.after.as_ref().and_then(at))), Cell::Pill(if kept { Tone::Ok } else { Tone::Bad }, t(if kept { Key::RefKeeps } else { Key::RefLoses }).to_string()), Cell::Text(n)]
        })
        .collect();
    let cols = [Col::new(t(Key::Address)), Col::new(t(Key::RefNowSegment)), Col::new(t(Key::RefUnderNew)), Col::pill(t(Key::ColState)), Col::new(t(Key::QualityColSeats))];
    crate::window::desk::common::section(ui, t(Key::RefClientsAfter), if rows.is_empty() { "" } else { t(Key::RefEstimate) }, |ui| galeed_ui::own::table::stacked_wide(ui, "referral.effects", &cols, &rows, true, false, t(Key::RefNoClients)));
}

fn form_from(s: &Shell, d: &Decl, now: u64) -> Form {
    let bare = |bps: u64| pct(bps).trim_end_matches('%').to_string();
    Form {
        broker: shown(&d.broker),
        own: !d.split,
        payout: if d.split { String::new() } else { shown(&d.payout) },
        guild_pct: d.guild.as_ref().map(|g| bare(g.bps)).unwrap_or_default(),
        payee: d.guild.as_ref().map(|g| shown(&g.payee)).unwrap_or_default(),
        from: day_of(s, d.from.max(now)),
        until: if d.until > now { day_of(s, d.until) } else { String::new() },
        segs: d.schedule.iter().map(|x| SegForm { days: x.days.map(|n| n.to_string()).unwrap_or_default(), pct: bare(x.bps) }).collect(),
        forever: d.schedule.last().is_some_and(|x| x.days.is_none()),
        md: d.note.clone(),
        ..Form::default()
    }
}

fn detail(ui: &mut egui::Ui, s: &mut Shell, d: &Decl, mine: bool, judge: bool) {
    use galeed_ui::card::Show;
    use galeed_ui::tokens::CARD_GAP;
    let now = page_now(s);
    let awaiting = d.status == rr::STATUS_AWAITING;
    let (tone, word) = status_words(&d.status, now, s.zone());
    galeed_ui::card::hero(ui, t(Key::RefDetailTitle), &fill2(Key::RefDetailSub, &crate::window::addrbook_own::book_name(s, &d.broker), &share_words(&d.schedule)), false, &[galeed_ui::card::HeroPill { words: word.clone(), tone, live: false }]);
    ui.add_space(CARD_GAP);
    if awaiting {
        waiting(ui, s, d);
        ui.add_space(CARD_GAP);
    }
    let code = if d.split { String::new() } else { code_words(s, d.chain, &d.payout) };
    let replace = crate::window::desk::common::section(ui, t(Key::RefDeclGroup), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if !awaiting {
                let _ = fm.info(ui, t(Key::RefId), Show::Copy(&d.id));
            }
            match &d.tx {
                Some(tx) => fm.info(ui, t(Key::SendTx), Show::Copy(tx)),
                None => fm.info(ui, t(Key::SendTx), Show::Text(&word)),
            };
            if let Some(at) = d.at {
                let _ = fm.info(ui, t(Key::RosterColIssued), Show::Text(&s.time_text(at)));
            }
            if !awaiting {
                let _ = fm.info(ui, t(Key::SetChain), Show::Text(&chain_word(s, d.chain)));
                if let Some(r) = &d.replaces {
                    let _ = fm.info(ui, t(Key::RefReplacesWas), Show::Copy(r));
                }
            }
            if let Some(b) = &d.replaced_by {
                let _ = fm.info(ui, t(Key::RefReplacedBy), Show::Copy(b));
            }
            crate::window::addrbook_own::party_line(ui, fm, s, t(Key::RefBroker), &d.broker);
            if let Some(g) = &d.guild {
                let _ = fm.info(ui, t(Key::RefGuildPayee), Show::Copy(&shown(&g.payee)));
            }
            let _ = fm.info(ui, t(Key::RefMethod), Show::Text(t(if d.split { Key::RefSplitWord } else { Key::RefOwn })));
            if !d.split {
                let _ = fm.info(ui, t(Key::RefPayout), Show::Copy(&shown(&d.payout)));
                let _ = fm.info(ui, t(Key::RefPayoutCode), Show::Text(&code));
            }
            let _ = fm.info(ui, t(Key::RefTerm), Show::Text(&term(s, d.from, d.until)));
            if !d.note.is_empty() {
                fm.info_words(ui, t(Key::RefNote), &d.note);
            }
        });
        let stands = !awaiting && d.status != rr::STATUS_NOT_STANDING;
        let can_replace = mine && stands && d.block != 0 && d.replaced_by.is_none() && d.status != "sent" && company_line(s).is_none();
        can_replace && keys_with(ui, "", &[(Role::Secondary, t(Key::RefReplace))], &[]).is_some()
    });
    if replace {
        s.desk.referral.form = form_from(s, d, now);
        s.desk.referral.replacing = Some(d.id.clone());
        s.desk.referral.replacing_on = d.chain;
        s.desk.referral.touched = false;
        s.back();
        return;
    }
    ui.add_space(CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::RefShare), "", |ui| seg_table(ui, d));
    ui.add_space(CARD_GAP);
    if awaiting {
        effects(ui, s, d);
        ui.add_space(CARD_GAP);
    }
    client_group(ui, s, d, mine, now);
    if !awaiting {
        ui.add_space(CARD_GAP);
        if let Some(c) = clients_table(ui, s, d, now) {
            s.push(crate::desk_nav::Frame::ReferralClient(format!("{}/{}", d.id, c.id)));
            return;
        }
        ui.add_space(CARD_GAP);
        covered_cases(ui, s, d, !judge);
    }
    card(ui.ctx(), s);
}

fn counted(title: Key, n: usize) -> String {
    if n == 0 { t(title).to_string() } else { format!("{} {n}", t(title)) }
}

fn client_state(s: &Shell, c: &ClientRow, now: u64) -> (Tone, String) {
    if c.status == "ended" { (Tone::Grey, t(Key::RefExpired).to_string()) } else { status_words(&c.status, now, s.zone()) }
}

fn client_until(s: &Shell, c: &ClientRow) -> String {
    let placed = c.at.is_some() && c.status != rr::STATUS_NOT_STANDING;
    if placed { c.until.map_or_else(|| t(Key::RefNoEnd).to_string(), |u| day_of(s, u)) } else { String::new() }
}

pub fn noted_rows(s: &Shell, d: &Decl, c: &ClientRow) -> Vec<(u64, Result<crate::align::Noted, String>)> {
    let mine = s.desk.referral.mine.as_ref().and_then(|m| m.as_ref().ok());
    let theirs = s.desk.referral.guilds.as_ref().and_then(|g| g.as_ref().ok()).into_iter().flatten().map(|(_, l)| l);
    let holds = |l: &&crate::deskcore::referral::Listing| l.decls.iter().any(|x| x.id.eq_ignore_ascii_case(&d.id));
    let own = mine.filter(holds);
    let Some(listing) = own.or_else(|| theirs.into_iter().find(holds)) else { return Vec::new() };
    let all: Vec<&rr::Issued> = listing.issued.iter().map(std::sync::Arc::as_ref).collect();
    let read = crate::align::noted_on(&all, &d.id, &c.id).into_iter().map(|x| (x.chain, Ok(x)));
    let unread = own.is_some().then(|| s.desk.referral.mine_unread.iter().map(|(c, why)| (*c, Err(why.clone())))).into_iter().flatten();
    read.chain(unread).collect()
}

fn client_detail(ui: &mut egui::Ui, s: &mut Shell, d: &Decl, c: &ClientRow) {
    use galeed_ui::card::Show;
    use galeed_ui::tokens::CARD_GAP;
    let now = page_now(s);
    let (tone, word) = client_state(s, c, now);
    galeed_ui::card::hero(ui, &crate::window::addrbook_own::book_name(s, &c.addr), "", false, &[galeed_ui::card::HeroPill { words: word, tone, live: false }]);
    ui.add_space(CARD_GAP);
    let until = client_until(s, c);
    crate::window::desk::common::section(ui, t(Key::RefColClients), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::Address), Show::Copy(&shown(&c.addr)));
            if !until.is_empty() {
                let _ = fm.info(ui, t(Key::RefNowSegment), Show::Text(&segment_words(c.segment)));
                let _ = fm.info(ui, t(Key::RefColUntil), Show::Text(&until));
            }
            let _ = fm.info(ui, t(Key::RefId), Show::Copy(&d.id));
        });
    });
    for (chain, got) in noted_rows(s, d, c) {
        ui.add_space(CARD_GAP);
        let block = got.as_ref().ok().and_then(|x| x.block).map(|b| b.to_string());
        let at = got.as_ref().ok().and_then(|x| x.at).map(|a| s.time_text(a));
        crate::window::desk::common::section(ui, &chain_word(s, chain), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                match (&got, &block) {
                    (Err(why), _) => drop(fm.info(ui, t(Key::SendTx), Show::Text(&crate::lang::with_detail(t(Key::SetNotRead), super::refusal_sentence(&crate::actions::Refusal::named(why.clone())))))),
                    (Ok(_), None) => drop(fm.info(ui, t(Key::SendTx), Show::Text(t(Key::U3AuUnanchored)))),
                    (Ok(x), Some(b)) => {
                        let _ = match &x.tx {
                            Some(tx) => fm.info(ui, t(Key::SendTx), Show::Copy(tx)),
                            None => fm.info(ui, t(Key::SendTx), Show::Text(t(Key::SetNotRead))),
                        };
                        let _ = fm.info(ui, t(Key::VerdictBlock), Show::Text(b));
                        let _ = fm.info(ui, t(Key::RefColAdded), Show::Text(at.as_deref().unwrap_or_default()));
                    }
                }
            });
        });
    }
}

fn clients_table<'a>(ui: &mut egui::Ui, s: &Shell, d: &'a Decl, now: u64) -> Option<&'a ClientRow> {
    let hit = crate::window::desk::common::section(ui, &counted(Key::RefColClients, d.clients.len()), "", |ui| {
        let cols = [Col::new(t(Key::Address)), Col::new(t(Key::RefColAdded)), Col::new(t(Key::RefNowSegment)), Col::new(t(Key::RefColUntil)), Col::pill(t(Key::ColState)), Col::new(t(Key::QualityColSeats))];
        let cases = cases_of(s, d);
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let rows: Vec<Vec<Cell>> = d
            .clients
            .iter()
            .map(|c| {
                let (tone, word) = client_state(s, c, now);
                let n_cases = cases.as_ref().map_or_else(|| "\u{2014}".to_string(), |cs| cs.iter().filter(|x| x.client.eq_ignore_ascii_case(&c.addr)).count().to_string());
                let placed = c.at.is_some() && c.status != rr::STATUS_NOT_STANDING;
                let until = client_until(s, c);
                vec![named_cell(&labels, &c.addr), Cell::Mono(c.at.map(|a| s.time_text(a)).unwrap_or_default()), Cell::Text(if placed { segment_words(c.segment) } else { String::new() }), Cell::Mono(until), Cell::Pill(tone, word), Cell::Text(n_cases), Cell::Empty]
            })
            .collect();
        galeed_ui::own::table::stacked_wide(ui, "referral.clients", &cols, &rows, true, true, t(Key::RefNoClients))
    });
    hit.and_then(|i| d.clients.get(i))
}

fn covered_cases(ui: &mut egui::Ui, s: &Shell, d: &Decl, with_judge: bool) {
    let got = s.desk.referral.cases.clone();
    let rows: Vec<CaseRow> = cases_of(s, d).unwrap_or_default().into_iter().cloned().collect();
    crate::window::desk::common::section(ui, &counted(Key::RefCoveredGroup, rows.len()), "", |ui| {
        cases_unread(ui, s);
        cases_table(ui, s, "referral.cases", &rows, with_judge, false, &empty_words(got.as_ref(), Key::CasesTableNone));
    });
}

pub fn cases_unread(ui: &mut egui::Ui, s: &Shell) {
    unread_on(ui, s, &s.desk.referral.cases_unread);
}

fn unread_on(ui: &mut egui::Ui, s: &Shell, on: &[(u64, String)]) {
    let acct = s.account().unwrap_or_default();
    for (c, why) in on {
        galeed_ui::states::hint(ui, &crate::lang_own::fill_named(Key::CasesChainOff, &[&crate::own::chain_word(&s.data, &acct, *c), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))], &[0]));
    }
}

pub fn cases_table(ui: &mut egui::Ui, s: &Shell, id: &str, rows: &[CaseRow], with_judge: bool, dues: bool, empty: &str) {
    let several = |c: &CaseRow| rows.iter().filter(|o| o.chain == c.chain && o.contract.eq_ignore_ascii_case(&c.contract)).count() > 1;
    let nets = several_chains(rows.iter().map(|c| c.chain));
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let columns = |c: Option<&CaseRow>| -> Vec<(Col<'static>, Cell, bool)> {
        let on = c.map_or(0, |c| if c.chain == 0 { s.case_chain(&c.case, &c.contract) } else { c.chain });
        let cell = |f: &dyn Fn(&CaseRow) -> Cell| c.map_or(Cell::Empty, f);
        let judge = (Col::new(t(Key::IdSeatAuthor)), cell(&|c| named_cell(&labels, &c.judge)), false);
        let mut out = vec![(Col::pill(t(Key::RefColVerdict)), cell(&verdict_cell), false)];
        if dues {
            out.push(judge.clone());
        }
        if nets {
            out.push((Col::new(t(Key::SetChain)), cell(&|c| Cell::Text(chain_word(s, c.chain))), false));
        }
        let case = |c: &CaseRow| if several(c) { Cell::Two(short(&c.contract), format!("{}{DOT}{}", crate::window::desk::rail::short(&c.case), c.seat)) } else { Cell::Text(short(&c.contract)) };
        out.push((Col::new(t(Key::ColCase)), cell(&case), false));
        if with_judge && !dues {
            out.push(judge);
        }
        if !dues {
            out.push((Col::new(t(Key::RefColClients)), cell(&|c| named_cell(&labels, &c.client)), false));
        }
        out.push((Col::new(t(Key::GcasesSeatedAt)), cell(&|c| day_time_cell(s, c.at)), false));
        if !dues {
            out.push((Col::new(t(Key::RefUsedSegment)), cell(&|c| Cell::Text(segment_words(c.segment.zip(c.bps)))), true));
        }
        out.push((Col::new(t(Key::RefColFees)), cell(&|c| Cell::Text(money_or_unread(s, on, &c.token, c.credited))), true));
        out.push((Col::new(t(if dues { Key::DuesColDue } else { Key::RefColBrokerDue })), cell(&|c| Cell::Text(money_or_unread(s, on, &c.token, c.due))), false));
        out
    };
    let part = |inside: bool, c: Option<&CaseRow>| columns(c).into_iter().filter(move |(_, _, folds)| *folds == inside);
    let cols: Vec<Col> = columns(None).into_iter().map(|(h, _, _)| h).collect();
    let table: Vec<Vec<Cell>> = rows.iter().map(|c| columns(Some(c)).into_iter().map(|(_, x, _)| x).collect()).collect();
    if !galeed_ui::own::table::overflows(ui, &cols, &table) {
        galeed_ui::own::table::stacked_wide(ui, id, &cols, &table, true, false, empty);
        return;
    }
    let cols: Vec<Col> = part(false, None).map(|(h, _, _)| h).collect();
    let table: Vec<Vec<Cell>> = rows.iter().map(|c| part(false, Some(c)).map(|(_, x, _)| x).collect()).collect();
    let slot = egui::Id::new(("cases-open", id));
    let key = |c: &CaseRow| (c.chain, c.contract.to_ascii_lowercase(), c.case.clone(), c.seat);
    let was = ui.data(|d| d.get_temp::<(u64, String, String, u64)>(slot));
    let open = was.and_then(|k| rows.iter().position(|c| key(c) == k));
    let hit = galeed_ui::own::table::unfolding(ui, id, &cols, &table, empty, open, |ui, i| {
        let inner: Vec<(&str, galeed_ui::kv::Val)> = rows.get(i).map(|c| part(true, Some(c)).map(|(h, x, _)| (h.title, galeed_ui::kv::Val::text(match x {
            Cell::Text(w) => w,
            _ => String::new(),
        }))).collect()).unwrap_or_default();
        ui.spacing_mut().item_spacing.y = galeed_ui::tokens::KV_ROW_GAP;
        crate::window::desk::kv(ui, &inner);
    });
    if let Some(i) = hit {
        ui.data_mut(|d| match rows.get(i).filter(|_| open != Some(i)) {
            Some(c) => drop(d.insert_temp(slot, key(c))),
            None => d.remove::<(u64, String, String, u64)>(slot),
        });
    }
}

fn verdict_cell(c: &CaseRow) -> Cell {
    let (tone, word) = verdict_words(&c.verdict);
    if c.verdict.is_empty() || c.verdict == Verdict::Undetermined.word() || !c.why.is_empty() { Cell::Two(word.to_string(), why_words(&c.why)) } else { Cell::Pill(tone, word.to_string()) }
}

fn no_clients_because(s: &Shell, d: &Decl, mine: bool, now: u64) -> Option<String> {
    let word = |k: Key| Some(t(k).to_string());
    if !mine {
        word(Key::RefGuildOnly)
    } else if let Some(line) = company_line(s) {
        Some(line)
    } else if d.replaced_by.is_some() {
        word(Key::RefReplacedNoAdd)
    } else if d.status == rr::STATUS_AWAITING {
        word(Key::RefAfterStand)
    } else if d.status == rr::STATUS_NOT_STANDING {
        word(Key::RefNeverStood)
    } else if d.block == 0 || d.status == "sent" {
        word(Key::RefAfterChain)
    } else if now < d.from {
        Some(fill1(Key::RefStartsOn, &day_of(s, d.from)))
    } else if now > d.until {
        word(Key::RefTermOver)
    } else {
        None
    }
}

fn client_group(ui: &mut egui::Ui, s: &mut Shell, d: &Decl, mine: bool, now: u64) {
    let zone = s.zone();
    let closed = no_clients_because(s, d, mine, now);
    let days: Option<u64> = d.schedule.iter().map(|x| x.days).sum();
    let pressed = crate::window::desk::common::section(ui, t(Key::RefAddClient), "", |ui| {
        if let Some(line) = &closed {
            galeed_ui::paint::text(ui, line, galeed_ui::tokens::Type::Body, c(C::Ink2));
            return false;
        }
        let today = crate::clock::today(zone, now.max(1));
        let p = &mut s.desk.referral;
        let says: Say = case_address_says(&p.client).err().filter(|_| !p.client.trim().is_empty() || p.client_touched).and_then(bad);
        galeed_ui::card::form(ui, |ui, fm| {
            box_row(fm, ui, t(Key::RefClientAddr), &mut p.client, "0x…", true, &says, p.client_touched, None);
            let Some(days) = days else { return };
            let least = crate::clock::day_of(zone, now.saturating_add(days.saturating_mul(doc::DAY)));
            let chosen = galeed_ui::datepick::parse(&p.client_until).map(|u| crate::clock::block_words(u, today.0));
            form_row(fm, ui, &optional(Key::RefExtend), |ui, room, _| {
                let r = egui::Rect::from_min_size(egui::pos2(room.right() - BLK.x, room.top()), BLK);
                let resp = block(ui, "referral.client", 0, r, face_of(chosen.as_ref()));
                let before = crate::clock::day_first(zone, least).and_then(|x| x.checked_sub(1)).map(|x| crate::clock::day_of(zone, x));
                with_words(zone, t(Key::RefEarliest), |w, _| {
                    galeed_ui::datepick::hang(ui, &galeed_ui::datepick::block_salt("referral.client", 0), &resp, &mut p.client_until, before, least, w);
                });
                BLK.y
            });
        });
        let say = left_words(p.client_touched, usize::from(p.client.trim().is_empty()));
        if keys_with(ui, &say, &[(Role::Guide, t(Key::RefAddClient))], &[]).is_none() {
            return false;
        }
        p.client_touched = true;
        case_address_says(&p.client).is_ok()
    });
    if pressed {
        let until = days.and_then(|_| galeed_ui::datepick::parse(&s.desk.referral.client_until)).and_then(|u| crate::clock::day_last(zone, u));
        let ask = ClientAsk { declaration: d.id.clone(), client: s.desk.referral.client.trim().to_string(), until };
        open_card_on(s, d.chain, Draft::Client(ask));
    }
}

fn verify_card(ui: &mut egui::Ui, s: &mut Shell) {
    let (mut issuer, mut deployment) = (s.desk.referral.issuer.clone(), s.desk.referral.deployment.clone());
    let pressed_once = s.desk.referral.verified.is_some();
    let answered = s.desk.referral.verified.as_ref().filter(|v| v.issuer == issuer && v.deployment == deployment).map(|v| concluded(s, &v.got));
    let (ia, da) = (issuer_says(&issuer, &home_set(s)), case_address_says(&deployment));
    let said = |r: &Result<String, &'static str>, v: &str| r.as_ref().err().filter(|_| pressed_once || !v.trim().is_empty()).and_then(|w| bad(w));
    let (si, sd) = (said(&ia, &issuer), said(&da, &deployment));
    crate::window::desk::common::section(ui, t(Key::DoorCheck), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            box_row(fm, ui, t(Key::RefIssuer), &mut issuer, t(Key::RefIssuerHint), true, &si, pressed_once, None);
            box_row(fm, ui, t(Key::RefCaseAddr), &mut deployment, t(Key::RefCaseHint), true, &sd, pressed_once, None);
            let Some(x) = answered.as_ref().filter(|x| !x.word.is_empty()) else { return };
            match x.tone {
                Some(tone) => form_row(fm, ui, t(Key::ReviewConclusion), |ui, room, _| {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
                    let _ = galeed_ui::mark::pill(&mut child, &x.word, tone);
                    galeed_ui::tokens::INPUT_H
                }),
                None => ro_row(fm, ui, t(Key::ReviewConclusion), &x.word),
            }
            for (k, v) in &x.rows {
                ro_row(fm, ui, k, v);
            }
        });
    });
    s.desk.referral.issuer = issuer.clone();
    s.desk.referral.deployment = deployment.clone();
    let say = left_words(pressed_once, usize::from(issuer.trim().is_empty()) + usize::from(deployment.trim().is_empty()));
    if keys_with(ui, &say, &[(Role::Secondary, t(Key::DoorCheck))], &[]).is_some() {
        verify_now(s);
    }
}

pub fn verify_now(s: &mut Shell) {
    match (issuer_says(&s.desk.referral.issuer, &home_set(s)), case_address_says(&s.desk.referral.deployment)) {
        (Ok(_), Ok(d)) => read_verify(s, s.desk.referral.issuer.trim().to_string(), d),
        _ => s.desk.referral.verified = Some(Verified { issuer: s.desk.referral.issuer.clone(), deployment: s.desk.referral.deployment.clone(), got: Err(String::new()) }),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Concluded {
    pub tone: Option<Tone>,
    pub word: String,
    pub rows: Vec<(String, String)>,
}

fn shares_of(v: Option<&Value>) -> Option<Vec<(String, u64)>> {
    v?.as_arr()?.iter().map(|r| Some((text_of(r, m::PAYEE), r.get(m::BPS)?.as_int()?))).collect()
}

fn terms_words(seat: &Seat, dues: bool) -> Option<String> {
    let goes = seat.0.get(n::K_DESTINATIONS).and_then(Value::as_arr)?;
    let registered = shares_of(seat.0.get(n::K_REGISTERED_TERMS));
    if !goes.iter().any(|g| g.get(n::K_SPLIT).is_some()) {
        return Some(t(Key::RefOnlyAddr).to_string());
    }
    let parts = |rows: &[(String, u64)]| {
        let first = rows.first().map(|r| r.1).unwrap_or(0);
        if dues { format!("{}{DOT}{}", fill1(Key::RefGuildGets, &pct(first)), fill1(Key::RefJudgeGets, &pct(BPS_MAX.saturating_sub(first)))) } else { parts_words(first, rows.get(1).map(|r| r.1)) }
    };
    let rows = registered?;
    if rows.is_empty() {
        return Some(t(Key::RefTermsOff).to_string());
    }
    let same = goes.iter().filter_map(|g| shares_of(g.get(n::K_SPLIT))).any(|g| g == rows);
    Some(format!("{}{DOT}{}", t(if same { Key::RefTermsMatch } else { Key::RefTermsDiffer }), parts(&rows)))
}

struct Seat<'a>(&'a Value);

fn thousands(n: u64) -> String {
    let d = n.to_string();
    d.bytes().enumerate().fold(String::new(), |mut out, (i, b)| {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(char::from(b));
        out
    })
}

fn asked_chain(v: &Value) -> u64 {
    v.get(n::K_ASKED).and_then(|a| a.get(n::K_CHAIN)).and_then(Value::as_int).unwrap_or(0)
}

fn read_from(v: &Value) -> Vec<(String, String)> {
    let Some(asked) = v.get(n::K_ASKED) else { return Vec::new() };
    let at = |k: &str| short(&text_of(asked, k));
    let block = asked.get(n::K_BLOCK).and_then(Value::as_int).map(thousands).unwrap_or_default();
    vec![(t(Key::RefReadFrom).to_string(), crate::lang::fill3(Key::RefReadFromIs, &at(n::K_REGISTRY), &at(n::K_BOOK), &block))]
}

fn unread_words(why: &str) -> String {
    let item = crate::publish::payout::unread_of(why).map(|(item, _)| item).and_then(crate::lang::payout_item);
    item.map_or_else(|| why_words(why), |k| t(k).to_string())
}

pub fn concluded(s: &Shell, r: &Result<Value, String>) -> Concluded {
    let v = match r {
        Err(why) if why.is_empty() => return Concluded::default(),
        Err(why) => return Concluded { word: super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), ..Concluded::default() },
        Ok(v) => v,
    };
    let head = text_of(v, n::K_VERDICT);
    let (tone, word) = verdict_words(&head);
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut put = |k: Key, v: String| rows.push((t(k).to_string(), v));
    let seats: Vec<Value> = v.get(n::K_SEATS).and_then(Value::as_arr).cloned().unwrap_or_default();
    if seats.len() > 1 {
        let kinds = Verdict::WORST_FIRST.iter().map(|v| v.word()).chain([""]);
        let counts: Vec<String> = kinds.map(|w| (w, seats.iter().filter(|x| text_of(x, n::K_VERDICT) == w).count())).filter(|(_, k)| *k > 0).map(|(w, k)| format!("{} {k}", verdict_words(w).1)).collect();
        put(Key::QualityColSeats, fill2(Key::RefSeatsOf, &seats.len().to_string(), &counts.join(DOT)));
    }
    let seat = seats.iter().find(|x| text_of(x, n::K_VERDICT) == head).or_else(|| seats.first());
    match seat {
        Some(seat) => seat_rows(s, v, seat, &mut put),
        None => match v.get(n::K_UNREAD) {
            Some(_) => put(Key::RefReadFailed, unread_words(&why_of(v))),
            None => put(Key::U3NoEstimateWhy, t(Key::RefOutNone).to_string()),
        },
    }
    let acct = s.account().unwrap_or_default();
    for x in v.get(n::K_APART).and_then(Value::as_arr).into_iter().flatten() {
        let on = crate::own::chain_word(&s.data, &acct, x.get(n::K_CHAIN).and_then(Value::as_int).unwrap_or(0));
        rows.push((fill1(Key::RefApart, &on), format!("{}{DOT}{}", short(&text_of(x, n::K_UNDER)), verdict_words(&text_of(x, n::K_VERDICT)).1)));
    }
    if home_set(s).len() > 1 && asked_chain(v) != 0 {
        rows.push((t(Key::SetChain).to_string(), chain_word(s, asked_chain(v))));
    }
    rows.extend(read_from(v));
    Concluded { tone: Some(tone), word: word.to_string(), rows }
}

fn seat_rows(s: &Shell, v: &Value, seat: &Value, put: &mut dyn FnMut(Key, String)) {
    let why = why_of(seat);
    if seat.get(n::K_UNREAD).is_some() {
        put(Key::RefReadFailed, unread_words(&why));
        return;
    }
    if !why.is_empty() {
        put(Key::U3NoEstimateWhy, why_words(&why));
    }
    if seat.get(n::K_COVER).is_none() {
        put(Key::U3NoEstimateWhy, t(Key::RefOutNone).to_string());
        return;
    }
    let dues = cover_text(seat, m::ACT) == n::K_DUES;
    let bps = cover_int(seat, m::BPS).unwrap_or(0);
    if dues {
        put(Key::RefDuesDecl, format!("{}{DOT}{}", crate::window::desk::rail::short(&cover_text(seat, m::DECLARATION)), pct(bps)));
    } else {
        put(Key::RefBasis, crate::window::desk::rail::short(&cover_text(seat, n::K_IN_FORCE)));
        put(Key::RefClientAddr, short(&text_of(seat, m::CLIENT)));
        put(Key::RefUsedSegment, segment_words(cover_int(seat, n::K_SEGMENT).map(|i| (i, bps))));
    }
    let reg = text_of(seat, n::K_REGISTERED);
    let registered = galeed_cli::v3::already_registered(&reg);
    put(Key::RefActualPayout, if registered { short(&reg) } else { t(Key::WalletPayoutNo).to_string() });
    if let Some(w) = terms_words(&Seat(seat), dues).filter(|_| registered) {
        put(Key::RefTerms, w);
    }
    let big = |k: &str| seat.get(k).and_then(Value::as_str).and_then(|x| x.parse::<u128>().ok());
    let token = text_of(seat, n::K_TOKEN);
    put(Key::RefColFees, fill2(if dues { Key::RefFeesDues } else { Key::RefFeesDue }, &money_or_unread(s, asked_chain(v), &token, big(n::K_CREDITED)), &money_or_unread(s, asked_chain(v), &token, big(n::K_DUE))));
    let under = text_of(seat, n::K_UNDER);
    if under.is_empty() {
        return;
    }
    put(Key::RefRoster, t(match seat.get(n::K_ON_ROSTER) {
        Some(Value::Bool(true)) => Key::RefListed,
        Some(Value::Bool(false)) => Key::RefUnlisted,
        _ => Key::RefNoRoster,
    }).to_string());
    let first = v.get(n::K_ASKED).map(|a| text_of(a, n::K_FIRST)).unwrap_or_default();
    put(Key::RefAsked, if under.eq_ignore_ascii_case(&first) { fill1(Key::RefFirstKey, &short(&under)) } else { short(&under) });
}

pub fn open_card(s: &mut Shell, d: Draft) {
    open_card_on(s, 0, d);
}

pub fn open_card_on(s: &mut Shell, on: u64, d: Draft) {
    s.desk.referral.ask_on = on;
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
        Some(Err(_)) => t(Key::RosterGasUnread).to_string(),
    }
}

fn segment_rows(rows: &mut Vec<(String, String)>, schedule: &[Segment], split: bool, guild: Option<u64>) {
    for (i, (x, span)) in schedule.iter().zip(spans(schedule)).enumerate() {
        let parts = if split { parts_words(x.bps, guild) } else { fill1(Key::RefBrokerGets, &pct(x.bps)) };
        rows.push((fill1(Key::RefSegment, &(i + 1).to_string()), format!("{parts}\n{span}")));
    }
}

const LISTED: usize = 3;

fn moved_card(rows: &mut Vec<(String, String)>, moved: &[galeed_payout::law::Moved]) {
    let lost: Vec<String> = moved.iter().filter(|m| m.after.is_none()).map(|m| short(&m.client)).collect();
    rows.push((t(Key::RefKeepRow).to_string(), fill1(Key::RefInAll, &(moved.len() - lost.len()).to_string())));
    if !lost.is_empty() {
        let mut names = lost.iter().take(LISTED).cloned().collect::<Vec<_>>().join(DOT);
        if lost.len() > LISTED {
            names.push_str(" \u{2026}");
        }
        rows.push((t(Key::RefLoseRow).to_string(), format!("{names}\n{}", fill1(Key::RefLoseSays, &lost.len().to_string()))));
    }
}

fn earlier_words(notes: &[galeed_payout::law::Running], client: &str) -> Option<String> {
    let same: Vec<&galeed_payout::law::Running> = notes.iter().filter(|r| r.client.eq_ignore_ascii_case(client)).collect();
    let mut others: Vec<&str> = notes.iter().filter(|r| !r.client.eq_ignore_ascii_case(client)).map(|r| r.client.as_str()).collect();
    others.sort_unstable();
    others.dedup();
    let mut out: Vec<String> = Vec::new();
    if let Some(first) = same.first() {
        out.push(crate::window::desk::rail::short(&first.note));
        out.push(fill1(Key::RefEarlierSame, &short(&first.broker)));
    } else if !others.is_empty() {
        out.push(fill1(Key::RefInAll, &others.len().to_string()));
    }
    if !others.is_empty() {
        out.push(fill1(Key::RefEarlierOthers, &others.len().to_string()));
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

fn note_words(md: &str) -> String {
    match crate::amanah::char_count(md) {
        0 => t(Key::Nothing).to_string(),
        n => fill1(Key::StudioTextChars, &n.to_string()),
    }
}

fn dues_parts(bps: u64) -> String {
    format!("{}{DOT}{}", fill1(Key::RefGuildGets, &pct(bps)), fill1(Key::RefJudgeGets, &pct(BPS_MAX.saturating_sub(bps))))
}

struct Asked {
    title: Key,
    go: Key,
    note: String,
    rows: Vec<(String, String)>,
}

fn declaration_asked(s: &mut Shell, a: &DeclarationAsk, moved: &[galeed_payout::law::Moved], judge: bool) -> Asked {
    let mut rows: Vec<(String, String)> = vec![(t(Key::SetChain).to_string(), chain_word(s, s.desk.referral.ask_on))];
    let mut put = |k: Key, v: String| rows.push((t(k).to_string(), v));
    if let Some(r) = &a.replaces {
        put(Key::RefReplaced, crate::window::desk::rail::short(r));
    }
    put(Key::RefBroker, format!("{}\n{}", shown(&a.broker), t(Key::RefBrokerSends)));
    put(Key::RefTerm, term(s, a.from.unwrap_or(0), a.until.unwrap_or(0)));
    put(Key::RefMethod, t(if a.split { Key::RefSplitWord } else { Key::RefOwn }).to_string());
    let guild = a.guild_share.as_ref().and_then(|g| g.1);
    if !a.split {
        let code = code_words(s, s.desk.referral.ask_on, &a.payout);
        put(Key::RefPayout, format!("{}\n{code}", shown(&a.payout)));
    } else if let Some((payee, _)) = &a.guild_share {
        put(Key::RefGuildPayee, shown(payee));
    }
    segment_rows(&mut rows, &a.schedule, a.split, guild);
    if a.replaces.is_some() {
        moved_card(&mut rows, moved);
    }
    if let (true, Some(Ok(v))) = (judge, version_now(s)) {
        rows.push((t(Key::RefCovenant).to_string(), fill2(Key::RefCovenantIs, &v.seq.to_string(), &crate::window::desk::rail::short(&v.entry_id))));
    }
    rows.push((t(Key::RefNote).to_string(), note_words(&a.note_md)));
    let mut note: Vec<&str> = if a.replaces.is_some() { vec![t(Key::RefReplaceSays), t(Key::RefEstimate)] } else { vec![t(if a.split { Key::RefSaysPublic } else { Key::RefSaysOwn })] };
    if a.schedule.last().is_some_and(|x| x.days.is_none()) {
        note.push(t(Key::RefSaysForever));
    }
    if !judge {
        note.push(t(Key::RefSaysMembers));
    }
    let replacing = a.replaces.is_some();
    Asked { title: if replacing { Key::RefCardReplace } else { Key::RefCardPublish }, go: if replacing { Key::RefReplace } else { Key::RefPublish }, note: note.join("\n"), rows }
}

fn stands_on(s: &Shell, id: &str) -> Vec<u64> {
    let at = s.line_on(s.desk.referral.ask_on).chain_id;
    let all = s.desk.referral.mine.iter().flatten().flat_map(|l| l.decls.iter()).filter(|d| d.replaced_by.is_none() && d.replaces.is_none() && d.status == rr::STATUS_LIVE);
    let terms = |d: &Decl| Decl { broker: d.broker.clone(), schedule: d.schedule.clone(), payout: d.payout.clone(), split: d.split, guild: d.guild.clone(), from: d.from, until: d.until, ..Decl::default() };
    let Some(mine) = all.clone().find(|d| d.id.eq_ignore_ascii_case(id)).map(terms) else { return vec![at] };
    let set: Vec<u64> = home_set(s).into_iter().filter(|c| all.clone().any(|d| d.chain == *c && terms(d) == mine)).collect();
    if set.first() == Some(&s.line_first().chain_id) { set } else { vec![at] }
}

fn client_asked(s: &Shell, a: &ClientAsk, notes: &[galeed_payout::law::Running], judge: bool) -> Asked {
    let mut rows: Vec<(String, String)> = vec![(t(Key::SetChain).to_string(), s.chain_words(&stands_on(s, &a.declaration)))];
    let mut put = |k: Key, v: String| rows.push((t(k).to_string(), v));
    let here = match cases_here(s, &a.client) {
        Some(0) => String::new(),
        Some(k) => fill1(Key::RefCasesHere, &k.to_string()),
        None => t(Key::RefCasesUnread).to_string(),
    };
    put(Key::RefClientAddr, format!("{}\n{here}", shown(&a.client)));
    let decl = any_decl(s, &a.declaration).map(|(x, _)| x);
    if let Some(d) = &decl {
        put(Key::RefBelongs, format!("{}\n{}", crate::window::desk::rail::short(&d.id), fill2(Key::RefDetailSub, &short(&d.broker), &share_words(&d.schedule))));
    }
    if let Some(u) = a.until {
        put(Key::RefExtend, day_of(s, u));
    }
    if let Some(w) = earlier_words(notes, &a.client) {
        put(Key::RefEarlierRow, w);
    }
    if let Some(d) = &decl {
        segment_rows(&mut rows, &d.schedule, d.split, d.guild.as_ref().map(|g| g.bps));
    }
    Asked { title: Key::RefAddClient, go: Key::RefAddClient, note: t(if judge { Key::RefClientSaysJudge } else { Key::RefClientSaysGuild }).to_string(), rows }
}

fn dues_asked(s: &mut Shell, a: &DuesAsk) -> Asked {
    let mut rows: Vec<(String, String)> = vec![(t(Key::SetChain).to_string(), chain_word(s, s.desk.referral.ask_on))];
    let current = current_dues(s);
    let (split, payee, bps) = if a.stop { current.as_ref().map(|c| (c.split, c.payout.clone(), c.bps)).unwrap_or_default() } else { (a.split, a.payout.clone(), a.dues_bps.unwrap_or(0)) };
    let code = if split { String::new() } else { code_words(s, 0, &payee) };
    let mut put = |k: Key, v: String| rows.push((t(k).to_string(), v));
    if let Some(c) = current.as_ref().filter(|c| a.stop || c.status == "live") {
        put(Key::DuesCurrent, format!("{}\n{}", crate::window::desk::rail::short(&c.id), pct(c.bps)));
    }
    put(Key::RefMethod, t(if split { Key::RefSplitWord } else { Key::RefOwn }).to_string());
    put(if split { Key::RefGuildPayee } else { Key::RefPayout }, format!("{}\n{code}", shown(&payee)));
    put(Key::DuesRate, dues_parts(bps));
    if a.stop {
        return Asked { title: Key::DuesCardStop, go: Key::DuesStop, note: t(Key::DuesStopSays).to_string(), rows };
    }
    put(Key::DuesTerm, term(s, a.from.unwrap_or(0), a.until.unwrap_or(0)));
    put(Key::RefNote, note_words(&a.note_md));
    let mut note = vec![t(Key::DuesPublishSays).to_string(), t(Key::RefSaysMembers).to_string()];
    let now = s.chain_now.secs().max(super::now());
    if let Some(from) = a.from.filter(|f| *f > now && current.as_ref().is_some_and(|c| c.status == rr::STATUS_LIVE)) {
        note.insert(0, fill1(Key::DuesGapSays, &day_of(s, from)));
    }
    Asked { title: Key::DuesCardPublish, go: Key::RefPublish, note: note.join("\n"), rows }
}

pub fn card(ctx: &egui::Context, s: &mut Shell) {
    let Some(d) = s.desk.referral.ask.clone() else { return };
    let figures = s.desk.referral.figures.clone();
    let judge = s.seat == crate::state::SEATS[0];
    let known = figures.as_ref().and_then(|f| f.as_ref().ok()).cloned().unwrap_or_default();
    let mut asked = match &d {
        Draft::Declaration(a) => declaration_asked(s, a, &known.moved, judge),
        Draft::Client(a) => client_asked(s, a, &known.notes, judge),
        Draft::Dues(a) => dues_asked(s, a),
    };
    asked.rows.push((t(Key::RefFeeEst).to_string(), fee_words(&figures, s.line_on(s.desk.referral.ask_on).chain_id)));
    let stopped = figures.as_ref().and_then(|f| f.as_ref().err()).map(|why| crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone())));
    let note = stopped.as_deref().map_or((asked.note.as_str(), false), |w| (w, true));
    let ready = !s.worker.busy() && matches!(figures, Some(Ok(_)));
    let c = crate::window::desk::sheets::Confirm { id: "referral.card", title: t(asked.title), rows: &asked.rows, note: Some(note), ack: Some(t(Key::RefAck)), cancel: t(Key::CfBack), go: t(asked.go), enabled: ready, aligned: true, ..Default::default() };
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
    let first = s.line_first().chain_id;
    s.desk.referral.mine.as_ref()?.as_ref().ok()?.dues.iter().find(|d| d.current && (d.chain == first || d.chain == 0)).cloned()
}

pub fn press_now(ctx: &egui::Context, s: &mut Shell, d: Draft) {
    s.desk.referral.ask = None;
    press(ctx, s, d);
}

fn press(ctx: &egui::Context, s: &mut Shell, d: Draft) {
    let (Some(addr), wire) = (s.account(), s.line_on(s.desk.referral.ask_on)) else { return };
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
