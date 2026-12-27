use super::*;

pub struct Painter {
    win: Win,
    stood: crate::state::Page,
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_frame_rules.rs"]
pub(crate) mod rules;

#[cfg(test)]
thread_local! {
    static ON_FRAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn off_the_window() {
    assert!(!ON_FRAME.with(std::cell::Cell::get), "victim: a person whose window stops answering while a node is waited on: the chain is asked on the window thread");
}

const SETTLE_FRAMES: usize = 26;
const QUIET_FRAMES: usize = 50;

impl Win {
    pub(super) fn pick_role(&mut self, to: crate::roles::Role, now: f64) {
        if crate::window::desk_window::opens_first(&self.shell.desk, to) {
            self.wizard_open_seat();
        }
        self.act(Action::SwitchRole { to }, now);
        galeed_ui::nav::home(self, galeed_ui::motion::Entry::Root, now);
    }
}

impl Painter {
    pub fn seat_pick(&mut self, to: crate::roles::Role, now: f64) {
        self.seat_picks(&[to], now);
    }

    pub fn seat_picks(&mut self, to: &[crate::roles::Role], now: f64) {
        for r in to {
            self.win.pick_role(*r, now);
        }
        let _ = self.seat_landed();
    }

    pub fn seat_landed(&mut self) -> Option<crate::action::Applied> {
        use crate::task::Kind;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let mut ran = false;
        while self.win.shell.tasks.in_flight(Kind::Seat) && std::time::Instant::now() < until {
            ran = true;
            let _ = self.win.shell.drain();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = self.win.shell.drain();
        crate::window::desk_window::follow(&mut self.win.shell);
        let said = self.win.shell.said.remove(&Kind::Seat);
        if ran { said } else { None }
    }

    pub fn wizard_exit(&mut self, now: f64) -> bool {
        if self.win.ux.wizard.is_none() || !self.win.wizard_exit_shown() {
            return false;
        }
        self.win.wizard_exit(now);
        let _ = self.seat_landed();
        crate::desk_trace::mark(galeed::marks::Feature::H5);
        true
    }

    pub fn place(&self) -> (String, bool) {
        (format!("{:?}", self.win.ux.nav.place), self.win.ux.wizard.is_some())
    }

    pub fn wizard_at(&self) -> (&'static [crate::nav::Step], Option<crate::nav::Step>) {
        (self.win.own_walk().0, self.win.ux.wizard)
    }

    pub fn working(&self) -> bool {
        !self.win.shell.tasks.flying().is_empty()
    }

    pub fn toast_now(&self) -> Option<String> {
        self.win.toasts.showing().map(str::to_string)
    }

    pub fn status_now(&self) -> Option<(String, String)> {
        self.win.shell.status.as_ref().map(|(k, w)| (format!("{k:?}"), w.clone()))
    }

    pub fn set_asker(&mut self, asker: crate::platform::Asker) {
        self.win.asker = asker;
    }

    pub fn wizard_from(&self) -> Option<String> {
        self.win.ux.wiz_from.as_ref().map(|(role, _, place, _)| format!("{}/{place:?}", role.as_str()))
    }

    #[cfg(test)]
    pub fn nav_mark(&self) -> (u64, f32) {
        (u64::from(self.win.ux.nav.entry_key), self.win.ux.nav.scroll_y)
    }

    #[cfg(test)]
    pub fn show(&mut self, place: Place) {
        self.win.go(place, 0.0);
    }

    #[cfg(test)]
    pub fn scroll_to(&mut self, y: f32) {
        self.win.ux.nav.scroll_y = y;
    }

    pub fn new(mut shell: Shell) -> Painter {
        let root = crate::action::start(&mut shell);
        if let Some(l) = shell.speaks() {
            crate::lang::set(l);
        }
        crate::when::set(crate::when::chosen(shell.settings.zone));
        let mut ux = Ux::default();
        let (stack, h) = crate::nav::history_of(Place::Home, shell.settings.role);
        ux.nav.land((stack, h));
        let win = super::faces::fresh_win(shell, Typed { home: root, ..Default::default() }, ux);
        Painter { win, stood: crate::state::Page::Home }
    }

    pub fn stand(&mut self) {
        let page = self.win.shell.desk.page;
        if page == self.stood {
            return;
        }
        self.stood = page;
        self.win.shell.desk.go_wanted = Some(crate::state::Go::Page(page));
    }

    pub fn seat(&mut self, to: crate::roles::Role, now: f64) -> crate::action::Applied {
        let mut got = self.win.act(Action::SwitchRole { to }, now);
        if got == crate::action::Applied::Started(crate::task::Kind::Seat) {
            got = self.seat_landed().unwrap_or(got);
        }
        if matches!(got, crate::action::Applied::Seated(_)) {
            self.win.ux.nav.hist.clear();
            self.win.ux.nav.stack = Stack::Home;
            self.win.ux.nav.place = Some(Place::Home);
        }
        got
    }

    pub fn frame(&mut self, ctx: &egui::Context, raw: egui::RawInput) -> egui::FullOutput {
        crate::window::desk_clicks::one_place(ctx, &raw);
        let win = &mut self.win;
        #[cfg(test)]
        ON_FRAME.with(|x| x.set(true));
        let out = ctx.run_ui(raw, |ui| win.draw(ui));
        #[cfg(test)]
        {
            ON_FRAME.with(|x| x.set(false));
            rules::no_card_in_a_card(ctx, &out);
            let _ = rules::leaving_keys_stand_apart_at_the_left(ctx, &out);
        }
        out
    }

    pub fn press(&mut self, ctx: &egui::Context, size: egui::Vec2, t: &mut f64, a: crate::action::Action, lock: bool, cap: usize) -> (Option<String>, Option<galeed_ui::toast::Tone>, Option<egui::FullOutput>) {
        *t += 0.02;
        let _ = self.win.act(a, *t);
        if lock {
            let _ = self.win.act(crate::action::Action::Lock, *t);
        }
        let mut last = None;
        let mut quiet = 0usize;
        for _ in 0..cap {
            *t += 0.02;
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(*t), predicted_dt: 0.02, ..egui::RawInput::default() };
            last = Some(self.frame(ctx, raw));
            if self.win.shell.tasks.flying().is_empty() {
                if self.win.toasts.showing().is_some() || quiet >= QUIET_FRAMES {
                    break;
                }
                quiet += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        for _ in 0..SETTLE_FRAMES {
            *t += 0.02;
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(*t), predicted_dt: 0.02, ..egui::RawInput::default() };
            last = Some(self.frame(ctx, raw));
        }
        (self.win.toasts.showing().map(str::to_string), self.win.toasts.showing_tone(), last)
    }

    pub fn shell(&mut self) -> &mut Shell {
        &mut self.win.shell
    }

    pub fn into_shell(self) -> Shell {
        self.win.shell
    }
}

impl std::ops::Deref for Painter {
    type Target = Shell;
    fn deref(&self) -> &Shell {
        &self.win.shell
    }
}

impl std::ops::DerefMut for Painter {
    fn deref_mut(&mut self) -> &mut Shell {
        &mut self.win.shell
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_walk.rs"]
pub mod walk;
