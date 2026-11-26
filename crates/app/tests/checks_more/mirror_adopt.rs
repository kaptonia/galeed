use app::action::{apply, Action, Applied};
use std::path::PathBuf;

fn fresh_home(tag: &str) -> (app::shell::Shell, PathBuf) {
    super::vault_open();
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    let at = std::env::temp_dir().join(format!("gl-mirror-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    super::seated(&mut shell, &at);
    assert!(matches!(apply(&mut shell, Action::OpenHome { root: at.display().to_string() }), Applied::Homed { .. }));
    (shell, at)
}

fn entries_in_home(shell: &app::shell::Shell) -> Vec<Vec<u8>> {
    let mut items = shell.home.as_ref().expect("a home").ledger().expect("the ledger").pile().expect("its entries").items;
    items.sort();
    items
}

#[test]
fn a_second_instance_reading_a_home_adopts_nothing() {
    if super::alone_in(module_path!(), "a_second_instance_reading_a_home_adopts_nothing") {
        return;
    }
    let (_writer, at) = fresh_home("reader");
    let ctx = galeed_ui::egui::Context::default();
    let mut second = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    second.reread_vault();
    let _ = apply(&mut second, Action::OpenHome { root: at.display().to_string() });
    assert!(second.lock.as_ref().is_some_and(|l| !l.mode().writable()), "the second instance reads the home");
    let from = std::env::temp_dir().join(format!("gl-mirror-from-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&from);
    let got = apply(&mut second, Action::Adopt { dir: from.display().to_string() });
    assert!(matches!(&got, Applied::Trouble(f) if f.which() == Some(app::fault::Known::ReadOnly)), "refused as read-only: {got:?}");
    assert!(entries_in_home(&second).is_empty(), "nothing written");
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::remove_dir_all(&from);
}
