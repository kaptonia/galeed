fn esc() -> Vec<egui::Event> {
    vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
}

fn run(sheet_from: usize, esc_at: &[usize], frames: usize) -> Vec<(bool, bool)> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut out = Vec::new();
    for i in 0..frames {
        let events = if esc_at.contains(&i) { esc() } else { Vec::new() };
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 760.0))), events, ..Default::default() };
        let mut got = (false, false);
        let _ = ctx.run_ui(raw, |ui| {
            let ctx = &ui.ctx().clone();
            got = (crate::window::desk::sheets::sheet_esc(ctx, "modal"), super::esc(ctx, "cover"));
            super::full_window(ctx, "cover", 400.0, |ui| {
                ui.label("x");
            });
            if i >= sheet_from {
                crate::window::desk::sheets::sheet_area(ctx, "modal", crate::window::desk::sheets::STANDARD, |ui| {
                    ui.label("sheet");
                });
            }
            galeed_ui::layer::fade_out(ctx);
        });
        out.push(got);
    }
    out
}

#[test]
fn one_esc_goes_to_the_sheet_over_the_cover_not_the_cover() {
    let got = run(2, &[6], 8);
    assert_eq!(got[6], (true, false), "{got:?}");
    assert!(got.iter().enumerate().all(|(i, g)| i == 6 || *g == (false, false)), "{got:?}");
}

#[test]
fn with_no_sheet_the_cover_takes_the_esc() {
    let got = run(usize::MAX, &[4], 6);
    assert_eq!(got[4], (false, true), "{got:?}");
}
