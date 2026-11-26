use crate::palette::{c, C};
use crate::tokens::{self, Type};
use egui::{pos2, vec2, Rect, Ui};

const HEIGHT: f32 = 30.0;
const CORNER: u8 = 8;
const PAD_X: f32 = 10.0;
const PAD_KEY: f32 = 5.0;
const GAP: f32 = 4.0;
const KEY: f32 = 20.0;
const KEY_CORNER: u8 = 6;
const CROSS: f32 = 3.5;

pub fn currency_chip(ui: &mut Ui, name: &str, removable: bool) -> bool {
    let galley = ui.painter().layout_no_wrap(name.to_string(), Type::Body.font(), c(C::Ink));
    let width = PAD_X + galley.size().x + if removable { GAP + KEY + PAD_KEY } else { PAD_X };
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT), egui::Sense::hover());
    let corner = egui::CornerRadius::same(CORNER);
    ui.painter().rect(rect, corner, c(C::Surface), egui::Stroke::new(1.0_f32, c(C::Line)), egui::StrokeKind::Inside);
    ui.painter().galley(pos2(rect.left() + PAD_X, rect.center().y - galley.size().y / 2.0), galley, c(C::Ink));
    if !removable {
        return false;
    }
    let key = Rect::from_min_size(pos2(rect.right() - PAD_KEY - KEY, rect.center().y - KEY / 2.0), vec2(KEY, KEY));
    let resp = ui.interact(key, ui.id().with(("galeed-currency-remove", name)), egui::Sense::click());
    let hot = crate::motion::flag(ui.ctx(), ui.id().with(("galeed-currency-remove-hot", name)), resp.hovered(), tokens::FAST);
    if hot > 0.0 {
        ui.painter().rect_filled(key, egui::CornerRadius::same(KEY_CORNER), c(C::Hover).gamma_multiply(hot));
    }
    let ink = crate::palette::mix(c(C::Ink3), c(C::Bad), hot);
    let stroke = egui::Stroke::new(1.6_f32, ink);
    let m = key.center();
    ui.painter().line_segment([m - vec2(CROSS, CROSS), m + vec2(CROSS, CROSS)], stroke);
    ui.painter().line_segment([m - vec2(CROSS, -CROSS), m + vec2(CROSS, -CROSS)], stroke);
    let clicked = resp.clicked();
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}
