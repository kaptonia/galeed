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
fn cases_not_read_in_full_are_never_said_to_be_none() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let found = |unqueried: usize| (1u64, Ok((crate::publish::Found { now: crate::chaintime::ChainNow::at(100), seats: Vec::new(), caps: Vec::new(), rows: Vec::new(), unqueried, unread: Vec::new(), not_ours: 0 }, 1u64, crate::blocktime::Known::default())));
    let words = |s: &mut Shell, page: fn(&mut egui::Ui, &mut Shell)| {
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let _ = ctx.run_ui(raw(), |ui| page(ui, s));
        let out = ctx.run_ui(raw(), |ui| page(ui, s));
        crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    let pages: [(&str, fn(&mut egui::Ui, &mut Shell), &[Key]); 2] = [("home", crate::window::desk::home::show, &[Key::VerdictToRuleNone, Key::HomeJudgeCasesNone]), ("verdicts", crate::window::desk::verdicts::show, &[Key::VerdictToRuleNone])];
    for (name, page, none) in pages {
        crate::deskcore::cases::land_each(&mut s, Ok(vec![found(1)]));
        let short = words(&mut s, page);
        assert!(!short.iter().any(|w| none.iter().any(|k| w == t(*k))) && short.iter().any(|w| w == t(Key::ReadShort)), "{name}: victim: a judge with a dispute to rule on whose logs did not read, told there is none: {short:?}");
        assert!(!short.iter().any(|w| *w == crate::lang::fill1(Key::HomeJudgeCases, "0")), "{name}: nor in the heading: {short:?}");
        crate::deskcore::cases::land_each(&mut s, Ok(vec![found(0)]));
        let whole = words(&mut s, page);
        assert!(none.iter().all(|k| whole.iter().any(|w| w == t(*k))) && !whole.iter().any(|w| w == t(Key::ReadShort)), "{name}: read in full and none: {whole:?}");
    }
    assert_eq!(crate::deskcore::cases::none_said(&s, Key::CasesTableNone), Key::CasesTableNone);
    s.cases_read = false;
    assert_eq!(crate::deskcore::cases::none_said(&s, Key::CasesTableNone), Key::U4ChainUnread);
}

#[test]
fn a_chain_not_read_this_time_keeps_its_cases_as_last_read_and_never_calls_them_gone() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (venue, party) = (format!("0x{}", "44".repeat(20)), "0x00000000000000000000000000000000000000a1".to_string());
    let of = |chain: u64| {
        let item = watch::Item { chain_id: chain, contract: venue.clone(), ..watch::Item::default() };
        (item, watch::Seat { case_id: format!("0x{:064x}", chain), at: venue.clone(), parties: vec![party.clone()], state_name: galeed_venue::seat::STATES[0].into(), ..watch::Seat::default() }, crate::resolve::Resolved { case_id: String::new(), seat: 0, hit: None, guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(chain), quote: crate::resolve::Quote::NotFrozen, accept: crate::resolve::Accept::Agrees })
    };
    let read = |chain: u64| (chain, Ok((crate::publish::Found { now: crate::chaintime::ChainNow::at(100), seats: vec![of(chain)], caps: vec![None], rows: Vec::new(), unqueried: 0, unread: Vec::new(), not_ours: 0 }, chain, crate::blocktime::Known::default())));
    let down = |chain: u64| (chain, Err((crate::publish::CHAIN_UNREAD.to_string(), 1usize)));
    let key = |chain: u64| { let (item, seat, _) = of(chain); crate::verdict::Pick::of(&seat, Some(&item)).key() };
    let words = |s: &mut Shell, key: &str| {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| case_detail(ui, s, key));
        crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect::<Vec<_>>().join("\n")
    };
    crate::deskcore::cases::land_each(&mut s, Ok(vec![down(1), read(10)]));
    let never = words(&mut s, &key(1));
    assert!(never.contains(t(Key::U4ChainUnread)) && !never.contains(t(Key::CasesDetailGone)), "never read on a chain that is down: not read, not gone: {never}");

    crate::deskcore::cases::land_each(&mut s, Ok(vec![read(1), read(10)]));
    assert!(s.seats.len() == 2 && s.seats_kept.is_empty());
    crate::deskcore::cases::land_each(&mut s, Ok(vec![down(1), read(10)]));
    assert_eq!((s.seats.len(), &s.seats_kept), (2, &vec![key(1)]), "the chain read is this reading's, the other the last one's");
    let kept = words(&mut s, &key(1));
    assert!(kept.contains(t(Key::CaseLastRead)) && !kept.contains(t(Key::CasesDetailGone)), "victim: a judge told the case is not on chain because one node did not answer: {kept}");
    assert!(!words(&mut s, &key(10)).contains(t(Key::CaseLastRead)));
    let (seats, items) = crate::deskcore::cases::seats_read(&s);
    assert_eq!((seats.len(), items[0].chain_id), (1, 10), "what sends, reminds and counts goes by this reading alone");
    assert!(crate::duty::rows(&s, Some(100), 100).iter().all(|r| r.chain != Some(1)));

    crate::deskcore::cases::land_each(&mut s, Ok(vec![down(1), down(10)]));
    assert_eq!((s.seats.len(), s.seats_kept.len(), s.cases_read), (2, 2, false), "nothing read at all: every case stays as last read");
    assert!(words(&mut s, &key(10)).contains(t(Key::CaseLastRead)));
    crate::deskcore::cases::land_each(&mut s, Ok(vec![read(1), read(10)]));
    assert!(s.seats.len() == 2 && s.seats_kept.is_empty(), "read again: no longer the last reading");
    s.desk.reading_only = true;
    crate::deskcore::cases::land_each(&mut s, Ok(vec![down(1), down(10)]));
    assert!(s.seats.is_empty(), "a command that reads once and answers never answers an older reading");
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

