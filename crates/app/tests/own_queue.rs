use app::action::{apply, Action, Applied};
use app::shell::Shell;
use galeed::json::Value;
use std::path::{Path, PathBuf};

fn short_root() -> PathBuf {
    let t = std::env::temp_dir();
    let base = if t.as_os_str().len() <= 40 { t } else { PathBuf::from("/tmp") };
    base.join(format!("glq-{}", std::process::id()))
}

fn opened(root: &Path) -> (Shell, PathBuf) {
    let _ = std::fs::remove_dir_all(root);
    let machine = root.join("m");
    assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(machine), user_home: None }), "the places");
    app::keybox::set_pin("27618394").expect("the vault opens");
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    let s = app::key::generate().expect("a fresh key");
    app::register::change(|reg| app::identity::add_existing(reg, &s, app::roles::Role::Judge, false, "")).expect("an identity");
    let at = root.join("h");
    let (row, seat) = app::register::now_row_listed().expect("the register").expect("an identity");
    let old = row.home(seat).expect("a seated home");
    app::register::change_listed(|reg| Ok(app::identity::rehome(reg, &old, &at))).expect("the register follows");
    assert!(shell.refresh_anchor().expect("the key reads back"), "the key is in the vault");
    let opening = apply(&mut shell, Action::OpenHome { root: at.display().to_string() });
    assert!(matches!(opening, Applied::Homed { .. }), "{opening:?}");
    let made = apply(&mut shell, Action::Genesis { statement: "一本账的开端".into() });
    assert!(matches!(made, Applied::Genesised { .. }), "{made:?}");
    shell.pen = app::auditx::pen_after(galeed::tokens::Label::Complete.as_str(), 1, &[]);
    shell.drain();
    (shell, std::fs::canonicalize(&at).expect("the home"))
}

