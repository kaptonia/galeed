use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, Key};
use crate::seatreport;
use crate::silence;
use crate::state::Shell;
use galeed_ui::mark::Mark;
use galeed_ui::own::table::{Cell, Col};
use crate::ledger::Lamp;

const TILE_H: f32 = 110.0;

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    super::roster_draft_line(ui, s);
    let Some(guild) = s.account() else { return };
    let read = silence::options(&s.data, &guild).and_then(|o| silence::all(crate::quality::in_roster_order(&s.quality.profiles, s.roster.draft.as_ref()), o).map_err(str::to_string));
    if let Err(why) = &read {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.to_string())));
    }
    let (state, big, line) = match (&read, crate::quality::now_of(&s.quality.profiles)) {
        (Err(_), _) | (Ok(_), None) => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), t(Key::SetNotRead).to_string()),
        (Ok(w), Some(_)) if w.is_empty() && !s.quality.profiles.iter().all(crate::quality::Profile::whole) => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), t(Key::ReadShort).to_string()),
        (Ok(w), Some(_)) if w.is_empty() => (galeed_ui::own::statecard::CardState::Done, fill1(Key::GhomeSilenceBig, &(0).to_string()), t(Key::GhomeSilenceNone).to_string()),
        (Ok(w), Some(_)) => (galeed_ui::own::statecard::CardState::Pending, fill1(Key::GhomeSilenceBig, &(w.len()).to_string()), String::new()),
    };
    let draft = s.roster.draft.clone().unwrap_or_default();
    if s.figures.of(&guild).is_none() && s.figures.says.is_none() && !s.reading_now(crate::desk_task::Read::GuildFigures) && !draft.judges.is_empty() {
        crate::gstats::read_guild(s, Some(ui.ctx()), false);
    }
    let facts: Option<Vec<crate::gstats::Fact>> = s.figures.of(&guild).map(<[crate::gstats::Fact]>::to_vec);
    let month = facts.as_ref().map(|f| crate::gstats::tally(crate::gstats::of_period(s, f, 0)).cases.ruled);
    let mut go: Option<crate::state::Page> = None;
    let main_id = egui::Id::new("ghome.main");
    let (card_at, main_h) = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(main_id)).unwrap_or((0.0, 0.0));
    let w = ui.available_width();
    let side_w = ((w - galeed_ui::tokens::CARD_GAP) / 3.0).max(220.0);
    galeed_ui::card::two_cols(ui, side_w, 360.0, |ui, side| match side {
        galeed_ui::card::Side::Main => {
            let top = ui.cursor().min.y;
            let at = super::quality::board_card(ui, s, &guild);
            let h = ui.min_rect().bottom() - top;
            ui.ctx().data_mut(|d| d.insert_temp(main_id, (at, h - at)));
        }
        galeed_ui::card::Side::Side => {
            ui.add_space(card_at.max(0.0));
            if galeed_ui::own::statecard::statecard(ui, "ghome.silence", state, t(Key::GhomeSilence), &big, &line) {
                s.ghome_sheet = true;
            }
            let rest = ((main_h - 150.0 - 2.0 * galeed_ui::tokens::CARD_GAP) / 2.0).max(0.0);
            let ruled = month.map_or_else(|| "—".to_string(), |n| n.to_string());
            let venues = draft.terms_draft.items.len().to_string();
            for (title, figure, sub, to) in [(t(Key::GhomeMonthRuled), ruled.as_str(), t(if month.is_some() && s.figures.short() { Key::ReadShort } else { Key::GhomeStatsGo }), crate::state::Page::Stats), (t(Key::PrecedentVenue), venues.as_str(), t(Key::GhomeVenuesGo), crate::state::Page::Studio)] {
                let hit = if rest > TILE_H {
                    galeed_ui::figcard::figure_card(ui, title, figure, Some((None, sub)), rest, true).clicked()
                } else {
                    galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title, figure, mark: None, figure_colour: None, sub, mono_figure: false, clickable: true }).clicked()
                };
                if hit {
                    go = Some(to);
                }
            }
        }
    });
    if let Some(g) = go {
        if g == crate::state::Page::Stats {
            s.figures.period = 0;
        }
        s.go(g);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let cols = [Col::new(t(Key::GhomeColMember)), Col::new(t(Key::GhomeColGuildCases)), Col::new(t(Key::VerdictRuled))];
    let row_of = |i: usize| {
        let addr = crate::roster::written_address(&draft.judges[i].addr);
        let name = labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(&addr)).map_or_else(|| crate::window::desk::rail::short(&addr), |(_, l)| l.clone());
        let tl = facts.as_ref().map(|f| crate::gstats::tally(f.iter().filter(|x| x.member.eq_ignore_ascii_case(&addr))));
        let short = s.figures.short_of(&addr);
        let n = |x: Option<usize>| match x {
            None => Cell::Note("—".to_string()),
            Some(_) if short => Cell::Note(t(Key::ReadShort).to_string()),
            Some(v) => Cell::Mono(v.to_string()),
        };
        vec![Cell::Text(name), n(tl.as_ref().map(|t| t.cases.all)), n(tl.as_ref().map(|t| t.cases.ruled))]
    };
    let head = fill1(Key::GuildJudges, &(draft.judges.len()).to_string());
    let generation = crate::window::desk::common::gen_of(s, (&guild, draft.judges.len()));
    let picked = crate::window::desk::common::section(ui, &head, "", |ui| crate::window::desk::common::rows(ui, "ghome.members", &cols, true, true, t(Key::RosterJudgesNone), generation, draft.judges.len(), row_of).row);
    if let Some(i) = picked {
        s.go(crate::state::Page::Guild);
        s.roster.section = 0;
        let who = crate::roster::written_address(&draft.judges[i].addr);
        s.push(crate::desk_nav::Frame::RosterMember(who));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let book = crate::roster::Book::read(&s.data, &guild);
    let mut to_book = false;
    crate::window::desk::common::section(ui, t(Key::GhomeRecent), "", |ui| match &book {
        Err(e) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(e.clone())));
            false
        }
        Ok(b) => {
            let cols = [Col::new(""), Col::new("")];
            let table: Vec<Vec<Cell>> = b
                .rows
                .iter()
                .rev()
                .take(5)
                .map(|r| {
                    let confirmed = r.state == crate::roster::STATE_CONFIRMED;
                    let state = match (confirmed, r.block) {
                        (true, Some(_)) => Cell::Lamp(Mark::Ok, t(Key::U3Anchored).to_string()),
                        _ => Cell::Lamp(Mark::Warn, t(Key::RosterSentEoa).to_string()),
                    };
                    vec![Cell::Text(fill1(Key::GhomeRecentRoster, &(r.judges as usize).to_string())), state, Cell::Empty]
                })
                .collect();
            to_book = galeed_ui::own::table::table(ui, "ghome.recent", &cols, &table, false, true, t(Key::RosterBookNone)).is_some();
            false
        }
    });
    if to_book {
        s.go(crate::state::Page::Guild);
        s.roster.section = crate::window::desk::roster::SECTION_HISTORY;
    }
    if s.ghome_sheet {
        let mut close = false;
        crate::window::desk::sheets::sheet_area(ui.ctx(), "ghome.silence.sheet", 640.0, |ui| {
            crate::window::desk::common::scroll(ui, 560.0, "ghome.silence", |ui| {
                silence_card(ui, s, &guild);
            });
            if crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::ToastClose), true)]).is_some() {
                close = true;
            }
        });
        if close || crate::window::desk::sheets::sheet_esc(ui.ctx(), "ghome.silence.sheet") {
            s.ghome_sheet = false;
        }
    }
    options_sheet(ui.ctx(), s, &guild);
}

