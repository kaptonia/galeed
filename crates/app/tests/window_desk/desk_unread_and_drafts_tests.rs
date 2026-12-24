use super::*;
use crate::align::{Have, Shown, Thing};

fn painted(mut paint: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut words = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1800.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui));
        words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    words
}

fn seat(entropy: u8, role: usize) -> (impl Sized, Shell, String) {
    let word = ["judge", "guild"][role];
    let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], word);
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[role];
    s.seat_key = Some(me.clone());
    (turn, s, me)
}

#[test]
fn the_guilds_cases_name_the_member_not_read_and_never_say_there_are_none() {
    let (_turn, mut s, _me) = seat(0x78, 1);
    let who = "0x00000000000000000000000000000000000000b2";
    s.sync_guild();
    s.roster.draft = Some(crate::roster::Draft { judges: vec![crate::roster::Judge { addr: who.into(), ..Default::default() }], ..Default::default() });
    s.roster_kept = s.roster.draft.clone();
    s.quality.profiles = vec![crate::quality::Profile { listed: who.into(), unqueried: 1, says: Some(crate::endpoints::R_NO_NODES.into()), ..Default::default() }];
    let words = painted(|ui| gcases::show(ui, &mut s));
    let named = crate::lang::fill1(Key::GcasesUnread, &gstats::member_name(&s, who));
    assert!(words.iter().any(|w| w.starts_with(&named)), "{words:?}");
    assert!(!words.iter().any(|w| w == t(Key::CasesTableNone)), "victim: a guild told it has no cases when one member was not read: {words:?}");
    s.quality.profiles[0] = crate::quality::Profile { listed: who.into(), ..Default::default() };
    let words = painted(|ui| gcases::show(ui, &mut s));
    assert!(words.iter().any(|w| w == t(Key::CasesTableNone)) && !words.iter().any(|w| w.starts_with(&named)), "all read and none: {words:?}");
}

#[test]
fn a_guild_with_no_roster_published_is_told_so_without_an_error() {
    let (_turn, mut s, me) = seat(0x79, 1);
    let judges = vec![crate::roster::Judge { addr: "0x00000000000000000000000000000000000000b2".into(), ..Default::default() }];
    let w = s.line_first();
    let none = crate::panel::pool_judged(&s.data, &me, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &galeed_roster::Logs::default()).err();
    assert_eq!(none.as_deref(), Some(crate::panel::R_NO_ROSTER));
    crate::panel::keep_pool(&mut s.panel, s.wire.chain_id, &judges, (Ok(Default::default()), Err(crate::panel::R_NO_ROSTER.into())));
    let faults = |s: &mut Shell| {
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| panel::histories_now(ui, s, &me, &judges));
        ctx.data(|d| d.get_temp::<Vec<(String, String, String)>>(egui::Id::new(FAULTS)).map_or(0, |f| f.len()))
    };
    assert_eq!(faults(&mut s), 0, "victim: a new guild whose first visit to its roster page opens with a red error");
    crate::panel::keep_pool(&mut s.panel, s.wire.chain_id, &judges, (Ok(Default::default()), Err(crate::lang::with_detail(galeed_cli::names::R_ROSTER_UNREAD, "x"))));
    assert_eq!(faults(&mut s), 1, "a roster that did not read is still said");
}

#[test]
fn home_names_each_network_missed_until_it_is_made_up() {
    let (_turn, mut s, me) = seat(0x7a, 0);
    let _held = crate::kept::holding();
    s.page = crate::state::Page::Home;
    crate::owed::settle(&s.data, &me, Thing::Amanah.word(), "0xe1", &[(10, Some("x".into()))]).unwrap();
    crate::owed::settle(&s.data, &me, Thing::Doc.word(), "", &[(10, Some("x".into()))]).unwrap();
    let said = crate::lang::fill2(Key::OwedOnChain, &cases::chain_named(&s, 10), &[t(Key::AlignAmanah), t(Key::AlignDoc)].join(t(Key::ListJoin)));
    let words = painted(|ui| banners(ui, &mut s));
    assert!(words.contains(&said), "{said}: {words:?}");
    s.page = crate::state::Page::Wallet;
    assert!(!painted(|ui| banners(ui, &mut s)).contains(&said), "on the home page, not on every page");
    s.page = crate::state::Page::Home;
    crate::owed::settle(&s.data, &me, Thing::Amanah.word(), "", &[(10, None)]).unwrap();
    crate::owed::settle(&s.data, &me, Thing::Doc.word(), "", &[(10, None)]).unwrap();
    assert!(!painted(|ui| banners(ui, &mut s)).iter().any(|w| w.contains(&cases::chain_named(&s, 10))), "a landing that made it up is seen at once");
}

