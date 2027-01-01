use galeed_ui::palette::{c, C};
use crate::lang::{fill1, t, Key};
use crate::state::{Modal, Shell};

use super::{field, sheet, sheet_title as title};

pub const SHEET: &str = "modal";

pub fn show(ctx: &egui::Context, s: &mut Shell) {
    let Some(open) = s.modal.clone() else { return };
    match open {
        Modal::RetrieveClash { from, clashes } => retrieve_clash(ctx, s, &from, &clashes),
        Modal::RotateKey => rotate_key(ctx, s),
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Taking {
    cert: bool,
    request_out: bool,
    accede: bool,
}

pub(crate) fn accede_part(ui: &mut egui::Ui, s: &mut Shell) -> (Taking, bool) {
    let mut out = Taking::default();
    title(ui, t(Key::MoveAccede));
    field(ui, &mut s.accede_holder, t(Key::MoveAccedeHolder));
    let holder = galeed::hexform::is_hex20(&crate::amanah::canon_addr(&s.accede_holder));
    use galeed_ui::button::Role;
    let keys = [(Role::Secondary, t(Key::CfBack), true), (Role::Secondary, t(Key::MoveCertificateImport), true), (Role::Secondary, t(Key::MoveRequestExport), holder), (Role::Guide, t(Key::MoveAccede), holder && !s.worker.busy())];
    let pressed = crate::window::desk::sheets::sheet_keys(ui, &keys);
    out.cert = pressed == Some(1);
    out.request_out = pressed == Some(2);
    out.accede = pressed == Some(3);
    (out, pressed == Some(0))
}

pub(crate) fn sweep_rows(ui: &mut egui::Ui, s: &mut Shell) {
    let (due, unread): (Vec<crate::moves::Due>, Vec<crate::moves::Due>) = s.sweeps.clone().into_iter().partition(|d| d.held.is_ok());
    for d in due {
        let key = (d.chain, d.of.from.clone());
        let at = match s.sweep_to.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                s.sweep_to.push((key, d.of.pay_to.clone()));
                s.sweep_to.len() - 1
            }
        };
        galeed_ui::paint::text(ui, &format!("{} · {}", crate::lang::fill1(Key::SweepOf, &crate::window::desk::rail::short(&d.of.from)), sweep_balance(s, &d)), galeed_ui::tokens::Type::Body, c(C::Ink));
        field(ui, &mut s.sweep_to[at].1, t(Key::SweepTo));
        let to_ok = galeed::hexform::is_hex20(&crate::amanah::canon_addr(&s.sweep_to[at].1));
        let pay_to = crate::amanah::canon_addr(&s.sweep_to[at].1);
        let idle = !s.worker.busy();
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::SweepLeave), galeed_ui::button::Role::Secondary, idle).clicked() {
                s.sweep_asked = Some((d.clone(), pay_to.clone(), true));
            }
            if crate::window::desk::keys::key(ui, t(Key::SweepSend), galeed_ui::button::Role::Guide, idle && to_ok).clicked() {
                s.sweep_figures = None;
                s.sweep_asked = Some((d.clone(), pay_to.clone(), false));
            }
        });
    }
    let mut said: Vec<&str> = Vec::new();
    for d in &unread {
        if said.contains(&d.of.from.as_str()) {
            continue;
        }
        said.push(&d.of.from);
        let chains: Vec<String> = unread.iter().filter(|x| x.of.from == d.of.from).map(|x| crate::own::chain_word(&s.data, &x.of.household, x.chain)).collect();
        galeed_ui::paint::text(ui, &format!("{} · {} · {}", crate::lang::fill1(Key::SweepOf, &crate::window::desk::rail::short(&d.of.from)), chains.join(t(Key::ListJoin)), t(Key::SaidChainNone)), galeed_ui::tokens::Type::Body, c(C::Ink2));
    }
}

fn sweep_balance(s: &Shell, d: &crate::moves::Due) -> String {
    let held = match &d.held {
        Ok(wei) => crate::own::gas_said(Some(d.chain), &crate::window::common::eth_held(*wei)),
        Err(_) => t(Key::SaidChainNone).to_string(),
    };
    format!("{} · {held}", crate::own::chain_word(&s.data, &d.of.household, d.chain))
}

