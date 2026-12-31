use galeed::json::{self, Value};
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_galeed");
#[path = "common/sealed_machine.rs"]
mod sealed_machine;

struct Bench {
    root: PathBuf,
    data: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("gd-appverbs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Bench { data: root.join("d"), root }
    }

    fn made(&self) -> String {
        sealed_machine::sealed_machine(&self.data, sealed_machine::WORDS, &["judge"], 1_700_000_000).remove(0)
    }

    fn run(&self, args: &[&str]) -> (i32, Value, String) {
        let mut cmd = Command::new(BIN);
        cmd.args(args).current_dir(&self.root).env(galeed_os::HOME_VAR, &self.root).env("LANG", "en_US.UTF-8");
        sealed_machine::with_pass(&mut cmd, &self.root, args);
        let out = cmd.output().unwrap();
        let v = json::read_open(&out.stdout).unwrap_or(Value::Null);
        (out.status.code().unwrap_or(-1), v, String::from_utf8_lossy(&out.stderr).to_string())
    }

    fn open(&self) {
        app::desk_port::install();
        assert!(app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(self.data.clone()), user_home: None }), "the places are this bench's");
        app::keybox::unlock(sealed_machine::PIN).expect("the vault opens with the desktop's passcode");
    }

    fn on(&self, verb: &str, more: &[&str]) -> (i32, Value, String) {
        let d = self.data.to_str().unwrap();
        let mut a = vec![verb, "--data", d, "--vault", d];
        a.extend_from_slice(more);
        self.run(&a)
    }

    fn file(&self, name: &str, text: &str) -> String {
        let p = self.root.join(name);
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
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

#[test]
fn the_windows_records_and_settings_are_done_from_the_command_line() {
    let b = Bench::new("records");
    let me = b.made();
    b.open();
    let party = "0x1111111111111111111111111111111111111111";
    let got = b.on("party-label", &["--root", &me, "--address", party, "--label", "the seller"]);
    assert!(ok(&got), "{got:?}");
    let payout = "0x2222222222222222222222222222222222222222";
    assert!(ok(&b.on("payout-set", &["--root", &me, "--address", payout])), "payout");
    let token = "0x3333333333333333333333333333333333333333";
    assert!(ok(&b.on("token-add", &["--token", token, "--label", "TKN", "--decimals", "6"])), "token-add");
    assert!(ok(&b.on("token-decimals", &["--token", token, "--decimals", "8"])), "token-decimals");
    let row = |b: &Bench| app::tokens::list(&b.data, galeed_cli::chain::first().id).into_iter().find(|r| r.address.eq_ignore_ascii_case(token));
    let got = row(&b).map(|r| (r.label, r.decimals));
    assert_eq!(got, Some(("TKN".to_string(), Some(8))), "the token list reads the row with its changed decimals");
    assert!(ok(&b.on("token-remove", &["--token", token])), "token-remove");
    assert!(row(&b).is_none(), "the removed token is gone from the list");
    let got = b.on("wallet-remind", &["--root", &me, "--days", "9"]);
    assert!(ok(&got) && got.1.get("remindSecs") == Some(&Value::Int(9 * 86_400)), "{got:?}");
    let got = b.on("wallet-remind", &["--root", &me, "--every", "5400"]);
    assert!(ok(&got) && got.1.get("remindSecs") == Some(&Value::Int(5_400)), "{got:?}");
    let got = b.on("wallet-remind", &["--root", &me, "--days", "9"]);
    assert!(ok(&got), "{got:?}");
    let text = b.file("clause.md", "Each side bears its own costs.");
    let got = b.on("clause-template", &["--root", &me, "--category", "costs", "--name", "own costs", "--file", &text]);
    assert!(ok(&got) && !s(&got.1, "hash").is_empty(), "{got:?}");
    let (case, other) = (format!("0x{}", "ab".repeat(32)), format!("0x{}", "cd".repeat(32)));
    let draft = b.file("verdict.md", "The claim fails.");
    assert!(ok(&b.on("verdict-draft", &["--root", &me, "--case", &case, "--file", &draft])), "verdict-draft");
    let data = b.data.as_path();
    let labels = app::roster::labels(data, &me).expect("the labels book reads");
    assert!(labels.iter().any(|(a, l)| a.eq_ignore_ascii_case(party) && l == "the seller"), "{labels:?}");
    let kept = galeed_store::settings::read(data, &me).expect("the settings row reads").payout;
    assert!(kept.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(payout)), "{kept:?}");
    assert_eq!(app::wallet::read(data, &me).remind_secs, 9 * 86_400, "the wallet reads the reminder (given in days)");
    let library = app::amanah::templates_read(data, &me).expect("the template library reads");
    assert!(library.iter().any(|c| c.category == "costs" && c.title == "own costs" && c.text == "Each side bears its own costs."), "the template is in the library");
    assert_eq!(app::verdict::read_draft(data, &me, &case, Some(1)).as_deref(), Ok("The claim fails."), "the case's editor reads its draft");
    assert_eq!(app::verdict::read_draft(data, &me, &other, Some(1)).as_deref(), Ok(""), "another case's editor does not");
    let at = app::verdict::draft_path(data, &me, &case, None).expect("a case's draft has a place");
    std::fs::write(&at, b"\xff\xfe not a sealed draft").unwrap();
    assert!(app::verdict::read_draft(data, &me, &case, Some(1)).is_err_and(|e| e.starts_with(app::verdict::R_DRAFT_UNREADABLE)));
    let got = b.on("verdict-draft", &["--root", &me, "--case", &case, "--file", &draft]);
    assert!(ok(&got) && !got.2.contains(".unread-1.md"), "{got:?}");
    assert_eq!(std::fs::read(at.with_file_name(format!("{case}.unread-1.md"))).unwrap(), b"\xff\xfe not a sealed draft");
    assert_eq!(app::verdict::read_draft(data, &me, &case, Some(1)).as_deref(), Ok("The claim fails."));
    let (one, two) = (b.file("one.md", "Claim one."), b.file("two.md", "Claim two."));
    for (n, at) in [("1", &one), ("2", &two)] {
        assert!(ok(&b.on("verdict-draft", &["--root", &me, "--case", &other, "--seat", n, "--file", at])), "seat {n}");
    }
    let read = |n: u64| app::verdict::read_draft(data, &me, &other, Some(n));
    assert_eq!((read(1).as_deref(), read(2).as_deref(), read(3).as_deref()), (Ok("Claim one."), Ok("Claim two."), Ok("")), "victim: a judge of two claims of one contract whose second draft takes the place of the first");
    let got = b.on("verdict-draft", &["--root", &me, "--case", &other, "--file", &one]);
    assert!(!ok(&got) && got.2.contains("--seat"), "two seats have a draft: which one is asked: {got:?}");
    let got = b.on("verdict-draft", &["--root", &me, "--case", "seven", "--file", &draft]);
    assert!(!ok(&got) && s(&got.1, "token").starts_with(app::verdict::R_DRAFT_CASE), "{got:?}");
    assert!(ok(&b.on("notices", &["--root", &me])), "notices");
    assert!(ok(&b.on("audit-forget", &["--root", &me])), "audit-forget");
    let got = b.on("stuck", &["--root", &me]);
    assert!(ok(&got) && got.1.get("rows") == Some(&Value::Arr(Vec::new())), "{got:?}");
    let got = b.on("token-remove", &["--token", "0x4444444444444444444444444444444444444444"]);
    assert_eq!((got.0, s(&got.1, "reason")), (1, "E_DESK_RULE"), "{got:?}");
    assert!(!s(&got.1, "token").is_empty(), "the rule is named: {got:?}");
}

