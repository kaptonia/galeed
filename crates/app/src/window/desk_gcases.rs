use crate::gcases::{self, Tab, Track};
use crate::lang::{fill1, fill2, t, Key};
use crate::state::Shell;
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::Tone;

pub fn state_said(s: &Shell, chain: u64, seat: &crate::watch::Seat) -> (Tone, String) {
    let (tone, word) = crate::window::desk::cases::state_said(seat, crate::stage::Stage::of(seat, s.now_on(chain)));
    (if seat.state_name == galeed_venue::seat::STATES[2] { Tone::Ok } else { tone }, word)
}

fn tab_now(s: &Shell, r: &gcases::Row) -> Tab {
    gcases::tab_at(crate::stage::Stage::of(&r.seat, s.now_on(r.item.chain_id)))
}

pub fn state_cell(s: &Shell, f: &crate::gstats::Fact) -> Cell {
    let seat = crate::watch::Seat { accepted: f.accepted, state_name: f.state_name.clone(), window_end: f.window_end, ..crate::watch::Seat::default() };
    let (tone, word) = state_said(s, f.chain, &seat);
    Cell::Pill(tone, word)
}

pub fn case_key(chain: u64, venue: &str, case_id: &str, seat: u64) -> String {
    gcases::on_chain(&gcases::key(venue, case_id, seat), chain)
}

pub(super) fn parties_words(s: &Shell, code: &str, parties: &[String], case_id: &str) -> String {
    let named = |all: Vec<&str>| all.into_iter().map(|a| crate::window::addrbook_own::book_name(s, a)).collect::<Vec<_>>().join(" × ");
    match crate::standards::sides(code, parties) {
        Some(sides) => named(sides.into_iter().map(|(_, a)| a).collect()),
        None if parties.is_empty() => crate::window::desk::rail::short(case_id),
        None => named(parties.iter().map(String::as_str).collect()),
    }
}

pub fn case_cell(s: &Shell, f: &crate::gstats::Fact) -> Cell {
    let who = parties_words(s, &f.code, &f.parties, &f.case_id);
    match crate::standards::seat_words(&f.code, f.seat, f.rungs) {
        Some(kind) => Cell::Two(who, kind),
        None => Cell::Text(who),
    }
}

pub fn amounts_of(facts: &[crate::gstats::Fact]) -> crate::window::desk::cases::Amounts {
    crate::window::desk::cases::Amounts::over(facts.iter().map(|f| (f.code.as_str(), f.rungs)))
}

pub fn amount_cell(s: &Shell, amounts: crate::window::desk::cases::Amounts, f: &crate::gstats::Fact) -> Cell {
    amounts.cell(crate::money::amount(&s.tokens_on(f.chain), &f.token, &f.amount), &f.code, f.rungs)
}

fn track_words(t_: Track) -> &'static str {
    match t_ {
        Track::Guild => t(Key::CasesTrackGuild),
        Track::OtherGuild => t(Key::GcasesTrackOther),
        Track::Personal => t(Key::CasesTrackPersonal),
        Track::Unknown => "—",
    }
}

