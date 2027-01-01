use super::*;

fn frame(ctx: &egui::Context, s: &mut Shell) -> egui::FullOutput {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| show(&ui.ctx().clone(), s))
}

fn words(out: &egui::FullOutput) -> Vec<String> {
    crate::window::faces::texts_of(out).into_iter().map(|d| d.text).collect()
}

#[test]
fn the_key_change_sheet_stays_and_says_its_step_until_the_move_lands() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[5u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.modal = Some(Modal::RotateKey);
    let steps = crate::work::Steps::default();
    s.rotate_steps = Some(steps.clone());
    s.worker.hold_for_test(crate::desk_task::Kind::Signed);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    for at in 0..crate::publish::ROTATE_STEPS.len() {
        steps.at(at as u8);
        let mut out = frame(&ctx, &mut s);
        for _ in 0..6 {
            if words(&out).iter().any(|x| x == t(crate::publish::ROTATE_STEPS[at])) {
                break;
            }
            out = frame(&ctx, &mut s);
        }
        assert!(s.modal.is_some(), "the sheet stays while the move runs");
        let w = words(&out);
        assert!(w.iter().any(|x| x == t(crate::publish::ROTATE_STEPS[at])), "step {at} is said: {w:?}");
    }
    steps.end(crate::moves::Ended::Moved);
    s.worker = crate::work::Worker::default();
    let _ = frame(&ctx, &mut s);
    assert!(s.modal.is_none() && s.rotate_steps.is_none(), "landed, the sheet closes");
}

#[test]
fn the_key_change_sheet_opens_on_no_step_left_by_an_earlier_one() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[8u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.rotate_steps = Some(crate::work::Steps::default());
    crate::window::desk::settings::rotate_key(&mut s);
    assert!(s.rotate_steps.is_none(), "开单即清");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let _ = frame(&ctx, &mut s);
    assert_eq!(s.modal, Some(Modal::RotateKey), "单子不一闪即关");
}

#[test]
fn the_three_seats_change_keys_on_one_sheet() {
    for (seat, word, says) in [(crate::roles::Role::Judge, Key::IdSeatAuthor, Key::SettingsRotateSaysJudge), (crate::roles::Role::Guild, Key::IdSeatGrantee, Key::SettingsRotateSaysGuild), (crate::roles::Role::Verifier, Key::IdSeatVerifier, Key::SettingsRotateSaysVerifier)] {
        let name = match seat {
            crate::roles::Role::Judge => "judge",
            crate::roles::Role::Guild => "guild",
            crate::roles::Role::Verifier => "verifier",
        };
        let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x39u8; 16], name);
        crate::lang::set(crate::lang::Lang::Zh);
        let mut w = crate::window::desk_frames::walk::Walk::new(seat);
        crate::window::desk::settings::rotate_key(&mut w.p.shell().desk);
        w.idle(4);
        assert_eq!(w.p.shell().desk.modal, Some(Modal::RotateKey), "{name}:从设置打开的是换钥单");
        assert!(w.shows(&crate::lang::fill1(Key::SettingsRotateTitleOf, t(word))) && w.shows(t(says)), "{name}:单的标题与这一席的话:{:?}", w.painted());
        assert!(w.shows(t(Key::SettingsRotateFaceHand)) && w.shows(t(Key::SettingsRotateFaceTake)), "{name}:两面");
        if seat == crate::roles::Role::Guild {
            close(&mut w.p.shell().desk);
            w.p.shell().desk.go(crate::state::Page::Guild);
            w.p.stand();
            w.p.shell().desk.roster.section = crate::window::desk::roster::SECTION_STATUS;
            w.idle(4);
            assert!(!w.shows(t(Key::TenureSucceed)), "行会状态里不再有更换行会地址");
        }
    }
}

