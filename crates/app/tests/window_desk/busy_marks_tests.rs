use crate::ledgerx::Lamp;
use crate::window::desk_frames::Painter;
use galeed_ui::egui::{self, Shape};
use galeed_ui::palette::{c, C};

fn leaving(out: &egui::FullOutput) -> usize {
    fn walk(s: &Shape) -> usize {
        match s {
            Shape::Vec(v) => v.iter().map(walk).sum(),
            Shape::Rect(r) => usize::from(r.fill == c(C::Warn) && r.rect.size() == egui::vec2(11.0, 2.5)),
            _ => 0,
        }
    }
    out.shapes.iter().map(|s| walk(&s.shape)).sum()
}

struct Bench {
    p: Painter,
    ctx: egui::Context,
    t: f64,
}

impl Bench {
    fn frames(&mut self, n: usize) -> Vec<usize> {
        (0..n)
            .map(|_| {
                self.t += 0.1;
                let raw = egui::RawInput { time: Some(self.t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 1400.0))), ..Default::default() };
                leaving(&self.p.frame(&self.ctx, raw))
            })
            .collect()
    }

    fn lamps(&mut self, to: Lamp) {
        self.p.shell().rows.as_mut().expect("the ledger is read").0.iter_mut().for_each(|r| r.lamp = to);
    }
}

#[test]
fn an_entry_that_lands_is_played_once_on_the_ledger_and_on_the_pending_page() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x71; 16], "judge");
    for tab in [0, crate::nav::tab::LOG_PENDING] {
        let ctx = egui::Context::default();
        let mut b = Bench { p: Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx))), ctx, t: 0.0 };
        let _ = b.p.seat(crate::roles::Role::Judge, 0.0);
        b.frames(4);
        if b.p.shell().rows.as_ref().is_none_or(|r| r.0.is_empty()) {
            let _ = crate::action::apply(b.p.shell(), crate::action::Action::Genesis { statement: "A seat.".to_string() });
        }
        b.p.show(crate::nav::Place::View(crate::nav::View::Log, tab));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut still = (0, b.p.shell().rows_gen);
        while still.0 < 25 {
            assert!(std::time::Instant::now() < until, "the ledger is read and the disk has nothing more to say");
            b.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(5));
            let s = b.p.shell();
            let quiet = s.rows_current() && s.rows.as_ref().is_some_and(|r| !r.0.is_empty()) && s.rows_gen == still.1;
            still = (if quiet { still.0 + 1 } else { 0 }, s.rows_gen);
        }
        let n = b.p.shell().rows.as_ref().map_or(0, |r| r.0.len());
        b.lamps(Lamp::Submitted);
        assert_eq!(b.frames(8).iter().sum::<usize>(), 0, "tab {tab}: waiting, nothing ends");
        b.lamps(Lamp::Anchored);
        let seen = b.frames(8);
        assert_eq!((seen[0], seen[1..].iter().sum::<usize>()), (n, 0), "tab {tab}: each entry starts from what it was, one time: {seen:?}");
    }
}
