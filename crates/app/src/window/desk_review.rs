use crate::admission::{self, key};
use crate::lang::{t, fill1, Key};
use crate::state::Shell;
use galeed::json::Value;

pub const TABS: [Key; 4] = [Key::ReviewTabMembers, Key::ReviewTabAdmission, Key::ReviewTabComplaints, Key::TenureWatch];

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    super::roster_draft_line(ui, s);
    let Some(guild) = s.account() else { return };
    match s.nav.top(crate::state::Page::Review).cloned() {
        Some(crate::desk_nav::Frame::Report) => return report_page(ui, s, &guild),
        Some(crate::desk_nav::Frame::Judgment(which)) => return judgment_page(ui, s, &which),
        Some(crate::desk_nav::Frame::MemberCovenant(which)) => return super::covpages::member_covenant(ui, s, &which),
        _ => {}
    }
    if let Some(i) = s.quality.open {
        super::quality::judge_page(ui, s, i);
        return;
    }
    let mut at = s.admission_tab;
    super::studio::tab_row(ui, &TABS, &mut at);
    s.admission_tab = at;
    match s.admission_tab {
        0 => super::quality::members_tab(ui, s, &guild),
        1 => admission_tab(ui, s, &guild),
        2 => super::complaints::complaints_tab(ui, s, &guild),
        _ => {
            if let Some(mut d) = s.roster.draft.clone() {
                super::tenure::watch_card(ui, s, &guild, &mut d);
                s.roster.draft = Some(d);
            }
        }
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn canon_json(v: &Value) -> String {
    galeed::json::canonical_text(v)
}

fn admission_tab(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let busy = s.worker.busy() || s.reading_now(READ_ADMISSION);
    let quick = s.admission.ledger.is_some() || s.admission.says.as_deref() == Some(admission::FOREIGN);
    let typed = crate::roster::written_address(s.admission.candidate.trim());
    let quick = quick && s.admission.resolved == typed;
    crate::window::desk::common::section(ui, "", "", |ui| galeed_ui::card::card(ui, |ui| {
        super::studio::row_field(ui, t(Key::ReviewCandidateAddr), &mut s.admission.candidate);
        if let Some(why) = s.admission.says.as_ref().filter(|w| w.as_str() != admission::FOREIGN) {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        }
        if busy {
            ui.add_space(6.0);
            crate::window::desk::sheets::stage_line(ui, &stages(s));
        }
    }));
    let wire = s.reader_line().with_kits(crate::guildaudit::kits(&s.data, guild));
    let final_addr = s.admission.lineage.as_ref().and_then(|l| l.get(key::FINAL)).and_then(Value::as_str).map(crate::roster::written_address).unwrap_or_else(|| typed.clone());
    let audit = crate::guildaudit::state(&wire, &final_addr);
    if !quick || busy {
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::ReviewQuickCheck), galeed_ui::button::Role::Primary, !typed.is_empty() && !busy).clicked()) {
            quick_check(s, ui.ctx(), guild);
        }
        return;
    }
    let foreign = s.admission.says.as_deref() == Some(admission::FOREIGN);
    let current = crate::guildaudit::current(&audit, s.admission.ledger.as_ref());
    let behind = crate::guildaudit::done(&audit) && !current;
    let mut ask = false;
    crate::window::desk::common::section(ui, t(Key::ReviewQuickConclusion), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let c = &s.admission;
            if let Some(l) = &c.lineage {
                let n = |k: &str| match l.get(k) {
                    Some(Value::Arr(a)) => a.len().to_string(),
                    _ => "0".to_string(),
                };
                let _ = fm.info(ui, t(Key::ReviewLineageFinal), galeed_ui::card::Show::Short(&final_addr));
                let _ = fm.info(ui, t(Key::ReviewLineageTrail), galeed_ui::card::Show::Text(&n(key::TRAIL)));
                let _ = fm.info(ui, t(Key::ReviewLineageAttempts), galeed_ui::card::Show::Text(&n(key::ATTEMPTS)));
                let code = if c.code_now.iter().any(|(_, h)| *h == Some(true)) {
                    Key::ReviewCodeHas
                } else if c.code_now.iter().any(|(_, h)| h.is_none()) {
                    Key::VerdictRefundUnread
                } else {
                    Key::ReviewCodeNone
                };
                let _ = fm.info(ui, t(Key::ReviewCode), galeed_ui::card::Show::Text(t(code)));
            }
            let _ = fm.info(ui, t(Key::ReviewLineageRegistry), galeed_ui::card::Show::Text(t(if foreign { Key::ReviewLineageMismatch } else { Key::ReviewLineageMatch })));
            let words = crate::guildaudit::said_of(&wire, &final_addr, &audit, c.ledger.as_ref().map(|(e, _)| e.len()));
            let open = matches!(audit, crate::guildaudit::Open::Unaudited | crate::guildaudit::Open::Failed(_) | crate::guildaudit::Open::Before(_)) || behind;
            if open {
                fm.row_with(ui, None, t(Key::AuditSection), "", galeed_ui::card::Value::Text(&words), |ui| {
                    if crate::window::desk::keys::key(ui, t(Key::AuditDo), galeed_ui::button::Role::Secondary, true).clicked() {
                        ask = true;
                    }
                });
            } else {
                let _ = fm.info(ui, t(Key::AuditSection), galeed_ui::card::Show::Text(&words));
            }
        });
    });
    if ask {
        crate::guildaudit::ask(&wire, std::slice::from_ref(&final_addr), Some(crate::work::Window::handle(ui.ctx())));
    }
    let ready = !foreign && current;
    let why = if foreign {
        format!("{}{}", t(Key::ReviewLineageRegistry), t(Key::ReviewLineageMismatch))
    } else if behind {
        t(Key::AuditBehind).to_string()
    } else {
        t(Key::ReviewFileWaits).to_string()
    };
    let make = crate::window::desk::common::keys_row(ui, |ui| {
        let r = crate::window::desk::keys::key(ui, t(Key::ReviewStepFile), galeed_ui::button::Role::Primary, ready);
        let r = if ready { r } else { r.on_disabled_hover_text(why.clone()) };
        r.clicked()
    });
    if make && current {
        if let crate::guildaudit::Open::Done(r) = &audit {
            crate::guildaudit::into_case(&mut s.admission, r);
            s.admission.says = crate::desk_action::file_admission(s, guild.to_string()).err();
        }
    }
    let Some(file) = s.admission.file.clone().filter(|_| s.admission.hash.is_some()) else { return };
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let at = file.get(key::AT).and_then(|v| match v {
        Value::Int(x) => Some(*x),
        _ => None,
    });
    let label = s.admission.report.as_ref().map(|r| str_of(r, key::LABEL).to_string()).unwrap_or_default();
    let mut open = false;
    galeed_ui::card::form(ui, |ui, fm| {
        let when = at.map(|x| s.time_text(x)).unwrap_or_default();
        let word = Key::of_board_label(&label).map_or("—", t);
        fm.row(ui, t(Key::ReviewReportMade), &when, galeed_ui::card::Value::Text(word));
        open = fm.go(ui, t(Key::ReviewReportOpen), "", true, "").clicked();
    });
    if open {
        s.push(crate::desk_nav::Frame::Report);
    }
}

