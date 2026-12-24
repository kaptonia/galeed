use crate::action::{apply, Action, Applied};
use backup::{Bk, BkStep, RestoreFrom};
use crate::firstrun::{Author, Grantee};
use crate::lang::{fill1, fill2, fill3, t, Key};
use crate::nav::{History, Place, Route, Section, Stack};
use crate::shell::{build_kind, Page, Shell};
use crate::task::Done;
use crate::trace::{self, Sink};
use galeed_ui::button::{self as key, Phase, Role};
use galeed_ui::egui;
use galeed_ui::icons::Glyph;
use galeed_ui::kv::Val;
use galeed_ui::mark::Mark;
use galeed_ui::palette::{c, Tone as PillTone, C};
use galeed_ui::toast::{Toasts, Tone};
use galeed_ui::tokens::{self as tk, Type};
use galeed_ui::{card, datepick, drop, fields, fold, full, input, kv, mark, menu, motion, page, paint, pick, pin, rail, seg, sheet, skin, states, table, toggle, width};

pub const W: f32 = 1180.0;
pub const H: f32 = 760.0;
pub const MIN_W: f32 = galeed_ui::tokens::RAIL_W + 2.0 * galeed_ui::tokens::PAGE_PAD + galeed_ui::tokens::MAIN_MIN_W;
pub const MIN_H: f32 = 560.0;

#[derive(Default)]
struct Typed {
    proxy: crate::proxycells::Cells,
    home: String,
    migrate: String,
    adopt: String,
    node_new: std::collections::BTreeMap<u64, String>,
    index_new: std::collections::BTreeMap<u64, String>,
    rest_new: std::collections::BTreeMap<u64, (String, crate::secret::Secret)>,
    chain_cells: Vec<String>,
    wiz_cells: Vec<String>,
    annotate_subject: String,
    annotate_note: String,
}

struct Win {
    shell: Shell,
    toasts: Toasts,
    typed: Typed,
    reaped: Option<crate::task::Reaped>,
    opened: Option<crate::ledgerx::Detail>,
    last_tick: f64,
    faults_told: usize,
    card_follows: bool,
    ux: Ux,
    asker: crate::platform::Asker,
    asks_which: bool,
    backdrop: Option<(galeed_os::Window, bool, bool)>,
    asks_motion: bool,
    reads_behind: bool,
    reduced: bool,
    motion_asked: Option<f64>,
    painted_lang: crate::lang::Lang,
    drops: Option<crate::platform::drops::Watcher>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {}

const CLI_SWITCHES_TAG: u64 = u64::MAX - 1;

const UPDATE_FETCH_TAG: u64 = u64::MAX - 2;

const UPDATE_OPEN_TAG: u64 = u64::MAX - 3;

pub const ROT_READ_EVERY: f64 = 15.0;

impl Win {
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.turn(ui.ctx());
        crate::window::desk_window::page_shown(ui.ctx(), self.ux.nav.place, self.shell.desk.page);
        self.paint(ui);
    }

