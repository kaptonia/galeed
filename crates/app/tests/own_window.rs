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
        app::desk_port::install();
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
    shell.desk.settle_reads();
    while (!shell.tasks.flying().is_empty() || shell.desk.reader.busy()) && std::time::Instant::now() < until {
        shell.drain();
        shell.desk.settle_reads();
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
    assert!(w.shell().desk.reader.spawn(None, app::desk_task::Read::NetCheck, false, true, held_read(go, landed)), "the read starts");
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
    let nothing = || -> app::work::Apply { Box::new(|_: &mut app::state::Shell| {}) };
    assert!(shell.desk.reader.spawn(None, app::desk_task::Read::ArchiveExport, true, true, held_read(go.clone(), nothing())), "the read starts");
    assert!(shell.desk.reader.spawn(None, app::casepost::READ, false, true, held_read(go.clone(), nothing())), "and the letters are taken beside it");
    let frames = Arc::new(Mutex::new(Vec::new()));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    ctx.add_plugin(Capture(frames.clone()));
    let steps = (0..6).map(|_| (0.1, Vec::new())).collect();
    let (mut shell, _) = app::window::probe_shell_input(&ctx, shell, app::nav::Place::Home, steps, 1180.0, 760.0);
    let said = app::lang::fill1(app::lang::Key::NavDoing, app::lang::t(app::desk_task::Read::ArchiveExport.word()));
    let last = frames.lock().unwrap().last().cloned().unwrap_or_default();
    assert!(last.contains(&said), "the status line says the desk's own work, and that alone: {last:?}");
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

#[test]
fn a_current_binding_no_producer_can_seal_to_or_held_elsewhere_is_named_in_the_ledger_check_and_not_on_the_home_page() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut shell = opened("bind-point");
    let corpus = |case: &str| {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance/evidence-corpus2/audits").join(case);
        galeed::json::read_open(&std::fs::read(at).unwrap()).map(|v| galeed_evidence::pick(&v))
    };
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let said = |k: app::lang::Key| app::lang::t(k).to_string();
    shell.desk.seat = app::state::SEATS[0];
    let old = corpus("a057_v1_recipient_at_top.json").unwrap();
    assert!(matches!(&old, galeed_evidence::Pick::One(b) if !b.recipient_form()), "{old:?}");
    shell.desk.bind_pick = Some(Ok(old));
    shell.desk.bind_held = None;
    assert_eq!(app::keybind::point(&shell.desk), app::keybind::Point::Unusable);
    let (back, r) = app::window::probe_face(&ctx, shell, app::nav::Place::Home, 1180.0, 760.0);
    assert!(!r.texts.contains(&said(app::lang::Key::BindUnusable)) && !r.texts.contains(&said(app::lang::Key::BindTitle)), "the home page carries no binding card: {:?}", r.texts);
    let (back, r) = app::window::probe_face(&ctx, back, app::nav::Place::View(app::nav::View::Log, app::nav::tab::LOG_HEALTH), 1180.0, 1600.0);
    assert!(r.texts.contains(&said(app::lang::Key::BindUnusable)), "the ledger check names the form-outside current binding: {:?}", r.texts);
    let mut shell = back;
    let recorded = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/audit-j.json");
    let formed = galeed_evidence::pick(&galeed::json::read_open(&std::fs::read(recorded).unwrap()).unwrap());
    assert!(matches!(&formed, galeed_evidence::Pick::One(b) if galeed_evidence::usable(b.recipient()).is_ok()), "{formed:?}");
    let galeed_evidence::Pick::One(b) = &formed else { unreachable!() };
    let theirs = b.recipient().to_string();
    shell.desk.bind_pick = Some(Ok(formed.clone()));
    shell.desk.bind_held = Some(Vec::new());
    assert_eq!(app::keybind::point(&shell.desk), app::keybind::Point::Elsewhere);
    let (back, r) = app::window::probe_face(&ctx, shell, app::nav::Place::Home, 1180.0, 760.0);
    assert!(!r.texts.contains(&said(app::lang::Key::BindElsewhere)), "the home page carries no binding card: {:?}", r.texts);
    let (back, r) = app::window::probe_face(&ctx, back, app::nav::Place::View(app::nav::View::Log, app::nav::tab::LOG_HEALTH), 1180.0, 1600.0);
    assert!(r.texts.contains(&said(app::lang::Key::BindElsewhere)), "the ledger check names a current binding whose key is not here: {:?}", r.texts);
    let mut shell = back;
    shell.desk.bind_held = Some(vec![theirs]);
    assert_eq!(app::keybind::point(&shell.desk), app::keybind::Point::Held);
    let (_, r) = app::window::probe_face(&ctx, shell, app::nav::Place::View(app::nav::View::Log, app::nav::tab::LOG_HEALTH), 1180.0, 1600.0);
    assert!(!r.texts.iter().any(|t| *t == said(app::lang::Key::BindElsewhere) || *t == said(app::lang::Key::BindUnusable)), "held here: nothing to say: {:?}", r.texts);
}