#[test]
fn a_read_that_did_not_come_exits_four() {
    let b = Bench::new("unreached");
    b.made();
    let got = b.on("chain-read", &[]);
    assert_eq!((got.0, s(&got.1, "reason"), s(&got.1, "token")), (4, "E_UNREACHABLE", "NO_ENDPOINT"), "{got:?}");
}

#[test]
fn silence_options_that_do_not_read_are_refused_and_kept() {
    let b = Bench::new("silence");
    let me = b.made();
    assert!(ok(&b.on("silence-options", &["--guild", &me, "--days", "5", "--near-days", "3"])), "written once");
    let file = found(&b.data, app::silence::OPTIONS_FILE).expect("the options file is written");
    std::fs::write(&file, b"not the sealed form").unwrap();
    let got = b.on("silence-options", &["--guild", &me, "--days", "9"]);
    assert_eq!((got.0, s(&got.1, "reason")), (1, "E_DESK_RULE"), "{got:?}");
    assert!(s(&got.1, "token").starts_with("local-seal"), "refused by the file's own name: {got:?}");
    assert_eq!(std::fs::read(&file).unwrap(), b"not the sealed form", "the file is not written over");
}

fn found(dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = found(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}

#[test]
fn the_familys_presses_are_done_from_the_command_line() {
    let b = Bench::new("family");
    b.made();
    let got = b.on("cli-anchor", &["--to", "queue"]);
    assert!(!ok(&got), "cli-anchor is no verb: {got:?}");
    let got = b.on("zone-set", &["--zone", "system"]);
    assert!(ok(&got), "zone-set: {got:?}");
    let got = b.on("auto-anchor", &["--auto", "on"]);
    assert!(ok(&got), "auto-anchor: {got:?}");
    let got = b.on("proxy-set", &["--way", "none"]);
    assert!(ok(&got), "proxy-set: {got:?}");
    let got = b.on("zone-set", &["--zone", "mars"]);
    assert_eq!(got.0, 2, "{got:?}");
    for (verb, applied) in [("home-measure", "Archive"), ("self-check", "Check")] {
        let got = b.on(verb, &[]);
        assert!(ok(&got) && s(&got.1, "applied") == applied, "{verb}: {got:?}");
    }
    let measured = b.on("home-measure", &[]);
    assert!(measured.1.get("bytes").and_then(Value::as_int).is_some_and(|n| n > 0) && measured.1.get("count").and_then(Value::as_int).is_some(), "the measure answers what it measured: {measured:?}");
}

#[test]
fn seat_open_opens_each_seat_its_own_way_and_a_refusal_leaves_the_seat_it_was_in() {
    let b = Bench::new("seatopen");
    b.made();
    let open = |more: &[&str]| b.on("seat-open", more);
    for applied in ["Opened", "SeatKept"] {
        let got = open(&["--seat", "verifier"]);
        assert!(ok(&got) && s(&got.1, "applied") == applied && s(&got.1, "seat") == "verifier", "验证人以开设记录开设,再开答已在此席:{got:?}");
    }
    let got = open(&["--seat", "judge", "--statement", "genesis"]);
    assert!(ok(&got) && s(&got.1, "applied") == "Genesised" && s(&got.1, "seat") == "judge", "判官以创世开设:{got:?}");
    let got = open(&["--seat", "guild"]);
    assert!(ok(&got) && s(&got.1, "applied") == "Opened" && s(&got.1, "seat") == "guild", "行会以开设记录开设:{got:?}");
    let got = open(&["--seat", "judge"]);
    assert_eq!((got.0, s(&got.1, "reason"), s(&got.1, "token")), (1, "E_ALREADY_ROOTED", "ALREADY_ROOTED"), "判官再开具名拒(桌面码照一张表取名):{got:?}");
    assert_eq!(s(&got.1, "seat"), "guild", "拒了即回到原来那一席");
    let got = open(&["--seat", "nobody"]);
    assert_eq!(got.0, 2, "三席之外是误用:{got:?}");
}

#[test]
fn seat_open_in_the_seat_the_home_is_in_opens_that_seat_when_it_was_never_opened() {
    let b = Bench::new("seatopen-in");
    b.made();
    let open = |more: &[&str]| b.on("seat-open", more);
    let got = open(&["--seat", "judge", "--statement", "genesis"]);
    assert!(ok(&got) && s(&got.1, "applied") == "Genesised" && s(&got.1, "seat") == "judge", "家起在判官席、判官席没开:照开、创世:{got:?}");
    let got = open(&["--seat", "judge"]);
    assert_eq!((got.0, s(&got.1, "reason")), (1, "E_ALREADY_ROOTED"), "创世条在,再开照旧具名拒:{got:?}");
    for seat in ["guild", "verifier"] {
        let got = b.on("seat-switch", &["--seat", seat]);
        assert!(ok(&got), "{seat}:先进这一席而不开:{got:?}");
        let got = b.on("seat-switch", &["--seat", seat]);
        assert!(ok(&got) && s(&got.1, "applied") == "SeatKept", "{seat}:家现在在这一席:{got:?}");
        let got = open(&["--seat", seat]);
        assert!(ok(&got) && s(&got.1, "applied") == "Opened" && s(&got.1, "seat") == seat, "{seat}:在这一席而没开过,照开:{got:?}");
        let got = open(&["--seat", seat]);
        assert!(ok(&got) && s(&got.1, "applied") == "SeatKept" && s(&got.1, "seat") == seat, "{seat}:开过又在这一席,照旧答已在:{got:?}");
    }
}

#[test]
fn a_seat_switch_answers_the_switch_and_the_seat_it_switched_to() {
    let b = Bench::new("seatswitch");
    b.made();
    for seat in ["verifier", "guild", "judge"] {
        let got = b.on("seat-switch", &["--seat", seat]);
        assert!(ok(&got) && s(&got.1, "applied") == "Seated" && s(&got.1, "seat") == seat, "{seat}: the switch is said, with the seat it went to: {got:?}");
        let got = b.on("seat-switch", &["--seat", seat]);
        assert!(ok(&got) && s(&got.1, "applied") == "SeatKept", "{seat}: already there: {got:?}");
    }
}

#[test]
fn the_current_binding_that_does_not_read_is_refused_by_name() {
    let b = Bench::new("bindcurrent");
    let a = b.made();
    let got = b.on("keybinding-current", &["--as", &a, "--rpc", "http://127.0.0.1:9/"]);
    assert!(!ok(&got) && got.0 != 2 && !s(&got.1, "token").is_empty(), "a chain that does not read is named, never an empty answer: {got:?}");
}

#[test]
fn the_door_table_is_the_verb_table() {
    app::desk_port::install();
    let home = galeed_cli::desk_own::home_verbs();
    let names: Vec<&str> = home.iter().map(|(v, _)| *v).collect();
    for v in ["party-label", "zone-set", "duty", "amanah-status", "annotation", "anchor", "roster-adopt", "complaint-carry", "judgment", "resignation", "dispatch", "kit-fetch", "judgment-export", "papers-pass-sign", "papers-refusal-sign", "registry-doc", "clear-delegation"] {
        assert!(names.contains(&v), "{v} comes through the door");
    }
    for v in ["key-words", "vault-reseal", "key-primary", "vault-status"] {
        assert!(names.contains(&v) && galeed_cli::desk_own::ON_DESKTOP.contains(&v), "{v} comes and is answered on the desktop");
        assert!(matches!(app::desk_door::way(v), Some(app::desk_door::Way::OnDesktop)), "{v} is the desktop's own");
    }
    for v in ["vault-derive-seat", "contract", "succession", "papers-pass-check", "verify"] {
        assert!(!names.contains(&v), "{v} holds nothing of the desktop's, or is done by hand");
    }
    for (v, spec, _) in galeed_cli::rows_own::ROWS.iter().chain(galeed_cli::app_own::ROWS) {
        let (single, _) = spec.accepts();
        let held = galeed_cli::desk_own::takes_held(&single) && !galeed_cli::verbs_own::BY_HAND.contains(v);
        assert_eq!(names.contains(v), held, "{v}: on the door exactly when its row takes what the desktop holds");
    }
    assert!(app::cover::sends("amanah-status") && app::cover::sends("anchor") && !app::cover::sends("party-label"));
    assert!(matches!(app::desk_door::way("clear-delegation"), Some(app::desk_door::Way::Send)));
    assert!(matches!(app::desk_door::way("papers-pass-sign"), Some(app::desk_door::Way::Run)));
}

#[test]
fn a_fresh_seat_sets_its_reminder_first() {
    let b = Bench::new("fresh-remind");
    let me = b.made();
    let got = b.on("wallet-remind", &["--root", &me, "--days", "9"]);
    assert_eq!((got.0, got.1.get("remindSecs")), (0, Some(&Value::Int(9 * 86_400))), "{got:?}");
}

#[test]
fn fin_takes_on_or_off_alone() {
    let b = Bench::new("fin");
    let me = b.made();
    let got = b.on("roster-keep", &["--guild", &me, "--listed", &me, "--fin", "0x1111111111111111111111111111111111111111"]);
    assert_eq!(got.0, 2, "{got:?}");
    assert!(got.2.contains("--fin"), "误用点名这一旗:{got:?}");
}

fn kept_under(root: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for p in std::fs::read_dir(&d).expect("a folder").flatten().map(|e| e.path()) {
            if p.is_dir() {
                out.insert(p.clone(), Vec::new());
                dirs.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }
    out
}

#[test]
fn a_switch_given_neither_on_nor_off_is_refused_with_no_node_asked_and_nothing_written() {
    use galeed_cli::{names as n, verbs::Need};
    let b = Bench::new("switches");
    b.made();
    let node = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    node.set_nonblocking(true).expect("asked without waiting");
    let rpc = format!("http://{}/", node.local_addr().expect("its address"));
    let data = b.data.display().to_string();
    let line = |verb: &str, takes_rpc: bool, f: &str, value: &str| -> Vec<String> {
        let mut a = vec![verb.to_string(), format!("--{f}"), value.to_string()];
        for need in galeed_cli::verbs::required(verb, false) {
            let g = match need {
                Need::Flag(g) => *g,
                Need::OneOf(gs) | Need::AnyOf(gs) if gs.contains(&f) => f,
                Need::OneOf(gs) | Need::AnyOf(gs) => gs[0],
            };
            if g != f {
                a.extend([format!("--{g}"), if g == n::O_DATA { data.clone() } else { "x".to_string() }]);
            }
        }
        if takes_rpc {
            a.extend(["--rpc".to_string(), rpc.clone()]);
        }
        a
    };
    let run = |a: &[String]| b.run(&a.iter().map(String::as_str).collect::<Vec<_>>());
    let _ = run(&line("panel-claim", false, "close", "true"));
    let before = kept_under(&b.root);
    let mut seen = 0;
    for (verb, spec, _) in galeed_cli::rows_own::ROWS.iter().chain(galeed_cli::app_own::ROWS) {
        for f in spec.switches {
            seen += 1;
            for bad in ["true", "ON", "1", ""] {
                let got = run(&line(verb, spec.multi.contains(&n::O_RPC), f, bad));
                let said: Vec<&str> = got.2.lines().collect();
                assert_eq!((got.0, said.first().copied(), said.get(1).copied()), (2, Some(format!("E_ARGS --{f}").as_str()), Some("takes on or off")), "victim: one who writes {verb} --{f} {bad:?}: {got:?}");
            }
        }
    }
    assert!(seen > 30, "the switches are found in the verb table: {seen}");
    assert!(node.accept().is_err(), "no node was asked");
    assert!(kept_under(&b.root) == before, "nothing on the disk moved");
}

#[test]
fn an_invitation_for_no_such_seat_is_refused_and_not_written() {
    let b = Bench::new("invite-seat");
    let me = b.made();
    let dir = b.root.join("invites");
    std::fs::create_dir_all(&dir).expect("a folder");
    let invite = |seat: &str| b.on("panel-invite", &["--root", &me, "--seat", seat, "--verifier", "0x1111111111111111111111111111111111111111", "--dir", dir.to_str().expect("a path")]);
    for seat in ["Guild", "verifier", ""] {
        let got = invite(seat);
        assert_eq!((got.0, got.2.lines().next()), (2, Some("E_ARGS --seat")), "victim: a verifier handed an invitation it cannot take in: {got:?}");
    }
    assert_eq!(std::fs::read_dir(&dir).expect("the folder").count(), 0, "no file written");
    assert!(ok(&invite("judge")), "a seat that invites is written");
    assert_eq!(std::fs::read_dir(&dir).expect("the folder").count(), 1);
}

#[test]
fn a_refused_panel_paper_is_answered_by_its_own_token() {
    let b = Bench::new("panel-paper");
    let me = b.made();
    let bad = b.file("note.json", "{}");
    let got = b.on("panel-import", &["--guild", &me, "--kind", "note", "--file", &bad]);
    assert_eq!(got.0, 1, "{got:?}");
    let token = got.1.get("token").and_then(Value::as_str).unwrap_or_else(|| panic!("没有 token:{got:?}"));
    assert!(token.starts_with("E_"), "拒名是整枚,不被切开:{got:?}");
    assert!(!token.contains('{') && !token.contains('"'), "{got:?}");
}

#[test]
fn every_path_flag_of_every_desk_verb_lands_under_home() {
    let b = Bench::new("tilde");
    let home = b.root.join("h");
    let work = b.root.join("w");
    std::fs::create_dir_all(&home).unwrap();
    let fill = |f: &str| -> String {
        match f {
            _ if app::cli_app::PATH_FLAGS.contains(&f) => format!("~/probe/{f}"),
            "rpc" => "http://127.0.0.1:9/".into(),
            "root" | "as" | "guild" | "address" | "verifier" | "judge" | "who" | "member" | "to" | "holder" | "registry" | "venue" | "token" | "contract" | "pointer" | "panel-book" => "0x00000000000000000000000000000000000000a1".into(),
            "note" | "case" | "entry" | "tx" | "hash" | "protocol" | "amanah" | "id" => format!("0x{}", "11".repeat(32)),
            _ => "1".into(),
        }
    };
    let mut pairs = 0;
    let mut reached = Vec::new();
    for (verb, spec, _) in galeed_cli::app_own::ROWS {
        let (single, multi) = spec.accepts();
        for flag in app::cli_app::PATH_FLAGS.iter().filter(|f| single.contains(f) || multi.contains(f)) {
            let w = work.join(format!("{verb}-{flag}"));
            std::fs::create_dir_all(&w).unwrap();
            let mut args = vec![verb.to_string(), format!("--{flag}"), fill(flag)];
            for need in galeed_cli::verbs::required(verb, false) {
                let f = need.flags()[0];
                if f != *flag && !args.iter().any(|a| a == &format!("--{f}")) {
                    args.extend([format!("--{f}"), fill(f)]);
                }
            }
            let mut cmd = Command::new(BIN);
            cmd.args(&args).current_dir(&w).env(galeed_os::HOME_VAR, &home).env("LANG", "en_US.UTF-8");
            sealed_machine::with_pass(&mut cmd, &w, &args);
            let out = cmd.output().unwrap();
            pairs += 1;
            let landed: Vec<String> = std::fs::read_dir(&w).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            assert!(landed.is_empty(), "{verb} --{flag}: a run wrote into the working folder ({landed:?}): read as typed. {}", String::from_utf8_lossy(&out.stdout));
            if out.status.code() != Some(2) {
                reached.push(format!("{verb} --{flag}"));
            }
        }
    }
    assert!(pairs > 100, "the verb table gives the pairs: {pairs}");
    let landed = home.join("probe");
    println!("### 新-G4-13: {pairs} pairs run, {} past misuse: {reached:?}", reached.len());
    assert!(landed.is_dir(), "what the runs wrote landed under HOME");
}

fn chain_row(v: &Value, chain: u64) -> Option<Value> {
    match v {
        Value::Obj(m) if m.iter().any(|(k, x)| k == "chain" && *x == Value::Int(chain)) => Some(v.clone()),
        Value::Obj(m) => m.iter().find_map(|(_, x)| chain_row(x, chain)),
        Value::Arr(a) => a.iter().find_map(|x| chain_row(x, chain)),
        _ => None,
    }
}

#[test]
fn a_home_on_its_fixed_network_adds_a_log_index_to_the_chain_it_added_naming_no_seat() {
    if !galeed_cli::chain::FIXED {
        return;
    }
    let name = "a_home_on_its_fixed_network_adds_a_log_index_to_the_chain_it_added_naming_no_seat";
    const ALONE: &str = "GL_T58_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let out = Command::new(std::env::current_exe().expect("this test binary")).args([name, "--exact", "--nocapture", "--test-threads=1"]).env(ALONE, "1").output().expect("runs");
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}\n{}", String::from_utf8_lossy(&out.stderr));
        return;
    }
    let b = Bench::new("t58");
    let judge = b.made();
    b.open();
    const ADDED: u64 = 11_155_420;
    let home = app::endpoints::family_home(&b.data, &judge).expect("the judge's home");
    let mut s = app::settings::Settings::read(&home).expect("its settings");
    let first = s.chain_id().expect("the network it was made on");
    let (node_asked, index_asked) = (std::sync::Arc::new(std::sync::Mutex::new(Vec::new())), std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
    let node = answering(ADDED, node_asked.clone());
    s.put_chain(galeed_seal::ground::Chain { nodes: vec![node.clone()], ..galeed_seal::ground::Chain::new(ADDED, galeed_seal::ground::Standing::Earlier, galeed_cli::chain::registry_bytes(), 1) });
    s.write(&home).expect("the chain added to the home");
    let index = answering(ADDED, index_asked.clone());
    let index = index.as_str();
    let (c, v, err) = b.on("log-index-add", &["--chain", &ADDED.to_string(), "--url", index]);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "victim: one whose home on the fixed network added a chain and could not give it a log index: {v:?} {err}");
    let back = app::settings::Settings::read(&home).expect("its settings");
    assert!(back.chain(ADDED).is_some_and(|c| c.log_indexes.iter().any(|u| u.starts_with(index))), "kept on the added chain");
    let (_, listed, _) = b.on("chain-list", &[]);
    let row = chain_row(&listed, ADDED).expect("the added chain listed");
    let said = |k: &str| row.get(k).map(json::canonical_text).unwrap_or_default();
    assert!(said("logIndexes").contains(index.trim_start_matches("http://")) && !said("logIndexesIdle").contains(index.trim_start_matches("http://")), "the index is in use on the added chain: {row:?}");
    let read = {
        let _action = galeed_chain::action::open(None);
        let w = app::endpoints::chain_line(&b.data, &judge, ADDED).expect("the added chain's line");
        let (net, eps) = app::publish::net_with_wire(&w).expect("the line opens");
        let filter = vec![("address".to_string(), Value::Str(format!("0x{}", "ab".repeat(20)))), (galeed_chain::logs::TOPICS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "aa".repeat(32))), Value::Str(format!("0x{}", "bb".repeat(32)))]))];
        galeed_chain::logs::logs(&net.wire, &eps, ADDED, &filter, galeed_chain::logs::Subject::At(1), 1, Some(50), &mut |_, _| {}).map(|r| r.sourcing).map_err(|e| format!("{e:?}"))
    };
    for args in [vec!["token-add", "--chain", "11155420", "--token", "0x00000000000000000000000000000000000000a7", "--label", "T", "--decimals", "6"], vec!["token-decimals", "--chain", "11155420", "--token", "0x00000000000000000000000000000000000000a7", "--decimals", "6"], vec!["token-remove", "--chain", "11155420", "--token", "0x00000000000000000000000000000000000000a7"], vec!["rest-add", "--chain", "11155420", "--base", "https://rest.example"], vec!["rest-remove", "--chain", "11155420", "--base", "https://rest.example"], vec!["dues-list", "--as", &judge, "--chain", "11155420"], vec!["token-list", "--root", &judge, "--chain", "11155420"]] {
        let got = b.on(args[0], &args[1..]);
        eprintln!("SAME-FORM {args:?} -> {} {:?}", got.0, got.1);
        assert_ne!(got.1.get("token").and_then(Value::as_str), Some(galeed_cli::chain::R_NETWORK_FIXED), "a verb on the chain the home added is not taken for another network: {args:?} {:?}", got.1);
    }
    assert!(index_asked.lock().unwrap().iter().any(|m| m == "eth_getLogs"), "a log question on the added chain asks the index given: index {:?}, node {:?}, {read:?}", index_asked.lock().unwrap(), node_asked.lock().unwrap());
    let (c, v, _) = b.on("log-index-remove", &["--chain", &ADDED.to_string(), "--url", index]);
    assert_eq!((c, v.get("ok")), (0, Some(&Value::Bool(true))), "the index is taken away again: {v:?}");
    assert!(app::settings::Settings::read(&home).expect("its settings").chain(ADDED).is_some_and(|c| c.log_indexes.is_empty()), "gone from the added chain");
    let (c, v, _) = b.on("log-index-add", &["--chain", "424242", "--url", index]);
    assert_eq!((c != 0, v.get("token").and_then(Value::as_str)), (true, Some("CHAIN_NOT_ADDED")), "a chain never added is refused as such: {v:?}");
    let (c, v, _) = b.on("registry-save", &["--root", &judge, "--chain", &first.to_string(), "--registry", "0x00000000000000000000000000000000000000a7"]);
    assert_eq!((c != 0, v.get("token").and_then(Value::as_str)), (true, Some(galeed_cli::chain::R_NETWORK_FIXED)), "the network stays fixed: {v:?}");
}

