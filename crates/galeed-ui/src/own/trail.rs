use crate::fields::{self, Look};
use egui::Ui;

pub const W: f32 = 200.0;

pub fn field(ui: &mut Ui, text: &mut String, hint: &str, look: Look) -> egui::Response {
    fields::line(ui, text, hint, W, look)
}
