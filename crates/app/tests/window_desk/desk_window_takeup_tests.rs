use crate::lang::{fill1, t, Key};
use crate::moves::Standing;
use crate::roles::Role;
use crate::window::desk_frames::{rules, Painter};

const HOLDER: &str = "0x3131313131313131313131313131313131313131";

struct Seen {
    p: Painter,
    ctx: egui::Context,
    t: f64,
    texts: rules::Texts,
}

impl Seen {
    fn new(role: Role) -> Seen {
        rules::stations();
        let ctx = egui::Context::default();
        let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
        crate::lang::set(crate::lang::Lang::Zh);
        let _ = p.seat(role, 0.0);
        Seen { p, ctx, t: 0.0, texts: Vec::new() }
    }

    fn answer(&mut self, got: &Standing) {
        let sh = self.p.shell();
        let who = sh.anchor.expect("the open key").hex().to_ascii_lowercase();
        let line = sh.desk.line_first();
        sh.desk.declaring = None;
        sh.desk.declared = Some((super::standing_key(&who, &line), Ok(got.clone()), std::time::Instant::now()));
    }

    fn frames(&mut self, got: &Standing) {
        for _ in 0..12 {
            self.answer(got);
            self.t += 0.05;
            let raw = egui::RawInput { time: Some(self.t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 900.0))), ..Default::default() };
            let out = self.p.frame(&self.ctx, raw);
            self.texts = rules::read(&out).1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn shows(&self, words: &str) -> bool {
        self.texts.iter().any(|(x, _)| x.contains(words))
    }

    fn painted(&self) -> Vec<&String> {
        self.texts.iter().map(|x| &x.0).collect()
    }
}

fn unopened(role: Role) -> String {
    fill1(Key::BannerNotOpened, t(crate::nav::Step::Genesis.title_for(role)))
}

#[test]
fn a_new_machine_whose_key_the_chain_already_stands_on_takes_its_seat_up_by_itself() {
    for (n, role) in [(0x61u8, Role::Judge), (0x62, Role::Guild), (0x63, Role::Verifier)] {
        let (_turn, data, _me) = crate::desk_port::bench::vault(&[n; 16], role.as_str());
        let mut w = Seen::new(role);
        w.frames(&Standing::Outside);
        assert!(w.shows(&unopened(role)), "{role:?}: a key in no record is led to open its own seat: {:?}", w.painted());
        let me = w.p.shell().anchor.expect("the open key").hex().to_ascii_lowercase();
        w.frames(&Standing::Awaited { holder: HOLDER.into() });
        assert!(!w.shows(t(crate::nav::Step::Genesis.title_for(role))), "{role:?}: victim: one whose key a record awaits, offered a seat of its own beside it: {:?}", w.painted());
        assert!(w.shows(&fill1(Key::BannerNotOpened, t(Key::MoveAccede))), "{role:?}: the step named is the taking up: {:?}", w.painted());
        assert_eq!(crate::account::root_of(&data, &me), me, "{role:?}: nothing taken up before the chain says so");

        let keys = vec![HOLDER.to_string(), me.clone()];
        w.frames(&Standing::Current { keys: keys.clone() });
        assert_eq!(crate::account::root_of(&data, &me), HOLDER, "{role:?}: the key answers for the record it stands on, with no old address typed");
        assert_eq!(crate::moves::record_of(&data, HOLDER), keys, "{role:?}: the record is kept whole");
        assert!(!w.p.shell().desk.seat_unopened(role == Role::Judge), "{role:?}: the seat is open");
        w.frames(&Standing::Current { keys: keys.clone() });
        assert!(!w.shows("尚未开设"), "{role:?}: victim: one who took the seat up and is still told it is not open: {:?}", w.painted());
        assert!(!w.shows(t(crate::nav::Step::Genesis.title_for(role))), "{role:?}: no key opens a second seat: {:?}", w.painted());
        if role == Role::Judge {
            assert!(w.shows(t(Key::BannerNotFetched)), "the judge is led to fetch the ledger, not to start one: {:?}", w.painted());
        }
        assert_eq!(w.p.shell().desk.account().as_deref(), Some(HOLDER), "{role:?}");
        assert!(w.p.shell().desk.refusal.is_none(), "{role:?}: {:?}", w.p.shell().desk.refusal);
    }
}
