use crate::lang::{fill1, t, Key, Lang};
use crate::roles::Role;
use crate::state::{Page, Shell};
use crate::window::desk_frames::walk::Walk;

const RAW: [&str; 7] = ["eth_", "LOG_INDEX", "NO_ADDRESS", "BEHIND", "TIMEOUT", "{", "code"];

fn refused(who: &[(&str, &str)]) -> galeed::json::Value {
    let unread = who.iter().map(|(at, said)| (at.to_string(), said.to_string())).collect();
    galeed_scan::scan::ScanError::NotBorne { chain_id: 1, what: "logs", reading: "unavailable".into(), who: Vec::new(), unread }.face()
}

fn two_nodes_and_an_index(index: &str) -> [(&'static str, String); 3] {
    ["rpc-1", "rpc-2"].map(|n| (n, "chain 1 eth_getLogs NO_ADDRESS".to_string())).into_iter().chain([("http://127.0.0.1:52809", format!("http://127.0.0.1:52809 LOG_INDEX {index}"))]).collect::<Vec<_>>().try_into().expect("three")
}

fn audit_said(index: &str) -> String {
    let row = |node: &str| galeed_cli::net::Row { chain: 1, nodes: vec![node.to_string()], start: None };
    let net = galeed_cli::net::Net::of_rows(&[row("http://127.0.0.1:52678"), row("http://localhost:52678")]).ok().expect("a net");
    let who = two_nodes_and_an_index(index);
    crate::publish::says_of(&crate::audit::named_by(&net, refused(&who.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>())))
}

fn judge(seed: u8) -> (crate::desk_port::bench::Turn, std::path::PathBuf) {
    let (turn, d, _) = crate::desk_port::bench::vault(&[seed; 16], "judge");
    crate::desk_port::bench::no_station(&turn);
    (turn, d)
}

#[test]
fn what_a_node_said_is_a_sentence_on_every_page_and_its_own_words_only_in_the_details() {
    let _turn = judge(0xa1);
    for lang in [Lang::Zh, Lang::En] {
        crate::lang::set(lang);
        let mut w = Walk::new(Role::Judge);
        crate::lang::set(lang);
        for (index, own) in [("eth_blockNumber BEHIND 26387064", Key::ChainIndexBehind), (r#"eth_getLogs {"code":-32603,"message":"internal error"}"#, Key::NetSaidRefused), (r#"eth_getLogs {"code":-32005,"message":"slow down"}"#, Key::NetSaidLimited)] {
            let why = audit_said(index);
            let desk = crate::window::desk::ledger::audit_words(&why);
            let who = two_nodes_and_an_index(index);
            let face = refused(&who.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>());
            let family = crate::scanx::nodes_named(crate::fault::Fault::known(crate::fault::Known::Unreachable, galeed::json::canonical_text(&face))).human().to_string();
            for said in [&desk, &family] {
                assert!(said.contains(t(Key::ChainNoAddress)) && said.contains(t(own)), "victim: a judge whose log index is down, not told to look at it: {said}");
                assert!(!RAW.iter().any(|r| said.contains(r)), "victim: a judge who reads a protocol word: {said}");
                assert_eq!(said.matches(t(Key::ChainNoAddress)).count(), 1, "one sentence for the nodes that were not asked: {said}");
            }
            let raw = crate::deskcore::refusal_details(&crate::actions::Refusal::named(why.clone()));
            assert!(raw.contains("NO_ADDRESS") && raw.contains("LOG_INDEX"), "the words themselves stay in the details: {raw}");
            for page in [Page::Ledger, Page::Alerts] {
                w.p.shell().desk.audit.says = Some(why.clone());
                w.go(page);
                let shown = w.painted().join("\n");
                assert!(!RAW[..5].iter().any(|r| shown.contains(r)), "{page:?} {lang:?}: {shown}");
            }
            assert!(w.painted().iter().any(|x| x.contains(t(Key::ChainNoAddress))), "{lang:?}: {:?}", w.painted());
        }
    }
    crate::lang::set(Lang::Zh);
}

#[test]
fn every_form_a_node_fails_in_has_a_sentence_and_a_value_it_answered_stays_a_value() {
    use crate::desk_chainx::Known;
    for (words, want) in [
        ("TIMEOUT http //n 5000ms", Known::Timeout),
        ("chain 1 eth_call OVERSIZE http //n 9", Known::Overlong),
        ("NOT_JSON", Known::NotJson),
        ("NOT_AN_ANSWER http //n", Known::Shape),
        ("CLOSED http //n", Known::Closed),
        ("HTTP_502 http //n", Known::Status),
        ("NO_RECEIPT http //n 16", Known::ReceiptNotKept),
        ("OTHER_CHAIN http //n 10 1", Known::OtherChain),
        ("net.connect \u{b7} n  refused", Known::Connect),
        ("net.certificate \u{b7} n  expired", Known::Certificate),
        ("n LOG_INDEX eth_getLogs NOT_LOGS", Known::Node(crate::fault::Known::NodeRefused)),
        ("", Known::Unreadable),
    ] {
        assert_eq!(Known::of_words(words), want, "{words}");
    }
    for value in ["null", "true", "0xaa", "ab12", "[2]", "[0] 9f00aa", "17"] {
        assert!(Known::answers(value), "{value}");
    }
    for words in ["NOT_JSON", "TIMEOUT http //n 5000ms", "internal error", "[2] not hex", ""] {
        assert!(!Known::answers(words), "{words}");
    }
}

#[test]
fn a_reading_not_taken_is_said_as_a_reading_and_only_a_reminder_not_sent_as_a_send() {
    let _turn = judge(0xa2);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    let desk = &mut w.p.shell().desk;
    desk.cases_read = true;
    desk.chain_says = Some(crate::publish::SINGLE_SOURCE.to_string());
    desk.remind(crate::deskcore::now());
    assert!(desk.send_failed.is_empty() && desk.notify_status.contains(crate::publish::SINGLE_SOURCE), "what the door answers keeps both: {:?}", desk.notify_status);
    w.go(Page::Alerts);
    let line = fill1(Key::SetReadFailedNow, t(Key::CasesSingleSource));
    assert!(w.shows(&line) && w.shows(t(Key::FaultNextSingleSource)), "victim: a judge with one node down, not told what was not read: {:?}", w.painted());
    assert!(!w.shows(t(Key::AlertsNone)), "and told at the same time that nothing needs attention");
    assert!(!w.painted().iter().any(|x| x.contains(t(Key::AlertsStatusError))), "victim: a judge told a send failed who sent nothing: {:?}", w.painted());
    let desk = &mut w.p.shell().desk;
    desk.chain_says = None;
    desk.bg.last_remind = crate::deskcore::now();
    desk.send_failed = vec!["no-notifier".into()];
    w.idle(1);
    let said = w.p.shell().desk.toast.text.clone();
    assert!(said.starts_with(t(Key::AlertsStatusError)), "a reminder that did not go out is still said: {said}");
}

#[test]
fn whenever_the_rail_says_the_sync_failed_the_notices_page_says_what_was_not_read() {
    let _turn = judge(0xa3);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    w.go(Page::Alerts);
    let desk = &mut w.p.shell().desk;
    desk.chain_says = None;
    desk.net_failed.clear();
    desk.duty_extra.says.clear();
    w.idle(2);
    assert!(w.shows(t(Key::AlertsNone)) && !w.shows(t(Key::NavReadFailed)), "{:?}", w.painted());
    let why = crate::actions::Refusal::named(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), crate::publish::SINGLE_SOURCE));
    w.p.shell().desk.net_down(Some(crate::desk_task::Read::GuildFollow), why.clone());
    w.idle(3);
    assert!(w.shows(t(Key::NavReadFailed)), "{:?}", w.painted());
    let line = fill1(Key::SetReadFailedNow, &crate::deskcore::refusal_sentence(&why));
    assert!(w.shows(&line) && !w.shows(t(Key::AlertsNone)), "victim: one who sees red and finds every page green: {:?}", w.painted());
}