    fn turn(&mut self, ctx: &egui::Context) {
        let _logic = galeed_ui::motion::Logic::begin(ctx);
        let _road = crate::reads::Road::begin();
        let now = galeed_ui::motion::now(ctx);
        self.faults_told = self.shell.bound_faults(self.faults_told);
        self.land(ctx, now);
        if self.shell.rows_wanted.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.ensure_rows(now);
        }
        for a in std::mem::take(&mut self.shell.door_told) {
            self.told(a, None, now);
        }
        if let Some((tx, cap)) = self.ux.u3.bump_press.clone() {
            if !self.shell.tasks.in_flight(crate::task::Kind::Anchor) {
                self.ux.u3.bump_press = None;
                let offer = self.shell.stuck.as_ref().filter(|s| s.txs.last() == Some(&tx)).map(|s| s.offer.clone());
                match offer {
                    Some(crate::task::Offer::Resend { fees, .. } | crate::task::Offer::Unheld { fees, .. }) if fees.max_fee <= cap => self.bump_go(tx, cap, now),
                    Some(crate::task::Offer::Resend { .. } | crate::task::Offer::Unheld { .. }) => {}
                    _ => self.ux.u3.confirm = None,
                }
            }
        }
        if self.shell.queue.submitted().is_empty() {
            self.shell.resume_blocked = None;
        } else if self.ux.u3.bump_press.is_some() {
        } else if now - self.shell.resumed_at > 15.0 {
            self.shell.resumed_at = now;
            if crate::action::held_back(&self.shell, &Action::Resume).is_none() {
                let _ = crate::action::apply(&mut self.shell, Action::Resume);
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((15.0 - (now - self.shell.resumed_at)).max(0.5)));
        }
        set_receipts_stalled(self.shell.resume_blocked.is_some());
        if ctx.input(|i| !i.events.is_empty() || i.pointer.delta() != egui::Vec2::ZERO) {
            self.ux.last_input = now;
        }
        self.ux.pen_look |= ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true) | egui::Event::PointerButton { pressed: true, .. })));
        if self.ux.pen_look && self.shell.tasks.flying().is_empty() {
            self.ux.pen_look = false;
            if crate::action::pen_again(&mut self.shell) {
                self.ensure_rows(now);
            }
        }
        if self.shell.idle_tick(self.ux.last_input, now) {
            self.ux.gate_clear();
            self.sheets_clear();
        }
        if let Some(at) = crate::machine::locks_at(&self.shell.machine, self.ux.last_input).filter(|_| self.shell.unlocked()) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(0.5)));
        }
        let quiet = self.ux.wizard.is_some();
        let mut rang: Vec<String> = Vec::new();
        if self.ux.wizard_asked {
            rang = self.own_rang();
            for n in std::mem::take(&mut self.shell.fresh) {
                rang.push(match subject_said(n.item) {
                    true => fill2(Key::SaidNotice, t(item_key(n.item)), &self.entry_say(&n.subject)),
                    false => fill1(Key::SaidAlarm, t(item_key(n.item))),
                });
            }
        }
        if let (Some(first), false) = (rang.first(), quiet) {
            let more = if rang.len() > 1 { fill1(Key::SaidMoreAlerts, &(rang.len() - 1).to_string()) } else { String::new() };
            self.toasts.say_full(first.clone(), &more, "", Tone::Alert, now);
        }
        if self.ux.wizard_asked && !quiet {
            if let Some(was) = crate::home::moved_unsaid() {
                self.toasts.say(fill1(Key::MachineMovedFrom, &was.display().to_string()), Tone::Note, now);
            }
        }
        if std::mem::take(&mut self.shell.attention) && !quiet {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Critical));
        }
        self.own_turn(ctx, now);
        self.tick(ctx, now);
        self.keep_draining(ctx);
    }

    fn keep_draining(&self, ctx: &egui::Context) {
        if self.shell.tasks.polled() || crate::task::rang_lately() {
            ctx.request_repaint_after(crate::task::RING_EVERY);
        }
    }

    fn paint(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = galeed_ui::motion::now(&ctx);
        if self.asks_motion && self.motion_asked.map(|at| now < at || now - at > 2.0).unwrap_or(true) {
            self.motion_asked = Some(now);
            self.reduced = galeed_os::reduce_motion();
        }
        galeed_ui::motion::set_reduced(&ctx, self.reduced);
        self.draw_frame(ui);
        if ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("galeed-copied"))).is_some() {
            self.toasts.say(t(Key::SaidCopied), Tone::Note, now);
        }
        let spoke = crate::lang::lang();
        if spoke != self.painted_lang {
            self.painted_lang = spoke;
            galeed_ui::flow::retext(&ctx);
        }
        galeed_ui::hand::finish(&ctx);
    }

    fn draw_frame(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        galeed_ui::probe::begin(ctx);
        let now = galeed_ui::motion::now(&ctx);
        let blend = skin::follow(ctx, self.appearance());
        let follows = self.appearance() == skin::Appearance::System;
        if let Some((w, dark, followed)) = self.backdrop.as_mut() {
            if (blend > 0.5) != *dark || follows != *followed {
                (*dark, *followed) = (blend > 0.5, follows);
                galeed_os::backdrop_appearance(*w, *dark, *followed);
            }
        }
        self.shortcuts(ctx, now);
        self.chrome(ui, now);
        crate::window::desk_window::sync_nav(&mut self.shell.desk, &mut self.ux.nav);
        self.paths_ask(ctx);
        self.tell_faults(now);
        self.toasts.set_labels(t(Key::ToastDetail), t(Key::ToastHideDetail), t(Key::ToastClose));
        let left = if self.rail_shown() { tk::RAIL_W } else { 0.0 };
        let drawn = self.toasts.draw(ctx, left);
        if let Some(tag) = drawn.pressed {
            self.toast_pressed(tag, now);
        }
        crate::window::desk_window::overlays(ctx, &mut self.shell);
        galeed_ui::layer::fade_out(ctx);
        self.keep_draining(ctx);
    }

    fn toast_pressed(&mut self, tag: u64, now: f64) {
        if tag == CLI_SWITCHES_TAG {
            self.go_cli_switches(now);
        } else if tag == UPDATE_FETCH_TAG {
            self.own_update_go(update::Press::Fetch, now, false);
        } else if tag == UPDATE_OPEN_TAG {
            self.own_update_go(update::Press::Open, now, false);
        } else {
            self.view_task(tag, now);
        }
    }

    fn appearance(&self) -> skin::Appearance {
        self.shell.machine.appearance.as_deref().and_then(skin::Appearance::named).unwrap_or_default()
    }
}

pub(super) fn seq_label(seq: impl std::fmt::Display) -> String {
    format!("#{seq}")
}

fn done_is_bad(d: &Done) -> bool {
    match d {
        Done::Chain { gas_wei: None, .. } => true,
        _ => false,
    }
}

fn folder_of(path: &str) -> String {
    std::path::Path::new(path).parent().map(|d| width::file_name(&d.display().to_string())).unwrap_or_default()
}

impl eframe::App for Win {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        desk_clicks::one_place(ctx, raw);
        if let Some(w) = self.drops.as_ref() {
            feed_drops(raw, w.hovering(), w.take());
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.turn(ctx);
        if self.reads_behind {
            self.bar_turn(ctx, galeed_ui::motion::now(ctx));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        self.paint(ui);
        if self.shell.rows_wanted.load(std::sync::atomic::Ordering::Relaxed) && self.rows_askable() {
            ui.ctx().request_repaint();
        }
        if self.reads_behind {
            self.about_window(ui.ctx());
        }
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        if galeed_ui::material::glass() { [0.0; 4] } else { galeed_ui::palette::canvas() }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.drops_let_go();
        if let Applied::Stopped(r) = apply(&mut self.shell, Action::Quit) {
            self.reaped = Some(r);
        }
        crate::keybox::lock();
    }
}

impl Win {
    pub(super) fn drops_let_go(&mut self) {
        if let Some(w) = self.drops.take() {
            w.stop();
        }
    }
}

pub(super) fn feed_drops(raw: &mut egui::RawInput, hovering: bool, dropped: Vec<std::path::PathBuf>) {
    if hovering && raw.hovered_files.is_empty() {
        raw.hovered_files.push(egui::HoveredFile::default());
    }
    raw.dropped_files.extend(dropped.into_iter().map(|p| egui::DroppedFile { path: Some(p), ..Default::default() }));
}

fn gap_say(g: crate::watchx::Gap) -> String {
    use crate::watchx::Say;
    let n = g.n.to_string();
    let _days = g.secs.map(|s| s.div_ceil(86_400).max(1).to_string()).unwrap_or_default();
    match g.say {
        Say::UnanchoredRead => fill1(Key::GapUnanchoredRead, &n),
        Say::Unanchored => fill1(Key::GapUnanchored, &n),
        Say::Queue => fill1(Key::GapQueue, &n),
        Say::NoChainTime => fill1(Key::GapNoChainTime, &n),
        Say::BackupRead => fill1(Key::GapMirrorRead, &n),
        Say::BackupNever => t(Key::GapBackupNever).to_string(),
        Say::BackupBehind => fill1(Key::GapBackupBehind, &n),
        Say::BackupFailed => t(Key::GapBackupFailed).to_string(),
        Say::AuditRun => fill1(Key::GapAuditRun, &n),
        Say::AuditGaps => fill1(Key::GapAuditGaps, &n),
        Say::AuditUnavailable => fill1(Key::GapAuditUnavailable, &n),
        Say::AuditBroken => fill1(Key::GapAuditBroken, &n),
    }
}

impl Win {
    fn kind_word(&self, k: crate::task::Kind) -> Key {
        if k == crate::task::Kind::Fetch && self.shell.fetch_checks_tail {
            Key::TaskCheckTail
        } else {
            task_key(k)
        }
    }

