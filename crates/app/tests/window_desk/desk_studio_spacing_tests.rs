use super::*;
use crate::window::desk_frames::{rules, Painter};

fn painted(p: &mut Painter, ctx: &egui::Context, t: &mut f64) -> (Vec<egui::Rect>, rules::Texts) {
    let mut out = None;
    for _ in 0..40 {
        *t += 0.05;
        let raw = egui::RawInput { time: Some(*t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 3200.0))), ..Default::default() };
        out = Some(p.frame(ctx, raw));
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    rules::read(&out.expect("painted"))
}

fn alike(page: &str, (grounds, texts): &(Vec<egui::Rect>, rules::Texts), titles: &[&str]) {
    let gaps: Vec<(&str, f32)> = titles.iter().map(|x| (*x, rules::over_title(grounds, texts, x))).collect();
    let (least, most) = gaps.iter().fold((f32::MAX, f32::MIN), |(a, b), (_, g)| (a.min(*g), b.max(*g)));
    assert!(most - least <= 10.0 && most <= 50.0, "{page}: the room over every section title is the same: {gaps:?}");
}

#[test]
fn the_room_over_every_section_title_of_the_publish_page_is_the_same() {
    let (turn, _d, _me) = crate::desk_port::bench::vault(&[0x19u8; 16], "judge");
    crate::desk_port::bench::no_station(&turn);
    let ctx = egui::Context::default();
    let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    crate::lang::set(crate::lang::Lang::Zh);
    let mut t0 = 0.0;
    let _ = p.seat(crate::roles::Role::Judge, t0);
    let _ = crate::action::apply(p.shell(), crate::action::Action::Genesis { statement: "A seat.".to_string() });
    p.shell().desk.read_ledger();
    p.shell().desk.go(crate::state::Page::Studio);
    p.stand();
    p.shell().desk.studio_tab = TABS.len() - 1;
    let judge = painted(&mut p, &ctx, &mut t0);
    alike("judge", &judge, &[t(Key::AlignDoc), t(Key::StudioCardNote), t(Key::NameCardTitle), t(Key::StudioVersions)]);
}

#[test]
fn the_guilds_publish_pages_keep_the_same_room() {
    let (turn, _d, _me) = crate::desk_port::bench::vault(&[0x1au8; 16], "guild");
    crate::desk_port::bench::no_station(&turn);
    let ctx = egui::Context::default();
    let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    crate::lang::set(crate::lang::Lang::Zh);
    let mut t0 = 0.0;
    let _ = p.seat(crate::roles::Role::Guild, t0);
    p.shell().desk.go(crate::state::Page::Studio);
    p.stand();
    p.shell().desk.roster.tab = crate::window::desk::gstudio::TABS.len() - 1;
    let guild = painted(&mut p, &ctx, &mut t0);
    alike("guild", &guild, &[t(Key::GstudioCovenantNow), t(Key::StudioVersions)]);
}
