use super::*;
use crate::window::desk_frames::walk::Walk;

fn walk(entropy: u8, role: crate::roles::Role) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, Walk) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], role.as_str());
    crate::desk_port::bench::no_station(&turn);
    crate::lang::set(crate::lang::Lang::Zh);
    let w = Walk::new(role);
    (turn, d, me, w)
}

#[test]
fn a_code_hash_left_empty_is_asked_for_and_not_called_different() {
    let there = Ok(Some("0xabc".to_string()));
    assert_eq!(studio::code_words(Some(&there), " ").map(|(_, s)| s), Some(t(Key::StudioCodeEmpty).to_string()), "victim: one told the chain differs from a cell they had not filled");
    assert_eq!(studio::code_words(Some(&there), "0xABC").map(|(_, s)| s), Some(t(Key::StudioCodeSame).to_string()));
    assert_eq!(studio::code_words(Some(&there), "0xdef").map(|(_, s)| s), Some(t(Key::StudioCodeDiffers).to_string()));
    assert_eq!(studio::code_words(Some(&Ok(None)), "").map(|(_, s)| s), Some(t(Key::StudioCodeNone).to_string()));
}

#[test]
fn the_exit_gates_refusal_says_which_network_and_whether_it_is_set_or_unreached() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let said = |why: &str| refusal_sentence(&Refusal::named(format!("{}:chain=10:{why}", galeed_cli::exit::R_UNREADABLE)));
    let (unset, down) = (said("unset"), said("unreachable"));
    assert!(unset.contains("OP Mainnet") && unset.contains(t(Key::ExitUnreadUnset)), "{unset}");
    assert!(down.contains("OP Mainnet") && down.contains(t(Key::ExitUnreadUnreachable)) && down != unset, "victim: one who set no node and is told only that the chain does not read: {down}");
}

#[test]
fn the_restored_banner_names_the_key_beside_it() {
    let _turn = crate::desk_port::bench::turn();
    for l in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
        crate::lang::set(l);
        let said = crate::state::Writer::Machine(crate::pen::RESTORED_ELSEWHERE.to_string()).sentence();
        assert!(said.contains(t(Key::SetTakeWriter)), "victim: one told to press a key the page does not have: {said}");
    }
    crate::lang::set(crate::lang::Lang::Zh);
}

#[test]
fn a_page_entered_over_another_starts_at_its_top_once() {
    let (_turn, _d, _me, mut w) = walk(0xa1, crate::roles::Role::Judge);
    w.go(crate::state::Page::Cases);
    w.idle(2);
    let nav = |w: &mut Walk| w.p.nav_mark();
    let (key, _) = nav(&mut w);
    w.p.scroll_to(300.0);
    w.p.shell().desk.push(crate::desk_nav::Frame::DispatchDraft("x".into()));
    w.idle(1);
    let (pushed, at) = nav(&mut w);
    assert!(pushed != key && at == 0.0, "victim: one who opens the next page and lands in its middle: {key} {pushed} {at}");
    w.idle(3);
    assert_eq!(nav(&mut w).0, pushed, "entered once, not at every frame");
}

