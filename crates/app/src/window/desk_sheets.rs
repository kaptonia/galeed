use super::keys;
use galeed_ui::button::Role;
use galeed_ui::mark::{self, Mark};
use galeed_ui::palette::{c, C};
use galeed_ui::tokens::{self as tk, Type};
use galeed_ui::{kv, paint, sheet};

pub const NARROW: f32 = 440.0;
pub const STANDARD: f32 = 520.0;
pub const WIDE: f32 = 640.0;

fn key_of(id: &str) -> egui::Id {
    egui::Id::new(("galeed-sheet", id))
}

fn open_id() -> egui::Id {
    egui::Id::new("galeed-sheet.open")
}

fn busy_id() -> egui::Id {
    egui::Id::new("galeed-surface-busy")
}

pub fn set_busy(ctx: &egui::Context, words: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(busy_id(), words));
}

pub fn busy(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<Option<String>>(busy_id())).flatten()
}

fn origin_id() -> egui::Id {
    egui::Id::new("galeed-surface-busy.origin")
}

fn last_drawn_id() -> egui::Id {
    egui::Id::new("galeed-sheet.last-drawn")
}

fn drawn(ctx: &egui::Context, key: egui::Id) {
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| {
        d.insert_temp(key.with("drawn"), pass);
        d.insert_temp(last_drawn_id(), (key, pass));
    });
}

pub fn set_origin(ctx: &egui::Context, working: bool) {
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| {
        if !working {
            d.remove::<Option<egui::Id>>(origin_id());
        } else if d.get_temp::<Option<egui::Id>>(origin_id()).is_none() {
            let last = d.get_temp::<(egui::Id, u64)>(last_drawn_id()).filter(|(_, at)| at + 1 >= pass).map(|(k, _)| k);
            d.insert_temp(origin_id(), last);
        }
    });
}

pub fn busy_somewhere(ctx: &egui::Context) -> bool {
    let pass = galeed_ui::motion::pass(ctx);
    let origin = ctx.data(|d| d.get_temp::<Option<egui::Id>>(origin_id())).flatten();
    busy(ctx).is_some() && origin.is_some_and(|k| ctx.data(|d| d.get_temp::<u64>(k.with("drawn"))).is_some_and(|at| at + 1 >= pass))
}

fn busy_here(ctx: &egui::Context, key: egui::Id) -> Option<String> {
    let origin = ctx.data(|d| d.get_temp::<Option<egui::Id>>(origin_id())).flatten();
    busy(ctx).filter(|_| origin == Some(key))
}

#[derive(Clone)]
struct FootKey {
    role: Role,
    label: String,
    enabled: bool,
}

#[derive(Clone)]
struct FootPress {
    at: usize,
    label: String,
    key: egui::Id,
    pass: u64,
}

#[derive(Clone)]
enum FootNote {
    Words(String),
    Stages(Vec<Stage>),
}

fn widest(ctx: &egui::Context, width: f32) -> f32 {
    (ctx.content_rect().width() - 32.0).min(WIDE).max(width)
}

fn fit_width(ctx: &egui::Context, key: egui::Id, width: f32) -> f32 {
    width.max(ctx.data(|d| d.get_temp::<f32>(key.with("content-w"))).unwrap_or(0.0))
}

fn fit_after(ui: &egui::Ui, key: egui::Id, width: f32, room: f32) {
    let wide_id = key.with("content-w");
    let wide = ui.ctx().data(|d| d.get_temp::<f32>(wide_id)).unwrap_or(0.0);
    let over = ui.min_rect().width() - room;
    let cap = widest(ui.ctx(), width);
    let wants = if over > 0.5 { (width.max(wide) + over).min(cap) } else { wide };
    if (wants - wide).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(wide_id, wants));
        ui.ctx().request_discard("sheet content wider than the sheet");
    }
}

fn cuts_on(ctx: &egui::Context, layer: egui::LayerId) -> usize {
    galeed_ui::probe::cuts_short(ctx).iter().filter(|(l, _)| *l == layer).count()
}

