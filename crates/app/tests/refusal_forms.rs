use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
const PASS: &str = "49285037";
const KEY: &str = "0x0000000000000000000000000000000000000000000000000000000000000001";
#[path = "common/sealed_machine.rs"]
mod sealed_machine;

const KEY_ADDRESS: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";

struct Bench {
    root: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("gd-refusal-forms-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let b = Bench { root };
        b.secret("pass.txt", &format!("{PASS}\n"));
        b.secret("key.txt", KEY);
        b.secret("backup-password.txt", "a backup password\n");
        b.secret("passphrase.txt", "a keystore passphrase\n");
        std::fs::write(b.root.join("s.md"), "statement").unwrap();
        std::fs::write(b.root.join("note.md"), "a note").unwrap();
        b
    }

    fn secret(&self, name: &str, text: &str) -> String {
        let p = self.root.join(name);
        let _ = std::fs::remove_file(&p);
        let mut o = galeed_os::Options::new();
        o.write(true).create_new(true);
        std::io::Write::write_all(&mut galeed_os::owner_only(&mut o).open(&p).unwrap(), text.as_bytes()).unwrap();
        p.display().to_string()
    }

    fn at(&self, name: &str) -> String {
        self.root.join(name).display().to_string()
    }

    fn pass(&self) -> String {
        self.at("pass.txt")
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

fn misuse(got: &(i32, Value, String), subject: &str) -> bool {
    got.0 == 2 && got.1 == Value::Null && got.2.lines().next().is_some_and(|l| l.contains(subject))
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.strip_prefix(dir).unwrap().display().to_string(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    out.sort();
    out
}

fn dir_named(dir: &Path, name: &str) -> PathBuf {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n == name) {
                    return p;
                }
                stack.push(p);
            }
        }
    }
    panic!("no {name} under {}", dir.display())
}

fn canon(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn two_vaults(tag: &str) -> (Bench, String, PathBuf) {
    let b = Bench::new(tag);
    let (a, v) = (b.at("a"), b.at("b"));
    b.vault(&a, "judge");
    let addr = b.vault(&v, "judge");
    let init = b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &addr]);
    assert!(ok(&init), "{init:?}");
    let ledger = dir_named(Path::new(&v), "ledger");
    (b, addr, ledger)
}

#[test]
fn a_ledger_in_a_vault_not_opened_is_refused_as_locked() {
    let (b, addr, ledger) = two_vaults("ledger");
    let (a, v, led) = (b.at("a"), b.at("b"), ledger.display().to_string());
    let before = (files(Path::new(&a)), files(Path::new(&v)));
    let other = b.run(&["show", "--ledger", &led, "--root", &addr, "--vault", &a]);
    assert!(refused(&other, "E_VAULT"), "{other:?}");
    assert_eq!(canon(s(&other.1, "data")), canon(&v), "the vault it lies in is named");
    assert_eq!((files(Path::new(&a)), files(Path::new(&v))), before, "neither vault changes");
    let none = b.run(&["show", "--ledger", &led, "--root", &addr]);
    assert!(ok(&none) && none.1.get("findings") == Some(&Value::Arr(Vec::new())), "{none:?}");
    let own = b.run(&["show", "--ledger", &led, "--root", &addr, "--vault", &v]);
    assert!(ok(&own) && own.1.get("findings") == Some(&Value::Arr(Vec::new())), "{own:?}");
    sealed_machine::without_credential(Path::new(&v));
    let shut = b.run(&["show", "--ledger", &led, "--root", &addr]);
    assert!(refused(&shut, "E_CREDENTIAL_MISSING") && s(&shut.1, "detail").starts_with(&canon(&v).display().to_string()) || refused(&shut, "E_CREDENTIAL_MISSING") && s(&shut.1, "detail").starts_with(&v), "{shut:?}");
}

#[test]
fn a_data_folder_below_a_vault_not_opened_is_refused_as_locked() {
    let (b, _, _) = two_vaults("below");
    let v = b.at("b");
    let before = files(Path::new(&v));
    for sub in ["sub", "deeper/still"] {
        let d = format!("{v}/{sub}");
        let init = b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")]);
        assert!(refused(&init, "E_VAULT"), "{sub}: {init:?}");
        assert_eq!(canon(s(&init.1, "data")), canon(&v), "{sub}");
    }
    assert_eq!(files(Path::new(&v)), before, "nothing written in the vault's folder");
}

#[test]
#[cfg(unix)]
fn a_link_into_a_vault_not_opened_is_refused_as_locked() {
    let (b, addr, ledger) = two_vaults("link");
    sealed_machine::without_credential(Path::new(&b.at("b")));
    let link = b.root.join("link");
    std::os::unix::fs::symlink(&ledger, &link).unwrap();
    let got = b.run(&["show", "--ledger", &link.display().to_string(), "--root", &addr]);
    assert!(refused(&got, "E_CREDENTIAL_MISSING"), "{got:?}");
}

#[test]
fn another_accounts_vault_file_does_not_make_a_vault() {
    let b = Bench::new("account");
    let d = b.at("d");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(format!("{d}/keys-someone-else.json"), "{}").unwrap();
    let init = b.run(&["init", "--statement", "s.md", "--data", &format!("{d}/w"), "--key-file", &b.at("key.txt")]);
    assert!(ok(&init), "{init:?}");
}