fn want_figures(ctx: &egui::Context, s: &mut Shell, d: &crate::moves::Due, pay_to: &str) {
    if s.sweep_figures.is_some() || s.reading_now(crate::desk_task::Read::SweepFigures) {
        return;
    }
    let (w, from, to) = (s.old_line(&d.of, d.chain), d.of.from.clone(), pay_to.to_string());
    let asked = s.sweep_asked.clone();
    crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::SweepFigures, move || {
        let got = crate::moves::sweep_figures(&w, &from, &to);
        Box::new(move |s: &mut Shell| {
            if s.sweep_asked == asked {
                s.sweep_figures = Some(got);
            }
        })
    });
}

pub(crate) fn sweep_confirm(ctx: &egui::Context, s: &mut Shell) {
    let Some((d, pay_to, leave)) = s.sweep_asked.clone() else { return };
    let mut rows = vec![(t(Key::SweepOldKey).to_string(), format!("{} · {}", crate::window::desk::rail::short(&d.of.from), sweep_balance(s, &d)))];
    let mut goes = leave;
    if !leave {
        rows.push((t(Key::SweepTo).to_string(), crate::window::desk::rail::short(&pay_to)));
        want_figures(ctx, s, &d, &pay_to);
        let eth = |wei: u128| crate::own::gas_said(Some(d.chain), &crate::window::common::eth_held(wei));
        let cap = |wei: u128| crate::own::gas_said(Some(d.chain), &crate::window::common::eth_cap(wei));
        match &s.sweep_figures {
            Some(Ok(crate::moves::SweepFigures::Goes { value, fee })) => {
                goes = true;
                rows.push((t(Key::BridgeAmount).to_string(), eth(*value)));
                rows.push((t(Key::StampGas).to_string(), cap(*fee)));
            }
            Some(Ok(crate::moves::SweepFigures::Short { held, fee })) => rows.push((t(Key::StampGas).to_string(), crate::lang::fill2(Key::SweepShort, &eth(*held), &cap(*fee)))),
            Some(Err(why)) => rows.push((t(Key::StampGas).to_string(), super::refusal_sentence(&crate::actions::Refusal::named(why.clone())))),
            None => rows.push((t(Key::StampGas).to_string(), t(Key::U3Estimating).to_string())),
        }
    }
    let raw = vec![(t(Key::SweepOldKey).to_string(), d.of.from.clone()), (t(Key::SweepTo).to_string(), pay_to.clone())];
    let body = vec![t(if leave { Key::SweepLeaveSays } else { Key::SweepSendSays }).to_string()];
    let go = t(if leave { Key::SweepLeave } else { Key::SweepSend });
    let cf = crate::window::desk::sheets::Confirm { id: "sweep.confirm", title: t(Key::SweepTitle), body: &body, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go, enabled: goes && !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &cf) {
        Some(true) => {
            s.sweep_asked = None;
            let what = crate::work::Signing::Sweep { wire: s.old_line(&d.of, d.chain), from: d.of.from.clone(), to: d.of.to.clone(), pay_to, leave };
            crate::desk_action::signing(ctx, s, what);
        }
        Some(false) => s.sweep_asked = None,
        None => {}
    }
}