fn fit_whole(ctx: &egui::Context, key: egui::Id, width: f32, used: f32, cut: bool) {
    let (wide_id, seek_id) = (key.with("content-w"), key.with("whole-seek"));
    if ctx.data(|d| d.get_temp::<f32>(wide_id)).unwrap_or(0.0).max(width) != used {
        return;
    }
    let cap = widest(ctx, width);
    let seek: Option<(f32, f32)> = ctx.data(|d| d.get_temp(seek_id));
    let bounds = match (cut, seek) {
        (true, s) if used < cap - 0.5 => Some((used, s.map_or(cap, |(_, hi)| hi.max(used)))),
        (false, Some((lo, _))) => Some((lo, used)),
        _ => None,
    };
    let Some((lo, hi)) = bounds else {
        ctx.data_mut(|d| d.remove::<(f32, f32)>(seek_id));
        return;
    };
    let next = if hi - lo <= 2.0 { hi } else { ((lo + hi) / 2.0).ceil() };
    ctx.data_mut(|d| {
        if hi - lo <= 2.0 {
            d.remove::<(f32, f32)>(seek_id);
        } else {
            d.insert_temp(seek_id, (lo, hi));
        }
        d.insert_temp(wide_id, next);
    });
    if (next - used).abs() > 0.5 {
        ctx.request_discard("sheet words cut short");
        ctx.request_repaint();
    }
}

pub fn sheet_area<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let key = key_of(id);
    drawn(ctx, key);
    let used = fit_width(ctx, key, width);
    let mut layer = None;
    let out = sheet::show(
        ctx,
        sheet::Spec::new(id, used),
        &mut (),
        |ui, _| {
            layer = Some((ui.layer_id(), cuts_on(ui.ctx(), ui.layer_id())));
            ui.ctx().data_mut(|d| d.insert_temp(open_id(), key));
            if busy_here(ui.ctx(), key).is_some() {
                ui.disable();
            }
            let room = ui.max_rect().width();
            let r = add(ui);
            fit_after(ui, key, width, room);
            ui.ctx().data_mut(|d| d.remove::<egui::Id>(open_id()));
            r
        },
        |ui, _| foot(ui, key),
    );
    if let Some((at, before)) = layer {
        fit_whole(ctx, key, width, used, cuts_on(ctx, at) > before);
    }
    out.body
}

fn foot(ui: &mut egui::Ui, key: egui::Id) {
    let keys: Vec<FootKey> = ui.ctx().data_mut(|d| d.remove_temp(key.with("foot"))).unwrap_or_default();
    let working = busy_here(ui.ctx(), key);
    let note: Option<FootNote> = ui.ctx().data_mut(|d| {
        let got = d.get_temp::<FootNote>(key.with("foot-note"));
        d.remove::<FootNote>(key.with("foot-note"));
        got
    });
    let note = note.or_else(|| working.clone().map(FootNote::Words));
    let mut hit = None;
    let mut lay = |ui: &mut egui::Ui, i: usize, k: &FootKey, leaves: bool| {
        let on = k.enabled && working.is_none();
        let r = if leaves { sheet::leave(ui, &k.label, on) } else { keys::key(ui, &k.label, k.role, on) };
        if r.clicked() {
            hit = Some(FootPress { at: i, label: k.label.clone(), key: r.id, pass: galeed_ui::motion::pass(ui.ctx()) });
        }
    };
    use crate::window::own_parts::leaves;
    let mut leaving: Vec<(usize, usize)> = keys.iter().enumerate().filter_map(|(i, k)| leaves(&k.label).map(|r| (r, i))).collect();
    leaving.sort_unstable();
    for (i, k) in keys.iter().enumerate().rev().filter(|(_, k)| leaves(&k.label).is_none()) {
        lay(ui, i, k, false);
    }
    for (_, i) in &leaving {
        lay(ui, *i, &keys[*i], true);
    }
    if note.is_some() && !leaving.is_empty() {
        ui.add_space(sheet::LEAVE_APART);
    }
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        match note {
            Some(FootNote::Words(w)) => {
                let room = ui.available_width();
                if galeed_ui::width::width_in(ui, &w, Type::Small.font()) > room {
                    galeed_ui::probe::cut_short(ui.ctx(), ui.layer_id(), &w);
                }
                ui.add(egui::Label::new(egui::RichText::new(w).font(Type::Small.font()).color(c(C::Ink2))).wrap());
            }
            Some(FootNote::Stages(st)) => stage_line(ui, &st),
            None => {}
        }
    });
    if let Some(h) = hit {
        ui.ctx().data_mut(|d| d.insert_temp(key.with("pressed"), h));
        ui.ctx().request_repaint();
    }
}

pub fn sheet_esc(ctx: &egui::Context, id: &str) -> bool {
    let key = key_of(id);
    let pass = galeed_ui::motion::pass(ctx);
    let at: Option<u64> = ctx.data(|d| d.get_temp(key.with("drawn")));
    at.is_some_and(|at| at + 1 >= pass) && galeed_ui::layer::esc(ctx, key)
}

