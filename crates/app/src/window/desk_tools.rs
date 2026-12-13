use crate::lang::{t, fill1, Key};
use crate::state::{Shell, SEATS};
use galeed_ui::own::table::{Cell, Col};

pub const SECTIONS: [&str; 4] = ["tools.verifiers", "archive.title", "tools.referral", "tools.addrbook"];
pub const ARCHIVE_AT: usize = 1;
pub const REFERRAL_AT: usize = 2;
pub const DUES_AT: usize = 3;
pub const BOOK_AT: usize = 3;
pub const GUILD_BOOK_AT: usize = 4;
pub const GUILD_SECTIONS: [&str; 5] = ["tools.verifiers", "seatreport.title", SECTIONS[REFERRAL_AT], "tools.dues", SECTIONS[BOOK_AT]];

pub fn book_at(s: &Shell) -> bool {
    let guild = s.seat == SEATS[1];
    let at = s.tools_at.min(if guild { GUILD_SECTIONS.len() } else { SECTIONS.len() } - 1);
    at == if guild { GUILD_BOOK_AT } else { BOOK_AT }
}

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    if inner_page(ui, s) {
        return;
    }
    if s.seat == SEATS[1] {
        return guild(ui, s);
    }
    let labels: Vec<&str> = SECTIONS.iter().map(|k| super::member(Key::of_said(k))).collect();
    let mut at = s.tools_at.min(SECTIONS.len() - 1);
    crate::window::desk::common::tabs(ui, "tools", &labels, &[], &mut at);
    s.tools_at = at;
    match s.tools_at {
        ARCHIVE_AT => archive(ui, s),
        REFERRAL_AT => crate::window::desk::referral::show(ui, s),
        BOOK_AT => {}
        _ => {
            crate::window::desk::subscriptions::card(ui, s, None);
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            report_check_card(ui, s);
        }
    }
}

fn report_check_card(ui: &mut egui::Ui, s: &mut Shell) {
    let mut go = false;
    let rows = s.desk.report_check.as_ref().map(crate::window::desk::desk::paper_rows).unwrap_or_default();
    crate::window::desk::common::section(ui, t(Key::ReportCheckTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::ReportCheckFile), "", galeed_ui::card::Value::None, |ui| {
                super::pick_inline(ui, &mut s.desk.report_file, crate::platform::Pick::File, t(Key::PickNone));
            });
            for (k, v) in &rows {
                fm.row(ui, k, "", galeed_ui::card::Value::Text(v));
            }
        });
    });
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::DoorCheck), galeed_ui::button::Role::Secondary, !s.desk.report_file.trim().is_empty() && !s.worker.busy()).clicked() {
            go = true;
        }
    });
    if !go {
        return;
    }
    let raw = match crate::desk_action::read_picked(&s.desk.report_file) {
        Ok(b) => b,
        Err(r) => return s.fail(r),
    };
    let (data, me, wire) = (s.data.clone(), s.account().unwrap_or_default(), s.line_first());
    crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::ReportPair, move || {
        let net = crate::publish::net_for(&wire).ok();
        let eps = net.as_ref().and_then(|n| n.endpoints(&[wire.chain_id]).ok());
        let line = net.as_ref().zip(eps.as_ref());
        let got = crate::dispatching::report_check(&data, &me, raw, |note| galeed_cli::papers::door_current(line, wire.chain_id, note));
        Box::new(move |s: &mut Shell| s.desk.report_check = Some(got))
    });
}

