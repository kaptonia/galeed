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