    pub(super) fn word_of(&self, k: crate::task::Kind) -> Key {
        self.ux.asked.iter().rev().find(|a| a.kind == k).map(|a| a.word).unwrap_or_else(|| self.kind_word(k))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) kind: crate::task::Kind,
    pub(super) word: Key,
    pub(super) rail: bool,
}

impl Win {
    fn paths_landed(&mut self, ctx: &egui::Context, landed: &[crate::task::Outcome]) {
        let pass = galeed_ui::motion::pass(ctx);
        for o in landed.iter().filter(|o| o.kind == crate::task::Kind::Path) {
            let ticket = ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).ticket.take());
            match &o.result {
                Ok(Done::Path(Some(p))) => {
                    if let Some(site) = ticket {
                        ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).answer = Some((site, p.clone(), pass)));
                    }
                }
                Ok(_) | Err(_) => {}
            }
        }
        ctx.data_mut(|d| {
            let m = d.get_temp_mut_or_default::<PathMail>(path_mail());
            if m.answer.as_ref().is_some_and(|a| a.2 + 2 < pass) {
                m.answer = None;
            }
        });
    }

    fn paths_ask(&mut self, ctx: &egui::Context) {
        let Some((site, kind)) = ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).asked.take()) else {
            return;
        };
        if self.shell.tasks.in_flight(crate::task::Kind::Path) {
            let now = galeed_ui::motion::now(&ctx);
            self.toasts.say(t(Key::PathAlreadyOpen), Tone::Note, now);
            return;
        }
        if kind == crate::platform::Pick::FileOrFolder && self.asks_which {
            self.ux.pick_which = Some(site);
            return;
        }
        match (self.asker)(kind) {
            Ok(wait) => {
                if crate::action::wait_path(&mut self.shell, wait) == crate::task::Spawned::Started {
                    ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).ticket = Some(site));
                }
            }
            Err(f) => self.shell.faults.push(f),
        }
    }
}


impl Win {
    fn act(&mut self, a: Action, now: f64) -> Applied {
        let word = own::action_word(&a);
        self.act_said(a, word, now)
    }

    pub(super) fn act_said(&mut self, a: Action, word: Option<Key>, now: f64) -> Applied {
        if matches!(a, Action::OpenEntry { .. }) {
            self.opened = None;
        }
        let want = match &a {
            Action::OpenEntry { id } => Some(id.clone()),
            _ => None,
        };
        if let Some(k) = task_of(&a) {
            self.ux.origin.retain(|(x, _, _)| *x != k);
            let h = self.hist().clone();
            self.ux.origin.push((k, self.ux.nav.stack, h));
        }
        self.tell_faults(now);
        self.ux.acting = word;
        let applied = apply(&mut self.shell, a);
        if applied == Applied::Started(crate::task::Kind::Gate) {
            self.ux.gate_site = None;
        }
        let r = self.told(applied, want, now);
        self.ux.acting = None;
        r
    }

    pub(super) fn note(&mut self, a: Action) -> Applied {
        let word = own::action_word(&a);
        let r = apply(&mut self.shell, a);
        if let Applied::Started(k) = r {
            let word = word.unwrap_or_else(|| self.kind_word(k));
            self.ux.asked.retain(|x| x.kind != k);
            self.ux.asked.push(Asked { kind: k, word, rail: false });
        }
        r
    }

    fn entry_say(&self, id: &str) -> String {
        let _chain_now = self.shell.chain_now();
        self.shell
            .rows
            .as_ref()
            .and_then(|(rows, _)| rows.iter().find(|r| r.id.eq_ignore_ascii_case(id)).map(|r| seq_label(r.seq)))
            .unwrap_or_else(|| crate::ledgerx::short(id))
    }

    fn id_name(&self, id: &str) -> String {
        self.shell.identities.as_ref().and_then(|reg| reg.find(id)).map(identity::id_name).unwrap_or_else(|| t(Key::Unnamed).to_string())
    }

