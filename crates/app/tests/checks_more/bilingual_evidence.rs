use super::send_gates::{bench, chain, node, tidy, Node, Reply, PLENTY};
use app::action::{apply, Action, Applied};
use app::task::{Done, Kind};
use std::time::{Duration, Instant};

type Gate = std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>;

fn held(gate: &Gate) -> Node {
    let gate = gate.clone();
    node(move |m, b| {
        if m == "eth_blockNumber" {
            let (open, moved) = &*gate;
            let _ = moved.wait_timeout_while(open.lock().unwrap(), Duration::from_secs(30), |open| !*open);
        }
        if m == "eth_chainId" {
            return Reply::Result(format!("\"0x{:x}\"", this()));
        }
        chain(m, b, PLENTY)
    })
}

fn this() -> u64 {
    app::deploy::KNOWN[0].chain_id
}

fn open(gate: &Gate) {
    let (open, moved) = &**gate;
    *open.lock().unwrap() = true;
    moved.notify_all();
}

#[test]
fn a_reading_over_a_replaced_node_table_lands_nothing() {
    if super::alone_in(module_path!(), "a_reading_over_a_replaced_node_table_lands_nothing") {
        return;
    }
    let gate: Gate = Default::default();
    let (a, b) = (held(&gate), held(&gate));
    let fast = node(|m, b| if m == "eth_chainId" { Reply::Result(format!("\"0x{:x}\"", this())) } else { chain(m, b, PLENTY) });
    let laid = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("bilingual_evidence-renoded", &[&laid]);
    shell.settings.put_write(this(), app::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
    let specs = |ns: &[&Node]| ns.iter().map(|n| format!("{}={}", this(), n.url)).collect::<Vec<_>>().join(" ");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&a, &b]) }), Applied::Endpoints(2)));
    assert!(shell.tasks.in_flight(Kind::Chain), "the slow table is being read");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&fast]) }), Applied::Endpoints(1)));
    assert!(shell.tasks.in_flight(Kind::Chain), "the new table is read at once");
    let until = Instant::now() + Duration::from_secs(30);
    let mut seen: Vec<(usize, bool)> = Vec::new();
    while Instant::now() < until && seen.len() < 2 {
        for o in shell.drain().into_iter().filter(|o| o.kind == Kind::Chain) {
            let n = match &o.result {
                Ok(Done::Chain { sources, .. }) => *sources,
                _ => 0,
            };
            seen.push((n, o.renoded));
            open(&gate);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    seen.sort_unstable();
    assert_eq!(seen, vec![(0, true), (1, false)], "in either order: the old table's reading stops asking and is dropped, the new one's lands");
    assert!(matches!(shell.chain, Some(Done::Chain { sources: 1, .. })), "the reading held is the table's as it is: {:?}", shell.chain);
    assert!(!shell.tasks.in_flight(Kind::Chain), "nothing left in flight");
    tidy();
}

fn landed_stale(shell: &mut app::shell::Shell, kind: Kind) -> bool {
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        if shell.drain().into_iter().any(|o| o.kind == kind && o.stale) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn a_reading_dropped_for_new_nodes_or_a_lock_is_told_as_no_fault_and_one_that_failed_still_is() {
    if super::alone_in(module_path!(), "a_reading_dropped_for_new_nodes_or_a_lock_is_told_as_no_fault_and_one_that_failed_still_is") {
        return;
    }
    let fast = node(|m, b| if m == "eth_chainId" { Reply::Result(format!("\"0x{:x}\"", this())) } else { chain(m, b, PLENTY) });
    let laid = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("bilingual_evidence-dropped", &[&laid]);
    shell.settings.put_write(this(), app::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
    let specs = |ns: &[&Node]| ns.iter().map(|n| format!("{}={}", this(), n.url)).collect::<Vec<_>>().join(" ");
    let settle = |shell: &mut app::shell::Shell| {
        let until = Instant::now() + Duration::from_secs(60);
        while !shell.tasks.flying().is_empty() && Instant::now() < until {
            shell.drain();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    settle(&mut shell);
    let told = shell.faults.len();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let _ = shell.tasks.spawn(Kind::Chain, move || {
        let _ = wait.recv();
        Err(app::fault::Fault::known(app::fault::Known::Unreachable, "gone".to_string()))
    });
    shell.tasks.new_epoch();
    go.send(()).expect("waiting");
    assert!(landed_stale(&mut shell, Kind::Chain));
    assert_eq!(shell.faults.len(), told + 1, "one that failed of itself is told as before");
    for lock in [false, true] {
        let gate: Gate = Default::default();
        let (a, b) = (held(&gate), held(&gate));
        assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&a, &b]) }), Applied::Endpoints(2)));
        let until = Instant::now() + Duration::from_secs(30);
        while a.asked("eth_blockNumber").is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let told = shell.faults.len();
        match lock {
            false => assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(&[&fast]) }), Applied::Endpoints(1))),
            true => assert!(matches!(apply(&mut shell, Action::Lock), Applied::LockedUp)),
        }
        let asked = a.methods().len();
        open(&gate);
        assert!(landed_stale(&mut shell, Kind::Chain), "the old reading lands, dropped");
        assert_eq!(shell.faults[told..], [], "lock {lock}: victim: one who changed the nodes themselves, told that a node did not answer");
        assert!(a.methods().len() <= asked + 1, "lock {lock}: the old node is asked no further: {:?}", &a.methods()[asked..]);
        if !lock {
            settle(&mut shell);
        }
    }
    tidy();
}