const TAB_KEYS: [Key; 4] = [Key::WatchGroupOffers, Key::GuildColInFlight, Key::ResignVenueFormInDispute, Key::CasesFilterEnded];
const ENDED_MORE: &str = "gcases.ended";
const ENDED_FIRST: usize = crate::window::desk::common::PAST_FIRST;

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    match s.nav.top(crate::state::Page::Cases).cloned() {
        Some(crate::desk_nav::Frame::GuildCase(key)) => return case_page(ui, s, &key),
        Some(crate::desk_nav::Frame::Judgment(which)) => return super::review::judgment_page(ui, s, &which),
        _ => {}
    }
    let reading = s.reading_now(crate::desk_task::Read::GuildFigures);
    if super::head_as(ui, s, &[(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary)]) == Some(0) && !reading {
        crate::gstats::read_guild(s, Some(ui.ctx()), true);
    }
    if !super::roster_draft_line(ui, s) {
        return;
    }
    let Some(acct) = s.account() else { return };
    if s.quality.profiles.is_empty() && s.figures.of(&acct).is_none() && s.figures.says.is_none() && !reading {
        crate::gstats::read_guild(s, Some(ui.ctx()), false);
    }
    if let Some(why) = s.figures.says.clone() {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    let unread: Vec<(String, Option<String>)> = s
        .quality
        .profiles
        .iter()
        .flat_map(|p| {
            let who = super::gstats::member_name(s, &p.listed);
            let first = (p.unqueried > 0 || p.says.is_some()).then(|| (who.clone(), p.says.clone()));
            first.into_iter().chain(p.off.iter().map(|(c, why)| (format!("{who} · {}", crate::window::desk::cases::chain_named(s, *c)), Some(why.clone()))).collect::<Vec<_>>())
        })
        .collect();
    for (who, why) in &unread {
        let said = fill1(Key::GcasesUnread, who);
        let said = why.as_ref().map_or_else(|| said.clone(), |w| crate::lang::with_detail(&said, super::refusal_sentence(&crate::actions::Refusal::named(w.clone()))));
        galeed_ui::paint::text(ui, &said, galeed_ui::tokens::Type::Small, galeed_ui::palette::c(galeed_ui::palette::C::Warn));
    }
    if !unread.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let mut rows = gcases::rows(&s.quality.profiles);
    if let Some(m) = s.gcases.member.clone() {
        rows.retain(|r| r.member.eq_ignore_ascii_case(&m));
        let mut all = false;
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, &fill1(Key::GcasesOnly, &super::gstats::member_name(s, &m)), "", galeed_ui::card::Value::None, |ui| {
                all = crate::window::desk::keys::key(ui, t(Key::GcasesAll), galeed_ui::button::Role::Secondary, true).clicked();
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        if all {
            s.gcases.member = None;
        }
    }
    let book = crate::complaints::book(&s.data, &acct).unwrap_or_default();
    let numbers = gcases::TABS.map(|tab| rows.iter().filter(|r| tab_now(s, r) == tab).count());
    let counts = numbers.map(Some);
    let labels: Vec<&str> = TAB_KEYS.iter().map(|k| t(*k)).collect();
    let mut at = s.gcases.tab.unwrap_or_else(|| gcases::first_tab(&numbers)).min(TAB_KEYS.len() - 1);
    if crate::window::desk::common::tabs(ui, "gcases.tabs", &labels, &counts, &mut at).is_some() {
        s.gcases.tab = Some(at);
    }
    let tab = gcases::TABS[at];
    let names = crate::window::desk::cases::CaseNames::of_members(s, &rows);
    let mut mine: Vec<(usize, gcases::Row)> = rows.into_iter().enumerate().filter(|(_, r)| tab_now(s, r) == tab).collect();
    let total = mine.len();
    if tab == Tab::Ended {
        mine.truncate(galeed_ui::own::more::shown(ui, ENDED_MORE, total, ENDED_FIRST));
    }
    let amounts = crate::window::desk::cases::Amounts::over(mine.iter().map(|(_, r)| (r.seat.code.as_str(), r.seat.rungs)));
    let cols = [Col::new(t(Key::ColParties)), Col::new(t(Key::IdSeatAuthor)), Col::new(t(Key::GcasesColTrack)), Col::new(amounts.head()), Col::new(t(Key::ColState)), Col::new("")];
    let row_of = |i: usize| {
        let (at, r) = &mine[i];
        let complaints = gcases::complaints_on(&book, &r.seat.case_id).len();
        let tag = if complaints > 0 { Cell::Tag(fill1(Key::GcasesComplaints, &complaints.to_string())) } else { Cell::Empty };
        let a = crate::window::desk::cases::amount_line(s, r.item.chain_id, &r.seat);
        vec![names.cell(*at), Cell::Note(super::gstats::member_name(s, &r.member)), Cell::Note(track_words(r.track).to_string()), amounts.cell(a, &r.seat.code, r.seat.rungs), { let (tone, word) = state_said(s, r.item.chain_id, &r.seat); Cell::Pill(tone, word) }, tag]
    };
    let empty = t(if s.quality.profiles.is_empty() || !unread.is_empty() { Key::U4ChainUnread } else { Key::CasesTableNone });
    let generation = crate::window::desk::common::gen_of(s, (at, mine.len(), book.len()));
    let picked = crate::window::desk::common::rows(ui, "gcases.table", &cols, true, true, empty, generation, mine.len(), row_of).row;
    if let Some(k) = picked {
        s.gcases.committed = None;
        s.push(crate::desk_nav::Frame::GuildCase(mine[k].1.key()));
        return;
    }
    if tab == Tab::Ended {
        let left = galeed_ui::own::more::left(ui, ENDED_MORE, total, ENDED_FIRST);
        galeed_ui::own::more::foot(ui, ENDED_MORE, total, ENDED_FIRST, crate::window::desk::common::PAST_STEP, &fill1(Key::MoreLeft, &left.to_string()), t(Key::MoreLoad));
    }
}

fn case_page(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    let rows = gcases::rows(&s.quality.profiles);
    let Some(i) = rows.iter().position(|r| r.is(key)) else { return crate::window::desk::gone(ui) };
    let title = crate::window::desk::cases::CaseNames::of_members(s, &rows).seat(i);
    let r = &rows[i];
    let venue = r.venue();
    let (tone, words) = state_said(s, r.item.chain_id, &r.seat);
    galeed_ui::card::hero(ui, &title, &super::gstats::member_name(s, &r.member), false, &[galeed_ui::card::HeroPill { words, tone, live: false }]);
    let amount = crate::window::desk::cases::amount_line(s, r.item.chain_id, &r.seat).whole;
    let seated = super::chain_at(s.zone(), super::block_at(s, r.item.chain_id, r.seat.block));
    let deadline = if r.seat.window_end == 0 { "—".to_string() } else { s.time_text(r.seat.window_end) };
    let judge = super::gstats::member_name(s, &r.member);
    crate::window::desk::common::section(ui, t(Key::ColCase), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::IdSeatAuthor), galeed_ui::card::Show::Text(&judge));
            let item_key = if r.item.standard { &r.item.code_hash } else { &r.item.contract };
            let named = crate::window::desk::cases::venue_named(s, r.item.chain_id, item_key).unwrap_or_else(|| crate::window::desk::rail::short(&venue));
            let _ = fm.info(ui, t(Key::PrecedentVenue), galeed_ui::card::Show::Text(&named));
            let _ = fm.info(ui, t(Key::GcasesColTrack), galeed_ui::card::Show::Text(track_words(r.track)));
            let _ = fm.info(ui, t(crate::standards::amount_words(&r.seat.code, r.seat.rungs)), galeed_ui::card::Show::Text(&amount));
            let _ = fm.info(ui, t(Key::GcasesSeatedAt), galeed_ui::card::Show::Text(&seated));
            let _ = fm.info(ui, t(Key::DispatchDeadlineAt), galeed_ui::card::Show::Text(&deadline));
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let disputed = r.seat.state_name != galeed_venue::seat::STATES[0] && r.start != Some(0);
    if disputed {
        if s.gcases.committed.as_ref().is_none_or(|c| c.key != key) && !s.reading_now(crate::desk_task::Read::GuildCase) {
            read_committed(s, ui.ctx(), key, &venue, &r.seat.case_id, r.item.chain_id);
        }
        let from = r.start.map_or_else(|| t(Key::VerdictRefundUnread).to_string(), |x| s.time_text(x));
        let committed: Vec<(String, String)> = match s.gcases.committed.as_ref().filter(|c| c.key == key) {
            Some(gcases::Committed { by: Some(by), .. }) if by.is_empty() => vec![(t(Key::GcasesCommitted).to_string(), "0".to_string())],
            Some(gcases::Committed { by: Some(by), .. }) => by.iter().map(|(who, n)| (t(Key::GcasesCommitted).to_string(), fill2(Key::GcasesCommittedBy, &crate::window::addrbook_own::book_name(s, who), &n.to_string()))).collect(),
            Some(gcases::Committed { says: Some(why), .. }) => vec![(t(Key::GcasesCommitted).to_string(), crate::window::desk::said(why))],
            _ => vec![(t(Key::GcasesCommitted).to_string(), t(Key::PeekReading).to_string())],
        };
        crate::window::desk::common::section(ui, t(Key::GcasesDispute), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::GcasesDisputeFrom), galeed_ui::card::Show::Text(&from));
                for (k, v) in &committed {
                    let _ = fm.info(ui, k, galeed_ui::card::Show::Text(v));
                }
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let profile = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&r.member)).cloned();
    let judgments = profile.as_ref().map(|p| gcases::judgments_of(&p.entries())).unwrap_or_default();
    let judgment = gcases::judgment_for(&judgments, &r.seat.case_id, r.seat.seat).cloned();
    let mut open_judgment = false;
    if r.seat.state_name == galeed_venue::seat::STATES[2] || judgment.is_some() {
        let rung = judgment.as_ref().and_then(|j| j.rung).map_or_else(|| "—".to_string(), |x| fill1(Key::VerdictRungN, &x.to_string()));
        let split = match judgment.as_ref().and_then(|j| j.rung) {
            Some(x) if r.seat.state_name == galeed_venue::seat::STATES[2] => crate::outcome::ruled_rows(s, Some(ui.ctx()), &r.venue(), &r.seat.case_id, r.seat.seat, x, &r.seat.token),
            _ => Vec::new(),
        };
        crate::window::desk::common::section(ui, t(Key::RailVerdicts), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::GcasesRung), galeed_ui::card::Show::Text(&rung));
                for (k, v) in &split {
                    let _ = fm.info(ui, k, galeed_ui::card::Show::Text(v));
                }
                match &judgment {
                    Some(_) => open_judgment = fm.go(ui, t(Key::VerdictPaper), "", true, "").clicked(),
                    None => {
                        let _ = fm.info(ui, t(Key::VerdictPaper), galeed_ui::card::Show::Empty(t(Key::GcasesJudgmentNone)));
                    }
                }
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let book = s.account().and_then(|g| crate::complaints::book(&s.data, &g).ok()).unwrap_or_default();
    let tied = gcases::complaints_on(&book, &r.seat.case_id);
    let mut to_complaints = false;
    if !tied.is_empty() {
        let rows: Vec<(String, String)> = tied.iter().map(|c| (s.time_text(c.at), if c.disposition.is_empty() { t(Key::TenureStateOpen).to_string() } else { crate::window::desk::complaints::disposition_words(&c.disposition) })).collect();
        crate::window::desk::common::section(ui, t(Key::ReviewTabComplaints), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                for (at, d) in &rows {
                    if fm.go(ui, at, d, true, "").clicked() {
                        to_complaints = true;
                    }
                }
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let raw = vec![(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(r.seat.case_id.clone())), (t(Key::PrecedentVenue), galeed_ui::kv::Val::mono(venue.clone())), (t(Key::WizardStepSeat), galeed_ui::kv::Val::mono(r.seat.seat.to_string()))];
    crate::window::common::details_card(ui, "gcases.case.raw", &raw);
    if open_judgment {
        if let Some(j) = judgment {
            s.push(crate::desk_nav::Frame::Judgment(super::review::judgment_key(&r.member, &j.entry_id)));
        }
    }
    if to_complaints {
        s.admission_tab = 2;
        s.go(crate::state::Page::Review);
    }
}

fn read_committed(s: &mut Shell, ctx: &egui::Context, key: &str, venue: &str, case_id: &str, chain: u64) {
    let wire = s.line_on(chain);
    let (key, venue, case_id) = (key.to_string(), venue.to_string(), case_id.to_string());
    crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::GuildCase, move || {
        let got = crate::publish::Line::Wire(&wire).open(chain).and_then(|(net, eps)| gcases::committed_on(&net, &eps, chain, &venue, &case_id));
        Box::new(move |s: &mut Shell| {
            s.gcases.committed = Some(match got {
                Ok(by) => gcases::Committed { key, by: Some(by), says: None },
                Err(e) => gcases::Committed { key, by: None, says: Some(e) },
            });
        })
    });
}
