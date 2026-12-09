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

#[test]
fn signing_a_dispatch_with_no_receiving_binding_says_so_beside_the_sign_key_and_offers_the_way_to_it() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[10u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let words = |s: &mut Shell| -> Vec<String> {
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
    s.bind_pick = Some(Ok(galeed_evidence::Pick::None));
    let said = words(&mut s);
    assert!(said.iter().any(|w| w == t(Key::BindNone)), "no binding: the reason is said at the signing step: {said:?}");
    assert!(said.iter().any(|w| w == t(Key::BindOpen)), "and the key to the binding section is there: {said:?}");
    assert!(said.iter().any(|w| w == crate::window::desk::member(crate::lang::Key::of_dispatch_go(&(dispatching::STEPS[0])))), "the sign key stays: a reminder, not a stop: {said:?}");
    s.bind_pick = None;
    let said = words(&mut s);
    assert!(!said.iter().any(|w| w == t(Key::BindOpen) || w == t(Key::BindNone)), "nothing known to be missing: nothing said: {said:?}");
}
