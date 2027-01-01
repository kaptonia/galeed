use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, with_detail, Key};

use crate::state::{Page, Shell};
use galeed_ui::mark::Mark;
use crate::ledger::Lamp;

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    let reread = top(ui, s);
    rest(ui, s, &Family::default(), reread);
}

#[derive(Clone, Default)]
pub struct Family {
    pub lines: usize,
    pub covers_unanchored: bool,
    pub missed: Vec<Missed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missed {
    pub words: String,
    pub next: String,
    pub raw: String,
}

impl Missed {
    fn of(words: String, why: &str) -> Missed {
        let next = crate::window::desk_shell::next_step(&crate::actions::Refusal::named(why.to_string())).to_string();
        Missed { words, next, raw: why.to_string() }
    }
}

pub fn missed(s: &Shell, family: &Family) -> Vec<Missed> {
    let said = |why: &str| super::refusal_sentence(&crate::actions::Refusal::named(why.to_string()));
    let mut out: Vec<Missed> = Vec::new();
    if s.seat == crate::state::SEATS[0] {
        match s.chain_says.as_ref() {
            Some(why) if !super::cases::is_state(why) => out.push(Missed::of(said(why), why)),
            Some(_) => {}
            None => out.extend(s.chains_unread.iter().map(|(_, name, why)| Missed::of(with_detail(name, said(why)), why))),
        }
    }
    out.extend(s.duty_extra.says.iter().filter(|k| !crate::desk_fault::is_state(k)).map(|k| Missed::of(words_of(s, k), k.split_once(crate::lang::DETAIL_JOIN).map_or(k.as_str(), |(_, why)| why))));
    out.extend(s.net_failed.iter().filter(|(read, _)| *read != Some(crate::deskcore::cases::READ_CHAIN)).map(|(_, r)| Missed { words: super::refusal_sentence(r), next: crate::window::desk_shell::next_of(r, true).to_string(), raw: crate::deskcore::raw_of(r) }));
    if s.book_unread {
        out.push(Missed { words: t(Key::AlertsBookUnreadable).to_string(), next: String::new(), raw: crate::notify::NOTIFIED_FILE.to_string() });
    }
    out.extend(family.missed.iter().cloned());
    let mut seen: Vec<String> = Vec::new();
    out.retain(|m| !seen.contains(&m.words) && { seen.push(m.words.clone()); true });
    out
}

pub fn top(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    if s.seat == crate::state::SEATS[1] {
        s.sync_guild();
    }
    if s.notified.is_none() {
        read(s);
    }
    let reread = super::head_as(ui, s, &[(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary)]) == Some(0);
    if !s.send_failed.is_empty() {
        let said: Vec<String> = s.send_failed.iter().map(|k| words_of(s, k)).collect();
        super::fault(ui, super::Unread::detailed(Key::AlertsStatusError, said.join(STATUS_JOIN), &crate::actions::Refusal::named(s.send_failed.join(STATUS_JOIN))));
    }
    reread
}

pub fn shown(s: &Shell, family: &Family) -> usize {
    usize::from(s.delegated_now().is_some()) + s.duty.iter().filter(|r| !(family.covers_unanchored && r.item == crate::duty::Item::Unanchored)).count() + s.deferred.len()
}

pub fn rest(ui: &mut egui::Ui, s: &mut Shell, family: &Family, reread: bool) {
    let missed = missed(s, family);
    let unread = !missed.is_empty() || (s.seat == crate::state::SEATS[0] && s.audit.says.is_some());
    let quiet = family.lines == 0 && shown(s, family) == 0 && !unread;
    if quiet {
        all_clear(ui);
    } else if shown(s, family) > 0 || !missed.is_empty() {
        if family.lines > 0 {
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        duty_list(ui, s, family, &missed);
    }
    delegation_ask(ui, s);
    if s.seat == crate::state::SEATS[0] {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        audit_section(ui, s);
    }
    if s.seat == crate::state::SEATS[1] {
        if let Some(guild) = s.account() {
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            super::ghome::silence_card(ui, s, &guild);
            super::ghome::options_sheet(ui.ctx(), s, &guild);
        }
    }
    if !quiet {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        details(ui, s, &missed);
    }
    if reread && !s.locked() {
        read(s);
        let now = crate::window::desk::now();
        s.duty_refresh(now, Some(crate::work::Window::handle(ui.ctx())), true);
        s.remind(now);
    }
}

fn all_clear(ui: &mut egui::Ui) {
    const MARK: f32 = 40.0;
    galeed_ui::card::card_pad(ui, egui::vec2(20.0, 44.0), |ui| {
        let w = ui.available_width();
        let text = galeed_ui::paint::galley(ui, t(Key::AlertsNone), galeed_ui::tokens::Type::Body, c(C::Ink2));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, MARK + 10.0 + text.size().y), egui::Sense::hover());
        galeed_ui::mark::paint_mark(ui.ctx(), ui.painter(), egui::pos2(rect.center().x, rect.top() + MARK / 2.0), Mark::Ok, MARK);
        ui.painter().galley(egui::pos2(rect.center().x - text.size().x / 2.0, rect.top() + MARK + 10.0), text, c(C::Ink2));
    });
}

