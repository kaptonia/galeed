use galeed::json::Value;

#[test]
fn a_frame_settles_only_the_first_chains_row_and_one_with_nothing_to_settle_writes_nothing() {
    const FIRST: u64 = 1;
    const ADDED: u64 = 10;
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
    let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    crate::action::start(&mut sh);
    super::follow(&mut sh);
    let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
    sh.commit_settings(|s| s.put_write(FIRST, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
    let signer = sh.desk.signer().expect("the desk signs as the open seat");
    let (root, dir) = crate::publish::ledger_at(&d, &me).expect("the seat's ledger");
    let body = Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), Value::Str("the start".into()))]);
    let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: crate::publish::signing_key(&d, &signer).expect("the seat's key"), root, dir, entry_type: galeed::body::GENESIS, body });
    let v = minted.get(galeed_cli::names::K_ENTRY_ID).and_then(Value::as_str).expect("minted").to_ascii_lowercase();
    super::hand_over(&mut sh);
    let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
    let (_, q) = crate::queue::amend(&home, |q| {
        let _ = q.push_on(&v, FIRST, 1);
        let _ = q.push_on(&v, ADDED, 1);
    })
    .expect("queued on both chains");
    sh.queue = q;
    use galeed::tokens::Key;
    let anchor = Value::Obj(vec![(Key::ChainId.as_str().into(), Value::Int(FIRST)), (Key::Tx.as_str().into(), Value::Str(format!("0x{}", "ab".repeat(32))))]);
    let counted = Value::Obj(vec![(Key::EntryId.as_str().into(), Value::Str(v.clone())), (Key::Anchors.as_str().into(), Value::Arr(vec![anchor]))]);
    crate::audit::keep(&d, &me, &Value::Obj(vec![(Key::Anchored.as_str().into(), Value::Arr(vec![counted]))])).expect("the reading counts it");
    sh.desk.ledger = Some(crate::ledger::read(&d, &me));
    assert!(sh.desk.ledger.as_ref().and_then(|l| l.rows().ok()).is_some_and(|rows| rows.iter().any(|r| r.entry_id.eq_ignore_ascii_case(&v) && r.lamp == crate::ledger::Lamp::Ok)), "the row is lit");
    let marks = (sh.book_mark, sh.rows_gen);
    super::hand_over(&mut sh);
    assert!(sh.queue.step_on(&v, FIRST).is_none() && sh.queue.step_on(&v, ADDED).is_some(), "the first chain's row is settled, the added chain's is still owed there");
    assert_ne!((sh.book_mark, sh.rows_gen), marks, "a settle that took a row out moves the marks");
    let file = home.dir(crate::home::Slot::Settings).join(crate::queue::FILE);
    let disk = || (std::fs::read(&file).expect("the queue file"), std::fs::metadata(&file).and_then(|m| m.modified()).expect("its time"));
    let (marks, before) = ((sh.book_mark, sh.rows_gen), disk());
    for _ in 0..3 {
        super::hand_over(&mut sh);
    }
    assert_eq!((sh.book_mark, sh.rows_gen), marks, "nothing on the first chain to settle: the marks stay");
    assert_eq!(disk(), before, "and the queue file is not written");
}

#[test]
fn an_entry_the_background_already_anchored_is_not_owed_and_says_nothing_red() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x3cu8; 16], "judge");
    let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    crate::action::start(&mut sh);
    super::follow(&mut sh);
    let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
    sh.commit_settings(|s| s.put_write(1, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the writing chain");
    let signer = sh.desk.signer().expect("the desk signs as the open seat");
    let (root, dir) = crate::publish::ledger_at(&d, &me).expect("the seat's ledger");
    let body = Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), Value::Str("the start".into()))]);
    let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: crate::publish::signing_key(&d, &signer).expect("the seat's key"), root, dir, entry_type: galeed::body::GENESIS, body });
    let id = minted.get(galeed_cli::names::K_ENTRY_ID).and_then(Value::as_str).expect("minted").to_ascii_lowercase();
    let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
    crate::queue::amend(&home, |q| q.push(&id, 1)).expect("the background queues its own entry");
    crate::queue::settle(&home, std::slice::from_ref(&id), true, None).expect("and anchors it, on disk");
    assert!(!sh.queue.has(&id) && !sh.queue.anchored_here(&id), "the window still holds the queue as it was before");
    let before = sh.faults.len();
    super::hand_over(&mut sh);
    let said: Vec<String> = sh.faults[before..].iter().map(|f| f.said().to_string()).collect();
    assert!(said.is_empty(), "victim: one whose key change went through, told in red that the entry is on chain already and not to queue it again: {said:?}");
    assert!(sh.queue.anchored_here(&id) && !sh.queue.has(&id), "the window's queue has caught up with the disk");
    match crate::action::apply(&mut sh, crate::action::Action::QueueEntry { id: id.clone() }) {
        crate::action::Applied::Trouble(f) => assert_eq!(f.which(), Some(crate::fault::Known::AlreadyAnchored), "pressed by hand it is still refused by that name"),
        other => panic!("{other:?}"),
    }
}
