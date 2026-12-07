use super::*;

fn frame(ctx: &egui::Context, s: &mut Shell, events: Vec<egui::Event>) -> egui::FullOutput {
    let raw = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| {
        let ctx = ui.ctx().clone();
        show(&ctx, s);
        galeed_ui::hand::finish(&ctx);
    })
}

fn title_top(out: &egui::FullOutput) -> Option<f32> {
    crate::window::faces::texts_of(out).into_iter().find(|d| d.text == t(Key::DoorEntry)).map(|d| d.rect.top())
}

#[test]
fn switching_the_pass_tabs_shows_no_frame_placed_by_the_tab_before() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[7u8; 16], "judge");
    let mut s = Shell::new(d);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    for _ in 0..4 {
        let _ = frame(&ctx, &mut s, Vec::new());
    }
    for tab in [INTAKE_FILE, INTAKE_RECORD, INTAKE_PASTE, INTAKE_FILE] {
        s.door.intake = tab;
        let outs: Vec<egui::FullOutput> = (0..4).map(|_| frame(&ctx, &mut s, Vec::new())).collect();
        let tops: Vec<Option<f32>> = outs.iter().map(title_top).collect();
        assert!(tops.iter().all(|y| y.is_some()), "the title is painted in every frame: {tops:?}");
        assert!(tops.windows(2).all(|w| (w[0].unwrap() - w[1].unwrap()).abs() < 0.5), "tab {tab}: the page moved after its first frame {tops:?}");
    }
}

#[test]
fn the_pointer_over_a_key_at_rest_is_the_hand() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[8u8; 16], "judge");
    let s = Shell::new(d);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut key_rect = None;
    let body = |ctx: &egui::Context, events: Vec<egui::Event>, key_rect: &mut Option<egui::Rect>| {
        let raw = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                ui.label("plain words");
                let r = crate::window::desk::keys::key(ui, "press", galeed_ui::button::Role::Secondary, !s.worker.busy());
                *key_rect = Some(r.rect);
            });
            galeed_ui::hand::finish(&ui.ctx().clone());
        })
    };
    let _ = body(&ctx, Vec::new(), &mut key_rect);
    let at = key_rect.expect("the key is drawn").center();
    let mut cursor = egui::CursorIcon::Default;
    for _ in 0..3 {
        cursor = body(&ctx, vec![egui::Event::PointerMoved(at)], &mut key_rect).platform_output.cursor_icon;
    }
    assert_eq!(cursor, egui::CursorIcon::PointingHand, "over the key at rest");
    let mut over_words = egui::CursorIcon::PointingHand;
    for _ in 0..3 {
        over_words = body(&ctx, vec![egui::Event::PointerMoved(egui::pos2(12.0, 12.0))], &mut key_rect).platform_output.cursor_icon;
    }
    assert_ne!(over_words, egui::CursorIcon::PointingHand, "plain words keep the arrow");
}

#[test]
fn one_witness_at_the_gate_says_check_once_more() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let c = Checked { payload_fail: None, answer: Value::Null, case: Value::Null, scope_md: String::new(), offline: false, record_at: None, record_fail: None, one_witness: true };
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| result(ui, &c));
    let faults = ctx.data_mut(|d| d.remove_temp::<Vec<(String, String, String)>>(egui::Id::new(crate::window::desk::FAULTS))).unwrap_or_default();
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].1, t(Key::DoorCheckAgain), "下一步由入口给:再核一次");
    assert_ne!(faults[0].1, t(crate::desk_fault::Next::Network.key()), "不说去设置查网络节点");
}