pub fn sheet_keys(ui: &mut egui::Ui, list: &[(Role, &str, bool)]) -> Option<usize> {
    let open: Option<egui::Id> = ui.ctx().data(|d| d.get_temp(open_id()));
    match open {
        Some(key) => {
            let foot: Vec<FootKey> = list.iter().map(|(role, label, enabled)| FootKey { role: *role, label: (*label).to_string(), enabled: *enabled }).collect();
            ui.ctx().data_mut(|d| d.insert_temp(key.with("foot"), foot));
            let pressed: Option<FootPress> = ui.ctx().data_mut(|d| {
                let got = d.get_temp::<FootPress>(key.with("pressed"));
                d.remove::<FootPress>(key.with("pressed"));
                got
            });
            let pass = galeed_ui::motion::pass(ui.ctx());
            let took = pressed.filter(|h| pass <= h.pass + 2 && list.get(h.at).is_some_and(|k| k.2 && k.1 == h.label));
            if let Some(h) = &took {
                keys::press_again(ui.ctx(), h.key);
            }
            took.map(|h| h.at)
        }
        None => {
            if let [(r0, l0, e0), (r1, l1, e1)] = list {
                let mut left = false;
                let right = galeed_ui::width::then(ui, |ui| keys::key(ui, l1, *r1, *e1).clicked(), |ui, _| left = keys::key(ui, l0, *r0, *e0).clicked()).1;
                return if right { Some(1) } else if left { Some(0) } else { None };
            }
            let mut hit = None;
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tk::KEY_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tk::S2;
                for (i, (role, label, enabled)) in list.iter().enumerate().rev() {
                    if keys::key(ui, label, *role, *enabled).clicked() {
                        hit = Some(i);
                    }
                }
            });
            hit
        }
    }
}

pub fn sheet_foot_note(ui: &egui::Ui, words: &str) {
    if let Some(key) = ui.ctx().data(|d| d.get_temp::<egui::Id>(open_id())) {
        ui.ctx().data_mut(|d| d.insert_temp(key.with("foot-note"), FootNote::Words(words.to_string())));
    }
}

pub fn sheet_foot_stages(ui: &egui::Ui, stages: &[Stage]) {
    if let Some(key) = ui.ctx().data(|d| d.get_temp::<egui::Id>(open_id())) {
        ui.ctx().data_mut(|d| d.insert_temp(key.with("foot-note"), FootNote::Stages(stages.to_vec())));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub name: String,
    pub state: StageState,
    pub count: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageState {
    Waiting,
    Running,
    Done,
    Failed,
}

pub fn stage_line(ui: &mut egui::Ui, stages: &[Stage]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tk::S2, tk::S1);
        for (i, s) in stages.iter().filter(|s| s.state != StageState::Waiting).enumerate() {
            let wide = 14.0 + tk::S2 + galeed_ui::width::width_in(ui, &s.name, Type::Small.font());
            if i > 0 && ui.available_size_before_wrap().x < wide {
                ui.end_row();
            }
            match s.state {
                StageState::Done | StageState::Failed => {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    let (sign, ink) = if s.state == StageState::Done { (Mark::Ok, C::Ink3) } else { (Mark::Bad, C::BadInk) };
                    mark::paint_mark(ui.ctx(), ui.painter(), r.center(), sign, 14.0);
                    paint::text(ui, &s.name, Type::Small, c(ink));
                }
                StageState::Running => {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    let t = galeed_ui::motion::cycle(ui.ctx(), tk::CYCLE);
                    let a = 0.45 + 0.55 * (0.5 + 0.5 * (t * std::f32::consts::TAU).cos());
                    ui.painter().circle_filled(r.center(), 3.5, c(C::Accent).gamma_multiply(a));
                    paint::text(ui, &s.name, Type::Small, c(C::Ink2));
                    if !s.count.is_empty() {
                        paint::text(ui, &s.count, Type::MonoSmall, c(C::Ink3));
                    }
                }
                StageState::Waiting => {}
            }
        }
    });
}

