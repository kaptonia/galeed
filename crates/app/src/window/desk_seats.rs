use crate::lang::{t, Key};
use crate::seat_desk::{self, Resignation, Stampable};
use crate::state::Shell;
use galeed_ui::mark::Mark;

pub const CATEGORY_KEYS: [Key; 2] = [Key::ResignCategoryUnlawfulSubject, Key::ResignCategoryOther];
pub const VENUE_FORM_KEYS: [Key; 4] =
    [Key::ResignVenueFormRefuseOffer, Key::ResignVenueFormRefuseDraw, Key::ResignVenueFormBeforeDispute, Key::ResignVenueFormInDispute];

const EXIT: &str = "exit";
const EXIT_TRIED: &str = "exit.tried";
const RESIGN: &str = "resignation";
pub(crate) use crate::deskcore::seats::BATCH;
pub(crate) use crate::deskcore::seats::NOTE;

fn ask_id(key: &str) -> egui::Id {
    egui::Id::new(("seats.ask", key))
}

fn asking(ctx: &egui::Context, key: &str) -> bool {
    let pass = galeed_ui::motion::pass(ctx);
    let on = ctx.data(|d| d.get_temp::<(bool, u64)>(ask_id(key))).is_some_and(|(on, at)| on && pass <= at + 1);
    ctx.data_mut(|d| d.insert_temp(ask_id(key), (on, pass)));
    on
}

fn set_asking(ctx: &egui::Context, key: &str, on: bool) {
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| d.insert_temp(ask_id(key), (on, pass)));
}

fn seat_words(s: &Shell, labels: &[(String, String)], i: usize) -> (String, String) {
    let x = &s.seats[i];
    (crate::window::desk::cases::case_name(s, labels, i), crate::window::desk::cases::seat_word(x))
}

fn case_name(s: &Shell, labels: &[(String, String)], case_id: &str, seat: u64) -> String {
    s.seats
        .iter()
        .position(|x| x.case_id == case_id && x.seat == seat)
        .map_or_else(|| crate::window::desk::rail::short(case_id), |i| crate::window::desk::cases::seat_name(s, labels, i))
}

pub(crate) use crate::seat_desk::venue_form_of;

pub(crate) fn status_card(ui: &mut egui::Ui, s: &mut Shell) {
    let pass = galeed_ui::motion::pass(ui.ctx());
    let seen = egui::Id::new("seats.status.seen");
    let before = ui.ctx().data(|d| d.get_temp::<u64>(seen));
    ui.ctx().data_mut(|d| d.insert_temp(seen, pass));
    if before.is_none_or(|at| pass > at + 1) {
        s.read_status();
    }
    let mut hit = false;
    let (mark, word) = match (s.status.known, s.status.open) {
        (false, _) => (Mark::Todo, Key::SetNotRead),
        (true, true) => (Mark::Ok, Key::StatusOpen),
        (true, false) => (Mark::Todo, Key::StatusClosed),
    };
    let free = !s.worker.busy();
    let (known, open) = (s.status.known, s.status.open);
    crate::window::desk::common::section(ui, t(Key::StatusTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, Some(mark), t(word), "", galeed_ui::card::Value::None, |ui| {
                if known {
                    let key = if open { Key::StatusPause } else { Key::StatusReopen };
                    hit = crate::window::desk::keys::write_key(ui, t(key), galeed_ui::button::Role::Guide, free).clicked();
                }
            });
        });
    });
    if hit {
        if s.status.sendable() {
            let next = s.status.next();
            send_status(ui.ctx(), s, next);
            s.status.asked = false;
        } else {
            s.status.asked = true;
        }
    }
    if s.status.asked && s.status.known {
        let stop = s.status.open;
        let rows = vec![(t(Key::IdDeleteEffect).to_string(), t(if stop { Key::StatusEffectStop } else { Key::StatusEffectReopen }).to_string())];
        let title = t(if stop { Key::StatusClosed } else { Key::StatusReopen });
        let go = t(if stop { Key::StatusPause } else { Key::StatusReopen });
        let c = crate::window::desk::sheets::Confirm { id: "status.ask", title, rows: &rows, note: Some((t(Key::StatusSays), false)), cancel: t(Key::CfBack), go, enabled: !s.worker.busy(), ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) if s.status.sendable() => {
                let next = s.status.next();
                send_status(ui.ctx(), s, next);
                s.status.asked = false;
            }
            Some(_) => s.status.asked = false,
            None => {}
        }
    }
}

