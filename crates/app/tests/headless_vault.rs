#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use galeed::json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const PASS: &str = "Zk4q8Lm2";
const WRONG: &str = "Zk4q8Lm3";
const WORDS: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

struct Bench {
    root: PathBuf,
    user: PathBuf,
    secrets: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

struct Ran {
    exit: i32,
    stdout: String,
    stderr: String,
}

impl Ran {
    fn value(&self) -> Value {
        galeed::json::parse(self.stdout.as_bytes()).unwrap_or_else(|_| panic!("not an answer: {:?} / {:?}", self.stdout, self.stderr))
    }

    fn word(&self, k: &str) -> String {
        self.value().member(k).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
    }

    fn refused(&self, exit: i32, reason: &str) {
        assert_eq!((self.exit, self.word("reason").as_str()), (exit, reason), "{} / {}", self.stdout, self.stderr);
    }

    fn misused(&self, first: &str) {
        assert_eq!((self.exit, self.stdout.as_str()), (2, ""), "a misuse: exit 2, nothing on stdout ({})", self.stderr);
        assert!(self.stderr.starts_with(first), "{first}: {}", self.stderr);
    }
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("zkh-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (user, secrets) = (root.join("u"), root.join("s"));
        for d in [&user, &secrets] {
            std::fs::create_dir_all(d).expect("dir");
        }
        let root = std::fs::canonicalize(&root).expect("root");
        Bench { user: root.join("u"), secrets: root.join("s"), root }
    }

    fn secret(&self, name: &str, text: &str, owner_only: bool) -> String {
        let p = self.secrets.join(name);
        let _ = std::fs::remove_file(&p);
        let mut f = galeed_os::open_owner_only(&p).expect("a secret file");
        std::io::Write::write_all(&mut f, format!("{text}\n").as_bytes()).expect("its bytes");
        if !owner_only {
            galeed_os::open_to_others(&p, false).expect("open to others");
        }
        p.display().to_string()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .env_clear().env(galeed_net::LOOPBACK_ONLY_VAR, "1")
            .env(galeed_os::HOME_VAR, &self.user)
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .env("GALEED_DESK_TIMEOUT_SECS", "5")
            .env(galeed_net::LOOPBACK_ONLY_VAR, "1")
            .current_dir(&self.root);
        c
    }

    fn run(&self, args: &[&str]) -> Ran {
        let o = self.command(args).stdin(Stdio::null()).output().expect("runs");
        Ran { exit: o.status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&o.stdout).into_owned(), stderr: String::from_utf8_lossy(&o.stderr).into_owned() }
    }

    fn machine(&self) -> PathBuf {
        galeed_os::machine::default_dir(&galeed_os::app_data_dir(&self.user))
    }

    fn listed(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![self.user.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push((p.strip_prefix(&self.user).unwrap_or(&p).display().to_string(), std::fs::read(&p).unwrap_or_default()));
                }
            }
        }
        out.sort();
        out
    }

    fn built(&self, label: &str) -> (String, String, String) {
        let (pass, words) = (self.secret("pass", PASS, true), self.secret_path("words"));
        let r = self.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-out", &words, "--name", "custom", "--label", label, "--statement", "a machine with no window"]);
        assert_eq!(r.exit, 0, "{} / {}", r.stdout, r.stderr);
        assert_eq!(r.word("state"), "rooted", "{}", r.stdout);
        (r.word("path"), r.word("data"), r.word("entry_id"))
    }
}