    fn told(&mut self, applied: Applied, want: Option<String>, now: f64) -> Applied {
        let (said, tone) = match applied.clone() {
            Applied::Shown(_) | Applied::ChainsListed(_) => (String::new(), Tone::Note),
            Applied::SeatKept(_) => (String::new(), Tone::Note),
            Applied::CliPassAdded { .. } => (String::new(), Tone::Note),
            Applied::CliPassDropped { .. } => (t(Key::SaidCliPassDropped).to_string(), Tone::Note),
            Applied::Started(k) => {
                let word = self.ux.acting.take().unwrap_or_else(|| self.kind_word(k));
                if matches!(k, crate::task::Kind::Vault | crate::task::Kind::Gate) {
                    self.ux.gated.retain(|(x, _)| *x != k);
                    self.ux.gated.push((k, word));
                }
                self.ux.asked.retain(|x| x.kind != k);
                self.ux.asked.push(Asked { kind: k, word, rail: true });
                (String::new(), Tone::Note)
            }
            Applied::Refused(k) => (fill1(Key::SaidInFlight, t(self.word_of(k))), Tone::Bad),
            Applied::Stopped(r) => (fill1(Key::SaidReaped, &r.joined.to_string()), Tone::Note),
            Applied::Seated(r) => (fill1(Key::SaidSeated, t(id_seat_key(r))), Tone::Note),
            Applied::Identities(_) | Applied::FreshWords | Applied::WordsShown | Applied::WordsHidden => (String::new(), Tone::Note),
            Applied::Unlocked | Applied::LockedUp => (String::new(), Tone::Note),
            Applied::PinChanged => (t(Key::SaidPinChanged).to_string(), Tone::Note),
            Applied::AutoAnchor(on) => (fill1(Key::SaidAutoAnchor, t(if on { Key::On } else { Key::Off })), Tone::Note),
            Applied::NetworkChosen { name, .. } => (fill1(Key::SaidNetworkChosen, &network_label(&name)), Tone::Note),
            Applied::AutoLockSet { on: true, secs } => (fill1(Key::SaidAutoLockOn, &(secs / 60).to_string()), Tone::Note),
            Applied::AutoLockSet { on: false, .. } => (t(Key::SaidAutoLockOff).to_string(), Tone::Note),
            Applied::PrimarySet { id } => (fill1(Key::SaidPrimarySet, &self.id_name(&id)), Tone::Note),
            Applied::BackupRestored(done) => {
                let said = format!("{} · {}", t(Key::SaidBackupRestored), backup_content(&done.summary));
                let aside: Vec<String> = done.aside.iter().map(|at| fill1(Key::SaidOldDataAside, &at.display().to_string())).collect();
                if aside.is_empty() {
                    (said, Tone::Note)
                } else {
                    self.toasts.say_full(said, &aside.join(" · "), "", Tone::Note, now);
                    (String::new(), Tone::Note)
                }
            }
            Applied::Resumed(_) | Applied::CaughtUp { .. } => (String::new(), Tone::Note),
            Applied::Consented { .. } => (String::new(), Tone::Note),
            Applied::KeyboxReset => (t(Key::SaidKeyboxReset).to_string(), Tone::Note),
            Applied::MachineAside { to, .. } => (fill1(Key::SaidMachineAside, &to), Tone::Note),
            Applied::Recovered => (t(Key::SaidRecovered).to_string(), Tone::Note),
            Applied::FreshDropped => {
                self.ux.id_confirming = false;
                self.ux.id_confirm = Default::default();
                self.ux.id_words_open = false;
                self.ux.id_words_seen = false;
                (String::new(), Tone::Note)
            }
            Applied::IdentityMade { restored, id, .. } => {
                self.ux.id_confirming = false;
                self.ux.id_confirm = Default::default();
                self.ux.id_words_open = false;
                self.ux.id_words_seen = false;
                let name = if self.ux.id_new_label.trim().is_empty() { self.id_name(&id) } else { self.ux.id_new_label.trim().to_string() };
                if !restored && self.shell.unfetched.is_some() {
                    self.toasts.say_full(fill1(Key::SaidIdentityMade, &name), t(Key::ChainOnlyRestore), "", Tone::Note, now);
                    (String::new(), Tone::Note)
                } else {
                    (if restored { t(Key::SaidKeyRestoredPlain).to_string() } else { fill1(Key::SaidIdentityMade, &name) }, Tone::Note)
                }
            }
            Applied::IdentityNamed { label: name, .. } => {
                if name.is_empty() {
                    (t(Key::SaidNameCleared).to_string(), Tone::Note)
                } else {
                    (fill1(Key::SaidRenamed, &name), Tone::Note)
                }
            }
            Applied::IdentitySwitched { id } => (fill1(Key::SaidIdentitySwitched, &self.id_name(&id)), Tone::Note),
            Applied::IdentityKept { .. } => (String::new(), Tone::Note),
            Applied::IdentityDeleted { .. } => (fill1(Key::SaidIdentityDeleted, &self.ux.id_deleting.take().unwrap_or_else(|| t(Key::Unnamed).to_string())), Tone::Note),
            Applied::KeyBackedUp { path, .. } => (fill1(Key::SaidKeyBackedUp, &folder_of(&path)), Tone::Note),
            Applied::Homed { root, mode } => (fill2(Key::SaidHomed, &folder_of(&root), t(if mode.writable() { Key::NoteWriter } else { Key::NoteReader })), Tone::Note),
            Applied::Migrated { root } => (fill1(Key::SaidMigrated, &folder_of(&root)), Tone::Note),
            Applied::Capped(n) => (fill1(Key::SaidCapped, &size_say(n)), Tone::Note),
            Applied::Endpoints(n) => (fill1(Key::SaidEndpoints, &n.to_string()), Tone::Note),
            Applied::LogAsks(_) => (String::new(), Tone::Note),
            Applied::RestMode(on) => (t(if on { Key::SaidRestOn } else { Key::SaidRestOff }).to_string(), Tone::Note),
            Applied::RestAdded { base } => (fill1(Key::SaidRestAdded, &galeed_net::sayable(&base)), Tone::Note),
            Applied::RestKeyed { base } => (fill1(Key::SaidRestKeyed, &galeed_net::sayable(&base)), Tone::Note),
            Applied::RestRemoved { .. } => (t(Key::SaidRestRemoved).to_string(), Tone::Note),
            Applied::LogIndexAdded { url, .. } => (fill1(Key::SaidLogIndexAdded, &galeed_net::sayable(&url)), Tone::Note),
            Applied::LogIndexRemoved { .. } => (t(Key::SaidLogIndexRemoved).to_string(), Tone::Note),
            Applied::ChainRemoved { .. } => (String::new(), Tone::Note),
            Applied::Genesised { .. } => {
                self.shell.reread(crate::shell::Reread::Wrote);
                self.ux.wiz_statement.clear();
                (t(Key::SaidGenesisedPlain).to_string(), Tone::Note)
            }
            Applied::AdoptedInPlace { entries, linked, label: _ } => (fill3(Key::SaidAdopted, &entries.to_string(), &linked.to_string(), t(Key::AdoptedNeedsChain)), Tone::Note),
            Applied::Opened { .. } => {
                self.read_detail(want.as_deref());
                (String::new(), Tone::Note)
            }
            Applied::Annotated(_) => {
                self.shell.reread(crate::shell::Reread::Wrote);
                (t(Key::SaidAnnotated).to_string(), Tone::Note)
            }
            Applied::Every(n) => (fill1(Key::SaidAuditEvery, &n.to_string()), Tone::Note),
            Applied::Gas { gas, .. } => (fill1(Key::SaidGas, &gas.to_string()), Tone::Note),
            Applied::Queued { queued, .. } => {
                self.shell.reread(crate::shell::Reread::Wrote);
                (fill1(Key::SaidQueued, &queued.to_string()), Tone::Note)
            }
            Applied::Spoken(l) => (fill1(Key::SaidLang, l.label()), Tone::Note),
            Applied::Zoned(z) => (fill1(Key::SaidZone, zone_label(z)), Tone::Note),
            Applied::Appeared(a) => (fill1(Key::SaidAppearance, appearance_label(&a)), Tone::Note),
            Applied::ProxySet(c) => (fill1(Key::SaidProxy, &proxy_label(&c)), Tone::Note),
            Applied::CliPathRead(_) => (String::new(), Tone::Note),
            Applied::Desk(_) | Applied::DeskLater(_) => (String::new(), Tone::Note),
            Applied::CliAnchorSet(to) => (fill1(Key::SaidCliAnchor, t(cli_anchor_label(to))), Tone::Note),
            Applied::Update(crate::update::Did::Shown(at)) => (fill1(Key::UpdatePackageAt, &at), Tone::Note),
            Applied::Update(crate::update::Did::Unmatched(v)) => {
                self.toasts.say_full(fill1(Key::UpdateSumsFailed, &crate::update::shown(v)), t(Key::UpdateDeletedSmall), "", Tone::Bad, now);
                (String::new(), Tone::Bad)
            }
            Applied::Update(_) => (String::new(), Tone::Note),
            Applied::CliDesktopSet(on) => (t(if on { Key::SaidCliDesktopOn } else { Key::SaidCliDesktopOff }).to_string(), Tone::Note),
            Applied::CliAloneSet(Some(expires)) => (fill1(Key::SaidCliAloneOn, &settings::cli_expiry_said(expires, crate::when::zone())), Tone::Note),
            Applied::CliAloneSet(None) => (t(Key::SaidCliAloneOff).to_string(), Tone::Note),
            Applied::SendAsked { count } => {
                self.shell.attention = true;
                (fill1(Key::SaidSendAsked, &count.to_string()), Tone::Alert)
            }
            Applied::Trouble(f) => {
                if crate::watchx::is_network(&f) {
                    self.say_fault(&f, now);
                }
                (String::new(), Tone::Bad)
            }
        };
        let next = match &applied {
            Applied::Genesised { next, .. }
            | Applied::Queued { next, .. } => Some(*next),
            _ => None,
        };
        let out = match &applied {
            _ => None,
        };
        let why = out.and_then(|x| self.landing_note(x));
        let followed = self.followed_write(&applied);
        let offline = matches!(applied, Applied::Queued { .. }) && self.shell.status.is_some();
        if !said.is_empty() {
            if offline {
                self.toasts.say_full(said, t(Key::OfflineCheckFirst), "", tone, now);
            } else if next == Some(crate::action::Next::Wait) && followed.is_none() {
                self.toasts.say_full(said, t(Key::QueueWaitNext), "", tone, now);
            } else if let Some(w) = why {
                self.toasts.say_full(said, &w, "", tone, now);
            } else {
                self.toasts.say(said, tone, now);
            }
        }
        if next == Some(crate::action::Next::Send) {
            let n = crate::onchain::batch_count_here(&self.shell);
            self.u3_open_confirm(U3Confirm::Send { count: n });
        }
        if let Applied::Trouble(f) = &applied {
            if self.ux.id_modal.is_some() {
                self.ux.id_trouble = Some(f.clone());
            }
        }
        applied
    }

