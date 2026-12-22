use super::*;

#[test]
fn the_preview_shows_the_address_it_goes_out_from() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[5u8; 16], "guild");
    let moved = "0x00000000000000000000000000000000000000c8";
    let mut s = Shell::new(d.clone());
    s.seat_key = Some(me.clone());
    assert_eq!(s.account().as_deref(), Some(me.as_str()), "未换钥:户即本钥");
    let before = scroll_sections(&s, &me, &roster::Draft::default());
    assert_eq!(before[0].1, roster::written_address(&me));
    crate::moves::keep_moved(&d, &me, &me, moved).expect("记户");
    let after = scroll_sections(&s, &me, &roster::Draft::default());
    assert_eq!(after[0].1, moved, "换钥后预览现钥:{after:?}");
    assert_eq!(after[1].1, galeed_roster::pointer_string(s.wire.chain_id, moved), "指针同一址");
}

#[test]
fn a_guilds_quotes_keep_what_its_own_switch_writes_and_the_switch_picks_neither_when_they_differ() {
    use crate::window::desk_frames::rules;
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x6b; 16], "guild");
    let mut s = Shell::new(d);
    let venues = ["0x00000000000000000000000000000000000000aa", "0x00000000000000000000000000000000000000bb"];
    let quote = |v: &str, on: &str| amanah::Quote { key: amanah::quote_key(1, v, None), type_string: "(uint256 fee,bool autoAccept)".into(), cells: vec!["7".into(), on.into()] };
    let mut draft = roster::Draft::default();
    draft.terms_draft.items = venues.iter().map(|v| amanah::Item { chain_id: 1, contract: v.to_string(), ..Default::default() }).collect();
    draft.terms_draft.quotes = vec![quote(venues[0], "true"), quote(venues[1], "false")];
    let said = |d: &roster::Draft| {
        let Some(galeed::json::Value::Obj(rows)) = d.covenant_quotes() else { panic!("quotes") };
        rows.iter().map(|(_, v)| v.as_str().unwrap().ends_with('1')).collect::<Vec<_>>()
    };
    assert_eq!(said(&draft), [true, false], "the covenant says each quote as it stands");
    for on in [true, false] {
        draft.terms_draft.quotes = vec![quote(venues[0], "true"), quote(venues[1], "false")];
        let word = t(if on { Key::GstudioAcceptAuto } else { Key::GstudioAcceptOffer });
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut at = egui::Pos2::ZERO;
        for i in 0..24 {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            let events = match i {
                20 => vec![egui::Event::PointerMoved(at)],
                21 => vec![press(true)],
                22 => vec![press(false)],
                _ => Vec::new(),
            };
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), events, ..Default::default() };
            let out = ctx.run_ui(raw, |ui| allocation_tab(ui, &mut s, &mut draft));
            if i < 20 {
                let (_, texts) = rules::read(&out);
                at = texts.iter().filter(|(x, _)| x == word).map(|(_, r)| r.center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(at);
            }
        }
        assert_eq!(said(&draft), [on, on], "{word}: one press writes every quote, whichever was first");
    }
}