#[test]
fn a_check_that_did_not_finish_is_not_called_intact() {
    let _turn = judge(0xa4);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    w.genesis();
    w.go(Page::Ledger);
    w.press(t(Key::PageAudit), 0);
    w.p.shell().desk.audit.says = Some(audit_said("eth_blockNumber BEHIND 9"));
    w.idle(4);
    assert!(w.shows(t(Key::LedgerHealthFailed)) && !w.shows(t(Key::LedgerHealthOk)), "victim: a judge told the ledger is intact beside a check that did not finish: {:?}", w.painted());
    w.p.shell().desk.audit.says = None;
    w.idle(4);
    assert!(w.shows(t(Key::LedgerHealthOk)), "{:?}", w.painted());
}

#[test]
fn a_judges_figures_over_cases_read_in_part_say_so_and_are_read_again_once_the_cases_are() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0xa7; 16], "judge");
    crate::lang::set(Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    s.guild_root_tab = 1;
    let acct = s.account().expect("an account");
    let found = |unqueried: usize| (1u64, Ok((crate::publish::Found { now: crate::chaintime::ChainNow::at(100), seats: Vec::new(), caps: Vec::new(), rows: Vec::new(), unqueried, unread: Vec::new(), not_ours: 0 }, 1u64, crate::blocktime::Known::default())));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let words = |s: &mut Shell| {
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let _ = ctx.run_ui(raw(), |ui| crate::window::desk::guild::show(ui, s));
        crate::window::faces::texts_of(&ctx.run_ui(raw(), |ui| crate::window::desk::guild::show(ui, s))).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    for (missed, short) in [(1, true), (0, false)] {
        crate::deskcore::cases::land_each(&mut s, Ok(vec![found(missed)]));
        assert!(s.figures.of(&acct).is_none(), "figures over part of the cases do not outlive the next reading");
        let unread = crate::gstats::short_of(&s, &me);
        crate::gstats::land_judge(&mut s, acct.clone(), Ok(Vec::new()), unread, Default::default());
        let shown = words(&mut s);
        assert_eq!(shown.iter().any(|x| x == t(Key::ReadShort)), short, "victim: one who weighs a guild by a count that came up short unsaid: {shown:?}");
    }
    let down = || (1u64, Err((crate::publish::CHAIN_UNREAD.to_string(), 1usize)));
    for (now, short) in [(vec![found(1)], true), (vec![found(0)], false), (vec![down()], true), (vec![found(0)], false)] {
        crate::gstats::land_judge(&mut s, acct.clone(), Ok(Vec::new()), Vec::new(), Default::default());
        crate::deskcore::cases::land_each(&mut s, Ok(now));
        assert!(s.figures.of(&acct).is_some(), "figures read in full are kept");
        let shown = words(&mut s);
        assert_eq!(shown.iter().any(|x| x == t(Key::ReadShort)), short, "victim: a judge whose window read everything once, then lost the chain, and who sees the old sums unmarked: {shown:?}");
    }
}

#[test]
fn a_withdrawal_that_had_landed_before_is_named_as_that_one_in_the_window_and_on_the_command_line() {
    let _turn = judge(0xa8);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    let step = || crate::publish::Step { ok: true, says: format!("0x{}", "ab".repeat(32)), entry_id: String::new() };
    for (doc, before) in [(br#"{"earlier":true}"#.to_vec(), true), (Vec::new(), false)] {
        let done = crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::Withdraw, step: step(), anchors: Vec::new(), doc: doc.clone(), hash: String::new(), reread: None, followed: Vec::new() });
        assert_eq!(crate::cli_app::face(&done).get(galeed_cli::names::K_EARLIER), before.then_some(&galeed::json::Value::Bool(true)));
        let desk = &mut w.p.shell().desk;
        desk.signed(crate::work::SignedKind::Withdraw, step(), Vec::new(), doc, String::new());
        assert_eq!(desk.toast.text == t(Key::EthSentBefore), before, "victim: a judge told the money is out when nothing was sent: {}", desk.toast.text);
    }
}