fn answering(chain: u64, asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind");
    let url = format!("http://127.0.0.1:{}", l.local_addr().expect("addr").port());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let asked = asked.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 8192];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_string();
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if raw.len() >= i + 4 + len {
                        break raw[i + 4..i + 4 + len].to_vec();
                    }
                };
                let (asks, batch) = match json::parse(&body).unwrap_or(Value::Null) {
                    Value::Arr(a) => (a, true),
                    one => (vec![one], false),
                };
                let out: Vec<String> = asks
                    .iter()
                    .map(|q| {
                        let method = q.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
                        let id = q.get("id").map(json::canonical_text).unwrap_or_else(|| "1".to_string());
                        asked.lock().unwrap().push(method.clone());
                        let member = match method.as_str() {
                            "eth_chainId" => format!("\"result\":\"0x{chain:x}\""),
                            "eth_blockNumber" => "\"result\":\"0x64\"".to_string(),
                            "eth_getLogs" => "\"result\":[]".to_string(),
                            "eth_getCode" => "\"result\":\"0x60\"".to_string(),
                            _ => "\"result\":null".to_string(),
                        };
                        format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",{member}}}")
                    })
                    .collect();
                let text = if batch { format!("[{}]", out.join(",")) } else { out.concat() };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes());
            });
        }
    });
    url
}