#[test]
fn a_deleted_keys_ledger_is_kept_and_found() {
    let b = Bench::new("delete");
    let v = b.at("v");
    b.vault(&v, "judge");
    let new = |name: &str| {
        let made = b.run(&["key-new", "--data", &v, "--seat", "judge", "--mnemonic-out", &b.at(name)]);
        assert!(ok(&made), "{made:?}");
        let k = s(&made.1, "address").to_string();
        let out = b.at(&format!("{name}.json"));
        let exported = b.run(&["key-export", "--data", &v, "--address", &k, "--keystore-passphrase-file", &b.at("passphrase.txt"), "--out", &out]);
        assert!(ok(&exported), "{exported:?}");
        k
    };
    let wrote = new("wrote.txt");
    let init = b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &wrote]);
    assert!(ok(&init), "{init:?}");
    let gone = b.run(&["key-delete", "--data", &v, "--address", &wrote]);
    assert!(ok(&gone) && gone.1.get("deleted") == Some(&Value::Bool(true)) && gone.1.get("ledgerKept") == Some(&Value::Bool(true)), "{gone:?}");
    let shown = b.run(&["show", "--data", &v, "--vault", &v, "--root", &wrote]);
    assert!(ok(&shown) && shown.1.get("findings") == Some(&Value::Arr(Vec::new())), "found by its address: {shown:?}");
    let never = new("never.txt");
    let gone = b.run(&["key-delete", "--data", &v, "--address", &never]);
    assert!(ok(&gone) && gone.1.get("ledgerKept") == Some(&Value::Bool(true)), "{gone:?}");
}

#[test]
fn a_key_a_binding_not_yet_on_chain_moves_off_is_still_bound() {
    let b = Bench::new("bound-off");
    let v = b.at("v");
    b.vault(&v, "judge");
    let made = b.run(&["key-new", "--data", &v, "--seat", "judge", "--mnemonic-out", &b.at("old.txt")]);
    assert!(ok(&made), "{made:?}");
    let old = s(&made.1, "address").to_string();
    let init = b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &old]);
    assert!(ok(&init), "{init:?}");
    let own = b.run(&["keybinding", "--data", &v, "--vault", &v, "--as", &old, "--effective", "1790000001"]);
    assert!(ok(&own), "a binding to this key's own receiving key: {own:?}");
    let elsewhere = galeed::cryptox::vault::receive_identity(&[9u8; galeed::cryptox::ENTROPY_LEN]).unwrap().recipient();
    let moved = b.run(&["keybinding", "--data", &v, "--vault", &v, "--as", &old, "--recipient", &elsewhere, "--effective", "1790000002"]);
    assert!(ok(&moved), "a later binding pointing elsewhere, not on chain: {moved:?}");
    let gone = b.run(&["key-delete", "--data", &v, "--address", &old]);
    assert!(refused(&gone, "E_KEY_BOUND"), "the binding on chain may still point at this key: {gone:?}");
}

#[test]
fn a_judge_key_handed_on_to_itself_is_refused() {
    let b = Bench::new("cycle");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let before = files(Path::new(&d));
    for to in [KEY_ADDRESS.to_string(), KEY_ADDRESS.to_ascii_uppercase().replacen("0X", "0x", 1)] {
        let sends = b.at("sends.json");
        let got = b.run(&["judge-succeed", "--data", &d, "--key-file", &b.at("key.txt"), "--to", &to, "--reason", "keyrotation", "--statement", "s.md", "--now", "1800000000", "--rpc", "http://127.0.0.1:9/", "--sends-out", &sends]);
        assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "succeed-cycle", "{to}: {got:?}");
        let sent = std::fs::read(&sends).ok().and_then(|b| json::read_open(&b));
        assert!(!matches!(sent, Some(Value::Arr(ref a)) if !a.is_empty()), "nothing sent: {sent:?}");
    }
    assert_eq!(files(Path::new(&d)), before, "the ledger is unchanged");
}

#[test]
fn a_panel_engagement_takes_one_forms_flags() {
    let b = Bench::new("engage");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let h = "0x1111111111111111111111111111111111111111111111111111111111111111";
    let a = "0x2222222222222222222222222222222222222222";
    let engage = |more: &[&str]| {
        let mut args = vec!["panel-engage", "--data", d.as_str(), "--key-file", "key.txt", "--now", "1800000000", "--rpc", "http://127.0.0.1:9/"];
        args.extend_from_slice(more);
        b.run(&args)
    };
    let cases: [(&[&str], &str); 5] = [
        (&["--venue", a, "--venue-code-hash", h, "--standard-code-hash", h], "--standard-code-hash --venue"),
        (&["--venue", a, "--venue-code-hash", h, "--panel-book", a], "--venue --panel-book"),
        (&["--panel-book", a, "--venue-code-hash", h], "--venue-code-hash --panel-book"),
        (&["--standard-code-hash", h], "--venue --panel-book"),
        (&["--venue", a], "--venue --venue-code-hash"),
    ];
    for (more, subject) in cases {
        let got = engage(more);
        assert!(misuse(&got, subject), "{more:?}: {got:?}");
    }
}

#[test]
fn a_panel_engagements_values_pass_their_shape_gates() {
    let b = Bench::new("engage-shapes");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let h = "0x1111111111111111111111111111111111111111111111111111111111111111";
    let a = "0x2222222222222222222222222222222222222222";
    let (short_a, short_h) = (&a[..41], &h[..65]);
    let engage = |more: &[&str]| {
        let mut args = vec!["panel-engage", "--data", d.as_str(), "--key-file", "key.txt", "--now", "1800000000", "--rpc", "http://127.0.0.1:9/"];
        args.extend_from_slice(more);
        b.run(&args)
    };
    let cases: [(&[&str], &str); 6] = [
        (&["--venue", short_a, "--venue-code-hash", h], "--venue"),
        (&["--venue", a, "--venue-code-hash", short_h], "--venue-code-hash"),
        (&["--panel-book", short_a, "--standard-code-hash", h], "--panel-book"),
        (&["--panel-book", a, "--standard-code-hash", short_h], "--standard-code-hash"),
        (&["--venue", a, "--venue-code-hash", h, "--router", short_a], "--router"),
        (&["--venue", a, "--venue-code-hash", h, "--terms", h], "--terms"),
    ];
    for (more, subject) in cases {
        let got = engage(more);
        assert!(misuse(&got, subject), "{more:?}: {got:?}");
    }
    let book = engage(&["--panel-book", a, "--standard-code-hash", h]);
    assert!(book.0 != 2, "the book form is no misuse: {book:?}");
}

