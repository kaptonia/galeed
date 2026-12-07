use super::*;

#[test]
fn the_roster_pages_card_editor_keeps_its_cells_by_the_page_save_key() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[5u8; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    let guild = w.p.shell().desk.account().expect("the guild's account");
    let card = crate::amanah::Card { name: "名单页改的名".into(), home: "https://guild.example".into(), note_md: "说明".into() };
    {
        let s = &mut w.p.shell().desk;
        s.roster.draft = Some(crate::roster::Draft::default());
        s.roster_kept = s.roster.draft.clone();
        s.roster.section = 0;
        s.push(crate::desk_nav::Frame::CardEdit);
        s.roster.card_draft = Some(card.clone());
        s.roster.card_saved = Some(card.clone());
    }
    w.idle(3);
    assert!(w.shows(t(Key::ReadNetSave)), "名片页的保存键在卡下:{:?}", w.painted());
    w.press(t(Key::ReadNetSave), 0);
    assert_eq!(crate::roster::card_kept(&d, &guild).expect("reads").map(|c| c.name), None, "未改不亮,按了也不落盘");
    w.p.shell().desk.roster.card_saved = None;
    w.idle(2);
    w.press(t(Key::ReadNetSave), 0);
    assert_eq!(crate::roster::card_kept(&d, &guild).expect("reads").map(|c| c.name), Some("名单页改的名".to_string()), "改了按卡下的保存即存在本机");
}

#[test]
fn neither_seats_tools_page_has_a_card_tab() {
    for (role, seat) in [(crate::roles::Role::Judge, "judge"), (crate::roles::Role::Guild, "guild")] {
        let (_turn, _d, _me) = crate::desk_port::bench::vault(&[6u8; 16], seat);
        crate::lang::set(crate::lang::Lang::Zh);
        let card = t(Key::ToolsCard);
        let mut w = crate::window::desk_frames::walk::Walk::new(role);
        w.go(crate::state::Page::Tools);
        w.idle(3);
        assert!(!w.shows(card), "{seat}:工具页没有名片签:{:?}", w.painted());
        assert!(w.shows(t(Key::ToolsReferral)), "{seat}:推介签照在:{:?}", w.painted());
    }
    assert!(SECTIONS.iter().chain(GUILD_SECTIONS.iter()).all(|k| Key::of_said(k) != Some(Key::ToolsCard)));
}
