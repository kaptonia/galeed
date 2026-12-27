use super::*;

#[test]
fn a_pack_opened_from_its_sealed_copy_has_its_zikaron_kit_found_and_keeps_no_earlier_failure() {
    use galeed_evidence::FileItem;
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x87; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let account = w.p.shell().desk.account().expect("an account");
    let prefix = crate::dossier::kit_prefix().expect("the kit folder's name");
    let files: Vec<(String, Vec<u8>)> = vec![("photo.jpg".into(), b"photo".to_vec()), (format!("{prefix}{}", galeed_cli::zikaron::kit_manifest()), b"{}".to_vec()), (format!("{prefix}record.json"), b"[]".to_vec())];
    let id = galeed::cryptox::AgeIdentity::generate();
    let place = d.join("in").join("sealed");
    let case = format!("0x{}", "c1".repeat(32));
    let venue = format!("0x{}", "ee".repeat(20));
    let subject = galeed::json::read_open(format!(r#"{{"chainId":1,"codeHash":"{case}","contract":"{venue}","id":"{case}","kind":"{}"}}"#, galeed::body::KIND_EVM).as_bytes()).expect("a case");
    let sealed = |files: &[(String, Vec<u8>)]| {
        let _ = std::fs::remove_dir_all(&place);
        let items = files.iter().map(|(n, b)| FileItem::listed(n, b, "application/octet-stream").expect("listed")).collect();
        let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject.clone(), party: account.clone(), files: items, note_md: None }).expect("a manifest");
        for (n, b) in files.iter().chain([&(verdict::MANIFEST_FILE.to_string(), raw.clone())]) {
            let at = place.join(format!("{n}{}", crate::reports::CIPHER_SUFFIX));
            std::fs::create_dir_all(at.parent().expect("a folder")).expect("made");
            std::fs::write(at, galeed::cryptox::age_encrypt(&id.recipient(), b).expect("sealed")).expect("written");
        }
        galeed::hexform::encode(&galeed::cryptox::sha256(&raw))
    };
    let manifest = sealed(&files);
    let sub = |manifest: &str| verdict::Committed { chain: 0, case_id: case.clone(), at: venue.clone(), manifest: manifest.to_string(), by: format!("0x{}", "b2".repeat(20)), block: 7, log_index: 0, verifier: None, note_hash: None, produced: false };
    let stand = |w: &mut crate::window::desk_frames::walk::Walk, c: verdict::Committed| {
        let desk = &mut w.p.shell().desk;
        let at = crate::desk_nav::Frame::Submission(verdict::submission_key(&c));
        desk.submissions = vec![c];
        desk.go(crate::state::Page::Verdicts);
        desk.push(at);
        w.p.stand();
        w.idle(4);
    };
    stand(&mut w, sub(&manifest));
    assert!(w.shows(t(Key::KitUnopened)), "not opened yet: the key says so: {:?}", w.painted());
    let desk = &mut w.p.shell().desk;
    desk.pack.pick(place.display().to_string());
    let turn = desk.pack.ask();
    desk.pack.land(turn, (verdict::PACK_UNREADABLE, Vec::new()));
    w.idle(2);
    assert!(w.shows(&crate::window::desk::said(verdict::PACK_STAGES[0])), "the first try stopped at its first step");
    let rows = verdict::open_sealed(&d, &account, &case, &manifest, std::slice::from_ref(&id), Some(&place)).expect("opened");
    assert!(rows.iter().all(|(_, r)| r.is_ok()), "{rows:?}");
    let landed = crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() };
    w.p.shell().desk.signed(crate::work::SignedKind::OpenSealed, landed, Vec::new(), b"[]".to_vec(), format!("{case}{}{manifest}", verdict::PICK_JOIN));
    w.idle(3);
    assert!(w.p.shell().desk.pack.concluded().is_none() && !w.shows(&crate::window::desk::said(verdict::PACK_STAGES[0])), "victim: a judge whose opened and checked evidence still wears the cross of the first try: {:?}", w.painted());
    assert_eq!(crate::dossier::locate(&d, &account, &case, &manifest), Ok(crate::dossier::Located::Here), "victim: a judge who must save the evidence again in the open to find the kit it holds");
    w.press(t(Key::ToastClose), 0);
    w.idle(12);
    w.press(t(Key::VerdictWhereZikaron), 0);
    let found = (0..400).any(|_| {
        w.idle(1);
        w.p.toast_now().is_some_and(|x| x == t(Key::VerdictZikaronSays))
    });
    assert!(found, "{:?} {:?}", w.p.toast_now(), w.painted());
    let plain = sealed(&files[..1]);
    verdict::open_sealed(&d, &account, &case, &plain, std::slice::from_ref(&id), Some(&place)).expect("opened");
    stand(&mut w, sub(&plain));
    assert!(w.shows(t(Key::KitNone)), "a pack with no kit says so: {:?}", w.painted());
    let more: Vec<(String, Vec<u8>)> = files.iter().cloned().chain([("late.txt".to_string(), b"x".to_vec())]).collect();
    let short = sealed(&more);
    std::fs::remove_file(place.join(format!("{prefix}record.json{}", crate::reports::CIPHER_SUFFIX))).expect("one kit file held back");
    verdict::open_sealed(&d, &account, &case, &short, std::slice::from_ref(&id), Some(&place)).expect("opened in part");
    stand(&mut w, sub(&short));
    assert!(w.shows(t(Key::KitShort)), "a kit file not delivered: {:?}", w.painted());
}

