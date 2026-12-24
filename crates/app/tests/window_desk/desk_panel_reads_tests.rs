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

#[test]
fn a_draw_that_read_no_node_says_why_in_words_and_keeps_the_nodes_own_words_under_details() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let (mut s, guild) = (Shell::new(std::env::temp_dir().join(format!("gd-draw-said-{}", std::process::id()))), format!("0x{}", "ab".repeat(20)));
    let raw = "http://127.0.0.1:1: net.connect refused · http://localhost:1: net.connect refused";
    let why = crate::lang::with_detail("chain-unreadable", raw);
    s.draws = Some(crate::panel::Draws { said: Some(why.clone()), ..Default::default() });
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut out = None;
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), ..Default::default() };
        out = Some(ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| draws_card(ui, &mut s, &guild));
        }));
    }
    let (_, texts) = crate::window::desk_frames::rules::read(&out.expect("painted"));
    let words: Vec<&str> = texts.iter().map(|(w, _)| w.as_str()).collect();
    let human = super::super::refusal_parts(&crate::actions::Refusal::named(why)).0;
    assert!(words.iter().any(|w| w.contains(&human)) && words.iter().any(|w| *w == t(Key::ToastDetail)), "said in words, the rest a click away: {words:?}");
    assert!(!words.iter().any(|w| w.contains("net.connect")), "victim: a guild whose card is filled by two nodes' own error lines: {words:?}");
}
