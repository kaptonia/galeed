fn seated(seat: &'static str) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String) {
    let got = crate::desk_port::bench::vault(&[0u8; 16], seat);
    crate::desk_port::bench::no_station(&got.0);
    got
}

fn loads() -> usize {
    crate::kept::LOADS.with(std::cell::Cell::get)
}

fn note(judge: &galeed::cryptox::Privkey, me: &str, i: u8, scope: usize) -> Vec<u8> {
    note_due(judge, me, i, scope, 1_900_000_000)
}

fn note_due(judge: &galeed::cryptox::Privkey, me: &str, i: u8, scope: usize, deadline: u64) -> Vec<u8> {
    let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), format!("{i:02x}").repeat(32)).as_bytes()).unwrap();
    let members = vec![
        (galeed_cli::names::D_CASE, case),
        (galeed_cli::names::D_DEADLINE, galeed::json::Value::Int(deadline)),
        (galeed_cli::names::D_ISSUED, galeed::json::Value::Int(1_700_000_000)),
        (galeed_cli::names::D_JUDGE, galeed::json::Value::Str(galeed::hexform::encode(&judge.address()))),
        (galeed_cli::names::D_PROTOCOL, galeed::json::Value::Str(format!("0x{}", "22".repeat(32)))),
        (galeed_cli::names::D_SCOPE_MD, galeed::json::Value::Str("查验交付物,逐项核对清单与照片。".repeat(scope / 45 + 1))),
        (galeed_cli::names::D_VERIFIER, galeed::json::Value::Str(me.to_string())),
    ];
    galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, judge, galeed::literals::SEAT_JUDGE, members, true).unwrap()
}

fn verifier_window(rows: u8, scope: usize) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, crate::window::desk_frames::Painter, egui::Context, f64) {
    let (turn, d, me) = seated("verifier");
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    for i in 1..=rows {
        crate::inbox::import(&d, &me, &note(&judge, &me, i, scope), None, 1_700_000_100).unwrap();
    }
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Verifier, t);
    opened(&mut p, &ctx, &mut t);
    (turn, d, me, p, ctx, t)
}

fn opened(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64) {
    for _ in 0..5 {
        *t += 0.5;
        let _ = frame(p, ctx, *t, Vec::new());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while p.shell().tasks.in_flight(crate::task::Kind::Audit) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let _ = frame(p, ctx, *t, Vec::new());
        }
    }
}

fn frame(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: f64, events: Vec<egui::Event>) -> std::time::Duration {
    let raw = egui::RawInput { time: Some(t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::window::desk::dims::WINDOW_SIZE)), events, ..Default::default() };
    let began = std::time::Instant::now();
    let _ = p.frame(ctx, raw);
    began.elapsed()
}

fn hold_the_timed_chores(s: &mut crate::state::Shell) {
    let far = u64::MAX;
    (s.bg.last_remind, s.bg.last_post) = (far, far);
    s.bg.draw_chains = Some((far, Vec::new()));
    let now = crate::deskcore::now();
    (s.audit.last, s.duty_extra.last) = (now, now);
    if let Some((at, _)) = s.lock_probed.as_mut() {
        *at = std::time::Instant::now() + std::time::Duration::from_secs(3_600);
    }
}

fn moving(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64) -> (usize, Vec<f64>) {
    settled(p, ctx, t);
    let from = loads();
    let mut ms = Vec::new();
    for i in 0..30 {
        *t += 0.02;
        let at = egui::pos2(300.0 + (i % 10) as f32 * 30.0, 300.0 + (i % 7) as f32 * 20.0);
        let events = if i % 3 == 0 { vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -40.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move }] } else { vec![egui::Event::PointerMoved(at)] };
        ms.push(frame(p, ctx, *t, events).as_secs_f64() * 1000.0);
    }
    (loads() - from, ms)
}