fn bound_and_audited(tag: &str, theirs: bool) -> Shell {
    let mut shell = opened(tag);
    let home = app::home::Home::bare(shell.home.as_ref().expect("a home").root().to_path_buf());
    let root = app::ledgerx::root_of(&home).expect("a root");
    let root: [u8; 32] = galeed::hexform::decode(&root).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).expect("hex32");
    let machine = app::home::machine_dir().expect("machine");
    let mut pens = galeed_seal::pens::read(&machine).expect("the list");
    pens.set(&galeed_seal::pens::key_of(&machine, &root).expect("key"), galeed_seal::handover::Pen::Holds { took: None });
    galeed_seal::pens::write(&machine, &pens).expect("this machine holds the pen again");
    shell.desk.seat = app::state::SEATS[0];
    let me = shell.anchor.expect("a signing key").hex();
    shell.desk.work_as(&me);
    let data = shell.desk.data.clone();
    let signer = shell.desk.signer().expect("the open seat signs");
    let recipient = if theirs { galeed::cryptox::AgeIdentity::generate().recipient() } else { app::keybind::receiving(signer.account(), true).expect("this identity's own").recipient() };
    app::keybox::unlock("27618394").expect("the vault opens");
    let key = app::publish::signing_key(&data, &signer).expect("the seat's key");
    let (root, dir) = app::publish::ledger_at(&data, signer.account()).expect("the seat's ledger");
    let body = galeed_cli::v1::keybinding_body(&recipient, 1_790_000_000).expect("a §3.2 recipient");
    let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::KEYBINDING, body });
    assert!(minted.get("ok") == Some(&galeed::json::Value::Bool(true)), "the binding is written: {minted:?}");
    let items = shell.home.as_ref().expect("a home").ledger().expect("the ledger").pile().expect("the pile").items;
    let author = items.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).expect("a genesis").author;
    let record = |i: usize, b: &Vec<u8>| {
        galeed::json::Value::Obj(vec![
            ("blockNumber".into(), galeed::json::Value::Int(i as u64 + 1)),
            ("blockTimestamp".into(), galeed::json::Value::Int(1_789_000_000 + i as u64)),
            ("chainId".into(), galeed::json::Value::Int(11_155_111)),
            ("entry".into(), galeed::json::Value::Str(galeed::hexform::encode(b))),
            ("hash".into(), galeed::json::Value::Str(galeed::hexform::encode(&galeed::cryptox::sha256(b)))),
            ("sender".into(), galeed::json::Value::Str(author.clone())),
            ("tx".into(), galeed::json::Value::Str(format!("0x{}", format!("{:02x}", i + 1).repeat(32)))),
            ("verdict".into(), galeed::json::Value::Str("counted".into())),
        ])
    };
    let window = galeed::json::Value::Obj(vec![
        ("chainId".into(), galeed::json::Value::Int(11_155_111)),
        ("fromBlock".into(), galeed::json::Value::Int(0)),
        ("registries".into(), galeed::json::Value::Arr(vec![galeed::json::Value::Str(format!("0x{}", "5d".repeat(20)))])),
        ("senders".into(), galeed::json::Value::Arr(vec![galeed::json::Value::Str(author.clone())])),
        ("toBlock".into(), galeed::json::Value::Int(items.len() as u64 + 1)),
    ]);
    let fragment = galeed::json::Value::Obj(vec![
        ("anchors".into(), galeed::json::Value::Arr(items.iter().enumerate().map(|(i, b)| record(i, b)).collect())),
        ("basis".into(), galeed::json::Value::Obj(vec![("chains".into(), galeed::json::Value::Arr(vec![window]))])),
    ]);
    shell.desk.read_ledger();
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (mut shell, _) = app::window::probe_face(&ctx, shell, app::nav::Place::Home, 1180.0, 760.0);
    settle(&mut shell);
    let pile = items.clone();
    assert!(matches!(shell.tasks.spawn(app::task::Kind::Audit, move || app::audit::audited(&pile, &fragment, Vec::new(), 0, false)), app::task::Spawned::Started), "the self-audit starts");
    shell.audit_asked = Some(shell.book_mark);
    settle(&mut shell);
    assert!(shell.audit.as_ref().is_some_and(|a| a.mark == shell.book_mark), "the self-audit landed");
    shell
}