#[test]
fn a_command_on_a_home_reads_the_chain_through_the_proxy_the_machine_keeps_unless_told_otherwise() {
    let b = Bench::new("machineproxy");
    let root = b.made();
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let way = format!("http://127.0.0.1:{closed}");
    let got = b.on("proxy-set", &["--way", &way]);
    assert!(ok(&got), "proxy-set: {got:?}");
    let chain = galeed_cli::chain::first().id;
    let basis = b.file("basis.json", &format!("{{\"chains\":[{{\"chainId\":{chain},\"fromBlock\":0,\"registries\":[\"{}\"],\"senders\":[],\"toBlock\":4}}]}}", galeed_cli::chain::REGISTRY.to_ascii_lowercase()));
    let read = ["--root", root.as_str(), "--basis", basis.as_str(), "--rpc", "http://192.0.2.1:8545"];
    let via = |got: &(i32, Value, String)| got.2.contains("via proxy");
    let homed = b.on("audit", &read);
    eprintln!("homed {homed:?}");
    assert!(via(&homed) && homed.2.contains("PROXY"), "带家的命令行读链走机器上存的代理,连不上代理即具名答连不上代理,不直连节点:{homed:?}");
    let mut told = read.to_vec();
    told.extend(["--proxy", "none"]);
    let direct = b.on("audit", &told);
    eprintln!("direct {direct:?}");
    assert!(!via(&direct) && direct.2.contains("eth_chainId"), "--proxy none 明给即直连,不取机器那一份:{direct:?}");
    let d = b.data.to_str().unwrap();
    let mut locked = vec!["audit", "--data", d];
    locked.extend(read);
    let credited = b.run(&locked);
    eprintln!("credited {credited:?}");
    assert!(via(&credited), "不给 --vault 而机器上有凭据,照样读得出机器设置,走它存的代理:{credited:?}");
    sealed_machine::without_credential(&b.data);
    let locked = b.run(&locked);
    eprintln!("locked {locked:?}");
    assert!(!via(&locked), "库没开即读不出机器设置,照旧跟系统:{locked:?}");
    let mut homeless = vec!["audit"];
    homeless.extend(read);
    let alone = b.run(&homeless);
    eprintln!("alone {alone:?}");
    assert!(!via(&alone), "没有家的命令行照旧跟系统,不读机器那一份:{alone:?}");
}