pub(crate) fn accede_after(ctx: &egui::Context, s: &mut Shell, taking: Taking, me: &str) -> bool {
    if let Some(path) = crate::window::desk::common::pick_at(ctx, egui::Id::new("accede.cert.pick"), taking.cert.then_some(crate::platform::Pick::File)) {
        match crate::moves::read_paper(&path).and_then(|b| galeed_cli::succession::read_certificate(&b, s.seat_chain().unwrap_or(0)).map_err(str::to_string)) {
            Ok((holder, _)) => s.accede_holder = holder,
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    let holder = crate::amanah::canon_addr(&s.accede_holder);
    if let Some(dir) = crate::window::desk::common::pick_at(ctx, egui::Id::new("accede.request.pick"), taking.request_out.then_some(crate::platform::Pick::Folder)) {
        let out = std::path::Path::new(&dir).join(format!("accession-request-{}.json", me.to_ascii_lowercase()));
        crate::desk_action::signing(ctx, s, crate::work::Signing::Request { wire: s.line_first(), holder: holder.clone(), out });
    }
    if taking.accede {
        crate::desk_action::signing(ctx, s, crate::work::Signing::Accede { wire: s.line_first(), holder });
    }
    taking.accede
}

fn others(s: &Shell, me: &str) -> Vec<String> {
    let keys = s.seat_keys();
    keys.iter().filter(|k| !k.retired_of(&k.address)).map(|k| k.address.clone()).filter(|a| !a.eq_ignore_ascii_case(me) && crate::moves::own_key(&keys, s.seat, a)).collect()
}

pub(crate) fn rotate_key(ctx: &egui::Context, s: &mut Shell) {
    let gone = || crate::moves::Ended::Stopped(crate::actions::Refusal::named(crate::work::WORKER_GONE.to_string()));
    let ended = s.rotate_steps.as_ref().and_then(|st| st.ended().or_else(|| (!s.worker.busy()).then(gone)).map(|how| (st.now(), how)));
    if ended.is_some() && ctx.current_pass_index() > 0 {
        ctx.request_repaint();
    } else if let Some((at, how)) = ended {
        s.rotate_steps = None;
        match how {
            crate::moves::Ended::Moved => return close(s),
            crate::moves::Ended::Stopped(why) => s.rotate_failed = Some((at, crate::window::desk::refusal_sentence(&why))),
        }
    }
    let seat = s.seat;
    let (judge, guild) = (seat == crate::state::SEATS[0], seat == crate::state::SEATS[1]);
    let me = s.key().unwrap_or_default().to_string();
    let others = others(s, &me);
    let seat_word = t(if judge { Key::IdSeatAuthor } else if guild { Key::IdSeatGrantee } else { Key::IdSeatVerifier });
    let (says, after) = if judge {
        (Key::SettingsRotateSaysJudge, &crate::publish::ROTATE_STEPS[4])
    } else if guild {
        (Key::SettingsRotateSaysGuild, &Key::SettingsRotateAfterGuild)
    } else {
        (Key::SettingsRotateSaysVerifier, &Key::SettingsRotateSaysVerifier)
    };
    let mut import = false;
    let mut taking = Taking::default();
    let mut entry_only: Option<String> = None;
    let mut go: Option<bool> = None;
    let mut finish = false;
    let left = s.account().map(|a| crate::kept::held("rotate.left", &a, || crate::moves::carry_of(&s.data, &a))).unwrap_or_default().filter(|c| c.to.eq_ignore_ascii_case(&me) && !c.owed.is_empty());
    sheet(ctx, SHEET, crate::window::desk::dims::PASSCODE_CARD_WIDTH, |ui| {
        title(ui, &fill1(Key::SettingsRotateTitleOf, seat_word));
        galeed_ui::paint::text(ui, t(says), galeed_ui::tokens::Type::Small, c(C::Ink2));
        let failed = s.rotate_failed.clone();
        if let Some((at, why)) = failed.as_ref().filter(|_| s.rotate_steps.is_none()) {
            let names: &[Key] = if judge { &crate::publish::ROTATE_STEPS } else if guild { &crate::publish::GUILD_STEPS } else { &crate::publish::VERIFIER_STEPS };
            let at = usize::from(*at);
            let stages: Vec<crate::window::desk::sheets::Stage> = names
                .iter()
                .enumerate()
                .map(|(i, k)| crate::window::desk::sheets::Stage {
                    name: t(*k).to_string(),
                    state: if i < at { crate::window::desk::sheets::StageState::Done } else if i == at { crate::window::desk::sheets::StageState::Failed } else { crate::window::desk::sheets::StageState::Waiting },
                    count: String::new(),
                })
                .collect();
            crate::window::desk::sheets::stage_line(ui, &stages);
            galeed_ui::paint::text(ui, why, galeed_ui::tokens::Type::Small, c(C::BadInk));
        }
        if let Some(at) = s.rotate_steps.as_ref().map(|st| usize::from(st.now())) {
            let names: &[Key] = if judge { &crate::publish::ROTATE_STEPS } else if guild { &crate::publish::GUILD_STEPS } else { &crate::publish::VERIFIER_STEPS };
            let stages: Vec<crate::window::desk::sheets::Stage> = names
                .iter()
                .enumerate()
                .map(|(i, k)| crate::window::desk::sheets::Stage {
                    name: t(*k).to_string(),
                    state: if i < at { crate::window::desk::sheets::StageState::Done } else if i == at { crate::window::desk::sheets::StageState::Running } else { crate::window::desk::sheets::StageState::Waiting },
                    count: String::new(),
                })
                .collect();
            crate::window::desk::sheets::stage_line(ui, &stages);
            return;
        }
        if let Some(c) = &left {
            galeed_ui::card::form(ui, |ui, fm| {
                fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), t(Key::RotateLeft), &s.chain_words(&c.owed), galeed_ui::card::Value::None, |ui| {
                    finish = crate::window::desk::keys::key(ui, t(Key::RotateFinish), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked();
                });
            });
            if crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true)]).is_some() {
                go = Some(false);
            }
            return;
        }
        let mut face = s.rotate_face.min(1);
        crate::window::desk::common::segmented(ui, "settings.rotate.face", &[t(Key::SettingsRotateFaceHand), t(Key::SettingsRotateFaceTake)], &[], &[], &mut face);
        s.rotate_face = face;
        ui.add_space(galeed_ui::tokens::S2);
        if face == 1 {
            let (took, back) = accede_part(ui, s);
            taking = took;
            if back {
                go = Some(false);
            }
            return;
        }
        galeed_ui::card::form(ui, |ui, fm| {
            for a in &others {
                let on = s.rotate_request.is_none() && s.rotate_to.eq_ignore_ascii_case(a);
                if fm.choice(ui, true, on, |ui| {
                    galeed_ui::paint::text(ui, &crate::window::desk::rail::identity_name(s, Some(a)), galeed_ui::tokens::Type::Body, c(C::Ink));
                }, |_| ()).0.clicked() {
                    s.rotate_to = a.clone();
                    s.rotate_request = None;
                }
            }
            let other = s.rotate_request.as_ref().and_then(|b| crate::moves::NewKey::Request(b.clone()).address());
            fm.row_with(ui, None, t(Key::SettingsRotateOtherMachine), &other.as_deref().map(crate::window::desk::rail::short).unwrap_or_default(), galeed_ui::card::Value::None, |ui| {
                import = crate::window::desk::keys::key(ui, t(Key::MoveRequestImport), galeed_ui::button::Role::Secondary, true).clicked();
            });
            if other.is_some() {
                let _ = fm.switch(ui, t(Key::MoveDeclareOnly), "", s.rotate_declare_only, true).then(|| s.rotate_declare_only = !s.rotate_declare_only);
            }
            if judge {
                let labels = [t(Key::SettingsRotateReasonKeyrotation), t(Key::SettingsRotateReasonHandover)];
                let mut at = s.rotate_reason.min(1);
                fm.row_with(ui, None, t(Key::SettingsRotateReason), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::segmented(ui, "settings.rotate.reason", &labels, &[], &[], &mut at);
                });
                s.rotate_reason = at;
                fm.row_with(ui, None, t(Key::SettingsRotateStatement), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::row_control(ui, |ui| {
                        let w = ui.available_width();
                        galeed_ui::input::field(ui, &mut s.rotate_statement, "", w, galeed_ui::input::Look::default())
                    });
                });
            }
            let _ = fm.info(ui, t(Key::SettingsRotateAfter), galeed_ui::card::Show::Text(t(*after)));
        });
        let new = rotate_new(s);
        let priced = new.as_ref().is_none_or(|new| rotate_costs(ui, s, &me, new));
        let reason = galeed_cli::names::SUCCESSION_REASONS[s.rotate_reason.min(1)];
        let refused = if new.is_none() { Some(t(Key::SettingsRotateNeedKey).to_string()) } else if judge { crate::publish::rotate_refusal(reason, &s.rotate_statement).map(|r| super::said(r)) } else { None };
        let filled = refused.is_none() && !s.worker.busy();
        if let Some(why) = &refused {
            crate::window::desk::sheets::sheet_foot_note(ui, why);
        }
        use galeed_ui::button::Role;
        let mut keys = Vec::new();
        if judge {
            keys.push((Role::Secondary, t(Key::MoveEntryOnly), filled));
        }
        keys.push((Role::Secondary, t(Key::CfBack), true));
        keys.push((Role::Commit, t(Key::SettingsRotateGo), filled && priced));
        let back = keys.len() - 2;
        match crate::window::desk::sheets::sheet_keys(ui, &keys) {
            Some(i) if i == back => go = Some(false),
            Some(i) if i == back + 1 => go = Some(true),
            Some(_) => entry_only = new.as_ref().and_then(crate::moves::NewKey::address),
            None => {}
        }
    });
    if s.rotate_steps.is_none() && crate::window::desk::sheets::sheet_esc(ctx, SHEET) {
        go = Some(false);
    }
    match go {
        Some(false) => return close(s),
        Some(true) => {
            if let Some(new) = rotate_new(s) {
                rotate_go(ctx, s, judge, guild, &me, new);
            }
        }
        None if finish => {
            s.rotate_declare_only = false;
            let new = crate::moves::NewKey::Held(crate::account::Signer::of(&s.data, &me));
            rotate_go(ctx, s, judge, guild, &me, new);
        }
        None => {}
    }
    if let Some(path) = crate::window::desk::common::pick_at(ctx, egui::Id::new("rotate.request.pick"), import.then_some(crate::platform::Pick::File)) {
        match crate::moves::read_paper(&path) {
            Ok(b) => s.rotate_request = Some(b),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    if let Some(to) = entry_only {
        let reason = galeed_cli::names::SUCCESSION_REASONS[s.rotate_reason.min(1)].to_string();
        let what = crate::work::Signing::WriteSuccession { wire: s.line_first(), to, reason, statement: s.rotate_statement.clone(), now: super::now() };
        if crate::desk_action::signing(ctx, s, what) {
            close(s);
        }
    }
    let pick = std::mem::take(&mut s.rotate_cert_pick);
    if let Some(dir) = crate::window::desk::common::pick_at(ctx, egui::Id::new("rotate.cert.pick"), pick.then_some(crate::platform::Pick::Folder)) {
        declare_only(ctx, s, std::path::Path::new(&dir), judge, &me);
    }
    if accede_after(ctx, s, taking, &me) {
        s.modal = None;
    }
}

fn rotate_new(s: &Shell) -> Option<crate::moves::NewKey> {
    match &s.rotate_request {
        Some(b) => Some(crate::moves::NewKey::Request(b.clone())),
        None => (!s.rotate_to.trim().is_empty()).then(|| crate::moves::NewKey::Held(crate::account::Signer::of(&s.data, s.rotate_to.trim()))),
    }
}

pub fn rotate_ask(s: &Shell, me: &str, new: &crate::moves::NewKey) -> Result<crate::keycost::Ask, String> {
    let role = crate::desk_port::role_of(s.seat).ok_or_else(|| crate::publish::SHAPE.to_string())?;
    let to = new.address().ok_or_else(|| galeed_cli::names::R_REQUEST_FORM.to_string())?;
    let wire = if role == crate::roles::Role::Verifier { crate::served::wire_of(&s.data, me)? } else { s.line_first() };
    let taker = crate::keycost::Taker::of(new, s.rotate_declare_only);
    Ok(crate::keycost::Ask { data: s.data.clone(), account: s.account().unwrap_or_default(), role, wire, from: me.to_string(), to, taker, statement: s.rotate_statement.len(), republishes: true })
}

const STATEMENT_STEP: usize = 1024;
const COST_AGAIN: std::time::Duration = std::time::Duration::from_secs(20);

pub fn cost_past(s: &Shell, length: usize) -> bool {
    let Some(((_, Some(got)), (at, of))) = s.rotate_cost.as_ref().zip(s.rotate_cost_at) else { return false };
    let wanting = got.as_ref().map_or(true, |rows| rows.iter().any(|r| r.fee.is_err() || r.old_short > 0 || r.new_short > 0));
    of != length || (wanting && at.elapsed() >= COST_AGAIN)
}

fn rotate_costs(ui: &mut egui::Ui, s: &mut Shell, me: &str, new: &crate::moves::NewKey) -> bool {
    let Some(to) = new.address() else { return true };
    let to = (to, crate::keycost::Taker::of(new, s.rotate_declare_only));
    let other = s.rotate_cost.as_ref().is_none_or(|(of, _)| *of != to);
    let length = s.rotate_statement.len() / STATEMENT_STEP;
    if (other || cost_past(s, length)) && !s.reading_now(crate::desk_task::Read::RotateCost) {
        let ask = rotate_ask(s, me, new);
        if other {
            s.rotate_cost = Some((to.clone(), None));
        }
        s.rotate_cost_at = Some((std::time::Instant::now(), length));
        let ctx = ui.ctx().clone();
        crate::desk_action::read(s, Some(&ctx), true, crate::desk_task::Read::RotateCost, move || {
            let got = ask.and_then(|a| crate::keycost::read(&a));
            Box::new(move |s: &mut Shell| {
                if let Some((_, cost)) = s.rotate_cost.as_mut().filter(|(of, _)| *of == to) {
                    *cost = Some(got);
                    s.rotate_cost_at = Some((std::time::Instant::now(), length));
                }
            })
        });
    }
    ui.ctx().request_repaint_after(COST_AGAIN);
    let got = s.rotate_cost.as_ref().and_then(|(_, got)| got.clone());
    if matches!(&got, Some(Ok(rows)) if rows.is_empty()) {
        return true;
    }
    crate::window::desk::common::section(ui, t(Key::RotateSends), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| match &got {
            None => drop(fm.info(ui, t(Key::StampGas), galeed_ui::card::Show::Text(t(Key::PeekReading)))),
            Some(Err(_)) => drop(fm.info(ui, t(Key::StampGas), galeed_ui::card::Show::Text(t(Key::RotateFeeUnread)))),
            Some(Ok(rows)) => {
                for r in rows {
                    let eth = |wei: u128| crate::own::gas_said(Some(r.chain), &crate::window::common::eth_cap(wei));
                    let short: Vec<String> = [(Key::RotateOldShort, r.old_short), (Key::RotateNewShort, r.new_short)].into_iter().filter(|(_, x)| *x > 0).map(|(k, x)| fill1(k, &eth(x))).collect();
                    let value = match &r.fee {
                        Ok(wei) => crate::lang_own::fill_named(Key::RotateSendsOn, &[&r.sends.to_string(), &fill1(Key::RefFeeAbout, &eth(*wei))], &[]),
                        Err(_) => t(Key::RotateFeeUnread).to_string(),
                    };
                    let lead = (!short.is_empty() || r.fee.is_err()).then_some(galeed_ui::mark::Mark::Warn);
                    fm.row_with(ui, lead, &s.chain_words(&[r.chain]), &short.join(t(Key::ListJoin)), galeed_ui::card::Value::Text(&value), |_| ());
                }
            }
        });
    });
    got.is_some()
}