#[test]
fn no_table_heads_a_column_it_has_no_cell_for_and_no_long_id_is_drawn_without_its_copy_key() {
    for (seat, entropy) in [(crate::roles::Role::Judge, 0xa2), (crate::roles::Role::Guild, 0xa3), (crate::roles::Role::Verifier, 0xa4)] {
        let (_turn, d, me, mut w) = walk(entropy, seat);
        if seat == crate::roles::Role::Guild {
            let judges = vec![crate::roster::Judge { addr: me.clone(), ..Default::default() }];
            crate::roster::Draft { judges, ..Default::default() }.write(&d, &me).expect("a draft");
            w.p.shell().desk.sync_guild();
        }
        use crate::state::Page as P;
        for page in [P::Home, P::Cases, P::Verdicts, P::Ledger, P::Studio, P::Guild, P::Tools, P::Wallet, P::Alerts, P::Review, P::Stats, P::Tasks, P::Pass, P::Report, P::Subs] {
            w.go(page);
            w.idle(2);
        }
        assert_eq!(galeed_ui::own::table::uneven(&w.ctx), Vec::<String>::new(), "{seat:?}: victim: a guild reading a lamp under the wrong head");
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
    let bare: Vec<String> = std::fs::read_dir(dir).expect("the sources").flatten().filter(|e| e.file_name().to_string_lossy().starts_with("desk_")).filter(|e| std::fs::read_to_string(e.path()).unwrap_or_default().lines().any(|l| l.contains("galeed_ui::kv::kv(") || l.trim_start().starts_with("kv::kv("))).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(bare, Vec::<String>::new(), "victim: a guild that must copy a hash by dragging over it");
}

#[test]
fn a_dispatch_dropped_on_its_own_page_is_taken_in_and_writing_a_report_opens_where_it_is_written() {
    let (_turn, _d, _me, mut w) = walk(0xa5, crate::roles::Role::Verifier);
    let s = &mut w.p.shell().desk;
    s.go(crate::state::Page::Report);
    s.desk.report_tab = 1;
    s.push(crate::desk_nav::Frame::Procedure("0xab".into()));
    s.go(crate::state::Page::Home);
    s.write_report();
    assert_eq!((s.page, s.desk.report_tab, s.nav.top(crate::state::Page::Report).cloned()), (crate::state::Page::Report, 0, None), "victim: one who presses to write a report and lands on the procedure read last");
}

#[test]
fn the_pass_card_lists_what_is_signed() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let what = crate::work::DeskJob::PassIssue { note: "0x1".into(), from: 1, to: 1_790_000_000, order: " A-17 ".into(), second: Some((1, 2, "B-9".into())), dir: Some("/tmp/passes".into()), zone: crate::clock::Zone::Utc, out: Vec::new() };
    let note = crate::inbox::Note { hash: "0x1".into(), bytes: Vec::new(), judge: "0x00000000000000000000000000000000000000a1".into(), verifier: String::new(), protocol: String::new(), case: galeed::json::Value::Null, issued: 0, deadline: 0, scope_md: String::new(), audit: None, abandoned: false, current: None };
    let rows = desk::pass_rows(&what, &note);
    let of = |k: Key| rows.iter().find(|(x, _)| x == t(k)).map(|(_, v)| v.as_str());
    assert_eq!((of(Key::DeskPassOrder), of(Key::DeskPassOrder2), of(Key::DeskPassDir)), (Some("A-17"), Some("B-9"), Some("/tmp/passes")), "victim: one who signs a pass with a number they cannot see: {rows:?}");
}

#[test]
fn a_join_sheet_opens_empty_and_an_archive_sheet_opens_with_no_folder() {
    let (_turn, _d, _me, mut w) = walk(0xa6, crate::roles::Role::Judge);
    w.go(crate::state::Page::Guild);
    let s = &mut w.p.shell().desk;
    (s.guild_pointer, s.guild_says) = ("galeed:guild:1:0xaa".into(), Some("x".into()));
    w.idle(2);
    w.press(t(Key::GuildJoin), 0);
    let s = &w.p.shell().desk;
    assert_eq!((s.guild_join, s.guild_pointer.as_str(), s.guild_says.as_deref()), (Some(0), "", None), "victim: one whose second guild's pointer is pasted onto the first's");
}

#[test]
fn a_guild_with_no_roster_out_or_a_retired_one_is_said_so_wherever_it_is_read() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let said = |x: &str| refusal_sentence(&Refusal::named(x.to_string()));
    assert_eq!(said(galeed_roster::Refusal::NoDocument.name()), t(Key::GuildNoRoster), "victim: a guild told to correct what is named, with nothing named");
    assert_eq!(said(galeed_roster::Refusal::Retired.name()), t(Key::GuildRetired));
    for x in [galeed_roster::Refusal::NoDocument.name(), galeed_roster::Refusal::Retired.name()] {
        assert!(crate::desk_fault::STATES.contains(&x), "{x}: a state of the guild, not something done wrong");
    }
}

#[test]
fn the_silence_sheet_repeats_the_kept_number_only_once_another_is_typed() {
    let (_turn, d, me, mut w) = walk(0xa7, crate::roles::Role::Guild);
    w.go(crate::state::Page::Alerts);
    w.p.shell().desk.silence.editing = true;
    w.idle(3);
    let kept = crate::silence::options(&d, &me).expect("the kept rule").days.to_string();
    assert_eq!(w.all(&kept).len(), 1, "{:?}", w.painted());
    w.p.shell().desk.silence.days = "20".into();
    w.idle(3);
    assert_eq!((w.all(&kept).len(), w.all("20").len()), (1, 1), "{:?}", w.painted());
}

fn filed(id: &str) -> crate::complaints::Complaint {
    let (d, g) = (std::env::temp_dir().join(format!("galeed-t209-complaint-{}", std::process::id())), "0x00000000000000000000000000000000000000a9");
    crate::complaints::receive(&d, g, g, id.as_bytes(), 1, false, None).expect("taken in");
    crate::complaints::book(&d, g).expect("a book").pop().expect("a row")
}

