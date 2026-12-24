use crate::state::Page;

fn loads() -> usize {
    crate::kept::LOADS.with(std::cell::Cell::get)
}

fn places() -> usize {
    crate::desk_port::PLACES.with(std::cell::Cell::get)
}

fn frame(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: f64, events: Vec<egui::Event>) -> f64 {
    let raw = egui::RawInput { time: Some(t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::window::desk::dims::WINDOW_SIZE)), events, ..Default::default() };
    let began = std::time::Instant::now();
    let _ = p.frame(ctx, raw);
    began.elapsed().as_secs_f64() * 1000.0
}

fn input(i: usize) -> Vec<egui::Event> {
    let at = egui::pos2(300.0 + (i % 10) as f32 * 30.0, 300.0 + (i % 7) as f32 * 20.0);
    if i % 3 == 0 {
        vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -40.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move }]
    } else {
        vec![egui::Event::PointerMoved(at)]
    }
}

fn out() -> Option<std::path::PathBuf> {
    std::env::var("T161_OUT").ok().map(std::path::PathBuf::from)
}

fn secs() -> u64 {
    std::env::var("T161_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(6)
}

fn window(seat: &'static str, role: crate::roles::Role) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, crate::window::desk_frames::Painter, egui::Context, f64) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], seat);
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(role, t);
    for _ in 0..5 {
        t += 0.5;
        let _ = frame(&mut p, &ctx, t, Vec::new());
    }
    (turn, d, me, p, ctx, t)
}

fn measure(p: &mut crate::window::desk_frames::Painter, ctx: &egui::Context, t: &mut f64, seat: &str, name: &str, page: Page, tab: usize, rows: usize) -> String {
    p.shell().desk.go(page);
    p.stand();
    p.shell().desk.desk.tasks_tab = tab;
    let began = std::time::Instant::now();
    *t += 0.02;
    let _ = frame(p, ctx, *t, Vec::new());
    let enter = began.elapsed().as_secs_f64() * 1000.0;
    for _ in 0..3 {
        *t += 0.02;
        let _ = frame(p, ctx, *t, Vec::new());
    }
    let file = out().map(|o| o.join(format!("page-{seat}-{name}.sample.txt")));
    let sampler = file.as_ref().and_then(|f| std::process::Command::new("/usr/bin/sample").args([std::process::id().to_string(), secs().to_string(), "-mayDie".to_string(), "-file".to_string(), f.display().to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok());
    let (from, from_places) = (loads(), places());
    let mut ms = Vec::new();
    let until = std::time::Instant::now() + std::time::Duration::from_millis(secs() * 1000 + 500);
    let mut i = 0;
    while std::time::Instant::now() < until {
        *t += 0.02;
        ms.push(frame(p, ctx, *t, input(i)));
        i += 1;
    }
    let read = loads() - from;
    let placed = places() - from_places;
    if let Some(mut s) = sampler {
        let _ = s.wait();
    }
    let mean = ms.iter().sum::<f64>() / ms.len().max(1) as f64;
    let max = ms.iter().cloned().fold(0.0, f64::max);
    let face = format!("{{\"seat\":\"{seat}\",\"page\":\"{name}\",\"rows\":{rows},\"enterMs\":{enter:.2},\"frames\":{},\"msMean\":{mean:.3},\"msMax\":{max:.3},\"booksRead\":{read},\"sealedAsks\":{placed}}}", ms.len());
    eprintln!("### {face}");
    if let Some(o) = out() {
        let _ = std::fs::write(o.join(format!("page-{seat}-{name}.json")), &face);
    }
    face
}

fn note(judge: &galeed::cryptox::Privkey, me: &str, i: u8, deadline: u64) -> Vec<u8> {
    let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), format!("{i:02x}").repeat(32)).as_bytes()).unwrap();
    let members = vec![
        (galeed_cli::names::D_CASE, case),
        (galeed_cli::names::D_DEADLINE, galeed::json::Value::Int(deadline)),
        (galeed_cli::names::D_ISSUED, galeed::json::Value::Int(1_700_000_000)),
        (galeed_cli::names::D_JUDGE, galeed::json::Value::Str(galeed::hexform::encode(&judge.address()))),
        (galeed_cli::names::D_PROTOCOL, galeed::json::Value::Str(format!("0x{}", "22".repeat(32)))),
        (galeed_cli::names::D_SCOPE_MD, galeed::json::Value::Str("查验交付物,逐项核对清单与照片。".repeat(9))),
        (galeed_cli::names::D_VERIFIER, galeed::json::Value::Str(me.to_string())),
    ];
    galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, judge, galeed::literals::SEAT_JUDGE, members, true).unwrap()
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

