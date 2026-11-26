use super::*;
use crate::window::desk_frames::walk::Walk;

#[test]
fn an_inner_page_is_the_whole_page_and_back_returns_to_its_tab() {
    crate::lang::set(crate::lang::Lang::Zh);
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x3c; 16], "guild");
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    let judge = format!("0x{}", "7a".repeat(20));
    w.p.shell().desk.roster.draft = Some(roster::Draft { judges: vec![roster::Judge { addr: judge.clone(), since: String::new(), carried: Vec::new() }], ..roster::Draft::default() });
    w.p.shell().desk.roster_kept = w.p.shell().desk.roster.draft.clone();
    w.idle(3);
    let tabs = [t(Key::RosterSectionHistory), t(Key::RosterSectionEngage), t(Key::RosterSectionStatus)];
    let book = crate::amanah::kinds::presets()[0].panel_on(galeed_cli::chain::first().id).expect("预置的账簿").to_string();
    let pages = [
        (0, crate::desk_nav::Frame::RosterMember(roster::written_address(&judge)), "判官内页"),
        (SECTION_HISTORY, crate::desk_nav::Frame::RosterVersion("0".into()), "历史名录一版"),
        (SECTION_ENGAGE, crate::desk_nav::Frame::Engaged(book), "已承接场所"),
        (0, crate::desk_nav::Frame::CardEdit, "名片编辑"),
        (0, crate::desk_nav::Frame::MemberCovenant(format!("{judge}~0x{}", "ab".repeat(32))), "成员约法"),
    ];
    for (section, frame, name) in pages {
        w.p.shell().desk.roster.section = section;
        w.idle(3);
        assert!(tabs.iter().all(|x| w.shows(x)), "{name}:进内页之前页签行在:{:?}", w.painted());
        w.p.shell().desk.push(frame);
        w.idle(4);
        assert!(tabs.iter().all(|x| !w.shows(x)), "{name}:内页整页,不带页签:{:?}", w.painted());
        w.p.shell().desk.back();
        w.idle(4);
        assert!(tabs.iter().all(|x| w.shows(x)), "{name}:返回后页签行在:{:?}", w.painted());
        assert_eq!(w.p.shell().desk.roster.section, section, "{name}:停在原页签");
    }
    w.go(crate::state::Page::Tools);
    let label = |i: usize| crate::window::desk::member(Key::of_said(crate::window::desk::tools::GUILD_SECTIONS[i]));
    let tool_tabs = [label(1), label(4)];
    for (at, frame, name) in [(crate::window::desk::tools::CARD_AT, crate::desk_nav::Frame::CardEdit, "工具页名片编辑"), (crate::window::desk::tools::REFERRAL_AT, crate::desk_nav::Frame::Referral("none".into()), "推介内页")] {
        w.p.shell().desk.tools_at = at;
        w.idle(3);
        assert!(tool_tabs.iter().all(|x| w.shows(x)), "{name}:进内页之前页签行在:{:?}", w.painted());
        w.p.shell().desk.push(frame);
        w.idle(4);
        assert!(tool_tabs.iter().all(|x| !w.shows(x)), "{name}:内页整页,不带页签:{:?}", w.painted());
        w.p.shell().desk.back();
        w.idle(4);
        assert!(tool_tabs.iter().all(|x| w.shows(x)), "{name}:返回后页签行在:{:?}", w.painted());
        assert_eq!(w.p.shell().desk.tools_at, at, "{name}:停在原页签");
    }
}

#[test]
fn the_guild_cards_editor_is_on_a_card_with_its_count_inside() {
    crate::lang::set(crate::lang::Lang::Zh);
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x3d; 16], "guild");
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    w.p.shell().desk.roster_kept = w.p.shell().desk.roster.draft.clone();
    let card = crate::amanah::Card { name: "某行会".into(), home: String::new(), note_md: "说明文字".into() };
    w.p.shell().desk.roster.card_draft = Some(card.clone());
    w.p.shell().desk.roster.card_saved = Some(card);
    w.p.shell().desk.push(crate::desk_nav::Frame::CardEdit);
    w.idle(4);
    let count = fill1(Key::StudioTextChars, "4");
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 2400.0))), ..Default::default() };
    let out = w.p.frame(&w.ctx.clone(), raw);
    let (mut texts, mut grounds) = (Vec::new(), Vec::new());
    fn walk(s: &egui::Shape, texts: &mut Vec<(String, egui::Rect)>, grounds: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, texts, grounds)),
            egui::Shape::Text(t) => texts.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Rect(r) if r.corner_radius.nw > 0 && r.rect.height() > 150.0 && r.rect.height() < 900.0 => grounds.push(r.rect),
            _ => {}
        }
    }
    for c in &out.shapes {
        walk(&c.shape, &mut texts, &mut grounds);
    }
    let at = texts.iter().find(|(x, _)| *x == count).map(|(_, r)| *r).unwrap_or_else(|| panic!("字数一行:{:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
    assert!(grounds.iter().any(|g| g.contains_rect(at) && g.bottom() - at.bottom() < 40.0), "字数在编辑器那张卡里、分隔线下:{at:?} {grounds:?}");
}

#[test]
fn a_roster_checks_issued_moment_is_written_as_the_page_writes_moments() {
    let s = Shell::new(std::env::temp_dir().join(format!("gd-r2221-issued-{}", std::process::id())));
    let issued = galeed::json::Value::Int(1_790_000_000);
    let said = verify_value(&s, galeed_roster::key::ISSUED, &issued).expect("said");
    assert_eq!(said, s.time_text(1_790_000_000));
    assert_ne!(said, "1790000000");
    assert_eq!(verify_value(&s, galeed_roster::key::ISSUED, &galeed::json::Value::Str("1790000000".into())), Some(said));
}