pub fn resign_from_seat(ctx: &egui::Context, s: &mut Shell, i: usize) {
    let Some(seat) = s.seats.get(i).cloned() else { return };
    let track = s.seat_items.get(i).map_or_else(String::new, |it| it.track.clone());
    let Some(form) = venue_form_of(&seat, &track) else { return };
    crate::venue_data::stale(s);
    s.resign = Resignation {
        case_id: seat.case_id.clone(),
        seat: seat.seat,
        chain_id: s.seat_items.get(i).map_or_else(|| s.first_chain(), |it| it.chain_id),
        contract: s.seat_items.get(i).map(|it| seat.venue_at(it).to_string()).unwrap_or_default(),
        code_hash: s.seat_items.get(i).map(|it| it.code_hash.clone()).unwrap_or_default(),
        amanah: s.resolved.get(i).and_then(|r| r.hit.as_ref()).map(|h| h.entry_id.clone()).unwrap_or_default(),
        category: galeed::body::CATEGORY_OTHER.to_string(),
        statement_md: t(if seat_desk::declines(&seat) { Key::ExitSaysRefuse } else { Key::ExitSays }).to_string(),
        clause: String::new(),
        venue_form: form.to_string(),
    };
    set_asking(ctx, EXIT_TRIED, false);
    set_asking(ctx, EXIT, true);
}

pub(crate) fn exit_sheets(ctx: &egui::Context, s: &mut Shell) {
    if asking(ctx, EXIT) {
        exit_sheet(ctx, s);
    }
    if asking(ctx, RESIGN) {
        resign_confirm(ctx, s);
    }
}

fn missed(tried: bool, missing: &[&str], here: &[&str]) -> Option<String> {
    let said: Vec<String> = missing.iter().filter(|k| tried && here.contains(k)).map(|k| super::said(k)).collect();
    (!said.is_empty()).then(|| said.join(" \u{b7} "))
}

fn exit_sheet(ctx: &egui::Context, s: &mut Shell) {
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let tried = asking(ctx, EXIT_TRIED);
    let missing = seat_desk::missing(&s.resign);
    let refuse = s.resign_declines();
    let case = case_name(s, &labels, &s.resign.case_id, s.resign.seat);
    let form = form_word(&s.resign.venue_form);
    let busy = s.worker.busy();
    let mut hit = None;
    super::sheet(ctx, "seats.exit", crate::window::desk::dims::SHEET_WIDTHS[1], |ui| {
        super::sheet_title(ui, t(if refuse { Key::CasesDetailRefuse } else { Key::OffersResign }));
        crate::window::desk::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::text(&case))]);
        crate::window::desk::kv(ui, &[(t(Key::ResignVenueForm), galeed_ui::kv::Val::text(form))]);
        if let Some(m) = missed(tried, &missing, &[seat_desk::MISS_SUBJECT, seat_desk::MISS_AMANAH, seat_desk::MISS_VENUE_FORM]) {
            crate::window::desk::common::fault_line(ui, &m);
        }
        ui.add_space(galeed_ui::tokens::S4);
        let said = missed(tried, &missing, &[seat_desk::MISS_CATEGORY]);
        crate::window::desk::common::field_said(ui, t(Key::StudioTemplatesCategory), None, said.as_deref().map(|m| (m, true)), |ui| {
            pick(ui, "resign.category", &CATEGORY_KEYS, &galeed_categories(), &mut s.resign.category);
        });
        if s.resign.category == galeed::body::CATEGORY_UNLAWFUL {
            ui.add_space(galeed_ui::tokens::S4);
            let charset = (!s.resign.clause.trim().is_empty() && !seat_desk::skeleton_cell(&s.resign.clause)).then(|| t(Key::SkeletonCellCharset).to_string());
            let said = missed(tried, &missing, &[seat_desk::MISS_CLAUSE]).or(charset);
            crate::window::desk::common::field_said(ui, t(Key::ResignClause), None, said.as_deref().map(|m| (m, true)), |ui| {
                galeed_ui::input::line_w(ui, &mut s.resign.clause, t(Key::ResignClauseHint), 220.0);
            });
        } else {
            s.resign.clause.clear();
        }
        ui.add_space(galeed_ui::tokens::S4);
        let said = missed(tried, &missing, &[seat_desk::MISS_STATEMENT]);
        crate::window::desk::common::field_said(ui, t(Key::ResignStatement), None, said.as_deref().map(|m| (m, true)), |ui| {
            galeed_ui::input::area_hint(ui, &mut s.resign.statement_md, 3, "");
        });
        ui.add_space(galeed_ui::tokens::S3);
        galeed_ui::fold::fold(ui, "seats.exit.details", t(Key::ToastDetail), |ui| {
            crate::window::desk::kv(ui, &[(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(&s.resign.case_id))]);
            crate::window::desk::kv(ui, &[(t(Key::VerdictFrozenVersion), galeed_ui::kv::Val::mono(&s.resign.amanah))]);
        });
        hit = super::two(ui, t(Key::CfBack), t(Key::ResignSend), !busy);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "seats.exit") {
        hit = Some(false);
    }
    match hit {
        Some(false) => set_asking(ctx, EXIT, false),
        Some(true) => {
            let ready = seat_desk::missing(&s.resign).is_empty();
            set_asking(ctx, EXIT_TRIED, !ready);
            if ready {
                set_asking(ctx, EXIT, false);
                set_asking(ctx, RESIGN, true);
            }
        }
        None => {}
    }
}

