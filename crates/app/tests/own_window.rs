use app::action::{apply, Action, Applied};
use app::shell::Shell;
use galeed_ui::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static ONE: Mutex<()> = Mutex::new(());

fn short_root(tag: &str) -> PathBuf {
    let t = std::env::temp_dir();
    let base = if t.as_os_str().len() <= 40 { t } else { PathBuf::from("/tmp") };
    base.join(format!("glw-{tag}-{}", std::process::id()))
}

fn machine_root() -> PathBuf {
    short_root("machine")
}

static SETUP: std::sync::Once = std::sync::Once::new();

fn opened(tag: &str) -> Shell {
    SETUP.call_once(|| {
        let root = machine_root();
        let _ = std::fs::remove_dir_all(&root);
        assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(root.join("m")), user_home: None }), "the places");
        app::keybox::set_pin("27618394").expect("the vault opens");
        let s = app::key::generate().expect("a fresh key");
        app::register::change(|reg| app::identity::add_existing(reg, &s, app::roles::Role::Judge, false, "")).expect("an identity");
    });
    let ctx = egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    let at = machine_root().join(format!("h-{tag}"));
    let (row, seat) = app::register::now_row_listed().expect("the register").expect("an identity");
    let old = row.home(seat).expect("a seated home");
    app::register::change_listed(|reg| Ok(app::identity::rehome(reg, &old, &at))).expect("the register follows");
    assert!(shell.refresh_anchor().expect("the key reads back"), "the key is in the vault");
    let opening = apply(&mut shell, Action::OpenHome { root: at.display().to_string() });
    assert!(matches!(opening, Applied::Homed { .. }), "{opening:?}");
    let made = apply(&mut shell, Action::Genesis { statement: "一本账的开端".into() });
    assert!(matches!(made, Applied::Genesised { .. }), "{made:?}");
    shell.pen = app::auditx::pen_after(galeed::tokens::Label::Complete.as_str(), 1, &[]);
    settle(&mut shell);
    shell
}

fn settle(shell: &mut Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

struct Capture(Arc<Mutex<Vec<Vec<String>>>>);

fn texts_in(s: &egui::Shape, out: &mut Vec<String>) {
    match s {
        egui::Shape::Text(x) => out.push(x.galley.job.text.clone()),
        egui::Shape::Vec(v) => v.iter().for_each(|x| texts_in(x, out)),
        _ => {}
    }
}

impl egui::Plugin for Capture {
    fn debug_name(&self) -> &'static str {
        "own-window-capture"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        let mut frame = Vec::new();
        for c in &output.shapes {
            texts_in(&c.shape, &mut frame);
        }
        self.0.lock().unwrap().push(frame);
    }
}

fn held_read(go: Arc<AtomicBool>, then: app::work::Apply) -> impl FnOnce() -> app::work::Apply + Send + 'static {
    move || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !go.load(Ordering::SeqCst) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        then
    }
}

#[test]
fn a_window_not_shown_still_lands_this_desks_own_reads() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let shell = opened("unseen");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut w = app::window::UnseenProbe::new(shell);
    w.pass(&ctx, 0.1);
    let before = w.shell().desk.refusal_seq;
    let landed: app::work::Apply = Box::new(|s: &mut app::state::Shell| s.fail(app::actions::Refusal::named("landed-unseen".into())));
    let go = Arc::new(AtomicBool::new(true));
    assert!(w.shell().desk.reader.spawn(None, app::desk_task::Read::NetCheck, true, held_read(go, landed)), "the read starts");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while w.shell().desk.reader.busy() && std::time::Instant::now() < until {
        w.pass(&ctx, 0.01);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(!w.shell().desk.reader.busy(), "the read was landed in passes not drawn");
    assert_eq!(w.shell().desk.refusal_seq, before + 1, "and what it read is in the desk");
}

#[test]
fn the_status_line_says_this_desks_own_work_in_flight() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut shell = opened("status");
    let go = Arc::new(AtomicBool::new(false));
    assert!(shell.desk.reader.spawn(None, app::desk_task::Read::NotifySend, true, held_read(go.clone(), Box::new(|_: &mut app::state::Shell| {}))), "the read starts");
    let frames = Arc::new(Mutex::new(Vec::new()));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    ctx.add_plugin(Capture(frames.clone()));
    let steps = (0..6).map(|_| (0.1, Vec::new())).collect();
    let (mut shell, _) = app::window::probe_shell_input(&ctx, shell, app::nav::Place::Home, steps, 1180.0, 760.0);
    let said = app::lang::fill1(app::lang::Key::NavDoing, app::lang::t(app::lang::Key::SetPen));
    let last = frames.lock().unwrap().last().cloned().unwrap_or_default();
    assert!(last.contains(&said), "the status line says the desk's own work: {last:?}");
    go.store(true, Ordering::SeqCst);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell.desk.reader.busy() && std::time::Instant::now() < until {
        shell.desk.settle_reads();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app::window::desk_window::working_now(&shell.desk).is_empty(), "nothing of the desk's in flight once it landed");
}

