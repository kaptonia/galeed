use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const KEY: &str = "59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(tag: &str) -> Scratch {
    let p = std::env::temp_dir().join(format!("gl-cli-handoff-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a scratch place");
    Scratch(p)
}

fn run(dir: &Path, home: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env(galeed_os::HOME_VAR, home)
        .env("LANG", "en_US.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANGUAGE")
        .output()
        .expect("runs");
    let err = String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or_default().to_string();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), err)
}

fn member(out: &str, k: &str) -> String {
    let v = galeed::json::parse(out.as_bytes()).unwrap_or(galeed::json::Value::Null);
    match v.member(k) {
        Some(galeed::json::Value::Str(s)) => s.clone(),
        Some(galeed::json::Value::Int(n)) => n.to_string(),
        Some(other) => format!("{other:?}"),
        None => String::new(),
    }
}

fn key_file(dir: &Path) -> String {
    let p = dir.join("judge.key");
    if !p.exists() {
        let mut o = galeed_os::Options::new();
        o.write(true).create_new(true);
        std::io::Write::write_all(&mut galeed_os::owner_only(&mut o).open(&p).expect("the key file"), KEY.as_bytes()).expect("written");
    }
    p.display().to_string()
}

fn place(dir: &Path, name: &str) -> String {
    dir.join(name).join("ledger").display().to_string()
}

fn a_ledger(dir: &Path, home: &Path, name: &str) {
    std::fs::write(dir.join("statement.md"), b"start").expect("a statement");
    let data = dir.join(format!("{name}-data"));
    let (code, out, err) = run(dir, home, &["init", "--data", &data.display().to_string(), "--key-file", &key_file(dir), "--statement", "statement.md"]);
    assert_eq!(code, 0, "{out} {err}");
    let made = galeed_store::places::ledger_dir(&data, &member(&out, "root")).expect("the ledger's folder");
    std::fs::create_dir_all(dir.join(name)).expect("the place");
    std::fs::rename(made, place(dir, name)).expect("moved to the place");
    assert_eq!(write(dir, home, name, "a record").0, 0);
}

fn write(dir: &Path, home: &Path, name: &str, note: &str) -> (i32, String, String) {
    std::fs::write(dir.join("note.md"), note).expect("a note");
    run(dir, home, &["annotation", "--ledger", &place(dir, name), "--key-file", &key_file(dir), "--note-md", "note.md"])
}

fn hand(dir: &Path, home: &Path, name: &str, out: &str) -> (i32, String, String) {
    run(dir, home, &["hand-over", "--ledger", &place(dir, name), "--out", out])
}

fn take(dir: &Path, home: &Path, name: &str, file: &str) -> (i32, String, String) {
    run(dir, home, &["take-over", "--ledger", &place(dir, name), "--handoff", file])
}

fn pile(dir: &Path, name: &str) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = std::fs::read_dir(place(dir, name)).expect("dir").filter_map(|e| e.ok()).filter_map(|e| std::fs::read(e.path()).ok()).filter(|b| galeed::entry::check(b).is_ok()).collect();
    v.sort();
    v
}

fn count(dir: &Path, name: &str) -> usize {
    pile(dir, name).len()
}

#[test]
fn a_ledger_goes_to_the_other_place_and_back_one_writer_at_a_time() {
    let w = scratch("pen");
    let (ha, hb) = (w.0.join("home-a"), w.0.join("home-b"));
    a_ledger(&w.0, &ha, "a");
    let (code, out, _) = hand(&w.0, &ha, "a", "h1.glhand");
    assert_eq!(code, 0, "{out}");
    let h1 = member(&out, "handoff");
    assert_eq!(member(&out, "entries"), "2");
    assert!(galeed_glue::container::is_container_at(&w.0.join("h1.glhand")), "one file");
    let (code, out, err) = write(&w.0, &ha, "a", "after handing");
    assert_eq!((code, member(&out, "reason"), member(&out, "handoff")), (1, "E_HANDED_OFF".into(), h1.clone()), "{err}");
    let (code, out, _) = hand(&w.0, &ha, "a", "h1-again.glhand");
    assert_eq!((code, member(&out, "handoff")), (0, h1.clone()), "the same handoff");
    let (code, out, _) = take(&w.0, &hb, "b", "h1.glhand");
    assert_eq!((code, member(&out, "count"), member(&out, "handoff")), (0, "2".into(), h1.clone()), "{out}");
    assert_eq!(write(&w.0, &hb, "b", "on b").0, 0, "the pen is at b");
    let (code, out, _) = hand(&w.0, &hb, "b", "h2.glhand");
    assert_eq!(code, 0, "{out}");
    let h2 = member(&out, "handoff");
    assert_ne!(h1, h2);
    let (code, out, _) = take(&w.0, &ha, "a", "h1.glhand");
    assert_eq!((code, member(&out, "reason"), member(&out, "token"), member(&out, "handoff")), (1, "E_HANDOFF".into(), "NOT_BACK".into(), h1.clone()));
    let before = count(&w.0, "a");
    let (code, out, _) = take(&w.0, &ha, "a", "h2.glhand");
    assert_eq!((code, member(&out, "count")), (0, "1".into()), "{out}");
    assert_eq!(count(&w.0, "a"), before + 1, "the one entry a lacked");
    assert_eq!(write(&w.0, &ha, "a", "back at a").0, 0, "a writes again");
    assert_eq!(member(&write(&w.0, &hb, "b", "b again").1, "reason"), "E_HANDED_OFF");
    assert_eq!(member(&take(&w.0, &hb, "b", "h2.glhand").1, "token"), "NOT_BACK");
    let (code, out, _) = take(&w.0, &ha, "a", "h2.glhand");
    assert_eq!((code, member(&out, "token")), (1, "AHEAD".into()), "{out}");
    assert!(!member(&out, galeed_cli::names::K_ENTRY_ID).is_empty(), "names the entry: {out}");
}

