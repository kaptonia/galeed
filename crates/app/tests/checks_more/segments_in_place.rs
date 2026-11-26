use app::action::{apply, Action, Applied};
use app::lang::{t, Key};
use app::nav::{tab as T, Place, View};
use galeed_ui::egui;

fn settle(s: &mut app::shell::Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    s.drain();
    while !s.tasks.flying().is_empty() && std::time::Instant::now() < until {
        s.drain();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    s.drain();
}

fn shell_with_ledger(ctx: &egui::Context, name: &str) -> app::shell::Shell {
    super::vault_open();
    let mut s = app::shell::Shell::boot(galeed_ui::skin::dress(ctx));
    s.reread_vault();
    let base = std::env::temp_dir().join(format!("gl-segments-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("home");
    super::seated(&mut s, &dir);
    answers!(apply(&mut s, Action::OpenHome { root: dir.display().to_string() }), Applied::Homed { .. });
    settle(&mut s);
    answers!(apply(&mut s, Action::Genesis { statement: name.into() }), Applied::Genesised { .. });
    settle(&mut s);
    let _ = apply(&mut s, Action::ReadLedger);
    settle(&mut s);
    s
}

#[test]
fn the_records_pages_segment_keeps_the_page_and_shows_the_queue() {
    if super::alone_in(module_path!(), "the_records_pages_segment_keeps_the_page_and_shows_the_queue") {
        return;
    }
    let ctx = egui::Context::default();
    let s = shell_with_ledger(&ctx, "log");
    let (_, r) = app::window::probe_seg_tab(&ctx, s, Place::View(View::Log, T::LOG_ENTRIES), t(Key::ItemUnanchored), 0.0, 1600.0, 760.0);
    assert!(r.pressed, "{r:?}");
    assert_eq!(r.entry_after, r.entry_before, "the page does not enter again: {r:?}");
    assert_eq!((r.route.as_str(), r.page.as_str(), r.history_empty), ("Log.1", "Queue", true), "{r:?}");
}
