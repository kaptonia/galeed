use crate::background::Chore;
use crate::state::{Shell, SEATS};
use crate::window::desk_frames::Painter;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};


fn judge(tag: u8) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    galeed_casepost::table::set_stations(Some(galeed_casepost::table::Stations { directory: vec!["ws://127.0.0.1:1".into()], inbox: vec!["ws://127.0.0.1:1".into()], files: vec!["http://127.0.0.1:2".into()] }));
    let (turn, d, me) = crate::desk_port::bench::vault(&[tag; 16], "judge");
    let mut s = Shell::new(d);
    s.opened();
    s.seat = SEATS[0];
    s.seat_key = Some(me);
    s.home_rooted = true;
    s.reader.inline = true;
    (turn, s)
}

#[test]
fn each_chore_says_when_it_is_next_due_and_starts_then_with_nothing_else_stirring() {
    let (_turn, mut s) = judge(0x61);
    let start = crate::deskcore::now();
    let mut now = start;
    s.background_tick(now, None);
    s.audit.last = now;
    let mut ran: Vec<(u64, Chore)> = Vec::new();
    let until = start + 1_000;
    while let Some(at) = s.next_chore_at(now) {
        assert!(at > now, "at {}: due and not started: {:?}", now - start, ran.last());
        now = at;
        if now > until {
            break;
        }
        if s.audit.due(now, false) {
            s.audit.last = 0;
        }
        let went = s.background_tick(now, None);
        if went.contains(&Chore::Audit) {
            s.audit.last = now;
        }
        ran.extend(went.into_iter().map(|c| (now - start, c)));
        while s.audit.running() {
            std::thread::sleep(Duration::from_millis(5));
            s.audit.take();
        }
    }
    let times = |c: Chore| ran.iter().filter(|(_, x)| *x == c).map(|(t, _)| *t).collect::<Vec<u64>>();
    assert_eq!(times(Chore::Remind)[..3], [60, 120, 180], "victim: a judge whose window stands behind another: the reminder of a deadline comes minutes late");
    assert_eq!(s.bg.last_post - start, 960, "letters are fetched every minute though receiving is off here");
    assert_eq!(s.duty_extra.last - start, 900, "what waits is read every five minutes");
    assert!(ran.len() < 200, "no beat of its own: {}", ran.len());
}

#[test]
fn a_guild_draws_at_every_block_of_the_chains_it_is_engaged_on_and_one_engaged_nowhere_is_not_woken_for_it() {
    let (_turn, mut s) = judge(0x62);
    let start = crate::deskcore::now();
    s.background_tick(start, None);
    s.audit.last = start;
    s.seat = SEATS[1];
    s.bg.draw_chains = Some((start, vec![1]));
    s.bg.last_draws = vec![(1, start)];
    assert_eq!(s.next_chore_at(start), Some(start + crate::background::DRAW_EVERY), "victim: a guild whose draw comes minutes late because no one looks at its window");
    s.bg.draw_chains = Some((start, Vec::new()));
    assert_eq!(s.next_chore_at(start), Some(start + 60), "engaged nowhere: the next is the minute's");
}

#[test]
fn a_locked_window_is_woken_for_nothing_and_runs_nothing() {
    let (_turn, mut s) = judge(0x63);
    let start = crate::deskcore::now();
    s.background_tick(start, None);
    s.lock();
    assert_eq!(s.next_chore_at(start), None);
    assert!(s.background_tick(start + 600, None).is_empty());
    crate::casepost::note_pushed();
    let before = s.bg.pushed;
    s.background_tick(start + 601, None);
    assert_eq!(s.bg.pushed, before, "a letter pushed as the window locked is told once it opens");
}

struct Woken(AtomicUsize);

