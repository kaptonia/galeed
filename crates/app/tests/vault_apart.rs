#[path = "common/sealed_machine.rs"]
mod sealed_machine;

use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
struct Bench {
    root: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("gd-vault-apart-{tag}-{}", std::process::id()));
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
        let v = json::read_open(&out.stdout).unwrap_or(Value::Null);
        (out.status.code().unwrap_or(-1), v, String::from_utf8_lossy(&out.stderr).to_string())
    }

    fn vault(&self, dir: &str, seat: &str) -> String {
        sealed_machine::sealed_machine(Path::new(dir), sealed_machine::WORDS, &[seat], 1_700_000_000).remove(0)
    }

    fn signed(&self, verb: &[&str], data: &str, vault: &str, me: &str) -> (i32, Value, String) {
        let mut a = verb.to_vec();
        a.extend_from_slice(&["--data", data, "--vault", vault, "--as", me]);
        self.run(&a)
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn ok(got: &(i32, Value, String)) -> bool {
    got.0 == 0 && got.1.get("ok") == Some(&Value::Bool(true))
}

fn refused(got: &(i32, Value, String), reason: &str) -> bool {
    got.0 != 0 && got.1.get("ok") == Some(&Value::Bool(false)) && s(&got.1, "reason") == reason
}

fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(dir).unwrap().display().to_string());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_vault_apart_signs_over_a_plain_data_folder() {
    let b = Bench::new("apart");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    let vault_files = files(Path::new(&v));
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, &me);
    assert!(ok(&init), "{init:?}");
    let note = b.signed(&["annotation", "--root", &me, "--note-md", "note.md"], &d, &v, &me);
    assert!(ok(&note), "{note:?}");
    let shown = b.run(&["show", "--data", &d, "--root", &me]);
    assert!(ok(&shown), "the data folder is read as a working folder: {shown:?}");
    let ledger: Vec<String> = files(Path::new(&v)).into_iter().filter(|f| !vault_files.contains(f) && f.contains("ledger")).collect();
    assert!(ledger.is_empty(), "no ledger in the vault folder: {ledger:?}");
}

#[test]
fn the_same_folder_spelt_two_ways_is_one() {
    let b = Bench::new("same");
    let v = b.at("both");
    let me = b.vault(&v, "judge");
    let init = b.signed(&["init", "--statement", "s.md"], "both", &v, &me);
    assert!(ok(&init), "{init:?}");
    let shown = b.run(&["show", "--data", "both", "--root", &me]);
    assert!(ok(&shown), "its data is sealed in that vault and read through the folder's credential: {shown:?}");
}

#[test]
fn every_file_of_a_vaults_folder_is_sealed_or_named_plain() {
    let b = Bench::new("plain");
    let v = b.at("both");
    let me = b.vault(&v, "judge");
    assert!(ok(&b.signed(&["init", "--statement", "s.md"], "both", &v, &me)));
    assert!(ok(&b.signed(&["annotation", "--root", &me, "--note-md", "note.md"], "both", &v, &me)));
    let unnamed: Vec<String> = files(Path::new(&v))
        .into_iter()
        .filter(|f| {
            let bytes = std::fs::read(Path::new(&v).join(f)).unwrap_or_default();
            let name = Path::new(f).file_name().and_then(|n| n.to_str()).unwrap_or_default();
            !bytes.starts_with(galeed_seal::envelope::MAGIC_V2) && app::plain::left_plain(name).is_none()
        })
        .collect();
    assert!(unnamed.is_empty(), "plain files in no closed table: {unnamed:?}");
}

#[test]
fn a_data_folder_with_its_own_vault_is_refused() {
    let b = Bench::new("own");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    b.vault(&d, "judge");
    let (before_v, before_d) = (files(Path::new(&v)), files(Path::new(&d)));
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, &me);
    assert!(refused(&init, "E_VAULT"), "{init:?}");
    assert_eq!(s(&init.1, "data"), d, "the folder is named");
    assert_eq!((files(Path::new(&v)), files(Path::new(&d))), (before_v, before_d), "nothing written");
}

#[test]
fn a_vault_folder_without_a_vault_is_refused() {
    let b = Bench::new("none");
    let (v, d, me) = (b.at("vault"), b.at("data"), "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf");
    std::fs::create_dir_all(&v).unwrap();
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, me);
    assert!(refused(&init, "E_CREDENTIAL_MISSING"), "{init:?}");
    assert!(files(Path::new(&d)).iter().all(|f| !f.contains("ledger")), "no ledger written");
}

#[test]
fn the_seat_gate_answers_on_a_vault_apart() {
    let b = Bench::new("seat");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "verifier");
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, &me);
    assert!(refused(&init, "E_SEAT_MISMATCH"), "{init:?}");
    assert_eq!((s(&init.1, "seat"), s(&init.1, "wanted")), ("verifier", "judge"));
}

#[test]
fn an_app_verb_works_as_a_key_of_a_vault_apart() {
    let b = Bench::new("app");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    assert!(ok(&b.signed(&["init", "--statement", "s.md"], &d, &v, &me)));
    let cases = b.signed(&["cases"], &d, &v, &me);
    assert!(ok(&cases), "{cases:?}");
}

#[test]
fn a_vault_apart_without_a_credential_is_refused() {
    let b = Bench::new("nocred");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    sealed_machine::without_credential(Path::new(&v));
    let cases = b.signed(&["cases"], &d, &v, &me);
    assert!(refused(&cases, "E_CREDENTIAL_MISSING"), "{cases:?}");
    assert!(files(Path::new(&d)).is_empty(), "nothing written in the data folder");
}