#[test]
fn a_current_binding_held_elsewhere_is_named_on_the_checklist_once_the_self_audit_lands_with_no_ledger_page_drawn_and_never_on_the_home_page() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let said = |k: app::lang::Key| app::lang::t(k).to_string();
    let shell = bound_and_audited("bind-elsewhere", true);
    assert!(shell.desk.bind_pick.is_none(), "no page has been drawn: nothing settled yet");
    let (shell, home) = app::window::probe_face(&ctx, shell, app::nav::Place::Home, 1180.0, 760.0);
    assert!(!home.texts.contains(&said(app::lang::Key::BindElsewhere)), "the home page carries no binding card: {:?}", home.texts);
    assert_eq!(app::keybind::point(&shell.desk), app::keybind::Point::Elsewhere, "settled without the ledger page · pick {:?} · audit {:?}", shell.desk.bind_pick, shell.audit.as_ref().map(|a| (a.label.clone(), a.mark, shell.book_mark)));
    let (_, about) = app::window::probe_face(&ctx, shell, app::nav::Place::Settings(app::nav::Section::About), 1180.0, 760.0);
    assert!(about.texts.contains(&said(app::lang::Key::BindElsewhere)), "the checklist row is the red one that says why: {:?}", about.texts);
    assert!(!about.texts.contains(&said(app::lang::Key::U4ChainUnread)), "not 'the chain is unread': {:?}", about.texts);
    let shell = bound_and_audited("bind-held", false);
    let (shell, about) = app::window::probe_face(&ctx, shell, app::nav::Place::Settings(app::nav::Section::About), 1180.0, 760.0);
    assert_eq!(app::keybind::point(&shell.desk), app::keybind::Point::Held);
    assert!(!about.texts.iter().any(|t| *t == said(app::lang::Key::BindElsewhere) || *t == said(app::lang::Key::BindUnusable)), "held here: nothing to say: {:?}", about.texts);
}

#[test]
fn the_desks_own_work_names_the_key_that_started_it_at_the_bottom_left() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let shell = opened("words");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let (mut shell, _) = app::window::probe_desk_rail(&ctx, shell, &["AcceptSeat"], 1180.0, 760.0);
    settle(&mut shell);
    let (_, said) = app::window::probe_desk_rail(&ctx, shell, &["AcceptSeat", "Withdraw", "RosterPublish"], 1180.0, 760.0);
    let want = [app::lang::Key::OffersAccept, app::lang::Key::WalletWithdraw, app::lang::Key::RosterPublish];
    for ((word, rail), key) in said.iter().zip(want) {
        assert_eq!(*word, key, "the word is the key's own");
        assert_eq!(*rail, app::lang::fill1(app::lang::Key::NavDoing, app::lang::t(key)), "the bottom left says it");
    }
}

