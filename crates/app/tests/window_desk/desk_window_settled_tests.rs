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

fn seated_with_one_entry(tag: u8) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, crate::shell::Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[tag; 16], "judge");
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
    sh.book_changed();
    super::follow(&mut sh);
    super::follow(&mut sh);
    (turn, d, me, sh, id)
}

fn counting(id: &str) -> Value {
    use galeed::tokens::Key;
    let anchor = Value::Obj(vec![(Key::ChainId.as_str().into(), Value::Int(1)), (Key::Tx.as_str().into(), Value::Str(format!("0x{}", "ab".repeat(32))))]);
    let row = Value::Obj(vec![(Key::EntryId.as_str().into(), Value::Str(id.into())), (Key::Anchors.as_str().into(), Value::Arr(vec![anchor]))]);
    Value::Obj(vec![("label".into(), Value::Str("COMPLETE".into())), (Key::Anchored.as_str().into(), Value::Arr(vec![row]))])
}

#[test]
fn an_audit_of_the_home_that_lands_makes_the_desk_read_nothing_again_and_a_new_entry_does() {
    let (_turn, _d, _me, mut sh, _) = seated_with_one_entry(0x51);
    let reads = || crate::state::reads::LEDGER_READS.with(std::cell::Cell::get);
    let before = (sh.desk.rereads, reads());
    sh.stale_rows();
    super::follow(&mut sh);
    assert_eq!((sh.desk.rereads, reads()), before, "victim: a judge with a thousand records whose idle window reads and verifies the whole ledger again every five minutes");
    sh.book_changed();
    super::follow(&mut sh);
    assert_eq!(sh.desk.rereads, before.0 + 1, "the ledger moved: read again");
}

#[test]
fn a_self_audit_stands_while_nothing_it_reads_moved_and_is_run_again_when_the_line_or_the_ledger_did() {
    let (_turn, d, me, mut sh, id) = seated_with_one_entry(0x52);
    let s = &mut sh.desk;
    (s.audit.on, s.audit.last) = (s.audit_ground(), 77);
    assert!(s.audit.on.is_some());
    s.audit.took(counting(&id));
    s.reread();
    assert_eq!((s.audit.last, s.audit.report.is_some()), (77, true), "victim: whoever opens the window and waits out the same scan twice");
    s.audit.says = Some("unread".into());
    s.reread();
    assert_eq!((s.audit.last, s.audit.report.is_some()), (0, false), "one that failed is tried again");
    (s.audit.on, s.audit.last) = (s.audit_ground(), 78);
    s.audit.took(counting(&id));
    let home = crate::endpoints::family_home(&d, &me).expect("the home");
    crate::settings::Settings::amend(&home, |x| x.put_write(1, crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").unwrap(), 0, vec!["http://127.0.0.1:8/".to_string()])).expect("another node");
    s.reread();
    assert_eq!(s.audit.last, 0, "another node: read again");
    let audited = |sh: &mut crate::shell::Shell| {
        let s = &mut sh.desk;
        (s.audit.on, s.audit.last) = (s.audit_ground(), 79);
        s.audit.took(counting(&id));
    };
    audited(&mut sh);
    sh.gas_epoch += 1;
    super::follow(&mut sh);
    assert_eq!(sh.desk.audit.last, 79, "the desk read again for a cause that is not the ledger's: the audit stands");
    audited(&mut sh);
    let _ = sh.queue.push(&format!("0x{}", "e7".repeat(32)), 1);
    super::follow(&mut sh);
    assert_eq!(sh.desk.audit.last, 0, "victim: a judge whose record just landed and whose self-audit went on saying it waits: what is owed moved, so it is read again at once");
}

#[test]
fn the_lamps_follow_an_audit_that_lands_after_the_ledger_was_read() {
    let (_turn, d, me, mut sh, id) = seated_with_one_entry(0x53);
    let lamp = |s: &crate::state::Shell| s.ledger.as_ref().and_then(|l| l.rows().ok()).and_then(|r| r.iter().find(|r| r.entry_id.eq_ignore_ascii_case(&id))).map(|r| r.lamp);
    assert_ne!(lamp(&sh.desk), Some(crate::ledger::Lamp::Ok));
    crate::audit::keep(&d, &me, &counting(&id)).expect("kept");
    sh.desk.audit.took(counting(&id));
    sh.desk.lamps_follow_audit();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while lamp(&sh.desk) != Some(crate::ledger::Lamp::Ok) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(10));
        sh.desk.settle_reads();
    }
    assert_eq!(lamp(&sh.desk), Some(crate::ledger::Lamp::Ok), "victim: a judge without evidence kits, told on the home page that every record waits while the self-audit found them all on chain");
}

