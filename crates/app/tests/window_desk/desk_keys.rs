use galeed_ui::page::{commits_in, primaries_in, Page};

fn settled(mut draw: impl FnMut(&mut egui::Ui)) -> Vec<egui::epaint::ClippedShape> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut last = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 10.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::window::desk::dims::WINDOW_SIZE)), ..Default::default() };
        last = ctx.run_ui(raw, |ui| draw(ui)).shapes;
    }
    last
}

#[test]
fn a_page_primary_is_counted_once_and_is_no_commit() {
    let shapes = settled(|root| {
        egui::CentralPanel::default().show_inside(root, |ui| {
            let _ = super::primary(Page::new(), ui, "go", true);
            let _ = super::key(ui, "other", galeed_ui::button::Role::Secondary, true);
        });
    });
    assert_eq!((primaries_in(&shapes), commits_in(&shapes)), (1, 0));
}

#[test]
fn the_confirmation_card_carries_the_one_commit_key() {
    let body = vec!["b".to_string()];
    let shapes = settled(|root| {
        let ctx = &root.ctx().clone();
        let card = crate::window::desk::sheets::Confirm { id: "c", title: "t", body: &body, note: None, cancel: "x", go: "y", enabled: true, ..Default::default() };
        crate::window::desk::sheets::confirm(ctx, &card);
    });
    assert_eq!((commits_in(&shapes), primaries_in(&shapes)), (1, 0));
}

#[test]
fn the_first_window_has_one_primary_and_no_commit() {
    let (_turn, _) = crate::desk_port::bench::empty();
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut shapes = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 10.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::window::desk::dims::WINDOW_SIZE)), ..Default::default() };
        shapes = p.frame(&ctx, raw).shapes;
    }
    assert!(primaries_in(&shapes) <= 1, "the first-run step has at most one primary key (its key lights once the passcode is typed)");
    assert_eq!(commits_in(&shapes), 0);
}
