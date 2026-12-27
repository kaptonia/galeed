use galeed_ui::egui::{self, vec2, Color32, Pos2, Rect};
use galeed_ui::mark::{self, Mark};
use galeed_ui::own::{formrow, statecard};
use galeed_ui::palette::{c, mix, C};
use galeed_ui::{card, motion};

struct Frames {
    ctx: egui::Context,
    t: f64,
}

impl Frames {
    fn new() -> Frames {
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        motion::set_reduced(&ctx, false);
        Frames { ctx, t: 1.0 }
    }

    fn run(&mut self, dt: f64, mut add: impl FnMut(&mut egui::Ui)) -> Vec<egui::Shape> {
        self.t += dt;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0))), time: Some(self.t), ..Default::default() };
        let out = self.ctx.run_ui(input, |ui| {
            let _ = motion::pass(ui.ctx());
            add(ui)
        });
        fn walk(s: &egui::Shape, out: &mut Vec<egui::Shape>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
                x => out.push(x.clone()),
            }
        }
        let mut v = Vec::new();
        out.shapes.iter().for_each(|cs| walk(&cs.shape, &mut v));
        v
    }
}

fn alpha(shapes: &[egui::Shape], words: &str) -> u8 {
    shapes
        .iter()
        .find_map(|s| match s {
            egui::Shape::Text(t) if t.galley.text() == words => {
                let own = t.galley.job.sections[0].format.color;
                Some(if own == Color32::PLACEHOLDER { t.fallback_color.a() } else { own.a() })
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{words} is drawn"))
}

fn step(f: &mut Frames, dt: f64, known: bool, m: Mark, words: &str) -> Vec<egui::Shape> {
    f.run(dt, |ui| {
        card::form(ui, |ui, fm| {
            let ctx = ui.ctx().clone();
            let mut draw = || formrow::said(ui, fm, Some(m), "the judge file", words);
            if known {
                mark::item(&ctx, ("leg", 1), draw)
            } else {
                draw()
            }
        })
    })
}

#[test]
fn a_step_that_lands_is_played_once_where_it_is_named_and_changes_at_once_where_it_is_not() {
    let mut f = Frames::new();
    step(&mut f, 0.1, true, Mark::Work, "under way");
    assert_eq!(alpha(&step(&mut f, 0.1, true, Mark::Ok, "done"), "done"), 0, "the new words come from nothing");
    let mid = alpha(&step(&mut f, 0.03, true, Mark::Ok, "done"), "done");
    assert!(mid > 0 && mid < 255, "on their way: {mid}");
    for _ in 0..3 {
        assert_eq!(alpha(&step(&mut f, 0.5, true, Mark::Ok, "done"), "done"), 255, "and stay");
    }
    let mut f = Frames::new();
    step(&mut f, 0.1, false, Mark::Work, "under way");
    assert_eq!(alpha(&step(&mut f, 0.1, false, Mark::Ok, "done"), "done"), 255, "no name, no play");
}

#[test]
fn a_card_at_work_shows_the_track_and_its_words_stand_clear_of_it() {
    let mut f = Frames::new();
    let shapes = f.run(0.4, |ui| {
        let _ = statecard::statecard(ui, "one", statecard::CardState::Busy, "Ledger", "4", "sending");
    });
    let ink = c(C::WarnInk);
    let bar = |fill: Color32| shapes.iter().find_map(|s| if let egui::Shape::Rect(x) = s { (x.fill == fill && x.rect.height() < 5.0).then_some(x.rect) } else { None });
    let track = bar(mix(c(C::Surface), ink, 0.22)).expect("the track");
    assert_eq!(track.size(), mark::TRACK);
    assert!(track.contains_rect(bar(ink).expect("the light")));
    let words = shapes.iter().find_map(|s| if let egui::Shape::Text(t) = s { (t.galley.text() == "sending").then_some(t.pos.x) } else { None }).expect("the words");
    assert!(words >= track.right() + 6.0, "{words} after {track:?}");
    assert!(!shapes.iter().any(|s| matches!(s, egui::Shape::Path(p) if p.points.len() > 12)), "no arc");
}
