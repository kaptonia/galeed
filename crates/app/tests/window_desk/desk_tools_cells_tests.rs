use super::*;

#[test]
fn the_tools_card_page_keeps_its_cells_by_the_page_save_key() {
    crate::lang::set(crate::lang::Lang::Zh);
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[5u8; 16], "guild");
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Tools);
    let guild = w.p.shell().desk.account().expect("the guild's account");
    let card = crate::amanah::Card { name: "工具页改的名".into(), home: "https://guild.example".into(), note_md: "说明".into() };
    {
        let s = &mut w.p.shell().desk;
        s.tools_at = CARD_AT;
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
    assert_eq!(crate::roster::card_kept(&d, &guild).expect("reads").map(|c| c.name), Some("工具页改的名".to_string()), "改了按卡下的保存即存在本机");
}
