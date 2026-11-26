use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, with_detail, Key};
use crate::panel;
use crate::state::Shell;
use galeed_ui::palette::Tone;
use galeed_ui::own::table::{Cell, Col};

fn state_tone(state: &str) -> Tone {
    match state {
        panel::SUB_LISTED => Tone::Ok,
        panel::SUB_WITHDRAWN | panel::SUB_UNREAD | panel::SUB_MISMATCH => Tone::Bad,
        panel::SUB_RELEASED => Tone::Grey,
        _ => Tone::Warn,
    }
}

const READ_SUBS: crate::desk_task::Read = crate::desk_task::Read::SubsChain;

pub fn mine(s: &Shell) -> Vec<String> {
    let mut out: Vec<String> = [s.account(), s.key().map(str::to_string), s.company_mode().map(|m| m.company)].into_iter().flatten().map(|a| a.to_ascii_lowercase()).collect();
    out.dedup();
    out
}

pub fn refresh(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, pressed: bool) {
    let Some(me) = s.account() else { return };
    let (data, mine, wire, now) = (s.data.clone(), mine(s), super::roster::wire_of(s), super::now());
    crate::desk_action::read(s, ctx, pressed, READ_SUBS, move || {
        let got = panel::refresh(&data, &me, &mine, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, now);
        Box::new(move |s: &mut Shell| match got {
            Ok(_) => s.refusal = None,
            Err(e) if pressed => s.fail(crate::actions::Refusal::named(e)),
            Err(_) => {}
        })
    });
}

pub fn card(ui: &mut egui::Ui, s: &mut Shell, roster: Option<&mut crate::roster::Draft>) {
    let Some(me) = s.account() else { return };
    let got = super::or_say(ui, panel::subs(&s.data, &me));
    let read = got.is_some();
    let rows = got.unwrap_or_default();
    let (mut ask, mut write, mut reread) = (false, false, false);
    let mut release: Option<String> = None;
    let cols = [Col::new(t(Key::IdSeatVerifier)), Col::new(t(Key::SubsColSince)), Col::new(t(Key::SubsColRead)), Col::new(t(Key::ColState))];
    let states: Vec<&str> = rows.iter().map(panel::sub_state).collect();
    let row_of = |i: usize| {
        let (r, st) = (&rows[i], &states[i]);
        let word = match r.read.as_ref().and_then(|x| x.said.token()) {
            Some(tok) if *st == panel::SUB_UNREAD => with_detail(crate::window::desk::member(crate::lang::Key::of_panel_sub(st)), tok),
            _ => crate::window::desk::member(crate::lang::Key::of_panel_sub(st)).to_string(),
        };
        let at = r.read.as_ref().map_or_else(
            || t(Key::SetNotRead).to_string(),
            |x| if x.sourcing == galeed_chain::consensus::SOURCING_SINGLE { format!("{} · {}", s.time_text(x.at), t(Key::DoorSingleSource)) } else { s.time_text(x.at) },
        );
        vec![Cell::Short(super::rail::short(&r.addr)), Cell::Mono(s.time_text(r.since)), Cell::Mono(at), Cell::Pill(state_tone(st), word)]
    };
    let listed = states.iter().filter(|x| **x == panel::SUB_LISTED).count();
    let generation = crate::window::desk::common::gen_of(s, rows.len());
    crate::window::desk::common::section(ui, t(Key::IdSeatVerifier), "", |ui| {
        let hit = crate::window::desk::common::rows(ui, "subs.table", &cols, true, true, super::unread_or(read, Key::SubsNone), generation, rows.len(), row_of).row;
        if let Some(i) = hit {
            if rows[i].released.is_none() {
                release = Some(rows[i].addr.clone());
            }
        }
        crate::window::desk::common::keys_row(ui, |ui| {
            if !rows.is_empty() && crate::window::desk::keys::key(ui, t(Key::SubsRefresh), galeed_ui::button::Role::Secondary, true).clicked() {
                reread = true;
            }
            if crate::window::desk::keys::key(ui, t(Key::SubsBench), galeed_ui::button::Role::Secondary, !rows.is_empty()).clicked() {
                write = true;
            }
            if crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::SubsInvite), true).clicked() {
                ask = true;
            }
        });
        ui.label(egui::RichText::new(fill1(Key::SubsListedN, &(listed).to_string())).font(galeed_ui::tokens::Type::Small.font()).color(c(C::Ink2)));
        if !rows.is_empty() {
            galeed_ui::card::card(ui, |ui| {
                galeed_ui::fold::fold(ui, "subs.details", t(Key::ToastDetail), |ui| {
                    for r in &rows {
                        galeed_ui::kv::kv(ui, &[(t(Key::IdSeatVerifier), galeed_ui::kv::Val::mono(&r.addr))]);
                        if let Some(x) = &r.read {
                            galeed_ui::kv::kv(ui, &[(t(Key::SubsColRead), galeed_ui::kv::Val::mono(&galeed::json::canonical_text(&x.said.face())))]);
                        }
                    }
                });
            });
        }
    });
    if reread {
        refresh(Some(ui.ctx()), s, true);
    }
    let asking = egui::Id::new("subs.asking");
    let pass = galeed_ui::motion::pass(ui.ctx());
    if ask {
        s.desk.request_to.clear();
        ui.ctx().data_mut(|d| d.insert_temp(asking, (true, pass)));
    }
    let open = ui.ctx().data(|d| d.get_temp::<(bool, u64)>(asking)).is_some_and(|(on, at)| on && pass <= at + 1);
    ui.ctx().data_mut(|d| d.insert_temp(asking, (open, pass)));
    if open {
        invite_sheet(ui.ctx(), s, &me, asking);
    }
    if write {
        write_listed(s, &me, &rows, roster);
    }
    if let Some(v) = release {
        s.sub_release = Some(v);
    }
    if s.sub_release.as_ref().is_some_and(|v| !rows.iter().any(|r| &r.addr == v && r.released.is_none())) {
        s.sub_release = None;
    }
    if let Some(v) = s.sub_release.clone() {
        let body = vec![t(Key::SubsReleaseSays).to_string()];
        let raw = vec![(t(Key::IdSeatVerifier).to_string(), v.clone())];
        let title = with_detail(t(Key::SubsReleaseTitle), super::rail::short(&v));
        let c = crate::window::desk::sheets::Confirm { id: "subs.release", title: &title, body: &body, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::SubsReleaseTitle), enabled: true, ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.sub_release = None;
                if let Err(e) = crate::desk_action::release_subscription(s, me.to_string(), v.clone()) {
                    s.fail(crate::actions::Refusal::named(e));
                }
            }
            Some(false) => s.sub_release = None,
            None => {}
        }
    }
}