type Asked = std::sync::Arc<std::sync::Mutex<Vec<(std::time::Instant, String)>>>;

fn slow_node(each: std::time::Duration) -> (String, Asked) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let asked = Asked::default();
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let kept = kept.clone();
            std::thread::spawn(move || {
                let (mut s, mut raw, mut buf) = (s, Vec::new(), [0u8; 4096]);
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if body.len() >= len {
                        break body.to_string();
                    }
                };
                let one = |q: &Value| {
                    let id = q.get("id").map(galeed::json::canonical_text).unwrap_or_else(|| "1".into());
                    let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                    let result = match method.as_str() {
                        "eth_chainId" => "\"0x1\"".to_string(),
                        "eth_blockNumber" => "\"0x2000000\"".to_string(),
                        "eth_getBlockByNumber" => format!(r#"{{"hash":"0x{0}","number":"0x2000000","timestamp":"0x6a000000","transactions":[]}}"#, "0a".repeat(32)),
                        "eth_getLogs" => "[]".to_string(),
                        _ => "\"0x\"".to_string(),
                    };
                    kept.lock().unwrap().push((std::time::Instant::now(), method));
                    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
                };
                let answer = match galeed::json::read_open(body.as_bytes()).unwrap_or(Value::Null) {
                    Value::Arr(a) => format!("[{}]", a.iter().map(one).collect::<Vec<_>>().join(",")),
                    q => one(&q),
                };
                std::thread::sleep(each);
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes());
            });
        }
    });
    (url, asked)
}

#[test]
fn a_node_change_a_seat_change_and_a_lock_stop_the_self_audit_under_way_and_nothing_of_it_is_kept() {
    use std::time::{Duration, Instant};
    let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
    for (tag, what) in [(0x54u8, "whole"), (0x55, "nodes"), (0x56, "seat"), (0x57, "lock")] {
        let (_turn, d, me, mut sh, _) = seated_with_one_entry(tag);
        let ((a, on_a), (b, on_b)) = (slow_node(Duration::from_millis(800)), slow_node(Duration::from_millis(800)));
        sh.commit_settings(|s| s.put_write(1, registry, 0, vec![a.clone(), b.replace("127.0.0.1", "localhost")])).expect("two slow nodes");
        super::follow(&mut sh);
        (sh.desk.audit.last, sh.desk.home_rooted) = (0, true);
        let _ = crate::audit::forget(&d, &me);
        sh.desk.audit_tick(1_800_000_000, None);
        assert!(sh.desk.audit.running(), "{what}: under way");
        let asked = || on_a.lock().unwrap().len() + on_b.lock().unwrap().len();
        let until = Instant::now() + Duration::from_secs(20);
        while asked() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        match what {
            "whole" => {}
            "nodes" => {
                sh.commit_settings(|s| s.put_write(1, registry, 0, vec!["http://127.0.0.1:9/".to_string(), "http://localhost:9/".to_string()])).expect("other nodes");
                super::follow(&mut sh);
            }
            "seat" => sh.desk.work_as("0x1111111111111111111111111111111111111111"),
            _ => sh.desk.lock(),
        }
        std::thread::sleep(Duration::from_millis(400));
        let then = asked();
        let until = Instant::now() + if what == "whole" { Duration::from_secs(20) } else { Duration::from_secs(3) };
        while (what != "whole" || asked() < then + 2) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let more = asked() - then;
        println!("{what}: {then} asked, then {more} more");
        if what == "whole" {
            assert!(more >= 2, "left alone it goes on asking: {more}");
            continue;
        }
        assert_eq!(more, 0, "{what}; victim: one whose window goes on asking nodes for an answer it will throw away: {:?}", on_a.lock().unwrap().iter().map(|(_, m)| m.clone()).collect::<Vec<_>>());
        assert!(!sh.desk.audit.running() && sh.desk.audit.says.is_none(), "{what}: stopped is no failure");
        assert!(crate::audit::last(&d, &me).is_none(), "{what}: nothing half read is kept");
        assert_eq!(sh.desk.audit.last, 0, "{what}: and it is due again as soon as it may run");
    }
}