#[test]
fn a_machine_with_only_a_home_builds_its_vault_from_files_and_its_first_run_lands_as_the_window_lands_it() {
    let b = Bench::new("build");
    let (home, data, genesis) = b.built("server");
    assert_eq!(PathBuf::from(&data), b.machine(), "victim: an operator whose vault lands somewhere the next call does not look");
    let names: Vec<String> = std::fs::read_dir(&data).expect("the machine folder").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    for want in [galeed_seal::places::keybox_file_for(app::places::ACCOUNT), galeed_seal::places::registry_file_for(app::places::ACCOUNT)] {
        assert!(names.contains(&want), "the vault and the identity register the window's first run writes: {want} in {names:?}");
    }
    assert!(!names.iter().any(|n| galeed_seal::places::credential_file_account(n).is_some()), "no credential and no program key: {names:?}");
    assert!(Path::new(&home).starts_with(&data) && Path::new(&home).join("ledger").is_dir(), "the home opened under the machine: {home}");
    assert!(genesis.starts_with("0x") && genesis.len() == 66, "the home's genesis is written: {genesis}");
    let before = b.listed();
    let again = b.run(&["vault-init", "--passcode-file", &b.secret("pass2", PASS, true), "--mnemonic-file", &b.secret("words2", WORDS, true)]);
    again.refused(1, "E_PIN_SET");
    assert_eq!(b.listed(), before, "victim: one who runs the build again on a machine with a vault; not a byte of it changes");
}

#[test]
fn a_build_the_vault_would_refuse_or_secrets_others_can_read_write_nothing() {
    let b = Bench::new("refuse");
    let (pass, words) = (b.secret("pass", PASS, true), b.secret("words", WORDS, true));
    let open_pass = b.secret("open-pass", PASS, false);
    b.run(&["vault-init", "--passcode-file", &open_pass, "--mnemonic-file", &words]).misused("E_KEY ");
    let open_words = b.secret("open-words", WORDS, false);
    b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &open_words]).misused("E_KEY --mnemonic-file");
    b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &words, "--name", "nowhere"]).misused("E_ARGS --name");
    b.run(&["vault-init", "--passcode-file", &pass]).misused("E_ARGS ");
    b.run(&["vault-init", "--passcode-file", &b.secret("short", "1234", true), "--mnemonic-file", &words]).refused(1, "E_PIN_SHAPE");
    let bad = b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &b.secret("bad", "legal winner thank year", true)]);
    assert_eq!(bad.exit, 1, "{} / {}", bad.stdout, bad.stderr);
    assert!(bad.word("reason").starts_with("E_PHRASE"), "words that are not twelve are refused by name: {}", bad.stdout);
    let made: Vec<String> = b.listed().into_iter().map(|(n, _)| n).filter(|n| n.contains("keys-") || n.contains("identities-")).collect();
    assert!(made.is_empty(), "victim: an operator left with a half-built vault the next build refuses: {made:?}");
    let nohome = b.command(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &words]).env_remove(galeed_os::HOME_VAR).stdin(Stdio::null()).output().expect("runs");
    let said = String::from_utf8_lossy(&nohome.stdout);
    assert!(said.contains("\"reason\":\"E_NO_MACHINE\""), "no home and no data folder said by name: {said}");
    let fresh = b.secret_path("fresh-words");
    let r = b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-out", &fresh, "--name", "custom"]);
    assert_eq!(r.exit, 0, "{} / {}", r.stdout, r.stderr);
    let phrase = std::fs::read_to_string(&fresh).unwrap_or_default().trim().to_string();
    let two: Vec<&str> = phrase.split(' ').take(2).collect();
    assert!(!r.stdout.contains(&two.join(" ")) && !r.stderr.contains(&two.join(" ")), "the new words are never printed");
    assert_eq!(galeed_cli::secretfile::read(Path::new(&fresh)).map(|s| s.expose().split(' ').count()).ok(), Some(12), "twelve words, readable by their owner only");
}

#[test]
fn a_home_inside_its_machine_folder_with_no_credential_is_told_the_credential_is_missing_whatever_home_says() {
    let b = Bench::new("unfound");
    let (home, _, _) = b.built("server");
    let ledger = Path::new(&home).join("ledger").display().to_string();
    let o = b.command(&["anchor", "--ledger", &ledger]).env_remove(galeed_os::HOME_VAR).stdin(Stdio::null()).output().expect("runs");
    let r = Ran { exit: o.status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&o.stdout).into_owned(), stderr: String::from_utf8_lossy(&o.stderr).into_owned() };
    assert_eq!(r.word("reason"), "E_CREDENTIAL_MISSING", "victim: an operator under a service manager with no HOME, told the machine folder cannot be found while the home found it and only the credential is missing: {} / {}", r.stdout, r.stderr);
}

