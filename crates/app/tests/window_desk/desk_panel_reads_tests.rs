use super::*;

fn words(s: &mut Shell, guild: &str, draft: &roster::Draft) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = Vec::new();
    for i in 0..2 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| engage_section(ui, s, guild, draft));
        got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    got
}

#[test]
fn the_panel_page_lists_the_covenants_standards_from_its_own_reads() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[3u8; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    s.load_wire();
    let guild = s.account().expect("the guild's account");
    let chain = s.wire.chain_id;
    let draft = roster::Draft::of(&Value::Obj(vec![("judges".into(), Value::Arr(vec![Value::Obj(vec![("addr".into(), Value::Str(format!("0x{}", "a1".repeat(20)))), ("since".into(), Value::Str(String::new()))])]))]));
    let row = |state: &str| format!("{} · {state}", t(Key::StudioItemStandard));
    let w = words(&mut s, &guild, &draft);
    assert!(w.iter().any(|x| *x == row(t(Key::PeekReading))) && !w.iter().any(|x| *x == row(t(Key::PanelUndeclared)) || x == t(Key::PanelNoCovenant)), "nothing read: reading, not undeclared: {w:?}");
    let code = format!("0x{}", "57".repeat(32));
    let doc = format!("{{\"chainId\":{chain},\"guild\":\"{guild}\",\"issued\":1,\"kind\":\"galeed.guildamanah/1\",\"quotes\":{{\"{chain}:{code}\":\"0x00\"}},\"text_md\":\"约法\",\"version\":1}}");
    let mut logs = galeed_roster::Logs::default();
    logs.publications.push(galeed_roster::Publication::of(&guild, 5, 0, doc.as_bytes()));
    s.panel.logs = Some(logs);
    assert!(s.roster.logs.is_none(), "the roster page's history was never read");
    let w = words(&mut s, &guild, &draft);
    assert!(w.iter().any(|x| *x == row(t(Key::PanelUndeclared))) && !w.iter().any(|x| *x == row(t(Key::PeekReading))), "read: the preset row says whether it is declared: {w:?}");
}

#[test]
fn the_draw_rows_go_with_the_guilds_other_readings() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "guild");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    s.panel.draw_rows = vec![panel::DrawRow { case: format!("0x{}", "c1".repeat(32)), why: Some("not-yet".into()), sent: None }];
    s.clear_guild_readings();
    assert!(s.panel.draw_rows.is_empty(), "换行会即清");
}