#[test]
fn the_pages_that_say_how_the_self_audit_ended_do_not_say_complete_while_a_node_does_not_answer() {
    use crate::lang::{t, Key};
    use crate::nav::{tab, Place, View};
    let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
    let (_turn, _d, _me, mut sh, _) = seated_with_one_entry(0x58);
    let ((a, _), (b, _)) = (slow_node(std::time::Duration::ZERO), slow_node(std::time::Duration::ZERO));
    let health = Place::View(View::Log, tab::LOG_HEALTH);
    for (second, answers) in [(Some("http://localhost:9/".to_string()), false), (Some(b.replace("127.0.0.1", "localhost")), true), (None, true)] {
        let lone = second.is_none();
        sh.commit_settings(|s| s.put_write(1, registry, 0, std::iter::once(a.clone()).chain(second).collect())).expect("the nodes");
        super::follow(&mut sh);
        (sh.desk.audit.last, sh.desk.home_rooted) = (0, true);
        sh.desk.audit_tick(1_800_000_000, None);
        assert!(sh.desk.audit.running(), "under way: {:?}", sh.desk.audit.says);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while sh.desk.audit.running() && std::time::Instant::now() < until {
            sh.desk.audit.take();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!((sh.desk.audit.says.clone(), sh.desk.audit.state()), (None, crate::audit::State::Complete), "nothing is missing from the ledger");
        for at in [health, Place::View(View::Alerts, 0)] {
            let ctx = galeed_ui::egui::Context::default();
            let _ = galeed_ui::skin::dress(&ctx);
            let (back, read) = crate::window::probe_face(&ctx, sh, at, 1180.0, 2400.0);
            sh = back;
            let says = |w: &str| read.texts.iter().any(|x| x == w || x.ends_with(&format!("\u{b7} {w}")));
            let beside = if at == health { t(Key::LoneNode).to_string() } else { format!("{} \u{b7} {}", t(Key::AuditStateComplete), t(Key::LoneNode)) };
            assert_eq!(says(&beside), lone, "victim: a judge with one node, not told that no second one checked the ledger: {:?}", read.texts);
            if lone {
                assert!(crate::window::desk::alerts::lamp_shown(&sh.desk.audit) == crate::ledger::Lamp::Ok && !read.texts.iter().any(|x| x.contains(t(Key::NodesSilent)) || x == t(Key::ReadShort)), "the light stays as it was and no node is blamed: {:?}", read.texts);
                continue;
            }
            assert_eq!(says(t(Key::AuditStateComplete)), answers, "victim: a judge whose node is down, told by the page that the ledger is complete, and whose pen is held: {:?}", read.texts);
            assert_eq!(says(&if at == health { crate::lang::fill1(Key::NodesSilentOf, "localhost:9") } else { t(Key::ReadShort).to_string() }), !answers, "and says so instead: {:?}", read.texts);
        }
    }
}