#[test]
fn a_refusal_bundle_is_checked_on_the_command_line_as_the_record_in_it_is() {
    let b = Bench::new("refusal-bundle");
    let part = |name: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/papers-pair").join(name)).expect("the papers corpus pair cases");
    let (note, pass, refusal) = (part("p021_refusal_paired_note.json"), part("p022_refusal_paired_pass.json"), part("p023_refusal_paired_refusal.json"));
    std::fs::write(b.root.join("alone.json"), &refusal).unwrap();
    std::fs::write(b.root.join("bundle.json"), galeed_cli::papers::refusal_bundle(&note, &pass, &refusal).unwrap()).unwrap();
    let check = |name: &str| b.run(&["papers-refusal-check", "--refusal", name]);
    let (alone, bundled) = (check("alone.json"), check("bundle.json"));
    assert_eq!((alone.0, alone.1.get("ok")), (0, Some(&Value::Bool(true))), "{alone:?}");
    assert_eq!(bundled, alone, "victim: one handed the bundle the window exports, whom the command line told it is no such paper");
    b.file("broken.json", r#"{"note":"0x11","refusal":"0x22"}"#);
    let broken = check("broken.json");
    assert_eq!((broken.0, broken.1.get("ok")), (1, Some(&Value::Bool(false))), "a bundle missing a paper is refused: {broken:?}");
}
