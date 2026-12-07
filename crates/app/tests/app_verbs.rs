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
    assert_eq!(app::verdict::read_draft(data, &me, &case).as_deref(), Ok("The claim fails."), "the case's editor reads its draft");
    assert_eq!(app::verdict::read_draft(data, &me, &other).as_deref(), Ok(""), "another case's editor does not");
    let at = app::verdict::draft_path(data, &me, &case).expect("a case's draft has a place");
    std::fs::write(&at, b"\xff\xfe not a sealed draft").unwrap();
    assert!(app::verdict::read_draft(data, &me, &case).is_err_and(|e| e.starts_with(app::verdict::R_DRAFT_UNREADABLE)));
    let got = b.on("verdict-draft", &["--root", &me, "--case", &case, "--file", &draft]);
    assert!(ok(&got) && !got.2.contains(".unread-1.md"), "{got:?}");
    assert_eq!(std::fs::read(at.with_file_name(format!("{case}.unread-1.md"))).unwrap(), b"\xff\xfe not a sealed draft");
    assert_eq!(app::verdict::read_draft(data, &me, &case).as_deref(), Ok("The claim fails."));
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