#[test]
fn what_was_not_made_up_is_named_by_network_and_item() {
    let (_turn, s, _me) = seat(0x7b, 0);
    let step = |ok: bool, says: &str| crate::publish::Step { ok, says: says.into(), entry_id: String::new() };
    let row = |chain, thing, have| crate::align::Row { chain, thing, have };
    let done = |shown: Shown, says: &str| crate::work::DeskDone { what: crate::work::DeskWhat::Align, ok: false, says: says.into(), gate: Some(shown.face()), files: Vec::new(), note: None, reread: None };
    let shown = Shown { rows: vec![row(10, Thing::Amanah, Have::Lack(vec!["0xe".into()]))], sent: vec![(1, Thing::Doc, step(true, "")), (10, Thing::Amanah, step(false, galeed_cli::names::R_SINGLE_SOURCE))], ..Shown::default() };
    let (said, more) = not_made_up(&s, &done(shown.clone(), galeed_cli::names::R_SINGLE_SOURCE)).expect("said");
    let place = format!("{} \u{b7} {}", cases::chain_named(&s, 10), t(Thing::Amanah.label()));
    assert!(said.starts_with(&place), "victim: a judge told two of three went and not which one is left: {said}");
    assert_eq!(more, t(Key::OwedMoreNode));
    let other = Shown { sent: vec![(10, Thing::Amanah, step(false, "nodes.none"))], ..shown.clone() };
    assert_eq!(not_made_up(&s, &done(other, "nodes.none")).map(|x| x.1), Some(String::new()));
    let left = Shown { sent: Vec::new(), ..shown };
    assert!(not_made_up(&s, &done(left, crate::align::R_LEFT)).is_some_and(|x| x.0.contains(&place)));
}

#[test]
fn a_draft_is_unsaved_only_when_what_would_be_written_differs() {
    let (_turn, mut s, me) = seat(0x7c, 1);
    let judge = "0x00000000000000000000000000000000000000b2";
    let removal = (crate::complaints::REMOVALS_MEMBER.to_string(), galeed::json::Value::Obj(vec![(judge.to_string(), galeed::json::Value::Obj(vec![]))]));
    let mut hand = crate::roster::Draft { carried: vec![removal], judges: vec![crate::roster::Judge { addr: judge.into(), ..Default::default() }], ..Default::default() };
    let mut kept = hand.clone();
    kept.write(&s.data, &me).expect("kept");
    (s.roster.draft, s.roster_kept) = (Some(hand.clone()), Some(kept.clone()));
    assert_ne!(hand, kept, "the two differ in a member no file ever carries");
    assert!(!s.roster_unsaved(), "victim: a guild whose judge, struck off and put back, leaves the roster unsaved for ever");
    crate::window::desk::roster::built_of_hand(&mut s, &me, &hand);
    let small = s.roster.built.as_ref().map(|b| b.bytes).unwrap();
    hand.judges.push(crate::roster::Judge { addr: "0x00000000000000000000000000000000000000b3".into(), ..Default::default() });
    s.roster.draft = Some(hand.clone());
    assert!(s.roster_unsaved());
    assert!(!crate::roster::publish_open(s.roster.built.as_ref(), None, Some(&hand)), "a check of the draft before is no check of this one");
    crate::window::desk::roster::built_of_hand(&mut s, &me, &hand);
    assert!(s.roster.built.as_ref().is_some_and(|b| b.bytes > small), "victim: a guild shown the size of the roster before the judge was added");
    assert!(crate::roster::publish_open(s.roster.built.as_ref(), None, Some(&hand)));
}

#[test]
fn writing_the_verifiers_into_a_draft_keeps_the_changes_in_hand_and_still_tells_a_change_made_elsewhere() {
    let (_turn, mut s, me) = seat(0x7d, 0);
    let first = crate::amanah::Draft { text_md: "一".into(), ..Default::default() };
    first.write(&s.data, &me).unwrap();
    s.reread_judge_draft();
    s.draft.as_mut().unwrap().text_md = "改到一半".into();
    let row = crate::panel::Sub { addr: "0x00000000000000000000000000000000000000e1".into(), since: 1, released: None, read: Some(crate::panel::Read { said: crate::served::Said::None, names_me: true, at: 1, sourcing: String::new() }), ever_listed: true, on: Vec::new() };
    subscriptions::write_listed(&mut s, &me, &[row], None);
    s.follow_draft_disk();
    assert!(!s.draft_disk_moved, "victim: a judge told the draft was changed elsewhere, whose one way on throws away what was typed");
    assert_eq!(s.draft.as_ref().map(|d| (d.text_md.as_str(), d.verifiers.len())), Some(("改到一半", 1)));
    assert!(s.save_draft_here().is_ok());
    s.draft.as_mut().unwrap().text_md = "又改".into();
    crate::amanah::Draft { text_md: "别处".into(), ..first }.write(&s.data, &me).unwrap();
    crate::kept::forget();
    s.follow_draft_disk();
    assert!(s.draft_disk_moved, "a change really made elsewhere is said");
}

