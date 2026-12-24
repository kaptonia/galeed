use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");

fn open_file(at: &Path, text: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(at, format!("{text}\n")).expect("a file");
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o644)).expect("readable by others");
    at.display().to_string()
}

#[test]
fn a_passcode_file_others_can_read_is_refused_in_a_sentence_that_names_no_key_file() {
    let root = std::env::temp_dir().join(format!("galeed-t47-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let pass = open_file(&root.join("passcode"), "Zk4q8Lm2");
    let words = root.join("words").display().to_string();
    let (zh, en) = galeed_cli::out::Said::KeyFileOpen.words();
    for (lang, said) in [("zh_CN.UTF-8", zh), ("en_US.UTF-8", en)] {
        let o = Command::new(BIN)
            .args(["vault-init", "--passcode-file", &pass, "--mnemonic-out", &words])
            .current_dir(&root)
            .env_clear().env(galeed_net::LOOPBACK_ONLY_VAR, "1")
            .env(galeed_os::HOME_VAR, &root)
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", lang)
            .output()
            .expect("runs");
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.starts_with("E_KEY ") && err.contains(said), "victim: one who gave a passcode file and is told of it: {err}");
    }
    assert!(!zh.contains("密钥") && !en.contains("key"), "victim: one who gave a passcode or words file and read of a key file: {zh} / {en}");
    assert!(!Path::new(&words).exists(), "nothing written");
    let _ = std::fs::remove_dir_all(&root);
}