fn rotate_go(ctx: &egui::Context, s: &mut Shell, judge: bool, guild: bool, me: &str, new: crate::moves::NewKey) {
    s.rotate_failed = None;
    if s.rotate_declare_only && matches!(new, crate::moves::NewKey::Request(_)) {
        s.rotate_cert_pick = true;
        return;
    }
    let reason = galeed_cli::names::SUCCESSION_REASONS[s.rotate_reason.min(1)];
    if judge {
        let steps = crate::work::Steps::default();
        let what = crate::work::Signing::RotateKey { wire: s.line_first(), to: new, reason: reason.to_string(), statement: s.rotate_statement.clone(), now: super::now(), out: None, steps: steps.clone() };
        if crate::desk_action::signing(ctx, s, what) {
            s.rotate_steps = Some(steps);
        }
    } else if guild {
        let steps = crate::work::Steps::default();
        let form = crate::tenure::SucceedForm { to: Some(new), understood: true, out: None };
        let (wire, at, st) = (s.line_first(), super::now(), steps.clone());
        super::company::job(ctx, s, move |ask| crate::work::Signing::Succeed { wire: wire.clone(), form: form.clone(), now: at, ask, steps: Some(st.clone()) });
        if s.worker.busy() {
            s.rotate_steps = Some(steps);
        }
        crate::desk_trace::mark(galeed::marks::Feature::G5);
    } else {
        s.refusal = None;
        let steps = crate::work::Steps::default();
        let action = match new {
            crate::moves::NewKey::Held(k) if !k.key().eq_ignore_ascii_case(me) => crate::desk_action::Action::RotateVerifier { to: k.key().to_string(), steps: Some(steps.clone()) },
            new => match crate::served::wire_of(&s.data, me) {
                Ok(wire) => crate::desk_action::Action::Desk { what: crate::work::DeskJob::ServiceMigrate { wire, to: new, at: super::now(), out: None, steps: Some(steps.clone()) } },
                Err(why) => return s.fail(crate::actions::Refusal::named(why)),
            },
        };
        if crate::desk_action::apply(s, Some(ctx), action).started() {
            s.rotate_steps = Some(steps);
        }
    }
}