#[test]
fn the_sheet_offers_to_finish_an_earlier_change_on_every_seat_and_only_for_the_key_in_office() {
    for (at, seat) in [(0usize, crate::roles::Role::Judge), (1, crate::roles::Role::Guild), (2, crate::roles::Role::Verifier)] {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x3au8 + at as u8; 16], crate::state::SEATS[at]);
        crate::lang::set(crate::lang::Lang::Zh);
        let mut w = crate::window::desk_frames::walk::Walk::new(seat);
        let account = w.p.shell().desk.account().expect("an account");
        let owed = |to: &str| crate::moves::keep_carry(&d, &account, "0x00000000000000000000000000000000000000a1", to, &[(10, crate::moves::Carried::Owed("net".into())), (1, crate::moves::Carried::Landed)]).expect("kept");
        let row = |w: &crate::window::desk_frames::walk::Walk| w.shows(t(Key::RotateLeft)) && w.shows(&crate::own::chains_said(&[10])) && w.shows(t(Key::RotateFinish));
        crate::window::desk::settings::rotate_key(&mut w.p.shell().desk);
        w.idle(4);
        assert!(!w.shows(t(Key::RotateLeft)), "{at}: nothing owed, nothing offered");
        owed("0x00000000000000000000000000000000000000b2");
        w.idle(2);
        assert!(!w.shows(t(Key::RotateLeft)), "{at}: owed to a key that is not in office");
        owed(&me);
        w.idle(4);
        assert!(row(&w), "victim: seat {at} opens the card and reads nothing of the network left behind: {:?}", w.painted());
        w.press(t(Key::RotateFinish), 0);
        w.idle(1);
        let desk = &mut w.p.shell().desk;
        assert!(desk.rotate_steps.is_some() || desk.refusal.is_some(), "seat {at}: the key does something: {:?}", desk.refusal);
    }
}

#[test]
fn a_verifier_key_change_ticks_its_three_steps_on_the_sheet() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "verifier");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me);
    s.modal = Some(Modal::RotateKey);
    let steps = crate::work::Steps::default();
    s.rotate_steps = Some(steps.clone());
    s.worker.hold_for_test(crate::desk_task::Kind::Desk);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    assert_eq!(crate::publish::VERIFIER_STEPS.len(), 3);
    for at in 0..crate::publish::VERIFIER_STEPS.len() {
        steps.at(at as u8);
        let mut out = frame(&ctx, &mut s);
        for _ in 0..6 {
            if words(&out).iter().any(|x| x == t(crate::publish::VERIFIER_STEPS[at])) {
                break;
            }
            out = frame(&ctx, &mut s);
        }
        assert!(s.modal.is_some(), "the sheet stays while the move runs");
        let w = words(&out);
        assert!(w.iter().any(|x| x == t(crate::publish::VERIFIER_STEPS[at])), "step {at} is said: {w:?}");
        assert!(!w.iter().any(|x| x == t(crate::publish::ROTATE_STEPS[4])), "a verifier's sheet names no judge document: {w:?}");
    }
    steps.end(crate::moves::Ended::Moved);
    s.worker = crate::work::Worker::default();
    let _ = frame(&ctx, &mut s);
    assert!(s.modal.is_none() && s.rotate_steps.is_none(), "landed, the sheet closes");
}

#[test]
fn an_old_keys_row_names_its_chain_and_an_unread_one_is_said_unread_without_keys() {
    let _turn = crate::desk_port::bench::turn();
    let mut s = Shell::new(std::env::temp_dir().join(format!("gd-r2858-sweep-{}", std::process::id())));
    let of = |k: &str| crate::moves::Former { household: String::new(), from: k.to_string(), to: String::new(), pay_to: "0x00000000000000000000000000000000000000b2".into() };
    let (a, b) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000a2");
    let due = |k: &str, chain: u64, held: Result<u128, String>| crate::moves::Due { of: of(k), chain, held };
    s.sweeps = vec![due(a, 1, Ok(1_500_000_000_000_000_000)), due(a, 8453, Ok(7_000_000_000_000_000)), due(b, 1, Err("chain-read".into())), due(b, 8453, Err("chain-read".into()))];
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
        egui::CentralPanel::default().show_inside(ui, |ui| sweep_rows(ui, &mut s));
    });
    let mut said = Vec::new();
    for c in &out.shapes {
        if let egui::Shape::Text(x) = &c.shape {
            said.push(x.galley.text().to_string());
        }
    }
    let on = |c: u64| crate::own::chain_word(&s.data, "", c);
    let has = |w: &str| said.iter().any(|x| x.contains(w));
    assert!(has(&format!("{} · {}", on(1), crate::window::common::eth_held(1_500_000_000_000_000_000))), "{said:?}");
    assert!(has(&format!("{} · {}", on(8453), crate::window::common::eth_held(7_000_000_000_000_000))), "{said:?}");
    assert!(has(&format!("{}{}{} · {}", on(1), t(Key::ListJoin), on(8453), t(Key::SaidChainNone))), "one line names every chain that did not read: {said:?}");
    assert_eq!(s.sweep_to.len(), 2, "each chain keeps its own payee; an unread one has none to fill");
}

