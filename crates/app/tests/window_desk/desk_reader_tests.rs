use super::*;
use crate::window::desk_frames::walk::Walk;

static CHOSEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn chooser(_: crate::platform::Pick) -> Result<crate::platform::Wait, crate::fault::Fault> {
    let at = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Ok(Box::new(move || {
        while HELD.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        Ok(Some(at))
    }))
}

fn hold(on: bool) {
    HELD.store(on, std::sync::atomic::Ordering::SeqCst);
}

const TERMS: &[u8] = b"# Terms\n\nThe seat rules by these terms.\n";

fn case(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(32))
}

fn seats() -> (Vec<crate::watch::Seat>, Vec<crate::watch::Item>) {
    let venue = format!("0x{}", "ee".repeat(20));
    let terms = galeed::hexform::encode(&galeed::cryptox::sha256(TERMS));
    let one = |n: u8| {
        let mut x = crate::watch::Seat { case_id: case(n), at: venue.clone(), accepted: 9, state_name: galeed_venue::seat::STATES[0].to_string(), ..Default::default() };
        x.read.terms_hash = terms.clone();
        x
    };
    let item = crate::watch::Item { chain_id: 1, contract: venue.clone(), ..Default::default() };
    (vec![one(1), one(2)], vec![item.clone(), item])
}

fn reread(w: &mut Walk) {
    let s = &mut w.p.shell().desk;
    (s.seats, s.seat_items) = seats();
    s.cases_read = true;
}

fn open(w: &mut Walk, i: usize) {
    crate::window::desk::cases::open_case(&mut w.p.shell().desk, i);
    w.p.stand();
    w.idle(6);
}

fn landed(w: &mut Walk) {
    for _ in 0..400 {
        w.idle(1);
        if !w.p.shell().tasks.in_flight(crate::task::Kind::Path) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    w.idle(4);
}

fn choose(w: &mut Walk, at: &std::path::Path) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = at.display().to_string();
    w.press(t(Key::ReaderCheckFile), 0);
}

fn stand(tag: u8) -> (std::sync::MutexGuard<'static, ()>, Walk, std::path::PathBuf, std::path::PathBuf) {
    let (turn, d, _me) = crate::desk_port::bench::vault(&[tag; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    hold(false);
    let (same, other) = (d.join("terms.md"), d.join("goods.md"));
    std::fs::write(&same, TERMS).expect("written");
    std::fs::write(&other, b"# Goods\n\nTwo boxes.\n").expect("written");
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.p.set_asker(chooser);
    reread(&mut w);
    open(&mut w, 0);
    (turn, w, same, other)
}

const NOT_SAME: &str = "该文件与本案各席的条款摘要均不一致";

fn says_other(w: &Walk) -> bool {
    w.painted().iter().any(|x| x.contains(NOT_SAME))
}

#[test]
fn a_file_that_is_the_terms_is_said_to_match_on_the_case() {
    let (_turn, mut w, same, _) = stand(0x91);
    choose(&mut w, &same);
    landed(&mut w);
    assert!(w.shows(t(Key::ReviewLineageMatch)), "victim: a judge who cannot tell whether the terms in hand are the case's: {:?}", w.painted());
}

#[test]
fn a_file_that_is_not_the_terms_stays_said_beside_its_key() {
    let (_turn, mut w, same, other) = stand(0x92);
    choose(&mut w, &other);
    landed(&mut w);
    assert!(w.p.toast_now().is_none(), "the page says it, not a notice that passes: {:?}", w.p.toast_now());
    w.idle(400);
    assert!(says_other(&w) && w.shows("goods.md"), "victim: a judge who looked away and finds a page that says nothing: {:?}", w.painted());
    assert!(!w.shows(t(Key::ReviewLineageMatch)));
    choose(&mut w, &same);
    landed(&mut w);
    assert!(!says_other(&w) && w.shows(t(Key::ReviewLineageMatch)) && w.shows("terms.md"), "the next file's answer takes its place: {:?}", w.painted());
}

#[test]
fn a_file_gone_before_it_is_read_is_said_beside_its_key() {
    let (_turn, mut w, same, _) = stand(0x95);
    std::fs::remove_file(&same).expect("gone");
    choose(&mut w, &same);
    landed(&mut w);
    w.idle(400);
    assert!(w.shows(&crate::window::desk::said(governing::R_GONE)), "victim: a judge told nothing of a file that did not read: {:?}", w.painted());
}

#[test]
fn an_answer_for_one_case_is_not_given_to_another_asked_meanwhile() {
    let (_turn, mut w, same, _) = stand(0x96);
    hold(true);
    choose(&mut w, &same);
    open(&mut w, 1);
    w.press(t(Key::ReaderCheckFile), 0);
    hold(false);
    landed(&mut w);
    assert!(!w.shows(t(Key::ReviewLineageMatch)), "victim: a judge told this case's terms match by a file chosen for another: {:?}", w.painted());
    open(&mut w, 0);
    assert!(w.shows(t(Key::ReviewLineageMatch)), "{:?}", w.painted());
}

#[test]
fn an_answer_comes_back_over_a_sync_that_landed_while_the_panel_was_up() {
    let (_turn, mut w, same, _) = stand(0x93);
    hold(true);
    choose(&mut w, &same);
    w.idle(3);
    reread(&mut w);
    w.idle(3);
    hold(false);
    landed(&mut w);
    assert!(w.shows(t(Key::ReviewLineageMatch)), "victim: a judge whose chosen file is dropped by a sync: {:?}", w.painted());
}

#[test]
fn an_answer_is_there_when_the_case_is_come_back_to() {
    let (_turn, mut w, same, _) = stand(0x94);
    hold(true);
    choose(&mut w, &same);
    w.go(crate::state::Page::Home);
    w.idle(3);
    hold(false);
    landed(&mut w);
    open(&mut w, 0);
    assert!(w.shows(t(Key::ReviewLineageMatch)), "victim: a judge back on the case with the file chosen and nothing said: {:?}", w.painted());
    open(&mut w, 1);
    assert!(!w.shows(t(Key::ReviewLineageMatch)), "another case says nothing of it: {:?}", w.painted());
}
