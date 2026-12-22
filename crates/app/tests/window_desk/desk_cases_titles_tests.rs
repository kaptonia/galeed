use super::*;

#[test]
fn a_case_is_titled_by_its_note_then_its_parties_once() {
    let a = "0x00000000000000000000000000000000000000a1".to_string();
    let b = "0x00000000000000000000000000000000000000b2".to_string();
    let case = format!("0x{}", "c3".repeat(32));
    let x = watch::Seat { case_id: case.clone(), parties: vec![a.clone(), a.to_ascii_uppercase().replacen("0X", "0x", 1), b.clone()], ..watch::Seat::default() };
    let named = vec![(a.clone(), "买家".to_string())];
    assert_eq!(parties_line(&named, &x), format!("买家 × {}", crate::window::desk::rail::short(&b)), "each party once, its note first");
    let noted = vec![(case.clone(), "某店的退货".to_string()), (a.clone(), "买家".to_string())];
    assert_eq!(parties_line(&noted, &x), "某店的退货", "the case's own note before its parties");
    let bare = watch::Seat { case_id: case.clone(), ..watch::Seat::default() };
    assert_eq!(parties_line(&[], &bare), crate::window::desk::rail::short(&case));
}

#[test]
fn a_case_page_reading_is_said_apart_from_a_case_gone() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let words = |s: &mut Shell| {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| case_detail(ui, s, "0x0~0x1~0"));
        crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    s.cases_read = false;
    assert!(words(&mut s).iter().any(|w| w == t(Key::PeekReading)), "not read yet: reading");
    s.cases_read = true;
    assert!(words(&mut s).iter().any(|w| w == t(Key::CasesDetailGone)), "read, and not there: gone");
}

#[test]
fn the_case_search_finds_a_case_by_its_note() {
    let a = "0x00000000000000000000000000000000000000a1".to_string();
    let case = format!("0x{}", "c4".repeat(32));
    let x = watch::Seat { case_id: case.clone(), parties: vec![a.clone()], ..watch::Seat::default() };
    let labels = vec![(case.clone(), "某店的退货".to_string()), (a.clone(), "买家".to_string())];
    let place = format!("0x{}", "44".repeat(20));
    let item = watch::Item { contract: place.clone(), ..watch::Item::default() };
    let found = |q: &str| crate::sift::held(crate::clock::Zone::Utc, || hay_of(&labels, &x, Some(&item)), None, q, "", "");
    assert!(found("退货"), "按标题搜得到");
    assert!(found("买家"), "按当事人名照旧");
    assert!(found(&case) && found(&place) && found(&a), "完整案号、完整场所地址、当事人地址");
    assert!(!found("别的"));
}