pub fn sheet_steps<R>(ui: &mut egui::Ui, id: &str, step: usize, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let base = egui::Id::new(("galeed-sheet-steps", id));
    let seen: Option<usize> = ui.ctx().data(|d| d.get_temp(base.with("step")));
    if seen != Some(step) {
        ui.ctx().data_mut(|d| d.insert_temp(base.with("step"), step));
        if let Some(was) = seen {
            ui.ctx().data_mut(|d| d.insert_temp(base.with("back"), step < was));
        }
    }
    let back: bool = ui.ctx().data(|d| d.get_temp(base.with("back"))).unwrap_or(false);
    let age = galeed_ui::motion::age(ui.ctx(), base.with("age"), step as u64);
    let t = if seen.is_none() { 1.0 } else { galeed_ui::motion::Curve::Ease.at((age / tk::LENS).clamp(0.0, 1.0)) };
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    let dx = (1.0 - t) * if back { -24.0 } else { 24.0 };
    let rect = ui.available_rect_before_wrap().translate(egui::vec2(dx, 0.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    child.set_opacity(t);
    let out = add(&mut child);
    let used = child.min_rect();
    let h = galeed_ui::motion::to(ui.ctx(), base.with("h"), used.height(), tk::LENS, galeed_ui::motion::Curve::Ease);
    ui.allocate_space(egui::vec2(used.width(), h));
    out
}

#[derive(Default)]
pub struct Confirm<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub body: &'a [String],
    pub rows: &'a [(String, String)],
    pub raw: &'a [(String, String)],
    pub details: &'a str,
    pub note: Option<(&'a str, bool)>,
    pub cancel: &'a str,
    pub go: &'a str,
    pub enabled: bool,
    pub stages: &'a [Stage],
    pub ack: Option<&'a str>,
    pub stacked: bool,
    pub input: Option<(&'a str, &'a std::cell::RefCell<String>)>,
    pub aligned: bool,
    pub whole: Option<(&'a str, &'a str)>,
}

pub fn confirm(ctx: &egui::Context, cf: &Confirm<'_>) -> Option<bool> {
    let mut hit = None;
    let ack_id = egui::Id::new(("galeed-confirm-ack", cf.id));
    let pass = galeed_ui::motion::pass(ctx);
    let kept = ctx.data(|d| d.get_temp::<(bool, u64)>(ack_id));
    let mut acked = kept.is_some_and(|(on, at)| on && pass <= at + 1);
    if sheet_esc(ctx, cf.id) {
        hit = Some(false);
    }
    let key = key_of(cf.id);
    drawn(ctx, key);
    let width = if cf.whole.is_some() { WIDE } else if cf.aligned { STANDARD } else { NARROW };
    let out = sheet::show(
        ctx,
        sheet::Spec::new(cf.id, fit_width(ctx, key, width)),
        &mut acked,
        |ui, acked| {
            let room = ui.max_rect().width();
            sheet::title(ui, cf.title, "");
            for line in cf.body {
                paint::text(ui, line, Type::Note, c(C::Ink2));
            }
            if !cf.rows.is_empty() && cf.stacked {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, (k, v)) in cf.rows.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(galeed_ui::tokens::S2);
                        paint::rule(ui, 0.0);
                        ui.add_space(galeed_ui::tokens::S2);
                    }
                    ui.label(egui::RichText::new(k).font(galeed_ui::own::type_::body_medium()).color(c(C::Ink)));
                    paint::text(ui, v, Type::Note, c(C::Ink2));
                }
            } else if !cf.rows.is_empty() && cf.aligned {
                aligned_rows(ui, cf.rows);
            } else if !cf.rows.is_empty() {
                let rows: Vec<(&str, kv::Val)> = cf.rows.iter().map(|(k, v)| (k.as_str(), kv::Val::text(v.clone()))).collect();
                crate::window::desk::kv(ui, &rows);
            }
            if let Some((name, text)) = cf.whole {
                whole_text(ui, cf.id, name, text);
            }
            if let Some((hint, text)) = cf.input {
                super::field(ui, &mut text.borrow_mut(), hint);
            }
            if let Some((note, bad)) = cf.note {
                if bad {
                    crate::window::desk::common::fault_line(ui, note);
                } else {
                    galeed_ui::states::note_box(ui, note);
                }
            }
            if let Some(words) = cf.ack {
                galeed_ui::toggle::toggle(ui, acked, words, "", true);
            }
            if !cf.raw.is_empty() {
                galeed_ui::fold::fold(ui, &format!("{}.details", cf.id), cf.details, |ui| {
                    let rows: Vec<(&str, kv::Val)> = cf.raw.iter().map(|(k, v)| (k.as_str(), kv::Val::mono(v.clone()))).collect();
                    crate::window::desk::kv(ui, &rows);
                });
            }
            fit_after(ui, key, width, room);
        },
        |ui, acked| {
            let idle = busy_here(ui.ctx(), key).is_none();
            let mut answer = None;
            if keys::key(ui, cf.go, Role::Commit, idle && cf.enabled && (cf.ack.is_none() || *acked)).clicked() {
                answer = Some(true);
            }
            if sheet::leave(ui, cf.cancel, idle).clicked() {
                answer = Some(false);
            }
            if !cf.stages.is_empty() {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| stage_line(ui, cf.stages));
            }
            answer
        },
    );
    if out.foot.is_some() {
        hit = out.foot;
    }
    ctx.data_mut(|d| d.insert_temp(ack_id, (acked && hit.is_none(), pass)));
    hit
}