fn keystore(edit: impl Fn(&mut serde_like::Obj)) -> String {
    let mut o = serde_like::Obj::keystore();
    edit(&mut o);
    o.text()
}

mod serde_like {
    use galeed::json::Value;

    pub struct Obj(pub Value);

    impl Obj {
        pub fn keystore() -> Obj {
            let v = galeed::json::read_open(
                br#"{"version":3,"crypto":{"cipher":"aes-128-ctr","cipherparams":{"iv":"00112233445566778899aabbccddeeff"},"ciphertext":"0000000000000000000000000000000000000000000000000000000000000000","kdf":"scrypt","kdfparams":{"dklen":32,"n":2,"p":1,"r":8,"salt":"00112233"},"mac":"0000000000000000000000000000000000000000000000000000000000000000"}}"#,
            )
            .unwrap();
            Obj(v)
        }

        pub fn set(&mut self, path: &[&str], x: Option<Value>) {
            fn go(v: &mut Value, path: &[&str], x: Option<Value>) {
                let Value::Obj(m) = v else { return };
                if path.len() == 1 {
                    m.retain(|(k, _)| k != path[0]);
                    if let Some(x) = x {
                        m.push((path[0].to_string(), x));
                    }
                    return;
                }
                if let Some((_, inner)) = m.iter_mut().find(|(k, _)| k == path[0]) {
                    go(inner, &path[1..], x);
                }
            }
            go(&mut self.0, path, x);
        }

        pub fn text(&self) -> String {
            String::from_utf8(galeed::json::canonical(&self.0).unwrap()).unwrap()
        }
    }
}

fn fields(v: &Value) -> Vec<String> {
    let mut f: Vec<String> = match v.get("detail").and_then(|d| d.get("fields")) {
        Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    f.sort();
    f
}

#[test]
fn a_key_files_broken_fields_are_each_named() {
    use galeed::json::Value as V;
    let b = Bench::new("keystore");
    let v = b.at("v");
    b.vault(&v, "judge");
    let s_ = |x: &str| Some(V::Str(x.into()));
    let n = |x: u64| Some(V::Int(x));
    type Edit = Box<dyn Fn(&mut serde_like::Obj)>;
    let cases: Vec<(&str, Edit, &[&str], &str)> = vec![
        ("version", Box::new(move |o: &mut serde_like::Obj| o.set(&["version"], n(2))), &["version"], "KEYSTORE_SHAPE"),
        ("kdf", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdf"], s_("argon2"))), &["kdf"], "KEYSTORE_SHAPE"),
        ("cipher", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "cipher"], s_("aes-256-gcm"))), &["cipher"], "KEYSTORE_SHAPE"),
        ("p over", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdfparams", "p"], n(17))), &["p"], "KEYSTORE_PARAMS"),
        ("p zero", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdfparams", "p"], n(0))), &["p"], "KEYSTORE_PARAMS"),
        ("n not a power", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdfparams", "n"], n(3))), &["n"], "KEYSTORE_SHAPE"),
        ("dklen", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdfparams", "dklen"], n(31))), &["dklen"], "KEYSTORE_SHAPE"),
        ("salt", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "kdfparams", "salt"], s_("zz"))), &["salt"], "KEYSTORE_SHAPE"),
        ("iv", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "cipherparams", "iv"], s_("00112233445566778899aabbccddee"))), &["iv"], "KEYSTORE_SHAPE"),
        ("mac not hex", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "mac"], s_("zz"))), &["mac"], "KEYSTORE_SHAPE"),
        ("ciphertext short", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "ciphertext"], s_(&"00".repeat(31)))), &["ciphertext"], "KEYSTORE_SHAPE"),
        ("ciphertext not hex", Box::new(move |o: &mut serde_like::Obj| o.set(&["crypto", "ciphertext"], s_("zz"))), &["ciphertext"], "KEYSTORE_SHAPE"),
        ("address", Box::new(move |o: &mut serde_like::Obj| o.set(&["address"], s_("not-an-address"))), &["address"], "KEYSTORE_SHAPE"),
        (
            "two at once",
            Box::new(move |o: &mut serde_like::Obj| {
                o.set(&["version"], n(4));
                o.set(&["crypto", "kdfparams", "p"], n(0));
            }),
            &["p", "version"],
            "KEYSTORE_SHAPE",
        ),
        (
            "pbkdf2 rounds",
            Box::new(move |o: &mut serde_like::Obj| {
                o.set(&["crypto", "kdf"], s_("pbkdf2"));
                o.set(&["crypto", "kdfparams", "prf"], s_("hmac-sha256"));
                o.set(&["crypto", "kdfparams", "c"], n(0));
            }),
            &["c"],
            "KEYSTORE_PARAMS",
        ),
    ];
    let import = |file: &str| b.run(&["key-import", "--data", &v, "--seat", "guild", "--keystore", file, "--keystore-passphrase-file", &b.at("passphrase.txt")]);
    for (name, edit, want, token) in cases {
        let file = b.at("ks.json");
        std::fs::write(&file, keystore(edit)).unwrap();
        let got = import(&file);
        assert!(refused(&got, "E_KEYSTORE") && s(&got.1, "token") == token, "{name}: {got:?}");
        assert_eq!(fields(&got.1), want.iter().map(|x| x.to_string()).collect::<Vec<_>>(), "{name}");
    }
    std::fs::write(b.at("ks.json"), "not json").unwrap();
    let got = import(&b.at("ks.json"));
    assert!(refused(&got, "E_KEYSTORE") && fields(&got.1) == ["json"], "{got:?}");
    std::fs::write(b.at("ks.json"), keystore(|_| {})).unwrap();
    let fits = import(&b.at("ks.json"));
    assert!(refused(&fits, "E_KEYSTORE") && fits.1.get("detail").is_none(), "a file that fits is the derivation's to refuse: {fits:?}");
    let recover = b.run(&["vault-recover", "--data", &v, "--keystore", &b.at("ks.json"), "--keystore-passphrase-file", &b.at("passphrase.txt")]);
    assert_eq!(recover.0, 2, "{recover:?}");
}