fn invite_sheet(ctx: &egui::Context, s: &mut Shell, me: &str, asking: egui::Id) {
    super::sheet(ctx, "subs.invite", crate::window::desk::dims::PASSCODE_CARD_WIDTH, |ui| {
        super::sheet_title(ui, t(Key::SubsInvite));
        crate::window::desk::common::field(ui, t(Key::DispatchVerifier), None, |ui| galeed_ui::input::mono(ui, &mut s.desk.request_to, "0x…"));
        let ready = galeed::hexform::is_hex20(s.desk.request_to.trim());
        match super::two(ui, t(Key::CfBack), t(Key::SubsInviteGo), ready) {
            Some(false) => {
                ctx.data_mut(|d| d.insert_temp(asking, (false, 0u64)));
            }
            Some(true) => {
                let dir = crate::actions::export_dir(&s.data, None);
                let (seat, to) = (s.seat.to_string(), s.desk.request_to.trim().to_string());
                match crate::desk_action::make_invitation(s, me.to_string(), seat, to, dir) {
                    Ok(at) => {
                        s.refusal = None;
                        s.toast.say_landed(t(Key::SubsInviteSaved), &[at]);
                        ctx.data_mut(|d| d.insert_temp(asking, (false, 0u64)));
                    }
                    Err(e) => s.fail(crate::actions::Refusal::named(e)),
                }
            }
            None => {}
        }
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "subs.invite") {
        ctx.data_mut(|d| d.insert_temp(asking, (false, 0u64)));
    }
}

fn write_listed(s: &mut Shell, me: &str, rows: &[panel::Sub], roster: Option<&mut crate::roster::Draft>) {
    let invited = rows.iter().filter(|r| panel::sub_state(r) == panel::SUB_INVITED).count();
    let said = |n: (usize, usize), next: Key| {
        let mut parts = vec![fill1(Key::PanelSubsBenched, &(n.0).to_string()), fill1(Key::PanelSubsUnbenched, &(n.1).to_string())];
        if invited > 0 {
            parts.push(fill1(Key::PanelSubsInvited, &invited.to_string()));
        }
        parts.push(t(next).to_string());
        parts.join(" · ")
    };
    match roster {
        Some(d) => {
            let n = panel::bench_into(d, rows);
            s.toast.say(said(n, Key::SubsBenchNextGuild));
        }
        None => {
            let Some(mut draft) = crate::amanah::Draft::read(&s.data, me) else {
                s.fail(crate::actions::Refusal::named(crate::amanah::DRAFT_UNREADABLE.into()));
                return;
            };
            let n = panel::bench_list_into(&mut draft.verifiers, rows);
            match draft.write(&s.data, me) {
                Ok(()) => {
                    if let Some(d) = s.draft.as_mut() {
                        d.verifiers = draft.verifiers;
                    }
                    s.toast.say(said(n, Key::SubsBenchNextJudge));
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}