#[test]
fn every_seat_reads_back_the_zikaron_folder_it_saved() {
    for (seat, name) in [(crate::roles::Role::Judge, "judge"), (crate::roles::Role::Guild, "guild"), (crate::roles::Role::Verifier, "verifier")] {
        let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x88; 16], name);
        crate::lang::set(crate::lang::Lang::Zh);
        let mut w = crate::window::desk_frames::walk::Walk::new(seat);
        let account = w.p.shell().desk.account().expect("an account");
        let at = d.join("zk-of").join(name).display().to_string();
        crate::window::desk::settings::go(&mut w.p.shell().desk, crate::window::desk::settings::named("zikaron").expect("the page"));
        w.p.stand();
        w.idle(4);
        assert!(w.shows(t(Key::PickNone)), "{name}: nothing saved yet: {:?}", w.painted());
        crate::desk_action::set_kit_dir(&mut w.p.shell().desk, account.clone(), at.clone()).expect("saved");
        w.idle(3);
        assert_eq!(w.p.shell().desk.zikaron_saved().as_deref(), Some(at.as_str()), "victim: a {name} told 'saved' whose page still says none is chosen");
        assert!(!w.shows(t(Key::PickNone)), "{name}: {:?}", w.painted());
        assert_eq!(crate::state::Shell::new(d.clone()).zikaron_saved_of(&account), Some(at), "{name}: read back by a window opened again");
    }
}

#[test]
fn a_case_nobody_disputes_waits_for_no_ruling_and_its_key_answers_as_before() {
    use crate::resolve::{Accept, Hit, Key as Found, Quote, Resolved};
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x8au8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let case = |n: u8| format!("0x{}", format!("{n:02x}").repeat(32));
    let states = galeed_venue::seat::STATES;
    let shapes = [(1u8, states[0], 5_000), (2, states[1], 5_000), (3, states[1], 100), (4, states[2], 5_000)];
    let stand = |w: &mut crate::window::desk_frames::walk::Walk, page: crate::state::Page| {
        let s = &mut w.p.shell().desk;
        s.seats = shapes.iter().map(|(n, state, end)| crate::watch::Seat { case_id: case(*n), accepted: 9, state_name: state.to_string(), window_end: *end, ..Default::default() }).collect();
        s.seat_items = vec![crate::watch::Item::default(); shapes.len()];
        s.resolved = s.seats.iter().map(|x| Resolved { case_id: x.case_id.clone(), seat: 0, hit: Some(Hit { key: Found::Text, entry_id: "0xe1".into(), version: 1, track: "personal".into() }), guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(1), quote: Quote::Agrees, accept: Accept::Agrees }).collect();
        (s.cases_read, s.chain_now) = (true, crate::chaintime::ChainNow::at(1_000));
        s.go(page);
        w.p.stand();
        w.idle(4);
    };
    stand(&mut w, crate::state::Page::Verdicts);
    let s = &w.p.shell().desk;
    let all = |f: fn(&Shell, usize, &crate::watch::Seat) -> bool| s.seats.iter().enumerate().filter(|(i, x)| f(s, *i, x)).map(|(i, _)| shapes[i].0).collect::<Vec<_>>();
    assert_eq!(all(awaits_ruling), [2], "victim: a judge who cannot tell the case with a deadline from one nobody disputes");
    assert_eq!(all(to_rule), [1, 2], "the key to write a ruling is lit where it was");
    stand(&mut w, crate::state::Page::Home);
    assert!(w.shows(&fill1(Key::HomeJudgeToRuleBig, "1")), "the count at home is the list's: {:?}", w.painted());
}

