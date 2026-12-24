use super::*;
use crate::state::SignAsked;
use crate::window::desk_frames::rules;

fn judge(entropy: u8) -> (impl Sized, Shell) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    (turn, s)
}

fn pressed(s: &mut Shell, word: &str, mut paint: impl FnMut(&mut egui::Ui, &mut Shell)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut at = egui::Pos2::ZERO;
    let mut seen = Vec::new();
    for i in 0..24 {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let events = match i {
            20 => vec![egui::Event::PointerMoved(at)],
            21 => vec![press(true)],
            22 => vec![press(false)],
            _ => Vec::new(),
        };
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 1600.0))), events, ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui, s));
        let (_, texts) = rules::read(&out);
        if i < 20 {
            at = texts.iter().filter(|(x, _)| x == word).map(|(_, r)| r.center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(at);
        }
        seen = texts.into_iter().map(|(x, _)| x).collect();
    }
    seen
}

#[test]
fn a_document_owed_is_republished_from_the_notice_and_only_after_a_sheet_says_where_and_what_it_costs() {
    let (_turn, mut s) = judge(0x73);
    s.draft = Some(Draft::default());
    s.cross = crate::amanah::Cross { says: Some(crate::amanah::CROSS_ENTRY), owed: true, ..Default::default() };
    let go = t(Key::StudioDocRepublish);
    s.sign_figures = None;
    pressed(&mut s, go, |ui, s| show(ui, s));
    assert_eq!((s.sign_asked, s.worker.busy()), (Some(SignAsked::Document), false), "victim: a judge whose first press on this key sends transactions on every chain");
    s.sign_figures = Some(Ok(crate::publish::SignFigures { chains: vec![1, 11_155_111], sends: 2, wei: 21_000_000_000_000, fell_back: false }));
    let words = pressed(&mut s, "nothing", |ui, s| sign_confirm(ui.ctx(), s, SignAsked::Document));
    let chains = [1, 11_155_111].map(|c| crate::window::desk::cases::chain_named(&s, c)).join(t(Key::ListJoin));
    for w in [go.to_string(), chains, t(Key::CarryColCount).to_string(), "2".to_string(), t(Key::StampGas).to_string()] {
        assert!(words.contains(&w), "{w}: {words:?}");
    }
    pressed(&mut s, t(Key::CfBack), |ui, s| sign_confirm(ui.ctx(), s, SignAsked::Document));
    assert_eq!((s.sign_asked, s.worker.busy()), (None, false), "going back sends nothing");
    s.cross.owed = false;
    let words = pressed(&mut s, "nothing", |ui, s| show(ui, s));
    assert!(!words.iter().any(|w| w == go) || s.studio_tab != 0, "nothing owed, no key in the notice: {words:?}");
}

#[test]
fn a_template_goes_under_a_category_typed_for_the_first_time() {
    let (_turn, mut s) = judge(0x74);
    let me = s.account().expect("a seat");
    s.templates = vec![amanah::Clause { category: "收费".into(), title: "旧的".into(), text: "一".into() }];
    s.template_title = "保密一条".into();
    s.template_into = Some("保密".into());
    let mut draft = Draft { text_md: "双方保密。".into(), ..Draft::default() };
    let words = pressed(&mut s, t(Key::StudioTemplatesSave), |ui, s| templates_card(ui, s, &mut draft));
    assert_eq!(s.templates.iter().map(|c| c.category.as_str()).collect::<Vec<_>>(), ["收费", "保密"], "victim: a judge who can never add a category of their own: {words:?}");
    assert_eq!((s.template_cat.as_str(), s.template_into.as_deref()), ("保密", None), "the list turns to the category it went under");
    let _ = me;
}
