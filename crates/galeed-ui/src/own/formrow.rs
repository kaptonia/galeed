use crate::palette::{c, C};
use crate::tokens::{Radius, Type};

pub const NUM_W: f32 = 112.0;
pub const BLK: egui::Vec2 = egui::vec2(62.0, 38.0);

pub fn num_box(ui: &mut egui::Ui, rect: egui::Rect, salt: &str, text: &mut String, hint: &str, bad: bool) -> egui::Response {
    let slot = ui.painter().add(egui::Shape::Noop);
    let id = ui.id().with(("referral-num", salt));
    let font = egui::FontId::new(14.0, egui::FontFamily::Proportional);
    let edit = egui::Rect::from_min_max(egui::pos2(rect.left() + 12.0, rect.top()), egui::pos2(rect.right() - 8.0, rect.bottom()));
    let resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(edit).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            crate::compose::around(ui, id, text, |ui, text| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .font(font.clone())
                        .text_color(c(C::Ink))
                        .hint_text(egui::RichText::new(hint).font(font.clone()).color(c(C::Ink3)))
                        .desired_width(edit.width()),
                )
            })
        })
        .inner;
    let round = egui::CornerRadius::same(10);
    let shape: egui::Shape = if resp.has_focus() && !bad {
        egui::Shape::Vec(vec![
            egui::epaint::RectShape::filled(rect.expand(3.0), egui::CornerRadius::same(13), c(C::Focus)).into(),
            egui::epaint::RectShape::new(rect, round, c(C::Surface), egui::Stroke::new(1.5_f32, c(C::Accent).gamma_multiply(0.7)), egui::StrokeKind::Inside).into(),
        ])
    } else if bad {
        egui::epaint::RectShape::new(rect, round, c(C::Tone), egui::Stroke::new(1.5_f32, c(C::Bad)), egui::StrokeKind::Inside).into()
    } else {
        egui::epaint::RectShape::filled(rect, round, c(if resp.hovered() { C::ToneHover } else { C::Tone })).into()
    };
    ui.painter().set(slot, shape);
    resp
}

const SAID_TITLE: f32 = 21.0;
const SAID_GAP: f32 = 1.0;
const SAID_LEAD: f32 = 30.0;

pub fn said(ui: &mut egui::Ui, f: &mut crate::card::Form, lead: Option<crate::mark::Mark>, title: &str, words: &str) {
    let inset = if lead.is_some() { SAID_LEAD } else { 0.0 };
    f.free(ui, |ui| {
        let room = (ui.available_width() - inset).max(40.0);
        let turned = lead.and_then(|m| crate::mark::turn(ui.ctx(), m));
        let head = crate::paint::wrapped(ui, title, crate::card::title_font(), c(C::Ink), SAID_TITLE, room);
        let body = (!words.is_empty()).then(|| crate::paint::wrapped(ui, words, Type::Small.font(), c(C::Ink2).gamma_multiply(crate::mark::come(turned)), Type::Small.line(), room));
        let head_h = head.size().y;
        let h = head_h + body.as_ref().map_or(0.0, |g| SAID_GAP + g.size().y);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h.max(ui.min_size().y)), egui::Sense::hover());
        let top = rect.center().y - h / 2.0;
        if let Some(m) = lead {
            crate::mark::paint_turn(ui.ctx(), ui.painter(), egui::pos2(rect.left() + 9.0, rect.center().y), m, crate::tokens::MARK, turned);
        }
        let x = rect.left() + inset;
        ui.painter().galley(egui::pos2(x, top), head, c(C::Ink));
        if let Some(g) = body {
            ui.painter().galley(egui::pos2(x, top + head_h + SAID_GAP), g, egui::Color32::PLACEHOLDER);
        }
    });
}

pub const REASON_GAP: f32 = 8.0;

pub fn reason(ui: &mut egui::Ui, from: f32, at: egui::Rect, words: &str, boxed: &egui::Response) {
    if words.is_empty() {
        return;
    }
    let _ = crate::layer::tip(boxed.clone(), words);
    let room = at.left() - REASON_GAP - from;
    if room < ui.painter().layout_no_wrap("\u{2026}".to_string(), Type::Small.font(), c(C::Bad)).size().x {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_string(), Type::Small.font(), c(C::Bad));
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.painter().layout_job(job);
    let r = egui::Rect::from_min_size(egui::pos2(at.left() - REASON_GAP - g.size().x, at.center().y - g.size().y / 2.0), g.size());
    ui.painter().galley(r.min, g, c(C::Bad));
    let _ = crate::layer::tip(ui.interact(r, boxed.id.with("reason"), egui::Sense::hover()), words);
}

#[derive(Clone, Copy)]
pub enum BlockFace<'a> {
    Day { month: &'a str, day: &'a str },
    Pick(&'a str),
}