fn form_word(form: &str) -> &'static str {
    seat_desk::VENUE_FORMS.iter().position(|c| *c == form).map_or("", |i| t(VENUE_FORM_KEYS[i]))
}

fn resign_confirm(ctx: &egui::Context, s: &mut Shell) {
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let case = case_name(s, &labels, &s.resign.case_id, s.resign.seat);
    let cat = galeed_categories().iter().position(|c| *c == s.resign.category).map_or("", |i| t(CATEGORY_KEYS[i]));
    let refuse = s.resign_declines();
    let mut rows = vec![(t(Key::ColCase).to_string(), case), (t(Key::StudioTemplatesCategory).to_string(), cat.to_string())];
    match leaving(s).filter(|_| !refuse) {
        Some(seats) => rows.push((t(Key::ResignLeaves).to_string(), seats.join(t(Key::ListJoin)))),
        None => {
            rows.push((t(Key::ResignVenueForm).to_string(), form_word(&s.resign.venue_form).to_string()));
            rows.push((t(Key::ResignSplit).to_string(), split_line(ctx, s)));
        }
    }
    let raw = vec![(t(Key::ResignCaseId).to_string(), s.resign.case_id.clone()), (t(Key::VerdictFrozenVersion).to_string(), s.resign.amanah.clone())];
    let c = crate::window::desk::sheets::Confirm {
        id: "resign.ask",
        title: t(if refuse { Key::CasesDetailRefuse } else { Key::ResignSend }),
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: Some((t(Key::ResignFinal), false)),
        cancel: t(Key::CfBack),
        go: t(if refuse { Key::CasesDetailRefuse } else { Key::ResignSend }),
        enabled: !s.worker.busy(),
        ..Default::default()
    };
    if let Some(yes) = crate::window::desk::sheets::confirm(ctx, &c) {
        set_asking(ctx, RESIGN, false);
        if yes {
            send_resign(ctx, s);
        } else {
            set_asking(ctx, EXIT, true);
        }
    }
}

pub fn leaving(s: &Shell) -> Option<Vec<String>> {
    let named = |x: &crate::watch::Seat| crate::standards::seat_words(&x.code, x.seat, x.rungs);
    let mine = s.seats.iter().zip(&s.seat_items).find(|(x, _)| x.case_id.eq_ignore_ascii_case(&s.resign.case_id) && x.seat == s.resign.seat)?;
    named(mine.0)?;
    let mut with: Vec<&crate::watch::Seat> = s
        .seats
        .iter()
        .zip(&s.seat_items)
        .filter(|(x, it)| it.chain_id == mine.1.chain_id && x.case_id.eq_ignore_ascii_case(&mine.0.case_id) && x.venue_at(it).eq_ignore_ascii_case(mine.0.venue_at(mine.1)) && galeed_venue::seat::in_flight_state(x.state))
        .map(|(x, _)| x)
        .collect();
    with.sort_by_key(|x| x.seat);
    with.dedup_by_key(|x| x.seat);
    Some(with.into_iter().filter_map(named).collect())
}

