use super::*;
use crate::publish::{guild_miss, GuildMiss};
use galeed::json::Value;
use galeed_cli::codes::Reason;
use galeed_cli::names as n;

fn face(reason: Reason, more: Vec<(&str, Value)>) -> Value {
    galeed_cli::cmd::refused(reason, more)
}

#[test]
fn each_refusal_of_a_guild_read_has_its_own_words_and_only_the_pointer_ones_say_check_the_pointer() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let p = ("pointer", Value::Str("galeed:guild:1:0x01".into()));
    let s = |x: &str| Value::Str(x.into());
    let cases = [
        (face(Reason::RosterUnresolved, vec![p.clone()]), GuildMiss::Pointer),
        (face(Reason::RosterUnresolved, vec![(n::K_ERROR, s(galeed_roster::PointerResult::E_POINTER_CHAIN)), p.clone()]), GuildMiss::Pointer),
        (face(Reason::RosterUnresolved, vec![(n::K_ERROR, s(galeed_roster::PointerResult::E_POINTER)), p.clone()]), GuildMiss::Pointer),
        (face(Reason::RosterUnresolved, vec![(n::K_ERROR, s("E_NO_DOCUMENT")), p.clone()]), GuildMiss::NoRoster),
        (face(Reason::RosterUnresolved, vec![(n::K_ERROR, s("E_RETIRED")), p.clone()]), GuildMiss::Other),
        (face(Reason::RosterUnresolved, vec![(n::K_ERROR, s("E_CHAIN_MISMATCH")), p.clone()]), GuildMiss::Other),
        (face(Reason::NoCovenant, vec![p.clone()]), GuildMiss::NoCovenant),
        (face(Reason::NoCovenant, vec![(n::K_TOKEN, s("E_GUILDAMANAH_CHAIN_MISMATCH")), p.clone()]), GuildMiss::Other),
        (face(Reason::Read, vec![(n::K_ERROR, s("REGISTRY_LOG_UNREADABLE"))]), GuildMiss::Other),
    ];
    for (f, want) in &cases {
        assert_eq!(guild_miss(f), *want, "{}", galeed::json::canonical_text(f));
    }
    assert_eq!(miss_unread(GuildMiss::Pointer, "x").words(), (t(Key::GuildUnread).to_string(), t(Key::GuildUnreadNext)));
    assert_eq!(miss_unread(GuildMiss::NoRoster, "x").words(), (t(Key::GuildNoRoster).to_string(), t(Key::GuildReadAfterPublish)), "下一步句照实情:等发布,不叫改所填");
    assert_eq!(miss_unread(GuildMiss::NoCovenant, "x").words(), (t(Key::GuildNoCovenant).to_string(), t(Key::GuildReadAfterPublish)));
    assert_ne!(t(Key::GuildReadAfterPublish), t(Key::FaultNextInput));
    let other = miss_unread(GuildMiss::Other, "roster-unresolved:error=E_RETIRED").words();
    assert!(other.0 != t(Key::GuildUnread) && other.1.is_empty(), "其余各用自己的读败句:{other:?}");
    assert!(!t(Key::GuildNoRoster).is_empty() && !t(Key::GuildNoCovenant).is_empty());
    crate::lang::set(crate::lang::Lang::En);
    assert!(!t(Key::GuildNoRoster).is_empty() && t(Key::GuildNoRoster) != t(Key::GuildNoCovenant), "两语都写");
}

#[test]
fn the_read_refuses_the_pointer_shape_and_its_chain_before_any_node_and_by_type() {
    let net = galeed_cli::net::Net::of_rows(&[galeed_cli::net::Row { chain: 1, nodes: vec!["http://127.0.0.1:9/".to_string()], start: None }]).unwrap();
    let eps = net.endpoints(&[1]).unwrap();
    let shape = galeed_cli::v4::read_guild_logs(&net, &eps, 1, "0x00000000000000000000000000000000000000aa", "not a pointer", 0).err().expect("refused");
    assert_eq!(guild_miss(&shape), GuildMiss::Pointer);
    let other = galeed_cli::v4::read_guild_logs(&net, &eps, 1, "0x00000000000000000000000000000000000000aa", "galeed:guild:10:0x00000000000000000000000000000000000000bb", 0).err().expect("refused");
    assert_eq!(guild_miss(&other), GuildMiss::Pointer, "{}", galeed::json::canonical_text(&other));
}

#[test]
fn the_read_key_reads_busy_then_done_then_failed_and_goes_back_when_the_pointer_changes() {
    use crate::window::desk::keys::Long;
    assert_eq!(read_state(true, false, false), Long::Busy(None), "读着");
    assert_eq!(read_state(true, true, true), Long::Busy(None), "读着优先");
    assert_eq!(read_state(false, true, false), Long::Done, "读成");
    assert_eq!(read_state(false, false, true), Long::Failed, "读败");
    assert_eq!(read_state(false, false, false), Long::Idle, "格里改过:读数对不上这一格即回读取");
}

