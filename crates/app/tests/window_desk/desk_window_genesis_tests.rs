use crate::lang::{t, Key};
use std::time::{Duration, Instant};

pub(crate) const AWAY: u64 = 424_248;
pub(crate) const HELD: Duration = Duration::from_millis(1_500);

pub(crate) fn holding_node() -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::spawn(move || {
                std::thread::sleep(HELD);
                drop(s);
            });
        }
    });
    (url, asked)
}

struct Seen {
    p: crate::window::desk_frames::Painter,
    ctx: egui::Context,
    began: Instant,
    texts: Vec<(String, egui::Rect)>,
}

impl Seen {
    fn frame(&mut self, events: Vec<egui::Event>) -> Duration {
        let raw = egui::RawInput { time: Some(self.began.elapsed().as_secs_f64()), predicted_dt: 0.02, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 820.0))), events, ..Default::default() };
        let at = Instant::now();
        let out = self.p.frame(&self.ctx, raw);
        let took = at.elapsed();
        fn walk(sh: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match sh {
                egui::Shape::Text(x) => out.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        self.texts.clear();
        for c in out.shapes.iter().filter(|c| c.clip_rect.is_positive()) {
            walk(&c.shape, &mut self.texts);
        }
        took
    }

    fn shows(&self, words: &str) -> bool {
        self.texts.iter().any(|(x, _)| x.contains(words))
    }

    fn until(&mut self, what: &str, done: impl Fn(&mut Seen) -> bool) -> Duration {
        let (began, mut worst) = (Instant::now(), Duration::ZERO);
        loop {
            worst = worst.max(self.frame(Vec::new()));
            if done(self) {
                return worst;
            }
            assert!(began.elapsed() < Duration::from_secs(40), "{what}: {:?}", self.texts.iter().map(|x| &x.0).collect::<Vec<_>>());
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn press(&mut self, words: &str) -> Duration {
        let at = self.texts.iter().filter(|(x, _)| x == words).map(|(_, r)| r.center()).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("no key {words}: {:?}", self.texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
        let b = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let mut worst = self.frame(vec![egui::Event::PointerMoved(at)]);
        worst = worst.max(self.frame(vec![b(true)]));
        worst.max(self.frame(vec![b(false)]))
    }

    fn settle(&mut self) {
        for _ in 0..45 {
            self.frame(Vec::new());
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

#[test]
fn the_window_answers_while_other_networks_are_asked_and_the_refusal_is_said_when_it_lands() {
    galeed_chain::patience::set_waits(Some(Duration::ZERO));
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x4du8; 16], "judge");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    crate::lang::set(crate::lang::Lang::Zh);
    let _ = p.seat(crate::roles::Role::Judge, 0.0);
    let (node, asked) = holding_node();
    p.shell().commit_settings(|s| s.put_chain(galeed_seal::ground::Chain { nodes: vec![node], ..galeed_seal::ground::Chain::new(AWAY, galeed_seal::ground::Standing::Earlier, [0x77; 20], 0) })).expect("one more network in the home");
    let mut w = Seen { p, ctx, began: Instant::now(), texts: Vec::new() };
    w.until("the home page says what is left", |w| w.shows(t(Key::WizGenesisJudge)));
    w.settle();
    w.press(t(Key::WizGenesisJudge));
    w.until("the wizard stands on its step", |w| w.p.wizard_at().1 == Some(crate::nav::Step::Genesis));
    w.settle();
    let from = asked.load(std::sync::atomic::Ordering::SeqCst);
    for n in 0..2 {
        w.press(t(Key::WizGenesisJudge));
        w.settle();
        assert!(w.shows(t(Key::CfGenesisNote)), "the sheet is up, round {n}: {:?}", w.texts.iter().map(|x| &x.0).collect::<Vec<_>>());
        let pressed = w.press(t(Key::WizGenesisTitle));
        assert!(pressed < HELD / 2, "victim: a person whose window stops for the whole wait: the press took {pressed:?}");
        assert!(w.p.shell().tasks.in_flight(crate::task::Kind::Genesis), "the networks are asked behind the window");
        let shown = w.until("the wait is shown", |w| w.shows(t(Key::StageReadChain)));
        assert!(w.p.shell().tasks.in_flight(crate::task::Kind::Genesis), "while it is still being asked");
        let worst = w.until("the answer lands", |w| !w.p.shell().tasks.in_flight(crate::task::Kind::Genesis));
        assert!(worst.max(shown) < HELD / 2, "every frame of the wait is drawn: the longest took {worst:?}");
        if n == 0 {
            w.until("the refusal is on the window", |w| w.shows(t(Key::GenesisUnasked)));
            w.settle();
            assert!(w.p.shell().rows.as_ref().is_none_or(|(r, _)| r.is_empty()) && !w.p.shell().rooted, "nothing was written");
        }
    }
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > from, "the network was asked");
    w.until("pressed again, the ledger is started", |w| w.p.shell().rooted);
}

#[test]
fn an_answer_that_lands_on_another_home_starts_no_ledger_there() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x4eu8; 16], "judge");
    let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    crate::action::start(&mut sh);
    let key = sh.anchor.expect("the open identity");
    let elsewhere = crate::own::Rooting { root: std::path::PathBuf::from("/nowhere/another-home"), key, statement: "x".into(), found: Vec::new() };
    let got = crate::action::landed(&mut sh, crate::task::Kind::Genesis, Ok(crate::task::Done::GenesisAsked(elsewhere)));
    let crate::action::Applied::Trouble(f) = got else { panic!("victim: a ledger started in a home nobody pressed it for: {got:?}") };
    assert_eq!(f.which(), Some(crate::fault::Known::HomeUnreachable));
    assert!(!sh.rooted);
}