pub fn split_line(ctx: &egui::Context, s: &mut Shell) -> String {
    let Some(i) = s.seats.iter().position(|x| x.case_id.eq_ignore_ascii_case(&s.resign.case_id) && x.seat == s.resign.seat) else {
        return t(Key::ResignSplitVenue).to_string();
    };
    let standard = crate::window::desk::cases::seat_standard(s, i);
    let lapse = crate::window::desk::cases::frozen_lapse(s, i);
    let Some(amount) = s.seats[i].amount.value() else { return t(Key::SetNotRead).to_string() };
    let token = s.seats[i].token.clone();
    let form = s.resign.venue_form.clone();
    let phase = if standard && form == crate::seat_desk::VENUE_FORMS[2] {
        match crate::venue_data::phase(s, Some(ctx), i) {
            crate::venue_data::Phase::Reading => return t(Key::ResignSplitReading).to_string(),
            crate::venue_data::Phase::Is(phase) => phase,
        }
    } else {
        None
    };
    split_words(&s.tokens_on(s.seat_items.get(i).map_or(0, |it| it.chain_id)), &token, crate::seat_desk::split_of(standard, lapse.as_deref(), amount, &form, phase))
}

pub fn split_words(rows: &crate::tokens::Coins, token: &str, split: crate::seat_desk::Split) -> String {
    use crate::seat_desk::Split;
    let money = |n: u128| crate::money::show(rows, token, &crate::money::Raw::units(n));
    let said = match split {
        Split::Venue => return t(Key::ResignSplitVenue).to_string(),
        Split::Refund { buyer } => crate::lang::fill1(Key::ResignSplitRefund, &money(buyer)),
        Split::Redraw => t(Key::ResignSplitRedraw).to_string(),
        Split::RunsOn { buyer_if_disputed } => crate::lang::fill1(Key::ResignSplitRunsOn, &money(buyer_if_disputed)),
        Split::Lapse { buyer, seller } => crate::lang::fill2(Key::ResignSplitLapse, &money(buyer), &money(seller)),
    };
    crate::lang::two_lines(said, t(Key::ResignSplitStandard))
}

fn pick(ui: &mut egui::Ui, id: &str, keys: &[Key], values: &[&str], value: &mut String) {
    let labels: Vec<&str> = keys.iter().map(|k| t(*k)).collect();
    let mut at = values.iter().position(|v| *v == value.as_str()).unwrap_or(usize::MAX);
    let before = at;
    crate::window::desk::common::segmented(ui, id, &labels, &[], &[], &mut at);
    if at != before {
        if let Some(v) = values.get(at) {
            *value = (*v).to_string();
        }
    }
}

fn galeed_categories() -> [&'static str; 2] {
    [galeed::body::CATEGORY_UNLAWFUL, galeed::body::CATEGORY_OTHER]
}

pub use crate::deskcore::seats::stampable;

pub(crate) fn batch(s: &Shell) -> Vec<Stampable> {
    seat_desk::groups(&stampable(s)).0
}

pub(crate) fn open_batch(ctx: &egui::Context, s: &mut Shell) {
    set_asking(ctx, BATCH, true);
    for st in batch(s) {
        let _ = crate::outcome::want(s, Some(ctx), &st.contract, &st.case_id, st.seat, crate::outcome::Ask::Advance, true);
    }
}

pub(crate) fn advance_line(ctx: &egui::Context, s: &mut Shell, st: &Stampable, x: &crate::watch::Seat) -> String {
    let clock = t(if x.accepted == 0 { Key::StudioFieldOfferWindow } else { Key::CasesDetailWindow });
    let got = crate::outcome::want(s, Some(ctx), &st.contract, &x.case_id, x.seat, crate::outcome::Ask::Advance, false);
    let coins = s.tokens_on(s.case_chain(&x.case_id, &st.contract));
    let money = |raw: &crate::money::Raw| crate::money::show(&coins, &x.token, raw);
    let (after, said) = match got.as_ref().map(|g| g.as_ref().map(|r| (r.roles.clone(), r.at(None).cloned()))) {
        None => (t(Key::OutcomeReading).to_string(), String::new()),
        Some(Ok((roles, Some(Ok(o))))) => (crate::window::desk::cases::state_word_of(o.state_name().unwrap_or_default()), crate::outcome::one_line(&roles, &o, &money)),
        Some(Ok((_, Some(Err(e))))) => (e.word().to_string(), String::new()),
        Some(Err(e)) => (e.word().to_string(), String::new()),
        Some(_) => (t(Key::OutcomeUnread).to_string(), String::new()),
    };
    crate::lang::fill3(Key::AdvanceSeatLine, clock, &after, &said)
}

