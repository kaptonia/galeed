use crate::gcases::{self, Tab, Track};
use crate::lang::{fill1, fill2, t, Key};
use crate::state::Shell;
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::Tone;

pub fn state_tone(state_name: &str) -> Tone {
    let s = galeed_venue::seat::STATES;
    if state_name == s[1] {
        Tone::Warn
    } else if state_name == s[0] || state_name == s[2] {
        Tone::Ok
    } else {
        Tone::Grey
    }
}

pub fn case_key(venue: &str, case_id: &str, seat: u64) -> String {
    gcases::key(venue, case_id, seat)
}

pub(super) fn parties_words(s: &Shell, parties: &[String], case_id: &str) -> String {
    if parties.is_empty() {
        return crate::window::desk::rail::short(case_id);
    }
    parties.iter().map(|a| crate::window::addrbook_own::book_name(s, a)).collect::<Vec<_>>().join(" × ")
}

pub fn case_words(s: &Shell, f: &crate::gstats::Fact) -> String {
    parties_words(s, &f.parties, &f.case_id)
}

fn track_words(t_: Track) -> &'static str {
    match t_ {
        Track::Guild => t(Key::CasesTrackGuild),
        Track::OtherGuild => t(Key::GcasesTrackOther),
        Track::Personal => t(Key::CasesTrackPersonal),
        Track::Unknown => "—",
    }
}

const TAB_KEYS: [Key; 3] = [Key::GuildColInFlight, Key::ResignVenueFormInDispute, Key::CasesFilterEnded];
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
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", &why);
    }
    let unread: Vec<(String, Option<String>)> = s.quality.profiles.iter().filter(|p| !p.whole()).map(|p| (p.listed.clone(), p.says.clone())).collect();
    for (who, why) in &unread {
        let said = fill1(Key::GcasesUnread, &super::gstats::member_name(s, who));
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
    let counts: Vec<Option<usize>> = gcases::TABS.iter().map(|tab| Some(rows.iter().filter(|r| gcases::tab_of(&r.seat.state_name) == *tab).count())).collect();
    let labels: Vec<&str> = TAB_KEYS.iter().map(|k| t(*k)).collect();
    let mut at = s.gcases.tab.min(TAB_KEYS.len() - 1);
    crate::window::desk::common::tabs(ui, "gcases.tabs", &labels, &counts, &mut at);
    s.gcases.tab = at;
    let tab = gcases::TABS[at];
    let mut mine: Vec<gcases::Row> = rows.into_iter().filter(|r| gcases::tab_of(&r.seat.state_name) == tab).collect();
    let total = mine.len();
    if tab == Tab::Ended {
        mine.truncate(galeed_ui::own::more::shown(ui, ENDED_MORE, total, ENDED_FIRST));
    }
    let cols = [Col::new(t(Key::ColParties)), Col::new(t(Key::IdSeatAuthor)), Col::new(t(Key::GcasesColTrack)), Col::new(t(Key::ColAmount)), Col::new(t(Key::ColState)), Col::new("")];
    let row_of = |i: usize| {
        let r = &mine[i];
        let complaints = gcases::complaints_on(&book, &r.seat.case_id).len();
        let tag = if complaints > 0 { Cell::Tag(fill1(Key::GcasesComplaints, &complaints.to_string())) } else { Cell::Empty };
        let a = crate::window::desk::cases::amount_line(s, r.item.chain_id, &r.seat);
        vec![Cell::Text(parties_words(s, &r.seat.parties, &r.seat.case_id)), Cell::Note(super::gstats::member_name(s, &r.member)), Cell::Note(track_words(r.track).to_string()), Cell::Money(a.shown, a.whole), Cell::Pill(state_tone(&r.seat.state_name), crate::window::desk::cases::state_word(&r.seat, s.chain_now)), tag]
    };
    let empty = t(if s.quality.profiles.is_empty() || !unread.is_empty() { Key::U4ChainUnread } else { Key::CasesTableNone });
    let generation = crate::window::desk::common::gen_of(s, (at, mine.len(), book.len()));
    let picked = crate::window::desk::common::rows(ui, "gcases.table", &cols, true, true, empty, generation, mine.len(), row_of).row;
    if let Some(k) = picked {
        s.gcases.committed = None;
        s.push(crate::desk_nav::Frame::GuildCase(mine[k].key()));
        return;
    }
    if tab == Tab::Ended {
        let left = galeed_ui::own::more::left(ui, ENDED_MORE, total, ENDED_FIRST);
        galeed_ui::own::more::foot(ui, ENDED_MORE, total, ENDED_FIRST, crate::window::desk::common::PAST_STEP, &fill1(Key::MoreLeft, &left.to_string()), t(Key::MoreLoad));
    }
}

fn case_page(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    let Some(r) = gcases::rows(&s.quality.profiles).into_iter().find(|r| r.key() == key) else { return crate::window::desk::gone(ui) };
    let venue = r.venue();
    let title = parties_words(s, &r.seat.parties, &r.seat.case_id);
    galeed_ui::card::hero(ui, &title, &super::gstats::member_name(s, &r.member), false, &[galeed_ui::card::HeroPill { words: crate::window::desk::cases::state_word(&r.seat, s.chain_now).to_string(), tone: state_tone(&r.seat.state_name), live: false }]);
    let amount = crate::window::desk::cases::amount_line(s, r.item.chain_id, &r.seat).whole;
    let seated = super::chain_at(s.zone(), super::block_at(s, r.item.chain_id, r.seat.block));
    let deadline = if r.seat.window_end == 0 { "—".to_string() } else { s.time_text(r.seat.window_end) };
    let judge = super::gstats::member_name(s, &r.member);
    crate::window::desk::common::section(ui, t(Key::ColCase), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row(ui, t(Key::IdSeatAuthor), "", galeed_ui::card::Value::Text(&judge));
            let item_key = if r.item.standard { &r.item.code_hash } else { &r.item.contract };
            let named = crate::window::desk::cases::venue_named(s, r.item.chain_id, item_key).unwrap_or_else(|| crate::window::desk::rail::short(&venue));
            fm.row(ui, t(Key::PrecedentVenue), "", galeed_ui::card::Value::Text(&named));
            fm.row(ui, t(Key::GcasesColTrack), "", galeed_ui::card::Value::Text(track_words(r.track)));
            fm.row(ui, t(Key::ColAmount), "", galeed_ui::card::Value::Text(&amount));
            fm.row(ui, t(Key::GcasesSeatedAt), "", galeed_ui::card::Value::Text(&seated));
            fm.row(ui, t(Key::DispatchDeadlineAt), "", galeed_ui::card::Value::Text(&deadline));
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let disputed = r.seat.state_name != galeed_venue::seat::STATES[0];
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
                fm.row(ui, t(Key::GcasesDisputeFrom), "", galeed_ui::card::Value::Text(&from));
                for (k, v) in &committed {
                    fm.row(ui, k, "", galeed_ui::card::Value::Text(v));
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
                fm.row(ui, t(Key::GcasesRung), "", galeed_ui::card::Value::Text(&rung));
                for (k, v) in &split {
                    fm.row(ui, k, "", galeed_ui::card::Value::Text(v));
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
