use crate::action::{Action, Applied};
use crate::fault::{Fault, Known};
use crate::shell::Shell;
use crate::task::{Done, Kind, Outcome, Spawned};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use galeed_glue::door::{Reply, Request};

pub const REQUEST_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

pub const ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

struct Row {
    make: fn(&Shell, &Request) -> Result<Action, Fault>,
}

fn one(q: &Request, f: &str) -> String {
    q.one(f).unwrap_or_default().to_string()
}

const ROWS: [Row; galeed_glue::doorverbs::HOME.len()] = [
    Row { make: |_, q| Ok(Action::Genesis { statement: one(q, "statement") }) },
    Row { make: |_, q| Ok(Action::Annotate { subject: one(q, "subject"), note_md: one(q, "note-md") }) },
    Row { make: |_, _| Ok(Action::SendBatch { count: 0 }) },
];

pub fn verbs() -> Vec<(&'static str, Vec<&'static str>)> {
    galeed_glue::doorverbs::HOME.iter().map(|(v, fl)| (*v, galeed_glue::doorverbs::names(fl))).collect()
}

pub struct Asked {
    pub req: Request,
    answer: Sender<Reply>,
}

pub struct Door {
    home: PathBuf,
    closer: galeed_os::door::Closer,
    asked: Receiver<Asked>,
    came: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    listener: Option<std::thread::JoinHandle<()>>,
    in_hand: InHand,
}

type InHand = std::sync::Arc<std::sync::Mutex<Option<Sender<Reply>>>>;

impl Drop for Door {
    fn drop(&mut self) {
        self.close(None);
    }
}

