use super::*;

#[test]
fn the_preview_shows_the_address_it_goes_out_from() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[5u8; 16], "guild");
    let moved = "0x00000000000000000000000000000000000000c8";
    let mut s = Shell::new(d.clone());
    s.seat_key = Some(me.clone());
    assert_eq!(s.account().as_deref(), Some(me.as_str()), "未换钥:户即本钥");
    let before = previewed(&s, &me, &roster::Draft::default()).raw;
    assert_eq!(before[0].1, roster::written_address(&me));
    crate::moves::keep_moved(&d, &me, &me, moved).expect("记户");
    let after = previewed(&s, &me, &roster::Draft::default()).raw;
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

fn painted(mut paint: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut words = Vec::new();
    for i in 0..6 {
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui));
        words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    words
}

fn guild_on(entropy: u8, version: u64) -> (impl Sized, Shell, String, roster::Draft) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me.clone());
    s.wire.chain_id = 31337;
    let mut draft = roster::Draft::default();
    draft.terms_draft.text_md = "本会约法".into();
    draft.terms_draft.version = version;
    (turn, s, me, draft)
}

fn published(me: &str, draft: &roster::Draft) -> galeed_roster::Logs {
    galeed_roster::Logs { publications: vec![galeed_roster::Publication::of(me, 7, 0, &draft.covenant_bytes(me, 31337, 1_790_000_000).expect("a covenant"))], ..Default::default() }
}

#[test]
fn the_version_to_publish_is_worked_out_from_the_record_and_a_typed_one_wins() {
    let (_turn, mut s, me, draft) = guild_on(0x71, 0);
    assert_eq!(version_shown(&s, &draft), None);
    let words = painted(|ui| publish_tab(ui, &mut s, &me, &mut draft.clone()));
    assert!(words.iter().any(|w| w == t(Key::PeekReading)), "the record is not read yet: {words:?}");
    s.roster.logs = Some(Default::default());
    assert_eq!(version_shown(&s, &draft), Some(1), "victim: a guild whose first covenant goes out for good as version 0");
    let sixth = roster::Draft { terms_draft: amanah::Draft { version: 6, ..draft.terms_draft.clone() }, ..draft.clone() };
    s.roster.logs = Some(published(&me, &sixth));
    assert_eq!(version_shown(&s, &sixth), Some(6), "nothing changed: the page still shows the one in force");
    let mut next = sixth.clone();
    next.terms_draft.text_md = "本会约法,改过".into();
    assert_eq!(version_shown(&s, &next), Some(7));
    let words = painted(|ui| publish_tab(ui, &mut s, &me, &mut next.clone()));
    assert!(words.iter().any(|w| *w == fill1(Key::GstudioVersion, "7")), "{words:?}");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut boxed = Vec::new();
    for i in 0..8 {
        s.roster.logs = (i >= 4).then(|| published(&me, &sixth));
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| publish_tab(ui, &mut s, &me, &mut next.clone()));
        boxed = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).filter(|w| w == "7").collect();
    }
    assert_eq!(boxed.len(), 1, "victim: a guild whose record has been read and whose box still stands empty and red");
    s.roster.version_typed = Some(20);
    assert_eq!(version_shown(&s, &next), Some(20), "a number the guild types is the one that goes out");
}

#[test]
fn the_covenant_cannot_be_published_until_the_record_has_been_read() {
    let (_turn, mut s, me, mut draft) = guild_on(0x73, 0);
    let mut pressed = |s: &mut Shell| {
        s.roster.covenant_confirming = false;
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut at = None;
        for i in 0..8 {
            let b = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            let events = match (i, at) {
                (6, Some(p)) => vec![egui::Event::PointerMoved(p), b(p, true)],
                (7, Some(p)) => vec![b(p, false)],
                _ => Vec::new(),
            };
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 2400.0))), events, ..Default::default() };
            let out = ctx.run_ui(raw, |ui| publish_tab(ui, s, &me, &mut draft));
            at = crate::window::faces::texts_of(&out).into_iter().filter(|d| d.text == t(Key::GstudioCovenantPublish)).map(|d| d.rect.center()).last();
        }
        assert!(at.is_some(), "the key is on the page");
        s.roster.covenant_confirming
    };
    assert!(!pressed(&mut s), "victim: a guild whose covenant goes out for good under a number worked out from nothing");
    s.roster.read_says = Some("E_UNREACHABLE".into());
    assert!(!pressed(&mut s), "victim: a guild whose record could not be read, publishing all the same");
    s.roster.read_says = None;
    s.roster.logs = Some(Default::default());
    assert!(pressed(&mut s), "the record read, the key answers");
}