    pub(super) fn card_batch(&self) -> Option<usize> {
        let n = self.shell.sendable_here();
        (n > 0).then_some(n)
    }

    pub(super) fn followed_write(&self, applied: &Applied) -> Option<String> {
        match applied {
            Applied::Queued { id, .. } if self.card_follows => Some(id.clone()),
            _ => None,
        }
    }

    pub(super) fn card_for(&mut self, own: String) {
        self.ux.u3.card_step = None;
        self.ux.u3.follow = Some(own);
        if let Some(n) = self.card_batch() {
            self.card_stepped(0);
            self.u3_open_confirm(U3Confirm::Send { count: n });
        }
    }

    fn card_stepped(&mut self, done: usize) {
        let left = self.ux.u3.follow.as_deref().and_then(|own| self.shell.batches_through(own)).unwrap_or(1);
        self.ux.u3.card_step = Some((done + 1, done + left));
    }

    pub(super) fn card_step(&self) -> Option<(usize, usize)> {
        self.ux.u3.follow.as_ref()?;
        self.ux.u3.card_step.filter(|(_, n)| *n > 1)
    }

    pub(super) fn act_carded(&mut self, a: Action, now: f64) -> Applied {
        self.card_follows = true;
        let r = self.act(a, now);
        self.card_follows = false;
        r
    }

    fn vault_or(&mut self, site: VaultSite, r: Applied, now: f64) {
        if r == Applied::Started(crate::task::Kind::Vault) {
            self.ux.vault_site = Some(site);
        } else if r == Applied::Started(crate::task::Kind::Gate) {
            self.ux.gate_site = Some(site);
        } else {
            self.vault_back(site, r, now);
        }
    }

    fn vault_back(&mut self, site: VaultSite, r: Applied, now: f64) {
        match site {
            VaultSite::Wizard => match r {
                Applied::Unlocked => self.ux.gate_clear(),
                Applied::Trouble(_) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.pin.clear();
                    self.ux.pin_again.clear();
                }
                _ => {}
            },
            VaultSite::Change => match r {
                Applied::PinChanged => {
                    self.ux.gate_clear();
                    self.ux.id_close();
                }
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.pin_again.clear();
                    self.ux.pin_old.clear();
                    self.ux.id_trouble = Some(f);
                }
                _ => {}
            },
            VaultSite::Gate => match r {
                Applied::Unlocked | Applied::Recovered | Applied::KeyboxReset | Applied::MachineAside { .. } => self.ux.gate_clear(),
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.pin_again.clear();
                    let burnt = self.shell.vault.is(crate::keybox::State::LockedOut) && f.which() == Some(crate::fault::Known::PinWrong);
                    if f.which() == Some(crate::fault::Known::KdfBelowFloor) {
                        self.ux.gate_reseal = true;
                        self.ux.pin_shake = None;
                    }
                    self.ux.gate_trouble = if burnt {
                        None
                    } else if f.which() == Some(crate::fault::Known::PinWrong) {
                        Some(fill1(Key::PinWrongLeft, f.tail()))
                    } else if f.which() == Some(crate::fault::Known::KdfBelowFloor) {
                        Some(format!("{} {}", f.human(), f.next()))
                    } else {
                        Some(f.human().to_string())
                    };
                }
                _ => {}
            },
            VaultSite::Words => match r {
                Applied::WordsShown => self.ux.pin_shake = None,
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.id_trouble = Some(f);
                }
                _ => {}
            },
            VaultSite::Backup => self.bk_back(r, now),
            VaultSite::Cli => match r {
                Applied::CliAloneSet(_) => self.cli_close(),
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.cli_trouble = Some(f);
                }
                _ => {}
            },
            VaultSite::CliPass => match r {
                Applied::CliPassAdded { pass, .. } => {
                    self.ux.pass_pin.clear();
                    self.ux.pass_out = Some(pass);
                }
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.pass_pin.clear();
                    self.ux.pass_trouble = Some(f);
                }
                _ => {}
            },
            VaultSite::Id => match r {
                Applied::Trouble(f) => {
                    self.ux.pin_shake = Some(now);
                    self.ux.id_trouble = Some(f);
                }
                r if !id_sheet_stays(&r) => self.ux.id_close(),
                _ => {}
            },
        }
    }
}

