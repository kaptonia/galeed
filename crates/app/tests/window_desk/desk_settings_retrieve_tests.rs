use super::*;

fn words(s: &mut Shell) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = Vec::new();
    for i in 0..2 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| rows(ui, s, crate::nav::Section::Data));
        got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    got
}

#[test]
fn the_retrieve_card_stands_wherever_retrieving_is_the_way_out() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[4u8; 16], "judge");
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    assert!(!words(&mut s).iter().any(|w| w == t(Key::DoFetchLedger)), "nothing due: no card");
    s.unfetched = true;
    let w = words(&mut s);
    assert!(w.iter().any(|x| x == t(Key::RetrieveDueUnfetched)) && w.iter().any(|x| x == t(Key::DoFetchLedger)), "restored, not fetched: the card and its key: {w:?}");
    s.unfetched = false;
    let acct = s.account().expect("the account");
    let gate = galeed_cli::exit::Gate::Behind { missing: vec![format!("0x{}", "ab".repeat(32))], report: galeed::json::Value::Null };
    galeed_cli::exit::settle(&d, &acct, &gate, false, false).expect("the exit state written");
    s.audit.report = galeed::json::read_open(br#"{"label":"BROKEN_CHAIN"}"#);
    assert_eq!(s.grey(), Some(crate::state::GREY_BROKEN_CHAIN), "the broken chain stands before behind");
    let w = words(&mut s);
    assert!(w.iter().any(|x| x == t(Key::GreyBehindChain)) && w.iter().any(|x| x == t(Key::DoFetchLedger)), "behind under another grey reason: the card and its key: {w:?}");
}
