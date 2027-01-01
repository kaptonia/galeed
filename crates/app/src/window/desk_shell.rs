use crate::window::desk::{home, modals, settings};
use crate::lang::{t, Key};
use crate::state::{Page, Shell};
use crate::work::{Done, Outcome};

pub fn settle(ctx: &egui::Context, s: &mut Shell) {
    Settle { s: &mut *s }.settle(ctx);
}

fn say_failures(ctx: &egui::Context, s: &mut Shell) {
    if s.locked() && !s.door.open {
        return say_faults(ctx, s);
    }
    for r in std::mem::take(&mut s.unsaid) {
        say_refusal(s, &r, false);
    }
    for (read, r) in std::mem::take(&mut s.unsaid_auto) {
        if r.fault().is_network() {
            s.net_down(read, r);
        } else {
            say_refusal(s, &r, true);
        }
    }
    for (case, seat, why) in std::mem::take(&mut s.unsaid_accept) {
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let name = s.seats.iter().position(|x| x.case_id == case && x.seat == seat).map_or_else(|| crate::window::desk::rail::short(&case), |i| crate::window::desk::cases::seat_name(s, &labels, i));
        s.toast.say_bad(crate::lang::fill2(Key::AcceptAutoFailed, &name, &crate::window::desk::refusal_parts(&why).0), next_of(&why, true), crate::window::desk::refusal_details(&why));
    }
    say_trace(s);
    say_faults(ctx, s);
}

fn say_trace(s: &mut Shell) {
    if let Some((at, said)) = crate::desk_trace::take_trouble() {
        s.toast.say_bad(t(Key::TraceTrouble).to_string(), t(crate::desk_fault::Next::Disk.key()), crate::lang::with_detail(&at.display().to_string(), said));
    }
    if let Some(at) = crate::desk_trace::take_full() {
        s.toast.say_bad(t(Key::TraceFull).to_string(), t(crate::desk_fault::Next::Other.key()), at.display().to_string());
    }
}


pub fn next_step(r: &crate::actions::Refusal) -> &'static str {
    if let Some(inner) = crate::window::desk::carried_name(r) {
        return Key::of_toast_next(&inner).map_or_else(|| crate::desk_fault::Fault::of(inner).next(), t);
    }
    match Key::of_toast_next(&r.name()) {
        Some(own) => t(own),
        None => r.fault().next(),
    }
}

pub fn next_of(r: &crate::actions::Refusal, unasked: bool) -> &'static str {
    if unasked && r.fault().which().is_some_and(|k| k.next() == crate::desk_fault::Next::Input) {
        return t(crate::desk_fault::Next::Reread.key());
    }
    next_step(r)
}

fn say_refusal(s: &mut Shell, r: &crate::actions::Refusal, unasked: bool) {
    if crate::desk_fault::is_state(&r.name()) {
        let line = crate::window::desk::refusal_parts(r).0;
        if !s.refusal_states.contains(&line) {
            s.refusal_states.push(line);
        }
        return;
    }
    let next = next_of(r, unasked);
    let (head, raw) = (crate::window::desk::refusal_parts(r).0, crate::window::desk::refusal_details(r));
    if r.fault().which().is_some_and(|k| k.next() == crate::desk_fault::Next::Wait) {
        s.toast.say_wait(head, next, raw);
    } else {
        s.toast.say_bad(head, next, raw);
    }
}