#[test]
fn a_complaints_blocks_are_filled_once_from_its_case_and_what_is_typed_stays() {
    let (_turn, _d, _me, mut w) = walk(0xa8, crate::roles::Role::Guild);
    let s = &mut w.p.shell().desk;
    let one = filed("one");
    let two = filed("two");
    complaints::fill_blocks(s, &one, None, 1);
    s.complaints.from = "12".into();
    for _ in 0..3 {
        complaints::fill_blocks(s, &one, None, 1);
    }
    assert_eq!(s.complaints.from, "12", "victim: a guild whose typed block is wiped while the case is not read");
    let row = |block: Option<u64>| crate::gcases::Row { member: String::new(), item: crate::watch::Item { chain_id: 1, ..Default::default() }, seat: crate::watch::Seat { block, ..Default::default() }, start: None, track: crate::gcases::Track::Personal };
    complaints::fill_blocks(s, &one, Some(&row(Some(40))), 1);
    assert_eq!(s.complaints.from, "12", "read later, it does not replace what was typed");
    complaints::fill_blocks(s, &two, None, 1);
    assert_eq!((s.complaints.from.as_str(), s.complaints.to.as_str()), ("", ""), "another complaint does not begin with the last one's blocks");
    complaints::fill_blocks(s, &two, Some(&row(Some(40))), 1);
    assert_eq!(s.complaints.from, "40", "from the block its case was opened at");
}

#[test]
fn a_pack_with_its_sealed_copy_alone_is_told_apart_from_one_with_its_open_copy() {
    let dir = std::env::temp_dir().join(format!("galeed-only-sealed-{}", std::process::id()));
    let sealed = dir.join(crate::verdict::SEALED_DIR);
    std::fs::create_dir_all(&sealed).unwrap();
    std::fs::write(sealed.join(format!("a{}", crate::reports::CIPHER_SUFFIX)), b"x").unwrap();
    assert!(crate::verdict::only_sealed(&dir).is_some(), "victim: a judge handed the path of an open copy that is not there");
    std::fs::write(dir.join(crate::verdict::MANIFEST_FILE), b"{}").unwrap();
    assert!(crate::verdict::only_sealed(&dir).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_seat_report_writes_its_day_and_its_labels_in_words() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let label = crate::quality::key::UNAUDITED;
    let b = crate::quality::Board { labels: vec![(label.to_string(), 2)], ..Default::default() };
    let said = crate::seatreport::compose("0x00000000000000000000000000000000000000a1", 1_790_000_000, &b, "x");
    assert!(!said.contains("1790000000") && said.contains("2026-09-21"), "victim: members sent a report dated by a count of seconds: {said}");
    assert!(said.contains(&format!("{} 2", t(Key::of_board_label(label).expect("a word")))) && !said.contains(&format!("{label} 2")), "{said}");
}

#[test]
fn the_three_ways_to_settle_a_complaint_each_show_a_ring_before_one_is_chosen_and_a_press_chooses_it() {
    let (_turn, d, me, mut w) = walk(0xa9, crate::roles::Role::Guild);
    let s = &mut w.p.shell().desk;
    crate::complaints::receive(&d, &me, &me, b"one", 1, false, None).expect("taken in");
    s.complaints.open = crate::complaints::book(&d, &me).expect("a book").pop().map(|c| c.id);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut at = 0.0;
    let mut draw = |s: &mut crate::state::Shell, events: Vec<egui::Event>| {
        at += 0.1;
        let input = egui::RawInput { time: Some(at), events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1600.0))), ..Default::default() };
        let (mut rings, mut dots) = (Vec::new(), 0);
        for c in ctx.run_ui(input, |ui| complaints::complaints_tab(ui, s, &me)).shapes {
            if let egui::Shape::Circle(x) = c.shape {
                match x.fill == egui::Color32::TRANSPARENT {
                    true if (x.radius - 8.25).abs() < 0.01 => rings.push(x.center),
                    false if x.radius < 5.0 => dots += 1,
                    _ => {}
                }
            }
        }
        (rings, dots)
    };
    let _ = draw(s, Vec::new());
    let (rings, dots) = draw(s, Vec::new());
    assert_eq!((rings.len(), dots), (crate::complaints::DISPOSITIONS.len(), 0), "victim: a guild that sees three plain words and does not know to press one");
    let press = |pressed| egui::Event::PointerButton { pos: rings[1], button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
    let _ = draw(s, vec![egui::Event::PointerMoved(rings[1]), press(true)]);
    let _ = draw(s, vec![press(false)]);
    assert_eq!(s.complaints.disposition, crate::complaints::DISPOSITIONS[1]);
    assert_eq!(draw(s, Vec::new()).1, 1, "the one chosen has its dot");
}