#[test]
fn the_rail_back_to_a_view_lands_its_own_page_and_this_desk_follows() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut shell = opened("rail");
    shell.desk.nav.push(app::state::Page::Cases, app::desk_nav::Frame::Case("k".into()));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let place = app::nav::Place::View(app::nav::View::Cases, 0);
    let (shell, frames) = app::window::probe_rail_back(&ctx, shell, place, app::nav::View::Log, 1180.0, 760.0);
    assert!(!frames.is_empty(), "both rail items were pressed");
    let gone = app::lang::t(app::lang::Key::NavGone).to_string();
    for (i, (route, texts)) in frames.iter().enumerate() {
        assert!(!texts.contains(&gone), "frame {i}: no gone page drawn ({route}): {texts:?}");
    }
    assert_eq!(shell.desk.nav.top(shell.desk.page).map(|f| f.name()), None, "this desk's line is at the page's own list");
}

#[test]
fn a_handed_off_ledger_still_saves_its_nodes() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut shell = opened("nodes");
    let home = app::home::Home::bare(shell.home.as_ref().expect("a home").root().to_path_buf());
    let root = app::ledgerx::root_of(&home).expect("a root");
    let root: [u8; 32] = galeed::hexform::decode(&root).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).expect("hex32");
    let machine = app::home::machine_dir().expect("machine");
    let mut pens = galeed_seal::pens::read(&machine).expect("the list");
    pens.set(&galeed_seal::pens::key_of(&machine, &root).expect("key"), galeed_seal::handover::Pen::Handed { id: galeed_seal::handover::HandId([7; 16]), after: None });
    galeed_seal::pens::write(&machine, &pens).expect("written");
    match apply(&mut shell, Action::Annotate { subject: String::new(), note_md: "while handed".into() }) {
        Applied::Trouble(f) => assert!(f.said().starts_with("HANDED_OFF"), "{}", f.said()),
        other => panic!("an entry is refused by name: {other:?}"),
    }
    let saved = apply(&mut shell, Action::SetEndpoints { specs: "11155111=http://127.0.0.1:9/".into() });
    assert!(!matches!(saved, Applied::Trouble(_)), "the nodes are saved: {saved:?}");
    assert!(shell.settings.endpoints().iter().any(|e| e.contains("127.0.0.1:9")), "{:?}", shell.settings.endpoints());
}

#[test]
fn the_cap_on_questions_per_node_is_kept_with_the_nodes_and_read_alike_by_every_road() {
    use galeed_chain::action::{asks_cap, take_asks_cap, ASKS_DEFAULT};
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut shell = opened("log-asks");
    let home = app::home::Home::bare(shell.home.as_ref().expect("a home").root().to_path_buf());
    let saved = apply(&mut shell, Action::SetEndpoints { specs: "11155111=http://127.0.0.1:9/".into() });
    assert!(!matches!(saved, Applied::Trouble(_)), "the nodes are saved: {saved:?}");
    for n in [0u64, 1001] {
        assert!(matches!(apply(&mut shell, Action::SetLogAsks { n }), Applied::Trouble(_)), "{n} is refused");
    }
    assert_eq!(app::settings::Settings::read(&home).expect("read").log_asks, None, "nothing outside the bounds is kept");
    assert_eq!(shell.settings.log_asks(), ASKS_DEFAULT, "the default until one is set");
    for n in [1u64, 1000, 7] {
        assert!(matches!(apply(&mut shell, Action::SetLogAsks { n }), Applied::LogAsks(m) if m == n), "{n} is taken");
    }
    assert_eq!(asks_cap(), 7, "the window and the door read this process's value");
    let kept = app::settings::Settings::read(&home).expect("read");
    assert_eq!(kept.log_asks, Some(7), "kept in the home's settings");
    assert!(kept.endpoints().iter().any(|e| e.contains("127.0.0.1:9")), "beside the nodes: {:?}", kept.endpoints());
    assert_eq!(kept.ground().log_asks, Some(7), "the credential's reading of the home sees the same number");
    take_asks_cap(ASKS_DEFAULT);
    let _ = app::chainx::nodes_of(&kept);
    assert_eq!(asks_cap(), 7, "the family's reads take it with the node table");
}
