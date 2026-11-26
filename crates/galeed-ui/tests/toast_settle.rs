use galeed_ui::egui;
use galeed_ui::toast::{Tone, Toasts};

fn painted(out: &egui::FullOutput, text: &str) -> Option<(egui::Pos2, f32)> {
    out.shapes.iter().find_map(|c| match &c.shape {
        egui::epaint::Shape::Text(s) if s.galley.text().contains(text) => Some((s.pos, s.opacity_factor)),
        _ => None,
    })
}

fn frames_to_stand(replace: bool) -> usize {
    let ctx = egui::Context::default();
    let _ = galeed_ui::fonts::install(&ctx, &galeed_ui::fonts::Found::none());
    let mut toasts = Toasts::new();
    let mut t = 0.0f64;
    let frame = |toasts: &mut Toasts, t: f64| -> egui::FullOutput {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 760.0))), time: Some(t), predicted_dt: 0.02, ..Default::default() };
        ctx.run_ui(raw, |ui| {
            let ctx = &ui.ctx().clone();
            toasts.draw(ctx, 0.0);
        })
    };
    if replace {
        toasts.say("the first", Tone::Note, t);
        for _ in 0..40 {
            t += 0.02;
            frame(&mut toasts, t);
        }
    }
    let text = "the one that stands";
    toasts.say(text, Tone::Note, t);
    let mut last: Option<egui::Pos2> = None;
    for n in 1..200 {
        t += 0.02;
        let out = frame(&mut toasts, t);
        match painted(&out, text) {
            Some((at, o)) if o >= 1.0 && last == Some(at) => return n - 1,
            Some((at, _)) => last = Some(at),
            None => last = None,
        }
    }
    usize::MAX
}

#[test]
fn a_toast_stands_within_the_frames_the_drive_paints_after_it() {
    let alone = frames_to_stand(false);
    let replacing = frames_to_stand(true);
    eprintln!("toast frames to stand: alone {alone}, replacing {replacing}");
    assert_eq!((alone, replacing), (7, 16), "a first toast stands in 7 frames, a replacing one in 16");
}
