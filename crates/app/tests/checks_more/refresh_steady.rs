use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use app::action::{apply, Action, Applied};
use app::lang::{fill1, t, Key};
use app::nav::{Place, View};
use app::shell::Shell;
use app::task::{Done, Kind};
use galeed_ui::egui;

type Frame = Vec<String>;

struct Capture {
    frames: Arc<Mutex<Vec<Frame>>>,
    hold: usize,
    release: Arc<AtomicBool>,
}

fn texts_in(s: &egui::Shape, out: &mut Frame) {
    match s {
        egui::Shape::Text(x) => out.push(x.galley.job.text.clone()),
        egui::Shape::Vec(v) => v.iter().for_each(|x| texts_in(x, out)),
        _ => {}
    }
}

impl egui::Plugin for Capture {
    fn debug_name(&self) -> &'static str {
        "refresh-capture"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        let mut frame = Vec::new();
        for c in &output.shapes {
            texts_in(&c.shape, &mut frame);
        }
        let mut frames = self.frames.lock().unwrap();
        frames.push(frame);
        if frames.len() >= self.hold {
            self.release.store(true, Ordering::SeqCst);
        }
    }
}

fn settle(shell: &mut Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    shell.drain();
}

fn a_home(tag: &str) -> Shell {
    super::vault_open();
    let ctx = egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    let base = std::env::temp_dir().join(format!("gl-refresh-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("home");
    super::seated(&mut shell, &root);
    assert!(matches!(apply(&mut shell, Action::OpenHome { root: root.display().to_string() }), Applied::Homed { .. }));
    settle(&mut shell);
    let genesis = match apply(&mut shell, Action::Genesis { statement: "refresh".into() }) {
        Applied::Genesised { id, .. } => id,
        other => panic!("genesis: {other:?}"),
    };
    settle(&mut shell);
    super::pen_released(&mut shell);
    for note in ["one", "two"] {
        let said = apply(&mut shell, Action::Annotate { subject: genesis.clone(), note_md: note.into() });
        assert!(!matches!(said, Applied::Trouble(_)), "{said:?}");
        settle(&mut shell);
    }
    let _ = apply(&mut shell, Action::ReadLedger);
    settle(&mut shell);
    assert!(shell.rows_current(), "the table read");
    shell
}

fn land_a_report(shell: &mut Shell) {
    land_a_report_naming(shell, galeed::tokens::Key::UnknownType);
}

fn land_a_report_naming(shell: &mut Shell, item: galeed::tokens::Key) {
    use galeed::json::Value;
    land_this_report(shell, Value::Obj(vec![(item.as_str().to_string(), Value::Arr(vec![Value::Str("deletion".into())]))]));
}

fn land_this_report(shell: &mut Shell, report: galeed::json::Value) {
    let entries = shell.rows.as_ref().map(|(r, _)| r.len()).unwrap_or(0);
    let done = Done::Audited {
        label: galeed::tokens::Label::Complete.as_str().to_string(),
        complete: true,
        broken: false,
        entries,
        report,
        unanswered: Vec::new(), unproven: Vec::new(),
        asked: 1,
        single_source: true,
        fragment: app::auditx::empty_fragment(),
        recounted: false,
    };
    assert_eq!(shell.tasks.spawn(Kind::Audit, move || Ok(done)), app::task::Spawned::Started);
    settle(shell);
}

const SETTLE: usize = 5;
const HELD: usize = 20;

fn frames(mut shell: Shell, place: Place, n: usize) -> (Shell, Vec<Frame>) {
    let release = Arc::new(AtomicBool::new(false));
    let (rows, strays) = shell.rows.clone().expect("a table held");
    let (handed, r#gen, go) = (shell.handed.clone(), shell.rows_gen, release.clone());
    let started = shell.tasks.spawn(Kind::Ledger, move || {
        while !go.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        Ok(Done::Ledger { rows, strays, handed, places: Default::default(), r#gen })
    });
    assert_eq!(started, app::task::Spawned::Started);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    ctx.add_plugin(Capture { frames: seen.clone(), hold: HELD, release });
    let steps = (0..n).map(|_| (0.1, Vec::new())).collect();
    let (mut shell, _) = app::window::probe_shell_input(&ctx, shell, place, steps, 1180.0, 760.0);
    settle(&mut shell);
    if !shell.rows_current() {
        let _ = apply(&mut shell, Action::ReadLedger);
        settle(&mut shell);
    }
    let frames = seen.lock().unwrap().clone();
    (shell, frames)
}

const LEDGER: Place = Place::View(View::Log, 0);

#[test]
fn a_refreshed_table_is_drawn_until_the_new_reading_lands() {
    if super::alone_in(module_path!(), "a_refreshed_table_is_drawn_until_the_new_reading_lands") {
        return;
    }
    let mut shell = a_home("table");
    let n = shell.rows.as_ref().map(|(r, _)| r.len()).expect("rows");
    let count = fill1(Key::U3EntriesTotal, &n.to_string());
    shell.stale_rows();
    assert!(!shell.rows_current() && shell.rows.is_some(), "stale, and still held");
    let (shell, frames) = frames(shell, LEDGER, 30);
    assert!(frames.len() > HELD);
    for (i, f) in frames.iter().enumerate().skip(SETTLE) {
        assert!(f.iter().any(|x| x.contains(&count)), "frame {i}: the table is drawn ({count}): {f:?}");
        assert!(!f.iter().any(|x| x == t(Key::WbNotRead)), "frame {i}: never \"not read\"");
    }
    assert!(shell.rows_current(), "the new reading landed");
}

fn land(shell: &mut Shell, kind: Kind, done: Done) {
    assert_eq!(shell.tasks.spawn(kind, move || Ok(done)), app::task::Spawned::Started);
    settle(shell);
}

fn not_in_a_block_yet(queue: app::queue::Queue) -> Done {
    let at = app::reads::ticket(app::reads::Copies::Queue);
    Done::Anchored { tx: format!("0x{}", "aa".repeat(32)), chain: 31337, confirmed: false, state: String::new(), sent: 0, dropped: 0, queue: Vec::new(), gas: None, calldata: String::new(), stuck: None, voided: false, waited: 0, whole: Some((Ok(queue), at)), unbumped: None }
}

#[test]
fn a_reading_that_says_what_the_last_one_said_rebuilds_nothing_and_one_that_differs_does() {
    if super::alone_in(module_path!(), "a_reading_that_says_what_the_last_one_said_rebuilds_nothing_and_one_that_differs_does") {
        return;
    }
    let mut shell = a_home("same-reading");
    let read = |shell: &mut Shell| {
        if !shell.rows_current() {
            let _ = apply(shell, Action::ReadLedger);
            settle(shell);
        }
        assert!(shell.rows_current());
        (shell.rows_gen, shell.book_mark)
    };
    land_a_report(&mut shell);
    let held = read(&mut shell);
    land_a_report(&mut shell);
    assert_eq!((shell.rows_gen, shell.book_mark), held, "the same report: the table built from it stands");
    assert!(shell.rows_current() && shell.audit.as_ref().is_some_and(|a| a.rows_gen == shell.rows_gen));
    land_a_report_naming(&mut shell, galeed::tokens::Key::Missing);
    assert_ne!(shell.rows_gen, held.0, "victim: a reader whose table keeps an old state after the chain said another");
    let held = read(&mut shell);
    let mut other = shell.queue.clone();
    shell.queue.passed.push("0xqueued".into());
    land_a_report_naming(&mut shell, galeed::tokens::Key::Missing);
    assert_ne!(shell.rows_gen, held.0, "the queue moved since the table was built: the reading builds it again");
    let _ = read(&mut shell);

    let held = (shell.rows_gen, shell.book_mark);
    let same = shell.queue.clone();
    land(&mut shell, Kind::Anchor, not_in_a_block_yet(same));
    assert_eq!((shell.rows_gen, shell.book_mark), held, "still in no block, the queue as it was: nothing of the ledger moved");
    assert!(matches!(shell.sent, Some(Done::Anchored { confirmed: false, .. })), "the answer itself is kept");
    other.passed.push("0xmoved".into());
    land(&mut shell, Kind::Anchor, not_in_a_block_yet(other.clone()));
    assert_eq!(shell.queue, other);
    assert!(shell.rows_gen != held.0 && shell.book_mark != held.1, "victim: a judge whose rows keep the state before the queue moved");
}

#[test]
fn the_window_knows_it_holds_the_lock_while_a_write_goes_on_behind() {
    if super::alone_in(module_path!(), "the_window_knows_it_holds_the_lock_while_a_write_goes_on_behind") {
        return;
    }
    let shell = a_home("lock-asked");
    let lock = shell.lock.as_ref().expect("a lock");
    assert!(lock.held());
    let (hand, root) = (lock.hand(), shell.home.as_ref().expect("a home").root().to_path_buf());
    let (begun, begins) = std::sync::mpsc::channel();
    let writing = std::thread::spawn(move || app::lock::settling(Some(&hand), &root, || {
        begun.send(()).expect("told");
        std::thread::sleep(std::time::Duration::from_millis(1_500));
    }));
    begins.recv().expect("the write goes on");
    let asked = std::time::Instant::now();
    assert!(lock.held());
    assert!(asked.elapsed() < std::time::Duration::from_millis(700), "victim: one whose window stands still for as long as the write behind it: {:?}", asked.elapsed());
    writing.join().expect("written").expect("under the lock");
}

#[test]
fn the_proxy_asked_for_every_question_is_the_one_last_written() {
    if super::alone_in(module_path!(), "the_proxy_asked_for_every_question_is_the_one_last_written") {
        return;
    }
    let _shell = a_home("proxy-asked");
    let told = || format!("{:?}", app::machine::proxy_choice(&app::machine::read_face().expect("read")));
    let now = || format!("{:?}", app::machine::proxy_now());
    assert_eq!(now(), told());
    let before = now();
    for to in ["off", "http://127.0.0.1:9", "http://127.0.0.1:19"] {
        app::machine::update(|m| m.proxy = Some(to.to_string())).expect("written");
        assert_eq!(now(), told(), "{to}: at once after the write");
    }
    assert_ne!(now(), before, "the choice did change");
    let at = app::machine::sealed_path().expect("its place");
    let bytes = std::fs::read(&at).expect("the file");
    app::machine::update(|m| m.proxy = Some("off".to_string())).expect("written");
    let off = now();
    std::fs::write(&at, &bytes).expect("another program writes it");
    assert_eq!(now(), told());
    assert_ne!(now(), off, "victim: one who changed the proxy from the command line while the window is open");
}

#[test]
fn faults_told_are_held_up_to_a_bound() {
    let ctx = egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.faults.clear();
    let one = |n: usize| app::fault::Fault::known(app::fault::Known::Unreachable, n.to_string());
    for n in 0..app::shell::FAULTS_HELD + 10 {
        shell.faults.push(one(n));
    }
    let told = shell.bound_faults(app::shell::FAULTS_HELD + 5);
    assert_eq!((shell.faults.len(), told), (app::shell::FAULTS_HELD, app::shell::FAULTS_HELD - 5), "the oldest go, the ones not told yet stay");
    assert_eq!(shell.faults.last(), Some(&one(app::shell::FAULTS_HELD + 9)));
    assert_eq!(shell.bound_faults(usize::MAX), usize::MAX);
}

#[test]
#[test]
fn a_measure_pressed_while_the_unlock_counts_is_done_and_unlocking_measures_nothing_more() {
    if super::alone_in(module_path!(), "a_measure_pressed_while_the_unlock_counts_is_done_and_unlocking_measures_nothing_more") {
        return;
    }
    let mut shell = a_home("unlock-counts");
    assert!(shell.items_now.is_some(), "the reminder has its count");
    assert!(shell.archive.is_none(), "what only the data page shows is not measured");
    assert!(shell.take_measure_due(), "the page asks for it when it opens");
    shell.archive_mark = None;
    let root = shell.home.as_ref().expect("a home").root().display().to_string();
    assert!(matches!(apply(&mut shell, Action::OpenHome { root }), Applied::Homed { .. }));
    assert!(shell.counting && shell.tasks.in_flight(Kind::Archive), "the unlock's own count is out");
    assert!(matches!(apply(&mut shell, Action::Measure), Applied::Started(Kind::Archive)));
    settle(&mut shell);
    assert!(shell.archive_now().is_some_and(|a| a.items > 0 && a.bytes > 0), "victim: one who presses measure right after unlocking and is shown nothing: {:?}", shell.archive);
    assert!(!shell.counting && !shell.measure_next);
}

fn reads_a_chain(shell: &mut Shell) {
    shell.commit_settings(|s| {
        s.put_write(31337, app::key::Address([0x11; 20]), 0, vec!["http://127.0.0.1:9".into()]);
        s.audit_every = 300;
    }).expect("saved");
    shell.endpoints = app::chainx::nodes_of(&shell.settings);
    shell.machine.cli_alone = None;
    settle(shell);
}

fn idled(shell: Shell, start: f64, secs: f64) -> (Shell, usize) {
    let ctx = egui::Context::default();
    galeed_ui::skin::dress(&ctx);
    let (shell, i) = app::window::probe_idle(&ctx, shell, Place::Home, start, secs, false, 1180.0, 760.0);
    (shell, i.turns)
}

#[test]
fn a_home_with_no_ledger_is_not_woken_for_an_audit_that_never_starts() {
    if super::alone_in(module_path!(), "a_home_with_no_ledger_is_not_woken_for_an_audit_that_never_starts") {
        return;
    }
    super::vault_open();
    let ctx = egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    let base = std::env::temp_dir().join(format!("gl-no-ledger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    super::seated(&mut shell, &base);
    assert!(matches!(apply(&mut shell, Action::OpenHome { root: base.display().to_string() }), Applied::Homed { .. }));
    reads_a_chain(&mut shell);
    shell.machine.auto_lock = false;
    assert!(!shell.rooted && shell.next_reading_at(0.0).is_none(), "nothing is due where nothing may start");
    let (shell, _) = idled(shell, 1_000.0, 1.0);
    let (shell, short) = idled(shell, 1_002.0, 1.0);
    let (shell, long) = idled(shell, 1_004.0, 4.0);
    assert!(long <= short + 1, "victim: a judge's window left open, drawn twice a second for as long as it stands: {short} turns in one second, {long} in four");
    assert_eq!(shell.tasks.starts(Kind::Audit), 0);
    let mut shell = shell;
    shell.machine.auto_lock = true;
    shell.machine.auto_lock_secs = 900;
    assert!(shell.unlocked());
    let (shell, _) = idled(shell, 899.0, 2.5);
    assert!(!shell.unlocked(), "with it on, the window is woken to lock at its time; victim: one who left the desk");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_audit_still_starts_when_its_time_comes_and_the_window_is_woken_for_it() {
    if super::alone_in(module_path!(), "an_audit_still_starts_when_its_time_comes_and_the_window_is_woken_for_it") {
        return;
    }
    let mut shell = a_home("on-time");
    reads_a_chain(&mut shell);
    shell.rooted = true;
    land_a_report(&mut shell);
    let landed = shell.tasks.landed_at(Kind::Audit).expect("landed");
    assert_eq!(shell.next_reading_at(landed), Some(landed + 300.0), "the wake and the start are one moment");
    assert!(!shell.audit_due(landed + 299.9, 0.0) && shell.audit_due(landed + 300.0, 0.0));
    shell.audit_asked = Some(shell.book_mark);
    let before = shell.tasks.starts(Kind::Audit);
    let (shell, _) = idled(shell, landed + 298.0, 1.0);
    assert_eq!(shell.tasks.starts(Kind::Audit), before, "not a second early");
    let (mut shell, _) = idled(shell, landed + 299.0, 2.5);
    assert_eq!(shell.tasks.starts(Kind::Audit), before + 1, "victim: one whose ledger is no longer checked while the window stands idle");
    settle(&mut shell);
}
