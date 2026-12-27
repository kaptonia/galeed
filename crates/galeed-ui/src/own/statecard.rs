use crate::mark;
use crate::material::{self, Level};
use crate::palette::{c, mix, C};
use crate::tokens::{self, Radius, Type};
use crate::{motion, paint};
use egui::{pos2, vec2, Rect, Stroke, Ui};

const HEIGHT: f32 = 150.0;
const PAD_X: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    Pending,
    Busy,
    Done,
}

pub fn statecard(ui: &mut Ui, id: &str, state: CardState, label: &str, big: &str, sub: &str) -> bool {
    let base = egui::Id::new(("galeed-statecard", id));
    let open = state == CardState::Pending;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), if open { egui::Sense::click() } else { egui::Sense::hover() });
    let hot = motion::flag(ui.ctx(), base.with("hot"), open && resp.hovered(), tokens::FAST);
    let down = motion::flag(ui.ctx(), base.with("press"), open && resp.is_pointer_button_down_on(), tokens::FAST);
    let amber = motion::flag(ui.ctx(), base.with("amber"), state != CardState::Done, tokens::SLOW);
    let r = Rect::from_center_size(rect.center() - vec2(0.0, hot), rect.size() * (1.0 - 0.01 * down));
    let painter = ui.painter();
    material::paint(painter, r, Radius::Card, Level::Card, hot);
    let edge = mix(c(C::OkEdge), mix(c(C::WarnEdge), c(C::Warn), hot), amber);
    painter.rect_stroke(r, Radius::Card.egui(), Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    let x = r.left() + PAD_X;
    let room = r.right() - PAD_X - x;
    let lines = [r.top() + r.height() * 0.25, r.center().y, r.top() + r.height() * 0.75];
    paint::at(painter, ui, pos2(x, lines[0]), egui::Align2::LEFT_CENTER, label, Type::Note, c(C::Ink2), room);
    if !big.is_empty() {
        paint::at(painter, ui, pos2(x, lines[1]), egui::Align2::LEFT_CENTER, big, Type::Figure, c(C::Ink), room);
    }
    let ink = if state == CardState::Done { c(C::OkInk) } else { c(C::WarnInk) };
    let mut sx = x;
    if state == CardState::Busy {
        let bar = Rect::from_min_size(pos2(sx, lines[2] - mark::TRACK.y / 2.0), mark::TRACK);
        mark::track(ui.ctx(), painter, bar, mix(c(C::Surface), ink, 0.22), ink);
        sx += mark::TRACK.x + tokens::S2;
    }
    paint::at(painter, ui, pos2(sx, lines[2]), egui::Align2::LEFT_CENTER, sub, Type::Small, ink, r.right() - PAD_X - sx);
    if !open {
        return false;
    }
    let clicked = resp.clicked();
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}