#[test]
fn an_address_and_a_password_typed_into_a_sheet_are_seen_whole() {
    use galeed_ui::tokens::{INPUT_H, SHEET_WIDE};
    let _turn = judge(0xa9);
    for lang in [Lang::Zh, Lang::En] {
        crate::lang::set(lang);
        let mut w = Walk::new(Role::Judge);
        crate::lang::set(lang);
        w.genesis();
        let open = |w: &mut Walk, section: &str, key: Key| {
            crate::window::desk::settings::go(&mut w.p.shell().desk, crate::window::desk::settings::named(section).expect("the page"));
            w.p.stand();
            w.idle(6);
            w.press(t(key), 0);
            w.idle(20);
        };
        open(&mut w, "network", Key::ChainAddNetwork);
        for label in [Key::SetRegistry, Key::SetBook] {
            let at = *w.all(t(label)).last().unwrap_or_else(|| panic!("{:?}", w.painted()));
            let (_, cell) = w.painted_rects().into_iter().filter(|(x, r)| x.len() == 42 && x.starts_with("0x") && r.min.y > at.max.y).min_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y)).unwrap_or_else(|| panic!("{:?}", w.painted()));
            assert!(cell.min.y < at.max.y + INPUT_H && cell.min.x < at.min.x + 20.0 && cell.max.x < at.min.x + SHEET_WIDE - 100.0, "victim: one who cannot check the address of the contract this home will write to: {label:?} at {at:?}, its cell {cell:?}");
        }
        let mut w = Walk::new(Role::Judge);
        crate::lang::set(lang);
        open(&mut w, "data", Key::BackupExportTitle);
        let at = *w.all(t(Key::BackupPasswordPlain)).first().unwrap_or_else(|| panic!("{:?}", w.painted()));
        w.click_at(egui::pos2(at.min.x + 40.0, at.max.y + 8.0 + INPUT_H / 2.0), "the password");
        w.frame(vec![egui::Event::Text("Correct-Horse-9-Battery".into())]);
        w.idle(6);
        let meter = *w.all(t(Key::StrengthStrong)).first().unwrap_or_else(|| panic!("{:?}", w.painted()));
        assert!(meter.min.y > at.max.y + INPUT_H, "victim: one who typed a password and sees only its first half: the field from {at:?}, the meter at {meter:?}");
    }
    crate::lang::set(Lang::Zh);
}

