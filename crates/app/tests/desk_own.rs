#![cfg(unix)]

use galeed::json::Value;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");

struct Bench {
    root: PathBuf,
    home: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("gdc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (machine, home) = (root.join("m"), root.join("h"));
        for d in [&machine, &home] {
            std::fs::create_dir_all(d).expect("dir");
        }
        let (machine, home) = (std::fs::canonicalize(&machine).expect("machine"), std::fs::canonicalize(&home).expect("home"));
        std::fs::create_dir_all(galeed_os::machine::pointer_dir(&root)).expect("pointer dir");
        std::fs::write(galeed_os::machine::pointer_dir(&root).join(galeed_os::machine::POINTER), format!("{}\n", machine.display())).expect("pointer");
        Bench { root, home }
    }

    fn run(&self, args: &[&str]) -> (i32, Vec<u8>, String) {
        let mut c = Command::new(BIN);
        c.args(args).env(galeed_os::HOME_VAR, &self.root).env("LANG", "en_US.UTF-8").env_remove("LC_ALL").env_remove("LC_MESSAGES").env_remove("LANGUAGE");
        let out = galeed_os::spawn(c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()))
            .expect("runs")
            .wait_with_output()
            .expect("waits");
        (out.status.code().unwrap_or(-1), out.stdout, String::from_utf8_lossy(&out.stderr).into_owned())
    }

    fn home(&self) -> &str {
        self.home.to_str().expect("utf-8")
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn json(b: &[u8]) -> Value {
    galeed::json::accept(b).unwrap_or_else(|_| panic!("not one canonical value: {}", String::from_utf8_lossy(b)))
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

#[test]
fn a_data_directory_the_desk_holds_is_not_written_beside_it() {
    let b = Bench::new("held");
    let note = b.root.join("note.md");
    std::fs::write(&note, "n").expect("note");
    let lock = b.home.join("keyed").join("judge").join("settings").join("writer.lock");
    std::fs::create_dir_all(lock.parent().unwrap()).expect("settings");
    let held = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&lock).expect("lock file");
    held.try_lock().expect("the stand-in desk holds the lock");
    let before: Vec<_> = std::fs::read_dir(&b.home).expect("read").collect();
    let key = b.root.join("no.key");
    let (exit, out, err) = b.run(&["annotation", "--data", b.home(), "--key-file", key.to_str().unwrap(), "--note-md", note.to_str().unwrap()]);
    assert_eq!(exit, 1, "{err}");
    assert_eq!(text(&json(&out), "reason"), "E_HOME_HELD");
    assert_eq!(std::fs::read_dir(&b.home).expect("read").count(), before.len(), "not a byte written");
    drop(held);
    let (_, out, err) = b.run(&["annotation", "--data", b.home(), "--key-file", key.to_str().unwrap(), "--note-md", note.to_str().unwrap()]);
    assert!(out.is_empty() || text(&json(&out), "reason") != "E_HOME_HELD", "no desk, no such refusal: {err}");
}

#[test]
fn the_three_message_reads_that_pull_wait_for_the_desk_and_the_status_does_not() {
    let b = Bench::new("msgheld");
    let lock = b.home.join("keyed").join("judge").join("settings").join("writer.lock");
    std::fs::create_dir_all(lock.parent().unwrap()).expect("settings");
    let held = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&lock).expect("lock file");
    held.try_lock().expect("the stand-in desk holds the lock");
    let key = b.root.join("no.key");
    let key = key.to_str().unwrap();
    let case = format!("0x{}", "11".repeat(32));
    let contract = format!("0x{}", "22".repeat(20));
    for verb in [galeed_cli::names::A_MSG_LINES, galeed_cli::names::A_MSG_LIST, galeed_cli::names::A_MSG_INBOX] {
        let mut args = vec![verb, "--data", b.home(), "--key-file", key];
        if verb != galeed_cli::names::A_MSG_INBOX {
            args.extend(["--case", case.as_str(), "--contract", contract.as_str()]);
        }
        let (exit, out, err) = b.run(&args);
        assert_eq!((exit, text(&json(&out), "reason")), (1, "E_HOME_HELD".to_string()), "{verb}: victim: a judge whose desk is open while a program pulls into the same home: {err}");
    }
    let (_, out, err) = b.run(&[galeed_cli::names::A_MSG_STATUS, "--data", b.home(), "--key-file", key]);
    assert!(out.is_empty() || text(&json(&out), "reason") != "E_HOME_HELD", "the status writes nothing and waits for no desk: {err}");
    drop(held);
}