pub(crate) fn batch_confirm(ctx: &egui::Context, s: &mut Shell) {
    if !asking(ctx, BATCH) {
        return;
    }
    let batch = batch(s);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let mut rows: Vec<(String, String)> = Vec::new();
    for st in &batch {
        let Some(i) = s.seats.iter().position(|y| y.case_id == st.case_id && y.seat == st.seat) else { continue };
        let x = s.seats[i].clone();
        rows.push((crate::window::desk::cases::seat_name(s, &labels, i), advance_line(ctx, s, st, &x)));
    }
    rows.push((t(Key::StampGas).to_string(), format!("{} · {}", t(Key::DelegationGas), s.key().map(crate::window::desk::rail::short).unwrap_or_default())));
    let c = crate::window::desk::sheets::Confirm { id: BATCH, title: t(Key::StampBatch), rows: &rows, cancel: t(Key::CfBack), go: t(Key::StampBatchGo), enabled: !s.worker.busy() && !batch.is_empty(), stacked: true, ..Default::default() };
    if let Some(yes) = crate::window::desk::sheets::confirm(ctx, &c) {
        set_asking(ctx, BATCH, false);
        if yes {
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::StartRun(crate::desk_action::RunItems::Stamps(batch)));
            stamp_next(ctx, s);
        }
    }
}

pub(crate) fn stamp_read_card(ui: &mut egui::Ui, s: &Shell) {
    let Some((before, after)) = &s.stamp_read else { return };
    crate::window::desk::common::section(ui, t(Key::WalletSent), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            crate::window::desk::kv(ui, &[(t(Key::StampBefore), galeed_ui::kv::Val::text(&crate::window::desk::cases::state_word_of(before)))]);
            crate::window::desk::kv(ui, &[(t(Key::StampAfter), galeed_ui::kv::Val::text(&crate::window::desk::cases::state_word_of(after)))]);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

pub(crate) fn lapse_sheet(ctx: &egui::Context, s: &mut Shell) {
    let Some((case, seat)) = s.stamp_asked.clone() else { return };
    let close = |_: &egui::Context, s: &mut Shell| s.stamp_asked = None;
    let Some(x) = seat_desk::groups(&stampable(s)).1.into_iter().find(|x| x.case_id == case && x.seat == seat) else {
        close(ctx, s);
        return;
    };
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let at = s.seats.iter().position(|y| y.case_id == x.case_id && y.seat == x.seat);
    let seat = at.map(|i| s.seats[i].clone());
    let (name, sub) = at.map_or_else(|| (crate::window::desk::rail::short(&x.case_id), String::new()), |i| seat_words(s, &labels, i));
    let busy = s.worker.busy();
    let body = vec![t(Key::StampSelfSays).to_string()];
    let mut rows = vec![(t(Key::ColCase).to_string(), name), (t(Key::WizardStepSeat).to_string(), sub)];
    if let Some(y) = &seat {
        rows.push((t(Key::CasesDetailLapse).to_string(), advance_line(ctx, s, &x, y)));
    }
    rows.push((t(Key::StampGas).to_string(), format!("{} · {}", t(Key::DelegationGas), s.key().map(crate::window::desk::rail::short).unwrap_or_default())));
    let raw = vec![(t(Key::ResignCaseId).to_string(), x.case_id.clone()), (t(Key::PrecedentVenue).to_string(), x.contract.clone())];
    let c = crate::window::desk::sheets::Confirm {
        id: "seats.lapse",
        title: t(Key::CasesDetailLapse),
        body: &body,
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        cancel: t(Key::CfBack),
        go: t(Key::StampConfirm),
        enabled: !busy,
        ack: Some(t(Key::StampSelfAck)),
        ..Default::default()
    };
    let hit = crate::window::desk::sheets::confirm(ctx, &c).map(|go| if go { 1 } else { 0 });
    match hit {
        Some(0) => close(ctx, s),
        Some(_) => {
            close(ctx, s);
            send_advance(ctx, s, &x, false);
        }
        None => {}
    }
}

fn note_case_id() -> egui::Id {
    ask_id("exit.note.case")
}

pub(crate) fn open_note(ctx: &egui::Context, s: &mut Shell, case_id: &str, seat: u64) {
    if s.ledger.is_none() {
        s.read_ledger();
    }
    ctx.data_mut(|d| d.insert_temp(note_case_id(), (case_id.to_string(), seat)));
    set_asking(ctx, NOTE, true);
}

pub(crate) fn note_sheet(ctx: &egui::Context, s: &mut Shell) {
    if !asking(ctx, NOTE) {
        return;
    }
    let (case, seat): (String, u64) = ctx.data(|d| d.get_temp(note_case_id())).unwrap_or_default();
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let name = case_name(s, &labels, &case, seat);
    let ids = crate::window::desk::cases::case_entries(s, &case, seat, galeed::body::RESIGNATION);
    let busy = s.worker.busy();
    let mut hit = None;
    super::sheet(ctx, "seats.note", crate::window::desk::dims::SHEET_WIDTHS[1], |ui| {
        super::sheet_title(ui, t(Key::ExitNote));
        crate::window::desk::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::text(&name))]);
        ui.add_space(galeed_ui::tokens::S3);
        galeed_ui::input::area_hint(ui, &mut s.exit_note, 3, t(Key::ExitNoteHint));
        if ids.is_empty() {
            crate::window::desk::sheets::sheet_foot_note(ui, t(Key::CasesNoteNoEntry));
        }
        hit = super::two(ui, t(Key::CfBack), t(Key::ExitNoteSend), !ids.is_empty() && !s.exit_note.trim().is_empty() && !busy);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "seats.note") {
        hit = Some(false);
    }
    match hit {
        Some(false) => set_asking(ctx, NOTE, false),
        Some(true) => {
            set_asking(ctx, NOTE, false);
            send_exit_note(ctx, s, &ids);
        }
        None => {}
    }
}