#[test]
fn the_sign_out_card_shows_the_whole_text_it_publishes_and_scrolls_to_its_end() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x8bu8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let (case, venue, manifest) = (format!("0x{}", "c4".repeat(32)), format!("0x{}", "ee".repeat(20)), format!("0x{}", "ab".repeat(32)));
    let item = crate::watch::Item { chain_id: 1, contract: venue.clone(), ..Default::default() };
    let seat = crate::watch::Seat { case_id: case.clone(), at: venue.clone(), accepted: 9, state_name: galeed_venue::seat::STATES[1].to_string(), ..Default::default() };
    let key = verdict::Pick::of(&seat, Some(&item)).key();
    let stand = |w: &mut crate::window::desk_frames::walk::Walk, text: &str| {
        let s = &mut w.p.shell().desk;
        (s.seats, s.seat_items, s.cases_read) = (vec![seat.clone()], vec![item.clone()], true);
        s.go(crate::state::Page::Verdicts);
        s.push(crate::desk_nav::Frame::Verdict(key.clone()));
        w.p.stand();
        w.idle(3);
        let s = &mut w.p.shell().desk;
        (s.verdict_md, s.verdict_tab, s.case_confirm) = (text.to_string(), 4, Some(SIGN_OUT));
        w.idle(6);
    };
    let short = "第一段。\n\n误贴的一段。\n";
    stand(&mut w, short);
    let whole = |w: &crate::window::desk_frames::walk::Walk, text: &str| w.painted().join("\n").contains(&text.split('\n').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"));
    assert!(whole(&w, short), "victim: a judge at the last step who cannot see what was pasted in by mistake: {:?}", w.painted());
    assert!(w.shows(t(Key::VerdictToPublish)) && w.shows(&fill1(Key::StudioTextChars, &short.chars().count().to_string())), "{:?}", w.painted());
    let long: String = (0..300).map(|n| format!("第 {n} 段\n")).collect();
    stand(&mut w, &long);
    assert!(w.shows("第 0 段") && !w.shows("第 299 段"), "a long one starts at its beginning: {:?}", w.painted());
    let over = egui::pos2(w.all("第 0 段")[0].center().x, w.all("第 0 段")[0].bottom() + 40.0);
    for _ in 0..60 {
        w.frame(vec![egui::Event::PointerMoved(over), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -400.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE }]);
    }
    w.idle(10);
    let end = *w.all("第 299 段").first().unwrap_or_else(|| panic!("victim: a judge who cannot get to the end of the text: {:?}", w.painted()));
    assert!(end.bottom() < w.all(t(Key::VerdictTabCheckout)).last().expect("its key").top(), "above the keys");
    let s = &mut w.p.shell().desk;
    s.verdict_md = format!("见 {}。", verdict::cite_text("买家-9", &manifest));
    let row = crate::exhibits::Row { class: crate::exhibits::CLASS_SEAT, role: String::new(), n: 1, manifest: manifest.clone(), by: String::new(), block: None, at: None, state: crate::exhibits::ROW_LANDED, files: None, messages: None, note: None, opened: None, why: None, refused: None };
    let settled = format!("见 {}。", verdict::cite_text(&crate::exhibits::code_of(&row), &manifest));
    s.post.store = Some((store_here(s).key, 0, Ok(galeed::json::Value::Obj(vec![("rows".to_string(), galeed::json::Value::Arr(vec![row.face()]))]))));
    assert_ne!(settled, s.verdict_md);
    assert_eq!(to_publish(s), settled, "victim: a judge who signs a text renamed after it was shown");
}