fn guild(ui: &mut egui::Ui, s: &mut Shell) {
    let labels: Vec<&str> = GUILD_SECTIONS.iter().map(|k| super::member(Key::of_said(k))).collect();
    let mut at = s.tools_at.min(GUILD_SECTIONS.len() - 1);
    crate::window::desk::common::tabs(ui, "tools.guild", &labels, &[], &mut at);
    s.tools_at = at;
    let Some(guild) = s.account() else { return };
    if at == 0 {
        match s.roster.draft.clone() {
            Some(mut d) => {
                crate::window::desk::panel::verifiers_card(ui, s, &guild, &mut d);
                s.roster.draft = Some(d);
            }
            None => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::ToolsVerifiersNoRoster)),
        }
    } else if at == REFERRAL_AT {
        crate::window::desk::referral::show(ui, s);
    } else if at == DUES_AT {
        crate::window::desk::dues::show(ui, s);
    } else if at == GUILD_BOOK_AT {
    } else {
        crate::window::desk::ghome::report_card(ui, s, &guild);
        crate::window::desk::ghome::confirm_report(ui.ctx(), s, &guild);
    }
}

fn inner_page(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    let guild = s.seat == SEATS[1];
    let at = s.tools_at.min(if guild { GUILD_SECTIONS.len() } else { SECTIONS.len() } - 1);
    match s.nav.top(crate::state::Page::Tools) {
        Some(crate::desk_nav::Frame::Referral(_)) if at == REFERRAL_AT => crate::window::desk::referral::show(ui, s),
        _ => return false,
    }
    true
}

pub struct ArchiveRow {
    pub copy: String,
    pub backups: Result<Vec<galeed_store::global::BackupRow>, String>,
}

pub fn archive_rows(s: &Shell) -> Vec<ArchiveRow> {
    galeed_store::places::dossier_copies(&s.data).into_iter().map(|copy| ArchiveRow { backups: crate::actions::backups_holding(&s.data, &copy), copy }).collect()
}