fn send_status(ctx: &egui::Context, s: &mut Shell, open: bool) {
    let first = s.first_chain();
    let Some(wire) = wire_on(s, first) else { return };
    crate::window::desk::studio::sign_job(ctx, s, crate::work::Signing::SetStatus { wire, open });
}

fn send_resign(ctx: &egui::Context, s: &mut Shell) {
    let contract = s.resign.contract.clone();
    let chain = if s.resign.chain_id != 0 { s.resign.chain_id } else { s.case_chain(&s.resign.case_id, &s.resign.contract) };
    let Some(wire) = wire_on(s, chain) else { return };
    let leaving = crate::publish::Leaving { category: s.resign.category.clone(), clause: s.resign.clause.clone(), statement_md: s.resign.statement_md.clone() };
    let case_id = s.resign.case_id.clone();
    let seat = s.resign.seat;
    crate::window::desk::studio::sign_job(ctx, s, crate::work::Signing::ResignSeat { wire, contract, case_id, seat, leaving });
}

pub fn stamp_next(ctx: &egui::Context, s: &mut Shell) {
    if let crate::desk_action::Applied::Next(crate::desk_action::RunItem::Stamp(x)) = crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::TakeNext(crate::desk_action::Run::Stamps)) {
        send_advance(ctx, s, &x, true);
    }
}

pub(crate) fn send_advance(ctx: &egui::Context, s: &mut Shell, x: &Stampable, batched: bool) {
    let chain = if x.chain != 0 { x.chain } else { s.case_chain(&x.case_id, &x.contract) };
    let Some(wire) = wire_on(s, chain) else {
        if batched {
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::MissItem);
        }
        return;
    };
    let before = s.seats.iter().find(|y| y.case_id == x.case_id && y.seat == x.seat).map(|y| y.state_name.clone()).unwrap_or_default();
    s.stamp_before = before;
    let what = crate::work::Signing::AdvanceSeat { wire, contract: x.contract.clone(), case_id: x.case_id.clone(), seat: x.seat };
    if batched {
        crate::window::desk::studio::batch_job(ctx, s, what);
    } else {
        crate::window::desk::studio::sign_job(ctx, s, what);
    }
}

fn send_exit_note(ctx: &egui::Context, s: &mut Shell, ids: &[String]) {
    let body = seat_desk::exit_note(&s.exit_note, ids);
    crate::window::desk::studio::sign_job(ctx, s, crate::work::Signing::ExitNote { body });
}

fn wire_on(s: &mut Shell, chain: u64) -> Option<crate::publish::Wire> {
    let over = if chain == s.first_chain() { s.wire.registry.clone() } else { String::new() };
    match crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), chain, &over) {
        Ok(w) => Some(w),
        Err(why) => {
            s.fail(crate::actions::Refusal::named(why));
            None
        }
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_seats.rs"]
mod tests;
