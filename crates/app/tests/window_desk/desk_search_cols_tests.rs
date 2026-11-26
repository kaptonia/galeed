use super::*;

fn laid(w: f32) -> (f32, egui::Rect, egui::Rect, Vec<egui::Rect>) {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (mut l, mut r, mut aw) = (egui::Rect::NOTHING, egui::Rect::NOTHING, 0.0);
    let mut run = |ctx: &egui::Context| {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w + 40.0, 600.0))), ..Default::default() };
        ctx.run_ui(raw, |root| {
            egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(20.0)).show_inside(root, |ui| {
                let (mut q, mut a, mut b) = (String::new(), String::new(), String::new());
                let _ = search_row(ui, crate::clock::Zone::Utc, "t.search", &mut q, "");
                ui.add_space(16.0);
                aw = ui.available_width();
                on_search_cols(ui, |ui| l = galeed_ui::input::line(ui, &mut a, "").rect, |ui| r = galeed_ui::input::line(ui, &mut b, "").rect);
            });
        })
    };
    let _ = run(&ctx);
    let out = run(&ctx);
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
            egui::Shape::Rect(r) if (r.rect.height() - galeed_ui::tokens::INPUT_H).abs() < 1.5 => out.push(r.rect),
            _ => {}
        }
    }
    let mut boxes = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut boxes);
    }
    (aw, l, r, boxes)
}

fn row(boxes: &[egui::Rect], y: f32) -> Vec<egui::Rect> {
    let mut v: Vec<egui::Rect> = boxes.iter().copied().filter(|b| (b.top() - y).abs() < 4.0).collect();
    v.sort_by(|a, b| a.left().total_cmp(&b.left()));
    v.dedup_by(|a, b| (a.left() - b.left()).abs() < 1.0);
    v
}

#[test]
fn the_row_under_a_search_row_keeps_its_columns() {
    let (w, l, r, boxes) = laid(760.0);
    let (search_w, dates_w) = search_cols(w).expect("宽排");
    let top_y = boxes.iter().map(|b| b.top()).fold(f32::MAX, f32::min);
    let low_y = boxes.iter().map(|b| b.top()).filter(|y| *y > top_y + 8.0).fold(f32::MAX, f32::min);
    let (upper, lower) = (row(&boxes, top_y), row(&boxes, low_y));
    assert!(upper.len() >= 3 && lower.len() >= 2, "两行的框:{upper:?} {lower:?}");
    assert!((upper[0].width() - search_w).abs() < 1.0 && (lower[0].width() - search_w).abs() < 1.0, "左格与搜索框同宽:{upper:?} {lower:?}");
    assert!((upper[0].right() - lower[0].right()).abs() < 1.0, "左格右沿与搜索框右沿对齐:{upper:?} {lower:?}");
    assert!((upper[1].left() - lower[1].left()).abs() < 1.0, "右格从日期框左沿起:{upper:?} {lower:?}");
    assert!((lower[1].width() - dates_w).abs() < 1.0, "右格到行末:{lower:?}");
    assert!(l.top() > upper[0].bottom() && r.left() > l.right(), "左右两格在搜索行之下、并排");
    let (narrow, l, r, _) = laid(400.0);
    assert!(search_cols(narrow).is_none(), "窄排");
    assert!(r.top() > l.bottom(), "窄时上下排:{l:?} {r:?}");
}