const WHOLE_H: f32 = 220.0;

fn whole_text(ui: &mut egui::Ui, id: &str, name: &str, text: &str) {
    paint::rule(ui, 0.0);
    ui.horizontal(|ui| {
        paint::text(ui, name, Type::Note, c(C::Ink2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| paint::text(ui, &crate::lang::fill1(crate::lang::Key::StudioTextChars, &crate::amanah::char_count(text).to_string()), Type::Note, c(C::Ink3)));
    });
    super::common::scroll(ui, WHOLE_H, &format!("{id}.whole"), |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        text.split('\n').for_each(|line| raw_line(ui, line));
    });
    paint::rule(ui, 0.0);
}

const LONG_RUN: usize = 40;

fn raw_line(ui: &mut egui::Ui, line: &str) {
    if line.is_empty() {
        ui.add_space(Type::Note.line());
        return;
    }
    let mut job = egui::text::LayoutJob::single_section(line.to_string(), egui::text::TextFormat { line_height: Some(Type::Note.line()), ..egui::text::TextFormat::simple(Type::Note.font(), c(C::Ink)) });
    job.wrap.break_anywhere = line.split(|x: char| !x.is_ascii_graphic()).any(|run| run.len() > LONG_RUN);
    ui.add(egui::Label::new(job).wrap());
}

pub fn aligned_rows(ui: &mut egui::Ui, rows: &[(String, String)]) {
    const NAME_W: f32 = 118.0;
    const GAP: f32 = 16.0;
    const PAD: f32 = 7.0;
    ui.add_space(14.0 - tk::S3);
    let was = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let w = ui.available_width();
    let room = (w - NAME_W - GAP).max(80.0);
    for (k, v) in rows {
        let mut lines = v.lines();
        let first = lines.next().unwrap_or("");
        let rest: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
        let mono = first.starts_with("0x") && !first.contains(' ');
        let p = ui.painter().clone();
        let gk = p.layout(k.clone(), Type::Note.font(), c(C::Ink2), NAME_W);
        let g1 = if mono { p.layout_no_wrap(first.to_string(), Type::MonoSmall.font(), c(C::Ink)) } else { p.layout(first.to_string(), Type::Note.font(), c(C::Ink), room) };
        let small: Vec<_> = rest.iter().map(|l| p.layout(l.to_string(), Type::Small.font(), c(C::Ink2), room)).collect();
        let value_h = Type::Note.line().max(g1.size().y) + small.iter().map(|g| g.size().y).sum::<f32>();
        let h = PAD + gk.size().y.max(value_h) + PAD;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let top = rect.top() + PAD;
        let kh = gk.rows.first().map(|r| r.height()).unwrap_or(0.0);
        p.galley(egui::pos2(rect.left(), top + (Type::Note.line() - kh).max(0.0) / 2.0), gk, c(C::Ink2));
        let y1 = top + (Type::Note.line().max(g1.size().y) - g1.size().y) / 2.0;
        let mut y = y1 + g1.size().y.max(Type::Note.line() - (y1 - top));
        p.galley(egui::pos2(rect.right() - g1.size().x, y1), g1, c(C::Ink));
        for g in small {
            let gh = g.size().y;
            p.galley(egui::pos2(rect.right() - g.size().x, y), g, c(C::Ink2));
            y += gh;
        }
    }
    ui.spacing_mut().item_spacing.y = was;
}

pub fn leave_card(ctx: &egui::Context) -> Option<crate::state::LeaveAnswer> {
    use crate::lang::{t, Key};
    use crate::state::LeaveAnswer;
    const ID: &str = "desk.leave";
    if sheet_esc(ctx, ID) {
        return Some(LeaveAnswer::Cancel);
    }
    sheet_area(ctx, ID, NARROW, |ui| {
        sheet::title(ui, t(Key::LeaveTitle), "");
        paint::text(ui, t(Key::LeaveSays), Type::Note, c(C::Ink2));
        match sheet_keys(ui, &[(Role::Secondary, t(Key::CfBack), true), (Role::Secondary, t(Key::LeaveDiscard), true), (Role::Primary, t(Key::ReadNetSave), true)]) {
            Some(0) => Some(LeaveAnswer::Cancel),
            Some(1) => Some(LeaveAnswer::Discard),
            Some(2) => Some(LeaveAnswer::Save),
            _ => None,
        }
    })
}