fn declare_only(ctx: &egui::Context, s: &mut Shell, dir: &std::path::Path, judge: bool, me: &str) {
    let Some(b) = s.rotate_request.clone() else { return };
    let new = crate::moves::NewKey::Declared(b);
    let Some(to) = new.address() else { return };
    let out = Some(crate::moves::certificate_at(dir, &to));
    if judge {
        let reason = galeed_cli::names::SUCCESSION_REASONS[s.rotate_reason.min(1)];
        if crate::publish::rotate_refusal(reason, &s.rotate_statement).is_some() {
            return;
        }
        let steps = crate::work::Steps::default();
        let what = crate::work::Signing::RotateKey { wire: s.line_first(), to: new, reason: reason.to_string(), statement: s.rotate_statement.clone(), now: super::now(), out, steps: steps.clone() };
        if crate::desk_action::signing(ctx, s, what) {
            s.rotate_steps = Some(steps);
        }
        return;
    }
    if s.seat == crate::state::SEATS[1] {
        let steps = crate::work::Steps::default();
        let form = crate::tenure::SucceedForm { to: Some(new), understood: true, out };
        let (wire, at, st) = (s.line_first(), super::now(), steps.clone());
        super::company::job(ctx, s, move |ask| crate::work::Signing::Succeed { wire: wire.clone(), form: form.clone(), now: at, ask, steps: Some(st.clone()) });
        if s.worker.busy() {
            s.rotate_steps = Some(steps);
        }
        return;
    }
    s.refusal = None;
    match crate::served::wire_of(&s.data, me) {
        Ok(wire) => {
            let steps = crate::work::Steps::default();
            let action = crate::desk_action::Action::Desk { what: crate::work::DeskJob::ServiceMigrate { wire, to: new, at: super::now(), out, steps: Some(steps.clone()) } };
            if crate::desk_action::apply(s, Some(ctx), action).started() {
                s.rotate_steps = Some(steps);
            }
        }
        Err(why) => s.fail(crate::actions::Refusal::named(why)),
    }
}