fn status_words(status: &str) -> String {
    let word = |k: &str| {
        let k = k.trim();
        t(Key::of_said(k).or_else(|| crate::actions::refusal_key(k)).unwrap_or(Key::RefusalOther))
    };
    let part = |x: &str| {
        let mut said: Vec<&str> = x.split(crate::lang::DETAIL_JOIN).map(word).collect();
        said.dedup();
        said.join(crate::lang::DETAIL_JOIN)
    };
    let mut said: Vec<String> = status.split(super::alerts::STATUS_JOIN).map(part).collect();
    said.dedup();
    said.join(super::alerts::STATUS_JOIN)
}

pub fn silence_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let o = silence::options(&s.data, guild);
    let read = o.clone().and_then(|o| silence::all(crate::quality::in_roster_order(&s.quality.profiles, s.roster.draft.as_ref()), o).map_err(str::to_string));
    let unread = read.as_ref().err().cloned();
    let rows: Vec<silence::Warning> = read.unwrap_or_default();
    let mut send = false;
    let rule = o.as_ref().map_or_else(|_| t(Key::SetNotRead).to_string(), |o| format!("{} · {}", fill1(Key::SilenceDays, &(o.days as usize).to_string()), fill1(Key::SilenceNear, &(o.near_days as usize).to_string())));
    let raw: Vec<(&str, galeed_ui::kv::Val)> = rows.iter().flat_map(|w| [(t(Key::IdSeatAuthor), galeed_ui::kv::Val::mono(w.judge.clone())), (t(Key::ColCase), galeed_ui::kv::Val::mono(w.case.clone()))]).collect();
    crate::window::desk::common::section(ui, &fill1(Key::SilenceTitle, &(rows.len()).to_string()), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        if fm.go(ui, t(Key::SilenceRule), &rule, true, "").clicked() {
            s.silence.editing = true;
        }
        for w in &rows {
            let days = w.silent_days.map_or_else(|| t(Key::SilenceSilentUnread).to_string(), |d| fill1(Key::SilenceDays, &(d as usize).to_string()));
            fm.row_with(ui, Some(crate::window::desk::common::mark_of(Lamp::Warn)), &crate::window::desk::rail::short(&w.judge), &crate::window::desk::rail::short(&w.case), galeed_ui::card::Value::Text(&days), |_| {});
        }
        if let Some(why) = &unread {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        } else if crate::quality::now_of(&s.quality.profiles).is_none() {
            fm.free(ui, |ui| crate::window::desk::note_cell(ui, &[(t(Key::SetNotRead), C::Ink3)]));
        }
        for why in s.silence.says.iter() {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        }
        if let Some(last) = &s.silence.last {
            let _ = fm.info(ui, t(Key::SilenceLast), galeed_ui::card::Show::Mono(&format!("{} · {}", last.sent, last.duplicates)));
        }
        if !s.send_failed.is_empty() {
            let raw = s.send_failed.join(super::alerts::STATUS_JOIN);
            super::fault(ui, super::Unread::detailed(Key::AlertsStatusError, status_words(&raw), &crate::actions::Refusal::named(raw.clone())));
        }
        if !rows.is_empty() {
            crate::window::common::details_row(ui, fm, "silence.details", &raw);
        }
    }));
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::SilenceSend), galeed_ui::button::Role::Secondary, !rows.is_empty()).clicked()) {
        send = true;
    }
    if send {
        let (data, guild, to) = (s.data.clone(), guild.to_string(), s.notify_program.clone());
        crate::desk_action::read(s, Some(ui.ctx()), true, silence::SEND_READ, move || {
            let got = silence::deliver(&data, &guild, &rows, &to);
            Box::new(move |s: &mut Shell| match got {
                Ok(d) => {
                    s.notify_status = d.sent.errors.first().cloned().unwrap_or_default();
                    s.send_failed = d.sent.errors.iter().take(1).cloned().collect();
                    s.silence.last = Some(d.sent);
                    s.silence.says = None;
                }
                Err(e) => s.silence.says = Some(e),
            })
        });
    }
}