fn amanah_and_genesis(tag: &str) -> (Bench, String, String) {
    let b = Bench::new(tag);
    let d = b.at("d");
    let init = b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")]);
    assert!(ok(&init), "{init:?}");
    std::fs::write(b.root.join("terms.md"), "the terms").unwrap();
    let minted = b.run(&["amanah", "--data", &d, "--key-file", &b.at("key.txt"), "--version", "1", "--text", "terms.md"]);
    assert!(ok(&minted), "{minted:?}");
    let ledger = dir_named(Path::new(&d), "ledger");
    let file_of = |id: &str| ledger.join(galeed_store::places::entry_file(id).unwrap()).display().to_string();
    (b, file_of(s(&minted.1, "entry_id")), file_of(s(&init.1, "entry_id")))
}

#[test]
fn several_amanah_files_name_the_one_that_is_not() {
    let (b, amanah, genesis) = amanah_and_genesis("amanah");
    let missing = b.at("absent.json");
    let accept = |files: &[&str]| {
        let mut args = vec!["venue-accept-auto", "--key-file", "key.txt", "--rpc", "http://127.0.0.1:9/", "--sends-out", "sends.json"];
        for f in files {
            args.extend_from_slice(&["--amanah", f]);
        }
        b.run(&args)
    };
    for files in [[amanah.as_str(), genesis.as_str()], [genesis.as_str(), amanah.as_str()]] {
        let got = accept(&files);
        assert!(refused(&got, "E_NOT_AMANAH") && s(&got.1, "entryType") == "genesis" && s(&got.1, "path") == genesis, "{files:?}: {got:?}");
    }
    for files in [[genesis.as_str(), missing.as_str()], [missing.as_str(), genesis.as_str()]] {
        let got = accept(&files);
        assert!(misuse(&got, "--amanah"), "{files:?}: {got:?}");
    }
    let sent = std::fs::read(b.root.join("sends.json")).ok().and_then(|x| json::read_open(&x));
    assert!(!matches!(sent, Some(Value::Arr(ref a)) if !a.is_empty()), "nothing sent: {sent:?}");
    let discover = b.run(&["venue-discover", "--from-block", "0", "--judge", KEY_ADDRESS, "--rpc", "http://127.0.0.1:9/", "--amanah", &amanah, "--amanah", &genesis]);
    assert!(refused(&discover, "E_NOT_AMANAH") && s(&discover.1, "path") == genesis, "{discover:?}");
}

#[test]
fn a_ledger_another_machine_writes_or_that_waits_to_be_received_is_not_written() {
    let b = Bench::new("pen");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let mark = b.root.join(format!("d/writers/{KEY_ADDRESS}/settings/writer-mark"));
    std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
    let ledger = b.root.join(format!("d/identities/{KEY_ADDRESS}/ledger"));
    let note = |b: &Bench| b.run(&["annotation", "--data", &d, "--root", KEY_ADDRESS, "--key-file", &b.at("key.txt"), "--note-md", "note.md"]);
    for (form, text) in [("another machine", "ffffffffffffffffffffffffffffffff\n"), ("unreadable", "not a mark\n")] {
        std::fs::write(&mark, text).unwrap();
        let before = files(&ledger);
        let got = note(&b);
        assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "pen-elsewhere" && s(&got.1, "detail") == "take-writer", "{form}: {got:?}");
        assert_eq!(s(&got.1, "address"), KEY_ADDRESS);
        assert_eq!(files(&ledger), before, "{form}: nothing written");
    }
    std::fs::remove_file(&mark).unwrap();
    assert!(ok(&note(&b)), "no mark: this machine writes");
    let pending = galeed_store::places::pending_path(&b.root.join("d"), KEY_ADDRESS).unwrap();
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, "{}").unwrap();
    let before = files(&ledger);
    let got = note(&b);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "pen-pending" && s(&got.1, "detail") == "account-receive", "{got:?}");
    assert_eq!(files(&ledger), before, "nothing written");
}

#[test]
fn a_ledger_outside_the_layouts_is_written_as_before() {
    let b = Bench::new("pen-outside");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let mark = b.root.join(format!("d/writers/{KEY_ADDRESS}/settings/writer-mark"));
    std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
    std::fs::write(&mark, "ffffffffffffffffffffffffffffffff\n").unwrap();
    let elsewhere = b.root.join("elsewhere/ledger");
    std::fs::create_dir_all(&elsewhere).unwrap();
    for (name, bytes) in files(&b.root.join(format!("d/identities/{KEY_ADDRESS}/ledger"))) {
        std::fs::write(elsewhere.join(name), bytes).unwrap();
    }
    let got = b.run(&["annotation", "--ledger", &elsewhere.display().to_string(), "--root", KEY_ADDRESS, "--key-file", &b.at("key.txt"), "--note-md", "note.md"]);
    assert!(ok(&got), "{got:?}");
}

#[test]
fn a_home_another_machine_writes_is_this_ones_after_take_writer_and_waits_for_its_check() {
    let b = Bench::new("pen-home");
    let v = b.at("v");
    let me = b.vault(&v, "judge");
    let _pass = b.pass();
    let signed = |verb: &[&str]| {
        let mut a = verb.to_vec();
        a.extend_from_slice(&["--data", &v, "--vault", &v, "--as", &me]);
        b.run(&a)
    };
    assert!(ok(&signed(&["init", "--statement", "s.md"])));
    let home = dir_named(Path::new(&v), "ledger").parent().unwrap().to_path_buf();
    std::fs::write(home.join("settings/writer-mark"), "ffffffffffffffffffffffffffffffff\n").unwrap();
    let got = signed(&["annotation", "--root", &me, "--note-md", "note.md"]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "pen-elsewhere", "{got:?}");
    let took = b.run(&["take-writer", "--data", &v, "--vault", &v]);
    assert!(ok(&took) && s(&took.1, "state") == "awaitsTailCheck", "taken over; no node of its chain answers here: {took:?}");
    let got = signed(&["annotation", "--root", &me, "--note-md", "note.md"]);
    assert!(refused(&got, "E_READ_ONLY") && s(&got.1, "token") == "LEDGER_NOT_FETCHED", "this computer's now, and written once its tail is checked: {got:?}");
}