fn say_faults(ctx: &egui::Context, s: &mut Shell) {
    let faults: Vec<(String, String, String)> = ctx.data_mut(|d| d.remove_temp(egui::Id::new(crate::window::desk::FAULTS))).unwrap_or_default();
    let mut standing: Vec<String> = Vec::new();
    let (states, faults): (Vec<_>, Vec<_>) = faults.into_iter().partition(|(_, _, raw)| crate::desk_fault::is_state(raw));
    s.state_lines = states.into_iter().map(|(head, _, _)| head).chain(s.refusal_states.clone()).fold(Vec::new(), |mut v, h| {
        if !v.contains(&h) {
            v.push(h);
        }
        v
    });
    for (head, next, raw) in faults {
        let key = format!("{head}\u{1f}{raw}");
        if standing.contains(&key) {
            continue;
        }
        if !s.faults_said.contains(&key) {
            let own = raw.rsplit(crate::lang::DETAIL_JOIN).next().and_then(Key::of_toast_next);
            let next = match own {
                _ if !next.is_empty() => next,
                Some(k) => t(k).to_string(),
                None => crate::desk_fault::Fault::of(raw.clone()).next().to_string(),
            };
            s.toast.say_bad(head, next, raw);
        }
        standing.push(key);
    }
    s.faults_said = standing;
}

fn publish_key_phases(ctx: &egui::Context, s: &mut Shell) {
    let now = galeed_ui::motion::now(ctx);
    let running: Vec<crate::desk_task::Read> = s.read_keys.iter().filter(|(k, _)| s.reader.running(*k)).map(|(k, _)| *k).collect();
    s.read_keys.retain(|(k, _)| running.contains(k));
    let mut busy: Vec<crate::work::KeyId> = s.read_keys.iter().map(|(_, id)| *id).collect();
    busy.extend(s.worker.running_key());
    let landed: Vec<(crate::work::KeyId, bool, f64)> = s.read_landed.drain(..).map(|(id, ok)| (id, ok, now)).collect();
    s.landed_keys.extend(landed);
    s.landed_keys.retain(|(_, _, at)| now - at < 2.0);
    crate::window::desk::keys::set_phases(ctx, crate::window::desk::keys::Phases { busy, landed: s.landed_keys.clone() });
}

fn publish_busy(ctx: &egui::Context, s: &Shell) {
    let working = s.working();
    crate::window::desk::sheets::set_origin(ctx, working);
    crate::window::desk::sheets::set_busy(ctx, working.then(|| t(Key::RailStatusWorking).to_string()));
    if working && crate::window::desk::sheets::busy_somewhere(ctx) {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    }
}

pub use crate::deskcore::deskshell::NEXT_ANY;

struct Settle<'a> {
    s: &'a mut Shell,
}