fn verifier(rows: u8) -> Vec<String> {
    let (_turn, d, me, mut p, ctx, mut t) = window("verifier", crate::roles::Role::Verifier);
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let notes: Vec<Vec<u8>> = (1..=rows).map(|i| note(&judge, &me, i, 1_900_000_000 + u64::from(i) * 86_400)).collect();
    let hashes: Vec<String> = notes.iter().map(|b| galeed::hexform::encode(&galeed_papers::doc::doc_id(b))).collect();
    let input = ledger_input(&judge, &hashes, 80.max(hashes.len() + 1));
    for b in &notes {
        crate::inbox::import(&d, &me, b, Some(input.clone()), 1_700_000_100).unwrap();
    }
    let n = usize::from(rows);
    let seat = format!("verifier{rows}");
    let mut faces = Vec::new();
    for (name, page, tab) in [("home", Page::Home, 0), ("tasks", Page::Tasks, 0), ("refusals", Page::Tasks, 1), ("ledger", Page::Ledger, 0), ("pass", Page::Pass, 0), ("report", Page::Report, 0), ("subs", Page::Subs, 0), ("alerts", Page::Alerts, 0)] {
        faces.push(measure(&mut p, &ctx, &mut t, &seat, name, page, tab, n));
    }
    faces
}

fn judge() -> Vec<String> {
    let (_turn, _d, me, mut p, ctx, mut t) = window("judge", crate::roles::Role::Judge);
    let said = |a: crate::action::Applied| format!("{a:?}");
    let genesis = said(crate::action::apply(p.shell(), crate::action::Action::Genesis { statement: "A judge's seat.".to_string() }));
    eprintln!("### judge genesis: {}", genesis.chars().take(200).collect::<String>());
    for i in 1..120 {
        let _ = crate::action::apply(p.shell(), crate::action::Action::Annotate { subject: String::new(), note_md: format!("注记第 {i} 条:案件往来与核查记录。") });
    }
    p.shell().desk.read_ledger();
    let entries = p.shell().desk.ledger.as_ref().and_then(|r| r.rows().ok().map(<[_]>::len)).unwrap_or(0);
    eprintln!("### judge ledger entries: {entries}");
    let venue = format!("0x{}", "44".repeat(20));
    let seats: Vec<crate::watch::Seat> = (0..35u64)
        .map(|i| crate::watch::Seat {
            case_id: format!("0x{:064x}", 0xca5e_0000u64 + i),
            seat: 0,
            at: venue.clone(),
            judge: me.to_ascii_lowercase(),
            state_name: "Seated".to_string(),
            block: Some(100 + i),
            parties: vec![format!("0x{:040x}", 0xa000 + i), format!("0x{:040x}", 0xb000 + i)],
            ..crate::watch::Seat::default()
        })
        .collect();
    let submissions: Vec<crate::verdict::Committed> = (0..60u64)
        .map(|i| crate::verdict::Committed { chain: 0, case_id: seats[(i % 35) as usize].case_id.clone(), at: venue.clone(), manifest: format!("0x{:064x}", 0x5b_0000u64 + i), by: format!("0x{:040x}", 0xc000 + i), block: 200 + i, log_index: 0, verifier: None, note_hash: None, produced: false })
        .collect();
    p.shell().desk.seats = seats;
    p.shell().desk.submissions = submissions;
    let mut faces = Vec::new();
    for (name, page) in [("home", Page::Home), ("cases", Page::Cases), ("verdicts", Page::Verdicts), ("ledger", Page::Ledger), ("studio", Page::Studio), ("guild", Page::Guild), ("tools", Page::Tools), ("wallet", Page::Wallet), ("alerts", Page::Alerts)] {
        faces.push(measure(&mut p, &ctx, &mut t, "judge", name, page, 0, entries));
    }
    faces
}

fn guild() -> Vec<String> {
    let (_turn, d, me, mut p, ctx, mut t) = window("guild", crate::roles::Role::Guild);
    let mut draft = crate::roster::Draft::default();
    draft.judges = (0..60u64).map(|i| crate::roster::Judge { addr: format!("0x{:040x}", 0x1_0000 + i), since: "2026-01-01".to_string(), carried: Vec::new() }).collect();
    draft.verifiers = (0..20u64).map(|i| crate::roster::Verifier { addr: format!("0x{:040x}", 0x2_0000 + i), name: format!("核验员 {i}"), ..crate::roster::Verifier::default() }).collect();
    let wrote = draft.write(&d, &me);
    eprintln!("### guild roster draft written: {wrote:?}");
    let mut faces = Vec::new();
    for (name, page) in [("home", Page::Home), ("guild", Page::Guild), ("ledger", Page::Ledger), ("studio", Page::Studio), ("cases", Page::Cases), ("stats", Page::Stats), ("review", Page::Review), ("tools", Page::Tools), ("alerts", Page::Alerts)] {
        faces.push(measure(&mut p, &ctx, &mut t, "guild", name, page, 0, 80));
    }
    faces
}

#[test]
#[ignore]
fn pages_measured() {
    if out().is_none() {
        return;
    }
    let mut all = Vec::new();
    all.extend(judge());
    all.extend(guild());
    all.extend(verifier(20));
    all.extend(verifier(40));
    if let Some(o) = out() {
        let _ = std::fs::write(o.join("pages.json"), format!("[{}]", all.join(",")));
    }
}
