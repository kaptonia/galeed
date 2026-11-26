use super::*;

#[test]
fn a_press_on_a_choice_rows_words_picks_the_row() {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut picked = (false, false);
    let run = |events: Vec<egui::Event>, picked: &mut (bool, bool)| {
        let raw = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                picked.0 = choice(ui, fm, "第 1 阶", "", false, true);
                picked.1 = choice(ui, fm, "第 2 阶", "全额退还买家", false, true);
            });
        });
        crate::window::faces::texts_of(&out)
    };
    let texts = run(Vec::new(), &mut picked);
    let at = texts.iter().find(|d| d.text == "第 1 阶").expect("the first row's words").rect.center();
    let press = |down: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    let _ = run(vec![egui::Event::PointerMoved(at)], &mut picked);
    let _ = run(vec![press(true)], &mut picked);
    let _ = run(vec![press(false)], &mut picked);
    assert!(picked.0 && !picked.1, "a press on the words picks that row");
}

#[test]
fn a_setting_rows_box_is_as_wide_saved_or_not_and_two_short_titled_rows_are_as_long() {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 400.0))), ..Default::default() };
    let mut got = (0.0, 0.0, 0.0);
    let _ = ctx.run_ui(raw, |ui| {
        let words = setting_words("");
        got = (setting_w(800.0, ui, "收款钱包", &words), setting_w(800.0, ui, "小数位", &words), setting_w(800.0, ui, "提醒天数", &words));
    });
    assert_eq!(got.0, got.1);
    assert_eq!(got.0, got.2);
    assert!(got.0 > SETTING_KEY_W, "{got:?}");
}

fn boxes_of(out: &egui::FullOutput) -> Vec<egui::Rect> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r) if [tk::KEY_H, tk::INPUT_H].iter().any(|h| (r.rect.height() - h).abs() < 0.01) && r.rect.width() > 100.0 => out.push(r.rect),
            _ => {}
        }
    }
    let mut got = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut got);
    }
    got.sort_by(|a, b| a.top().total_cmp(&b.top()));
    got.dedup_by(|a, b| (a.top() - b.top()).abs() < 1.0);
    got
}

#[test]
fn a_text_setting_and_a_length_setting_in_one_card_draw_their_boxes_edge_to_edge_in_every_state() {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let draw = |landed: bool, told: bool| {
        let (mut text, mut lasts) = (galeed_ui::fields::SavedEdit::default(), galeed_ui::fields::SavedEdit::default());
        if landed {
            text.land();
            lasts.land();
        }
        let mut out = None;
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 400.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| {
                galeed_ui::card::form(ui, |ui, fm| {
                    let _ = setting(ui, fm, "收款钱包", &mut text, "0x00000000000000000000000000000000000000a1", |_| if told { Err("不是一个地址") } else { Ok(()) });
                    let _ = setting_lasts(ui, fm, "r2221.lasts", "提取提醒", &mut lasts, 86_400);
                });
            }));
        }
        boxes_of(&out.unwrap())
    };
    let mut seen = Vec::new();
    for (landed, told) in [(false, false), (true, false), (false, true)] {
        let b = draw(landed, told);
        assert_eq!(b.len(), 2, "two boxes drawn ({landed}, {told}): {b:?}");
        assert!((b[0].left() - b[1].left()).abs() < 0.5 && (b[0].right() - b[1].right()).abs() < 0.5, "the text box and the length box share both edges ({landed}, {told}): {b:?}");
        seen.push((b[0].left(), b[0].right()));
    }
    assert!(seen.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 0.5 && (w[0].1 - w[1].1).abs() < 0.5), "the boxes stand still saved, unsaved and told: {seen:?}");
}