#[test]
fn the_messages_fill_what_the_window_has_left_and_the_page_does_not_scroll() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0xab; 16], "judge");
    crate::desk_port::bench::no_station(&_turn);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    w.screen = egui::vec2(1180.0, 760.0);
    w.genesis();
    w.go(Page::Cases);
    let seat = crate::watch::Seat { case_id: format!("0x{:064x}", 0xca5eu64), at: format!("0x{}", "44".repeat(20)), judge: me.to_ascii_lowercase(), state_name: "Seated".into(), block: Some(100), ..Default::default() };
    let key = crate::verdict::Pick::of(&seat, None).key();
    w.p.shell().desk.seats = vec![seat];
    crate::window::desk::cases::open_case(&mut w.p.shell().desk, 0);
    w.idle(10);
    let tab = |k: Key| crate::window::desk::store::tab_at(k);
    let wheel = |w: &mut Walk, dy: f32| {
        for _ in 0..12 {
            w.frame(vec![egui::Event::PointerMoved(egui::pos2(700.0, 120.0)), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE }]);
        }
        w.idle(10);
    };
    let card = egui::Id::new(("galeed-case-chat", key.as_str())).with("card");
    let read = |text: String| galeed::json::read_open(text.as_bytes()).expect("json");
    let letters = |n: usize| {
        let one = |i: usize| format!(r#"{{"at":{},"from":{{"address":"0xb1","former":false,"me":false,"role":"buyer"}},"id":"{i:02x}","kind":"text","seq":{},"text":"line {i}","unread":false}}"#, 1_700_000_000 + i, i + 1);
        read(format!(r#"{{"line":"all","messages":[{}]}}"#, (0..n).map(one).collect::<Vec<_>>().join(",")))
    };
    let lines = || read(r#"{"lines":[{"line":"all","readThrough":99,"role":"group","unread":0}],"members":[],"muted":false,"receiving":true}"#.to_string());
    let mut heights = Vec::new();
    for (state, n) in [("before it is set up", None), ("nothing said yet", Some(0)), ("a few letters", Some(3)), ("more than a window of them", Some(60))] {
        if n.is_some() {
            crate::casepost::write_settings(&d, |p| { (p.set_up, p.on) = (true, true); Ok(()) }).expect("receiving on");
        }
        let stand = |w: &mut Walk| {
            let s = &mut w.p.shell().desk;
            s.post.set = None;
            if let Some(n) = n {
                let generation = crate::window::desk::chat::stamp(s);
                s.post.shown = Some(crate::casepost::Shown0 { key: key.clone(), line: "all".into(), generation, lines: Some(lines()), list: Some(letters(n)), said: None });
            }
        };
        w.p.shell().desk.post.set_tab(&key, tab(Key::CaseTabOverview));
        w.idle(10);
        wheel(&mut w, -400.0);
        let came_scrolled = w.p.nav_mark().1;
        assert!(came_scrolled > 0.0, "{state}: the other part of the case is longer than the window");
        w.p.shell().desk.post.set_tab(&key, tab(Key::MsgTab));
        stand(&mut w);
        w.idle(10);
        for dy in [0.0, -400.0, -400.0] {
            stand(&mut w);
            if dy != 0.0 {
                wheel(&mut w, dy);
            }
            let at = w.ctx.read_response(card).expect("the card is drawn").rect;
            assert_eq!(w.p.nav_mark().1, 0.0, "{state}: victim: a judge whose page runs on under the messages as they are scrolled, the case's name gone off the top");
            assert!((at.bottom() - (760.0 - galeed_ui::tokens::PAGE_PAD)).abs() < 1.0, "{state}: {at:?}");
            heights.push(at.height());
        }
        if n == Some(60) {
            assert!(w.shows("line 59"));
        }
    }
    assert!(heights.iter().all(|h| (h - heights[0]).abs() < 1.0), "the same in every state: {heights:?}");
}

#[test]
fn a_key_is_ticked_only_when_what_it_did_went_through() {
    use crate::align::{Have, Row, Shown, Thing};
    let _turn = judge(0xa9);
    crate::lang::set(Lang::Zh);
    let mut w = Walk::new(Role::Judge);
    for (have, ok) in [(Have::Lack(vec!["0xe".into()]), false), (Have::In, true)] {
        let shown = Shown { rows: vec![Row { chain: 10, thing: Thing::Amanah, have }], ..Shown::default() };
        let says = if ok { String::new() } else { crate::lang::with_detail(crate::align::R_LEFT, "1") };
        let done = crate::work::DeskDone { what: crate::work::DeskWhat::Align, ok, says, gate: Some(shown.face()), files: Vec::new(), note: None, reread: None };
        let key = crate::work::KeyId(7 + u64::from(ok));
        w.p.shell().desk.worker.land_keyed_for_test(key, crate::work::Done::Ok(crate::work::Outcome::Desk(done)));
        w.idle(1);
        let landed: Vec<bool> = w.p.shell().desk.landed_keys.iter().filter(|(k, _, _)| *k == key).map(|(_, went, _)| *went).collect();
        assert_eq!(landed, [ok], "victim: one who looks at the key alone and takes a network still missing it for sent");
    }
}

#[test]
fn a_check_that_found_nobody_ready_says_how_many_in_both_languages_and_only_once_it_was_made() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0xaa; 16], "guild");
    let judge = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
    let _ = ctx.run_ui(raw(), |ui| crate::window::desk::alerts::show(ui, &mut s));
    s.roster.draft = Some(crate::roster::Draft { judges: vec![crate::roster::Judge { addr: judge.into(), since: String::new(), carried: Vec::new() }], ..crate::roster::Draft::default() });
    let names = crate::panel::pool_names(&s.roster.draft.clone().unwrap().judges);
    let row = galeed_cli::v4::SeatRow { listed: judge.into(), final_addr: judge.into(), why: Some(galeed_cli::names::EXCLUDE_UNANCHORED) };
    let seats = galeed_cli::v4::Seats { members: Vec::new(), rows: vec![row], excluded: Vec::new(), roots: Vec::new(), missed: false };
    for (judged, lang) in [(false, Lang::Zh), (false, Lang::En), (true, Lang::Zh), (true, Lang::En)] {
        crate::lang::set(lang);
        s.panel.seats = if judged { vec![(names.clone(), s.wire.chain_id, Ok(seats.clone()))] } else { Vec::new() };
        s.duty = crate::duty::rows(&s, None, 0);
        let shown: Vec<String> = crate::window::faces::texts_of(&ctx.run_ui(raw(), |ui| crate::window::desk::alerts::show(ui, &mut s))).into_iter().map(|d| d.text).collect();
        assert_eq!(shown.iter().any(|x| x == t(Key::DutyItemPoolCheck)), judged, "{lang:?}: the line is there once the members were checked, whatever the language: {shown:?}");
        assert_eq!(shown.contains(&fill1(Key::DutyActPoolCheck, "0")), judged, "{lang:?}: victim: a guild told a check failed and not what it found: {shown:?}");
    }
    crate::lang::set(Lang::Zh);
}