#[test]
fn a_home_waiting_to_be_received_is_not_handed_from_the_command_line() {
    let b = Bench::new("hand-pending");
    let v = galeed_os::machine::of(&galeed_os::machine::pointer_dir(&b.root)).expect("the machine folder").0.display().to_string();
    let me = b.vault(&v, "judge");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &me])));
    let ledger = dir_named(Path::new(&v), "ledger");
    let acct = app::account::root_of(Path::new(&v), &me);
    let pending = galeed_store::places::pending_path(&Path::new(&v).join(app::home::Slot::Desk.as_str()), &acct).unwrap();
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, "{}").unwrap();
    let out = b.at("handed.zip");
    let got = b.run(&["hand-over", "--ledger", &ledger.display().to_string(), "--out", &out]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "pen-pending" && s(&got.1, "detail") == "account-receive", "{got:?}");
    assert!(!Path::new(&out).exists(), "no handoff file written");
}

#[test]
fn a_home_taken_over_from_the_command_line_is_received_here() {
    let _ = app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(std::env::temp_dir().join(format!("gl-place-{}", std::process::id()))), user_home: None });
    let b = Bench::new("take-pending");
    let v = galeed_os::machine::of(&galeed_os::machine::pointer_dir(&b.root)).expect("the machine folder").0.display().to_string();
    let me = b.vault(&v, "judge");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &v, "--vault", &v, "--as", &me])));
    let ledger = dir_named(Path::new(&v), "ledger").display().to_string();
    let other = Bench::new("take-pending-there");
    let (out1, out2, there) = (b.at("one.zip"), other.at("two.zip"), other.at("there"));
    let home = |args: &[&str]| b.run(args);
    let got = home(&["hand-over", "--ledger", &ledger, "--out", &out1]);
    assert!(ok(&got), "handed to the folder: {got:?}");
    let got = other.run(&["take-over", "--ledger", &there, "--handoff", &out1]);
    assert!(ok(&got), "taken there: {got:?}");
    let got = other.run(&["hand-over", "--ledger", &there, "--out", &out2]);
    assert!(ok(&got), "handed back: {got:?}");
    let acct = app::account::root_of(Path::new(&v), &me);
    let pending = galeed_store::places::pending_path(&Path::new(&v).join(app::home::Slot::Desk.as_str()), &acct).unwrap();
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, "{}").unwrap();
    let got = home(&["take-over", "--ledger", &ledger, "--handoff", &out2]);
    assert!(ok(&got), "{got:?}");
    assert!(!pending.exists(), "waiting no more");
    assert!(app::pen::here(Path::new(&v), &acct).is_ok(), "the pen door passes");
    let note = b.run(&["annotation", "--data", &v, "--vault", &v, "--as", &me, "--root", &me, "--note-md", "note.md"]);
    assert!(refused(&note, "E_READ_ONLY") && s(&note.1, "token") == "LEDGER_NOT_FETCHED", "this machine's to write, once its tail is checked: {note:?}");
}

fn only_home(data: &Path) -> PathBuf {
    std::fs::read_dir(data).unwrap().flatten().map(|e| e.path()).find(|p| p.join("guild").is_dir()).expect("the identity's home")
}