#[test]
fn the_preview_reads_as_the_published_page_even_with_a_quote_half_filled() {
    let (_turn, mut s, me, mut draft) = guild_on(0x72, 2);
    let venue = "0x00000000000000000000000000000000000000aa";
    let hash = format!("0x{}", "ab".repeat(32));
    draft.terms_draft.items = vec![amanah::Item { chain_id: 31337, contract: venue.into(), code_hash: hash.clone(), ..Default::default() }];
    draft.terms_draft.quotes = vec![amanah::Quote { key: amanah::quote_key(31337, venue, None), type_string: "(uint256 rulingWindow,bool autoAccept)".into(), cells: vec![String::new(), "true".into()] }];
    s.scroll.open = true;
    let shown = previewed(&s, &me, &draft);
    let words = painted(|ui| crate::window::desk::covpages::preview(&ui.ctx().clone(), &mut s, "gstudio-scroll", "约法", &shown));
    for w in ["本会约法", t(Key::StudioScrollVenues), t(Key::StudioFieldAutoAccept), t(Key::CommonYes), "—", t(Key::SetEvidence)] {
        assert!(words.iter().any(|x| x.contains(w)), "{w}: {words:?}");
    }
    assert!(!words.iter().any(|x| x.contains('{') || x.contains(&hash) || x.contains("codeHash")), "victim: a guild asked to check machine text before publishing for good: {words:?}");
    let size = s.scroll.size;
    s.scroll.larger();
    assert_eq!(s.scroll.size, size + 1, "the size keys still act");
}

#[test]
fn the_preview_and_the_published_page_list_the_standard_venues_declared() {
    let (_turn, s, me, mut draft) = guild_on(0x73, 2);
    let p = amanah::kinds::presets().iter().find(|p| p.standard && p.on(1).is_some()).expect("a standard on the first chain");
    let hash = p.on(1).expect("its code").0.to_string();
    let venue = "0x00000000000000000000000000000000000000aa";
    draft.terms_draft.items = vec![amanah::Item { chain_id: 1, code_hash: hash.clone(), standard: true, ..Default::default() }, amanah::Item { chain_id: 31337, contract: venue.into(), code_hash: hash.clone(), ..Default::default() }];
    draft.terms_draft.quotes = vec![amanah::Quote::blank(&amanah::quote_key(1, &hash, None), "(uint256 rulingWindow,bool autoAccept)")];
    let kinds: Vec<String> = previewed(&s, &me, &draft).venues.into_iter().map(|(_, k)| k).collect();
    assert_eq!(kinds, [t(Key::StudioItemStandard), t(Key::StudioItemAddress)], "victim: a guild told its covenant names no venue");
    let logs = published(&me, &draft);
    let covenant = roster::covenant_history(&logs, 31337, &me).pop().expect("the version published").covenant;
    let mut again = roster::Draft::default();
    again.adopt_covenant(&covenant);
    let out = super::super::covpages::guild_venue_lines(&s, &again.terms_draft.items);
    assert!(out.iter().any(|(_, k)| k == t(Key::StudioItemStandard)), "the published page reads the same: {out:?}");
}

#[test]
fn a_short_offer_window_is_told_by_the_network_of_each_quote() {
    let (_turn, mut s, _, _) = guild_on(0x74, 1);
    let quote = |chain: u64, secs: &str| amanah::Quote { key: amanah::quote_key(chain, "0x00000000000000000000000000000000000000aa", None), type_string: "(uint256 offerWindow,bool autoAccept)".into(), cells: vec![secs.into(), "true".into()] };
    let said = |secs: u64| fill1(Key::GuildOfferWindowShort, &s.duration_text(secs));
    let (slow, quick) = (said(256 * 12), said(256 * 2));
    let lines = |s: &Shell, q: &[amanah::Quote]| super::super::studio::offer_lines(s, q);
    s.block_interval = Some(galeed_chain::chaintime::Interval { secs: 24, fallback: false });
    assert!(lines(&s, &[quote(11_155_111, "3600")]).is_empty(), "victim: a guild told that an hour on Sepolia is under 1 h 42 min");
    assert!(lines(&s, &[quote(11_155_111, "3000"), quote(10, "400")]).iter().map(|l| (l.contains(&slow), l.contains(&quick))).eq([(true, false), (false, true)]), "{:?}", lines(&s, &[quote(11_155_111, "3000"), quote(10, "400")]));
    assert!(lines(&s, &[quote(84_532, "400")]).is_empty(), "victim: a guild given the first network's time for one not measured yet");
    s.offer_spans = vec![(84_532, 512)];
    assert_eq!(lines(&s, &[quote(84_532, "400"), quote(84_532, "300")]).len(), 1);
    assert!(lines(&s, &[quote(84_532, "600")]).is_empty());
    assert_eq!(s.interval_on(84_532).map(|i| i.secs), Some(24), "the gate that turns away what cannot land in time reads what it read");
}
