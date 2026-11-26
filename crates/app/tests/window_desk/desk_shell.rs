use egui::{pos2, Event, Key, Modifiers, PointerButton};

fn handle_walk(frames: Vec<(f64, Vec<Event>)>) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut t = 0.0;
    let mut said = Vec::new();
    for (wait, events) in frames {
        t += wait;
        let raw = egui::RawInput { time: Some(t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 760.0))), events, ..Default::default() };
        let out = ctx.run_ui(raw, |ui| {
            let ctx = &ui.ctx().clone();
            egui::CentralPanel::default().show_inside(ui, |ui| {
                let band = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1180.0, 40.0));
                super::grip_acts(ctx, &ui.interact(band, ui.id().with("grip"), egui::Sense::click_and_drag()));
            });
        });
        said.extend(out.viewport_output.values().flat_map(|v| v.commands.iter().map(|c| format!("{c:?}"))));
    }
    said
}

#[test]
fn a_double_click_on_the_windows_handle_maximizes_it() {
    let at = pos2(400.0, 10.0);
    let press = |p, down| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::default() };
    let one = handle_walk(vec![(0.1, vec![Event::PointerMoved(at)]), (0.1, vec![press(at, true), press(at, false)]), (0.5, vec![])]);
    let two = handle_walk(vec![(0.1, vec![Event::PointerMoved(at)]), (0.05, vec![press(at, true), press(at, false)]), (0.1, vec![press(at, true), press(at, false)]), (0.5, vec![])]);
    let to = pos2(at.x + 60.0, at.y + 40.0);
    let drag = handle_walk(vec![(0.1, vec![Event::PointerMoved(at)]), (0.05, vec![press(at, true)]), (0.05, vec![Event::PointerMoved(pos2(at.x + 30.0, at.y + 20.0))]), (0.05, vec![Event::PointerMoved(to)]), (0.05, vec![press(to, false)])]);
    let maxed = |c: &Vec<String>| c.iter().any(|s| s.starts_with("Maximized(true)"));
    assert!(!maxed(&one) && !one.iter().any(|s| s == "StartDrag"), "one click does nothing: {one:?}");
    assert!(maxed(&two), "a double click maximizes: {two:?}");
    assert!(drag.iter().any(|s| s == "StartDrag") && !maxed(&drag), "dragging moves the window: {drag:?}");
}

#[test]
fn the_shortcuts_read_the_key_the_layout_gives_the_press() {
    let chord = |key: Key, physical: Option<Key>| Event::Key { key, physical_key: physical, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    for (what, event, want) in [
        ("US: , where , sits", chord(Key::Comma, Some(Key::Comma)), true),
        ("AZERTY: , typed where M sits", chord(Key::Comma, Some(Key::M)), true),
        ("no physical key told", chord(Key::Comma, None), true),
        ("Dvorak: the key where , sits types W", chord(Key::W, Some(Key::Comma)), false),
    ] {
        let ctx = egui::Context::default();
        let raw = egui::RawInput { events: vec![event], ..Default::default() };
        let mut got = (false, false);
        let _ = ctx.run_ui(raw, |ui| {
            let ctx = &ui.ctx().clone();
            got = (super::chord(ctx, Key::Comma), super::chord(ctx, Key::Comma));
        });
        assert_eq!(got, (want, false), "{what} (and taken once)");
    }
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).expect("the lock file");
    let at = lock.find("name = \"egui-winit\"").expect("egui-winit in the lock");
    assert!(lock[at..].lines().nth(1).is_some_and(|l| l.trim() == "version = \"0.34.3\""), "egui-winit moved: check its logical-or-physical key fallback again");
}

#[test]
fn a_read_nobody_pressed_never_asks_to_correct_what_was_entered() {
    let input = crate::actions::Refusal::named(galeed_cli::names::R_ROSTER_UNRESOLVED.to_string());
    let reread = crate::lang::t(crate::desk_fault::Next::Reread.key());
    assert_eq!(super::next_of(&input, true), reread, "unasked, an input-class refusal is read again");
    assert_eq!(super::next_of(&input, false), super::next_step(&input), "pressed, it keeps its own next step");
    let unread = crate::actions::Refusal::named(crate::lang::with_detail(galeed_cli::names::R_ROSTER_UNREAD, "E_NO_DOCUMENT"));
    assert_eq!(super::next_of(&unread, true), reread);
    assert_eq!(super::next_of(&unread, false), reread, "the roster not read is never the person's entry");
    assert_ne!(crate::window::desk::refusal_parts(&unread).0, crate::window::desk::refusal_parts(&input).0);
}