#[test]
fn a_guild_whose_settings_do_not_read_never_acts() {
    let b = Bench::new("company-unread");
    let d = b.at("d");
    let g = b.vault(&d, "guild");
    let (_pass, sends) = (b.pass(), b.at("sends.json"));
    assert!(ok(&b.run(&["endpoints-set", "--root", &g, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    let home = only_home(Path::new(&d));
    for (rel, word) in [("guild/papers/settings.json", "io"), ("guild/settings/desk.json", app::company::R_SETTINGS_UNREAD)] {
        let at = home.join(rel);
        let kept = std::fs::read(&at).unwrap();
        std::fs::write(&at, b"garbage").unwrap();
        let before = files(Path::new(&d));
        let _ = std::fs::remove_file(&sends);
        let got = b.run(&["roster-succeed", "--data", &d, "--vault", &d, "--as", &g, "--to", KEY_ADDRESS, "--now", "1800000000", "--rpc", "http://127.0.0.1:9/", "--sends-out", &sends]);
        assert!(got.0 == 1 && refused(&got, "E_DESK_RULE") && s(&got.1, "token").starts_with(word), "{rel}: {got:?}");
        let trace = std::fs::read(&sends).ok().and_then(|x| json::read_open(&x));
        assert_eq!(trace.and_then(|t| t.get("sends").cloned()), Some(Value::Arr(vec![])), "{rel}: nothing sent");
        assert_eq!(files(Path::new(&d)), before, "{rel}: nothing written");
        std::fs::write(&at, kept).unwrap();
    }
}

#[test]
fn a_service_migration_keeps_its_trace_of_sends() {
    let b = Bench::new("migrate-sends");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    assert!(ok(&b.run(&["endpoints-set", "--chain", "1", "--root", KEY_ADDRESS, "--rpc", "http://127.0.0.1:9/", "--data", &d])));
    let sends = b.at("sends.json");
    let got = b.run(&["papers-service-migrate", "--data", &d, "--key-file", &b.at("key.txt"), "--to", KEY_ADDRESS, "--now", "1800000000", "--sends-out", &sends]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token").starts_with("succeed-cycle"), "{got:?}");
    let trace = std::fs::read(&sends).ok().and_then(|x| json::read_open(&x));
    assert_eq!(trace.and_then(|t| t.get("sends").cloned()), Some(Value::Arr(vec![])), "claimed, nothing sent");
}

#[test]
fn a_service_migration_to_a_key_this_seat_does_not_hold_is_refused() {
    let b = Bench::new("migrate-not-own");
    let d = b.at("d");
    let v = b.vault(&d, "verifier");
    let _pass = b.pass();
    assert!(ok(&b.run(&["endpoints-set", "--root", &v, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    let sends = b.at("sends.json");
    let before = files(Path::new(&d));
    let got = b.run(&["papers-service-migrate", "--data", &d, "--vault", &d, "--as", &v, "--to", KEY_ADDRESS, "--now", "1800000000", "--sends-out", &sends]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token").starts_with("succeed-not-own"), "{got:?}");
    let trace = std::fs::read(&sends).ok().and_then(|x| json::read_open(&x));
    assert_eq!(trace.and_then(|t| t.get("sends").cloned()), Some(Value::Arr(vec![])), "nothing sent");
    assert_eq!(files(Path::new(&d)), before, "nothing written");
}

#[test]
fn a_ledger_that_is_not_there_is_never_read_as_empty() {
    let b = Bench::new("ledger-gone");
    let d = b.at("d");
    let g = b.vault(&d, "guild");
    let _pass = b.pass();
    assert!(ok(&b.run(&["endpoints-set", "--root", &g, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    let show = || b.run(&["show", "--data", &d, "--vault", &d, "--root", &g]);
    let fresh = show();
    assert!(ok(&fresh) && fresh.1.get("entries") == Some(&Value::Arr(vec![])), "not written yet: empty: {fresh:?}");
    let ledger = only_home(Path::new(&d)).join("guild").join("ledger");
    std::fs::remove_dir(&ledger).unwrap();
    let gone = show();
    assert!(gone.0 != 0 && gone.1.get("ok") == Some(&Value::Bool(false)), "moved away: refused: {gone:?}");
    std::fs::write(&ledger, b"a file in its place").unwrap();
    let file = show();
    assert!(file.0 != 0 && file.1.get("ok") == Some(&Value::Bool(false)), "a file in its place: refused: {file:?}");
}

fn t145_note(verifier: &str) -> Vec<u8> {
    use galeed_cli::names as n;
    let mut b = [0u8; 32];
    b[31] = 9;
    let judge = galeed::cryptox::Privkey::from_bytes(&b).unwrap();
    let case = json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), "01".repeat(32)).as_bytes()).unwrap();
    let members = vec![
        (n::D_CASE, case),
        (n::D_DEADLINE, Value::Int(1_900_000_000)),
        (n::D_ISSUED, Value::Int(1_700_000_000)),
        (n::D_JUDGE, Value::Str(galeed::hexform::encode(&judge.address()))),
        (n::D_PROTOCOL, Value::Str(format!("0x{}", "22".repeat(32)))),
        (n::D_SCOPE_MD, Value::Str(String::new())),
        (n::D_VERIFIER, Value::Str(verifier.to_string())),
    ];
    galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, &judge, galeed::literals::SEAT_JUDGE, members, true).unwrap()
}

#[test]
fn a_refusal_record_is_signed_only_on_a_pass_under_the_current_key() {
    let b = Bench::new("refusal-current");
    std::fs::write(b.at("note.json"), t145_note(KEY_ADDRESS)).unwrap();
    assert!(ok(&b.run(&["papers-pass-sign", "--key-file", &b.at("key.txt"), "--note", &b.at("note.json"), "--from", "1", "--to", "2", "--out", &b.at("pass.json")])));
    let sign = |current: Option<&str>, out: &str| {
        let mut a = vec!["papers-refusal-sign", "--key-file", &b.at("key.txt"), "--note", &b.at("note.json"), "--pass", &b.at("pass.json"), "--at", "5"].iter().map(|x| x.to_string()).collect::<Vec<_>>();
        if let Some(c) = current {
            a.extend(["--current".to_string(), c.to_string()]);
        }
        a.extend(["--out".to_string(), b.at(out)]);
        b.run(&a.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let other = "0x0000000000000000000000000000000000000abc";
    let left = sign(Some(other), "left.json");
    assert!(refused(&left, "E_DESK_RULE") && s(&left.1, "token") == galeed_cli::names::R_PASS_LEFT_KEY, "{left:?}");
    assert!(!Path::new(&b.at("left.json")).exists(), "nothing signed under a key left");
    assert!(ok(&sign(Some(KEY_ADDRESS), "here.json")) && Path::new(&b.at("here.json")).exists());
    assert!(misuse(&sign(None, "none.json"), "--current"), "neither given nor read");
    assert!(misuse(&sign(Some("unresolved"), "unresolved.json"), "--current"), "a current nobody read");
}

#[test]
fn the_door_takes_the_judge_one_way_and_reads_it_off_the_chain() {
    let b = Bench::new("door-judge");
    std::fs::write(b.at("note.json"), t145_note(KEY_ADDRESS)).unwrap();
    std::fs::write(b.at("audit.json"), "{}").unwrap();
    let judge = "0x00000000000000000000000000000000000000d4";
    std::fs::write(b.at("one.txt"), format!("判官:{judge}。")).unwrap();
    std::fs::write(b.at("two.txt"), format!("{judge} 与 0x00000000000000000000000000000000000000e5")).unwrap();
    std::fs::write(b.at("none.txt"), "no judge here").unwrap();
    let door = |more: &[&str]| {
        let mut a = vec!["papers-door", "--note", "note.json"];
        a.extend_from_slice(more);
        b.run(&a)
    };
    assert!(misuse(&door(&["--judge", judge, "--audit", "audit.json"]), "--audit"));
    assert!(misuse(&door(&["--judge", judge, "--contract", "one.txt"]), "--judge"));
    assert!(misuse(&door(&["--contract", "two.txt", "--rpc", "http://127.0.0.1:9/"]), "--contract"));
    assert!(misuse(&door(&["--contract", "none.txt", "--rpc", "http://127.0.0.1:9/"]), "--contract"));
    assert!(misuse(&door(&["--case", &format!("0x{}", "01".repeat(32)), "--bench-unresolved", "on"]), "--case"));
    assert!(misuse(&door(&["--judge", judge]), "--rpc"), "the judge's ledger is read off the chain");
    let got = door(&["--contract", "one.txt", "--rpc", "http://127.0.0.1:9/"]);
    assert_eq!(got.1.get("ok"), Some(&Value::Bool(true)), "{got:?}");
    let notes = got.1.get("notes").cloned().unwrap_or(Value::Null);
    assert_eq!((s(&notes, "ledger"), s(&notes, "detail")), ("absent", "chain"), "{notes:?}");
    let ledger = got.1.get("result").and_then(|r| r.get("checks")).and_then(|c| c.get("ledger")).cloned().unwrap_or(Value::Null);
    assert_eq!(s(&ledger, "token"), "NO_LEDGER", "{ledger:?}");
}

#[test]
fn an_arrival_reading_with_no_line_is_refused_by_name() {
    let b = Bench::new("arrival-line");
    let d = b.at("d");
    std::fs::write(b.at("note.json"), t145_note(KEY_ADDRESS)).unwrap();
    let before = files(Path::new(&b.root));
    let got = b.run(&["complaint-receive", "--data", &d, "--guild", KEY_ADDRESS, "--file", &b.at("note.json")]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "endpoints-none", "{got:?}");
    assert_eq!(files(Path::new(&b.root)), before, "nothing recorded");
}

#[test]
fn a_ledger_locked_or_behind_is_written_by_no_door() {
    let b = Bench::new("write-gate");
    let d = b.at("d");
    let init = b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")]);
    assert!(ok(&init), "{init:?}");
    let papers = galeed_store::places::papers_dir(Path::new(&d), KEY_ADDRESS).unwrap();
    std::fs::create_dir_all(&papers).unwrap();
    let note = || b.run(&["annotation", "--note-md", "note.md", "--data", &d, "--key-file", &b.at("key.txt")]);
    let ledger = galeed_store::places::ledger_dir(Path::new(&d), KEY_ADDRESS).unwrap();
    let before = files(&ledger);
    std::fs::write(papers.join(galeed_store::places::fixed::AUDIT_LAST), "{\"label\":\"BROKEN_CHAIN\"}").unwrap();
    let locked = note();
    assert!(refused(&locked, "E_DESK_RULE") && s(&locked.1, "token") == "grey.broken-chain", "{locked:?}");
    std::fs::remove_file(papers.join(galeed_store::places::fixed::AUDIT_LAST)).unwrap();
    std::fs::write(papers.join(galeed_store::places::fixed::EXIT_STATE), format!("{{\"afterSend\":false,\"behind\":[\"0x{}\"]}}", "ab".repeat(32))).unwrap();
    let behind = note();
    assert!(refused(&behind, "E_DESK_RULE") && s(&behind.1, "token") == app::exit::R_BEHIND, "{behind:?}");
    let amanah = b.run(&["amanah", "--version", "1", "--text", "s.md", "--data", &d, "--key-file", &b.at("key.txt")]);
    assert!(refused(&amanah, "E_DESK_RULE") && s(&amanah.1, "token") == app::exit::R_BEHIND, "every minting verb: {amanah:?}");
    assert_eq!(files(&ledger), before, "nothing written");
    std::fs::remove_file(papers.join(galeed_store::places::fixed::EXIT_STATE)).unwrap();
    assert!(ok(&note()), "neither kept: written");
}

#[test]
fn a_succession_with_anchors_owed_is_refused_from_the_command_line() {
    let b = Bench::new("succession-owed");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let ledger = galeed_store::places::ledger_dir(Path::new(&d), KEY_ADDRESS).unwrap();
    let before = files(&ledger);
    let got = b.run(&["succession", "--to", "0x00000000000000000000000000000000000000c1", "--kind", "keyrotation", "--effective", "1800000000", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")]);
    assert!(refused(&got, "E_SUCCESSION_REFUSED") && s(&got.1, "token") == galeed_cli::names::R_OWED_ANCHORS && s(&got.1, "detail") == "1", "{got:?}");
    assert_eq!(files(&ledger), before, "nothing minted");
}

#[test]
fn a_version_the_studio_refuses_is_minted_by_no_door() {
    let b = Bench::new("amanah-decl");
    let d = b.at("d");
    assert!(ok(&b.run(&["init", "--statement", "s.md", "--data", &d, "--key-file", &b.at("key.txt")])));
    let item = |extra: &str| format!("{{\"acceptance\":{{\"mode\":\"manual\"}},\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\"{extra}}}", "33".repeat(32), "44".repeat(20));
    for (name, extra) in [
        ("a call with no function", ",\"actions\":[{\"function\":\" \",\"inputs\":\"(uint256 a)\",\"label\":\"x\",\"target\":\"venue\"}]"),
        ("a call whose inputs do not read", ",\"actions\":[{\"function\":\"rule\",\"inputs\":\"(uint256\",\"label\":\"x\",\"target\":\"venue\"}]"),
        ("a call outside the targets", ",\"actions\":[{\"function\":\"rule\",\"inputs\":\"(uint256 a)\",\"label\":\"x\",\"target\":\"elsewhere\"}]"),
        ("a submitter that is no address", ",\"submitters\":[\"0x12\"]"),
    ] {
        std::fs::write(b.at("venue.json"), item(extra)).unwrap();
        let got = b.run(&["amanah", "--version", "1", "--text", "s.md", "--venue", &b.at("venue.json"), "--data", &d, "--key-file", &b.at("key.txt")]);
        assert!(misuse(&got, "--venue"), "{name}: {got:?}");
    }
    std::fs::write(b.at("venue.json"), item(",\"submitters\":[\"0x00000000000000000000000000000000000000aa\"]")).unwrap();
    let fine = b.run(&["amanah", "--version", "1", "--text", "s.md", "--venue", &b.at("venue.json"), "--data", &d, "--key-file", &b.at("key.txt")]);
    assert!(ok(&fine), "{fine:?}");
}

#[test]
fn a_key_file_password_under_the_floor_seals_nothing() {
    let b = Bench::new("key-short");
    let a = b.at("a");
    let ja = b.vault(&a, "judge");
    b.secret("short.txt", "short\n");
    let ks = b.at("ks.json");
    let short = b.run(&["key-export", "--data", &a, "--address", &ja, "--keystore-passphrase-file", &b.at("short.txt"), "--out", &ks]);
    assert!(refused(&short, "E_KEYSTORE") && s(&short.1, "token") == "PASSWORD_SHORT" && !Path::new(&ks).exists(), "{short:?}");
    assert!(ok(&b.run(&["key-export", "--data", &a, "--address", &ja, "--keystore-passphrase-file", &b.at("passphrase.txt"), "--out", &ks])));
}

#[test]
fn the_forms_of_a_resignation_and_a_key_change_are_judged_in_the_one_body() {
    let b = Bench::new("resign-form");
    let d = b.at("d");
    let j = b.vault(&d, "judge");
    assert!(ok(&b.run(&["endpoints-set", "--root", &j, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    std::fs::write(b.at("empty.md"), "").unwrap();
    let resign = |category: &str, clause: Option<&str>, statement: &str| {
        let mut a = vec!["venue-resign", "--data", &d, "--vault", &d, "--as", &j, "--contract", "0x4444444444444444444444444444444444444444", "--case", "0x0101010101010101010101010101010101010101010101010101010101010101", "--seat", "0", "--category", category, "--statement", statement];
        if let Some(c) = clause {
            a.extend(["--clause", c]);
        }
        b.run(&a)
    };
    let dropped = resign("other", Some("Art. 3"), "s.md");
    assert!(refused(&dropped, "E_DESK_RULE") && s(&dropped.1, "token") == app::seat_desk::MISS_CLAUSE, "{dropped:?}");
    let silent = resign("other", None, &b.at("empty.md"));
    assert!(refused(&silent, "E_DESK_RULE") && s(&silent.1, "token") == app::seat_desk::MISS_STATEMENT, "{silent:?}");
    let succeed = b.run(&["judge-succeed", "--to", "0x00000000000000000000000000000000000000c1", "--reason", "keyrotation", "--statement", &b.at("empty.md"), "--data", &d, "--vault", &d, "--as", &j]);
    assert!(refused(&succeed, "E_DESK_RULE") && s(&succeed.1, "token") == galeed_cli::names::R_SUCCEED_STATEMENT, "{succeed:?}");
}

#[test]
fn a_judge_key_change_to_another_seats_key_is_refused() {
    let b = Bench::new("succeed-own");
    let d = b.at("d");
    let keys = sealed_machine::sealed_machine(Path::new(&d), sealed_machine::WORDS, &["judge", "verifier"], 1_700_000_000);
    let (j, v) = (keys[0].clone(), keys[1].clone());
    assert!(ok(&b.run(&["endpoints-set", "--root", &j, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    let sends = b.at("sends.json");
    let got = b.run(&["judge-succeed", "--to", &v, "--reason", "keyrotation", "--statement", "s.md", "--data", &d, "--vault", &d, "--as", &j, "--sends-out", &sends]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == "succeed-not-own", "{got:?}");
    let trace = std::fs::read(&sends).ok().and_then(|x| json::read_open(&x));
    assert_eq!(trace.and_then(|t| t.get("sends").cloned()), Some(Value::Arr(vec![])), "nothing sent");
}

#[test]
fn an_accession_request_names_where_it_lands() {
    let b = Bench::new("request-out");
    let d = b.at("d");
    let v = b.vault(&d, "verifier");
    assert!(ok(&b.run(&["endpoints-set", "--root", &v, "--rpc", "http://127.0.0.1:9/", "--data", &d, "--vault", &d])));
    let got = b.run(&["succession-request", "--holder", "0x00000000000000000000000000000000000000c1", "--data", &d, "--vault", &d, "--as", &v]);
    assert!(misuse(&got, "--out"), "{got:?}");
    let bare = b.at("bare");
    let w = b.vault(&bare, "verifier");
    let got = b.run(&["succession-request", "--holder", "0x00000000000000000000000000000000000000c1", "--data", &bare, "--vault", &bare, "--as", &w]);
    assert!(misuse(&got, "--out"), "{got:?}");
}

#[test]
fn a_verifier_key_change_where_this_machine_does_not_write_is_refused() {
    let b = Bench::new("migrate-pen");
    let d = b.at("d");
    assert!(ok(&b.run(&["endpoints-set", "--chain", "1", "--root", KEY_ADDRESS, "--rpc", "http://127.0.0.1:9/", "--data", &d])));
    app::pen::mark_pending(Path::new(&d), KEY_ADDRESS).unwrap();
    let sends = b.at("sends.json");
    let got = b.run(&["papers-service-migrate", "--data", &d, "--key-file", &b.at("key.txt"), "--to", "0x00000000000000000000000000000000000000c1", "--now", "1800000000", "--sends-out", &sends]);
    assert!(refused(&got, "E_DESK_RULE") && s(&got.1, "token") == app::pen::R_PENDING, "{got:?}");
    let trace = std::fs::read(&sends).ok().and_then(|x| json::read_open(&x));
    assert_eq!(trace.and_then(|t| t.get("sends").cloned()), Some(Value::Arr(vec![])), "nothing sent");
}

#[test]
fn a_proposal_status_takes_now_only_beside_a_replay() {
    let b = Bench::new("proposal-now");
    let got = b.run(&["roster-proposal-status", "--company", KEY_ADDRESS, "--file", "absent.json", "--now", "1800000000", "--rpc", "http://127.0.0.1:9"]);
    assert!(misuse(&got, "--now --replay"), "{got:?}");
}