#[test]
fn the_key_change_sheet_holds_its_english_rows_and_keys_inside_the_card() {
    for seat in [0usize, 1, 2] {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x57 + seat as u8; 16], crate::state::SEATS[seat]);
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[seat];
        s.seat_key = Some(me);
        s.modal = Some(Modal::RotateKey);
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        crate::lang::set(crate::lang::Lang::En);
        let mut out = frame(&ctx, &mut s);
        for _ in 0..12 {
            out = frame(&ctx, &mut s);
        }
        let whole: Vec<String> = [Key::SettingsRotateNeedKey, Key::SettingsRotateOtherMachine, Key::SettingsRotateAfter].iter().map(|k| crate::lang::t(*k).to_string()).collect();
        let import = crate::lang::t(Key::MoveRequestImport).to_string();
        crate::lang::set(crate::lang::Lang::Zh);
        let card = galeed_ui::probe::sheets(&ctx).into_iter().last().map(|x| x.card).expect("the sheet is drawn");
        let texts = crate::window::faces::texts_of(&out);
        let over: Vec<(String, f32)> = texts.iter().filter(|x| x.rect.right() > card.right() + 0.5).map(|x| (x.text.clone(), x.rect.right())).collect();
        assert!(over.is_empty(), "{}: nothing runs past the card's right edge {}: {over:?}", crate::state::SEATS[seat], card.right());
        let said: Vec<String> = texts.iter().map(|x| x.text.replace('\n', " ")).collect();
        for w in &whole {
            assert!(said.contains(w), "{}: '{w}' is drawn whole: {said:?}", crate::state::SEATS[seat]);
        }
        assert!(!said.iter().any(|x| x.ends_with('…') && *x != import), "{}: no word on the sheet is cut short: {said:?}", crate::state::SEATS[seat]);
        if seat == 0 {
            let ctx = egui::Context::default();
            let _ = galeed_ui::skin::dress(&ctx);
            let mut out = frame(&ctx, &mut s);
            for _ in 0..12 {
                out = frame(&ctx, &mut s);
            }
            let zh_card = galeed_ui::probe::sheets(&ctx).into_iter().last().map(|x| x.card).expect("the sheet is drawn");
            let said: Vec<String> = crate::window::faces::texts_of(&out).into_iter().map(|x| x.text).collect();
            assert!(said.contains(&crate::lang::t(Key::SettingsRotateNeedKey).to_string()) && !said.iter().any(|x| x.ends_with('…') && *x != crate::lang::t(Key::MoveRequestImport)), "中文照旧整句:{said:?}");
            assert!(zh_card.width() <= card.width() + 0.5, "中文不比英文宽:{} 对 {}", zh_card.width(), card.width());
        }
    }
}

#[test]
fn the_taking_up_face_of_the_key_change_sheet_keeps_cancel_apart_from_its_three_keys() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5b; 16], crate::state::SEATS[1]);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    s.modal = Some(Modal::RotateKey);
    s.rotate_face = 1;
    for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
        crate::lang::set(lang);
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut out = frame(&ctx, &mut s);
        for _ in 0..14 {
            out = frame(&ctx, &mut s);
        }
        let texts = crate::window::faces::texts_of(&out);
        assert!([Key::CfBack, Key::MoveCertificateImport, Key::MoveRequestExport, Key::MoveAccede].iter().all(|k| texts.iter().any(|x| x.text == crate::lang::t(*k))), "the taking-up face with its four keys: {:?}", texts.iter().map(|x| &x.text).collect::<Vec<_>>());
        assert!(crate::window::desk_frames::rules::leaving_keys_stand_apart_at_the_left(&ctx, &out), "the rule reads this sheet");
    }
    crate::lang::set(crate::lang::Lang::Zh);
}