fn delegation_ask(ui: &mut egui::Ui, s: &mut Shell) {
    if !s.delegation_ask {
        return;
    }
    let Some(to) = s.delegated_now().map(str::to_string) else {
        s.delegation_ask = false;
        return;
    };
    let key = s.key().unwrap_or_default().to_string();
    let rows = vec![
        (t(Key::PointAnchorKey).to_string(), crate::window::desk::rail::short(&key)),
        (t(Key::IdDeleteEffect).to_string(), t(Key::DelegationEffect).to_string()),
        (t(Key::StampGas).to_string(), t(Key::DelegationGas).to_string()),
    ];
    let raw = vec![(t(Key::PointAnchorKey).to_string(), key), (t(Key::DelegationTo).to_string(), to)];
    let go = t(Key::DelegationClear);
    let cf = crate::window::desk::sheets::Confirm { id: "delegation.ask", title: go, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go, enabled: !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ui.ctx(), &cf) {
        Some(true) => {
            s.delegation_ask = false;
            let what = crate::work::Signing::ClearDelegation { wire: s.line_first() };
            crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
        Some(false) => s.delegation_ask = false,
        None => {}
    }
}

pub use crate::deskcore::alerts::STATUS_JOIN;

fn words_of(s: &Shell, k: &str) -> String {
    if let Some(own) = Key::of_said(k) {
        return t(own).to_string();
    }
    match k.split_once(':') {
        Some((a, b)) if Key::of_said(a).is_some() => with_detail(&super::said(a), words_of(s, b)),
        _ if crate::lang::who_of_detail(k).is_some() => super::detail_words(k),
        _ => super::refusal_sentence(&crate::actions::Refusal::named(k.to_string())),
    }
}

pub(crate) fn with_reason(subject: String, r: &crate::duty::Row) -> String {
    let head = r.detail.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default();
    let reason = !(r.item == crate::duty::Item::PoolCheck && r.subject == crate::duty::POOL_UNREAD)
        && (crate::actions::refusal_key(head).is_some() || Key::of_said(head).is_some() || super::carried_name(&crate::actions::Refusal::named(r.detail.clone())).is_some());
    if !reason {
        return subject;
    }
    let why = super::refusal_sentence(&crate::actions::Refusal::named(r.detail.clone()));
    if subject.is_empty() { why } else { format!("{subject}{STATUS_JOIN}{why}") }
}

fn seat_of(s: &Shell, r: &crate::duty::Row) -> Option<usize> {
    let (id, seat) = r.case.as_ref()?;
    let here = |i: &usize| s.seats[*i].case_id.eq_ignore_ascii_case(id) && seat.is_none_or(|n| s.seats[*i].seat == n);
    let on = |i: &usize| r.chain.is_none_or(|c| s.seat_items.get(*i).is_some_and(|it| it.chain_id == c));
    (0..s.seats.len()).filter(here).find(on).or_else(|| (0..s.seats.len()).find(here))
}

fn subject_words(s: &Shell, r: &crate::duty::Row, _labels: &[(String, String)], names: &crate::window::desk::cases::CaseNames) -> String {
    if r.item == crate::duty::Item::PoolCheck && r.subject == crate::duty::POOL_UNREAD {
        return super::refusal_sentence(&crate::actions::Refusal::named(r.detail.clone()));
    }
    if r.item == crate::duty::Item::Engaged {
        return format!("{}{STATUS_JOIN}{}", r.subject, r.detail);
    }
    if let Some((i, x)) = seat_of(s, r).and_then(|i| Some((i, s.seats.get(i)?))) {
        let named = format!("{} · {}", names.at(i), crate::window::desk::cases::seat_word(x));
        return if r.quote_apart { format!("{}{STATUS_JOIN}{named}", t(Key::QuoteNotOwn)) } else { named };
    }
    let head = r.subject.split(':').next().unwrap_or_default();
    if !head.starts_with("0x") {
        return String::new();
    }
    if let Some(e) = s.ledger.as_ref().and_then(|l| l.rows().ok()).and_then(|rows| rows.iter().find(|e| e.entry_id == head).cloned()) {
        return super::ledger::named_line(&e);
    }
    crate::window::desk::rail::short(head)
}

fn duty_list(ui: &mut egui::Ui, s: &mut Shell, family: &Family, missed: &[Missed]) {
    let chain = s.chain_now.known().then(|| s.chain_now.secs());
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let names = crate::window::desk::cases::CaseNames::of(s, &labels);
    let mut open: Option<crate::duty::Row> = None;
    let book_n = s.notified.as_ref().map_or(0, |b| b.notified.len());
    let mut clear = false;
    galeed_ui::card::form(ui, |ui, fm| {
        if s.delegated_now().is_some() {
            clear = fm.big(ui, Some(Mark::Bad), t(Key::DelegationTitle), t(Key::DelegationSays), Some("")).clicked();
        }
        for r in s.duty.iter().filter(|r| !(family.covers_unanchored && r.item == crate::duty::Item::Unanchored)) {
            let name = t(r.item.title());
            let when = match (r.due, chain) {
                (Some(d), Some(now)) if now < d => with_detail(t(Key::DutyDueLeft), s.duration_text(d - now)),
                (Some(d), Some(now)) => with_detail(t(Key::DutyDueOver), s.duration_text(now - d)),
                (Some(_), None) => t(Key::DutyDueUnread).to_string(),
                (None, _) if r.count > 0 || r.subject == crate::duty::POOL => crate::notify::gap_line(r.item.act(), r.count),
                (None, _) => String::new(),
            };
            let mark = match (r.due, chain) {
                (Some(d), Some(now)) if now >= d => Mark::Bad,
                _ => Mark::Warn,
            };
            let page = r.item.page();
            let leads = page != Page::Alerts;
            let value = if leads { galeed_ui::card::Value::NavWith(&when) } else { galeed_ui::card::Value::Text(&when) };
            let note = with_reason(subject_words(s, r, &labels, &names), r);
            if fm.row_with(ui, Some(mark), name, &note, value, |_| {}).clicked() && leads {
                open = Some(r.clone());
            }
        }
        for m in missed {
            fm.row_with(ui, Some(Mark::Warn), &fill1(Key::SetReadFailedNow, &m.words), &m.next, galeed_ui::card::Value::None, |_| {});
        }
        for line in &s.deferred {
            fm.row_with(ui, Some(Mark::Warn), &with_detail(t(Key::AlertsDeferred), line), "", galeed_ui::card::Value::None, |_| {});
        }
    });
    let status = if s.send_failed.is_empty() { t(Key::AlertsStatusOk) } else { t(Key::AlertsStatusError) };
    galeed_ui::card::group_foot(ui, &format!("{status} · {} · {}", fill1(Key::AlertsSaid, &(book_n).to_string()), fill1(Key::AlertsDeferredN, &(s.deferred.len()).to_string())));
    if clear {
        s.delegation_ask = true;
    }
    if let Some(r) = open {
        pressed(s, &r);
    }
}

pub(crate) fn pressed(s: &mut Shell, r: &crate::duty::Row) {
    let page = r.item.page();
    match (page == Page::Cases).then(|| seat_of(s, r)).flatten() {
        Some(i) => crate::window::desk::cases::open_case(s, i),
        None => s.go(page),
    }
    if let Some(target) = crate::engaged::target_in(&r.key) {
        s.roster.section = super::roster::SECTION_ENGAGE;
        s.push(crate::desk_nav::Frame::Engaged(target.to_string()));
    }
    crate::desk_trace::mark(galeed::marks::Feature::P2);
}

fn audit_section(ui: &mut egui::Ui, s: &mut Shell) {
    let state = s.audit.state();
    let (mut rescan, mut fix_basis) = (false, false);
    let report = s.audit.report.clone();
    let says = s.audit.says.clone();
    crate::window::desk::common::section(ui, t(Key::AuditTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let last = if s.audit.last == 0 { t(Key::U3AuditChipNever).to_string() } else { s.time_text(s.audit.last) };
            fm.row_with(ui, None, t(Key::AuditLast), "", galeed_ui::card::Value::None, |ui| {
                galeed_ui::paint::text(ui, &last, galeed_ui::tokens::Type::Mono, c(C::Ink2));
            });
            if let Some(why) = says.as_ref() {
                super::fault(ui, super::ledger::audit_unread(why));
            }
            fm.row_with(ui, None, t(Key::AuditState), "", galeed_ui::card::Value::None, |ui| {
                if let Some(entry) = state.entry() {
                    if crate::window::desk::keys::key(ui, &super::said(entry), galeed_ui::button::Role::Secondary, true).clicked() {
                        rescan = entry == crate::audit::ENTRY_RESCAN;
                        fix_basis = entry == crate::audit::ENTRY_FIX_BASIS;
                    }
                }
                galeed_ui::states::okline(ui, crate::window::desk::common::mark_of(lamp_shown(&s.audit)), &if s.audit.read_short() { t(Key::ReadShort).to_string() } else if state == crate::audit::State::Complete { s.audit.lone.beside(t(state.sentence())) } else { t(state.sentence()).to_string() });
            });
            if let Some(why) = says.as_ref() {
                fm.note(ui, &crate::lang::fill1(Key::SetReadFailedNow, &super::ledger::audit_words(why)));
            }
            if let Some(r) = report.as_ref() {
                let n = match r.get(galeed::tokens::Key::Entries.as_str()) {
                    Some(galeed::json::Value::Int(n)) => n.to_string(),
                    _ => "?".to_string(),
                };
                fm.row_with(ui, None, t(Key::AuditCountBasis), "", galeed_ui::card::Value::None, |ui| {
                    galeed_ui::paint::text(ui, &crate::lang::with_detail(&fill1(Key::U3EntriesCount, &n), crate::auditx::basis_said(r)), galeed_ui::tokens::Type::Body, c(C::Ink2));
                });
                let g = crate::audit::gaps(r);
                let unproven = crate::audit::unproven(r);
                let (ours, theirs) = crate::audit::unknown_types(r);
                let rows = [
                    (Key::AuditGaps, g.seq_gap.is_empty() && g.missing.is_empty(), format!("{} {} · {} {}", t(Key::AuditGapsSeq), g.seq_gap.len(), t(Key::AuditGapsMissing), g.missing.len())),
                    (Key::U3AuUnavailable, unproven.is_empty(), format!("{} {}", t(Key::U3AuUnproven), unproven.len())),
                    (Key::KindOther, theirs.is_empty(), format!("{} {} · {} {}", t(Key::AuditUnknownOurs), ours.iter().map(|(_, n)| n).sum::<usize>(), t(Key::AuditUnknownTheirs), theirs.iter().map(|(_, n)| n).sum::<usize>())),
                ];
                for (key, fine, line) in rows {
                    fm.row_with(ui, None, t(key), "", galeed_ui::card::Value::None, |ui| {
                        galeed_ui::states::okline(ui, if fine { Mark::Ok } else { Mark::Warn }, &line);
                    });
                }
            }
        });
    });
    if rescan {
        crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Rescan);
        crate::desk_trace::mark(galeed::marks::Feature::J13);
    }
    if fix_basis {
        s.go(Page::Studio);
    }
}