#[test]
fn the_network_page_reads_gas_on_each_chain_this_key_has_no_reading_on() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    use galeed_seal::ground::{Chain, Standing};
    let mut shell = opened("gas-auto");
    shell.settings.put_write(777_001, app::key::Address([0x11; 20]), 0, Vec::new());
    shell.settings.put_chain(Chain::new(777_002, Standing::Earlier, [0x22; 20], 0));
    let who = shell.anchor.expect("a signing key");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let place = app::nav::Place::Settings(app::nav::Section::Network);
    let enter = |s: Shell| -> Shell {
        let (mut s, _) = app::window::probe_face(&ctx, s, place, 1180.0, 4000.0);
        settle(&mut s);
        s
    };
    let held = |s: &Shell, chain: u64, w: &app::key::Address| s.chain_gas.of(chain, w).cloned();
    shell.chain_gas.landed(who, 777_002, app::chainpages::Gas::Held(5));
    let mut shell = enter(shell);
    assert_eq!(held(&shell, 777_002, &who), Some(app::chainpages::Gas::Held(5)), "every chain read for this key: no read");
    shell.settings.put_chain(Chain::new(777_003, Standing::Earlier, [0x33; 20], 0));
    let mut shell = enter(shell);
    assert!(matches!(held(&shell, 777_003, &who), Some(app::chainpages::Gas::Failed(_))), "a chain added after the first reading is read on entering");
    shell.chain_gas.landed(who, 777_002, app::chainpages::Gas::Held(9));
    let mut shell = enter(shell);
    assert_eq!(held(&shell, 777_002, &who), Some(app::chainpages::Gas::Held(9)), "a read that failed is a reading: no read again");
    shell.settings.put_write(777_002, app::key::Address([0x22; 20]), 0, Vec::new());
    shell.settings.put_chain(Chain::new(777_001, Standing::Earlier, [0x11; 20], 0));
    assert_eq!(shell.settings.chain_id(), Some(777_002), "the writing chain moved");
    let mut shell = enter(shell);
    assert!(held(&shell, 777_001, &who).is_some(), "the old writing chain is read once it is no longer the writing chain");
    let other = app::key::Address([0x44; 20]);
    shell.anchor = Some(other);
    let shell = enter(shell);
    assert!(held(&shell, 777_001, &other).is_some() && held(&shell, 777_003, &other).is_some(), "another key's chains are read for that key");
}

#[test]
fn the_ledger_fetch_names_its_own_key_at_the_bottom_left() {
    assert_eq!(app::desk_task::Read::ExitRetrieve.word(), app::lang::Key::DoFetchLedger);
}

#[test]
fn a_row_that_takes_a_file_or_a_folder_says_so_on_its_key() {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 200.0));
    for (kind, key) in [(app::platform::Pick::File, app::lang::Key::PickFile), (app::platform::Pick::Folder, app::lang::Key::PickFolder), (app::platform::Pick::FileOrFolder, app::lang::Key::PickEither)] {
        let mut slot = String::new();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let _ = app::window::desk::pick_inline(ui, &mut slot, kind, "-");
            });
            texts.clear();
            out.shapes.iter().for_each(|c| texts_in(&c.shape, &mut texts));
        }
        assert!(texts.iter().any(|x| x == app::lang::t(key)), "{kind:?}: {texts:?}");
    }
}