#[test]
fn a_guilds_home_never_counts_a_member_that_was_not_read_as_having_no_cases() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0xad; 16], "guild");
    crate::lang::set(Lang::Zh);
    let member = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    s.sync_guild();
    s.roster.draft = Some(crate::roster::Draft { judges: vec![crate::roster::Judge { addr: member.into(), since: String::new(), carried: Vec::new() }], ..crate::roster::Draft::default() });
    let acct = s.account().expect("an account");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let words = |s: &mut Shell| {
        let raw = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let _ = ctx.run_ui(raw(), |ui| crate::window::desk::ghome::show(ui, s));
        crate::window::faces::texts_of(&ctx.run_ui(raw(), |ui| crate::window::desk::ghome::show(ui, s))).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    for (unread, says, short) in [(Vec::new(), None, false), (vec![member.to_string()], None, true), (Vec::new(), None, false), (Vec::new(), Some(crate::publish::CHAIN_UNREAD.to_string()), true)] {
        s.figures = crate::gstats::Desk { of: acct.clone(), facts: Some(Vec::new()), says, period: 0, unread };
        let shown = words(&mut s);
        assert_eq!(shown.iter().filter(|x| *x == t(Key::ReadShort)).count(), if short { 3 } else { 0 }, "the month and the member's two numbers: victim: a guild told a member ruled nothing when its cases were not read: {shown:?}");
    }
    s.figures = crate::gstats::Desk { of: acct.clone(), facts: Some(Vec::new()), says: None, period: 0, unread: Vec::new() };
    for unqueried in [0usize, 1] {
        s.quality.profiles = vec![crate::quality::Profile { listed: member.into(), now: Some(100), unqueried, ..Default::default() }];
        let shown = words(&mut s);
        let none = shown.iter().any(|x| x == t(Key::GhomeSilenceNone));
        assert_eq!((none, shown.iter().filter(|x| *x == t(Key::ReadShort)).count()), (unqueried == 0, unqueried), "victim: a guild told nobody has gone silent when a member's cases were not read: {shown:?}");
    }
}