#[test]
fn imported_words_build_the_vault_and_leave_the_home_shut_until_the_chain_tail_is_checked() {
    let b = Bench::new("import");
    let (pass, words) = (b.secret("pass", PASS, true), b.secret("words", WORDS, true));
    let r = b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &words, "--name", "custom", "--label", "imported"]);
    assert_eq!((r.exit, r.word("state").as_str(), r.word("entry_id").as_str()), (0, "awaitsTailCheck", ""), "victim: one whose words already own a ledger elsewhere, handed a second root here: {} / {}", r.stdout, r.stderr);
    let ledger = format!("{}/ledger", r.word("path"));
    assert_eq!(std::fs::read_dir(&ledger).map(|d| d.count()).unwrap_or(99), 0, "no entry written: {ledger}");
    let keys = b.run(&["key-list", "--data", &r.word("data"), "--passcode-file", &pass]);
    assert!(keys.stdout.contains("\"label\":\"imported\""), "the identity is in the vault: {}", keys.stdout);
    let again = b.run(&["vault-init", "--passcode-file", &pass]);
    assert_eq!((again.exit, again.word("state").as_str()), (0, "awaitsTailCheck"), "victim: one whose first run stopped at the tail check, told E_PIN_SET with no way on: {} / {}", again.stdout, again.stderr);
    assert!(again.stderr.contains("vault-init --passcode-file"), "the next step is named: {}", again.stderr);
    b.run(&["vault-init", "--passcode-file", &pass, "--name", "mainnet"]).misused("E_ARGS --name");
    b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-file", &words]).misused("E_ARGS --mnemonic-file");
    let wrong = b.run(&["vault-init", "--passcode-file", &b.secret("wrong", WRONG, true)]);
    wrong.refused(1, "E_PIN_WRONG");
    assert_eq!(std::fs::read_dir(&ledger).map(|d| d.count()).unwrap_or(99), 0, "still no entry: {ledger}");
}

#[test]
fn five_wrong_passcodes_lock_the_vault_and_say_so() {
    let b = Bench::new("lock");
    let (_, data, _) = b.built("server");
    let wrong = b.secret("wrong", WRONG, true);
    let mut left = Vec::new();
    for _ in 0..5 {
        let r = b.run(&["key-list", "--data", &data, "--passcode-file", &wrong]);
        left.push((r.word("reason"), r.value().member("wrongCount").and_then(Value::as_int)));
    }
    assert_eq!(left.first(), Some(&("E_PASSCODE".to_string(), Some(1))), "each wrong try is counted and said: {left:?}");
    assert!(left.last().is_some_and(|(r, _)| r == "E_LOCKED" || r == "E_PASSCODE"), "{left:?}");
    let pass = b.secret("pass", PASS, true);
    b.run(&["key-list", "--data", &data, "--passcode-file", &pass]).refused(1, "E_LOCKED");
}

impl Bench {
    fn secret_path(&self, name: &str) -> String {
        self.secrets.join(name).display().to_string()
    }
}

#[test]
fn a_status_asked_with_a_wrong_passcode_says_so_and_does_not_hide_the_try() {
    let b = Bench::new("status-wrong");
    let (_, data, _) = b.built("server");
    let wrong = b.secret("wrong", WRONG, true);
    let r = b.run(&["vault-status", "--data", &data, "--passcode-file", &wrong]);
    r.refused(1, "E_PASSCODE");
    assert_eq!(r.value().member("wrongCount").and_then(Value::as_int), Some(1), "victim: a script polling the status with a wrong passcode file, its tries spent unseen");
    let pass = b.secret("pass", PASS, true);
    let ok = b.run(&["vault-status", "--data", &data, "--passcode-file", &pass]);
    assert_eq!(ok.exit, 0, "{} / {}", ok.stdout, ok.stderr);
}