#[test]
fn the_sign_out_card_says_of_each_item_not_met_what_is_not_met() {
    use galeed_evidence::FileItem;
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x8cu8; 16], "judge");
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let (case, venue, manifest) = (format!("0x{}", "c5".repeat(32)), format!("0x{}", "ee".repeat(20)), format!("0x{}", "ab".repeat(32)));
    let item = crate::watch::Item { chain_id: 1, contract: venue.clone(), ..Default::default() };
    let mut seat = crate::watch::Seat { case_id: case.clone(), at: venue.clone(), accepted: 9, state_name: galeed_venue::seat::STATES[1].to_string(), ..Default::default() };
    seat.read.terms_hash = galeed::hexform::encode(&galeed::cryptox::sha256(b"the terms"));
    let key = verdict::Pick::of(&seat, Some(&item)).key();
    let chip = verdict::cite_text("买家-1", &manifest);
    let bare = format!("{chip}\n");
    let governing = ["没有收到与条款摘要相符的本席治理文书", "No governing document matching this seat's terms digest has been received"];
    let table = ["正文没有结果表", "The text has no results table"];
    let shapes: [(&str, Vec<[&str; 2]>); 2] = [
        ("只有几句话。\n", vec![["没有引用证据", "No evidence is cited"], table, governing]),
        (&bare, vec![["引用文书的签名者没有全部核验", "Not every cited document's signer is verified"], table, ["有一行去掉引用后不成句", "A line does not read as a sentence without its citation"], governing]),
    ];
    let check = |w: &mut crate::window::desk_frames::walk::Walk, what: &str| {
        for (at, lang) in [crate::lang::Lang::Zh, crate::lang::Lang::En].into_iter().enumerate() {
            crate::lang::set(lang);
            let head = ["这几项没满足,只作提示,照常签出:", "These items are not met; they only warn, and the sign-out goes on: "][at];
            for (text, unmet) in &shapes {
                let s = &mut w.p.shell().desk;
                (s.seats, s.seat_items, s.cases_read) = (vec![seat.clone()], vec![item.clone()], true);
                s.go(crate::state::Page::Verdicts);
                s.push(crate::desk_nav::Frame::Verdict(key.clone()));
                w.p.stand();
                w.idle(3);
                let s = &mut w.p.shell().desk;
                (s.verdict_md, s.verdict_tab, s.case_confirm) = (text.to_string(), 4, Some(SIGN_OUT));
                w.idle(6);
                let want = format!("{head}{}", unmet.iter().map(|x| x[at]).collect::<Vec<_>>().join(" · "));
                assert!(w.shows(&want), "victim: a judge told an item is not met in the words for when it is ({what}): want {want:?} in {:?}", w.painted());
            }
        }
    };
    check(&mut w, "no document received");
    let src = std::env::temp_dir().join(format!("gl-sign-out-other-{}", std::process::id()));
    std::fs::create_dir_all(&src).expect("made");
    std::fs::write(src.join("terms.md"), b"other terms").expect("written");
    let subject = galeed::json::read_open(format!(r#"{{"chainId":1,"codeHash":"{case}","contract":"{venue}","id":"{case}","kind":"{}"}}"#, galeed::body::KIND_EVM).as_bytes()).expect("a case");
    let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject, party: me.clone(), files: vec![FileItem::listed("terms.md", b"other terms", "text/markdown").expect("listed")], note_md: None }).expect("a manifest");
    std::fs::write(src.join(verdict::MANIFEST_FILE), &raw).expect("written");
    let account = w.p.shell().desk.account().expect("an account");
    let got = verdict::take_pack(&d, &account, &case, &galeed::hexform::encode(&galeed::cryptox::sha256(&raw)), &src, 9);
    assert!(got.unpacked, "{}", got.says);
    let _ = std::fs::remove_dir_all(&src);
    check(&mut w, "one received that does not match");
    crate::lang::set(crate::lang::Lang::Zh);
}

#[test]
fn every_item_that_only_warns_has_its_words_for_when_it_is_not_met() {
    for (i, k) in verdict::CHECKS.iter().enumerate() {
        assert_eq!(verdict::unmet(k).is_some(), verdict::WARNS[i], "victim: a judge told {k} is not met in the words for when it is");
    }
}