pub fn options_sheet(ctx: &egui::Context, s: &mut Shell, guild: &str) {
    if !s.silence.editing {
        return;
    }
    let mut close = false;
    crate::window::desk::sheets::sheet_area(ctx, "ghome.silence.options", 520.0, |ui| {
        galeed_ui::sheet::title(ui, t(Key::SilenceOptions), "");
        silence_options_card(ui, s, guild);
        match crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::ReadNetSave), true)]) {
            Some(1) => close = save_silence_options(s, guild),
            Some(_) => close = true,
            None => {}
        }
    });
    if close || crate::window::desk::sheets::sheet_esc(ctx, "ghome.silence.options") {
        s.silence.editing = false;
    }
}

fn silence_options_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let read = silence::options(&s.data, guild);
    let shown = |f: fn(&silence::Options) -> u64| read.as_ref().map_or_else(|_| t(Key::SetNotRead).to_string(), |o| f(o).to_string());
    if let Err(why) = &read {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    if let Some(why) = &s.silence.says {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    let (days_now, near_now) = (shown(|o| o.days), shown(|o| o.near_days));
    let kept = |typed: &str, now: &str| if typed.trim().is_empty() || typed.trim() == now { String::new() } else { now.to_string() };
    let (days_kept, near_kept) = (kept(&s.silence.days, &days_now), kept(&s.silence.near_days, &near_now));
    galeed_ui::card::form(ui, |ui, fm| {
        fm.row_with(ui, None, t(Key::SilenceOptionsDays), &days_kept, galeed_ui::card::Value::None, |ui| {
            galeed_ui::own::trail::field(ui, &mut s.silence.days, &days_now, galeed_ui::fields::Look { mono: true, ..Default::default() });
        });
        fm.row_with(ui, None, t(Key::SilenceOptionsNear), &near_kept, galeed_ui::card::Value::None, |ui| {
            galeed_ui::own::trail::field(ui, &mut s.silence.near_days, &near_now, galeed_ui::fields::Look { mono: true, ..Default::default() });
        });
    });
}

fn save_silence_options(s: &mut Shell, guild: &str) -> bool {
    let n = |x: &str, d: u64| crate::window::desk::common::days_typed(x, d).map_err(|f| crate::actions::Refusal::of(&f).name());
    let got = silence::options(&s.data, guild).and_then(|o| {
        let options = silence::Options { days: n(&s.silence.days, o.days)?, near_days: n(&s.silence.near_days, o.near_days)? };
        crate::desk_action::set_silence_options(s, guild.to_string(), options)
    });
    let saved = got.is_ok();
    s.silence.says = got.err();
    if saved {
        s.toast.say(t(Key::SettingSaved));
    }
    saved
}

pub(crate) fn report_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let mut compose = false;
    let mut go = false;
    crate::window::desk::common::section(ui, t(Key::SeatreportTitle), "", |ui| galeed_ui::card::card(ui, |ui| {
        super::roster::receipt(ui, s, crate::work::SignedKind::ReportSend);
        galeed_ui::paint::text(ui, &t(Key::SeatreportWords), galeed_ui::tokens::Type::Small, c(C::Ink2));
        galeed_ui::input::area_hint(ui, &mut s.seatreport.words, 4, "");
        if !s.seatreport.draft.is_empty() {
            galeed_ui::paint::text(ui, &s.seatreport.draft, galeed_ui::tokens::Type::MonoSmall, c(C::Ink2));
        }
        if let Some((_, file)) = &s.seatreport.saved {
            let name = galeed_ui::width::file_name(file);
            crate::window::desk::kv(ui, &[(t(Key::U3File), galeed_ui::kv::Val::text(&name))]);
        }
        if let Some(why) = &s.seatreport.says {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        }
        let raw = super::roster::receipt_raw(s, crate::work::SignedKind::ReportSend);
        if s.seatreport.saved.is_some() || !raw.is_empty() {
            galeed_ui::fold::fold(ui, "seatreport.details", t(Key::ToastDetail), |ui| {
                if let Some((hash, file)) = &s.seatreport.saved {
                    crate::window::desk::kv(ui, &[(t(Key::SeatreportHash), galeed_ui::kv::Val::mono(hash))]);
                    crate::window::desk::kv(ui, &[(t(Key::U3File), galeed_ui::kv::Val::mono(file))]);
                }
                for (k, v) in &raw {
                    crate::window::desk::kv(ui, &[(k, galeed_ui::kv::Val::mono(v))]);
                }
            });
        }
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::SeatreportCompose), galeed_ui::button::Role::Secondary, !s.quality.profiles.is_empty()).clicked() {
                compose = true;
            }
            if s.seatreport.saved.is_some() && crate::window::desk::keys::write_key(ui, t(Key::StudioPublishGo), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked() {
                go = true;
            }
        });
    }));
    if compose {
        if let Some(draft) = s.roster.draft.clone() {
            let watch = s.tenure.logs.is_some().then_some(&s.tenure.rows[..]);
            let got = crate::quality::now_of(&s.quality.profiles)
                .ok_or_else(|| crate::quality::UNREAD.to_string())
                .and_then(|now| silence::options(&s.data, guild).map(|o| (now, o)))
                .and_then(|(now, o)| crate::quality::board(&s.data, guild, &draft, &s.quality.profiles, watch, Some(now), o.near_secs()).map(|b| seatreport::compose(guild, now, &b, &s.seatreport.words)));
            let got = got.and_then(|text| crate::desk_action::save_seat_report(s, guild.to_string(), text.clone()).map(|saved| (text, saved)));
            match got {
                Ok((text, saved)) => {
                    s.seatreport.draft = text;
                    s.seatreport.saved = Some(saved);
                    s.seatreport.says = None;
                }
                Err(e) => s.seatreport.says = Some(e),
            }
        }
    }
    if go {
        s.seatreport.confirming = true;
    }
}

pub(crate) fn confirm_report(ctx: &egui::Context, s: &mut Shell, guild: &str) {
    if !s.seatreport.confirming {
        return;
    }
    let Some((hash, file)) = s.seatreport.saved.clone() else {
        s.seatreport.confirming = false;
        return;
    };
    let body = vec![t(Key::GuildAnchorWhole).to_string()];
    let raw = vec![(t(Key::SeatreportHash).to_string(), hash.clone()), (t(Key::TenureSucceedFrom).to_string(), crate::roster::written_address(guild))];
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "seatreport-send",
        title: t(Key::SeatreportConfirmTitle),
        body: &body,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: None,
        cancel: t(Key::CfBack),
        go: t(Key::StudioPublishGo),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.seatreport.confirming = false;
            let wire = s.line_first();
            super::studio::sign_job(ctx, s, crate::work::Signing::ReportSend { wire, file });
            crate::desk_trace::mark(galeed::marks::Feature::G12);
        }
        Some(false) => s.seatreport.confirming = false,
        None => {}
    }
}