#[test]
fn a_verb_that_names_its_identity_opens_the_vault_by_the_passcode_file_and_writes_the_home() {
    let b = Bench::new("named");
    let (pass, words) = (b.secret("pass", PASS, true), b.secret_path("words"));
    let r = b.run(&["vault-init", "--passcode-file", &pass, "--mnemonic-out", &words, "--name", "custom", "--label", "server"]);
    assert_eq!((r.exit, r.word("state").as_str()), (0, "rooted"), "{} / {}", r.stdout, r.stderr);
    let (home, data, id) = (r.word("path"), r.word("data"), r.word("id"));
    let note = b.root.join("note.md");
    std::fs::write(&note, "a note from a machine with no window\n").expect("a note");
    let entries = || std::fs::read_dir(Path::new(&home).join("ledger")).map(|d| d.count()).unwrap_or(0);
    let before = entries();
    let wrote = b.run(&["annotation", "--data", &data, "--vault", &data, "--as", &id, "--note-md", &note.display().to_string(), "--passcode-file", &pass]);
    assert_eq!(wrote.exit, 0, "victim: a service naming its identity, told no credential is there though its passcode file was given: {} / {}", wrote.stdout, wrote.stderr);
    assert_eq!(entries(), before + 1, "the entry lands in the home's ledger");
    let wrong = b.run(&["annotation", "--data", &data, "--vault", &data, "--as", &id, "--note-md", &note.display().to_string(), "--passcode-file", &b.secret("wrong", WRONG, true)]);
    wrong.refused(1, "E_PASSCODE");
    assert_eq!(entries(), before + 1, "a wrong passcode writes nothing");
}

fn chosen_with_no_window(tag: &str, name: &str) -> Vec<u64> {
    let b = Bench::new(tag);
    let (_, data, _) = b.built("first");
    let pass = b.secret("pass", PASS, true);
    let chose = b.run(&["network-choose", "--data", &data, "--passcode-file", &pass, "--name", name]);
    assert_eq!(chose.exit, 0, "{} / {}", chose.stdout, chose.stderr);
    let listed = b.run(&["chain-list", "--data", &data, "--passcode-file", &pass]);
    assert_eq!(listed.exit, 0, "{} / {}", listed.stdout, listed.stderr);
    let v = listed.value();
    let rows = v.member("chains").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
    let words = |c: &Value, k: &str| c.member(k).and_then(Value::as_arr).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
    let mut chains = Vec::new();
    for (i, c) in rows.iter().enumerate() {
        let id = c.member("chain").and_then(Value::as_int).unwrap_or(0);
        let row = app::deploy::KNOWN.iter().find(|d| d.chain_id == id).unwrap_or_else(|| panic!("{id}: a row of the table"));
        let standing = c.member("standing").and_then(|s| s.as_str().map(str::to_string)).unwrap_or_default();
        assert_eq!(standing, if i == 0 { "first" } else { "added" }, "{id}: the first writes, the others watch");
        assert_eq!(words(c, "nodes").len(), row.nodes.len(), "{id}: the row's public nodes; victim: a chain read through fewer witnesses than the table gives");
        let public = galeed_chain::deploy::keeps_its_nodes(id, &row.registry_address().0, &row.nodes.iter().map(|u| u.to_string()).collect::<Vec<_>>());
        assert_eq!(words(c, "logIndexes").len(), if public { row.log_indexes.len() } else { 0 }, "{id}: the row's log index when its nodes are the public ones; victim: a chain asked every log of its public nodes alone");
        chains.push(id);
    }
    chains
}

#[test]
fn a_rooted_home_with_no_writing_chain_choosing_mainnet_writes_on_mainnet() {
    assert_eq!(chosen_with_no_window("root3", "mainnet"), vec![galeed_cli::chain::ROWS[0].id], "guards a home whose ledger came before its network taking one as a new home does; victim: a server built with --name custom left with no chain");
}

#[test]
fn a_rooted_home_with_no_writing_chain_choosing_the_test_row_writes_on_it() {
    let test = app::deploy::test_row().expect("the test row").chain_id;
    assert_eq!(chosen_with_no_window("roott3", "sepolia"), vec![test], "guards a home whose ledger came before its network taking test mode as a new home does; victim: a server meaning to test writing to Sepolia outside test mode");
}
