use super::*;

fn note(judge: &galeed::cryptox::Privkey, me: &str, contract: &str, id: &str) -> Vec<u8> {
    note_under(judge, me, contract, id, &format!("0x{}", "22".repeat(32)))
}

fn note_under(judge: &galeed::cryptox::Privkey, me: &str, contract: &str, id: &str, protocol: &str) -> Vec<u8> {
    let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"{contract}\",\"id\":\"{id}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32)).as_bytes()).unwrap();
    let members = vec![
        (galeed_cli::names::D_CASE, case),
        (galeed_cli::names::D_DEADLINE, Value::Int(4_000_000_000)),
        (galeed_cli::names::D_ISSUED, Value::Int(1_700_000_000)),
        (galeed_cli::names::D_JUDGE, Value::Str(galeed::hexform::encode(&judge.address()))),
        (galeed_cli::names::D_PROTOCOL, Value::Str(protocol.to_string())),
        (galeed_cli::names::D_SCOPE_MD, Value::Str("查验交付物。".to_string())),
        (galeed_cli::names::D_VERIFIER, Value::Str(me.to_string())),
    ];
    galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, judge, galeed::literals::SEAT_JUDGE, members, true).unwrap()
}

#[test]
fn a_dispatch_is_found_by_its_whole_case_id_and_place_in_every_search_of_the_verifier() {
    crate::window::desk_frames::rules::stations();
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x35u8; 16], "verifier");
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let hex = |b: &str, n: usize| format!("0x{}", b.repeat(n));
    let (place, id) = (hex("44", 20), hex("5e", 32));
    let (place_b, id_b) = (hex("66", 20), hex("7a", 32));
    for (p, i) in [(&place, &id), (&place_b, &id_b)] {
        crate::inbox::import(&d, &me, &note(&judge, &me, p, i), None, 1_700_000_100).unwrap();
    }
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    s.reread();
    let queue = s.inbox_queue(super::super::now());
    assert_eq!(queue.len(), 2, "two dispatches wait");
    let cited: Vec<crate::served::Cited> = queue.iter().map(|r| crate::served::Cited { case: r.note.case.clone(), date: 0, judge: r.note.judge.clone(), at: None }).collect();
    s.verifier.cited = std::sync::Arc::new(Ok((Vec::new(), cited)));
    let shown = |c: &str, i: &str| format!("{} · {}", short(c), short(i));
    let (a, b) = (shown(&place, &id), shown(&place_b, &id_b));
    let drawn = |s: &mut Shell, page: u8, q: &str| -> (bool, bool, Vec<String>) {
        (s.desk.task_q, s.desk.pass_q, s.desk.mirror_q) = (q.to_string(), q.to_string(), q.to_string());
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut words = Vec::new();
        for i in 0..3 {
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1800.0))), ..Default::default() };
            let out = ctx.run_ui(raw, |ui| match page {
                0 => tasks(ui, s),
                1 => passes(ui, s),
                _ => subs(ui, s),
            });
            words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
        }
        (words.iter().any(|w| w.contains(&a)), words.iter().any(|w| w.contains(&b)), words)
    };
    for (page, name) in [(0u8, "tasks"), (1, "passes to issue"), (2, "citations")] {
        for q in [id.clone(), place.clone(), id.to_uppercase().replace("0X", "0x"), short(&id), format!("{} ·", short(&place))] {
            let (first, second, words) = drawn(&mut s, page, &q);
            assert!(first && !second, "{name}: '{q}' lists the one it names: {words:?}");
        }
        let (first, second, _) = drawn(&mut s, page, &hex("99", 32));
        assert!(!first && !second, "{name}: another case's id lists nothing");
        let (first, second, _) = drawn(&mut s, page, &galeed::hexform::encode(&judge.address()));
        assert!(first && second, "{name}: the judge's address lists both");
    }
    let (_, _, words) = drawn(&mut s, 2, &hex("99", 32));
    assert!(words.iter().any(|w| w == t(Key::DeskMirrorNone)), "nothing cited: {words:?}");
    for r in queue.iter().filter(|r| r.note.case.get("id").and_then(Value::as_str) == Some(id.as_str())) {
        let found = |q: &str| crate::sift::held(crate::clock::Zone::Utc, || note_hay(&s, &[], &me, &r.note), None, q, "", "");
        assert!(found(&id) && found(&place) && found("查验") && !found(&id_b), "the menu that picks a dispatch");
    }
}

#[test]
fn the_pass_pages_search_reads_the_passes_already_issued_too() {
    crate::window::desk_frames::rules::stations();
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x36u8; 16], "verifier");
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let hex = |b: &str, n: usize| format!("0x{}", b.repeat(n));
    let cases = [(hex("44", 20), hex("5e", 32), "7001"), (hex("66", 20), hex("7a", 32), "8002")];
    let key = crate::publish::signing_key(&d, &crate::account::Signer::of(&d, &me)).expect("this seat's key");
    let followed = crate::protocols::save(&d, &me, &crate::protocols::Protocol { name: "查验".into(), scene: "现场".into(), text_md: "照单查验。".into(), items: vec!["照片".into()] }).expect("a procedure").hash;
    for (place, id, order) in &cases {
        let row = crate::inbox::import(&d, &me, &note_under(&judge, &me, place, id, &followed), None, 1_700_000_100).unwrap();
        crate::passes::issue(&d, &me, &key, &row.note.hash, 1_700_000_200, 1_700_003_800, order).expect("a pass");
    }
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me);
    s.reread();
    let mut issued = |q: &str| -> Vec<&str> {
        s.desk.pass_q = q.to_string();
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut words = Vec::new();
        for i in 0..3 {
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1800.0))), ..Default::default() };
            let out = ctx.run_ui(raw, |ui| passes(ui, &mut s));
            words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
        }
        cases.iter().map(|(_, _, o)| *o).filter(|o| words.iter().any(|w| w == o)).collect()
    };
    assert_eq!(issued(""), ["7001", "8002"], "both passes listed");
    for q in [cases[0].1.as_str(), cases[0].0.as_str(), "7001"] {
        assert_eq!(issued(q), ["7001"], "victim: a verifier looking through the issued passes by case: '{q}'");
    }
    assert_eq!(issued(&hex("99", 32)), Vec::<&str>::new(), "another case's id lists none");
}
