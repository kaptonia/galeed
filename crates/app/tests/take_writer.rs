use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
#[path = "common/sealed_machine.rs"]
mod sealed_machine;

struct Bench {
    root: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("gd-t146-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("s.md"), "statement").unwrap();
        std::fs::write(root.join("note.md"), "a note").unwrap();
        Bench { root }
    }

    fn at(&self, name: &str) -> String {
        self.root.join(name).display().to_string()
    }

    fn run(&self, args: &[&str]) -> (i32, Value, String) {
        let mut cmd = Command::new(BIN);
        cmd.args(args).current_dir(&self.root).env(galeed_os::HOME_VAR, &self.root).env("LANG", "en_US.UTF-8");
        sealed_machine::with_pass(&mut cmd, &self.root, args);
        let out = cmd.output().unwrap();
        (out.status.code().unwrap_or(-1), json::read_open(&out.stdout).unwrap_or(Value::Null), String::from_utf8_lossy(&out.stderr).to_string())
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    let t = v.get(k).and_then(Value::as_str).unwrap_or_else(|| panic!("{k} 取不到:{v:?}"));
    assert!(!t.is_empty(), "{k} 是空的:{v:?}");
    t
}

fn homes_with_entries(v: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![v.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            if p.file_name().is_some_and(|n| n == "ledger") {
                if std::fs::read_dir(&p).is_ok_and(|mut r| r.next().is_some()) {
                    out.push(d.clone());
                }
            } else {
                stack.push(p);
            }
        }
    }
    out
}

fn two_accounts(b: &Bench) -> (String, String, String, PathBuf) {
    let v = b.at("v");
    let first = sealed_machine::sealed_machine(Path::new(&v), sealed_machine::WORDS, &["judge"], 1_700_000_000).remove(0);
    let init = b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &first]);
    assert_eq!(init.0, 0, "{init:?}");
    let homes = homes_with_entries(Path::new(&v));
    assert_eq!(homes.len(), 1, "只有第一户有条目:{homes:?}");
    let mark = homes[0].join("settings/writer-mark");
    let made = b.run(&["key-new", "--data", &v, "--seat", "judge", "--mnemonic-out", &b.at("words.txt")]);
    assert_eq!(made.0, 0, "{made:?}");
    let second = text(&made.1, "address").to_string();
    assert_ne!(first, second);
    std::fs::write(&mark, "ffffffffffffffffffffffffffffffff\n").unwrap();
    (v, first, second, mark)
}

#[test]
fn the_bare_take_writer_does_not_reach_the_account_refused() {
    let b = Bench::new("t120-bare");
    let (v, first, _second, mark) = two_accounts(&b);
    let note = || b.run(&["annotation", "--root", &first, "--note-md", "note.md", "--data", &v, "--vault", &v, "--as", &first]);
    let got = note();
    assert_eq!((got.0, text(&got.1, "token")), (1, "pen-elsewhere"), "{got:?}");
    let took = b.run(&["take-writer", "--data", &v, "--vault", &v]);
    println!("### take-writer,没有 --root:{took:?}");
    println!("### 被拒那一户的写者标:{:?}", std::fs::read_to_string(&mark));
    let again = note();
    println!("### 再写:{again:?}");
    assert_eq!(text(&again.1, "token"), "pen-elsewhere", "不点名的命令到不了被拒的那一户");
}

#[test]
fn take_writer_reaches_the_account_it_is_given() {
    let b = Bench::new("t120-root");
    let (v, first, _second, mark) = two_accounts(&b);
    let note = || b.run(&["annotation", "--root", &first, "--note-md", "note.md", "--data", &v, "--vault", &v, "--as", &first]);
    let got = note();
    assert_eq!((got.0, text(&got.1, "token"), text(&got.1, "detail")), (1, "pen-elsewhere", "take-writer"), "{got:?}");
    let command = text(&got.1, "command");
    assert!(command.contains(&format!("--root {first}")), "整命令点名这一户:{command}");
    let took = b.run(&["take-writer", "--data", &v, "--vault", &v, "--root", &first]);
    assert_eq!(took.0, 0, "{took:?}");
    assert_ne!(std::fs::read_to_string(&mark).unwrap().trim(), "ffffffffffffffffffffffffffffffff", "这一户的写者标换成本机");
    let after = note();
    assert_eq!((after.0, text(&after.1, "token")), (1, "LEDGER_NOT_FETCHED"), "到了这一户:不再说别的机器在写,只等与链核过末尾:{after:?}");
    let other = b.run(&["take-writer", "--data", &v, "--vault", &v, "--root", "0x0000000000000000000000000000000000000001"]);
    assert_ne!(other.0, 0, "没有这一户,具名拒:{other:?}");
}