fn stages(s: &Shell) -> Vec<crate::window::desk::sheets::Stage> {
    let c = &s.admission;
    let done = [c.lineage.is_some(), c.ledger.is_some()];
    let next = done.iter().position(|d| !d).unwrap_or(STEPS.len());
    let busy = s.worker.busy() || s.reading_now(READ_ADMISSION);
    STEPS
        .iter()
        .enumerate()
        .map(|(i, k)| crate::window::desk::sheets::Stage {
            name: t(*k).to_string(),
            state: if done[i] {
                crate::window::desk::sheets::StageState::Done
            } else if i == next && busy {
                crate::window::desk::sheets::StageState::Running
            } else if i == next && c.says.is_some() {
                crate::window::desk::sheets::StageState::Failed
            } else {
                crate::window::desk::sheets::StageState::Waiting
            },
            count: String::new(),
        })
        .collect()
}

const STEPS: [Key; 2] = [Key::ReviewStepResolve, Key::ReviewQuickCheck];

fn quick_check(s: &mut Shell, ctx: &egui::Context, guild: &str) {
    let w = s.reader_line().with_kits(crate::guildaudit::kits(&s.data, guild));
    let candidate = s.admission.candidate.clone();
    let mut case = admission::Case { candidate, conclusion: s.admission.conclusion.clone(), ..admission::Case::default() };
    crate::desk_action::read(s, Some(ctx), true, READ_ADMISSION, move || {
        let line = crate::publish::Line::Wire(&w);
        let r = admission::step_resolve(&mut case, &line, w.chain_id, &w.registry).and_then(|()| line.open(w.chain_id).and_then(|(net, eps)| admission::step_entries_fast(&mut case, &net, &eps, w.chain_id)));
        Box::new(move |s: &mut Shell| {
            s.admission = case;
            s.read_outcome = Some(r.is_ok());
            s.admission.says = r.err();
        })
    });
}