impl crate::work::Window for Woken {
    fn wake(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn claim_press(&self) -> Option<crate::work::KeyId> {
        None
    }
    fn handle(&self) -> crate::work::Handle {
        Arc::new(crate::work::NoWindow)
    }
}

#[test]
fn a_pushed_letter_wakes_the_window_and_is_told_at_once_and_once() {
    let (_turn, mut s) = judge(0x64);
    let start = crate::deskcore::now();
    let woken = Arc::new(Woken(AtomicUsize::new(0)));
    let wake: crate::work::Handle = woken.clone();
    s.background_tick(start, Some(wake.clone()));
    let (before, held) = (woken.0.load(Ordering::SeqCst), crate::casepost::generation());
    crate::casepost::note_pushed();
    assert!(woken.0.load(Ordering::SeqCst) > before, "victim: a judge whose window stands behind another: a party's letter is seen minutes later");
    s.post_gen = held;
    s.background_tick(start + 1, Some(wake.clone()));
    assert_eq!((s.bg.pushed, s.post_gen), (crate::casepost::pushed(), crate::casepost::generation()), "told in the turn the push woke, not at the minute's");
    s.post_gen = 0;
    s.background_tick(start + 2, Some(wake));
    assert_eq!(s.post_gen, 0, "one push is told once");
}

fn wait_of(ctx: &egui::Context, p: &mut Painter, t: &mut f64) -> f64 {
    let end = Instant::now() + Duration::from_secs(30);
    let mut quiet = 0;
    let mut last = 0.0;
    while quiet < 12 && Instant::now() < end {
        *t += 0.05;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 860.0))), time: Some(*t), predicted_dt: 0.05, ..Default::default() };
        let out = p.frame(ctx, input);
        last = out.viewport_output.values().map(|v| v.repaint_delay.as_secs_f64()).fold(f64::MAX, f64::min);
        quiet = if last >= 0.45 { quiet + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(10));
    }
    last
}

#[test]
fn b1527_a_window_left_alone_asks_for_the_minute_and_not_twice_a_second_past_the_lock_that_is_off() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x65; 16], "judge");
    let ctx = egui::Context::default();
    let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let _ = p.seat(crate::roles::Role::Judge, 0.0);
    p.shell().settings.audit_every = 300;
    let mut t = 1.0;
    p.shell().machine.auto_lock = true;
    for desktop in [true, false] {
        p.shell().machine.cli_alone = None;
        p.shell().machine.cli_desktop = desktop;
        let fresh = wait_of(&ctx, &mut p, &mut t);
        assert!(fresh > 0.9 && fresh <= 61.0, "{:?}: left alone, the next minute's work is asked for: {fresh}", p.shell().machine.cli_path());
    }
    p.shell().machine.auto_lock = false;
    t += 5_000.0;
    let later = wait_of(&ctx, &mut p, &mut t);
    assert!(p.shell().unlocked());
    assert!(later > 0.9 && later <= 61.0, "victim: one who turned the lock off, or keeps a seat with no ledger: the window is drawn twice a second for a lock and an audit that never come: {later}");
}

#[test]
fn an_accept_is_held_while_locked_and_until_the_chain_shows_the_one_before() {
    use crate::deskcore::accept::accept_waiting;
    let (_turn, mut s) = judge(0x66);
    let case = format!("0x{}", "ab".repeat(32));
    s.seats.push(crate::watch::Seat { case_id: case.clone(), ..Default::default() });
    s.accept_sent.push((format!("0x{}", "cd".repeat(32)), 0, "0x1".into()));
    assert!(!accept_waiting(&mut s, None) && s.bg.offers_seen.is_none(), "victim: a judge whose cap is one: the second accept goes before the first is counted");
    s.accept_sent.clear();
    s.pen_mode = crate::lock::Mode::Reader;
    assert!(s.grey().is_some() && !accept_waiting(&mut s, None) && s.bg.offers_seen.is_none(), "a window that only reads accepts nothing");
    s.lock();
    assert!(!accept_waiting(&mut s, None) && s.bg.offers_seen.is_none(), "locked: not even looked at");
}

#[test]
fn a_publication_confirmed_goes_on_after_its_page_is_left_and_waits_while_locked() {
    use crate::amanah::StepState::{Done, Running};
    let (_turn, mut s) = judge(0x67);
    let ctx = egui::Context::default();
    s.pipeline.minted = Some(Box::default());
    s.pipeline.state[0] = Done;
    s.publishing = true;
    s.page = crate::state::Page::Home;
    let lock = s.vault_open.replace(false);
    crate::window::desk::studio::publish_on(&ctx, &mut s);
    assert!(s.publishing && s.pipeline.state[1] != Running, "locked: it waits");
    s.vault_open = lock;
    crate::window::desk::studio::publish_on(&ctx, &mut s);
    assert!(s.publishing && s.worker.busy() && s.pipeline.state[1] == Running, "{:?} {:?}; victim: a judge who pressed publish, went to another page and found the version kept here and never on chain", s.pipeline.state, s.refusal);
}