fn settled(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64) {
    hold_the_timed_chores(&mut p.shell().desk);
    p.shell().desk.register_looked = Some(std::time::Instant::now() + std::time::Duration::from_secs(3_600));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        *t += 0.02;
        let _ = frame(p, ctx, *t, Vec::new());
        if !p.shell().desk.reader.busy() || std::time::Instant::now() > until {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    *t += 0.02;
    let _ = frame(p, ctx, *t, Vec::new());
}

fn mean(ms: &[f64]) -> f64 {
    ms.iter().sum::<f64>() / ms.len().max(1) as f64
}

#[test]
fn a_frame_with_input_reads_no_book() {
    let (_turn, _d, _me, mut p, ctx, mut t) = verifier_window(25, 400);
    assert!(p.shell().desk.inbox().as_ref().as_ref().is_ok_and(|i| i.notes.len() == 25), "进页时收件簿读进了内存");
    let (read, _) = moving(&mut p, &ctx, &mut t);
    assert_eq!(read, 0, "带指针与滚轮输入的三十帧,一本账也不读");
}

#[test]
fn a_name_written_shows_on_the_next_read_of_the_name_list() {
    let (_turn, d, me) = seated("verifier");
    let a = "0x1111111111111111111111111111111111111111";
    crate::roster::set_labels(&d, &me, &[(a.to_string(), "甲".to_string())]).unwrap();
    assert_eq!(crate::roster::labels_now(&d, &me).unwrap().as_slice(), &[(a.to_string(), "甲".to_string())]);
    crate::roster::set_labels(&d, &me, &[(a.to_string(), "乙".to_string())]).unwrap();
    assert_eq!(crate::roster::labels_now(&d, &me).unwrap().as_slice(), &[(a.to_string(), "乙".to_string())], "victim: a judge who renames a party and still sees the old name in every table");
}

#[test]
fn a_job_that_wrote_shows_on_the_next_frame() {
    let (_turn, d, me, mut p, ctx, mut t) = verifier_window(3, 100);
    let save = |name: &str| crate::desk_action::Action::Record(crate::desk_action::Record::SaveProtocol { verifier: me.clone(), over: None, protocol: crate::protocols::Protocol { name: name.into(), scene: String::new(), text_md: String::new(), items: Vec::new() } });
    let has = |p: &mut crate::window::desk_frames::Painter, name: &str| p.shell().desk.protocols_table().as_ref().as_ref().is_ok_and(|rows| rows.iter().any(|(r, _)| r.protocol.name == name));
    let _ = crate::desk_action::apply(&mut p.shell().desk, None, save("窗内"));
    t += 0.02;
    let _ = frame(&mut p, &ctx, t, Vec::new());
    assert!(has(&mut p, "窗内"), "本窗的键存了规程,下一帧即见");
    let outside = std::env::temp_dir().join(format!("t147-door-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let draft = outside.join("door-protocol.json");
    std::fs::write(&draft, "{\"items\":[],\"name\":\"经门\",\"scene\":\"\",\"text_md\":\"\"}").unwrap();
    let ask = crate::desk_door::Ask { verb: galeed_cli::names::A_PROTOCOL_SAVE.to_string(), args: vec![(galeed_cli::names::O_VERIFIER.to_string(), me.clone()), (galeed_cli::names::O_FILE.to_string(), draft.display().to_string())] };
    let id = match crate::desk_door::apply(p.shell(), ask) {
        crate::action::Applied::DeskLater(id) => id,
        other => panic!("经门那一问起了线程:{other:?}"),
    };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let reply = loop {
        if let Some(r) = crate::desk_door::landed(p.shell(), id, &[]) {
            break r;
        }
        assert!(std::time::Instant::now() < until, "经门那一问答得回来");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    t += 0.02;
    let _ = frame(&mut p, &ctx, t, Vec::new());
    assert!(has(&mut p, "经门"), "经门存了规程,落定后下一帧即见:{reply:?}");
    let _ = std::fs::remove_dir_all(&outside);
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x75u8; 32]).unwrap();
    let import = crate::desk_action::Action::Record(crate::desk_action::Record::ImportDispatch { verifier: me.clone(), bytes: note(&judge, &me, 9, 100), audit: None, current: galeed_papers::current::Current::Unresolved });
    let _ = crate::desk_action::apply(&mut p.shell().desk, None, import);
    t += 0.02;
    let _ = frame(&mut p, &ctx, t, Vec::new());
    assert_eq!(p.shell().desk.inbox().as_ref().as_ref().map(|i| i.notes.len()).unwrap_or(0), 4, "本窗的键导入派遣书,下一帧任务表即多一行");
    assert_eq!(p.shell().desk.inbox_queue(1_800_000_000).len(), 4);
    let _ = d;
    use crate::verifier_books::{after_desk, after_record, Book};
    use crate::work::DeskWhat;
    for (what, want) in [(DeskWhat::Pass, &[Book::Passes][..]), (DeskWhat::Abandon, &[Book::Inbox]), (DeskWhat::Refusal, &[Book::Inbox]), (DeskWhat::Service, &[Book::Subscriptions])] {
        assert_eq!(after_desk(what), want, "{what:?}");
    }
    for what in [DeskWhat::Gate, DeskWhat::Sign, DeskWhat::Commit] {
        assert!(after_desk(what).contains(&Book::Reports), "{what:?} 写报告簿");
    }
    assert_eq!(after_desk(DeskWhat::Migrate), crate::verifier_books::ALL);
    for (name, want) in [("ImportDispatch", &[Book::Inbox][..]), ("SaveProtocol", &[Book::Protocols]), ("ShelveInvitation", &[Book::Subscriptions]), ("ReceiveRequest", &[Book::Subscriptions]), ("SetKitDir", &[]), ("LabelParty", &[])] {
        assert_eq!(after_record(name), want, "{name}");
    }
}

#[test]
fn twice_the_rows_the_same_frame() {
    let mut means = Vec::new();
    for rows in [25u8, 50] {
        let (_turn, d, me, mut p, ctx, mut t) = verifier_window(rows, 47_000);
        let bytes = galeed_store::places::papers_dir(&d, &me).map(|x| x.join(galeed_store::places::fixed::INBOX)).and_then(|x| std::fs::metadata(x).ok()).map(|m| m.len()).unwrap_or(0);
        let (read, ms) = moving(&mut p, &ctx, &mut t);
        assert_eq!(read, 0, "{rows} 行:带输入的帧一本账也不读");
        let face = format!("{{\"rows\":{rows},\"inboxBytes\":{bytes},\"frames\":{},\"booksRead\":{read},\"msMean\":{:.3},\"msMax\":{:.3}}}", ms.len(), mean(&ms), ms.iter().cloned().fold(0.0, f64::max));
        eprintln!("### {face}");
        if let Ok(out) = std::env::var("T183_OUT") {
            let _ = std::fs::write(std::path::Path::new(&out).join(format!("frames-{rows}.json")), &face);
        }
        if rows == 50 {
            assert!(bytes > 2_000_000, "五十行时收件档过两兆:{bytes}");
        }
        means.push(mean(&ms));
        drop(p);
    }
    assert!(means[1] < means[0] * 3.0 + 2.0, "行数翻倍,每帧耗时同一量级:{means:?}");
}

#[test]
fn the_books_held_are_this_seats_now() {
    let (_turn, _d, _me, mut p, _ctx, _t) = verifier_window(2, 100);
    assert!(p.shell().desk.inbox().as_ref().as_ref().is_ok_and(|i| i.notes.len() == 2));
    p.shell().desk.lock();
    assert!(p.shell().desk.inbox().as_ref().as_ref().is_ok_and(|i| i.notes.is_empty()) && p.shell().desk.verifier.for_seat.is_empty(), "锁库即清");
    drop(p);
    drop(_turn);
    let (_turn, _d, me, mut p, _ctx, _t) = verifier_window(2, 100);
    assert_eq!(p.shell().desk.verifier.for_seat, me.to_ascii_lowercase());
    p.shell().desk.work_as(&format!("0x{}", "ab".repeat(20)));
    assert!(p.shell().desk.verifier.for_seat.is_empty() && p.shell().desk.inbox().as_ref().as_ref().is_ok_and(|i| i.notes.is_empty()), "换了钥,上一把钥的账不留");
}

#[test]
#[ignore]
fn entering_a_page_measured() {
    if std::env::var("T183_OUT").is_err() {
        return;
    }
    let (_turn, d, me, mut p, ctx, mut t) = verifier_window(50, 47_000);
    let bytes = galeed_store::places::papers_dir(&d, &me).map(|x| x.join(galeed_store::places::fixed::INBOX)).and_then(|x| std::fs::metadata(x).ok()).map(|m| m.len()).unwrap_or(0);
    let mut ms = Vec::new();
    for page in [crate::state::Page::Tasks, crate::state::Page::Pass, crate::state::Page::Home, crate::state::Page::Tasks] {
        let began = std::time::Instant::now();
        p.shell().desk.go(page);
        p.stand();
        t += 0.02;
        let _ = frame(&mut p, &ctx, t, Vec::new());
        ms.push(began.elapsed().as_secs_f64() * 1000.0);
    }
    let face = format!("{{\"rows\":50,\"inboxBytes\":{bytes},\"enterMs\":{ms:?}}}");
    eprintln!("### {face}");
    if let Ok(out) = std::env::var("T183_OUT") {
        let _ = std::fs::write(std::path::Path::new(&out).join("enter.json"), &face);
    }
}

fn work() -> usize {
    crate::inbox::WORK.with(std::cell::Cell::get)
}

fn entry(judge: &galeed::cryptox::Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: galeed::json::Value) -> Vec<u8> {
    use galeed::json::Value;
    let mut six = vec![
        ("body".to_string(), body),
        ("entryType".to_string(), Value::Str(entry_type.into())),
        ("judge".to_string(), Value::Str(galeed::hexform::encode(&judge.address()))),
        ("prev".to_string(), prev.map_or(Value::Null, |p| Value::Str(p.into()))),
        ("seq".to_string(), Value::Int(seq)),
        ("spec".to_string(), Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(judge, &galeed::json::canonical(&Value::Obj(six.clone())).unwrap(), galeed::literals::SEAT_JUDGE, galeed::LAW).unwrap();
    six.push(("sig".to_string(), Value::Str(galeed::hexform::encode(&signed.sig))));
    galeed::json::canonical(&Value::Obj(six)).unwrap()
}

fn ledger_input(judge: &galeed::cryptox::Privkey, notes: &[String], entries: usize) -> galeed::json::Value {
    use galeed::json::Value;
    let root = galeed::hexform::encode(&judge.address());
    let mut bytes: Vec<Vec<u8>> = vec![entry(judge, 0, None, "genesis", galeed::json::read_open(b"{\"statement_md\":\"a judge's ledger\"}").unwrap())];
    for n in 1..entries {
        let hash = notes.get(n - 1).cloned().unwrap_or_else(|| format!("0x{:064x}", 0xd00_0000u64 + n as u64));
        let prev = galeed::hexform::encode(&galeed::cryptox::sha256(bytes.last().unwrap()));
        bytes.push(entry(judge, n as u64, Some(&prev), galeed_papers::literals::DISPATCH, Value::Obj(vec![(crate::inbox::key::NOTE_HASH.to_string(), Value::Str(hash))])));
    }
    let records: Vec<String> = bytes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let n = i as u64 + 1;
            format!(r#"{{"chainId":1,"blockNumber":{n},"blockTimestamp":{},"tx":"0x{n:064x}","sender":"{root}","hash":"{}","verdict":"counted","entry":"{}"}}"#, 1_700_000_000 + n, galeed::hexform::encode(&galeed::cryptox::sha256(b)), galeed::hexform::encode(b))
        })
        .collect();
    let text = format!(r#"{{"root":"{root}","anchors":[{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":100000,"registries":[],"senders":["{root}"]}}]}}}}"#, records.join(","));
    galeed::json::read_open(text.as_bytes()).unwrap()
}

fn audited_window(rows: u8, entries: usize, due: u64) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, crate::window::desk_frames::Painter, egui::Context, f64) {
    let (turn, d, me) = seated("verifier");
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let notes: Vec<Vec<u8>> = (1..=rows).map(|i| note_due(&judge, &me, i, 400, due + u64::from(i) * 86_400)).collect();
    let hashes: Vec<String> = notes.iter().map(|b| galeed::hexform::encode(&galeed_papers::doc::doc_id(b))).collect();
    let input = ledger_input(&judge, &hashes, entries.max(hashes.len() + 1));
    for b in &notes {
        crate::inbox::import(&d, &me, b, Some(input.clone()), 1_700_000_100).unwrap();
    }
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Verifier, t);
    opened(&mut p, &ctx, &mut t);
    (turn, d, me, p, ctx, t)
}

fn moving_on(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64, page: crate::state::Page, tab: usize) -> (usize, usize, Vec<f64>) {
    p.shell().desk.go(page);
    p.stand();
    p.shell().desk.desk.tasks_tab = tab;
    *t += 0.02;
    let _ = frame(p, ctx, *t, Vec::new());
    let from = work();
    let (read, ms) = moving(p, ctx, t);
    (read, work() - from, ms)
}

#[test]
fn a_frame_works_no_bytes_out() {
    let (_turn, _d, _me, mut p, ctx, mut t) = audited_window(20, 80, 1_900_000_000);
    let held = p.shell().desk.inbox();
    let notes = held.as_ref().as_ref().map(|i| i.notes.clone()).unwrap_or_default();
    assert_eq!(notes.len(), 20);
    for n in &notes {
        assert!(p.shell().desk.note_moment(&n.hash).is_some(), "进页时上链时刻已从审计输入算好:{}", n.hash);
    }
    use crate::state::Page;
    for (page, tab) in [(Page::Home, 0), (Page::Tasks, 0), (Page::Pass, 0), (Page::Tasks, 1)] {
        let (read, worked, _) = moving_on(&mut p, &ctx, &mut t, page, tab);
        assert_eq!((read, worked), (0, 0), "{page:?}·{tab}:带输入的三十帧,不读账、不解析不验签不算哈希");
    }
    let from = work();
    for page in [Page::Pass, Page::Tasks] {
        p.shell().desk.go(page);
        p.stand();
        t += 0.02;
        let _ = frame(&mut p, &ctx, t, Vec::new());
    }
    assert_eq!(work() - from, 0, "收件簿没变,再进页不再解析验签");
}

#[test]
fn the_checks_held_are_the_checks_worked_out_now() {
    let judged = |v: galeed::json::Value| match v {
        galeed::json::Value::Obj(m) => galeed::json::Value::Obj(m.into_iter().filter(|(k, _)| k != "now").collect()),
        other => other,
    };
    let due = 1_800_000_000;
    let (_turn, d, me, mut p, _ctx, _t) = audited_window(4, 12, due);
    let notes = p.shell().desk.inbox().as_ref().as_ref().map(|i| i.notes.clone()).unwrap_or_default();
    assert_eq!(notes.len(), 4);
    for deadline in notes.iter().map(|n| n.deadline) {
        for now in [deadline - 1, deadline, deadline + 1] {
            for n in &notes {
                let held = p.shell().desk.inbox_checks(&n.hash, now).map(judged);
                assert_eq!(held, Some(judged(crate::inbox::six_checks(&d, &me, n, now))), "{} 在 {now}(截止 {deadline})", n.hash);
            }
            let queue = p.shell().desk.inbox_queue(now);
            assert_eq!(queue.iter().map(|r| judged(r.result.clone())).collect::<Vec<_>>(), crate::inbox::queue_of(&d, &me, &notes, now).into_iter().map(|r| judged(r.result)).collect::<Vec<_>>(), "队列在 {now}");
        }
    }
}

#[test]
#[ignore]
fn audited_frames_measured() {
    if std::env::var("T184_OUT").is_err() {
        return;
    }
    for rows in [20u8, 40] {
        let began = std::time::Instant::now();
        let (_turn, d, me, mut p, ctx, mut t) = audited_window(rows, 80, 1_900_000_000);
        let setup = began.elapsed().as_secs_f64() * 1000.0;
        let bytes = galeed_store::places::papers_dir(&d, &me).map(|x| x.join(galeed_store::places::fixed::INBOX)).and_then(|x| std::fs::metadata(x).ok()).map(|m| m.len()).unwrap_or(0);
        let mut enter = Vec::new();
        for page in [crate::state::Page::Pass, crate::state::Page::Tasks, crate::state::Page::Home, crate::state::Page::Tasks] {
            let began = std::time::Instant::now();
            p.shell().desk.go(page);
            p.stand();
            t += 0.02;
            let _ = frame(&mut p, &ctx, t, Vec::new());
            enter.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        let (read, ms) = moving(&mut p, &ctx, &mut t);
        let face = format!("{{\"rows\":{rows},\"entriesEach\":80,\"inboxBytes\":{bytes},\"setupMs\":{setup:.1},\"frames\":{},\"booksRead\":{read},\"msMean\":{:.3},\"msMax\":{:.3},\"enterMs\":{enter:?}}}", ms.len(), mean(&ms), ms.iter().cloned().fold(0.0, f64::max));
        eprintln!("### {face}");
        if let Ok(out) = std::env::var("T184_OUT") {
            let _ = std::fs::write(std::path::Path::new(&out).join(format!("audited-{rows}.json")), &face);
        }
        drop(p);
    }
}

fn probes() -> usize {
    crate::window::desk_window::PROBES.with(std::cell::Cell::get)
}

#[test]
fn a_frame_asks_no_lock_mark_or_exit_state() {
    let (_turn, _d, _me, mut p, ctx, mut t) = verifier_window(3, 100);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while (!p.shell().tasks.flying().is_empty() || p.shell().desk.reader.busy()) && std::time::Instant::now() < until {
        t += 0.02;
        let _ = frame(&mut p, &ctx, t, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    t += 0.02;
    let _ = frame(&mut p, &ctx, t, Vec::new());
    let root = p.shell().home.as_ref().map(|h| h.root().to_path_buf());
    p.shell().desk.lock_probed = Some((std::time::Instant::now() + std::time::Duration::from_secs(3600), root.clone()));
    let from = probes();
    let _ = moving(&mut p, &ctx, &mut t);
    assert_eq!(probes() - from, 0, "带输入的三十帧,不问锁、写者标记与出口状态");
    p.shell().desk.lock_probed = Some((std::time::Instant::now() - crate::window::desk_window::PROBE_WRITER - std::time::Duration::from_secs(1), root));
    t += 0.02;
    let _ = frame(&mut p, &ctx, t, Vec::new());
    assert_eq!(probes() - from, 1, "过了那一步,下一帧问一回");
}

#[test]
fn a_mark_moved_refuses_the_next_write_on_the_spot() {
    let (_turn, _d, _me, mut p, _ctx, _t) = verifier_window(1, 100);
    assert_eq!(p.shell().desk.pen_mode, crate::lock::Mode::Writer, "本窗是写者");
    let gate = |p: &mut crate::window::desk_frames::Painter| crate::desk_action::held_back(&p.shell().desk, &crate::desk_action::Action::SaveRegistry);
    assert!(gate(&mut p).is_none(), "标记没动,写得");
    let mark = p.shell().home.as_ref().map(crate::lock::mark_path).expect("家开着");
    let me = crate::lock::this_machine().expect("本机标记");
    let other: String = me.chars().rev().collect::<String>().replace('0', "1");
    let other = if other == me { "f".repeat(32) } else { other };
    std::fs::write(&mark, format!("{other}\n")).unwrap();
    assert!(gate(&mut p).is_some(), "别的机器接管了标记,下一件写盘的活当场被拒");
    assert!(p.shell().may_write_entries().is_err(), "家族的写条目那一闸同样当场拒");
    assert!(p.shell().desk.probe_now.get(), "下一帧再问锁");
}

#[test]
fn a_guild_frame_reads_no_book() {
    let (_turn, d, me) = seated("guild");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Guild, t);
    for _ in 0..5 {
        t += 0.5;
        let _ = frame(&mut p, &ctx, t, Vec::new());
    }
    use crate::state::Page;
    for page in [Page::Home, Page::Review] {
        p.shell().desk.go(page);
        p.stand();
        for _ in 0..3 {
            t += 0.02;
            let _ = frame(&mut p, &ctx, t, Vec::new());
        }
        let (read, _) = moving(&mut p, &ctx, &mut t);
        assert_eq!(read, 0, "{page:?}:带输入的三十帧,一本账也不读");
    }
    let path = std::env::temp_dir().join(format!("t203-held-probe-{}.json", std::process::id()));
    let _ = d;
    crate::kept::rewrite(&crate::kept::changing(), &path, &galeed::json::Value::Obj(vec![("n".into(), galeed::json::Value::Int(1))])).unwrap();
    assert_eq!(crate::kept::load(Some(&path)).unwrap().and_then(|v| v.get("n").cloned()), Some(galeed::json::Value::Int(1)));
    crate::kept::rewrite(&crate::kept::changing(), &path, &galeed::json::Value::Obj(vec![("n".into(), galeed::json::Value::Int(2))])).unwrap();
    assert_eq!(crate::kept::load(Some(&path)).unwrap().and_then(|v| v.get("n").cloned()), Some(galeed::json::Value::Int(2)), "本窗重写即见");
    let _ = std::fs::remove_file(&path);
    let _ = me;
}

#[test]
fn a_record_press_writes_over_no_one_elses_write() {
    let (_turn, d, me, mut p, _ctx, _t) = verifier_window(1, 100);
    let proto = |name: &str| crate::protocols::Protocol { name: name.into(), scene: String::new(), text_md: String::new(), items: Vec::new() };
    crate::kept::hold();
    let held = crate::protocols::library(&d, &me).unwrap_or_default().len();
    let (d2, me2) = (d.clone(), me.clone());
    std::thread::scope(|scope| scope.spawn(move || crate::protocols::save(&d2, &me2, &proto("别的线程")).map(|_| ())).join()).unwrap().unwrap();
    assert_eq!(crate::protocols::library(&d, &me).unwrap_or_default().len(), held + 1, "别的线程写过,窗线程上那一份随即作废");
    let save = crate::desk_action::Action::Record(crate::desk_action::Record::SaveProtocol { verifier: me.clone(), over: None, protocol: proto("本窗") });
    let _ = crate::desk_action::apply(&mut p.shell().desk, None, save);
    crate::kept::forget();
    let names: Vec<String> = crate::protocols::library(&d, &me).unwrap_or_default().into_iter().map(|r| r.protocol.name).collect();
    assert!(names.contains(&"别的线程".to_string()) && names.contains(&"本窗".to_string()), "别人那一次写还在:{names:?}");
}

fn touches() -> [usize; 6] {
    [
        crate::kept::DISK.with(std::cell::Cell::get),
        crate::amanah::VERSIONS.with(std::cell::Cell::get),
        crate::register::READS.with(std::cell::Cell::get),
        crate::desk_port::PLACES.with(std::cell::Cell::get),
        crate::kept::LOADS.with(std::cell::Cell::get),
        crate::window::desk_window::PROBES.with(std::cell::Cell::get),
    ]
}

const TOUCHES: [&str; 6] = ["读盘", "算约法版本", "读登记表", "求家之路", "读小账", "问锁与标记"];

fn said_touches(got: &[usize; 6]) -> String {
    TOUCHES.iter().zip(got).filter(|(_, n)| **n > 0).map(|(k, n)| format!("{k} {n} 回")).collect::<Vec<_>>().join(",")
}

fn touched_on(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64, page: crate::state::Page, prep: &dyn Fn(&mut crate::state::Shell)) -> [usize; 6] {
    p.shell().desk.go(page);
    p.stand();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        *t += 0.02;
        let _ = frame(p, ctx, *t, Vec::new());
        let busy = p.shell().desk.reader.busy() || p.shell().desk.worker.busy();
        if !busy || std::time::Instant::now() > until {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    prep(&mut p.shell().desk);
    for _ in 0..60 {
        *t += 0.02;
        let _ = frame(p, ctx, *t, Vec::new());
    }
    settled(p, ctx, t);
    let from = touches();
    crate::kept::DISK_WHERE.with(|w| *w.borrow_mut() = Some(None));
    let _ = moving(p, ctx, t);
    let to = touches();
    let at = crate::kept::DISK_WHERE.with(|w| w.borrow_mut().take()).flatten();
    if let Some(at) = at {
        let ours: Vec<&str> = at.lines().filter(|l| !l.trim_start().starts_with("at ")).take(40).collect();
        eprintln!("### {page:?} 头一回读盘:\n{}", ours.join("\n"));
    }
    std::array::from_fn(|k| to[k] - from[k])
}

fn rail_pages(seat: &str) -> Vec<crate::state::Page> {
    let mut v: Vec<crate::state::Page> = Vec::new();
    for (_, _, page) in crate::window::desk::rail::items(seat) {
        if !v.contains(&page) {
            v.push(page);
        }
    }
    v
}

fn tokens_for(d: &std::path::Path) -> (String, String) {
    (crate::tokens::list(d, galeed_cli::chain::first().id)[0].address.clone(), format!("0x{}", "7e".repeat(20)))
}

fn judges_cases(me: &str, listed: &str, unlisted: &str, active: u64) -> Vec<crate::watch::Seat> {
    let states = galeed_venue::seat::STATES;
    (0..active + 5)
        .map(|i| crate::watch::Seat {
            case_id: format!("0x{:064x}", 0xca5e_0000u64 + i),
            seat: i,
            at: format!("0x{}", "44".repeat(20)),
            judge: me.to_ascii_lowercase(),
            state_name: if i < active { states[(i % 2) as usize] } else { states[2 + (i % 4) as usize] }.into(),
            accepted: 1_700_000_000 + i,
            amount: crate::money::Raw::units(1_250_000 * u128::from(i + 1)),
            token: if i % 7 == 3 { unlisted.to_string() } else { listed.to_string() },
            block: Some(100 + i),
            ..crate::watch::Seat::default()
        })
        .collect()
}

#[test]
fn a_page_frame_touches_no_disk() {
    use crate::state::SEATS;
    let mut said = Vec::new();
    {
        let (_turn, d, me) = seated("judge");
        let ctx = egui::Context::default();
        let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
        let mut t = 0.0;
        let _ = p.seat(crate::roles::Role::Judge, t);
        let _ = crate::action::apply(p.shell(), crate::action::Action::Genesis { statement: "A judge's seat.".to_string() });
        for i in 1..30 {
            let _ = crate::action::apply(p.shell(), crate::action::Action::Annotate { subject: String::new(), note_md: format!("注记 {i}") });
        }
        p.shell().desk.read_ledger();
        let (listed, unlisted) = tokens_for(&d);
        let cases = judges_cases(&me, &listed, &unlisted, 12);
        for page in rail_pages(SEATS[0]) {
            let got = touched_on(&mut p, &ctx, &mut t, page, &|s| s.seats = cases.clone());
            if got != [0; 6] {
                said.push(format!("判官 {page:?}:{}", said_touches(&got)));
            }
        }
    }
    {
        let (_turn, d, me) = seated("guild");
        let ctx = egui::Context::default();
        let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
        let mut t = 0.0;
        let _ = p.seat(crate::roles::Role::Guild, t);
        let (listed, _) = tokens_for(&d);
        let acct = p.shell().desk.account().unwrap_or(me);
        let members: Vec<String> = (1..=6u8).map(|i| format!("0x{}", format!("{:02x}", 0x30 + i).repeat(20))).collect();
        let mut draft = crate::roster::Draft { judges: members.iter().map(|m| crate::roster::Judge { addr: m.clone(), since: "2026-11-01".into(), carried: Vec::new() }).collect(), ..crate::roster::Draft::default() };
        let _ = draft.write(&d, &acct);
        let states = galeed_venue::seat::STATES;
        let facts: Vec<crate::gstats::Fact> = members
            .iter()
            .enumerate()
            .flat_map(|(m, who)| {
                let listed = listed.clone();
                (0..3u64).map(move |k| crate::gstats::Fact {
                    member: who.clone(),
                    case_id: format!("0x{:064x}", 0xf00d_0000u64 + m as u64 * 10 + k),
                    venue: format!("0x{}", "44".repeat(20)),
                    seat: k,
                    state_name: states[(k % 3) as usize].into(),
                    accepted: 1_700_000_000,
                    amount: crate::money::Raw::units(2_000_000 * u128::from(k + 1)),
                    token: listed.clone(),
                    block: Some(200 + k),
                    fees: Some(crate::gstats::Fees { standby: Some(10_000), litigation: Some(30_000), unread: false, sourcing: None }),
                    ..crate::gstats::Fact::default()
                })
            })
            .collect();
        let prep = |s: &mut crate::state::Shell| {
            s.roster.draft.get_or_insert_with(|| draft.clone()).judges = draft.judges.clone();
            s.figures.of = acct.clone();
            s.figures.facts = Some(facts.clone());
        };
        for page in rail_pages(SEATS[1]) {
            let got = touched_on(&mut p, &ctx, &mut t, page, &prep);
            if got != [0; 6] {
                said.push(format!("行会 {page:?}:{}", said_touches(&got)));
            }
        }
        let at = acct.clone();
        let doc = |n: usize| {
            let judges: Vec<galeed::json::Value> = (0..n).map(|k| galeed::json::Value::Str(format!("0x{:040x}", 0x7e00 + k))).collect();
            galeed::json::canonical(&galeed::json::Value::Obj(vec![
                ("chainId".into(), galeed::json::Value::Int(galeed_cli::chain::first().id)),
                ("expires".into(), galeed::json::Value::Int(1_900_000_000)),
                ("guild".into(), galeed::json::Value::Str(at.clone())),
                ("issued".into(), galeed::json::Value::Int(1_790_000_000 + n as u64)),
                ("judges".into(), galeed::json::Value::Arr(judges)),
                ("kind".into(), galeed::json::Value::Str("galeed.roster/1".into())),
            ]))
            .unwrap()
        };
        let logs = galeed_roster::Logs { publications: (1..=3).map(|n| galeed_roster::Publication::of(&at, 10 * n as u64, 0, &doc(n))).collect(), ..galeed_roster::Logs::default() };
        let version = |s: &mut crate::state::Shell| {
            prep(s);
            s.roster.section = crate::window::desk::roster::SECTION_HISTORY;
            s.roster.logs = Some(logs.clone());
            if !matches!(s.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::RosterVersion(_))) {
                s.push(crate::desk_nav::Frame::RosterVersion("2".into()));
            }
        };
        let got = touched_on(&mut p, &ctx, &mut t, crate::state::Page::Guild, &version);
        if got != [0; 6] {
            said.push(format!("行会 历史名录一版:{}", said_touches(&got)));
        }
        let book = crate::amanah::kinds::presets()[0].panel_on(galeed_cli::chain::first().id).unwrap_or_default().to_string();
        let file = crate::panel::papers(&d, &acct).expect("文书目录").join(crate::panel::ENGAGEMENTS_FILE);
        let row = format!(r#"{{"engagements":[{{"book":"{book}","expires":1900000000,"kind":"engage","members":["{}"],"route":"eoa"}}]}}"#, members[0]);
        let _ = galeed_store::local::write(&file, row.as_bytes());
        crate::kept::forget();
        let engaged = |s: &mut crate::state::Shell| {
            prep(s);
            s.nav.root(crate::state::Page::Guild);
            s.roster.section = crate::window::desk::roster::SECTION_ENGAGE;
            s.push(crate::desk_nav::Frame::Engaged(book.clone()));
        };
        let got = touched_on(&mut p, &ctx, &mut t, crate::state::Page::Guild, &engaged);
        if got != [0; 6] {
            said.push(format!("行会 已承接场所内页:{}", said_touches(&got)));
        }
    }
    {
        let (_turn, _d, _me, mut p, ctx, mut t) = audited_window(4, 12, 1_900_000_000);
        for page in rail_pages(SEATS[2]) {
            let got = touched_on(&mut p, &ctx, &mut t, page, &|_| {});
            if got != [0; 6] {
                said.push(format!("验证人 {page:?}:{}", said_touches(&got)));
            }
        }
    }
    assert!(said.is_empty(), "带输入的三十帧问了盘:{said:#?}");
}

#[test]
fn twice_the_cases_a_frame_of_the_same_order() {
    use crate::state::Page;
    let (_turn, d, me) = seated("judge");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Judge, t);
    let (listed, unlisted) = tokens_for(&d);
    for page in [Page::Cases, Page::Home] {
        let mut work = Vec::new();
        for rows in [10u64, 20] {
            let cases = judges_cases(&me, &listed, &unlisted, rows);
            let looked = crate::money::LOOKUPS.with(std::cell::Cell::get);
            let got = touched_on(&mut p, &ctx, &mut t, page, &|s| s.seats = cases.clone());
            assert_eq!(got[0], 0, "{page:?} {rows} 行:带输入的帧不读盘");
            work.push(crate::money::LOOKUPS.with(std::cell::Cell::get) - looked);
        }
        assert!(work[0] > 0 && work[1] <= work[0] * 2 + 60, "{page:?}:行数翻倍,求金额的次数至多随行数翻倍:{work:?}");
    }
}

#[test]
fn a_reminder_pressed_moves_the_window() {
    use crate::state::Page;
    let (_turn, _d, me) = seated("judge");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Judge, t);
    let seat = vec![crate::watch::Seat { case_id: format!("0x{:064x}", 0xca5eu64), at: format!("0x{}", "44".repeat(20)), judge: me.to_ascii_lowercase(), state_name: "Seated".into(), block: Some(100), ..crate::watch::Seat::default() }];
    let settle = |p: &mut crate::window::desk_frames::Painter, t: &mut f64, n: usize| {
        for _ in 0..n {
            *t += 0.02;
            let _ = frame(p, &ctx, *t, Vec::new());
        }
    };
    p.shell().desk.go(Page::Alerts);
    p.stand();
    settle(&mut p, &mut t, 5);
    assert_eq!(p.shell().desk.page, Page::Alerts);
    p.shell().desk.seats = seat.clone();
    crate::window::desk::cases::open_case(&mut p.shell().desk, 0);
    assert_eq!(p.shell().desk.go_wanted, Some(crate::state::Go::Page(Page::Cases)), "换页的那一处自己把去处交出去");
    settle(&mut p, &mut t, 20);
    assert_eq!(p.shell().desk.page, Page::Cases, "提醒里点一案,窗到了案件页");
    assert!(matches!(p.shell().desk.nav.top(Page::Cases), Some(crate::desk_nav::Frame::Case(_))), "栈顶是那一案,二十帧后仍是");
    p.shell().desk.go(Page::Alerts);
    p.stand();
    settle(&mut p, &mut t, 5);
    p.shell().desk.go(Page::Wallet);
    settle(&mut p, &mut t, 10);
    assert_eq!(p.shell().desk.page, Page::Wallet, "提醒里点钱包一行,窗到了钱包页");
}

#[test]
fn a_dispatch_deadline_pressed_opens_its_case() {
    use crate::state::Page;
    let (_turn, _d, me) = seated("judge");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Judge, t);
    let case = |n: u64| format!("0x{:064x}", 0xd15_0000u64 + n);
    let seats: Vec<crate::watch::Seat> = (0..2u64).map(|n| crate::watch::Seat { case_id: case(n), seat: n, at: format!("0x{}", "44".repeat(20)), judge: me.to_ascii_lowercase(), state_name: galeed_venue::seat::STATES[0].into(), ..crate::watch::Seat::default() }).collect();
    let row = |on: Option<(String, Option<u64>)>| crate::duty::Row { item: crate::duty::Item::DispatchDeadline, subject: format!("0x{}", "ab".repeat(32)), due: Some(10), count: 0, source: crate::duty::source::NOTE, detail: String::new(), amount: None, key: String::new(), case: on, chain: None, quote_apart: false };
    let settle = |p: &mut crate::window::desk_frames::Painter, t: &mut f64, n: usize| {
        for _ in 0..n {
            *t += 0.02;
            let _ = frame(p, &ctx, *t, Vec::new());
        }
    };
    p.shell().desk.go(Page::Alerts);
    p.stand();
    settle(&mut p, &mut t, 5);
    p.shell().desk.seats = seats.clone();
    crate::window::desk::alerts::pressed(&mut p.shell().desk, &row(Some((case(1), Some(1)))));
    settle(&mut p, &mut t, 20);
    assert_eq!(p.shell().desk.page, Page::Cases, "派遣期限点了到案件页");
    assert_eq!(p.shell().desk.nav.top(Page::Cases).cloned(), Some(crate::desk_nav::Frame::Case(crate::verdict::Pick::of(&seats[1], None).key())), "栈顶是那一案,二十帧后仍是");
    p.shell().desk.go(Page::Alerts);
    p.stand();
    settle(&mut p, &mut t, 5);
    p.shell().desk.nav.root(Page::Cases);
    p.shell().desk.seats = seats;
    crate::window::desk::alerts::pressed(&mut p.shell().desk, &row(Some((case(7), None))));
    settle(&mut p, &mut t, 10);
    assert_eq!(p.shell().desk.page, Page::Cases);
    assert!(!matches!(p.shell().desk.nav.top(Page::Cases), Some(crate::desk_nav::Frame::Case(_))), "不在席位里的那一案去表");
}

#[test]
fn a_dispatch_brought_in_on_the_window_asks_for_the_key_in_force_behind_it() {
    use crate::lang::{t, Key};
    use crate::window::desk_window::genesis_tests::{holding_node, HELD};
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (_turn, d, me) = seated("verifier");
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Verifier);
    crate::lang::set(crate::lang::Lang::Zh);
    let (node, asked) = holding_node();
    let registry = crate::key::Address(galeed_cli::chain::registry_bytes());
    w.p.shell().commit_settings(|s| s.put_write(galeed_cli::chain::first().id, registry, 0, vec![node])).expect("the seat's network");
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x76u8; 32]).unwrap();
    let at = d.join("t63-note.json");
    std::fs::write(&at, note(&judge, &me, 7, 100)).expect("the note is on disk");
    w.go(crate::state::Page::Tasks);
    w.p.shell().desk.desk.import_note = at.display().to_string();
    w.idle(3);
    let last = w.all(t(Key::DeskImport)).len() - 1;
    let began = std::time::Instant::now();
    w.press(t(Key::DeskImport), last);
    assert!(began.elapsed() < HELD, "victim: a verifier whose window stops while the chain is asked who holds the seat: {:?}", began.elapsed());
    assert!(w.p.shell().desk.reading_now(crate::desk_task::Read::ArchiveAudit), "asked behind the window");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(40);
    while crate::inbox::read(&d, &me).expect("the inbox").notes.is_empty() {
        assert!(std::time::Instant::now() < until, "brought in: {:?}", w.painted());
        w.idle(2);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > 0, "the chain was asked");
    w.idle(4);
    assert!(w.p.shell().desk.desk.import_note.is_empty(), "the form is cleared as before");
}
