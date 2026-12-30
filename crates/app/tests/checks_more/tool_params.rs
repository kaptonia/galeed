use galeed_cli::flagsays::says;
use galeed_cli::verbs::{self, Need, Takes};
use std::collections::BTreeMap;

fn wrong(kind: Takes) -> Option<&'static str> {
    match kind {
        Takes::Whole | Takes::Moment { .. } => Some("2027-01-01T00:00:00Z"),
        Takes::OnOff => Some("true"),
        Takes::Address | Takes::Hash => Some("0x12"),
        Takes::Words(_) | Takes::Path | Takes::Text => None,
    }
}

const PAST_ITS_FLAGS: std::time::Duration = std::time::Duration::from_secs(3);

struct Bed {
    root: std::path::PathBuf,
}

impl Bed {
    fn new() -> Bed {
        let root = std::env::temp_dir().join(format!("gl-tool-params-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("d")).expect("a folder");
        std::fs::write(root.join("j.json"), b"{}").expect("a file");
        galeed_glue::landing::land_bytes_for(galeed_glue::landing::Readers::Owner, &root.join("secret"), b"a long password").expect("a file of the owner's");
        Bed { root }
    }

    fn at(&self, leaf: &str) -> String {
        self.root.join(leaf).display().to_string()
    }

    fn right(&self, verb: &str, flag: &str) -> Vec<String> {
        match says(verb, flag).map(|(k, _, _)| k) {
            Some(Takes::Whole | Takes::Moment { .. }) => vec!["10".into()],
            Some(Takes::OnOff) => vec!["on".into(), "off".into()],
            Some(Takes::Words(ws)) => ws.iter().map(|w| w.to_string()).collect(),
            Some(Takes::Hash) => vec![format!("0x{}", "1".repeat(64))],
            Some(Takes::Address) => vec![format!("0x{}", "1".repeat(40))],
            Some(Takes::Path) if flag.ends_with("-file") => vec![self.at("secret")],
            Some(Takes::Path) if ["data", "dir", "home", "vault"].contains(&flag) => vec![self.at("d")],
            Some(Takes::Path) => vec![self.at("j.json")],
            _ => vec!["x".into()],
        }
    }

    fn refused(&self, verb: &str, args: &BTreeMap<String, String>) -> Option<(Vec<String>, String)> {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_galeed"));
        c.arg(verb).current_dir(&self.root).env_clear().env(galeed_net::LOOPBACK_ONLY_VAR, "1").env("ZIKARON_LOOPBACK_ONLY", "1").env(galeed_os::HOME_VAR, &self.root).env("LANG", "en_US.UTF-8").env("GALEED_DESK_TIMEOUT_SECS", "1").env(galeed_os::cli_path::ENV_DIR, self.root.join("bin")).stdin(std::process::Stdio::null());
        for (k, v) in args {
            c.args([format!("--{k}"), v.clone()]);
        }
        let mut child = c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().expect("the program runs");
        let from = std::time::Instant::now();
        let code = loop {
            if let Some(st) = child.try_wait().expect("its end is read") {
                break st.code();
            }
            if from.elapsed() > PAST_ITS_FLAGS {
                if std::env::var_os("TOOL_PARAMS_SAID").is_some() {
                    println!("### past its flags: {verb} {args:?}");
                }
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        };
        if code != Some(2) {
            return None;
        }
        let mut said = String::new();
        std::io::Read::read_to_string(child.stderr.as_mut()?, &mut said).ok()?;
        let head = said.lines().find(|l| l.starts_with("E_"))?;
        let flags = head.split_whitespace().filter_map(|w| w.strip_prefix("--")).map(str::to_string).collect();
        Some((flags, said))
    }

    fn led_to(&self, verb: &str, flag: &str, value: &str) -> Option<String> {
        let mut args: BTreeMap<String, String> = BTreeMap::new();
        for need in verbs::required(verb, false) {
            let f = match need {
                Need::Flag(f) => f,
                Need::OneOf(fs) | Need::AnyOf(fs) => fs.iter().find(|f| **f == flag).or(fs.iter().find(|f| **f == "as")).unwrap_or(&fs[0]),
            };
            args.insert(f.to_string(), self.right(verb, f)[0].clone());
        }
        if verbs::accepts(verb, false).is_some_and(|a| a.contains(&"data")) && !args.contains_key("ledger") {
            args.insert("data".into(), self.at("d"));
        }
        args.insert(flag.to_string(), value.to_string());
        for _ in 0..12 {
            let (flags, said) = self.refused(verb, &args)?;
            if flags == [flag] {
                return Some(said);
            }
            let other = flags.iter().find(|f| *f != flag)?.clone();
            if args.remove(&other).is_none() {
                args.insert(other.clone(), self.right(verb, &other)[0].clone());
            }
        }
        None
    }
}

#[test]
fn the_kind_a_tool_says_a_parameter_takes_is_the_kind_its_reader_takes() {
    let bed = Bed::new();
    let mut pairs: Vec<(&str, &str, Takes)> = Vec::new();
    for verb in verbs::VERBS.iter().copied().filter(|v| galeed_cli::mcp::given(&galeed_cli::mcptools::TABLE, v)) {
        for flag in verbs::accepts(verb, false).unwrap_or_default() {
            if let Some((kind, _, _)) = says(verb, flag) {
                pairs.push((verb, flag, kind));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let faults = std::sync::Mutex::new(Vec::new());
    let judged = std::sync::atomic::AtomicUsize::new(0);
    let shape = |said: &str| ["not 0x and", "hex20 wanted", "whole number", "takes on or off", "exactly one of these"].iter().any(|w| said.contains(w));
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let Some((verb, flag, kind)) = pairs.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) else { return };
                let Some(bad) = wrong(*kind) else { continue };
                let Some(said) = bed.led_to(verb, flag, bad) else { continue };
                judged.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if std::env::var_os("TOOL_PARAMS_SAID").is_some() {
                    println!("{verb} --{flag} {kind:?}");
                }
                if !shape(&said) {
                    faults.lock().unwrap().push(format!("{verb} --{flag} {bad}: {said}"));
                }
                for good in bed.right(verb, flag) {
                    if let Some(said) = bed.led_to(verb, flag, &good).filter(|s| shape(s)) {
                        faults.lock().unwrap().push(format!("{verb} --{flag} takes {kind:?} {good}, and its reader says: {said}"));
                    }
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&bed.root);
    let faults = faults.into_inner().unwrap();
    assert!(faults.is_empty(), "victim: an AI told one kind of a parameter whose reader takes another: {faults:#?}");
    let judged = judged.into_inner();
    assert!(judged >= 300, "the flags of a kind their reader refuses by: {judged}");
}