#[test]
fn two_cases_of_the_same_parties_are_told_apart_and_a_single_one_is_named_as_before() {
    let (a, b, c) = ("0x00000000000000000000000000000000000000a1".to_string(), "0x00000000000000000000000000000000000000b2".to_string(), "0x00000000000000000000000000000000000000c3".to_string());
    let case = |n: u8, p: &[&String]| watch::Seat { case_id: format!("0x{}", format!("{n:02x}").repeat(32)), parties: p.iter().map(|x| x.to_string()).collect(), ..watch::Seat::default() };
    let redrawn = watch::Seat { seat: 1, ..case(3, &[&a, &c]) };
    let all = vec![case(1, &[&a, &b]), case(2, &[&a, &b]), case(3, &[&a, &c]), redrawn, case(1, &[&a, &b])];
    let items: Vec<watch::Item> = [1u64, 1, 1, 1, 10].into_iter().map(|c| watch::Item { chain_id: c, ..watch::Item::default() }).collect();
    let names = CaseNames::over(&all, &items, &[], &|c| format!("chain {c}"));
    let short = |i: usize| crate::window::desk::rail::short(&all[i].case_id);
    assert_eq!((names.at(0).contains(&short(0)), names.at(1).contains(&short(1))), (true, true), "victim: a judge who signs a ruling into the other case: {:?}", names.0);
    assert!(names.at(0).ends_with("chain 1") && names.at(4).ends_with("chain 10"), "one venue numbers its first case alike on two chains: {:?}", names.0);
    assert_eq!(names.0.iter().collect::<std::collections::HashSet<_>>().len(), 4, "{:?}", names.0);
    assert_eq!(names.at(2), parties_line(&[], &all[2]), "one case, its seat drawn twice: nothing added");
}

#[test]
fn the_dispatch_page_shows_the_note_it_acts_on_and_a_landing_belongs_to_its_own_note() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x4e; 16], "judge");
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    crate::lang::set(crate::lang::Lang::Zh);
    let case = |n: u8| crate::verdict::Pick { at: "0x00000000000000000000000000000000000000e5".into(), case_id: format!("0x{}", format!("{n:02x}").repeat(32)), seat: 0, chain: 1 };
    s.pick = case(1);
    s.own_dispatch_steps();
    let signer = crate::account::Signer::of(&d, &me);
    let draft = |deadline: u64, scope: &str| dispatching::Draft { case_id: case(1).case_id, chain_id: 1, contract: case(1).at, code_hash: format!("0x{}", "ab".repeat(32)), seat: 0, verifier: "0x00000000000000000000000000000000000000c7".into(), protocol: format!("0x{}", "cd".repeat(32)), scope_md: scope.into(), deadline };
    let (first, second) = (1_800_086_400u64, 1_800_172_800u64);
    let key = crate::publish::signing_key(&d, &signer).expect("the seat's key");
    let sign = |deadline: u64, scope: &str| {
        let members = dispatching::note_members(&draft(deadline, scope), &me, 1_800_000_000);
        let bytes = galeed_cli::papers::sign_doc(galeed_papers::doc::Kind::Note, &key, galeed::literals::SEAT_JUDGE, members).expect("signed");
        galeed_cli::papers::keep_note(&d, &me, &bytes).ok().expect("kept")
    };
    let (a, b) = (sign(first, "甲的范围"), sign(second, "乙的范围"));
    let rows = signed_rows(&s);
    let of = |h: &str| rows.iter().find(|r| r.hash.eq_ignore_ascii_case(h)).cloned().expect("signed");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let zone = s.zone();
    let at = |x: u64| crate::clock::time_text(x, zone);
    let page = |s: &mut Shell| {
        let mut got: Vec<String> = Vec::new();
        for i in 0..2 {
            let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
            let out = ctx.run_ui(raw, |ui| dispatch_card(ui, s));
            got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
        }
        got
    };
    let count = |w: &[String], x: &str| w.iter().filter(|t| t.as_str() == x).count();

    s.dispatch_draft.scope_md = "正在写的范围".into();
    s.dispatch_resume(&of(&b));
    let w = page(&mut s);
    assert_eq!((count(&w, &at(second)), count(&w, "乙的范围")), (2, 1), "the note acted on, and its row: {w:?}");
    s.dispatch_resume(&of(&a));
    let w = page(&mut s);
    assert_eq!((count(&w, &at(first)), count(&w, &at(second)), count(&w, "甲的范围"), count(&w, "乙的范围")), (2, 1, 1, 0), "victim: a judge who reads one note on the page and writes the other into the ledger: {w:?}");
    assert_eq!(s.note_hash, a, "what the write key takes is what the page shows");

    s.dispatch_in_flight = Some(s.dispatch_at());
    s.dispatch_resume(&of(&b));
    let was = s.dispatch_steps.clone();
    s.signed(crate::work::SignedKind::DispatchEntry, crate::publish::Step { ok: true, says: String::new(), entry_id: "0xe1".into() }, Vec::new(), Vec::new(), String::new());
    assert_eq!((s.dispatch_steps.state, s.dispatch_steps.entry_id.clone(), s.note_hash.clone()), (was.state, was.entry_id, b), "the first note's entry is not the second's");

    s.dispatch_again();
    assert!(s.note_hash.is_empty() && s.dispatch_draft.scope_md == "正在写的范围", "back to the draft as it was typed");
    s.deadline_at = first.to_string();
    s.pick = case(2);
    s.own_dispatch_steps();
    assert!(s.dispatch_draft.scope_md.is_empty() && s.deadline_at.is_empty(), "another case: nothing of the first one's draft");
    s.pick = case(1);
    s.own_dispatch_steps();
    assert_eq!((s.dispatch_draft.scope_md.as_str(), s.deadline_at.clone()), ("正在写的范围", first.to_string()), "and it is there on coming back");
}

