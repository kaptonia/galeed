use app::action::{apply, Action};
use app::update::Phase;
use std::sync::atomic::{AtomicBool, Ordering};

static HOLDING: AtomicBool = AtomicBool::new(false);

fn stand() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/update-hold")
}

fn pull(url: &str, most: u64, stop: &AtomicBool, out: &mut dyn std::io::Write) -> Result<(), String> {
    if stop.load(Ordering::SeqCst) {
        return Err(String::new());
    }
    let leaf = if url.ends_with("/releases") { "releases.json" } else { url.rsplit('/').next().unwrap_or_default() };
    let bytes = std::fs::read(stand().join(leaf)).map_err(|_| format!("{url} 404"))?;
    if bytes.len() as u64 > most {
        return Err(format!("{url} over {most}"));
    }
    if leaf == "releases.json" || leaf == app::update::SUMS {
        return out.write_all(&bytes).map_err(|e| e.to_string());
    }
    HOLDING.store(true, Ordering::SeqCst);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !stop.load(Ordering::SeqCst) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Err(String::new())
}

fn settle(shell: &mut app::shell::Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        shell.drain();
        if shell.tasks.flying().is_empty() || std::time::Instant::now() > until {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    shell.drain();
}

fn fetch_then_cancel(shell: &mut app::shell::Shell) {
    HOLDING.store(false, Ordering::SeqCst);
    assert!(matches!(apply(shell, Action::FetchUpdate), app::action::Applied::Started(_)), "the download starts");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !HOLDING.load(Ordering::SeqCst) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(HOLDING.load(Ordering::SeqCst), "the package is half down");
    let _ = apply(shell, Action::CancelUpdate);
    settle(shell);
    assert!(matches!(shell.update.phase, Phase::Found(_)), "a cancelled download leaves the release on offer: {:?}", shell.update.phase);
}

#[test]
fn a_check_after_a_cancelled_download_reads_the_release_page_and_so_does_the_timed_check() {
    let base = std::env::temp_dir().join(format!("gl-update-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(base.join("machine")), user_home: None });
    app::update::set_puller(Some(pull));
    app::update::set_source(Some(app::update::Source { base: "https://stand.invalid".into(), repo: app::own::UPDATE_REPO.into(), root: String::new(), chain: 1, registry: app::own::UPDATE_REGISTRY.into(), nodes: vec!["http://127.0.0.1:1/".into()] }));
    app::update::set_here(Some((0, 1, 3, 0)));
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));

    let _ = apply(&mut shell, Action::CheckUpdate);
    settle(&mut shell);
    assert!(matches!(shell.update.phase, Phase::Found(_)), "the stand lists a newer release: {:?}", shell.update.phase);

    fetch_then_cancel(&mut shell);
    let _ = apply(&mut shell, Action::CheckUpdate);
    settle(&mut shell);
    assert!(matches!(shell.update.phase, Phase::Found(_)), "victim: a user who cancelled one download is told the release page is unreachable: {:?}", shell.update.phase);

    shell.update.start(true);
    fetch_then_cancel(&mut shell);
    let far = app::when::wall_secs().saturating_add(app::update::EVERY);
    assert!(shell.update.due(true, true, false, far), "the timed check comes due");
    let _ = apply(&mut shell, Action::CheckUpdate);
    settle(&mut shell);
    assert!(matches!(shell.update.phase, Phase::Found(_)), "victim: the timed check after a cancelled download says unreachable and no new release is told: {:?}", shell.update.phase);

    app::update::set_source(None);
    app::update::set_here(None);
    app::update::set_puller(None);
    let _ = std::fs::remove_dir_all(&base);
}
