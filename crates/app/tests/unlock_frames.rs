use app::action::{apply, Action, Applied};
use app::shell::Shell;
use galeed_ui::egui;
use std::path::PathBuf;

fn root() -> PathBuf {
    let t = std::env::temp_dir();
    let base = if t.as_os_str().len() <= 40 { t } else { PathBuf::from("/tmp") };
    base.join(format!("glf-{}", std::process::id()))
}

#[test]
fn the_frames_after_unlock_read_nothing_that_has_not_moved() {
    let root = root();
    let _ = std::fs::remove_dir_all(&root);
    assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(root.join("m")), user_home: None }), "the places");
    app::keybox::set_pin("27618394").expect("the vault opens");
    let s = app::key::generate().expect("a fresh key");
    app::register::change(|reg| app::identity::add_existing(reg, &s, app::roles::Role::Judge, false, "")).expect("an identity");
    let ctx = egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    let at = root.join("h");
    let (row, seat) = app::register::now_row_listed().expect("the register").expect("an identity");
    let old = row.home(seat).expect("a seated home");
    app::register::change_listed(|reg| Ok(app::identity::rehome(reg, &old, &at))).expect("the register follows");
    assert!(shell.refresh_anchor().expect("the key reads back"), "the key is in the vault");
    let opening = apply(&mut shell, Action::OpenHome { root: at.display().to_string() });
    assert!(matches!(opening, Applied::Homed { .. }), "{opening:?}");
    let made = apply(&mut shell, Action::Genesis { statement: "一本账的开端".into() });
    assert!(matches!(made, Applied::Genesised { .. }), "{made:?}");
    for i in 0..40 {
        let _ = apply(&mut shell, Action::Annotate { subject: String::new(), note_md: format!("第 {i} 条") });
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mut w = app::window::UnseenProbe::new(shell);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut took: Vec<u128> = Vec::new();
    for _ in 0..12 {
        let t0 = std::time::Instant::now();
        w.pass(&ctx, 0.016);
        w.drawn(&ctx, 0.0);
        took.push(t0.elapsed().as_micros());
    }
    eprintln!("frames-after-unlock {}", took.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" "));
    let steady: Vec<u128> = took.iter().skip(4).copied().collect();
    assert!(steady.iter().all(|t| *t < 250_000), "a steady frame never waits a quarter second: {took:?}");
}