#[test]
fn a_fee_or_a_balance_is_said_in_eth_only_on_a_chain_whose_coin_is_eth() {
    use galeed_cli::names as n;
    for (chain, eth) in [(777_777u64, false), (11_155_111, true)] {
        let face = galeed_cli::cmd::refused(galeed_cli::codes::Reason::Funds, vec![(n::K_HAVE, galeed_cli::cmd::s("1000000000000000")), (n::K_NEED, galeed_cli::cmd::s("2000000000000000")), (n::K_CHAIN, galeed::json::Value::Int(chain))]);
        let said = galeed_cli::codes::said_by(&face).expect("a refusal said");
        let (_, detail) = app::window::desk::refusal_parts(&app::actions::Refusal::named(said));
        let detail = detail.expect("the amounts are told");
        assert!(detail.contains("0.002") && detail.contains("0.001"), "{detail}");
        assert_eq!(detail.contains("ETH"), eth, "chain {chain}: {detail}");
        for s in [app::moves::Settled::Short { held: 1_000_000_000_000_000, cost: 2_000_000_000_000_000 }, app::moves::Settled::Sent { value: 1_000_000_000_000_000, to: "0x01".into(), tx: "0x02".into() }] {
            let toast = app::moves::settled_said(&galeed::json::canonical(&app::moves::settled_on(&s, chain)).unwrap());
            assert!(!toast.is_empty() && toast.contains("0.001"), "{toast}");
            assert_eq!(toast.contains("ETH"), eth, "chain {chain}: {toast}");
        }
        assert_eq!(app::own::gas_said(Some(chain), "1.5").contains("ETH"), eth);
    }
}

#[test]
fn a_send_through_the_homes_funnel_that_lands_voids_that_chains_gas_and_the_window_reads_it_again() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    use galeed_seal::ground::{Chain, Standing};
    struct Landed;
    impl galeed_chain::rpc::Endpoint for Landed {
        fn call(&mut self, m: &str, _: &galeed_chain::json::Value) -> Result<galeed_chain::wire::W, galeed_chain::rpc::Trouble> {
            let t: &[u8] = match m {
                "eth_getTransactionReceipt" => br#"{"status":"0x1","blockNumber":"0x20"}"#,
                _ => b"\"0x20\"",
            };
            Ok(galeed_chain::wire::parse(t).unwrap())
        }
        fn name(&self) -> String {
            "landed".into()
        }
        fn place(&self) -> String {
            "landed".into()
        }
    }
    let mut shell = opened("gas-spent");
    shell.settings.put_write(777_011, app::key::Address([0x11; 20]), 0, Vec::new());
    shell.settings.put_chain(Chain::new(777_012, Standing::Earlier, [0x22; 20], 0));
    let who = shell.anchor.expect("a signing key");
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let place = app::nav::Place::Settings(app::nav::Section::Network);
    let (mut shell, _) = app::window::probe_face(&ctx, shell, place, 1180.0, 4000.0);
    settle(&mut shell);
    shell.chain_gas.landed(who, 777_012, app::chainpages::Gas::Held(5));
    let before = shell.tasks.starts(app::task::Kind::ChainGas);
    let _ = galeed_chain::settle::spent();
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let nodes = galeed_chain::endpoints::Nodes::new(|name| (name.to_string(), Ok(Box::new(Landed) as Box<dyn galeed_chain::rpc::Endpoint + Send>)));
    let eps = galeed_chain::endpoints::Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":777012,"endpoints":["a","b"]}]}"#).unwrap();
    let landed = galeed_chain::settle::confirm(&nodes, &eps, 777_012, &[format!("0x{}", "ab".repeat(32))], std::time::Duration::ZERO, &[], None);
    assert!(matches!(landed.0, galeed_chain::send::Confirm::Included { .. }), "{landed:?}");
    let (mut shell, _) = app::window::probe_face(&ctx, shell, place, 1180.0, 4000.0);
    assert_eq!(shell.tasks.starts(app::task::Kind::ChainGas), before + 1, "one read of the gas once the send landed");
    settle(&mut shell);
    assert!(shell.chain_gas.of(777_012, &who).is_some_and(|g| *g != app::chainpages::Gas::Held(5)), "read again: {:?}", shell.chain_gas.of(777_012, &who));
}