fn id_sheet_stays(r: &Applied) -> bool {
    use crate::task::Kind;
    match r {
        Applied::Trouble(_) | Applied::Refused(_) | Applied::FreshWords => true,
        Applied::Started(k) => !matches!(k, Kind::Seat | Kind::Keystore),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PinSaid {
    Gate,
    Sheet,
    Toast,
}

impl Win {
    fn take_first_pin(&mut self, now: f64, said_at: PinSaid) -> bool {
        let pin = std::mem::take(&mut self.ux.pin);
        match crate::keybox::pin_trouble(pin.expose()) {
            None => {
                self.ux.pin_again = pin;
                true
            }
            Some(why) => {
                self.ux.pin_shake = Some(now);
                let f = crate::fault::Fault::known(crate::fault::Known::PinShape, why.as_str().to_string());
                let said = t(if why == crate::keybox::PinTrouble::Shape { Key::PinRules } else { Key::PinTooSimple });
                match said_at {
                    PinSaid::Gate => self.ux.gate_trouble = Some(said.to_string()),
                    PinSaid::Sheet => self.ux.pin_why = Some(said),
                    PinSaid::Toast => self.toasts.say_full(said.to_string(), "", &f.shown(), Tone::Bad, now),
                }
                false
            }
        }
    }

    fn say_fault(&mut self, f: &crate::fault::Fault, now: f64) {
        let (what, mut next) = (f.human().to_string(), f.next());
        if f.which() == Some(crate::fault::Known::Locked) && self.shell.vault.absent() {
            next = t(Key::FaultNextNoPinYet).to_string();
        }
        let mut act: Option<(String, String)> = None;
        if f.which() == Some(crate::fault::Known::InsufficientFunds) {
            let named = crate::action::funds_key(f.tail());
            let short = named.or(self.shell.anchor);
            match crate::action::funds_of(f.tail()) {
                Some((need, have)) => next = fill2(Key::FundsNeedHave, &self.basis_fee_words(need), &self.basis_gas_words(&eth_held(have))),
                None if named.is_some() && named != self.shell.anchor => next.clear(),
                None => {}
            }
            act = short.map(|a| (t(Key::IdDoCopy).to_string(), a.hex()));
        }
        if f.which() == Some(crate::fault::Known::CliWriting) {
            let go = vec![(t(Key::CliWritingGo).to_string(), galeed_ui::toast::Act::Tag(CLI_SWITCHES_TAG))];
            self.toasts.say_keys(what, &next, &f.shown(), Tone::Bad, now, go);
            return;
        }
        self.toasts.say_with(what, &next, &f.shown(), Tone::Bad, now, act);
    }

    fn tell_faults(&mut self, now: f64) {
        let n = self.shell.faults.len();
        if self.faults_told > n {
            self.faults_told = n;
        }
        let shut = self.shell.vault.gate_up();
        for i in self.faults_told..n {
            let f = self.shell.faults[i].clone();
            let locked = f.which() == Some(crate::fault::Known::Locked);
            let pin = matches!(f.which(), Some(crate::fault::Known::PinWrong));
            let exit_unread = f.then_key() == Some(Key::ExitRetryLater);
            if (crate::watchx::is_network(&f) && !exit_unread) || (shut && (locked || pin)) || self.sheet_shows(&f) {
                continue;
            }
            self.say_fault(&f, now);
        }
        self.faults_told = n;
    }

    fn sheet_shows(&self, f: &crate::fault::Fault) -> bool {
        let ux = &self.ux;
        let backup = self.shell.failed.get(&crate::task::Kind::Backup);
        [
            ux.id_modal.is_some().then_some(ux.id_trouble.as_ref()).flatten(),
            ux.bk.is_some().then_some(ux.bk_trouble.as_ref()).flatten(),
            ux.bk.is_some().then_some(backup).flatten(),
            ux.cli_sheet.then_some(ux.cli_trouble.as_ref()).flatten(),
            ux.pass_open.then_some(ux.pass_trouble.as_ref()).flatten(),
            matches!(ux.u3.form, Some(U3Form::Annotate)).then_some(ux.annotate_why.as_ref().map(|(_, x)| x)).flatten(),
            ux.chain_sheet.then_some(ux.chain_trouble.as_ref()).flatten(),
            ux.chain_move.is_some().then_some(ux.move_trouble.as_ref()).flatten(),
            ux.wiz_own_page.then_some(ux.wiz_trouble.as_ref()).flatten(),
        ]
        .into_iter()
        .flatten()
        .any(|x| x == f)
    }
}

fn task_of(a: &Action) -> Option<crate::task::Kind> {
    use crate::task::Kind;
    Some(match a {
        Action::Reconcile => Kind::Reconcile,
        Action::Measure => Kind::Archive,
        Action::ReadChain => Kind::Chain,
        Action::AddChain { .. } | Action::ChooseChain { .. } => Kind::ChainCheck,
        Action::SelfCheck => Kind::SelfCheck,
        Action::SendBatch { .. } | Action::BumpFee { .. } => Kind::Anchor,
        _ => return None,
    })
}

pub enum Start {
    Page(Page),
    Place(Place, bool),
    Scene(Scene),
}

pub struct FaceReading {
    pub width: f32,
    pub right_widget: f32,
    pub right_text: f32,
    pub rows: usize,
    pub tables: Vec<galeed_ui::probe::Took>,
    pub inner: Option<bool>,
    pub inner_right: Option<f32>,
    pub inner_head: Option<String>,
    pub inner_head_keys: Option<bool>,
    pub inner_history: Option<(bool, bool)>,
    pub route: String,
    pub inner_route: Option<String>,
    pub texts: Vec<String>,
    pub cells: Vec<CellFit>,
    pub justified_texts: usize,
    pub tiles: Vec<(egui::Rect, bool)>,
}

pub struct CellFit {
    pub width: f32,
    pub over: usize,
    pub wrapped: usize,
}

#[derive(Default)]
struct Ux {
    #[allow(dead_code)]
    bridge_sheet: Option<crate::bridge::Sheet>,
    #[allow(dead_code)]
    bridge_trying: Option<(crate::bridge::Amount, u64)>,
    update_notice: Option<(u64, crate::update::Say)>,
    about_open: bool,
    about_icon: Option<egui::TextureHandle>,
    register_at: Option<String>,
    watch_rows: Option<Vec<crate::watchx::Row>>,
    wiz_from: Option<(crate::roles::Role, Stack, Option<Place>, Option<History>)>,
    wiz_open_seat: bool,
    wiz_exit_ask: bool,
    bk: Option<Bk>,
    bk_step: BkStep,
    bk_path: String,
    bk_pw: crate::secret::Secret,
    bk_pw2: crate::secret::Secret,
    bk_pin: crate::secret::Secret,
    bk_dir: String,
    bk_trouble: Option<crate::fault::Fault>,
    cli_sheet: bool,
    cli_pin: crate::secret::Secret,
    cli_span: [String; 3],
    cli_never: bool,
    cli_trouble: Option<crate::fault::Fault>,
    pass_open: bool,
    pass_note: String,
    pass_pin: crate::secret::Secret,
    pass_out: Option<crate::secret::Secret>,
    pass_for_ai: bool,
    pass_drop: Option<String>,
    pass_trouble: Option<crate::fault::Fault>,
    search: std::collections::BTreeMap<&'static str, String>,
    range: std::collections::BTreeMap<&'static str, (String, String)>,
    nav: skeleton::Frame,
    wizard: Option<crate::nav::Step>,
    wizard_asked: bool,
    vault_absent: Option<bool>,
    wizard_forced: bool,
    confirm_genesis: bool,
    lang_for: Option<Option<std::path::PathBuf>>,
    page_seen: Option<Page>,
    page_drops: bool,
    now: f64,
    dir_sheet: Option<settings::DirSheet>,
    pick_which: Option<egui::Id>,
    dir_waiting: bool,
    cap_edit: fields::SavedEdit,
    asks_edit: fields::SavedEdit,
    node_err: std::collections::BTreeMap<u64, crate::lang::Words>,
    index_err: std::collections::BTreeMap<u64, crate::lang::Words>,
    rest_err: std::collections::BTreeMap<u64, (bool, crate::lang::Words)>,
    chain_sheet: bool,
    chain_tab: usize,
    chain_asked: bool,
    chain_trouble: Option<crate::fault::Fault>,
    chain_empty: Vec<usize>,
    chain_index_edited: bool,
    chain_index_cleared: bool,
    chain_seek: bool,
    chain_move: Option<(u64, Option<usize>)>,
    move_trouble: Option<crate::fault::Fault>,
    wiz_own_page: bool,
    wiz_tab: usize,
    wiz_asked: bool,
    wiz_trouble: Option<crate::fault::Fault>,
    wiz_empty: Vec<usize>,
    wiz_index_edited: bool,
    wiz_index_cleared: bool,
    proxy_manual: bool,
    proxy_seeded: bool,
    asked: Vec<Asked>,
    acting: Option<Key>,
    gated: Vec<(crate::task::Kind, Key)>,
    landed: std::collections::BTreeMap<crate::task::Kind, (bool, f64)>,
    origin: Vec<(crate::task::Kind, Stack, History)>,
    syncing: Vec<crate::task::Kind>,
    sync_said: Vec<Result<Done, crate::fault::Fault>>,
    synced_at: Option<f64>,
    wiz_statement: String,
    wiz_network: Option<String>,
    wiz_gas_asked: Option<u64>,
    wiz_gas_seen: Option<f64>,
    wiz_gas_not_seen: bool,
    audit_edit: fields::SavedEdit,
    review_edit: fields::SavedEdit,
    edits_owner: Option<(Option<std::path::PathBuf>, Option<String>, Option<crate::roles::Role>)>,
    u3: U3,
    id_modal: Option<IdModal>,
    id_tab: usize,
    id_words: [crate::secret::Secret; 12],
    id_seat: Option<crate::roles::Role>,
    id_label: String,
    id_new_label: String,
    id_network: Option<String>,
    id_switch_open: Option<String>,
    id_deleting: Option<String>,
    id_delete_ledgers: Vec<crate::roles::Role>,
    id_delete_backup: Option<crate::identity::BackupSeen>,
    migrate_landing: Option<crate::home::Chosen>,
    id_hex: crate::secret::Secret,
    id_ks_path: String,
    id_ks_pw: crate::secret::Secret,
    id_confirm: [crate::secret::Secret; 3],
    id_confirming: bool,
    id_words_open: bool,
    id_words_seen: bool,
    id_pw: crate::secret::Secret,
    id_pw2: crate::secret::Secret,
    id_dir: String,
    id_trouble: Option<crate::fault::Fault>,
    id_auth_waiting: bool,
    id_pin: crate::secret::Secret,
    pin: crate::secret::Secret,
    pin_again: crate::secret::Secret,
    pin_old: crate::secret::Secret,
    gate_recover: bool,
    gate_trouble: Option<String>,
    pin_words: [crate::secret::Secret; 12],
    gate_words_ready: bool,
    gate_file_ready: bool,
    pin_ks_path: String,
    pin_ks_pw: crate::secret::Secret,
    pin_shake: Option<f64>,
    pin_why: Option<&'static str>,
    annotate_why: Option<(bool, crate::fault::Fault)>,
    vault_site: Option<VaultSite>,
    gate_site: Option<VaultSite>,
    gate_reseal: bool,
    gate_aside: Option<crate::home::AsidePlan>,
    gate_aside_trouble: Option<crate::fault::Fault>,
    last_input: f64,
    pen_look: bool,
    cli_path_seen: f64,
    sheet_shake: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum VaultSite {
    Wizard,
    Change,
    Gate,
    Words,
    Id,
    Backup,
    Cli,
    CliPass,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum IdModal {
    New,
    Import,
    Words,
    Switch,
    Delete(String),
    Backup,
    Name(String),
    Pin,
    Primary(String),
}

impl Ux {
    fn id_open(&mut self, m: IdModal) {
        self.id_form_clear();
        self.pin_why = None;
        self.id_modal = Some(m);
    }

    fn gate_clear(&mut self) {
        self.pin.clear();
        self.pin_again.clear();
        self.pin_old.clear();
        for w in self.pin_words.iter_mut() {
            w.clear();
        }
        self.pin_ks_path.clear();
        self.pin_ks_pw.clear();
        self.pin_shake = None;
        self.gate_recover = false;
        self.gate_reseal = false;
        self.gate_trouble = None;
        self.gate_words_ready = false;
        self.gate_file_ready = false;
        self.gate_aside = None;
        self.gate_aside_trouble = None;
    }

    fn row_turn(&self, now: f64) -> bool {
        (!self.pin_again.is_empty() && self.pin.is_empty()) || self.pin_shake.is_some_and(|at| now - at < 0.5)
    }

    fn gate_back(&mut self) {
        for w in self.pin_words.iter_mut() {
            w.clear();
        }
        self.pin_ks_path.clear();
        self.pin_ks_pw.clear();
        self.pin.clear();
        self.pin_again.clear();
        self.gate_recover = false;
        self.gate_trouble = None;
        self.gate_words_ready = false;
        self.gate_file_ready = false;
    }

    fn id_close(&mut self) {
        self.id_modal = None;
        self.id_form_clear();
    }

    fn id_form_clear(&mut self) {
        self.id_trouble = None;
        self.id_auth_waiting = false;
        self.id_confirming = false;
        self.id_confirm = Default::default();
        self.id_words_open = false;
        self.id_words_seen = false;
        for w in self.id_words.iter_mut() {
            w.clear();
        }
        self.id_label.clear();
        self.id_new_label.clear();
        self.id_network = None;
        self.id_hex.clear();
        self.id_ks_pw.clear();
        self.id_pw.clear();
        self.id_pw2.clear();
        self.id_pin.clear();
        self.pin.clear();
        self.pin_again.clear();
        self.pin_old.clear();
        self.pin_shake = None;
    }

    fn claim(&mut self, k: crate::task::Kind) -> Option<Asked> {
        let had = self.asked.iter().rev().find(|x| x.kind == k && x.rail).copied();
        self.asked.retain(|x| x.kind != k);
        had
    }
}

#[derive(Clone, Debug, PartialEq)]
enum U3Confirm {
    Send { count: usize },
    Bump { tx: String },
    NoEstimate { count: usize, why: String, next: String, raw: String },
    NotSent { count: usize, why: String, next: String, raw: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum U3Form {
    Annotate,
}

#[derive(Default)]
struct U3 {
    confirm: Option<U3Confirm>,
    keys_details: bool,
    form: Option<U3Form>,
    succeed_confirm: bool,
    send_after_estimate: Option<usize>,
    follow_audit: Option<u8>,
    estimate_from: f64,
    estimating: Option<usize>,
    bump_press: Option<(String, u64)>,
    sending: Option<u64>,
    follow: Option<String>,
    card_step: Option<(usize, usize)>,
    led_filter: usize,
    audit_open: bool,
    opened_tried: Option<String>,
}

use own::{own_delete_effect, own_net_key, own_stage, own_start, task_key, task_long, OwnBk};

mod about;
mod addrbook;
mod addrbook_own;
mod backup;
pub mod chatcard;
mod chrome;
mod common;
mod bridge;
mod drive;
mod ethbridge;
pub mod desk;
pub mod desk_clicks;
pub mod desk_frames;
pub mod desk_shell;
pub mod desk_window;
mod faces;
mod gate;
mod chainpages;
mod landing;
mod identity;
mod ledger;
mod ledger_acts;
mod own_parts;
use self::own_parts::*;
mod modals;
mod network;
mod pages;
mod probes;
mod own;
mod queue;
mod settings;
mod skeleton;
mod shared;
mod watch;
mod wizard;
mod wizard_own;
mod update;
pub use self::faces::*;
pub use self::drive::*;
pub use self::own::probe_add_network;
pub use self::probes::*;
pub use self::chrome::{doing_now, Doing};
use self::pages::*;
use self::chrome::{stagger, tab_body};
use self::common::*;
use self::shared::*;

pub(super) fn backup_content(s: &crate::backup::Summary) -> String {
    crate::lang::filln(Key::BackupContent, &[&s.identities.to_string(), &s.entries.to_string()])
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_opening_of_the_identity_card_starts_from_an_empty_form() {
        let mut ux = super::Ux::default();
        ux.id_new_label = "named in the first run".into();
        ux.id_open(super::IdModal::New);
        assert_eq!(ux.id_new_label, "", "a name the first run left is not carried into the card");
        ux.id_new_label = "half typed".into();
        ux.id_close();
        ux.id_open(super::IdModal::New);
        assert_eq!(ux.id_new_label, "", "a card closed half filled opens empty");
        ux.id_new_label = "half typed".into();
        ux.id_open(super::IdModal::Import);
        assert_eq!((ux.id_new_label.as_str(), ux.id_modal.clone()), ("", Some(super::IdModal::Import)), "one card opened over another starts empty");
    }

    #[test]
    fn every_task_kind_has_its_own_name() {
        let mut seen: Vec<super::Key> = Vec::new();
        for k in crate::task::Kind::ALL {
            let key = super::task_key(k);
            assert!(!seen.contains(&key), "{} borrows another kind's name", k.as_str());
            seen.push(key);
        }
    }
}

