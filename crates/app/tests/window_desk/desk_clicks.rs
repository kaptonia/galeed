fn page(root: &mut egui::Ui, text: &mut String) -> (egui::Rect, egui::Rect, bool) {
    let mut out = (egui::Rect::NOTHING, egui::Rect::NOTHING, false);
    egui::CentralPanel::default().show_inside(root, |ui| {
        let tab = ui.button("tab");
        let below = ui.available_rect_before_wrap();
        let tools = ["h", "b", "i", "l", "n", "q", "c"];
        galeed_ui::own::mdedit::md_editor(ui, "clicks.text", text, tools, 200.0, |_| {});
        out = (tab.rect, below, tab.double_clicked());
    });
    out
}

fn raw(t: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput { time: Some(t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0))), events, ..Default::default() }
}

fn click(at: egui::Pos2) -> Vec<egui::Event> {
    let b = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    vec![egui::Event::PointerMoved(at), b(true), b(false)]
}

fn tab_then_text_then_type(guarded: bool) -> String {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut text = "三甲乙丙".to_string();
    let frame = |t: f64, events: Vec<egui::Event>, text: &mut String| {
        let input = raw(t, events);
        if guarded {
            super::one_place(&ctx, &input);
        }
        let mut got = (egui::Rect::NOTHING, egui::Rect::NOTHING, false);
        let _ = ctx.run_ui(input, |ui| got = page(ui, text));
        got
    };
    let (tab, below, _) = frame(0.0, Vec::new(), &mut text);
    let _ = frame(1.0, click(tab.center()), &mut text);
    let _ = frame(1.1, click(egui::pos2(below.center().x, below.top() + 150.0)), &mut text);
    let _ = frame(1.2, vec![egui::Event::Text("戊".to_string())], &mut text);
    let _ = frame(1.3, Vec::new(), &mut text);
    text
}

#[test]
fn a_click_on_the_text_right_after_a_click_elsewhere_is_a_single_click_and_typing_keeps_the_text() {
    assert_eq!(tab_then_text_then_type(true), "三甲乙丙戊");
    assert_eq!(tab_then_text_then_type(false), "三甲乙丙戊", "egui counts clicks by time and place (0.34)");
}

#[test]
fn two_clicks_at_one_place_are_still_a_double_click() {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut text = String::new();
    let mut frame = |t: f64, events: Vec<egui::Event>| {
        let input = raw(t, events);
        super::one_place(&ctx, &input);
        let mut got = (egui::Rect::NOTHING, egui::Rect::NOTHING, false);
        let _ = ctx.run_ui(input, |ui| got = page(ui, &mut text));
        got
    };
    let (tab, _, _) = frame(0.0, Vec::new());
    let (_, _, first) = frame(1.0, click(tab.center()));
    let (_, _, second) = frame(1.1, click(tab.center()));
    assert!(!first && second);
}