#[test]
fn a_kernel_verb_on_a_vault_apart_names_each_credential_refusal_by_its_own_name() {
    let b = Bench::new("credname");
    let d = b.at("data");
    let note = |v: &str, me: &str| b.signed(&["annotation", "--root", me, "--note-md", "note.md"], &d, v, me);
    let credential = |v: &str| galeed_seal::credential::path(Path::new(v), app::places::ACCOUNT);

    let v = b.at("missing");
    let me = b.vault(&v, "judge");
    sealed_machine::without_credential(Path::new(&v));
    let got = note(&v, &me);
    assert!(refused(&got, "E_CREDENTIAL_MISSING"), "{got:?}");

    let v = b.at("expired");
    let me = b.vault(&v, "judge");
    let at = credential(&v);
    let Value::Obj(mut m) = json::read_open(&std::fs::read(&at).unwrap()).unwrap() else { panic!("an object") };
    for (k, val) in m.iter_mut() {
        if k == galeed_seal::credential::member::ISSUED {
            *val = Value::Int(1);
        } else if k == galeed_seal::credential::member::EXPIRES {
            *val = Value::Int(2);
        }
    }
    std::fs::write(&at, json::canonical(&Value::Obj(m)).unwrap()).unwrap();
    let got = note(&v, &me);
    assert!(refused(&got, "E_CREDENTIAL_EXPIRED"), "{got:?}");
    assert!(!at.exists(), "the expired credential is taken away");

    let (v, other) = (b.at("master"), b.at("other"));
    let me = b.vault(&v, "judge");
    b.vault(&other, "judge");
    std::fs::copy(credential(&other), credential(&v)).unwrap();
    std::fs::copy(sealed_machine::pass_file(Path::new(&other)), sealed_machine::pass_file(Path::new(&v))).unwrap();
    let got = note(&v, &me);
    assert!(refused(&got, "E_CREDENTIAL_SHAPE"), "{got:?}");
    assert!(files(Path::new(&d)).is_empty(), "nothing written in the data folder");
}

#[test]
fn a_vault_alone_opens_its_folder() {
    let b = Bench::new("alone");
    let v = b.at("vault");
    let me = b.vault(&v, "judge");
    std::fs::write(b.root.join("note.json"), "{}").unwrap();
    let sign = |vault: &str| b.run(&["papers-pass-sign", "--vault", vault, "--as", &me, "--note", "note.json", "--from", "1", "--to", "2", "--order", "1", "--out", "out.json"]);
    let got = sign(&v);
    assert!(refused(&got, "E_SEAT_MISMATCH"), "{got:?}");
    let none = sign(&b.at("absent"));
    assert!(refused(&none, "E_CREDENTIAL_MISSING"), "{none:?}");
}

#[test]
fn a_vault_file_of_the_wrong_shape_apart_is_refused() {
    let b = Bench::new("shape");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    let file = std::fs::read_dir(&v).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("keys-") && p.extension().is_some_and(|x| x == "json")).unwrap();
    std::fs::write(&file, "garbage").unwrap();
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, &me);
    assert!(refused(&init, "E_VAULT") && s(&init.1, "error").starts_with("KEYBOX_SHAPE"), "{init:?}");
    assert!(!Path::new(&d).exists(), "the data folder is never made");
}

#[test]
fn the_lockout_gate_answers_on_a_vault_apart() {
    let b = Bench::new("locked");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = sealed_machine::sealed_machine_tried(Path::new(&v), sealed_machine::WORDS, &["judge"], 1_700_000_000, 5).remove(0);
    let got = b.signed(&["cases"], &d, &v, &me);
    assert!(refused(&got, "E_LOCKED"), "{got:?}");
}

#[test]
fn a_passcode_file_opens_a_vault_apart_only_when_its_owner_alone_reads_it_and_init_takes_none() {
    let b = Bench::new("passfile");
    let (v, d) = (b.at("vault"), b.at("data"));
    let me = b.vault(&v, "judge");
    std::fs::write(b.root.join("pass.txt"), "49285037\n").unwrap();
    let got = b.run(&["cases", "--data", &d, "--vault", &v, "--as", &me, "--passcode-file", "pass.txt"]);
    assert!(got.0 == 2 && got.2.contains("other accounts can read"), "a passcode file others can read is refused before the vault opens; victim: a service whose passcode sits in a file any account reads: {got:?}");
    let init = b.run(&["init", "--statement", "s.md", "--data", &d, "--vault", &v, "--as", &me, "--passcode-file", "pass.txt"]);
    assert!(init.0 == 2 && init.2.contains("not among this verb's flags"), "init opens no vault: {init:?}");
}

#[test]
fn a_data_folder_inside_the_vault_is_its_sealed_data() {
    let b = Bench::new("inside");
    let v = b.at("vault");
    let d = b.root.join("vault").join("sub").display().to_string();
    let me = b.vault(&v, "judge");
    let init = b.signed(&["init", "--statement", "s.md"], &d, &v, &me);
    assert!(ok(&init), "{init:?}");
    assert!(!Path::new(&d).exists(), "no plain folder at the path given");
    let shown = b.run(&["show", "--data", &d, "--root", &me, "--vault", &v]);
    assert!(ok(&shown), "{shown:?}");
}

#[test]
#[cfg(unix)]
fn an_unwritable_data_folder_apart_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bench::new("unwritable");
    let v = b.at("vault");
    let shut = b.root.join("shut");
    std::fs::create_dir_all(&shut).unwrap();
    let me = b.vault(&v, "judge");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o500)).unwrap();
    let init = b.signed(&["init", "--statement", "s.md"], &shut.join("d").display().to_string(), &v, &me);
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(refused(&init, "E_IDENTITY"), "{init:?}");
}
