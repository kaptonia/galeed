#![allow(dead_code)]

use std::path::Path;

pub const PIN: &str = "49285037";

const DIR_VAR: &str = "GL_FIXTURE_DIR";
const WORDS_VAR: &str = "GL_FIXTURE_WORDS";
const SEATS_VAR: &str = "GL_FIXTURE_SEATS";
const NOW_VAR: &str = "GL_FIXTURE_NOW";
const WRONG_VAR: &str = "GL_FIXTURE_WRONG";
const ONLY_VAR: &str = "GL_FIXTURE_CREDENTIAL_ONLY";
const MARK_VAR: &str = "GL_FIXTURE_MARK";
const SAID: &str = "GL-FIXTURE-ADDRESSES ";

fn fixture_name() -> String {
    match module_path!().split_once("::") {
        Some((_, m)) => format!("{m}::fixture_sealed_machine"),
        None => "fixture_sealed_machine".to_string(),
    }
}

pub fn sealed_machine(dir: &Path, words: &str, seats: &[&str], now: u64) -> Vec<String> {
    made(dir, words, seats, now, 0)
}

pub fn sealed_machine_tried(dir: &Path, words: &str, seats: &[&str], now: u64, wrong: u64) -> Vec<String> {
    made(dir, words, seats, now, wrong)
}

pub fn credential_for(dir: &Path, now: u64) {
    let me = std::env::current_exe().expect("this test binary");
    let out = std::process::Command::new(me)
        .args([fixture_name().as_str(), "--exact", "--nocapture", "--test-threads=1"])
        .env(DIR_VAR, dir)
        .env(ONLY_VAR, "1")
        .env(NOW_VAR, now.to_string())
        .output()
        .expect("the fixture runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(text.contains(SAID), "the credential was not issued:\n{text}\n{}", String::from_utf8_lossy(&out.stderr));
}

pub fn mark_homes(dir: &Path, addresses: &[&str], now: u64) {
    let me = std::env::current_exe().expect("this test binary");
    let out = std::process::Command::new(me)
        .args([fixture_name().as_str(), "--exact", "--nocapture", "--test-threads=1"])
        .env(DIR_VAR, dir)
        .env(MARK_VAR, addresses.join(","))
        .env(NOW_VAR, now.to_string())
        .output()
        .expect("the fixture runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(text.contains(SAID), "the homes were not marked:\n{text}\n{}", String::from_utf8_lossy(&out.stderr));
}

fn made(dir: &Path, words: &str, seats: &[&str], now: u64, wrong: u64) -> Vec<String> {
    std::fs::create_dir_all(dir).expect("the folder");
    let me = std::env::current_exe().expect("this test binary");
    let out = std::process::Command::new(me)
        .args([fixture_name().as_str(), "--exact", "--nocapture", "--test-threads=1"])
        .env(DIR_VAR, dir)
        .env(WORDS_VAR, words)
        .env(SEATS_VAR, seats.join(","))
        .env(NOW_VAR, now.to_string())
        .env(WRONG_VAR, wrong.to_string())
        .output()
        .expect("the fixture runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = text.lines().find_map(|l| l.find(SAID).map(|i| l[i + SAID.len()..].trim())).unwrap_or_else(|| panic!("the machine was not made:\n{text}\n{}", String::from_utf8_lossy(&out.stderr)));
    line.split(',').map(str::to_string).collect()
}

#[test]
fn fixture_sealed_machine() {
    let Ok(dir) = std::env::var(DIR_VAR) else { return };
    let dir = std::path::PathBuf::from(dir);
    let now: u64 = std::env::var(NOW_VAR).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    if let Ok(seats) = std::env::var(MARK_VAR) {
        app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(dir), user_home: None });
        app::desk_port::install();
        app::keybox::unlock(PIN).ok().expect("the vault opens with the desktop's passcode");
        for a in seats.split(',').filter(|a| !a.is_empty()) {
            let home = app::endpoints::family_home(&dir_of(), a).expect("the seat's home");
            app::restorex::mark(&home).ok().expect("the mark placed");
        }
        println!("{SAID}");
        return;
    }
    if std::env::var(ONLY_VAR).is_ok() {
        app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(dir), user_home: None });
        app::desk_port::install();
        app::keybox::unlock(PIN).ok().expect("the vault opens with the desktop's passcode");
        app::keybox::issue_credential(galeed_seal::credential::Term { issued: now, expires: None }).ok().expect("the credential issued");
        keep_pass(&dir_of(), now);
        println!("{SAID}");
        return;
    }
    let words = std::env::var(WORDS_VAR).expect("words");
    let seats: Vec<&'static str> = std::env::var(SEATS_VAR)
        .expect("seats")
        .split(',')
        .map(|s| galeed::literals::SEATS.into_iter().find(|x| *x == s).expect("a seat"))
        .collect();
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(dir), user_home: None });
    app::desk_port::install();
    let port = galeed_cli::vault_own::port();
    let entropy = port.words_entropy(&words).ok().expect("the words read");
    let first = port.init(PIN.as_bytes(), &entropy.0, seats[0], seats[0], now).ok().expect("the vault is made");
    let mut all = vec![first.clone()];
    for s in &seats[1..] {
        all.push(port.add_words(&entropy.0, s, s, now).ok().expect("the seat taken from the same words"));
    }
    for a in &all {
        if let Some(home) = app::endpoints::family_home(&dir_of(), a) {
            let mut s = app::settings::Settings::read(&home).ok().expect("the seat's home settings read");
            s.put_write(galeed_cli::chain::first().id, app::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
            s.write(&home).ok().expect("the seat's home settings written");
        }
    }
    app::keybox::issue_credential(galeed_seal::credential::Term { issued: now, expires: None }).ok().expect("the credential issued");
    keep_pass(&dir_of(), now);
    let wrong: u64 = std::env::var(WRONG_VAR).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    if wrong > 0 {
        app::keybox::lock();
        for _ in 0..wrong {
            let _ = app::keybox::unlock("11223344");
        }
    }
    println!("{SAID}{}", all.join(","));
}

fn dir_of() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var(DIR_VAR).expect("the folder"))
}

fn keep_pass(dir: &Path, now: u64) {
    use std::io::Write;
    let (pass, _) = app::keybox::add_pass("test", now).ok().expect("a program key");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(pass_file(dir)).and_then(|mut f| f.write_all(pass.expose().as_bytes())).expect("the key kept for the tests");
}

pub fn pass_file(dir: &Path) -> std::path::PathBuf {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir.with_file_name(format!("{name}.test-cli-pass"))
}

pub fn pass_of(dir: &Path) -> Option<String> {
    std::fs::read_to_string(pass_file(dir)).ok().map(|s| s.trim().to_string())
}

pub fn pass_for<S: AsRef<str>>(cwd: &Path, args: &[S]) -> Option<String> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    args.windows(2).filter(|w| matches!(w[0], "--data" | "--vault" | "--ledger")).find_map(|w| {
        let at = w[1].strip_prefix("~/").map_or_else(|| cwd.join(w[1]), |rest| cwd.join(rest));
        at.ancestors().find_map(pass_of)
    })
}

pub fn with_pass<S: AsRef<str>>(cmd: &mut std::process::Command, cwd: &Path, args: &[S]) {
    if let Some(p) = pass_for(cwd, args) {
        cmd.env(galeed_seal::credential::PASS_ENV, p);
    }
}

pub const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

pub fn without_credential(dir: &Path) {
    galeed_seal::credential::remove(dir, app::places::ACCOUNT).ok().expect("removed");
}
