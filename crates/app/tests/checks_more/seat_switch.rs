use app::action::{apply, apply_settled, Action, Applied};
use app::roles::Role;
use app::task::Kind;

fn drain_until_still(shell: &mut app::shell::Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell.tasks.in_flight(Kind::Seat) && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    shell.drain();
}

fn register_seat() -> Option<Role> {
    app::register::read().ok().flatten().and_then(|r| r.current.map(|(_, s)| s))
}

#[test]
fn a_seat_switch_runs_in_the_background_and_the_last_press_stands() {
    if super::alone_in(module_path!(), "a_seat_switch_runs_in_the_background_and_the_last_press_stands") {
        return;
    }
    super::vault_open();
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let words = app::action::ImportForm::Words("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".to_string().into());
    let started = apply(&mut shell, Action::ImportIdentity { form: words, seat: Role::Judge, label: "a".into(), network: app::deploy::CUSTOM.into() });
    assert!(!matches!(started, Applied::Trouble(_)), "{started:?}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell.tasks.in_flight(Kind::Vault) && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shell.drain();
    assert_eq!((register_seat(), shell.settings.role), (Some(Role::Judge), Role::Judge));
    let home_before = shell.home.as_ref().map(|h| h.root().to_path_buf());
    answers!(apply(&mut shell, Action::SwitchRole { to: Role::Guild }), Applied::Started(Kind::Seat));
    assert_eq!((shell.seat_wish, shell.settings.role), (Some(Role::Guild), Role::Judge), "the control moves, the shell stays until it lands");
    assert_eq!(shell.home.as_ref().map(|h| h.root().to_path_buf()), home_before, "no home opened on the window's thread");
    drain_until_still(&mut shell);
    assert_eq!((register_seat(), shell.settings.role, shell.seat_wish), (Some(Role::Guild), Role::Guild, None), "landed on the guild seat");
    assert_ne!(shell.home.as_ref().map(|h| h.root().to_path_buf()), home_before, "in the other seat's home");
    answers!(apply(&mut shell, Action::SwitchRole { to: Role::Verifier }), Applied::Started(Kind::Seat));
    answers!(apply(&mut shell, Action::SwitchRole { to: Role::Judge }), Applied::Started(Kind::Seat));
    assert_eq!(shell.seat_wish, Some(Role::Judge), "the second press turned the wish round");
    drain_until_still(&mut shell);
    assert_eq!((register_seat(), shell.settings.role, shell.seat_wish), (Some(Role::Judge), Role::Judge, None), "the last press stands");
    let guild_home = app::register::read().ok().flatten().and_then(|r| r.now().and_then(|(row, _)| row.home(Role::Guild))).expect("the guild seat's home");
    let aside = guild_home.with_extension("aside");
    std::fs::rename(&guild_home, &aside).expect("moved");
    std::fs::write(&guild_home, b"not a home").expect("a file");
    answers!(apply_settled(&mut shell, Action::SwitchRole { to: Role::Guild }), Applied::Trouble(_));
    assert_eq!((register_seat(), shell.settings.role, shell.seat_wish), (Some(Role::Judge), Role::Judge, None), "the register put back, the control on the seat it was");
    std::fs::remove_file(&guild_home).expect("gone");
    std::fs::rename(&aside, &guild_home).expect("back");
}

fn register_now() -> Option<(String, Role)> {
    app::register::read().ok().flatten().and_then(|r| r.current.clone())
}

fn import_words(shell: &mut app::shell::Shell, words: &str, label: &str) -> String {
    let before: Vec<String> = app::register::read().ok().flatten().map(|r| r.rows.iter().map(|x| x.id.clone()).collect()).unwrap_or_default();
    let form = app::action::ImportForm::Words(words.to_string().into());
    let started = apply(shell, Action::ImportIdentity { form, seat: Role::Judge, label: label.into(), network: app::deploy::CUSTOM.into() });
    assert!(!matches!(started, Applied::Trouble(_)), "{label}: {started:?}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while shell.tasks.in_flight(Kind::Vault) && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shell.drain();
    app::register::read().ok().flatten().and_then(|r| r.rows.iter().map(|x| x.id.clone()).find(|id| !before.contains(id))).unwrap_or_else(|| panic!("{label}: no row added"))
}

#[test]
fn an_identity_switch_runs_in_the_background_and_the_last_asked_stands() {
    if super::alone_in(module_path!(), "an_identity_switch_runs_in_the_background_and_the_last_asked_stands") {
        return;
    }
    super::vault_open();
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let a = import_words(&mut shell, "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about", "a");
    let b = import_words(&mut shell, "legal winner thank year wave sausage worth useful legal winner thank yellow", "b");
    let c = import_words(&mut shell, "letter advice cage absurd amount doctor acoustic avoid letter advice cage above", "c");
    assert_eq!(register_now(), Some((c.clone(), Role::Judge)), "the last imported is current");
    let home_before = shell.home.as_ref().map(|h| h.root().to_path_buf());
    answers!(apply(&mut shell, Action::SwitchIdentity { id: a.clone() }), Applied::Started(Kind::Seat));
    assert_eq!(shell.home.as_ref().map(|h| h.root().to_path_buf()), home_before, "no home opened on the window's thread");
    drain_until_still(&mut shell);
    assert_eq!(register_now(), Some((a.clone(), Role::Judge)), "landed on the identity asked for");
    assert_ne!(shell.home.as_ref().map(|h| h.root().to_path_buf()), home_before, "in its home");
    answers!(apply(&mut shell, Action::SwitchIdentity { id: b.clone() }), Applied::Started(Kind::Seat));
    answers!(apply(&mut shell, Action::SwitchIdentity { id: c.clone() }), Applied::Started(Kind::Seat));
    assert_eq!(shell.identity_wish.as_deref(), Some(c.as_str()), "the second asked is wished");
    drain_until_still(&mut shell);
    assert_eq!((register_now(), shell.identity_wish.clone()), (Some((c.clone(), Role::Judge)), None), "the last asked stands");
    answers!(apply_settled(&mut shell, Action::SwitchIdentity { id: b.clone() }), Applied::IdentitySwitched { .. });
    assert_eq!(register_now(), Some((b.clone(), Role::Judge)));
    let a_home = app::register::read().ok().flatten().and_then(|r| r.find(&a).and_then(|row| row.home(Role::Judge))).expect("a's home");
    let aside = a_home.with_extension("aside");
    std::fs::rename(&a_home, &aside).expect("moved");
    std::fs::write(&a_home, b"not a home").expect("a file");
    let home_b = shell.home.as_ref().map(|h| h.root().to_path_buf());
    answers!(apply_settled(&mut shell, Action::SwitchIdentity { id: a.clone() }), Applied::Trouble(_));
    assert_eq!((register_now(), shell.home.as_ref().map(|h| h.root().to_path_buf())), (Some((b.clone(), Role::Judge)), home_b), "the register put back on the identity it named, the shell where it was");
    std::fs::remove_file(&a_home).expect("gone");
    std::fs::rename(&aside, &a_home).expect("back");
}
