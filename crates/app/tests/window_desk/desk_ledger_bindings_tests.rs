use super::*;
use crate::window::desk_frames::rules;

fn bound(seq: u64, recipient: &str) -> crate::ledger::Row {
    let body = galeed_cli::v1::keybinding_body(recipient, 1_800_000_000 + seq).expect("a binding");
    let v = galeed::json::Value::Obj(vec![(galeed::envelope::KEY_BODY.to_string(), body)]);
    crate::ledger::Row { entry_id: format!("0x{}", format!("{seq:02x}").repeat(32)), kind: galeed::body::KEYBINDING.into(), seq, prev: None, summary: String::new(), lamp: Lamp::Off, bytes: galeed::json::canonical(&v).unwrap(), anchor_tx: None, anchor_chain: None, proven: false, at: None }
}

#[test]
fn the_bindings_are_rows_of_the_one_card() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x42; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let r = |b: u8| galeed::cryptox::vault::receive_identity(&[b; crate::family::ENTROPY_BYTES]).expect("an identity").recipient();
    let recipients = [r(1), r(2)];
    let rows = [bound(2, &recipients[0]), bound(5, &recipients[1])];
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut out = None;
    for i in 0..4 {
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 900.0))), ..Default::default() };
        out = Some(ctx.run_ui(raw, |ui| bindings_card(ui, &mut s, &rows)));
    }
    let out = out.expect("painted");
    rules::no_card_in_a_card(&ctx, &out);
    let (grounds, texts) = rules::read(&out);
    assert_eq!(grounds.len(), 1, "one card: {grounds:?}");
    for (r, seq) in recipients.iter().zip([2, 5]) {
        for words in [crate::window::desk::rail::short(r), format!("{} {seq}", t(Key::U3RawSeq))] {
            assert!(texts.iter().any(|(x, at)| *x == words && grounds[0].contains_rect(*at)), "{words} is a row on it: {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>());
        }
    }
    assert_eq!(texts.iter().filter(|(x, _)| x == t(Key::HomeChainUnchecked)).count(), 3, "the standing of the binding in force and of each row, unread as yet");
}