impl Settle<'_> {
    fn settle(&mut self, ctx: &egui::Context) {
        let Some(done) = self.s.worker.take() else { return };
        let went = match &done {
            Done::Ok(Outcome::Desk(d)) => d.ok,
            Done::Ok(_) => true,
            _ => false,
        };
        let bounced = matches!(done, Done::Refused(crate::actions::Refusal::Busy));
        if !bounced {
            if let Some(id) = self.s.door_job.take() {
                self.s.door_done.push((id, crate::cli_app::face(&done)));
            }
        }
        let seq = self.s.refusal_seq;
        self.settle_done(ctx, done);
        let ok = went && self.s.refusal_seq == seq;
        let own = !bounced && std::mem::take(&mut self.s.batch.own);
        if own && !ok {
            self.s.batch.failed = true;
        }
        let more = own && ok && !(self.s.stamp_queue.is_empty() && self.s.wallet_queue.is_empty());
        if own && !more && self.s.wallet_run == crate::state::WalletRun::Running {
            self.s.wallet_run = crate::state::WalletRun::Ended;
        }
        if let Some(k) = self.s.worker.landed_key() {
            if !more {
                self.s.landed_keys.push((k, ok, galeed_ui::motion::now(ctx)));
            }
        }
    }

    fn settle_done(&mut self, ctx: &egui::Context, done: Done) {
        match done {
            Done::Ok(o) => {
                self.s.refusal = None;
                self.went(ctx, o);
                if let Some(r) = self.s.refusal.clone() {
                    self.said_refused(&r);
                }
            }
            Done::Refused(r @ crate::actions::Refusal::Busy) => {
                crate::desk_trace::mark(galeed::marks::Feature::H1);
                self.s.fail(r.clone());
                self.said_refused(&r);
            }
            Done::Refused(r) => {
                crate::desk_trace::mark(galeed::marks::Feature::H1);
                self.s.drop_in_flight();
                self.s.refresh_lock();
                self.s.fail(r.clone());
                if self.s.modal.is_none() && !self.s.locked() {
                    self.said_refused(&r);
                }
            }
            Done::Broke(why) => {
                crate::desk_trace::mark(galeed::marks::Feature::H1);
                self.s.drop_in_flight();
                self.s.fail(crate::actions::Refusal::named(why));
            }
        }
    }

    fn said_refused(&mut self, r: &crate::actions::Refusal) {
        let unasked = self.s.landing_auto;
        say_refusal(&mut self.s, r, unasked);
        if let Some(i) = self.s.unsaid.iter().rposition(|x| x == r) {
            self.s.unsaid.remove(i);
        }
    }

    fn went(&mut self, ctx: &egui::Context, o: Outcome) {
        self.s.after(&o);
        match o {
            Outcome::Signed { what, step, anchors, doc, hash, .. } => self.s.signed(what, step, anchors, doc, hash),
            Outcome::Read(_) => {}
            Outcome::Desk(d) => {
                if d.ok && d.what == crate::work::DeskWhat::Migrate {
                } else if d.ok {
                    let left = d.what == crate::work::DeskWhat::Align && d.gate.as_ref().and_then(crate::align::Shown::of_face).is_some_and(|x| x.left(None) > 0);
                    self.s.toast.say_landed(t(if left { Key::AlignSentHere } else { d.what.done() }), &d.files);
                    if d.what == crate::work::DeskWhat::Commit {
                        self.s.duty_refresh(crate::window::desk::now(), Some(crate::work::Window::handle(ctx)), true);
                    }
                } else if let Some((said, more)) = crate::window::desk::not_made_up(self.s, &d) {
                    self.s.toast.say_bad(said, more, d.says.clone());
                } else {
                    self.s.fail(crate::actions::Refusal::named(d.says.clone()));
                }
            }
        }
    }
}

