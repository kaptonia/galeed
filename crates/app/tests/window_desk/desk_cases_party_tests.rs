use super::*;

#[test]
fn a_party_typed_as_verifier_is_said_on_the_sheet() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[9u8; 16], "judge");
    let party = "0x00000000000000000000000000000000000000b1".to_string();
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.case_parties = vec![party.clone()];
    let words = |s: &mut Shell, verifier: &str| -> Vec<String> {
        s.dispatch_draft.verifier = verifier.to_string();
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut got = Vec::new();
        for i in 0..2 {
            let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
            let out = ctx.run_ui(raw, |ui| dispatch_card(ui, s));
            got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
        }
        got
    };
    assert!(words(&mut s, &party.to_ascii_uppercase().replacen("0X", "0x", 1)).iter().any(|w| w == t(Key::DispatchVerifierParty)), "当事人手填即说");
    assert!(!words(&mut s, "0x00000000000000000000000000000000000000c2").iter().any(|w| w == t(Key::DispatchVerifierParty)), "别的地址不说");
    assert!(words(&mut s, "").iter().any(|w| w == t(Key::DispatchProtocolTable)));
}