fn archive(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = s.account() else { return };
    let now = super::now();
    if s.ledger.is_none() {
        s.read_ledger();
    }
    let got = s.ledger.as_ref().map(|l| l.rows().map(<[crate::ledger::Row]>::to_vec));
    let read = matches!(got, Some(Ok(_)));
    if let Some(Err(e)) = &got {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(e.to_string())), "", &e.to_string());
    }
    let rows = got.and_then(Result::ok).unwrap_or_default();
    let held = crate::dossier::holdings(&s.data, &me, &rows);
    let due = crate::dossier::queue(&held, now);
    let rule = crate::dossier::rule_now(&rows);
    let mut arm = false;
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::RosterColExpires)), Col::new(t(Key::ArchiveColRule))];
    let zone = s.zone();
    let generation = crate::window::desk::common::gen_of(s, (due.len(), &rule));
    let empty = if !read { t(Key::SetNotRead) } else { t(if rule == "none" { Key::ArchiveDueNoRule } else { Key::ArchiveDueNone }) };
    crate::window::desk::common::section(ui, &fill1(Key::ArchiveDue, &(due.len()).to_string()), "", |ui| {
        crate::window::desk::common::rows(ui, "archive.due", &cols, true, false, empty, generation, due.len(), |i| vec![Cell::Short(short(&due[i].case_id)), Cell::Mono(crate::clock::time_text(due[i].due, zone)), Cell::Note(rule.clone())]);
        if !due.is_empty() {
            ui.add_space(galeed_ui::tokens::S2);
            galeed_ui::fold::fold(ui, "archive.due.raw", t(Key::ToastDetail), |ui| {
                for h in &due {
                    galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::mono(&h.case_id))]);
                }
            });
            ui.add_space(galeed_ui::tokens::S3);
            arm = crate::window::desk::keys::write_key(ui, t(Key::ArchiveDestroy), galeed_ui::button::Role::Guide, true).clicked();
        }
    });
    if arm {
        s.archive_confirm = true;
    }
    if s.archive_confirm {
        let copies: usize = due.len();
        let mut held_in: Vec<String> = Vec::new();
        let mut unread = false;
        for h in &due {
            match crate::actions::backups_holding(&s.data, &galeed_store::places::copy_id(&h.case_id, &h.manifest)) {
                Err(_) => unread = true,
                Ok(rows) => {
                    for b in rows {
                        let line = crate::clock::time_text(b.at, s.zone());
                        if !held_in.contains(&line) {
                            held_in.push(line);
                        }
                    }
                }
            }
        }
        let rows = vec![
            (t(Key::ColCase).to_string(), fill1(Key::ArchiveConfirmCopies, &(copies).to_string())),
            (t(Key::ArchiveConfirmLeft).to_string(), t(Key::ArchiveConfirmLeftSays).to_string()),
            (t(Key::ArchiveConfirmInBackups).to_string(), if unread { t(Key::SetNotRead).to_string() } else if held_in.is_empty() { t(Key::Nothing).to_string() } else { held_in.join(" · ") }),
        ];
        let c = crate::window::desk::sheets::Confirm { id: "archive.destroy", title: t(Key::ArchiveDestroy), rows: &rows, note: Some((t(Key::ArchiveConfirmBackups), false)), cancel: t(Key::CfBack), go: t(Key::ArchiveDestroyGo), enabled: !due.is_empty(), ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.archive_confirm = false;
                let _ = now;
                match crate::desk_action::destroy_held(s, me.to_string(), due.clone()) {
                    Ok((done, failed)) if failed.is_empty() => s.toast.say(fill1(Key::ArchiveDestroyed, &(done.len()).to_string())),
                    Ok((_, failed)) => s.fail(crate::actions::Refusal::named(failed.join(" "))),
                    Err(e) => s.fail(crate::actions::Refusal::named(e)),
                }
                crate::desk_trace::mark(galeed::marks::Feature::J9);
            }
            Some(false) => s.archive_confirm = false,
            None => {}
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let copies = archive_rows(s);
    let cols = [Col::new(t(Key::ArchiveColCopies)), Col::new(t(Key::BackupConfirmFile))];
    let generation = crate::window::desk::common::gen_of(s, copies.len());
    crate::window::desk::common::section(ui, t(Key::ArchiveTitle), "", |ui| {
        crate::window::desk::common::rows(ui, "archive.copies", &cols, true, false, t(Key::ArchiveEmpty), generation, copies.len(), |i| vec![Cell::Mono(short(&copies[i].copy)), Cell::Note(copies[i].backups.as_ref().map_or_else(|_| t(Key::SetNotRead).to_string(), |b| fill1(Key::ArchiveBackups, &b.len().to_string())))]);
        if !copies.is_empty() {
            ui.add_space(galeed_ui::tokens::S2);
            galeed_ui::fold::fold(ui, "archive.copies.raw", t(Key::ToastDetail), |ui| {
                for r in &copies {
                    galeed_ui::kv::kv(ui, &[(t(Key::ArchiveColCopies), galeed_ui::kv::Val::mono(&r.copy))]);
                }
            });
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let got = crate::dossier::records(&s.data, &me);
    let records = got.clone().unwrap_or_default();
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::ArchiveColAt)), Col::new(t(Key::ArchiveColCopies))];
    let zone = s.zone();
    let generation = crate::window::desk::common::gen_of(s, records.len());
    crate::window::desk::common::section(ui, &fill1(Key::ArchiveRecords, &(records.len()).to_string()), "", |ui| {
        if let Err(e) = &got {
            super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(e.clone())), "", e);
        }
        let _ = crate::window::desk::common::past_table(ui, "archive.records", &cols, generation, records.len(), |i| vec![Cell::Short(short(&records[i].case_id)), Cell::Mono(crate::clock::time_text(records[i].at, zone)), Cell::Note(fill1(Key::VerdictFilesN, &(records[i].copies).to_string()))], false, super::unread_or(got.is_ok(), Key::ArchiveRecordsNone), &[]);
        if !records.is_empty() {
            ui.add_space(galeed_ui::tokens::S2);
            galeed_ui::fold::fold(ui, "archive.records.raw", t(Key::ToastDetail), |ui| {
                for d in &records {
                    galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::mono(&d.case_id))]);
                }
            });
        }
    });
    crate::desk_trace::mark(galeed::marks::Feature::J9);
}

fn short(a: &str) -> String {
    super::elide(a, 14, 8, 4)
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_tools_cells_tests.rs"]
mod desk_tools_cells_tests;