pub(crate) fn waits_on(s: &Shell, id: &str) -> String {
    let id = id.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default();
    let book = s.ledger.as_ref();
    let sent = book.and_then(|l| l.rows().ok()).and_then(|rows| rows.iter().find(|r| r.entry_id.eq_ignore_ascii_case(id))).and_then(|r| r.anchor_chain);
    let mut on: Vec<u64> = book.map(|l| l.waits.iter().filter(|(h, c)| h.eq_ignore_ascii_case(id) && *c != 0).map(|(_, c)| *c).collect()).unwrap_or_default();
    if on.is_empty() {
        on.extend(sent.or_else(|| s.seat_chain()));
    }
    on.dedup();
    on.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect::<Vec<_>>().join(t(Key::ListJoin))
}

pub(crate) fn types_said(s: &Shell, report: &galeed::json::Value) -> Vec<(String, String, String)> {
    let (ours, theirs) = crate::audit::unknown_types(report);
    let held = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or_default();
    let kind = galeed_payout::KIND;
    let mut out: Vec<(String, String, String)> = Vec::new();
    for id in crate::audit::entries_of(report, kind).into_iter().filter(|_| ours.iter().any(|(ty, _)| ty == kind)) {
        let said = held.iter().find(|e| e.entry_id.eq_ignore_ascii_case(id)).map_or_else(|| crate::window::desk::rail::short(id), super::ledger::named_line);
        out.push((super::ledger::kind_line(kind), said, id.to_string()));
    }
    out.extend(ours.iter().filter(|(ty, _)| ty != kind).map(|(ty, n)| (super::ledger::kind_line(ty), n.to_string(), String::new())));
    out.extend(theirs.iter().map(|(ty, n)| (t(Key::KindOther).to_string(), format!("{ty} · {n}"), String::new())));
    out
}