const TO: &str = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d";
const OLD: &str = "0x00000000000000000000000000000000000000a1";

fn moved(seat: usize, after: &str) -> crate::work::Done {
    use crate::work::{DeskDone, DeskWhat, Done, Outcome, SignedKind};
    let said = |s: String| galeed::json::read_open(s.as_bytes()).unwrap_or_else(|| panic!("{s}"));
    let step = crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() };
    let signed = |what, doc, hash| Done::Ok(Outcome::Signed { what, step, anchors: Vec::new(), doc, hash, reread: None, followed: Vec::new() });
    let face = format!(r#""holder":"{OLD}","landed":true,"ok":true,"to":"{TO}""#);
    match seat {
        0 => signed(SignedKind::RotateKey, galeed::json::canonical(&said(format!(r#"{{"after":{{{after}"retired":true}},{face}}}"#))).unwrap(), TO.to_string()),
        1 => signed(SignedKind::Succeed, Vec::new(), crate::roster::sent_line(&crate::roster::Sent { face: said(format!(r#"{{"after":{{"republish":["galeed.roster/1"],{after}"retired":true}},{face}}}"#)), calls: None })),
        _ => Done::Ok(Outcome::Desk(DeskDone { what: DeskWhat::Migrate, ok: true, says: TO.into(), gate: Some(said(format!(r#"{{{after}"move":{{{face}}}}}"#))), files: Vec::new(), note: None, reread: None })),
    }
}

fn changing(seat: usize, entropy: u8) -> (impl Sized, crate::window::desk_frames::walk::Walk, crate::work::Steps, crate::desk_task::Kind) {
    use crate::roles::Role;
    let (turn, _d, _me) = crate::desk_port::bench::vault(&[entropy; 16], crate::state::SEATS[seat]);
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new([Role::Judge, Role::Guild, Role::Verifier][seat]);
    crate::window::desk::settings::rotate_key(&mut w.p.shell().desk);
    let steps = crate::work::Steps::default();
    let kind = if seat == 2 { crate::desk_task::Kind::Desk } else { crate::desk_task::Kind::Signed };
    let d = &mut w.p.shell().desk;
    d.rotate_steps = Some(steps.clone());
    started(d);
    d.worker.hold_for_test(kind);
    steps.at(if seat == 2 { 2 } else { 4 });
    w.idle(6);
    (turn, w, steps, kind)
}

fn started(_: &mut Shell) {}

#[test]
fn a_key_change_that_landed_closes_its_sheet_though_another_read_failed_while_it_ran() {
    for seat in 0..3 {
        let (_turn, mut w, steps, kind) = changing(seat, 0x71 + seat as u8);
        let d = &mut w.p.shell().desk;
        d.fail(crate::actions::Refusal::named("E_UNREACHABLE".into()));
        d.worker.land_for_test(kind, &steps, moved(seat, ""));
        w.idle(12);
        let d = &w.p.shell().desk;
        assert_eq!((d.modal.clone(), d.rotate_failed.clone()), (None, None), "{}: victim: a judge told the change failed when all of it landed", crate::state::SEATS[seat]);
    }
}

#[test]
fn a_key_change_with_one_step_left_closes_and_says_which_step_and_where_to_finish_it() {
    let not = |k: &str| format!(r#""{k}":{{"ok":false,"says":"E_RECEIPT"}},"#);
    for (i, (seat, left, says)) in [
        (0, not("republished"), Key::RefusalRotateDocNotRepublished),
        (0, not("bound"), Key::RefusalRotateNotBound),
        (0, not("status"), Key::RefusalRotateStatusNotCarried),
        (1, not("republished"), Key::RefusalRotateGuildNotRepublished),
        (2, not("again"), Key::RefusalRotateListNotRepublished),
    ]
    .into_iter()
    .enumerate()
    {
        let (_turn, mut w, steps, kind) = changing(seat, 0x81 + i as u8);
        w.p.shell().desk.worker.land_for_test(kind, &steps, moved(seat, &left));
        w.idle(12);
        assert_eq!(w.p.shell().desk.modal, None, "{says:?}: the key changed, the sheet cannot be pressed again");
        let painted = w.painted().concat().replace(['\n', ' '], "");
        assert!(painted.contains(&t(says).replace(' ', "")), "{says:?}: {painted}");
    }
}

#[test]
fn a_key_change_that_stopped_keeps_its_sheet_and_its_own_reason_though_something_else_went_well() {
    let (_turn, mut w, steps, kind) = changing(0, 0x91);
    steps.at(3);
    let why = crate::actions::Refusal::named(crate::tenure::R_CYCLE.into());
    w.p.shell().desk.worker.land_for_test(kind, &steps, crate::work::Done::Refused(why.clone()));
    w.p.shell().desk.refusal = None;
    w.idle(12);
    let d = &w.p.shell().desk;
    assert_eq!((d.modal.clone(), d.rotate_failed.clone()), (Some(Modal::RotateKey), Some((3, crate::window::desk::refusal_sentence(&why)))), "the step and the reason are this change's own");
}

#[test]
fn the_keys_offered_leave_out_one_that_has_retired() {
    let (_turn, mut w, _steps, _kind) = changing(0, 0x92);
    let d = &mut w.p.shell().desk;
    d.rotate_steps = None;
    d.worker = crate::work::Worker::default();
    let me = d.key().unwrap().to_string();
    let v = d.vault.as_mut().expect("the vault");
    let own = v.identities.iter().find(|i| i.address == me).cloned().expect("this seat's");
    for (address, retired) in [(OLD, true), (TO, false)] {
        v.identities.push(galeed_cli::vault_own::Ident { address: address.into(), current: address.into(), label: address.into(), retired, current_retired: retired, primary: false, ..own.clone() });
    }
    assert_eq!(others(d, &me), [TO.to_string()], "victim: a judge offered the key just retired as the new one");
}

#[test]
fn the_key_change_sheet_says_what_goes_out_on_each_chain_before_the_press() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5cu8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    crate::window::desk::settings::rotate_key(&mut s);
    let next = "0x00000000000000000000000000000000000000c3";
    s.rotate_to = next.into();
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let said = |s: &mut Shell, cost: Option<Result<Vec<crate::keycost::OnChain>, String>>| {
        for _ in 0..4 {
            s.rotate_cost = Some(((next.to_string(), crate::keycost::Taker::Held), cost.clone()));
            let _ = frame(&ctx, s);
        }
        words(&frame(&ctx, s))
    };
    let has = |w: &[String], want: &str| w.iter().any(|x| x.contains(want));
    let reading = said(&mut s, None);
    assert!(has(&reading, t(Key::RotateSends)) && has(&reading, t(Key::PeekReading)), "{reading:?}");
    let row = |chain, sends, fee, old_short, new_short| crate::keycost::OnChain { chain, sends, fee, old_short, new_short };
    let past = |s: &mut Shell, short: u128, ago: u64, length: usize| {
        s.rotate_cost = Some(((next.to_string(), crate::keycost::Taker::Held), Some(Ok(vec![row(1, 6, Ok(5), 0, short)]))));
        s.rotate_cost_at = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(ago)).map(|at| (at, 0));
        cost_past(s, length)
    };
    assert_eq!([past(&mut s, 7, 21, 0), past(&mut s, 7, 1, 0), past(&mut s, 0, 21, 0), past(&mut s, 0, 1, 1)], [true, false, false, true], "victim: one who has sent what was missing and is still told it is missing");
    s.rotate_cost_at = None;
    let rows = vec![row(1, 6, Ok(1_200_000_000_000_000), 0, 0), row(10, 4, Ok(20_000_000_000_000), 0, 20_000_000_000_000), row(8453, 0, Err("net".into()), 0, 0)];
    let told = said(&mut s, Some(Ok(rows)));
    assert!(has(&told, "6 笔") && has(&told, "4 笔") && has(&told, "0.0012"), "victim: a judge on several chains who learns what the change costs from the balance afterwards: {told:?}");
    assert!(has(&told, "新钥还差"), "victim: one whose new key is empty on an added chain: {told:?}");
    assert!(has(&told, t(Key::RotateFeeUnread)), "a chain that was not read says so: {told:?}");
}