fn retrieve_clash(ctx: &egui::Context, s: &mut Shell, from: &str, clashes: &[crate::exit::Clash]) {
    let mut body: Vec<String> = clashes
        .iter()
        .map(|c| {
            let at = c.at.map_or_else(|| "—".to_string(), |a| s.time_text(a));
            format!("#{} · {} · {} · {at}", c.seq, super::ledger::kind_line(&c.entry_type), if c.title.is_empty() { "—" } else { &c.title })
        })
        .collect();
    body.push(t(Key::RetrieveClashBody).to_string());
    let title = crate::lang::fill1(Key::RetrieveClashN, &(clashes.len()).to_string());
    let note = None;
    let hit = crate::window::desk::sheets::confirm(
        ctx,
        &crate::window::desk::sheets::Confirm { id: SHEET, title: &title, body: &body, note, cancel: t(Key::CfBack), go: t(Key::RetrieveClashGo), enabled: true, ..Default::default() },
    );
    match hit {
        Some(true) => {
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::Retrieve { from: from.to_string(), replace: true });
        }
        Some(false) => close(s),
        None => {}
    }
}

pub fn close(s: &mut Shell) {
    s.modal = None;
    s.rotate_failed = None;
    s.rotate_steps = None;
    s.rotate_cost = None;
    s.rotate_cost_at = None;
    s.pin.clear();
    s.pin_first = None;
    s.pin_current = None;
    s.refusal = None;
    s.revealed = false;
    s.path.clear();
    s.words = crate::state::Words::default();
    s.backup_pw.clear();
    s.backup_pw2.clear();
    s.restore_confirming = false;
}



#[cfg(test)]
#[path = "../../tests/window_desk/desk_modals_keys_tests.rs"]
mod desk_modals_keys_tests;