pub fn chores(ctx: &egui::Context, s: &mut Shell) {
    settle(ctx, s);
    publish_key_phases(ctx, s);
    s.reader.ctx = Some(crate::work::Window::handle(ctx));
    s.settle_reads();
    crate::window::desk::studio::batch_tick(s);
    crate::window::desk::studio::publish_on(ctx, s);
    crate::window::desk::wallet::next(ctx, s);
    crate::window::desk::seats::stamp_next(ctx, s);
    publish_busy(ctx, s);
    let now = crate::window::desk::now();
    s.background_tick(now, Some(crate::work::Window::handle(ctx)));
    if let Some(at) = s.next_chore_at(now) {
        ctx.request_repaint_after(std::time::Duration::from_secs(at.saturating_sub(now).max(1)));
    }
    if s.audit.running() {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    s.slot_shown = std::mem::take(&mut s.slot);
    let lock = s.grey().filter(|g| *g != crate::state::GREY_NO_KEY).and(s.grey_sentence()).map(|k| crate::lang::t(k).to_string());
    crate::window::desk::keys::set_write_lock(ctx, lock);
}

pub fn body(ui: &mut egui::Ui, s: &mut Shell, page: Page) {
    framed(ui, s, page, |ui, s| paint(ui, s, page));
}

pub fn part(ui: &mut egui::Ui, s: &mut Shell, page: Page, body: impl FnOnce(&mut egui::Ui, &mut Shell)) {
    framed(ui, s, page, body);
}

pub fn settings_page(ui: &mut egui::Ui, s: &mut Shell, at: crate::nav::Section) {
    framed(ui, s, Page::Settings, |ui, s| settings::page(ui, s, at));
}

fn framed(ui: &mut egui::Ui, s: &mut Shell, page: Page, body: impl FnOnce(&mut egui::Ui, &mut Shell)) {
    let held = s.page != page && s.unsaved();
    let page = if held {
        if s.leave_ask.is_none() {
            s.leave_ask = Some(crate::state::Leave::Page(page));
        }
        s.go_wanted = Some(crate::state::Go::Page(s.page));
        s.page
    } else {
        page
    };
    if s.page != page {
        s.page_entered(page);
    }
    s.page = page;
    s.apply_frame();
    crate::window::desk::banners(ui, s);
    for line in s.state_lines.clone() {
        galeed_ui::states::hint(ui, &line);
    }
    if let Some(line) = s.reader_chains.as_ref().and_then(reader_chains_line) {
        galeed_ui::states::hint(ui, &line);
    }
    if s.frame_gone {
        crate::window::desk::gone(ui);
    } else if held {
        paint(ui, s, page);
    } else {
        body(ui, s);
    }
}

pub use crate::deskcore::deskshell::reader_chains_line;

fn paint(ui: &mut egui::Ui, s: &mut Shell, page: Page) {
    match page {
        Page::Settings | Page::Wizard => {}
        Page::Home if s.seat == crate::state::SEATS[1] => crate::window::desk::ghome::show(ui, s),
        Page::Home if s.seat == crate::state::SEATS[2] => crate::window::desk::desk::home(ui, s),
        Page::Home => home::show(ui, s),
        Page::Ledger => {}
        Page::Studio if s.seat == crate::state::SEATS[1] => crate::window::desk::gstudio::show(ui, s),
        Page::Studio => crate::window::desk::studio::show(ui, s),
        Page::Alerts => crate::window::desk::alerts::show(ui, s),
        Page::Verdicts => crate::window::desk::verdicts::show(ui, s),
        Page::Cases if s.seat == crate::state::SEATS[1] => crate::window::desk::gcases::show(ui, s),
        Page::Cases => crate::window::desk::cases::show(ui, s),
        Page::Guild if s.seat == crate::state::SEATS[0] => crate::window::desk::guild::show(ui, s),
        Page::Guild if s.seat == crate::state::SEATS[1] => crate::window::desk::roster::show(ui, s),
        Page::Guild => crate::window::desk::absent(ui, "guild"),
        Page::Tools => crate::window::desk::tools::show(ui, s),
        Page::Wallet => crate::window::desk::wallet::show(ui, s),
        Page::Review if s.seat == crate::state::SEATS[1] => crate::window::desk::review::show(ui, s),
        Page::Review => crate::window::desk::absent(ui, "review"),
        Page::Stats if s.seat == crate::state::SEATS[1] => crate::window::desk::gstats::show(ui, s),
        Page::Stats => crate::window::desk::absent(ui, "stats"),
        Page::Tasks => crate::window::desk::desk::tasks(ui, s),
        Page::Pass => crate::window::desk::desk::passes(ui, s),
        Page::Report => crate::window::desk::desk::report(ui, s),
        Page::Subs => crate::window::desk::desk::subs(ui, s),
        Page::Book => {}
    }
}

pub fn overlays(ctx: &egui::Context, s: &mut Shell) {
    if !s.locked() {
        modals::show(ctx, s);
        crate::window::desk::guild::copy_behind(ctx, s);
    }
    if s.door.open {
        crate::window::desk::doorcheck::show(ctx, s);
    }
    if s.leave_ask.is_some() {
        if let Some(answer) = crate::window::desk::sheets::leave_card(ctx) {
            s.answer_leave(answer);
        }
    }
    say_failures(ctx, s);
    s.slot_hit = None;
}

#[cfg(test)]
pub(crate) fn grip_acts(ctx: &egui::Context, r: &egui::Response) {
    if r.drag_started() {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if r.double_clicked() {
        let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
}

#[cfg(test)]
pub(crate) fn chord(ctx: &egui::Context, k: egui::Key) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k))
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_shell.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_wakes_tests.rs"]
mod wakes_tests;