#[test]
fn a_minted_draft_is_called_changed_only_when_its_words_are() {
    let minted = crate::amanah::Draft { version: 3, text_md: "一".into(), ..Default::default() };
    assert!(minted.same_said(&crate::amanah::Draft { version: 4, ..minted.clone() }, &[]), "victim: a judge told the draft was changed after it was cast when nobody touched it");
    assert!(!minted.same_said(&crate::amanah::Draft { text_md: "二".into(), ..minted.clone() }, &[]));
}

#[test]
fn an_engagement_kept_without_its_code_reads_it_from_the_chain_before_the_sheet_opens() {
    let (_turn, mut s, _me) = seat(0x7e, 1);
    let at = "0x00000000000000000000000000000000000000aa";
    let code = format!("0x{}", "AB".repeat(32));
    s.panel.form = crate::panel::EngageForm { venue: at.into(), ..Default::default() };
    panel::code_landed(&mut s, "0x00000000000000000000000000000000000000bb", Ok(Some(code.clone())));
    assert!(!s.panel.confirming, "another venue's code is not this one's");
    panel::code_landed(&mut s, at, Ok(Some(code.clone())));
    assert_eq!((s.panel.confirming, s.panel.form.venue_code_hash.as_str()), (true, code.to_ascii_lowercase().as_str()), "victim: a guild whose own venue can be engaged once and never renewed");
    s.panel.confirming = false;
    panel::code_landed(&mut s, at, Ok(None));
    assert!(!s.panel.confirming);
}

#[test]
fn a_key_change_still_owed_on_a_network_offers_only_to_finish_it() {
    let (_turn, mut s, me) = seat(0x7f, 0);
    let draw = |s: &mut Shell| painted(|ui| modals::rotate_key(&ui.ctx().clone(), s));
    let form = |w: &[String]| w.iter().any(|x| x == t(Key::SettingsRotateFaceHand)) && w.iter().any(|x| x == t(Key::SettingsRotateGo));
    let fresh = draw(&mut s);
    assert!(form(&fresh) && !fresh.iter().any(|x| x == t(Key::RotateFinish)), "{fresh:?}");
    let home = s.account().unwrap();
    crate::moves::keep_carry(&s.data, &home, "0x00000000000000000000000000000000000000a1", &me, &[(10, crate::moves::Carried::Owed("x".into()))]).unwrap();
    crate::kept::forget();
    let owed = draw(&mut s);
    assert!(owed.iter().any(|x| x == t(Key::RotateFinish)) && owed.iter().any(|x| x == t(Key::CfBack)), "{owed:?}");
    assert!(!form(&owed) && !owed.iter().any(|x| x == t(Key::SettingsRotateGo)), "victim: a judge whose last change is still short of a network, asked to pick another key: {owed:?}");
}

#[test]
fn a_key_awaiting_its_successor_works_as_before_and_one_that_was_succeeded_signs_nothing_and_says_so() {
    let (_turn, mut s, me) = seat(0xb7, 1);
    let next = "0x00000000000000000000000000000000000000c3";
    let short = crate::window::desk::rail::short(next);
    let (awaits, retired) = (crate::lang::fill1(Key::TenurePendingTo, &short), crate::lang::fill1(Key::IdRetiredTo, &short));
    let shows = |s: &mut Shell, what: &str| painted(|ui| banners(ui, s)).iter().any(|w| w == what);
    let before = s.grey();
    assert!(!shows(&mut s, &awaits) && before != Some(crate::state::GREY_RETIRED));
    s.awaits = Some((me.clone(), next.into()));
    assert!(shows(&mut s, &awaits) && s.grey() == before, "victim: one who declared a key change and is not told it is still to be taken up");
    s.awaits = Some((next.into(), me.clone()));
    assert!(!shows(&mut s, &crate::lang::fill1(Key::TenurePendingTo, &crate::window::desk::rail::short(&me))), "another key's");
    s.awaits = None;
    let household = crate::account::root_of(&s.data, &me);
    crate::moves::settle_landed(&s.data, &household, &me, next).expect("taken up");
    s.vault = crate::state::KeyTable::read();
    assert_eq!((s.office(), s.grey()), (crate::moves::Office::Retired(next.into()), Some(crate::state::GREY_RETIRED)));
    assert!(shows(&mut s, &retired), "victim: one whose keys all look pressable and answer each with a refusal: {:?}", painted(|ui| banners(ui, &mut s)));
}