pub const SCROLL_SIZES: [galeed_ui::tokens::Type; 3] = [galeed_ui::tokens::Type::Small, galeed_ui::tokens::Type::Body, galeed_ui::tokens::Type::Sheet];
const SCROLL_WIDTH: f32 = WIDE;

pub use crate::deskcore::sheets::ScrollState;

impl ScrollState {
    pub fn smaller(&mut self) {
        self.size = self.size.min(SCROLL_SIZES.len() - 1).saturating_sub(1);
    }

    pub fn larger(&mut self) {
        self.size = (self.size + 1).min(SCROLL_SIZES.len() - 1);
    }

    pub fn at_smallest(&self) -> bool {
        self.size == 0
    }

    pub fn at_largest(&self) -> bool {
        self.size >= SCROLL_SIZES.len() - 1
    }

    pub fn font_size(&self) -> f32 {
        SCROLL_SIZES[self.size.min(SCROLL_SIZES.len() - 1)].size()
    }
}

pub struct ScrollWords<'a> {
    pub close: &'a str,
    pub smaller: &'a str,
    pub larger: &'a str,
}

pub fn scroll_preview(ctx: &egui::Context, id: &str, st: &mut ScrollState, title: &str, words: &ScrollWords<'_>, body: impl FnOnce(&mut egui::Ui, f32)) {
    let size = st.font_size();
    sheet_area(ctx, id, SCROLL_WIDTH, |ui| {
        let (mut smaller, mut larger) = (false, false);
        galeed_ui::width::then(
            ui,
            |ui| {
                (smaller, larger) = size_pair(ui, st, words);
            },
            |ui, _| {
                paint::text(ui, title, Type::Sheet, c(C::Ink));
            },
        );
        if smaller {
            st.smaller();
        }
        if larger {
            st.larger();
        }
        if sheet_keys(ui, &[(Role::Secondary, words.close, true)]).is_some() {
            st.open = false;
        }
        ui.add_space(tk::S3);
        ui.set_min_width(ui.available_width());
        body(ui, size);
    });
    if sheet_esc(ctx, id) {
        st.open = false;
    }
}

const SIZE_GLYPHS: [Type; 2] = [Type::Small, Type::Sheet];

fn size_pair(ui: &mut egui::Ui, st: &ScrollState, words: &ScrollWords<'_>) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(tk::KEY_H * 2.0, tk::KEY_H), egui::Sense::hover());
    let f = galeed_ui::button::face(Role::Secondary);
    let round = tk::Radius::Key.egui();
    let mid = rect.center().x;
    let segs = [
        (egui::Rect::from_min_max(rect.min, egui::pos2(mid, rect.max.y)), !st.at_smallest(), words.smaller),
        (egui::Rect::from_min_max(egui::pos2(mid, rect.min.y), rect.max), !st.at_largest(), words.larger),
    ];
    let p = ui.painter().clone();
    let mut pressed = [false; 2];
    for (i, (seg, on, say)) in segs.into_iter().enumerate() {
        let resp = ui.interact(seg, ui.id().with(("galeed-text-size", i)), if on { egui::Sense::click() } else { egui::Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, say));
        let fill = if on && resp.hovered() { f.hover } else { f.fill };
        p.with_clip_rect(seg).rect_filled(rect, round, fill);
        let ink = if on { f.text } else { f.text.gamma_multiply(tk::OFF) };
        p.text(seg.center(), egui::Align2::CENTER_CENTER, "A", galeed_ui::own::type_::sized(SIZE_GLYPHS[i].size(), false), ink);
        let resp = galeed_ui::layer::tip(resp, say);
        let resp = if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        pressed[i] = on && resp.clicked();
    }
    p.vline(mid, (rect.top() + 1.0)..=(rect.bottom() - 1.0), egui::Stroke::new(1.0_f32, f.line));
    p.rect_stroke(rect, round, egui::Stroke::new(1.0_f32, f.line), egui::StrokeKind::Inside);
    (pressed[0], pressed[1])
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_sheets.rs"]
mod tests;
