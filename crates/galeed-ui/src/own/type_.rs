use crate::tokens::Type;

pub fn body_medium() -> egui::FontId {
    egui::FontId::new(Type::Body.size(), crate::fonts::medium())
}

pub fn sized(size: f32, heading: bool) -> egui::FontId {
    egui::FontId::new(size, if heading { crate::fonts::strong() } else { egui::FontFamily::Proportional })
}