pub fn block(ui: &mut egui::Ui, salt: &str, i: usize, r: egui::Rect, face: BlockFace) -> egui::Response {
    let id = ui.id().with(("referral-block", salt, i));
    let resp = ui.interact(r, id, egui::Sense::click());
    let open = crate::menu::is_open(ui.ctx(), ui.id().with(("galeed-date", crate::datepick::block_salt(salt, i).as_str())));
    let lit = crate::flow::pointer_on(ui, r);
    let down = resp.is_pointer_button_down_on();
    let p = ui.painter();
    let round = Radius::Tag.egui();
    if open {
        p.rect_stroke(r.expand(2.0), egui::CornerRadius::same(Radius::Tag.px() as u8 + 2), egui::Stroke::new(4.0_f32, c(C::Focus)), egui::StrokeKind::Middle);
    }
    p.add(crate::material::drop(r, round, 1.0, 3.0, c(C::KeyDrop2)));
    p.add(crate::material::drop(r, round, 1.0, 1.0, c(C::KeyDrop)));
    p.rect_filled(r, round, c(if down { C::KeyFacePress } else if lit { C::KeyFaceHover } else { C::KeyFace }));
    p.add(crate::material::rim(r, round, c(if lit || down { C::KeyEdgeHover } else { C::KeyEdge })));
    match face {
        BlockFace::Day { month, day } => {
            let gm = p.layout_no_wrap(month.to_string(), Type::Micro.font(), c(C::Ink2));
            let gd = p.layout_no_wrap(day.to_string(), Type::Strong.font(), c(C::Ink));
            let (hm, hd) = (if month.is_empty() { 0.0 } else { Type::Micro.line() }, Type::Strong.line());
            let y0 = r.center().y - (hm + hd) / 2.0;
            if !month.is_empty() {
                p.galley(egui::pos2(r.center().x - gm.size().x / 2.0, y0 + (hm - gm.size().y) / 2.0), gm, c(C::Ink2));
            }
            p.galley(egui::pos2(r.center().x - gd.size().x / 2.0, y0 + hm + (hd - gd.size().y) / 2.0), gd, c(C::Ink));
        }
        BlockFace::Pick(words) => {
            let g = p.layout_no_wrap(words.to_string(), Type::Small.font(), c(C::Ink3));
            p.galley(r.center() - g.size() / 2.0, g, c(C::Ink3));
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}


#[derive(Clone, Debug, Default, PartialEq)]
pub struct KvVal {
    pub text: String,
    pub mono: bool,
    pub sub: Vec<String>,
}

impl KvVal {
    pub fn text(s: impl Into<String>) -> KvVal {
        KvVal { text: s.into(), ..KvVal::default() }
    }
    pub fn mono(s: impl Into<String>) -> KvVal {
        KvVal { text: s.into(), mono: true, ..KvVal::default() }
    }
    pub fn under(mut self, s: impl Into<String>) -> KvVal {
        let s = s.into();
        if !s.is_empty() {
            self.sub.push(s);
        }
        self
    }
}

const KV_NAME_W: f32 = 132.0;
const KV_GAP: f32 = 20.0;
const KV_ROW_GAP: f32 = 14.0;

pub fn kv(ui: &mut egui::Ui, rows: &[(String, KvVal)]) {
    let w = ui.available_width();
    let room = (w - KV_NAME_W - KV_GAP).max(80.0);
    for (i, (k, v)) in rows.iter().enumerate() {
        if i > 0 {
            ui.add_space(KV_ROW_GAP - ui.spacing().item_spacing.y);
        }
        let p = ui.painter().clone();
        let gk = p.layout(k.clone(), Type::Body.font(), c(C::Ink2), KV_NAME_W);
        let (font, ink) = if v.mono { (Type::MonoSmall.font(), c(C::Ink)) } else { (Type::Body.font(), c(C::Ink)) };
        let gv = p.layout(v.text.clone(), font, ink, room);
        let subs: Vec<_> = v.sub.iter().map(|s| p.layout(s.clone(), Type::Small.font(), c(C::Ink2), room)).collect();
        let line = Type::Body.line();
        let first = gv.rows.first().map(|r| r.height()).unwrap_or(line);
        let value_h = (gv.size().y + (line - first).max(0.0)) + subs.iter().map(|g| g.size().y).sum::<f32>();
        let h = gk.size().y.max(value_h).max(line);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let kx = gk.rows.first().map(|r| r.height()).unwrap_or(line);
        p.galley(egui::pos2(rect.left(), rect.top() + (line - kx).max(0.0) / 2.0), gk, c(C::Ink2));
        let vx = rect.left() + KV_NAME_W + KV_GAP;
        let mut y = rect.top() + (line - first).max(0.0) / 2.0;
        let gh = gv.size().y;
        p.galley(egui::pos2(vx, y), gv, ink);
        y += gh + (line - first).max(0.0) / 2.0;
        for g in subs {
            let sh = g.size().y;
            p.galley(egui::pos2(vx, y), g, c(C::Ink2));
            y += sh;
        }
    }
}

pub fn kv_card(ui: &mut egui::Ui, rows: &[(String, KvVal)]) {
    crate::card::card_pad(ui, egui::vec2(24.0, 22.0), |ui| {
        ui.set_width(ui.available_width());
        kv(ui, rows);
    });
}