impl Door {
    fn close(&mut self, doing: Option<(Doing, Reply)>) -> usize {
        self.closer.close();
        let mut told = 0;
        if let Some((d, said)) = doing {
            let _ = d.answer().send(said);
            told += 1;
        }
        let taken = std::mem::replace(&mut self.asked, std::sync::mpsc::channel().1);
        for a in taken.try_iter() {
            let _ = a.answer.send(Reply::Closed);
            told += 1;
        }
        drop(taken);
        if let Some(tx) = self.in_hand.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(Reply::Closed);
        }
        if let Some(h) = self.listener.take() {
            let _ = h.join();
        }
        told
    }

    pub fn home(&self) -> &std::path::Path {
        &self.home
    }

    pub fn came(&self) -> usize {
        self.came.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub enum Doing {
    Estimate { answer: Sender<Reply>, count: usize, serial: u64 },
    Follow { answer: Sender<Reply>, req: Request, serial: Option<u64>, again: bool },
    Send { answer: Sender<Reply>, serial: u64, held: Vec<String> },
    Desk { answer: Sender<Reply>, id: u64 },
}

impl Doing {
    fn begun(&self) -> bool {
        !matches!(self, Doing::Follow { .. } | Doing::Estimate { .. })
    }

    fn ends_by_itself(&self) -> bool {
        self.begun()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub reads: bool,
    pub look: Option<crate::lang::Words>,
}

pub fn cut_reply(verb: &str, cut: Cut) -> Reply {
    if cut.reads {
        return Reply::Closed;
    }
    let (zh, en) = crate::lang::both(crate::lang::Key::DoorCutOff);
    let look = cut.look.unwrap_or_else(|| crate::lang::both_of(|| crate::lang::t(crate::lang::Key::DoorLookHere).to_string()));
    Reply::Refused { code: Known::OutcomeLost.as_str().to_string(), tail: verb.to_string(), network: true, zh: zh.to_string(), en: en.to_string(), own: None, landing: None, next: Some((look.zh, look.en)) }
}

pub enum Turn {
    Act(Action),
    Send { count: usize },
    Await,
    Follow,
}

pub type Waker = std::sync::Arc<dyn Fn() + Send + Sync>;

pub fn turn_of(shell: &Shell, q: &Request) -> Result<Turn, Fault> {
    if let Some(t) = crate::desk_door::turn_of(shell, q) {
        return t;
    }
    let Some(row) = galeed_glue::doorverbs::HOME.iter().position(|(v, _)| *v == q.verb).map(|i| &ROWS[i]) else {
        return Err(Fault::known(Known::DoorUnread, q.verb.clone()));
    };
    let act = (row.make)(shell, q)?;
    if let Action::SendBatch { .. } = act {
        if shell.queue.submitted().is_empty() && !shell.door_followed && shell.queue_uncovered_now() {
            return Ok(Turn::Follow);
        }
        let next = crate::onchain::batch_count_here(shell);
        let count = shell.queue.sendable();
        return Ok(match galeed_seal::machine::turn(shell.machine.cli_anchor, next) {
            galeed_seal::machine::Turn::Send => Turn::Send { count: next },
            galeed_seal::machine::Turn::Nothing => Turn::Await,
            galeed_seal::machine::Turn::Leave => Turn::Act(Action::SendAsked { count }),
        });
    }
    Ok(Turn::Act(act))
}

pub fn refused(f: &Fault) -> Reply {
    if let Some((names, tx, block)) = f.on_chain() {
        return Reply::OnChain { names: names.clone(), tx: tx.clone(), block: *block };
    }
    let tail = f.tail_in(crate::lang::Lang::En).to_string();
    if let Some(tx) = f.out() {
        return Reply::Unheard { tx: tx.to_string(), detail: tail };
    }
    let (code, network, (zh, en)) = match f.which() {
        Some(k) => {
            let (zh, en) = crate::lang::both(f.what_key().unwrap_or(k.what()));
            (k.as_str().to_string(), f.unanswered() || k == Known::OutcomeLost, (with_evidence(zh, f.tail_in(crate::lang::Lang::Zh), true), with_evidence(en, f.tail_in(crate::lang::Lang::En), false)))
        }
        None => {
            let code = galeed_cli::codes::reason_by_word(f.said()).map(|r| r.as_str().to_string()).or_else(|| f.machine().map(str::to_string)).unwrap_or_else(|| f.class().as_str().to_string());
            (code, f.unanswered(), (f.said().to_string(), f.said().to_string()))
        }
    };
    if let Some(r) = f.rule() {
        let (zh, en) = match f.which() {
            Some(k) => crate::lang::both(f.what_key().unwrap_or(k.what())),
            None => (f.said(), f.said()),
        };
        return Reply::RuleRefused { rule: r.rule, token: r.token.map(str::to_string), entry_id: r.entry_id.clone(), names: r.names.clone(), zh: zh.to_string(), en: en.to_string() };
    }
    let own = match f.owned_by() {
        Some(crate::fault::Owned::Reason(o)) => Some(*o),
        _ => None,
    };
    let tail = match (own, f.machine()) {
        (Some(galeed_glue::door::Own::ChainUnread), Some(m)) => m.to_string(),
        _ => tail,
    };
    let landing = f.landing_trouble().map(|t| t.code().to_string());
    let next = Some(crate::lang::both_of(|| f.next())).filter(|w| !w.zh.is_empty() && !w.en.is_empty()).map(|w| (w.zh, w.en));
    Reply::Refused { code, tail, network, zh, en, own, landing, next }
}

fn with_evidence(said: &str, evidence: &str, zh: bool) -> String {
    let evidence = evidence.trim();
    if evidence.is_empty() {
        return said.to_string();
    }
    match (zh, said.trim_end()) {
        (true, s) if s.ends_with('。') => format!("{s}{evidence}"),
        (true, s) => format!("{s}:{evidence}"),
        (false, s) if s.ends_with('.') => format!("{s} {evidence}"),
        (false, s) => format!("{s}: {evidence}"),
    }
}

const ACCEPT_AGAIN: std::time::Duration = std::time::Duration::from_millis(100);

fn wait_at(door: galeed_os::door::Listener, asked: Sender<Asked>, wake: Option<Waker>, came: std::sync::Arc<std::sync::atomic::AtomicUsize>, in_hand: InHand) {
    use galeed_glue::door::{put, take, Unread};
    loop {
        let mut s = match door.accept() {
            Ok(Some(s)) => s,
            Ok(None) => return,
            Err(_) => {
                std::thread::sleep(ACCEPT_AGAIN);
                continue;
            }
        };
        let _ = s.set_read_deadline(Some(REQUEST_WAIT));
        let reply = match take(&mut s) {
            Ok(bytes) => match Request::of_bytes(&bytes) {
                Some(req) => {
                    let (tx, rx) = std::sync::mpsc::channel();
                    *in_hand.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx.clone());
                    let reply = if asked.send(Asked { req, answer: tx }).is_err() {
                        Reply::Closed
                    } else {
                        came.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        if let Some(w) = &wake {
                            w();
                        }
                        rx.recv().unwrap_or(Reply::Closed)
                    };
                    *in_hand.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    reply
                }
                None => refused(&Fault::known(Known::DoorUnread, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::TailDoorNotForm).to_string()))),
            },
            Err(Unread::TooLarge(n)) => refused(&Fault::known(Known::DoorUnread, crate::lang::both_of(|| crate::lang::fill1(crate::lang::Key::TailDoorTooLarge, &n.to_string())))),
            Err(Unread::Short) | Err(Unread::Io(_)) => continue,
        };
        let bytes = match reply.to_bytes() {
            Ok(b) => b,
            Err(t) => match refused(&Fault::known(Known::DoorUnread, t.as_str().to_string())).to_bytes() {
                Ok(b) => b,
                Err(_) => continue,
            },
        };
        let _ = s.set_write_deadline(Some(ANSWER_WAIT));
        let _ = put(&mut s, &bytes);
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if let Some(mut d) = self.door.take() {
            let doing = self.door_cut();
            d.close(doing);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DoorWhy {
    ReadOnly,
    TooLong,
    Refused(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shut {
    Off,
    Locked,
    Alone,
    OtherMachine,
    NoPen,
}

impl Shell {
    fn door_shut_by(&self, unlocked: bool) -> Option<Shut> {
        use crate::lock::Mode;
        if self.door_off {
            return Some(Shut::Off);
        }
        if !unlocked {
            return Some(Shut::Locked);
        }
        if self.machine.cli_path() != crate::machine::CliPath::Desktop {
            return Some(Shut::Alone);
        }
        match self.lock.as_ref().map(crate::lock::Lock::mode) {
            Some(Mode::Writer) => None,
            Some(Mode::OtherMachine) => Some(Shut::OtherMachine),
            Some(Mode::Reader) | None => Some(Shut::NoPen),
        }
    }

    pub fn door_why(&self) -> Option<DoorWhy> {
        if self.door_shut_by(self.unlocked()) == Some(Shut::OtherMachine) {
            return Some(DoorWhy::ReadOnly);
        }
        let (home, f) = self.door_shut.as_ref()?;
        if self.door_wanted().as_ref() != Some(home) || self.door.is_some() {
            return None;
        }
        Some(if self.door_too_long { DoorWhy::TooLong } else { DoorWhy::Refused(f.tail().to_string()) })
    }

    fn door_wanted(&self) -> Option<PathBuf> {
        let unlocked = self.unlocked();
        if self.door_shut_by(unlocked).is_some() {
            return None;
        }
        self.home.as_ref().map(|h| h.root().to_path_buf())
    }

    pub fn door_sync(&mut self) {
        let want = self.door_wanted();
        let have = self.door.as_ref().map(|d| d.home.clone());
        if want == have {
            if want.is_none() {
                self.door_shut = None;
                self.door_place = None;
            }
            return;
        }
        let waits = |d: &Doing| self.unlocked() && d.ends_by_itself();
        if !self.door_off && self.door_doing.as_ref().is_some_and(waits) {
            return;
        }
        if let Some(mut d) = self.door.take() {
            let doing = self.door_cut();
            self.door_answered += d.close(doing);
            self.tasks.carry(None);
        }
        let Some(home) = want else {
            self.door_shut = None;
            self.door_place = None;
            return;
        };
        match self.door_open(&home) {
            Ok(d) => {
                self.door = Some(d);
                self.door_shut = None;
            }
            Err((f, long)) => {
                self.door_shut = Some((home, f));
                self.door_too_long = long;
            }
        }
    }

    fn door_cut(&mut self) -> Option<(Doing, Reply)> {
        let doing = self.door_doing.take()?;
        let said = if doing.begun() { self.door_unsure() } else { Reply::Closed };
        Some((doing, said))
    }

    fn door_unsure(&self) -> Reply {
        let (verb, args) = self.door_asked.as_ref().map(|(v, a)| (v.as_str(), a.as_slice())).unwrap_or_default();
        cut_reply(verb, crate::own::door_cut(verb, args))
    }

    fn door_place_for(&mut self, home: &std::path::Path) -> Result<std::path::PathBuf, Fault> {
        if let Some((h, place)) = &self.door_place {
            if h == home {
                return Ok(place.clone());
            }
        }
        let machine = crate::home::machine_dir()?;
        let place = galeed_glue::door::place(&machine, home);
        self.door_place = Some((home.to_path_buf(), place.clone()));
        Ok(place)
    }

    fn door_open(&mut self, home: &std::path::Path) -> Result<Door, (Fault, bool)> {
        let place = self.door_place_for(home).map_err(|f| (f, false))?;
        let (listener, closer) = galeed_os::door::listen(&place).map_err(|e| (Fault::known(Known::DoorShut, e.to_string()), galeed_os::door::too_long(&place)))?;
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.door_waker.clone();
        let came = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = came.clone();
        let in_hand: InHand = std::sync::Arc::new(std::sync::Mutex::new(None));
        let held = in_hand.clone();
        let listener = match crate::task::start_named("door", move || wait_at(listener, tx, wake, counted, held)) {
            Ok(h) => h,
            Err(e) => {
                closer.close();
                return Err((Fault::known(Known::DoorShut, e.to_string()), false));
            }
        };
        Ok(Door { home: home.to_path_buf(), closer, asked: rx, came, listener: Some(listener), in_hand })
    }

    pub fn door_turn(&mut self, landed: &[Outcome]) {
        if let Some(doing) = self.door_doing.take() {
            self.door_doing = self.door_step(doing, landed);
        }
        self.door_sync();
        while self.door_doing.is_none() {
            self.tasks.carry(None);
            let Some(a) = self.door.as_ref().and_then(|d| d.asked.try_recv().ok()) else { return };
            self.door_do(a);
        }
    }

    fn door_do(&mut self, a: Asked) {
        let Asked { req, answer } = a;
        self.door_asked = Some((req.verb.clone(), req.args.clone()));
        let turn = match turn_of(self, &req) {
            Ok(t) => t,
            Err(f) => {
                self.door_send(&answer, refused(&f));
                return;
            }
        };
        match turn {
            Turn::Send { count } => {
                self.tasks.carry(Some(galeed_chain::action::fresh(crate::task::Kind::keeper())));
                let got = crate::action::apply(self, Action::EstimateGas { count });
                match (got, self.tasks.serial_of(Kind::Gas)) {
                    (Applied::Started(Kind::Gas), Some(serial)) => self.door_doing = Some(Doing::Estimate { answer, count, serial }),
                    (other, _) => self.door_answer(answer, other),
                }
            }
            Turn::Follow if self.audit_in_step() => {
                self.catch_up_from_report();
                self.door_followed = true;
                self.door_do(Asked { req, answer });
                self.door_followed = false;
            }
            Turn::Follow => {
                let started = crate::action::apply(self, Action::Audit);
                match (started, self.tasks.serial_of(Kind::Audit)) {
                    (Applied::Started(Kind::Audit) | Applied::Refused(Kind::Audit), Some(serial)) => self.door_doing = Some(Doing::Follow { answer, req, serial: Some(serial), again: false }),
                    _ => {
                        self.door_followed = true;
                        self.door_do(Asked { req, answer });
                        self.door_followed = false;
                    }
                }
            }
            Turn::Await => {
                if let (true, Some(serial)) = (self.tasks.in_flight(Kind::Anchor), self.tasks.serial_of(Kind::Anchor)) {
                    self.door_doing = Some(Doing::Send { answer, serial, held: Vec::new() });
                    return;
                }
                match (crate::action::await_out(self), self.tasks.serial_of(Kind::Anchor)) {
                    (Ok(Spawned::Started), Some(serial)) => self.door_doing = Some(Doing::Send { answer, serial, held: Vec::new() }),
                    (Ok(_), _) => self.door_send(&answer, refused(&Fault::known(Known::InFlight, Kind::Anchor.as_str().to_string()))),
                    (Err(f), _) => self.door_send(&answer, refused(&f)),
                }
            }
            Turn::Act(act) => {
                if crate::action::pin_wanted(&act).is_some() {
                    self.door_send(&answer, Reply::OnDesktop);
                    return;
                }
                let got = crate::action::apply(self, act);
                let got = crate::desk_door::later(self, got);
                if let Applied::DeskLater(id) = got {
                    self.door_doing = Some(Doing::Desk { answer, id });
                    return;
                }
                self.door_answer(answer, got);
            }
        }
    }

    fn door_send(&mut self, answer: &Sender<Reply>, r: Reply) {
        self.door_answered += 1;
        let _ = answer.send(r);
    }

    fn door_answer(&mut self, answer: Sender<Reply>, got: Applied) {
        let reply = self.door_reply(&got);
        if !matches!(got, Applied::Trouble(_)) {
            self.door_told.push(got);
        }
        self.door_send(&answer, reply);
    }

    pub(crate) fn door_reply(&self, got: &Applied) -> Reply {
        match got {
            Applied::Genesised { id, .. } => self.door_wrote(id, true),
            Applied::Annotated(id) => self.door_wrote(id, false),
            Applied::SendAsked { count } => Reply::Queued { count: *count as u64 },
            Applied::Desk(r) => r.clone(),
            Applied::Trouble(f) => refused(f),
            Applied::Refused(k) => refused(&Fault::known(Known::InFlight, k.as_str().to_string())),
            other => refused(&Fault::known(Known::OutcomeLost, format!("{other:?}"))),
        }
    }

    fn door_wrote(&self, id: &str, genesis: bool) -> Reply {
        let Some(home) = self.home.as_ref() else {
            return refused(&Fault::known(Known::NoHome, String::new()));
        };
        let written = || -> Result<Option<(Vec<u8>, String, String)>, Fault> {
            let items = home.ledger()?.survey()?.items;
            let root = galeed_cli::ledger::root_of(&items).unwrap_or_default();
            Ok(items.into_iter().find_map(|b| galeed::entry::check(&b).ok().filter(|e| galeed::hexform::encode(&e.id).eq_ignore_ascii_case(id)).map(|e| (b, e.entry_type, root.clone()))))
        };
        match crate::ledgerx::head(home) {
            Ok(Some((seq, head))) if head.eq_ignore_ascii_case(id) => match written() {
                Ok(Some((bytes, entry_type, root))) => {
                    let body = galeed_cli::v1::wrote(galeed_cli::names::A_WRITTEN, &galeed::hexform::encode(&bytes), id, &entry_type, &root, seq);
                    Reply::Answer { body: if genesis { crate::desk_door::genesised(self, body) } else { body } }
                }
                Ok(None) => refused(&Fault::known(Known::OutcomeLost, id.to_string())),
                Err(f) => refused(&f),
            },
            Ok(_) => refused(&Fault::known(Known::OutcomeLost, id.to_string())),
            Err(f) => refused(&f),
        }
    }

    fn door_step(&mut self, doing: Doing, landed: &[Outcome]) -> Option<Doing> {
        let mine = |serial: u64| landed.iter().find(|o| o.serial == serial);
        let unexpected = |k: Kind| refused(&Fault::known(Known::OutcomeLost, k.as_str().to_string()));
        match doing {
            Doing::Desk { answer, id } => match crate::desk_door::landed(self, id, landed) {
                Some(r) => {
                    self.door_send(&answer, r);
                    None
                }
                None => Some(Doing::Desk { answer, id }),
            },
            Doing::Follow { answer, req, serial: Some(serial), again } => {
                let Some(o) = mine(serial) else { return Some(Doing::Follow { answer, req, serial: Some(serial), again }) };
                if o.result.is_ok() && self.catch_up_from_report() {
                    return Some(Doing::Follow { answer, req, serial: None, again });
                }
                if o.result.is_ok() && !again && !self.audit_in_step() {
                    if let (Applied::Started(Kind::Audit), Some(next)) = (crate::action::apply(self, Action::Audit), self.tasks.serial_of(Kind::Audit)) {
                        return Some(Doing::Follow { answer, req, serial: Some(next), again: true });
                    }
                }
                self.door_followed = true;
                self.door_do(Asked { req, answer });
                self.door_followed = false;
                self.door_doing.take()
            }
            Doing::Follow { answer, req, serial: None, again } => {
                if self.catching_up() {
                    return Some(Doing::Follow { answer, req, serial: None, again });
                }
                self.door_followed = true;
                self.door_do(Asked { req, answer });
                self.door_followed = false;
                self.door_doing.take()
            }
            Doing::Estimate { answer, count, serial } => {
                if mine(serial).is_none() {
                    return Some(Doing::Estimate { answer, count, serial });
                }
                match self.said.remove(&Kind::Gas) {
                    Some(Applied::Gas { .. }) => match (crate::action::apply(self, Action::SendBatch { count }), self.tasks.serial_of(Kind::Anchor)) {
                        (Applied::Started(Kind::Anchor), Some(serial)) => return Some(Doing::Send { answer, serial, held: Vec::new() }),
                        (other, _) => self.door_answer(answer, other),
                    },
                    Some(other) => self.door_answer(answer, other),
                    None => self.door_send(&answer, Reply::Closed),
                }
                None
            }
            Doing::Send { answer, serial, mut held } => {
                let Some(o) = mine(serial) else { return Some(Doing::Send { answer, serial, held }) };
                match &o.result {
                    Ok(Done::Submitted { held: gone, .. }) => held.extend(gone.iter().cloned()),
                    Err(f) => held.extend(f.gone().iter().cloned()),
                    _ => {}
                }
                let reply = match &o.result {
                    Ok(Done::Submitted { tx, .. }) => match self.tasks.serial_of(Kind::Anchor) {
                        Some(next) if next != serial => return Some(Doing::Send { answer, serial: next, held }),
                        _ => Reply::NotYet { tx: tx.clone(), waited: 0 },
                    },
                    Ok(Done::Anchored { tx, state, voided, waited, .. }) => match crate::action::receipt_of(state) {
                        _ if *voided => Reply::Voided { tx: tx.clone() },
                        Some((1, block)) => Reply::Anchored { tx: tx.clone(), block },
                        Some((status, _)) => Reply::Reverted { tx: tx.clone(), status },
                        None if crate::action::receipt_unheard(state) => Reply::Unheard { tx: tx.clone(), detail: state.clone() },
                        None => Reply::NotYet { tx: tx.clone(), waited: *waited },
                    },
                    Ok(_) => unexpected(Kind::Anchor),
                    Err(f) => refused(f),
                };
                let reply = self.with_left(reply, held, o.result.as_ref().err());
                self.door_send(&answer, reply);
                None
            }
        }
    }

    fn with_left(&self, reply: Reply, held: Vec<String>, failed: Option<&Fault>) -> Reply {
        use crate::queue::Kept as _;
        let queue = self.home.as_ref().filter(|_| failed.is_some()).and_then(|h| crate::queue::Queue::read(h).ok()).unwrap_or_default();
        let (held, owed) = galeed_cli::sealedsend::left_and_owed(held, failed.map(|f| (f.on_chain().map(|_| f.held_by_all()), &queue)));
        match held.is_empty() && owed.is_empty() {
            true => reply,
            false => Reply::Beside { reply: Box::new(reply), held, owed },
        }
    }
}

impl Doing {
    fn answer(&self) -> &Sender<Reply> {
        match self {
            Doing::Estimate { answer, .. } | Doing::Send { answer, .. } | Doing::Follow { answer, .. } | Doing::Desk { answer, .. } => answer,
        }
    }
}

#[cfg(test)]
mod own_reasons {
    use super::*;
    use crate::fault::Owned;
    use galeed_glue::door::Own;

    #[test]
    fn every_desktop_code_has_one_row_in_the_door_table() {
        let mut want: Vec<&str> = Known::ALL.iter().map(|k| k.as_str()).collect();
        let mut got: Vec<&str> = galeed_glue::door::DESK.iter().map(|(c, _, _)| *c).collect();
        want.sort_unstable();
        got.sort_unstable();
        let n = got.len();
        got.dedup();
        assert_eq!(n, got.len(), "a code twice in the table");
        assert_eq!(got, want, "the table is the desktop's closed table of codes");
        for k in Known::ALL {
            match refused(&Fault::known(k, "t")) {
                Reply::Refused { code, .. } => assert!(galeed_glue::door::desk_reason(&code).is_some(), "{k:?}"),
                _ => {}
            }
        }
    }

    #[test]
    fn what_refused_goes_through_the_door_by_the_command_lines_own_reason() {
        let own = |f: &Fault| match refused(f) {
            Reply::Refused { own, .. } => own,
            other => panic!("a refusal: {other:?}"),
        };
        let unreached = Fault::known(Known::Unreachable, "node").owned(Owned::Reason(Own::SendRefused));
        assert!(matches!(refused(&unreached), Reply::Refused { network: true, own: Some(Own::SendRefused), .. }));
        for (k, o) in [(Known::LedgerNotFetched, Some(Own::ReadOnly)), (Known::NewerElsewhere, Some(Own::ReadOnly)), (Known::Broken, Some(Own::ReadOnly)), (Known::HandedOff, Some(Own::HandedOff)), (Known::Unreachable, Some(Own::ChainUnread)), (Known::Disagree, Some(Own::ChainUnread)), (Known::NoChainId, Some(Own::ChainUnread)), (Known::NoRegistry, Some(Own::ChainUnread)), (Known::ReadOnly, None)] {
            assert_eq!(own(&Fault::known(k, "t").gate_owned()), o, "{k:?}");
        }
        match refused(&Fault::from(crate::chainx::disagree_trouble("2 differ")).gate_owned()) {
            Reply::Refused { code, tail, own: Some(Own::ChainUnread), .. } => assert_eq!((code.as_str(), tail.as_str()), ("DISAGREE", "2 differ")),
            other => panic!("the chain not read: {other:?}"),
        }
        assert_eq!(own(&Fault::known(Known::HandedOver, "0x1")), None, "another cause: the desktop's own");
    }
}

#[cfg(test)]
mod rows {
    use super::*;

    #[test]
    fn each_row_of_the_door_makes_the_verb_the_one_table_names_there() {
        let (_turn, _machine) = crate::desk_port::bench::empty();
        let shell = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        let empty = Request { verb: String::new(), home: String::new(), args: Vec::new() };
        let made: Vec<&str> = ROWS.iter().map(|r| (r.make)(&shell, &empty).ok().and_then(|a| a.verb()).unwrap_or_default()).collect();
        let named: Vec<&str> = galeed_glue::doorverbs::HOME.iter().map(|(v, _)| *v).collect();
        assert_eq!(made, named);
    }
}
