use std::path::PathBuf;

fn machine() -> PathBuf {
    let d = std::env::temp_dir().join(format!("galeed-wizard-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn the_wizards_passcode_row_takes_what_is_typed() {
    let dir = machine();
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(dir.clone()), user_home: None });
    let ctx = egui::Context::default();
    let shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    app::lang::set(app::lang::Lang::Zh);
    let (_, before) = app::window::probe_wizard_pin(&ctx, shell, "", 1280.0, 820.0);
    assert!(!before.iter().any(|s| s == app::lang::t(app::lang::Key::PinAgain)), "nothing typed, nothing asked again: {before:?}");
    let shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let (_, after) = app::window::probe_wizard_pin(&ctx, shell, "a7k2m9q4", 1280.0, 820.0);
    assert!(after.iter().any(|s| s == app::lang::t(app::lang::Key::PinAgain)), "the typed passcode is taken and asked again: {after:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_pass_check_is_a_key_in_the_column_while_there_is_no_vault() {
    let dir = machine();
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(dir.clone()), user_home: None });
    let ctx = egui::Context::default();
    app::lang::set(app::lang::Lang::Zh);
    let shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    assert!(shell.vault.absent(), "a machine with no vault yet");
    let (_, texts, _) = app::window::probe_wizard_step(&ctx, shell, app::nav::Place::Home, app::nav::Step::Pin, 1280.0, 820.0);
    let at = |word: &str| texts.iter().find(|d| d.text == word).map(|d| d.rect).unwrap_or_else(|| panic!("{word:?} is drawn: {:?}", texts.iter().map(|d| &d.text).collect::<Vec<_>>()));
    let door = at(app::lang::t(app::lang::Key::DoorEntry));
    let lang = at(app::lang::Lang::Zh.label());
    let card = texts.iter().filter(|d| d.text == app::lang::t(app::lang::Key::WizPinTitle)).map(|d| d.rect.min.x).fold(0.0, f32::max);
    assert!(door.max.x <= galeed_ui::tokens::RAIL_W, "the pass check is in the column: {door:?}");
    assert!(door.max.x < card, "never in the step's card: {door:?}, the card at x {card}");
    assert!(door.min.y >= lang.max.y, "under the language switch, the component's order: {door:?} under {lang:?}");
    assert!((door.min.x - lang.min.x).abs() < 24.0, "at the column's left, with the language: {door:?} {lang:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
