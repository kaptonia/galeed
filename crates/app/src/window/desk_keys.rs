use crate::work::KeyId;
use galeed_ui::button::{self, Key, Phase, Role};

impl crate::work::Window for egui::Context {
    fn wake(&self) {
        self.request_repaint();
    }

    fn claim_press(&self) -> Option<KeyId> {
        claim_press(self)
    }

    fn handle(&self) -> crate::work::Handle {
        std::sync::Arc::new(self.clone())
    }
}

#[derive(Clone, Default, Debug)]
pub struct Phases {
    pub busy: Vec<KeyId>,
    pub landed: Vec<(KeyId, bool, f64)>,
}

fn phases_id() -> egui::Id {
    egui::Id::new("galeed-key-phases")
}

fn pressed_id() -> egui::Id {
    egui::Id::new("galeed-key-pressed")
}

fn write_lock_id() -> egui::Id {
    egui::Id::new("galeed-write-lock")
}

pub fn set_phases(ctx: &egui::Context, phases: Phases) {
    ctx.data_mut(|d| d.insert_temp(phases_id(), phases));
}

pub fn set_write_lock(ctx: &egui::Context, why: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(write_lock_id(), why));
}

pub fn write_lock(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<Option<String>>(write_lock_id())).flatten()
}

pub fn claim_press(ctx: &egui::Context) -> Option<KeyId> {
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| {
        let got = d.get_temp::<(egui::Id, u64)>(pressed_id());
        d.remove::<(egui::Id, u64)>(pressed_id());
        got
    })
    .filter(|(_, at)| *at == pass)
    .map(|(id, _)| KeyId(id.value()))
}

pub fn press_again(ctx: &egui::Context, id: egui::Id) {
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| d.insert_temp(pressed_id(), (id, pass)));
}

fn phase_of(ctx: &egui::Context, id: egui::Id) -> Phase {
    let got: Option<Phases> = ctx.data(|d| d.get_temp(phases_id()));
    let Some(k) = got else { return Phase::Idle };
    let id = KeyId(id.value());
    if k.busy.contains(&id) {
        return Phase::Busy { frac: None };
    }
    match k.landed.iter().rev().find(|(i, _, _)| *i == id) {
        Some((_, true, at)) => Phase::Done { at: *at },
        Some((_, false, at)) => Phase::Fail { at: *at },
        None => Phase::Idle,
    }
}

fn placed(ui: &egui::Ui, words: &str) -> egui::Id {
    let base = ui.id().with(("galeed-key", words));
    let pass = galeed_ui::motion::pass(ui.ctx());
    let table_id = egui::Id::new("galeed-key-places");
    let seen: Option<(u64, Vec<(egui::Id, u32)>)> = ui.ctx().data(|d| d.get_temp(table_id));
    let mut table = match seen {
        Some((at, v)) if at == pass => v,
        _ => Vec::new(),
    };
    let n = match table.iter_mut().find(|(b, _)| *b == base) {
        Some((_, c)) => {
            *c += 1;
            *c
        }
        None => {
            table.push((base, 0));
            0
        }
    };
    ui.ctx().data_mut(|d| d.insert_temp(table_id, (pass, table)));
    base.with(n)
}

pub fn key(ui: &mut egui::Ui, words: &str, role: Role, enabled: bool) -> egui::Response {
    keyed(ui, Key::new(words, role).enabled(enabled))
}

pub fn keyed(ui: &mut egui::Ui, k: Key) -> egui::Response {
    let id = placed(ui, k.text);
    let phase = if k.phase == Phase::Idle { phase_of(ui.ctx(), id) } else { k.phase };
    let resp = button::show(ui, k.phase(phase));
    if resp.clicked() {
        press_again(ui.ctx(), id);
    }
    resp
}

pub fn primary(page: galeed_ui::page::Page, ui: &mut egui::Ui, words: &str, enabled: bool) -> egui::Response {
    let _ = page;
    key(ui, words, Role::Primary, enabled)
}

pub fn write_primary(page: galeed_ui::page::Page, ui: &mut egui::Ui, words: &str, enabled: bool) -> egui::Response {
    let _ = page;
    write_key(ui, words, Role::Primary, enabled)
}

pub fn write_key(ui: &mut egui::Ui, words: &str, role: Role, enabled: bool) -> egui::Response {
    let why = write_lock(ui.ctx());
    let resp = key(ui, words, role, enabled && why.is_none());
    match why {
        Some(w) => galeed_ui::layer::tip(resp, w),
        None => resp,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Long {
    Idle,
    Busy(Option<f32>),
    Done,
    Failed,
}

pub fn long_key(page: galeed_ui::page::Page, ui: &mut egui::Ui, words: &str, state: Long) -> bool {
    let _ = page;
    long_key_as(ui, words, state, Role::Primary)
}

pub fn long_white_key(ui: &mut egui::Ui, words: &str, state: Long) -> bool {
    long_key_as(ui, words, state, Role::Secondary)
}

fn long_key_as(ui: &mut egui::Ui, words: &str, state: Long, role: Role) -> bool {
    let id = ui.next_auto_id().with("galeed-long-key");
    let phase = long_phase(ui.ctx(), id, state);
    let now = galeed_ui::motion::now(ui.ctx());
    let resp = button::show(ui, Key::new(words, role).phase(phase));
    phase.now(now) == Phase::Idle && resp.clicked()
}

pub fn long_phase(ctx: &egui::Context, id: egui::Id, state: Long) -> Phase {
    let code = match state {
        Long::Idle => 0u8,
        Long::Busy(_) => 1,
        Long::Done => 2,
        Long::Failed => 3,
    };
    let now = galeed_ui::motion::now(ctx);
    let seen: Option<(u8, f64)> = ctx.data(|d| d.get_temp(id));
    let at = match seen {
        Some((c, t)) if c == code => t,
        None if matches!(state, Long::Done | Long::Failed) => now - 60.0,
        _ => now,
    };
    ctx.data_mut(|d| d.insert_temp(id, (code, at)));
    match state {
        Long::Idle => Phase::Idle,
        Long::Busy(frac) => Phase::Busy { frac },
        Long::Done => Phase::Done { at },
        Long::Failed => Phase::Fail { at },
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_keys.rs"]
mod tests;