pub fn judgment_key(who: &str, entry: &str) -> String {
    format!("{}~{entry}", who.to_ascii_lowercase())
}

fn ledger_of(s: &Shell, who: &str) -> Option<Vec<Vec<u8>>> {
    s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(who)).and_then(|p| p.case.ledger.as_ref().map(|(b, _)| b.clone())).or_else(|| (crate::roster::written_address(s.admission.candidate.trim()) == who.to_ascii_lowercase()).then(|| s.admission.ledger.as_ref().map(|(b, _)| b.clone())).flatten())
}

pub fn report_page(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let c = s.admission.clone();
    let (Some(file), Some(hash)) = (c.file.clone(), c.hash.clone()) else { return crate::window::desk::gone(ui) };
    let at = match file.get(key::AT) {
        Some(Value::Int(x)) => s.time_text(*x),
        _ => String::new(),
    };
    let who = crate::roster::written_address(c.candidate.trim());
    let label = c.report.as_ref().map(|r| str_of(r, key::LABEL).to_string()).unwrap_or_default();
    galeed_ui::card::hero(ui, t(Key::ReviewReportTitle), &format!("{} · {at}", crate::window::desk::rail::short(&who)), false, &Key::of_board_label(&label).map(|k| galeed_ui::card::HeroPill { words: t(k).to_string(), tone: if k == Key::AuditStateComplete { galeed_ui::palette::Tone::Ok } else { galeed_ui::palette::Tone::Warn }, live: false }).into_iter().collect::<Vec<_>>());
    let mut raw: Vec<(String, String)> = vec![(t(Key::ReviewHash).to_string(), hash.clone())];
    if let Some(l) = &c.lineage {
        let fin = str_of(l, key::FINAL).to_string();
        let n = |k: &str| match l.get(k) {
            Some(Value::Arr(a)) => a.len().to_string(),
            _ => "0".to_string(),
        };
        let code = if c.code_now.iter().any(|(_, h)| *h == Some(true)) {
            Key::ReviewCodeHas
        } else if c.code_now.iter().any(|(_, h)| h.is_none()) {
            Key::VerdictRefundUnread
        } else {
            Key::ReviewCodeNone
        };
        crate::window::desk::common::section(ui, t(Key::Address), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::ReviewLineageFinal), galeed_ui::card::Show::Short(&fin));
                let _ = fm.info(ui, t(Key::ReviewLineageTrail), galeed_ui::card::Show::Text(&n(key::TRAIL)));
                let _ = fm.info(ui, t(Key::ReviewLineageAttempts), galeed_ui::card::Show::Text(&n(key::ATTEMPTS)));
                let _ = fm.info(ui, t(Key::ReviewCode), galeed_ui::card::Show::Text(t(code)));
            });
        });
        if let Some(seen) = crate::admission::seen(&c) {
            crate::window::desk::rail::status_lines(ui, &seen);
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        raw.push((t(Key::ReviewLineageTrail).to_string(), canon_json(l.get(key::TRAIL).unwrap_or(&Value::Null))));
        if let Some(p) = l.get(key::PENDING).and_then(Value::as_str) {
            raw.push((t(Key::TenureColPending).to_string(), p.to_string()));
        }
        raw.push((t(Key::ReviewLineageAttempts).to_string(), canon_json(l.get(key::ATTEMPTS).unwrap_or(&Value::Null))));
        for (k, has) in &c.code_now {
            raw.push((crate::window::desk::rail::short(k), t(match has {
                Some(true) => Key::ReviewCodeHas,
                Some(false) => Key::ReviewCodeNone,
                None => Key::VerdictRefundUnread,
            }).to_string()));
        }
    }
    if let (Some((entries, root)), Some(r)) = (&c.ledger, &c.report) {
        let diffs = c.basis.as_ref().map(|b| admission::basis_diffs(b, c.declared.as_ref())).unwrap_or_default();
        let lapses = c.lapses.map_or_else(|| t(Key::VerdictRefundUnread).to_string(), |x| format!("{} / {}", x.lapses, x.seats));
        let word = Key::of_board_label(str_of(r, key::LABEL)).map_or("—", t);
        crate::window::desk::common::section(ui, t(Key::NavLogView), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::ReviewLedgerEntries), galeed_ui::card::Show::Text(&entries.len().to_string()));
                let _ = fm.info(ui, t(Key::ReviewPullDocs), galeed_ui::card::Show::Text(&c.docs.len().to_string()));
                let _ = fm.info(ui, t(Key::PageAudit), galeed_ui::card::Show::Text(word));
                let _ = fm.info(ui, t(Key::ReviewAuditDiffs), galeed_ui::card::Show::Text(&fill1(Key::ReviewAuditDiffsN, &diffs.len().to_string())));
                let _ = fm.info(ui, t(Key::ReviewLapses), galeed_ui::card::Show::Text(&lapses));
                let quotes = c.lapses.unwrap_or_default();
                for (key, n) in [(Key::QualityQuotesApart, quotes.apart), (Key::QualityQuotesUnread, quotes.unread)].into_iter().filter(|(_, n)| *n > 0) {
                    fm.note(ui, &fill1(key, &n.to_string()));
                }
            });
        });
        let void = admission::void_rows(r, &c.code_now);
        if !void.is_empty() {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, &fill1(Key::ReviewVoid, &void.len().to_string()));
            for v in &void {
                raw.push((str_of(v, key::ADDRESS).to_string(), format!("{}–{} · {}", v.get(key::FROM_BLOCK).map(canon_json).unwrap_or_default(), v.get(key::TO_BLOCK).map(canon_json).unwrap_or_default(), canon_json(v.get(key::HASHES).unwrap_or(&Value::Null)))));
            }
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        raw.push((t(Key::DoorRootResolved).to_string(), root.clone()));
        raw.push((t(Key::ReviewAuditBasis).to_string(), canon_json(c.basis.as_ref().unwrap_or(&Value::Null))));
    }
    let bytes = c.ledger.as_ref().map(|(b, _)| b.clone()).unwrap_or_default();
    let versions = crate::gcases::versions_of_ledger(&bytes);
    let personal: Vec<&crate::amanah::Version> = versions.iter().rev().filter(|v| v.track == galeed_cli::names::TRACK_PERSONAL).collect();
    let cols = [galeed_ui::own::table::Col::new(t(Key::Version)), galeed_ui::own::table::Col::new(t(Key::ColSeq)), galeed_ui::own::table::Col::new(t(Key::PrecedentVenue))];
    let row_of = |i: usize| {
        let v = personal[i];
        let name = fill1(Key::GuildVersion, &(v.version as usize).to_string());
        let venues = crate::watch::declared(&v.body, &v.track).len();
        vec![if i == 0 { galeed_ui::own::table::Cell::Two(name, t(Key::StudioBoundCurrent).to_string()) } else { galeed_ui::own::table::Cell::Text(name) }, galeed_ui::own::table::Cell::Seq(v.seq), galeed_ui::own::table::Cell::Mono(venues.to_string())]
    };
    let generation = crate::window::desk::common::gen_of(s, (&who, personal.len()));
    if let Some(i) = crate::window::desk::common::section(ui, &fill1(Key::ReviewPastCovenants, &personal.len().to_string()), "", |ui| crate::window::desk::common::past_table(ui, "admission.covenants", &cols, generation, personal.len(), row_of, true, t(Key::StudioBoundNone), &[]).0) {
        s.push(crate::desk_nav::Frame::MemberCovenant(format!("{who}~{}", personal[i].entry_id)));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let judgments = crate::gcases::judgments_of(&crate::gcases::entries_of(&bytes));
    let cols = [galeed_ui::own::table::Col::new(t(Key::ColCase)), galeed_ui::own::table::Col::new(t(Key::ColSeq)), galeed_ui::own::table::Col::new(t(Key::RailVerdicts))];
    let row_of = |i: usize| {
        let j = &judgments[i];
        let rung = j.rung.map_or_else(|| "—".to_string(), |r| fill1(Key::VerdictRungN, &r.to_string()));
        vec![galeed_ui::own::table::Cell::Short(crate::window::desk::rail::short(&j.case_id)), galeed_ui::own::table::Cell::Seq(j.seq), galeed_ui::own::table::Cell::Text(rung)]
    };
    let generation = crate::window::desk::common::gen_of(s, (&who, judgments.len()));
    if let Some(i) = crate::window::desk::common::section(ui, &fill1(Key::ReviewPastJudgments, &judgments.len().to_string()), "", |ui| crate::window::desk::common::past_table(ui, "admission.judgments", &cols, generation, judgments.len(), row_of, true, t(Key::ReviewJudgmentsNone), &[]).0) {
        s.push(crate::desk_nav::Frame::Judgment(judgment_key(&who, &judgments[i].entry_id)));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, "", "", |ui| galeed_ui::card::card(ui, |ui| {
        galeed_ui::paint::text(ui, &t(Key::ReviewConclusion), galeed_ui::tokens::Type::Body, galeed_ui::palette::c(galeed_ui::palette::C::Ink));
        galeed_ui::input::area_hint(ui, &mut s.admission.conclusion, 3, "");
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    super::roster::details(ui, "review.report.details", &raw);
    let carry = crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::ReviewCarry), galeed_ui::button::Role::Primary, !s.worker.busy()).clicked());
    if carry {
        let kept = file.get(key::CONCLUSION).and_then(Value::as_str).unwrap_or_default().to_string();
        if kept != s.admission.conclusion {
            if let Err(e) = crate::desk_action::file_admission(s, guild.to_string()) {
                s.admission.says = Some(e.clone());
                s.fail(crate::actions::Refusal::named(e));
                return;
            }
        }
        let c = s.admission.clone();
        match s.roster.draft.clone().ok_or_else(|| "roster-draft".to_string()).and_then(|mut d| admission::carry(&mut d, &c).map(|()| d)) {
            Ok(d) => {
                s.roster.draft = Some(d);
                s.toast.say(t(Key::ReviewCarried));
                s.go(crate::state::Page::Guild);
                s.roster.section = crate::window::desk::roster::SECTION_PUBLISH;
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
}

pub fn judgment_page(ui: &mut egui::Ui, s: &mut Shell, which: &str) {
    let Some((who, entry)) = which.split_once('~') else { return crate::window::desk::gone(ui) };
    let Some(bytes) = ledger_of(s, who) else { return crate::window::desk::gone(ui) };
    let judgments = crate::gcases::judgments_of(&crate::gcases::entries_of(&bytes));
    let Some(j) = judgments.into_iter().find(|j| j.entry_id.eq_ignore_ascii_case(entry)) else { return crate::window::desk::gone(ui) };
    let seat = s.quality.profiles.iter().flat_map(|p| p.seats.iter()).find(|(_, x)| x.case_id.eq_ignore_ascii_case(&j.case_id)).map(|(_, x)| x.clone());
    let title = match seat.as_ref().filter(|x| !x.parties.is_empty()) {
        Some(x) => x.parties.iter().map(|a| crate::window::desk::rail::short(a)).collect::<Vec<_>>().join(" × "),
        None => crate::window::desk::rail::short(&j.case_id),
    };
    galeed_ui::card::hero(ui, &title, &format!("{} · {}", t(Key::VerdictPaper), super::gstats::member_name(s, who)), false, &[]);
    let rung = j.rung.map_or_else(|| "—".to_string(), |r| fill1(Key::VerdictRungN, &r.to_string()));
    let split = match (j.rung, j.seat, seat.as_ref()) {
        (Some(x), Some(n), Some(st)) if st.state_name == galeed_venue::seat::STATES[2] => crate::outcome::ruled_rows(s, Some(ui.ctx()), &j.contract, &j.case_id, n, x, &st.token),
        _ => Vec::new(),
    };
    galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.info(ui, t(Key::RailVerdicts), galeed_ui::card::Show::Text(&rung));
        for (k, v) in &split {
            let _ = fm.info(ui, k, galeed_ui::card::Show::Text(v));
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::ReviewJudgmentText), "", |ui| galeed_ui::card::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for line in j.verdict_md.lines() {
            ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::tokens::Type::Body.font()).color(galeed_ui::palette::c(galeed_ui::palette::C::Ink))).wrap());
        }
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let raw = vec![(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(j.case_id.clone())), (t(Key::PrecedentVenue), galeed_ui::kv::Val::mono(j.contract.clone())), (t(Key::WizardStepSeat), galeed_ui::kv::Val::mono(j.seat.map_or_else(|| "—".to_string(), |x| x.to_string()))), (t(Key::DetailPick), galeed_ui::kv::Val::mono(j.entry_id.clone()))];
    crate::window::common::details_card(ui, "judgment.raw", &raw);
}

const READ_ADMISSION: crate::desk_task::Read = crate::desk_task::Read::Admission;