#[test]
fn a_pressed_read_lands_its_key_as_done_or_failed() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x51u8; 16], galeed::literals::SEAT_JUDGE);
    let mut s = Shell::new(d);
    s.seat_key = Some(me);
    s.reader.inline = false;
    struct Pressed;
    impl crate::work::Window for Pressed {
        fn wake(&self) {}
        fn claim_press(&self) -> Option<crate::work::KeyId> {
            Some(crate::work::KeyId(7))
        }
        fn handle(&self) -> crate::work::Handle {
            std::sync::Arc::new(crate::work::NoWindow)
        }
    }
    for (fail, want) in [(false, true), (true, false)] {
        s.read_landed.clear();
        crate::desk_action::read(&mut s, Some(&Pressed), true, crate::desk_task::Read::GuildFigures, move || Box::new(move |s: &mut Shell| s.read_outcome = Some(!fail)));
        for _ in 0..2000 {
            s.settle_reads();
            if !s.reading_now(crate::desk_task::Read::GuildFigures) && !s.read_landed.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(s.read_landed, vec![(crate::work::KeyId(7), want)], "读败 {fail}");
    }
}

#[test]
fn the_guild_page_shows_the_card_read_and_the_text_this_seat_signed() {
    let pointer = "galeed:guild:1:0x00000000000000000000000000000000000000a1";
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x52u8; 16], galeed::literals::SEAT_JUDGE);
    let mut s = Shell::new(d);
    s.seat_key = Some(me);
    assert!(card_read(&s, pointer).is_none(), "还没读");
    s.guilds_now.push((pointer.to_string(), Err("cases.chain-unread".into())));
    assert!(matches!(card_read(&s, pointer), Some(Err(_))), "读败");
    let body = Value::Obj(vec![(crate::amanah::member::TEXT_MD.to_string(), Value::Str("认下的那一版".into()))]);
    let mine = crate::amanah::Version { entry_id: "e1".into(), seq: 1, version: 1, text_sha256: String::new(), track: pointer.into(), body };
    let newer = crate::amanah::Version { entry_id: "e2".into(), body: Value::Obj(vec![(crate::amanah::member::TEXT_MD.to_string(), Value::Str("行会后来的版".into()))]), ..mine.clone() };
    let m = Membership { pointer: pointer.into(), my_version: 1, my_sha256: String::new(), entry_id: "e1".into() };
    assert_eq!(text_kept(Some(&m), &[mine, newer]).as_deref(), Some("认下的那一版"), "正文取入会时认下的那一版");
    assert_eq!(text_kept(None, &[]), None);
}

#[test]
fn a_quote_whose_type_was_not_read_keeps_its_byte_count_and_says_so() {
    let venue = "0x00000000000000000000000000000000000000c1";
    let key = format!("1:{venue}");
    assert_eq!(crate::window::desk::covpages::quote_venue(&key), Some((1, venue.to_string())));
    assert_eq!(crate::window::desk::covpages::quote_venue("1:not-an-address"), None);
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x53u8; 16], galeed::literals::SEAT_JUDGE);
    let mut s = Shell::new(d);
    assert!(crate::window::desk::covpages::type_read(&s, &key).is_none(), "读着");
    s.quote_types.push(((1, venue.to_string()), Err("venue.unread".into())));
    assert!(matches!(crate::window::desk::covpages::type_read(&s, &key), Some(Err(_))), "类型读不到");
    crate::lang::set(crate::lang::Lang::Zh);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let rows = vec![(key.clone(), Some(vec![0u8; 64]))];
    let mut texts = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| {
            let _ = crate::window::desk::covpages::quote_list(ui, &s, &rows, "e1");
        });
        texts.clear();
        fn walk(sh: &egui::Shape, t: &mut Vec<String>) {
            match sh {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, t)),
                egui::Shape::Text(x) => t.push(x.galley.text().to_string()),
                _ => {}
            }
        }
        for c in &out.shapes {
            walk(&c.shape, &mut texts);
        }
    }
    assert!(texts.iter().any(|x| x.contains(t(Key::StudioQuoteNoType)) && x.contains("64")), "那一行写读不到并留字节数:{texts:?}");
}

#[test]
fn a_note_line_stands_in_the_middle_of_its_cell_at_the_row_title_size() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::En);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = (egui::Rect::NOTHING, egui::Rect::NOTHING, 0.0f32);
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| {
            let before = ui.cursor().min.y;
            crate::window::desk::note_row(ui, "a note under the card");
            let after = ui.min_rect().bottom();
            got.0 = egui::Rect::from_min_max(egui::pos2(0.0, before), egui::pos2(800.0, after));
        });
        fn walk(sh: &egui::Shape, t: &mut Option<(egui::Rect, f32)>) {
            match sh {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, t)),
                egui::Shape::Text(x) if x.galley.text() == "a note under the card" => *t = Some((x.galley.rect.translate(x.pos.to_vec2()), x.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size))),
                _ => {}
            }
        }
        let mut t = None;
        for c in &out.shapes {
            walk(&c.shape, &mut t);
        }
        if let Some((r, size)) = t {
            got.1 = r;
            got.2 = size;
        }
    }
    let (cell, text, size) = got;
    assert!((cell.center().y - text.center().y).abs() < 1.0, "上下居中:{cell:?} {text:?}");
    assert!(cell.height() >= crate::window::desk::NOTE_LEAST - 0.5, "一格的高:{cell:?}");
    assert_eq!(size, galeed_ui::tokens::Type::Body.font().size, "字号同行标题(15)");
}