#[test]
fn a_file_that_is_no_handoff_or_not_one_line_is_refused_by_name() {
    let w = scratch("refused");
    let h = w.0.join("home");
    a_ledger(&w.0, &h, "a");
    std::fs::write(w.0.join("plain.txt"), b"not a handoff").expect("a file");
    let (code, out, _) = take(&w.0, &h, "a", "plain.txt");
    assert_eq!((code, member(&out, "reason"), member(&out, "token")), (1, "E_HANDOFF".into(), "E_FILE_MAGIC".into()));
    let bare = galeed_cli::handoff_own::kitout::Bundle { entries: pile(&w.0, "a"), note: "no note".into(), ..Default::default() };
    galeed_cli::handoff_own::kitout::export(&w.0.join("kit.glkit"), bare, galeed_cli::handoff_own::kitout::Form::File).ok().expect("laid");
    let (code, out, _) = take(&w.0, &h, "a", "kit.glkit");
    assert_eq!((code, member(&out, "token")), (1, "E_HANDOFF_NOTE".into()));
    std::fs::create_dir_all(place(&w.0, "y")).expect("y");
    for e in std::fs::read_dir(place(&w.0, "a")).expect("a").filter_map(|e| e.ok()) {
        let b = std::fs::read(e.path()).expect("an entry");
        if galeed::entry::check(&b).map(|x| x.seq == 0).unwrap_or(false) {
            std::fs::copy(e.path(), std::path::Path::new(&place(&w.0, "y")).join(e.file_name())).expect("genesis copied");
        }
    }
    assert_eq!(write(&w.0, &h, "y", "other one").0, 0);
    let mut both = pile(&w.0, "a");
    both.extend(pile(&w.0, "y"));
    both.sort();
    both.dedup();
    let note = galeed_seal::handover::Note { id: galeed_seal::handover::HandId([9; 16]), after: None };
    let bundle = galeed_cli::handoff_own::kitout::Bundle { entries: both, files: vec![(galeed_glue::names::HANDOFF_NOTE.into(), note.bytes())], note: "fork".into(), ..Default::default() };
    galeed_cli::handoff_own::kitout::export(&w.0.join("fork.glhand"), bundle, galeed_cli::handoff_own::kitout::Form::File).ok().expect("laid");
    let before = count(&w.0, "a");
    let (code, out, _) = take(&w.0, &h, "a", "fork.glhand");
    assert_eq!((code, member(&out, "token")), (1, "NOT_ONE_LINE".into()), "{out}");
    assert_eq!(count(&w.0, "a"), before, "nothing written");
    std::fs::create_dir_all(place(&w.0, "z")).expect("z");
    for d in ["a", "y"] {
        for e in std::fs::read_dir(place(&w.0, d)).expect("dir").filter_map(|e| e.ok()) {
            let _ = std::fs::copy(e.path(), std::path::Path::new(&place(&w.0, "z")).join(e.file_name()));
        }
    }
    let (code, out, _) = hand(&w.0, &h, "z", "z.glhand");
    assert_eq!((code, member(&out, "reason")), (1, "E_TIP_FORKED".into()), "{out}");
    assert!(!w.0.join("z.glhand").exists());
}