#[test]
fn a_page_that_read_every_case_once_marks_its_numbers_once_a_network_is_lost() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0xab; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (venue, party) = (format!("0x{}", "44".repeat(20)), "0x00000000000000000000000000000000000000a1".to_string());
    let of = |chain: u64| {
        let item = watch::Item { chain_id: chain, contract: venue.clone(), ..watch::Item::default() };
        let seat = watch::Seat { case_id: format!("0x{chain:064x}"), at: venue.clone(), parties: vec![party.clone()], state: 1, accepted: 1, window_end: 1_000, state_name: galeed_venue::seat::STATES[1].into(), ..watch::Seat::default() };
        let hit = Some(crate::resolve::Hit { key: crate::resolve::Key::Text, entry_id: "0xe1".into(), version: 1, track: "personal".into() });
        (item, seat, crate::resolve::Resolved { case_id: String::new(), seat: 0, hit, guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(chain), quote: crate::resolve::Quote::Agrees, accept: crate::resolve::Accept::Agrees })
    };
    let read = |chain: u64| (chain, Ok((crate::publish::Found { now: crate::chaintime::ChainNow::at(100), seats: vec![of(chain)], caps: vec![None], rows: Vec::new(), unqueried: 0, unread: Vec::new(), not_ours: 0 }, chain, crate::blocktime::Known::default())));
    let down = |chain: u64| (chain, Err((crate::publish::CHAIN_UNREAD.to_string(), 1usize)));
    let words = |s: &mut Shell, page: fn(&mut egui::Ui, &mut Shell)| {
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let _ = ctx.run_ui(raw(), |ui| page(ui, s));
        crate::window::faces::texts_of(&ctx.run_ui(raw(), |ui| page(ui, s))).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    let held = || crate::wallet::Row { chain_id: 1, contract: venue.clone(), ..crate::wallet::Row::default() };
    let marks: [(&str, fn(&mut egui::Ui, &mut Shell), fn(&str) -> bool); 4] = [
        ("home", crate::window::desk::home::show, |x| x == t(Key::ReadShort)),
        ("verdicts", crate::window::desk::verdicts::show, |x| x == t(Key::ReadShort)),
        ("cases", crate::window::desk::cases::show, |x| x == crate::lang::fill1(Key::CasesLastRead, "1") || x == crate::lang::fill1(Key::CasesLastRead, "2")),
        ("wallet", crate::window::desk::wallet::show, |x| x.contains(&t(Key::WalletTotalsWithout).replace("{0}", ""))),
    ];
    for (now, short) in [(vec![read(1), read(10)], false), (vec![down(1), read(10)], true), (vec![read(1), read(10)], false), (vec![down(1), down(10)], true), (vec![read(1), read(10)], false)] {
        crate::deskcore::cases::land_each(&mut s, Ok(now));
        for (name, page, marked) in marks {
            s.wallet_rows = vec![held()];
            s.wallet_landed = true;
            let shown = words(&mut s, page);
            assert_eq!(shown.iter().any(|x| marked(x)), short, "{name}: victim: a judge whose window read everything once, then lost a network, and who weighs the old numbers as today's: {shown:?}");
        }
    }
}
