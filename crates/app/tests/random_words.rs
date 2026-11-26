use galeed::json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const PASSCODE: &str = "crates/app/tests/data/passcode.txt";
const WORDS: &str = "crates/app/tests/data/mnemonic-anvil.txt";

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("galeed-random-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn owner_only(from: &Path, to: &Path) {
    use std::io::Write;
    let mut o = galeed_os::Options::new();
    o.write(true).create_new(true);
    galeed_os::owner_only(&mut o).open(to).unwrap().write_all(&std::fs::read(from).unwrap()).unwrap();
}

fn run(args: &[&str]) -> Value {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    galeed_cli::verbs::run(&galeed_cli::args::Args::read(args)).value
}

fn refused_with_the_systems_words(v: &Value, what: &str) {
    assert_eq!(v.get("ok"), Some(&Value::Bool(false)), "{what}: {v:?}");
    assert_eq!(v.get("reason").and_then(Value::as_str), Some("E_RANDOM"), "{what}: {v:?}");
    let detail = v.get("detail").and_then(Value::as_str).unwrap_or("");
    assert!(detail.contains("cannot be read here (pretended)"), "{what}: 系统原话不在 detail:{v:?}");
}

#[test]
fn the_systems_words_for_no_randomness_reach_the_answer_where_the_command_line_draws() {
    let d = scratch();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (pass, words) = (d.join("passcode.txt"), d.join("words.txt"));
    owner_only(&root.join(PASSCODE), &pass);
    owner_only(&root.join(WORDS), &words);
    std::fs::write(d.join("backup-password-source.txt"), "a backup password long enough").unwrap();
    owner_only(&d.join("backup-password-source.txt"), &d.join("backup-password.txt"));
    let at = |p: &str| d.join(p).display().to_string();
    let (vault, backups, pass_s, words_s) = (at("vault"), at("backups"), pass.display().to_string(), words.display().to_string());
    std::fs::create_dir_all(&backups).unwrap();

    assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(PathBuf::from(&vault)), user_home: None }));
    app::desk_port::install();
    let port = galeed_cli::vault_own::port();
    let phrase = std::fs::read_to_string(&words_s).unwrap();
    let entropy = port.words_entropy(phrase.trim()).ok().expect("the words read");
    let passcode = std::fs::read_to_string(&pass_s).unwrap();
    port.init(passcode.trim().as_bytes(), &entropy.0, "judge", "judge", 2).ok().expect("the vault is made");
    app::keybox::issue_credential(galeed_seal::credential::Term { issued: 2, expires: None }).ok().expect("the credential issued");
    let (key, _) = app::keybox::add_pass("random-words", 2).ok().expect("a program key");
    unsafe { std::env::set_var(galeed_seal::credential::PASS_ENV, key.expose()) };

    galeed_os::pretend_entropy_fails(true);
    let words_out = at("new-words.txt");
    let made = run(&["key-new", "--data", &vault, "--seat", "verifier", "--mnemonic-out", &words_out, "--label", "x", "--now", "3"]);
    refused_with_the_systems_words(&made, "key-new");
    assert!(!Path::new(&words_out).exists(), "没有随机就不写助记词档");
    let kept = run(&["vault-backup", "--data", &vault, "--backup-password-file", &at("backup-password.txt"), "--dir", &backups, "--now", "3"]);
    refused_with_the_systems_words(&kept, "vault-backup");
    assert!(std::fs::read_dir(&backups).unwrap().flatten().next().is_none(), "没有随机就不写备份");

    galeed_os::pretend_entropy_fails(false);
    let kept = run(&["vault-backup", "--data", &vault, "--backup-password-file", &at("backup-password.txt"), "--dir", &backups, "--now", "3"]);
    assert_eq!(kept.get("ok"), Some(&Value::Bool(true)), "{kept:?}");
    assert!(std::fs::read_dir(&backups).unwrap().flatten().next().is_some(), "一份备份");

    let _ = std::fs::remove_dir_all(&d);
}