fn settle(shell: &mut Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn signed_entry(seed: u8, seq: u64, entry_type: &str, body: &str) -> Vec<u8> {
    let k = galeed::cryptox::Privkey::from_bytes(&[seed; 32]).expect("a key");
    let six = vec![
        ("body".to_string(), galeed::json::read(body.as_bytes()).expect("a body")),
        ("entryType".to_string(), Value::Str(entry_type.into())),
        ("judge".to_string(), Value::Str(galeed::hexform::encode(&k.address()))),
        ("prev".to_string(), Value::Str(galeed::hexform::encode(&[0xab; 32]))),
        ("seq".to_string(), Value::Int(seq)),
        ("spec".to_string(), Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(&k, &galeed::json::canonical(&Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    let mut all = six;
    all.push(("sig".to_string(), Value::Str(galeed::hexform::encode(&signed.sig))));
    galeed::json::canonical(&Value::Obj(all)).expect("canonical")
}

#[test]
fn the_queue_on_this_desk() {
    let root = short_root();
    let (mut shell, home) = opened(&root);
    the_entry_just_written_counts_in_the_batch_before_its_table_lands(&mut shell, &home);
    an_owed_entry_recorded_anchored_joins_the_queue_again(&root);
    the_queue_key_refuses_what_is_owed_by_nobody(&mut shell, &home);
    an_anchor_through_the_door_whose_ledger_read_did_not_read_says_why(&mut shell, &home);
    let _ = std::fs::remove_dir_all(&root);
}

fn table_lands(shell: &mut Shell) {
    let on_disk = shell.home.as_ref().and_then(|h| h.ledger().ok()).and_then(|l| l.pile().ok()).map(|p| p.items.len()).unwrap_or(0);
    for _ in 0..5 {
        settle(shell);
        let _ = apply(shell, Action::ReadLedger);
        settle(shell);
        if shell.rows.as_ref().map(|(r, _)| r.len()) == Some(on_disk) {
            break;
        }
    }
    assert_eq!(shell.rows.as_ref().map(|(r, _)| r.len()), Some(on_disk), "the table landed with every entry on disk");
}

fn annotate(shell: &mut Shell, note: &str) -> String {
    match apply(shell, Action::Annotate { subject: String::new(), note_md: note.into() }) {
        Applied::Annotated(id) => id,
        other => panic!("written: {other:?}"),
    }
}

fn the_entry_just_written_counts_in_the_batch_before_its_table_lands(shell: &mut Shell, home: &Path) {
    let genesis: Vec<String> = shell.queue.items.iter().map(|q| q.id.clone()).collect();
    let (_, q) = app::queue::amend(&app::home::Home::bare(home.to_path_buf()), |q| q.seen_out(&genesis)).expect("amended");
    shell.queue = q;
    table_lands(shell);
    assert_eq!(app::onchain::batch_count_here(shell), 0, "nothing queued");
    let held = |shell: &Shell, id: &str| shell.rows.as_ref().expect("a table").0.iter().any(|r| r.id.eq_ignore_ascii_case(id));
    let first = annotate(shell, "写后即上链");
    assert!(shell.queue.has(&first) && !held(shell, &first), "queued as it was written, the table in hand without it");
    assert_eq!(app::onchain::batch_count_here(shell), 1, "the entry just written counts where the key is pressed");
    table_lands(shell);
    let second = annotate(shell, "再写一条");
    assert!(!held(shell, &second), "the table in hand without the second");
    let mixed = app::onchain::batch_count_here(shell);
    assert_eq!(mixed, 2, "both go in the one batch");
    table_lands(shell);
    assert_eq!(app::onchain::batch_count(shell), mixed, "as long as the batch once the table holds them all");
    assert_eq!(app::onchain::batch_count_here(shell), mixed);
}

fn an_owed_entry_recorded_anchored_joins_the_queue_again(root: &Path) {
    let d = root.join("requeue");
    std::fs::create_dir_all(&d).expect("the home");
    let home = app::home::Home::bare(d);
    let (a, b) = (format!("0x{}", "aa".repeat(32)), format!("0x{}", "bb".repeat(32)));
    let (_, first) = app::queue::amend(&home, |q| {
        let _ = q.push(&b, 1);
        q.seen_out(std::slice::from_ref(&b));
    })
    .expect("amended");
    assert!(first.anchored_here(&b) && !first.has(&b), "recorded as anchored, out of the queue");
    let q = app::onchain::requeue(&home, std::slice::from_ref(&a), std::slice::from_ref(&b), 2).expect("requeued");
    assert!(!q.anchored_here(&b) && q.has(&b), "owed again: its stale record dropped, queued");
}

fn the_queue_key_refuses_what_is_owed_by_nobody(shell: &mut Shell, home: &Path) {
    let hand = signed_entry(0x41, 1, "succession", r#"{"to":"0x2222222222222222222222222222222222222222","kind":"keyrotation","effective":0,"statement_md":""}"#);
    let past = signed_entry(0x41, 2, "annotation", r#"{"note_md":"past"}"#);
    let ledger = app::local::Ledger::open_or_create(home.join(galeed_store::places::LEDGER)).expect("the ledger");
    let id_of = |e: &[u8]| galeed::hexform::encode(&galeed::cryptox::sha256(e));
    for e in [&hand, &past] {
        let name = galeed_store::EntryName::parse(id_of(e).trim_start_matches("0x")).expect("an entry name");
        ledger.append(&name, e).expect("laid");
    }
    let before = shell.queue.len();
    let _ = apply(shell, Action::QueueEntry { id: id_of(&past) });
    settle(shell);
    assert_eq!(shell.queue.len(), before, "越位那一条不入队");
    assert!(!shell.queue.has(&id_of(&past)));
    let said = shell.faults.iter().map(|f| f.raw()).collect::<Vec<_>>().join("\n");
    assert!(said.contains(&format!("{} {}", app::retire::NOT_OWED, id_of(&past))), "与锚门同词,点名那一条:{said}");
    let _ = apply(shell, Action::QueueEntry { id: id_of(&hand) });
    settle(shell);
    assert!(shell.queue.has(&id_of(&hand)), "交接那一条照入队");
    assert_eq!(shell.queue.len(), before + 1);
}

#[test]
fn the_window_says_the_new_rules_in_both_languages() {
    use app::lang::{both, Key};
    assert_eq!(both(Key::ReviewLineageAttempts), ("未被接手的继任声明", "Declarations not taken up"));
    assert_eq!(both(Key::QualityRegistry), ("簿上继任声明", "Declarations on the book"));
    assert_eq!(both(Key::RefusalPanelExpires), ("有效期要在未来。", "The expiry must be in the future."));
    let (zh, en) = both(Key::RefusalSucceedCycle);
    assert!(zh.contains("什么也不绑") && en.contains("binds nothing"), "{zh} {en}");
    let (zh, en) = both(Key::RefusalNoPayoutRegistered);
    assert!(zh.contains("收款钱包") && en.contains("payout wallet"), "{zh} {en}");
    assert_eq!(both(Key::VerdictRungOutside), ("仅接受 {0} 至 {1} 阶", "Rungs {0} to {1} only"));
    assert_eq!(app::lang::filln(Key::VerdictRungOutside, &["2", "5"]).contains('2'), true, "下界进了句子");
}

fn an_anchor_through_the_door_whose_ledger_read_did_not_read_says_why(shell: &mut Shell, home: &Path) {
    shell.machine.cli_anchor = galeed_seal::machine::CliAnchor::Send;
    shell.queue = Default::default();
    shell.audit = None;
    assert!(shell.queue_uncovered_now(), "entries outside the queue that no reading says are on chain");
    let q = galeed_glue::door::Request { verb: "anchor".into(), home: home.display().to_string(), args: Vec::new() };
    assert!(matches!(app::door::turn_of(shell, &q), Ok(app::door::Turn::Follow)), "first the ledger is read");
    shell.door_followed = true;
    let f = app::door::turn_of(shell, &q).err().expect("read and still not whole: refused");
    shell.door_followed = false;
    assert_eq!(f.which(), Some(app::fault::Known::ScanRefused), "victim: one told the queue is empty while the ledger's entries never reach the chain: {f:?}");
    let galeed_glue::door::Reply::Refused { code, network, .. } = app::door::refused(&f) else { panic!("refused") };
    assert!(code == "SCAN_REFUSED" && network, "the read's own reason, in the network family: {code}");
}
