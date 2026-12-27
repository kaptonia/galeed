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
    fn new(turn: &crate::desk_port::bench::Turn, role: Role) -> Seen {
        crate::desk_port::bench::no_station(turn);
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
        let (turn, data, _me) = crate::desk_port::bench::vault(&[n; 16], role.as_str());
        let mut w = Seen::new(&turn, role);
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

#[test]
fn a_key_that_took_over_a_record_on_this_computer_is_shown_its_seat_and_never_starts_a_second_ledger() {
    use crate::action::{apply, Action, Applied};
    let (_turn, d, old) = crate::desk_port::bench::vault(&[0x71; 16], "judge");
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    w.genesis();
    let new = galeed_cli::vault_own::port().add_words(&[0x72; 16], "judge", "", 2).expect("a second identity");
    crate::moves::settle_landed(&d, &old, &old, &new).expect("the change landed");
    let row_of = |key: &str| {
        let a = crate::key::Address::parse(key);
        crate::register::read().unwrap().unwrap().rows.iter().find(|r| r.address(crate::roles::Role::Judge) == a).map(|r| r.id.clone()).expect("its identity")
    };
    let (old_row, new_row) = (row_of(&old), row_of(&new));
    let now = || crate::register::now_row_listed().unwrap().map(|(r, _)| r.id).unwrap();
    let go = |w: &mut crate::window::desk_frames::walk::Walk, to: &str| {
        let _ = apply(w.p.shell(), Action::SwitchIdentity { id: to.to_string() });
        for _ in 0..40 {
            w.idle(2);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    go(&mut w, &old_row);
    assert_eq!(now(), old_row);
    w.p.shell().desk.taken_up = None;
    go(&mut w, &new_row);
    assert_eq!((now(), w.p.shell().desk.key().map(str::to_string)), (old_row.clone(), Some(new.clone())), "victim: a judge whose new key does not find the seat it holds");
    assert!(w.p.shell().rooted, "its ledger is there");
    go(&mut w, &new_row);
    assert_eq!(now(), new_row, "its other seats stay within reach");
    let said = fill1(Key::SeatElsewhere, &crate::window::desk::rail::short(&old_row));
    assert!(w.shows(&said) && !w.shows(&fill1(Key::BannerNotOpened, t(crate::nav::Step::Genesis.title_for(crate::roles::Role::Judge)))), "{:?}", w.painted());
    let got = apply(w.p.shell(), Action::Genesis { statement: "a second ledger".into() });
    w.idle(6);
    assert!(!matches!(got, Applied::Genesised { .. }) && !w.p.shell().rooted, "victim: a judge with two ledgers: {got:?}");
    w.press(t(Key::SeatElsewhereGo), 0);
    for _ in 0..40 {
        w.idle(2);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(now(), old_row, "one press goes to it: {:?} {:?}", w.log, w.painted());
}

fn laid_down(dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).expect("the machine directory").flatten() {
        let p = e.path();
        if p.is_dir() {
            laid_down(&p, out);
        } else {
            out.push((p.display().to_string(), std::fs::read(&p).unwrap_or_default()));
        }
    }
    out.sort();
}

fn opened_by_a_script(data: &std::path::Path, who: &str, what: &str, bedded: bool) {
    crate::account::forget();
    let statement = std::env::temp_dir().join(format!("galeed-second-ledger-{what}-{}.md", std::process::id()));
    std::fs::write(&statement, "a second ledger\n").expect("a statement");
    let (mut before, mut after) = (Vec::new(), Vec::new());
    laid_down(data, &mut before);
    let args = [("as".to_string(), who.to_string()), ("statement".to_string(), statement.display().to_string())];
    let got = galeed_cli::desk_own::run_in("init", &args, &[("data", data.display().to_string()), ("vault", data.display().to_string())]);
    laid_down(data, &mut after);
    println!("### {what}: {}", galeed::json::canonical_text(&got));
    let written: Vec<&String> = after.iter().filter(|f| !before.contains(f)).chain(before.iter().filter(|f| !after.contains(f))).map(|(p, _)| p).filter(|p| bedded || p.contains("/ledger/")).collect();
    assert_eq!(got.get("ok"), Some(&galeed::json::Value::Bool(false)), "victim: a judge whose one key ends with two ledgers ({what}): {}", galeed::json::canonical_text(&got));
    assert!(written.is_empty(), "victim: a judge refused a second ledger and left with a piece of one ({what}): {written:?}");
    let _ = std::fs::remove_file(&statement);
}

#[test]
fn a_script_opening_a_seat_with_a_key_that_took_over_a_record_is_refused_and_writes_nothing() {
    {
        let (_turn, d, old) = crate::desk_port::bench::vault(&[0x73; 16], "judge");
        let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
        w.genesis();
        let new = galeed_cli::vault_own::port().add_words(&[0x74; 16], "judge", "", 2).expect("a second identity");
        crate::moves::settle_landed(&d, &old, &old, &new).expect("the change landed");
        opened_by_a_script(&d, &new, "the ledger is here", true);
    }
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x75; 16], "judge");
    crate::moves::take_seat(&d, &[HOLDER.to_string(), me.clone()]).expect("the seat taken up");
    opened_by_a_script(&d, &me, "the ledger is not fetched yet", false);
    assert_eq!(crate::account::root_of(&d, &me), HOLDER, "the key still answers for the record it took over");
}