fn details(ui: &mut egui::Ui, s: &mut Shell, missed: &[Missed]) {
    let book = s.notified.clone().unwrap_or_default();
    let report = s.audit.report.clone();
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let names = crate::window::desk::cases::CaseNames::of(s, &labels);
    let line = |fm: &mut galeed_ui::card::Form, ui: &mut egui::Ui, title: &str, note: &str, whole: &str| {
        let r = fm.row_with(ui, None, title, note, galeed_ui::card::Value::None, |_| {});
        if !whole.is_empty() && whole != note {
            let _ = galeed_ui::layer::tip(r, whole.to_string());
        }
    };
    let short = |subject: &str| match subject.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default() {
        head if head.starts_with("0x") => crate::window::desk::rail::short(head),
        head => head.to_string(),
    };
    let placed = |record: bool, words: String, subject: &str| match record.then(|| waits_on(s, subject)).filter(|w| !w.is_empty()) {
        Some(on) => format!("{on}{STATUS_JOIN}{words}"),
        None => words,
    };
    galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.fold(ui, "alerts.raw", t(Key::SetEvidence), "", |ui, fm| {
            for m in missed {
                line(fm, ui, t(Key::SetNotRead), &m.raw, &m.raw);
            }
            for r in &s.duty {
                let from = crate::window::desk::member(crate::lang::Key::of_duty_src(&(r.source)));
                let words = subject_words(s, r, &labels, &names);
                let subject = if words.is_empty() { short(&r.subject) } else { words };
                let subject = placed(r.item == crate::duty::Item::Unanchored, subject, &r.subject);
                line(fm, ui, t(r.item.title()), &format!("{from} · {subject}"), &r.subject);
            }
            for (seat, what) in crate::duty::NOT_HERE {
                if s.seat == seat {
                    line(fm, ui, &crate::window::desk::member(crate::lang::Key::of_duty_not_here(&(what))), "", "");
                }
            }
            line(fm, ui, &fill1(Key::AlertsSaid, &(book.notified.len()).to_string()), "", "");
            for key in &book.notified {
                let mut parts = key.splitn(2, crate::lang::DETAIL_JOIN);
                let item = parts.next().unwrap_or_default();
                let matter = crate::lang::Key::of_duty_item(item).unwrap_or(Key::RefusalOther);
                let subject = parts.next().unwrap_or_default();
                line(fm, ui, t(matter), &placed(item == crate::duty::Item::Unanchored.name(), short(subject), subject), subject);
            }
            if let Some(r) = report.as_ref() {
                let g = crate::audit::gaps(r);
                for (id, at) in &g.seq_gap {
                    line(fm, ui, t(Key::AuditGapsSeq), &format!("{} · {at}", short(id)), id);
                }
                for (hash, why) in &g.missing {
                    let said = why.map_or_else(|| t(Key::AuditMissingNone).to_string(), super::said);
                    line(fm, ui, t(Key::AuditGapsMissing), &format!("{} · {said}", short(hash)), hash);
                }
                for h in &crate::audit::unproven(r) {
                    line(fm, ui, t(Key::U3AuUnproven), &short(h), h);
                }
                for (title, note, whole) in types_said(s, r) {
                    line(fm, ui, &title, &note, &whole);
                }
            }
        });
    });
}

pub(crate) fn lamp_shown(audit: &crate::audit::Clock) -> Lamp {
    if audit.read_short() { Lamp::Warn } else { lamp_of(audit.state()) }
}

pub(crate) fn lamp_of(state: crate::audit::State) -> Lamp {
    match state {
        crate::audit::State::Complete => Lamp::Ok,
        crate::audit::State::BrokenChain => Lamp::Bad,
        _ => Lamp::Warn,
    }
}

pub(crate) fn read(s: &mut Shell) {
    crate::desk_action::apply(s, None, crate::desk_action::Action::ReloadNotices);
}