#[test]
fn a_desktop_refusal_says_its_evidence_in_each_language_and_the_output_keeps_one() {
    if super::alone_in(module_path!(), "a_desktop_refusal_says_its_evidence_in_each_language_and_the_output_keeps_one") {
        return;
    }
    use galeed_glue::door::Reply as Door;
    let n = node(|m, b| chain(m, b, PLENTY));
    let mut shell = bench("bilingual_evidence-y3", &[&n]);
    let (tail_zh, tail_en) = app::lang::both(app::lang::Key::Tail019);
    for speaks in [app::lang::Lang::Zh, app::lang::Lang::En] {
        app::lang::set(speaks);
        match apply(&mut shell, Action::Annotate { subject: String::new(), note_md: String::new() }) {
            Applied::Trouble(f) => match app::door::refused(&f) {
                Door::Refused { code, tail, zh, en, .. } => {
                    assert_eq!(code, "ENTRY_REFUSED");
                    assert_eq!(tail, tail_en, "{speaks:?}: the output's evidence in the command line's machine words");
                    assert!(zh.ends_with(tail_zh), "{speaks:?}: the Chinese line ends with the evidence in Chinese: {zh}");
                    assert!(en.ends_with(tail_en), "{speaks:?}: the English line ends with the evidence in English: {en}");
                    let (what_zh, what_en) = app::lang::both(f.what_key().expect("a known refusal"));
                    assert!(zh.starts_with(what_zh.trim_end_matches('。')) && en.starts_with(what_en.trim_end_matches('.')), "the sentence first: {zh} / {en}");
                }
                other => panic!("{other:?}"),
            },
            other => panic!("refused: {other:?}"),
        }
    }
    tidy();
}

#[test]
fn a_faults_evidence_of_words_is_kept_in_both_languages() {
    use app::fault::{Fault, Known};
    use app::lang::{both_of, filln, Key, Lang};
    let f = Fault::known(Known::QueueShape, both_of(|| filln(Key::Tail200, &["/q"])));
    let (zh, en) = app::lang::both(Key::Tail200);
    assert_eq!(f.tail_in(Lang::Zh), zh.replace("{0}", "/q"));
    assert_eq!(f.tail_in(Lang::En), en.replace("{0}", "/q"));
    assert_eq!(f.tail(), f.tail_in(app::lang::lang()), "the tail is the one in the language spoken");
    let v = Fault::known(Known::QueueShape, "/q".to_string());
    assert_eq!((v.tail_in(Lang::Zh), v.tail_in(Lang::En)), ("/q", "/q"), "a value is the same in both");
    let before = app::lang::lang();
    let _ = both_of(|| app::lang::t(Key::Tail019));
    assert_eq!(app::lang::lang(), before);
}

#[test]
fn every_worded_evidence_is_made_in_both_languages() {
    let mut bare = Vec::new();
    let mut seen = 0;
    let mut stack = vec![super::src()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("src reads").flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).expect("a source");
            for tail in tails(&text) {
                seen += 1;
                let worded = ["lang::", "filln(", "fill1(", "fill2(", "fill3(", "said_of(", "trouble_said(", "t(Key::"].iter().any(|w| tail.contains(w));
                if worded && !tail.starts_with("crate::lang::both_of(") {
                    bare.push(format!("{}: {tail}", p.display()));
                }
            }
        }
    }
    assert!(seen > 100, "the scan reads the faults ({seen})");
    assert!(bare.is_empty(), "evidence of words in one language only:\n{}", bare.join("\n"));
}

fn tails(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("Fault::known(") {
        let open = from + at + "Fault::known(".len() - 1;
        from = open + 1;
        let (mut depth, mut i, mut args, mut start) = (0i32, open, Vec::new(), open + 1);
        while i < b.len() {
            match b[i] {
                b'"' => {
                    i += 1;
                    while i < b.len() && b[i] != b'"' {
                        if b[i] == b'\\' {
                            i += 1;
                        }
                        i += 1;
                    }
                }
                b'\'' if i + 2 < b.len() && (b[i + 2] == b'\'' || (b[i + 1] == b'\\' && i + 3 < b.len() && b[i + 3] == b'\'')) => {
                    i += if b[i + 1] == b'\\' { 3 } else { 2 };
                }
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    while i < b.len() && b[i] != b'\n' {
                        i += 1;
                    }
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        args.push(&text[start..i]);
                        break;
                    }
                }
                b',' if depth == 1 => {
                    args.push(&text[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        if let Some(t) = args.get(1) {
            out.push(t.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    out
}
