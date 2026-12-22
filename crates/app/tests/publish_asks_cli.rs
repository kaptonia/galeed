use super::bounded_nodes_cli::{begun, node, Heard, Kind};
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");

fn walk(name: &str, text: &str) {
    if let Ok(d) = std::env::var("T139_WALK") {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(Path::new(&d).join(format!("{name}.txt")), text);
    }
}

fn run_noting(root: &Path, args: &[&str], asks: Option<&Path>) -> (i32, String, String) {
    let mut c = Command::new(BIN);
    c.args(args).current_dir(root).env(galeed_os::HOME_VAR, root).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "2").env_remove(galeed_cli::names::ASKS_OUT);
    if let Some(p) = asks {
        c.env(galeed_cli::names::ASKS_OUT, p);
    }
    let out = c.output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn publish_once(tag: &str, kind: Kind, asks: Option<&Path>) -> (i32, String, String, Vec<String>) {
    let (root, kf, me, d, _, _) = begun(tag);
    let heard = Arc::new(Heard::default());
    let (u, r30) = (node("unbounded", kind, heard.clone()), node("r30k", Kind::Range30k, heard.clone()));
    let (c, _, out) = super::bounded_nodes_cli::run(&root, &["endpoints-set", "--data", &d, "--root", &me, "--chain", "11155111", "--rpc", &u, "--rpc", &r30]);
    assert_eq!(c, 0, "{out}");
    let draft = app::amanah::Draft { version: 1, text_md: "本席审理经声明场所售出之货的争议。\n".into(), anchor_chain_id: 11_155_111, ..app::amanah::Draft::default() };
    let draft_path = root.join("draft.json");
    std::fs::write(&draft_path, galeed::json::canonical(&draft.value()).unwrap()).unwrap();
    let doc_out = root.join("doc.json");
    let (c, o, e) = run_noting(&root, &["amanah-publish", "--key-file", &kf, "--data", &d, "--draft", &draft_path.to_string_lossy(), "--name", "本席", "--doc-out", &doc_out.to_string_lossy(), "--rpc", &u, "--rpc", &r30], asks);
    let urls = vec![u, r30];
    let _ = std::fs::remove_dir_all(&root);
    (c, o, e, urls)
}

fn rows(p: &Path) -> Vec<Value> {
    std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| json::read_open(l.as_bytes())).collect()
}

#[test]
fn the_asks_of_a_publish_are_noted_only_when_named_and_the_answer_is_alike() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let dir: PathBuf = std::env::temp_dir().join(format!("gd-r2217-asks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut raw = String::new();
    for (name, kind, ended) in [("stalled", Kind::Stalled, "deadline"), ("limited", Kind::LogsLimited, "rejected"), ("whole", Kind::Whole, "answered")] {
        let (c0, o0, e0, _) = publish_once(&format!("t104-{name}-off"), kind, None);
        let file = dir.join(format!("{name}.jsonl"));
        let (c1, o1, e1, urls) = publish_once(&format!("t104-{name}-on"), kind, Some(&file));
        let got = rows(&file);
        raw.push_str(&format!("## {name}\noff: exit {c0}\n{o0}\n{e0}\non: exit {c1}\n{o1}\n{e1}\n---- {} ----\n{}\n", file.display(), std::fs::read_to_string(&file).unwrap_or_default()));
        walk("t104-asks-noted", &raw);
        let strip = |s: &str| urls.iter().fold(s.to_string(), |acc, u| acc.replace(u.as_str(), "<node>"));
        assert_eq!((c0, strip(&o0)), (c1, strip(&o1)), "{name}: the answer alike with the note off and on");
        assert_eq!(e0.lines().count(), e1.lines().count(), "{name}: the words to stderr alike");
        assert!(!got.is_empty(), "{name}: noted");
        for r in &got {
            for k in ["at", "pid", "node", "method", "ms", "ended"] {
                assert!(r.get(k).is_some(), "{name}: {k} in {r:?}");
            }
            let n = r.get("node").and_then(Value::as_str).unwrap_or_default();
            assert!(n.trim_start_matches("0x").len() == 64 && !urls.iter().any(|u| json::canonical_text(r).contains(u.trim_end_matches('/'))), "{name}: the node by its hash alone: {r:?}");
        }
        let logs: Vec<&Value> = got.iter().filter(|r| r.get("method").and_then(Value::as_str) == Some("eth_getLogs")).collect();
        assert!(logs.iter().all(|r| r.get("from").is_some() && r.get("to").is_some()), "{name}: blocks asked");
        assert!(got.iter().any(|r| r.get("ended").and_then(Value::as_str) == Some(ended)), "{name}: a question ended {ended}: {got:?}");
        assert!(logs.iter().any(|r| r.get("ended").and_then(Value::as_str) == Some("answered") && r.get("logs").is_some() && r.get("bytes").is_some()), "{name}: a log answer's count and size");
    }
    walk("t104-asks-noted", &raw);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_asks_file_that_cannot_be_opened_is_said_once_on_stderr_and_the_answer_is_alike() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let dir: PathBuf = std::env::temp_dir().join(format!("gd-r2217-asks-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (c0, o0, e0, _) = publish_once("t104-unopened-off", Kind::Whole, None);
    let (c1, o1, e1, urls) = publish_once("t104-unopened-on", Kind::Whole, Some(&dir));
    walk("t104-asks-unopened", &format!("off: exit {c0}\n{o0}\n{e0}\non: exit {c1}\n{o1}\n{e1}\n"));
    let strip = |s: &str| urls.iter().fold(s.to_string(), |acc, u| acc.replace(u.as_str(), "<node>"));
    assert_eq!((c0, strip(&o0)), (c1, strip(&o1)));
    assert_eq!(e1.matches(galeed_cli::names::ASKS_OUT).count(), 1, "{e1}");
    assert_eq!(e0.matches(galeed_cli::names::ASKS_OUT).count(), 0, "{e0}");
    let _ = std::fs::remove_dir_all(&dir);
}
