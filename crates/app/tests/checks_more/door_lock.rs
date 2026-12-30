use app::action::{apply, Action, Applied};
use app::shell::Shell;
use std::path::{Path, PathBuf};
use galeed_glue::door::{Reply, Request};

fn wrote(r: &Option<Reply>) -> Option<(String, u64)> {
    use galeed_cli::names as n;
    let Some(Reply::Answer { body }) = r else { return None };
    (body.get(n::K_APPENDED).and_then(galeed::json::Value::as_str) == Some(n::A_WRITTEN)).then_some(())?;
    Some((body.get(n::K_ENTRY_ID)?.as_str()?.to_string(), body.get(n::K_SEQ)?.as_int()?))
}

const PIN: &str = "27618394";

struct Bench {
    root: PathBuf,
    machine: PathBuf,
    home: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> (Bench, Shell) {
        super::vault_open();
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("glb15-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("h");
        let machine = app::home::machine_dir().expect("machine");
        std::fs::create_dir_all(&machine).expect("machine");
        let mut shell = boot();
        let home = home_with_genesis(&mut shell, &home);
        shell.drain();
        (Bench { root, machine, home }, shell)
    }

    fn place(&self) -> PathBuf {
        galeed_glue::door::place(&self.machine, &self.home)
    }

    fn ask(&self, verb: &str, args: &[(&str, &str)]) -> Request {
        Request { verb: verb.into(), home: self.home.display().to_string(), args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn boot() -> Shell {
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = Shell::boot(galeed_ui::skin::dress(&ctx));
    shell.reread_vault();
    shell
}

fn home_with_genesis(shell: &mut Shell, at: &Path) -> PathBuf {
    super::seated(shell, at);
    let opened = apply(shell, Action::OpenHome { root: at.display().to_string() });
    assert!(matches!(opened, Applied::Homed { .. }), "{opened:?}");
    let made = apply(shell, Action::Genesis { statement: "一本账的开端".into() });
    assert!(matches!(made, Applied::Genesised { .. }), "{made:?}");
    super::pen_released(shell);
    std::fs::canonicalize(at).expect("home")
}

fn send(place: &Path, bytes: Vec<u8>) -> std::thread::JoinHandle<Option<Vec<u8>>> {
    let place = place.to_path_buf();
    std::thread::spawn(move || {
        let mut s = galeed_os::door::connect(&place).ok()?;
        galeed_glue::door::put(&mut s, &bytes).ok()?;
        galeed_glue::door::take(&mut s).ok()
    })
}

fn served(shell: &mut Shell, h: std::thread::JoinHandle<Option<Vec<u8>>>) -> Option<Reply> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !h.is_finished() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    h.join().ok().flatten().and_then(|b| Reply::of_bytes(&b))
}

fn own_marks(from: usize) -> Vec<&'static str> {
    let all: Vec<&str> = app::trace::ring().into_iter().skip(from.saturating_sub(app::trace::dropped())).collect();
    let first = all.iter().position(|m| *m == app::feature::Feature::J1.id()).unwrap_or(all.len());
    all[first..].to_vec()
}

fn settle(shell: &mut Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn head(shell: &Shell) -> (u64, String) {
    app::ledgerx::head(shell.home.as_ref().expect("a home")).expect("head").expect("an entry")
}

fn entry_bytes(shell: &Shell, id: &str) -> Vec<u8> {
    let pile = shell.home.as_ref().expect("home").ledger().expect("ledger").pile().expect("pile");
    pile.items.into_iter().find(|b| galeed::hexform::encode(&galeed::entry::entry_id(b)).eq_ignore_ascii_case(id)).expect("the entry")
}

#[test]
fn the_door_follows_the_lock_and_the_home() {
    if super::alone_in(module_path!(), "the_door_follows_the_lock_and_the_home") {
        return;
    }
    let (b, mut shell) = Bench::new("follows");
    let at = b.place();
    assert!(galeed_os::door::connect(&at).is_ok(), "unlocked and writing: the door is open");
    answers!(apply(&mut shell, Action::Lock), Applied::LockedUp);
    assert!(shell.door.is_none());
    assert_eq!(galeed_os::door::connect(&at).err().map(|e| e.kind()), Some(std::io::ErrorKind::NotFound), "locked: nobody at the door");
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    shell.drain();
    assert!(galeed_os::door::connect(&at).is_ok(), "unlocked again: the door is back");
    let other = home_with_genesis(&mut shell, &b.root.join("h2"));
    shell.drain();
    assert_eq!(galeed_os::door::connect(&at).err().map(|e| e.kind()), Some(std::io::ErrorKind::NotFound), "the first home's door is shut");
    assert!(galeed_os::door::connect(&galeed_glue::door::place(&b.machine, &other)).is_ok(), "the open home has the door");
    apply(&mut shell, Action::Quit);
    shell.drain();
    assert!(shell.door.is_none() && galeed_os::door::connect(&galeed_glue::door::place(&b.machine, &other)).is_err(), "quit: shut");
    {
        let (left, _never_closed) = galeed_os::door::listen(&b.place()).expect("left behind");
        drop(left);
        let mut again = boot();
        let _ = apply(&mut again, Action::OpenHome { root: b.home.display().to_string() });
        again.drain();
        assert!(again.door.is_some() && galeed_os::door::connect(&b.place()).is_ok(), "a door left behind gave way");
    }
}

#[test]
fn a_reader_keeps_no_door() {
    if super::alone_in(module_path!(), "a_reader_keeps_no_door") {
        return;
    }
    let (b, shell) = Bench::new("reader");
    let mut second = boot();
    let opened = apply(&mut second, Action::OpenHome { root: b.home.display().to_string() });
    assert!(matches!(opened, Applied::Homed { mode: app::lock::Mode::Reader, .. }), "{opened:?}");
    second.drain();
    assert!(second.door.is_none(), "a reader opens no door");
    assert!(shell.door.is_some());
}

#[test]
fn a_request_is_done_by_the_action_layer_as_a_click_is() {
    if super::alone_in(module_path!(), "a_request_is_done_by_the_action_layer_as_a_click_is") {
        return;
    }
    let (b, mut shell) = Bench::new("same");
    let (_, genesis) = head(&shell);
    let first = b.home.clone();
    let twin = home_with_genesis(&mut shell, &b.root.join("twin"));
    settle(&mut shell);
    let marks = app::trace::ring().len() + app::trace::dropped();
    let pressed = apply(&mut shell, Action::Annotate { subject: genesis.clone(), note_md: "n".into() });
    let pressed_marks = own_marks(marks);
    let Applied::Annotated(pressed_id) = pressed else { panic!("{pressed:?}") };
    let pressed_bytes = entry_bytes(&shell, &pressed_id);
    assert_ne!(twin, first);
    super::seat_home(&first);
    let _ = apply(&mut shell, Action::OpenHome { root: first.display().to_string() });
    settle(&mut shell);
    super::pen_released(&mut shell);
    shell.door_told.clear();
    let marks = app::trace::ring().len() + app::trace::dropped();
    let h = send(&b.place(), b.ask("annotation", &[("subject", &genesis), ("note-md", "n")]).to_bytes().expect("a request in range"));
    let reply = served(&mut shell, h).expect("answered");
    let door_marks = own_marks(marks);
    let (seq, id) = head(&shell);
    assert_eq!(wrote(&Some(reply)), Some((id.clone(), seq)));
    assert_eq!(seq, 1);
    assert_eq!(entry_bytes(&shell, &id), pressed_bytes, "the same bytes, pressed or through the door");
    assert!(!pressed_marks.is_empty(), "the action dropped its marks");
    assert_eq!(door_marks, pressed_marks, "the same trace marks");
    assert!(matches!(shell.door_told.as_slice(), [Applied::Annotated(x)] if *x == id), "the window tells it as a click's: {:?}", shell.door_told);
}

#[test]
fn what_does_not_read_is_answered_and_the_door_stays_open() {
    if super::alone_in(module_path!(), "what_does_not_read_is_answered_and_the_door_stays_open") {
        return;
    }
    let (b, mut shell) = Bench::new("unread");
    let code = |r: Option<Reply>| match r {
        Some(Reply::Refused { code, .. }) => code,
        other => format!("{other:?}"),
    };
    let unread = app::fault::Known::DoorUnread.as_str();
    assert_eq!(code(served(&mut shell, send(&b.place(), b.ask("scan", &[]).to_bytes().expect("a request in range")))), unread, "a verb not done through the door");
    assert_eq!(code(served(&mut shell, send(&b.place(), b"{\"form\":\"other\"}".to_vec()))), unread, "not the door's form");
    let place = b.place();
    let over = std::thread::spawn(move || {
        use std::io::Write;
        let mut s = galeed_os::door::connect(&place).ok()?;
        s.write_all(&((galeed_glue::door::CAP + 1) as u32).to_be_bytes()).ok()?;
        galeed_glue::door::take(&mut s).ok()
    });
    assert_eq!(code(served(&mut shell, over)), unread, "over the size");
    drop(galeed_os::door::connect(&b.place()).expect("in"));
    let silent = galeed_os::door::connect(&b.place()).expect("in");
    let started = std::time::Instant::now();
    let r = served(&mut shell, send(&b.place(), b.ask("annotation", &[("note-md", "after")]).to_bytes().expect("a request in range")));
    assert!(wrote(&r).is_some(), "{r:?}");
    assert!(started.elapsed() >= app::door::REQUEST_WAIT - std::time::Duration::from_millis(500), "the one who said nothing was waited for, no longer");
    drop(silent);
}

#[test]
fn two_at_once_are_done_in_turn() {
    if super::alone_in(module_path!(), "two_at_once_are_done_in_turn") {
        return;
    }
    let (b, mut shell) = Bench::new("two");
    let one = send(&b.place(), b.ask("annotation", &[("note-md", "one")]).to_bytes().expect("a request in range"));
    let two = send(&b.place(), b.ask("annotation", &[("note-md", "two")]).to_bytes().expect("a request in range"));
    let mut seqs = Vec::new();
    for h in [one, two] {
        let r = served(&mut shell, h);
        match wrote(&r) {
            Some((_, seq)) => seqs.push(seq),
            None => panic!("{r:?}"),
        }
    }
    seqs.sort();
    assert_eq!(seqs, vec![1, 2]);
}

#[test]
fn a_request_waiting_when_the_desktop_locks_is_told_it_closed() {
    if super::alone_in(module_path!(), "a_request_waiting_when_the_desktop_locks_is_told_it_closed") {
        return;
    }
    let (b, mut shell) = Bench::new("lockwait");
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    shell.door_waker = Some(std::sync::Arc::new(move || {
        let _ = tx.lock().map(|t| t.send(()));
    }));
    let _ = apply(&mut shell, Action::Lock);
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    shell.drain();
    let before = head(&shell);
    let h = send(&b.place(), b.ask("annotation", &[("note-md", "late")]).to_bytes().expect("a request in range"));
    rx.recv_timeout(std::time::Duration::from_secs(30)).expect("the frame was woken when the request came");
    let _ = apply(&mut shell, Action::Lock);
    let r = h.join().ok().flatten().and_then(|x| Reply::of_bytes(&x));
    assert_eq!(r, Some(Reply::Closed));
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    assert_eq!(head(&shell), before, "nothing of it was written");
}

fn in_hand(shell: &mut Shell, verb: &str, args: &[(&str, &str)], doing: impl FnOnce(std::sync::mpsc::Sender<Reply>) -> app::door::Doing) -> std::sync::mpsc::Receiver<Reply> {
    let (tx, rx) = std::sync::mpsc::channel();
    shell.door_asked = Some((verb.into(), args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()));
    shell.door_doing = Some(doing(tx));
    rx
}

fn unsure(r: Option<Reply>, verb: &str, look: &str) -> bool {
    matches!(r, Some(Reply::Refused { code, tail, network: true, next: Some((zh, en)), .. }) if code == app::fault::Known::OutcomeLost.as_str() && tail == verb && zh.contains(look) && en.contains(look))
}

#[test]
fn a_command_begun_when_the_desktop_locks_is_told_it_may_have_gone_out_and_one_not_begun_that_it_closed() {
    if super::alone_in(module_path!(), "a_command_begun_when_the_desktop_locks_is_told_it_may_have_gone_out_and_one_not_begun_that_it_closed") {
        return;
    }
    use app::door::Doing;
    let (b, mut shell) = Bench::new("cut");
    let unlock = |shell: &mut Shell| {
        answers!(app::action::apply_settled(shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
        shell.drain();
        assert!(shell.door.is_some());
    };
    let sent = in_hand(&mut shell, "anchor", &[], |answer| Doing::Send { answer, serial: 9_001, held: Vec::new() });
    let _ = apply(&mut shell, Action::Lock);
    assert!(unsure(sent.try_recv().ok(), "anchor", "anchor-resume"), "victim: a program told the desktop had closed, which sends the same thing a second time");
    unlock(&mut shell);
    let measured = in_hand(&mut shell, "anchor", &[], |answer| Doing::Estimate { answer, count: 1, serial: 9_002 });
    let _ = apply(&mut shell, Action::Lock);
    assert_eq!(measured.try_recv().ok(), Some(Reply::Closed), "still being estimated: nothing had gone out");
    unlock(&mut shell);
    for (verb, args, reads) in [("tail-check", vec![], true), ("audit", vec![], true), ("audit", vec![("input-out", "d")], false), ("a-verb-added-later", vec![], false)] {
        let rx = in_hand(&mut shell, verb, &args, |answer| Doing::Desk { answer, id: 9_003 });
        let _ = apply(&mut shell, Action::Lock);
        let r = rx.try_recv().ok();
        match reads {
            true => assert_eq!(r, Some(Reply::Closed), "{verb}: a reading cut off changed nothing"),
            false => assert!(unsure(r.clone(), verb, ""), "{verb} {args:?}: not known to be a reading, so not said to be undone: {r:?}"),
        }
        unlock(&mut shell);
    }
    let quit = in_hand(&mut shell, "chain-bridge", &[], |answer| Doing::Desk { answer, id: 9_004 });
    apply(&mut shell, Action::Quit);
    assert!(unsure(quit.try_recv().ok(), "chain-bridge", "chain-bridge-list"), "quitting waits for nothing either");
    drop(b);
}

#[test]
fn a_command_begun_when_another_home_opens_is_answered_before_the_door_shuts() {
    if super::alone_in(module_path!(), "a_command_begun_when_another_home_opens_is_answered_before_the_door_shuts") {
        return;
    }
    use app::door::Doing;
    let (b, mut shell) = Bench::new("moved");
    let first = b.place();
    let rx = in_hand(&mut shell, "anchor", &[], |answer| Doing::Send { answer, serial: 9_005, held: Vec::new() });
    let _ = home_with_genesis(&mut shell, &b.root.join("h2"));
    shell.drain();
    assert!(rx.try_recv().is_err() && galeed_os::door::connect(&first).is_ok(), "the vault is open and the send goes on: the door waits for it");
    shell.door_turn(&[app::task::Outcome { kind: app::task::Kind::Anchor, serial: 9_005, result: Ok(app::task::Done::Submitted { tx: "0xgone".into(), chain: 31337, url: app::chainx::NodeAddr::new("http://127.0.0.1:1"), ids: Vec::new(), gas: None, queue: Default::default(), held: Vec::new() }), epoch: 0, stale: true, earlier: true, nodes: 0, renoded: false, cut_short: false, seen: None, part: false }]);
    assert_eq!(rx.try_recv().ok(), Some(Reply::NotYet { tx: "0xgone".into(), waited: 0 }), "with what became of it");
    assert_eq!(galeed_os::door::connect(&first).err().map(|e| e.kind()), Some(std::io::ErrorKind::NotFound), "then the first home's door is shut");
}

#[test]
fn anchor_goes_the_way_the_setting_says() {
    if super::alone_in(module_path!(), "anchor_goes_the_way_the_setting_says") {
        return;
    }
    let (b, mut shell) = Bench::new("anchor");
    let code = |r: Option<Reply>| match r {
        Some(Reply::Refused { code, .. }) => code,
        other => format!("{other:?}"),
    };
    let empty = b.root.join("empty");
    let _ = apply(&mut shell, Action::OpenHome { root: empty.display().to_string() });
    settle(&mut shell);
    let empty_place = galeed_glue::door::place(&b.machine, &std::fs::canonicalize(&empty).expect("empty"));
    let empty_ask = Request { verb: "anchor".into(), home: empty.display().to_string(), args: Vec::new() };
    assert_eq!(shell.queue.sendable(), 0);
    assert_eq!(code(served(&mut shell, send(&empty_place, empty_ask.to_bytes().expect("a request in range")))), app::fault::Known::QueueEmpty.as_str(), "nothing queued");
    let _ = apply(&mut shell, Action::OpenHome { root: b.home.display().to_string() });
    settle(&mut shell);
    super::pen_released(&mut shell);
    let before = shell.queue.sendable();
    let Some((entry_id, _)) = wrote(&served(&mut shell, send(&b.place(), b.ask("annotation", &[("note-md", "w")]).to_bytes().expect("a request in range")))) else {
        panic!("the annotation is written through the door")
    };
    let _ = apply(&mut shell, Action::QueueEntry { id: entry_id });
    settle(&mut shell);
    let queued = shell.queue.sendable();
    assert_eq!(queued, before + 1, "the record is queued as a click's is");
    answers!(apply(&mut shell, Action::SetCliAnchor { to: app::machine::CliAnchor::Queue }), Applied::CliAnchorSet(app::machine::CliAnchor::Queue));
    assert_eq!(app::machine::read().expect("reads").cli_anchor, app::machine::CliAnchor::Queue, "written to the machine settings");
    let q_before = shell.queue.clone();
    shell.door_told.clear();
    assert_eq!(served(&mut shell, send(&b.place(), b.ask("anchor", &[]).to_bytes().expect("a request in range"))), Some(Reply::Queued { count: queued as u64 }));
    assert_eq!(shell.queue, q_before, "nothing sent, the queue as it was");
    assert!(matches!(shell.door_told.as_slice(), [Applied::SendAsked { count }] if *count == queued), "the request is told: {:?}", shell.door_told);
    let (_, less) = app::queue::amend(&app::home::Home::bare(b.home.clone()), |q| {
        q.items.pop();
    }).expect("one row fewer");
    shell.queue = less;
    assert!(shell.queue_uncovered_now(), "an entry of the ledger the queue does not hold");
    assert_eq!(served(&mut shell, send(&b.place(), b.ask("anchor", &[]).to_bytes().expect("a request in range"))), Some(Reply::Queued { count: queued as u64 - 1 }), "no node to ask what is owed: the count in hand");
    shell.queue = app::queue::amend(&app::home::Home::bare(b.home.clone()), |q| q.items = q_before.items.clone()).expect("as it was").1;
    answers!(apply(&mut shell, Action::SetCliAnchor { to: app::machine::CliAnchor::Send }), Applied::CliAnchorSet(_));
    let r = served(&mut shell, send(&b.place(), b.ask("anchor", &[]).to_bytes().expect("a request in range")));
    assert_eq!(code(r), app::fault::Known::NoChainId.as_str(), "sent the send key's way: the estimate first, refused by its name");
}

#[cfg(unix)]
#[test]
fn a_door_shut_because_another_machine_writes_says_so() {
    if super::alone_in(module_path!(), "a_door_shut_because_another_machine_writes_says_so") {
        return;
    }
    let (b, mut shell) = Bench::new("other");
    let home = app::home::Home::bare(b.home.clone());
    shell.drain();
    assert!(shell.door.is_some() && shell.door_why().is_none(), "this machine writes: the door is open");
    shell.lock = None;
    std::fs::write(app::lock::mark_path(&home), format!("{}\n", app::pen::RESTORED_ELSEWHERE)).expect("a mark of no machine");
    shell.lock = Some(app::lock::take(&home).expect("a lock"));
    shell.drain();
    assert!(shell.door.is_none(), "read only: the door is shut");
    assert_eq!(shell.door_why(), Some(app::door::DoorWhy::ReadOnly), "victim: a judge whose data came from a whole-machine backup, whose switch shows on while every command is refused");
}

#[cfg(unix)]
#[test]
fn a_door_that_cannot_open_is_kept_by_name() {
    if super::alone_in(module_path!(), "a_door_that_cannot_open_is_kept_by_name") {
        return;
    }
    let (b, mut shell) = Bench::new("taken");
    let _ = apply(&mut shell, Action::Lock);
    std::fs::write(b.place(), b"not a door").expect("taken");
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    for _ in 0..5 {
        shell.drain();
    }
    let kept = shell.door_shut.as_ref().map(|(h, f)| (std::fs::canonicalize(h).unwrap_or_else(|_| h.clone()), f.which()));
    assert_eq!(kept, Some((b.home.clone(), Some(app::fault::Known::DoorShut))), "kept by name as the shell's reading");
    assert!(shell.faults.iter().all(|f| f.which() != Some(app::fault::Known::DoorShut)), "never among the troubles: nobody pressed anything");
    assert!(shell.door.is_none());
    assert!(matches!(shell.door_why(), Some(app::door::DoorWhy::Refused(_))), "{:?}", shell.door_why());
    assert_eq!(std::fs::read(b.place()).expect("kept"), b"not a door", "what was there is left as it is");
    std::fs::remove_file(b.place()).expect("freed");
    shell.drain();
    assert!(shell.door.is_some() && shell.door_shut.is_none());
    assert_eq!(shell.door_why(), None, "open: nothing to say");
    let _ = apply(&mut shell, Action::Lock);
    std::fs::write(b.place(), b"not a door").expect("taken");
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    let _ = apply(&mut shell, Action::SetCliDesktop { on: false });
    shell.drain();
    assert_eq!(shell.door_why(), None, "not wanted: nothing to say");
    std::fs::remove_file(b.place()).expect("freed");
}

#[test]
fn each_flag_of_the_door_table_reaches_its_action() {
    if super::alone_in(module_path!(), "each_flag_of_the_door_table_reaches_its_action") {
        return;
    }
    let (_b, shell) = Bench::new("table");
    for (verb, flags) in app::door::verbs() {
        let value = |f: &str| format!("v-{f}-1");
        let args: Vec<(String, String)> = flags.iter().map(|f| (f.to_string(), value(f))).collect();
        let q = Request { verb: verb.to_string(), home: String::new(), args };
        let act = match app::door::turn_of(&shell, &q).unwrap_or_else(|f| panic!("{verb}: {f:?}")) {
            app::door::Turn::Act(a) => a,
            app::door::Turn::Send { count } => Action::SendBatch { count },
            app::door::Turn::Await => Action::SendAsked { count: 0 },
            app::door::Turn::Follow => Action::SendBatch { count: 0 },
        };
        assert_eq!(act.verb(), Some(verb), "{verb} becomes the action whose verb it is");
        let said = format!("{act:?}");
        for f in &flags {
            assert!(said.contains(&value(f)), "{verb} --{f} reaches the action: {said}");
        }
    }
}

#[test]
fn a_window_not_shown_answers_the_door_and_still_locks() {
    if super::alone_in(module_path!(), "a_window_not_shown_answers_the_door_and_still_locks") {
        return;
    }
    let (b, mut shell) = Bench::new("unseen");
    settle(&mut shell);
    shell.machine.auto_lock = true;
    shell.machine.auto_lock_secs = 900;
    let ctx = galeed_ui::egui::Context::default();
    let mut w = app::window::UnseenProbe::new(shell);
    let ask = |w: &mut app::window::UnseenProbe, q: Request| -> Option<Reply> {
        let h = send(&b.place(), q.to_bytes().expect("a request in range"));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !h.is_finished() && std::time::Instant::now() < until {
            w.pass(&ctx, 0.001);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        h.join().ok().flatten().and_then(|b| Reply::of_bytes(&b))
    };
    let written = ask(&mut w, b.ask("annotation", &[("note-md", "a note")]));
    let (seq, id) = head(w.shell());
    assert_eq!(wrote(&written), Some((id, seq)), "a write through the door, the window not shown");
    assert!(w.shell().unlocked());
    w.pass(&ctx, 901.0);
    assert!(!w.shell().unlocked(), "the idle lock falls due in a pass the window does not draw");
}

#[test]
fn the_door_does_not_hold_off_idle_locking() {
    let window = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window/mod.rs")).expect("window");
    let moves: Vec<&str> = window.lines().filter(|l| l.contains("last_input =")).collect();
    assert_eq!(moves.len(), 1, "{moves:?}");
    let at = window.find(moves[0]).expect("there");
    let before = &window[window[..at].rfind('\n').map(|i| window[..i].rfind('\n').unwrap_or(0)).unwrap_or(0)..at];
    assert!(before.contains("i.events.is_empty()"), "moved only by input events: {before}");
    for f in ["src/door.rs", "src/shell.rs"] {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).expect("source");
        assert!(!text.contains("last_input"), "{f} never moves the idle moment");
    }
}

#[cfg(unix)]
#[test]
fn the_command_line_switch_reads_and_refuses_through_the_action_layer() {
    if super::alone_in(module_path!(), "the_command_line_switch_reads_and_refuses_through_the_action_layer") {
        return;
    }
    let (b, mut shell) = Bench::new("clipath");
    let dir = b.root.join("bin");
    // SAFETY: this test runs alone in its own process.
    unsafe { std::env::set_var(galeed_os::cli_path::ENV_DIR, &dir) };
    let beside = app::action::cli_beside().expect("beside this program");
    assert!(!beside.is_file(), "a test binary has no command line beside it");
    answers!(apply(&mut shell, Action::ReadCliPath), Applied::CliPathRead(galeed_os::cli_path::State::Unsupported(_)));
    assert!(matches!(shell.cli_path, Some(galeed_os::cli_path::State::Unsupported(_))), "the row reads the shell's reading");
    let first = apply(&mut shell, Action::SetCliPath { on: true });
    assert_eq!(first, Applied::Started(app::task::Kind::CliPath));
    let mut said = None;
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while said.is_none() && std::time::Instant::now() < until {
        said = shell.drain().into_iter().find(|o| o.kind == app::task::Kind::CliPath).map(|o| o.result.err().and_then(|f| f.which()));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(said, Some(Some(app::fault::Known::CliPathUnsupported)));
    assert!(!dir.exists(), "nothing made where the switch writes");
    unsafe { std::env::remove_var(galeed_os::cli_path::ENV_DIR) };
}

#[test]
fn a_shell_let_go_of_closes_its_door() {
    if super::alone_in(module_path!(), "a_shell_let_go_of_closes_its_door") {
        return;
    }
    let (b, shell) = Bench::new("dropped");
    assert!(shell.door.is_some());
    drop(shell);
    assert_eq!(galeed_os::door::connect(&b.place()).err().map(|e| e.kind()), Some(std::io::ErrorKind::NotFound), "let go: no door");
    let mut next = boot();
    let _ = apply(&mut next, Action::OpenHome { root: b.home.display().to_string() });
    next.drain();
    super::pen_released(&mut next);
    assert!(next.door.is_some(), "the next shell opens its own");
    let r = served(&mut next, send(&b.place(), b.ask("annotation", &[("note-md", "after")]).to_bytes().expect("a request in range")));
    assert!(wrote(&r).is_some(), "{r:?}");
}

#[test]
fn an_anchor_through_the_door_asks_each_node_what_the_command_line_asks() {
    use super::send_gates::{chain, first_param, hash_of, node, Reply as Says, PLENTY};
    if super::alone_in(module_path!(), "an_anchor_through_the_door_asks_each_node_what_the_command_line_asks") {
        return;
    }
    let (b, mut shell) = Bench::new("two-roads");
    let sent: std::sync::Arc<std::sync::Mutex<Option<String>>> = std::sync::Arc::default();
    let answering = |sent: std::sync::Arc<std::sync::Mutex<Option<String>>>| {
        move |m: &str, body: &str| match m {
            "eth_sendRawTransaction" => {
                let h = hash_of(&first_param(body));
                *sent.lock().expect("sent") = Some(h.clone());
                Says::Result(format!("\"{h}\""))
            }
            "eth_getTransactionReceipt" => match sent.lock().expect("sent").clone() {
                Some(h) => Says::Result(format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"logs\":[],\"status\":\"0x1\",\"transactionHash\":\"{h}\"}}", "aa".repeat(32))),
                None => Says::Result("null".into()),
            },
            _ => chain(m, body, PLENTY),
        }
    };
    let (one, two) = (node(answering(sent.clone())), node(answering(sent.clone())));
    assert!(wrote(&served(&mut shell, send(&b.place(), b.ask("annotation", &[("note-md", "w")]).to_bytes().expect("a request in range")))).is_some());
    settle(&mut shell);
    super::write_on(&mut shell.settings, 31337, Some(app::key::Address([0x11; 20])));
    shell.send_backoff = Vec::new();
    shell.receipt_backoff = Vec::new();
    shell.endpoints = [&one, &two].iter().map(|n| app::chainx::Endpoint::at(31337, n.url.clone())).collect();
    answers!(apply(&mut shell, Action::SetCliAnchor { to: app::machine::CliAnchor::Send }), Applied::CliAnchorSet(_));
    let r = served(&mut shell, send(&b.place(), b.ask("anchor", &[]).to_bytes().expect("a request in range")));
    assert!(matches!(r, Some(Reply::Anchored { .. })), "anchored through the door: {r:?}");
    for (n, at) in [("one", &one), ("two", &two)] {
        let asked = at.methods();
        let upto = asked.iter().position(|m| m == "eth_getTransactionCount").map(|i| i + 1).unwrap_or(asked.len());
        let count = |m: &str| asked[..upto].iter().filter(|x| *x == m).count();
        println!("SAID door anchor {n}: {:?}", &asked[..upto]);
        assert_eq!(count("eth_chainId"), 1, "{n}: the chain id, once in the action: {asked:?}");
        assert_eq!(count("eth_blockNumber"), 1, "{n}: the head, once in the action: {asked:?}");
        assert_eq!(count("eth_getLogs"), 2, "{n}: the lineage's window, once for the duplicate check and once in the gate's scanner: {asked:?}");
    }
}

#[test]
fn an_anchor_over_nodes_at_two_heads_asks_each_node_the_window_once() {
    use super::send_gates::{chain, first_param, hash_of, node, Reply as Says, PLENTY};
    if super::alone_in(module_path!(), "an_anchor_over_nodes_at_two_heads_asks_each_node_the_window_once") {
        return;
    }
    let (b, mut shell) = Bench::new("two-heads");
    let sent: std::sync::Arc<std::sync::Mutex<Option<String>>> = std::sync::Arc::default();
    let answering = |sent: std::sync::Arc<std::sync::Mutex<Option<String>>>, head: &'static str| {
        move |m: &str, body: &str| match m {
            "eth_blockNumber" => Says::Result(head.into()),
            "eth_sendRawTransaction" => {
                let h = hash_of(&first_param(body));
                *sent.lock().expect("sent") = Some(h.clone());
                Says::Result(format!("\"{h}\""))
            }
            "eth_getTransactionReceipt" => match sent.lock().expect("sent").clone() {
                Some(h) => Says::Result(format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"logs\":[],\"status\":\"0x1\",\"transactionHash\":\"{h}\"}}", "aa".repeat(32))),
                None => Says::Result("null".into()),
            },
            _ => chain(m, body, PLENTY),
        }
    };
    let (ahead, behind) = (node(answering(sent.clone(), "\"0x40\"")), node(answering(sent.clone(), "\"0x3f\"")));
    assert!(wrote(&served(&mut shell, send(&b.place(), b.ask("annotation", &[("note-md", "w")]).to_bytes().expect("a request in range")))).is_some());
    settle(&mut shell);
    super::write_on(&mut shell.settings, 31337, Some(app::key::Address([0x11; 20])));
    shell.send_backoff = Vec::new();
    shell.receipt_backoff = Vec::new();
    shell.endpoints = [&ahead, &behind].iter().map(|n| app::chainx::Endpoint::at(31337, n.url.clone())).collect();
    answers!(apply(&mut shell, Action::SetCliAnchor { to: app::machine::CliAnchor::Send }), Applied::CliAnchorSet(_));
    let r = served(&mut shell, send(&b.place(), b.ask("anchor", &[]).to_bytes().expect("a request in range")));
    assert!(matches!(r, Some(Reply::Anchored { .. })), "anchored through the door: {r:?}");
    for (n, at) in [("ahead", &ahead), ("behind", &behind)] {
        let asked = at.methods();
        let upto = asked.iter().position(|m| m == "eth_getTransactionCount").map(|i| i + 1).unwrap_or(asked.len());
        let count = |m: &str| asked[..upto].iter().filter(|x| *x == m).count();
        assert_eq!(count("eth_getLogs"), 2, "{n}: the lineage's window, once in the action and once in the gate's scanner: {asked:?}");
    }
}
