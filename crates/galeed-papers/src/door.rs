use galeed::audit::{Input, LABEL_BROKEN_CHAIN, LABEL_COMPLETE};
use galeed::hexform;
use galeed::json::{self, Value};

use crate::current::Current;
use crate::doc::{self, Kind};
use crate::token::Reject;
use crate::view::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pass,
    Fail,
    Unknown,
    Skipped,
}

impl State {
    pub const fn name(self) -> &'static str {
        match self {
            State::Pass => "PASS",
            State::Fail => "FAIL",
            State::Unknown => "UNKNOWN",
            State::Skipped => "SKIPPED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    BadNote(Reject),
    NoNote,
    BadPass(Reject),
    NoPass,
    PassNoteMismatch,
    VerifierUnresolved,
    PassVerifierMismatch,
    NoClock,
    NotYet,
    PassExpired,
    NoteExpired,
    NoLedger,
    LedgerInvalid,
    NotInLineage,
    BrokenLedger,
    LedgerUnread,
    NotDispatched,
    DispatchDisputed,
    NoBench,
    BenchUnresolved,
    NotOnBench,
}

impl Tok {
    pub const fn name(self) -> &'static str {
        match self {
            Tok::BadNote(_) => "BAD_NOTE",
            Tok::NoNote => "NO_NOTE",
            Tok::BadPass(_) => "BAD_PASS",
            Tok::NoPass => "NO_PASS",
            Tok::PassNoteMismatch => "PASS_NOTE_MISMATCH",
            Tok::VerifierUnresolved => "VERIFIER_UNRESOLVED",
            Tok::PassVerifierMismatch => "PASS_VERIFIER_MISMATCH",
            Tok::NoClock => "NO_CLOCK",
            Tok::NotYet => "NOT_YET",
            Tok::PassExpired => "PASS_EXPIRED",
            Tok::NoteExpired => "NOTE_EXPIRED",
            Tok::NoLedger => "NO_LEDGER",
            Tok::LedgerInvalid => "LEDGER_INVALID",
            Tok::NotInLineage => "NOT_IN_LINEAGE",
            Tok::BrokenLedger => "BROKEN_LEDGER",
            Tok::LedgerUnread => "LEDGER_UNREAD",
            Tok::NotDispatched => "NOT_DISPATCHED",
            Tok::DispatchDisputed => "DISPATCH_DISPUTED",
            Tok::NoBench => "NO_BENCH",
            Tok::BenchUnresolved => "BENCH_UNRESOLVED",
            Tok::NotOnBench => "NOT_ON_BENCH",
        }
    }
    const fn carried(self) -> Option<Reject> {
        match self {
            Tok::BadNote(r) | Tok::BadPass(r) => Some(r),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Answer(State, Option<Tok>);

impl Answer {
    const fn pass() -> Answer {
        Answer(State::Pass, None)
    }
    const fn at(state: State, t: Tok) -> Answer {
        Answer(state, Some(t))
    }
    pub const fn state(&self) -> State {
        self.0
    }
}

pub enum Bench {
    Absent,
    Unresolved,
    Resolved(Vec<String>),
}

impl Bench {
    pub fn read(b: &[u8]) -> Option<Bench> {
        let Value::Arr(a) = json::read_open(b)? else { return None };
        let list: Vec<String> = a.iter().map(|x| x.as_str().filter(|s| hexform::is_hex20(s)).map(str::to_string)).collect::<Option<_>>()?;
        list.windows(2).all(|w| w[0].as_bytes() < w[1].as_bytes()).then_some(Bench::Resolved(list))
    }
}

pub enum Ledger {
    Absent,
    Invalid,
    Given(Input),
}

pub struct Inputs<'a> {
    pub note: &'a [u8],
    pub pass: Option<&'a [u8]>,
    pub now: Option<u64>,
    pub ledger: Ledger,
    pub bench: Bench,
    pub current: Current,
}

const CHECK_NOTE: &str = "note";
const CHECK_PASS: &str = "pass";
const CHECK_CLOCK: &str = "clock";
const CHECK_LEDGER: &str = "ledger";
const CHECK_ANCHOR: &str = "anchor";
const CHECK_BENCH: &str = "bench";

const VERDICT_GREEN: &str = "GREEN";
const VERDICT_PARTIAL: &str = "PARTIAL";
const VERDICT_FAIL: &str = "FAIL";

fn member<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn int_at(v: &Value, key: &str) -> Option<u64> {
    match v.get(key) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

pub fn decide(inp: &Inputs) -> Value {
    let view = match &inp.ledger {
        Ledger::Given(i) => Some(View::of(i)),
        _ => None,
    };

    let (note, c1) = match doc::accept(Kind::Note, inp.note) {
        Ok((v, id)) => (Some((v, id)), Answer::pass()),
        Err(r) => (None, Answer::at(State::Fail, Tok::BadNote(r))),
    };
    let Some((note, note_id)) = note else {
        let skipped = Answer::at(State::Skipped, Tok::NoNote);
        return result(inp, &view, [c1, skipped, skipped, skipped, skipped, skipped]);
    };

    let (pass, c2) = pass_check(inp.pass, &note_id, &inp.current);
    let c3 = clock_check(inp.now, &note, pass.as_ref(), c2.state());
    let c4 = ledger_check(&inp.ledger, view.as_ref(), &note);
    let c5 = anchor_check(c4.state(), view.as_ref(), &note_id);
    let c6 = bench_check(&inp.bench, &note);
    result(inp, &view, [c1, c2, c3, c4, c5, c6])
}

fn pass_check(p: Option<&[u8]>, note_id: &[u8; 32], current: &Current) -> (Option<Value>, Answer) {
    let Some(p) = p else {
        return (None, Answer::at(State::Skipped, Tok::NoPass));
    };
    let v = match doc::accept(Kind::Pass, p) {
        Ok((v, _)) => v,
        Err(r) => return (None, Answer::at(State::Fail, Tok::BadPass(r))),
    };
    if !doc::names(member(&v, doc::K_NOTE_HASH), note_id) {
        return (None, Answer::at(State::Fail, Tok::PassNoteMismatch));
    }
    match crate::current::against(member(&v, doc::K_VERIFIER), current) {
        crate::current::Against::Unresolved => (None, Answer::at(State::Unknown, Tok::VerifierUnresolved)),
        crate::current::Against::Mismatch => (None, Answer::at(State::Fail, Tok::PassVerifierMismatch)),
        crate::current::Against::Holds => (Some(v), Answer::pass()),
    }
}

fn clock_check(now: Option<u64>, note: &Value, pass: Option<&Value>, c2: State) -> Answer {
    let Some(now) = now else {
        return Answer::at(State::Unknown, Tok::NoClock);
    };
    let deadline = int_at(note, doc::K_DEADLINE).unwrap_or_default();
    let Some(pass) = pass.filter(|_| c2 == State::Pass) else {
        return if now > deadline { Answer::at(State::Fail, Tok::NoteExpired) } else { Answer::at(State::Skipped, Tok::NoPass) };
    };
    let w = pass.get(doc::K_WINDOW).cloned().unwrap_or(Value::Null);
    let (from, to) = (int_at(&w, doc::K_FROM).unwrap_or_default(), int_at(&w, doc::K_TO).unwrap_or_default());
    if now < from {
        Answer::at(State::Fail, Tok::NotYet)
    } else if now > to {
        Answer::at(State::Fail, Tok::PassExpired)
    } else if now > deadline {
        Answer::at(State::Fail, Tok::NoteExpired)
    } else {
        Answer::pass()
    }
}


fn ledger_check(l: &Ledger, view: Option<&View>, note: &Value) -> Answer {
    match l {
        Ledger::Absent => Answer::at(State::Unknown, Tok::NoLedger),
        Ledger::Invalid => Answer::at(State::Unknown, Tok::LedgerInvalid),
        Ledger::Given(_) => {
            let v = view.expect("良构的输入必有视图");
            if v.label == LABEL_BROKEN_CHAIN {
                Answer::at(State::Fail, Tok::BrokenLedger)
            } else if !v.in_lineage(member(note, doc::K_JUDGE)) {
                Answer::at(State::Unknown, Tok::NotInLineage)
            } else {
                Answer::pass()
            }
        }
    }
}

fn anchor_check(c4: State, view: Option<&View>, note_id: &[u8; 32]) -> Answer {
    if c4 != State::Pass {
        return Answer::at(State::Unknown, Tok::LedgerUnread);
    }
    anchor_body(view, note_id)
}


fn anchor_body(view: Option<&View>, note_id: &[u8; 32]) -> Answer {
    let Some(v) = view else {
        return Answer::at(State::Unknown, Tok::NotDispatched);
    };
    let d = v.dispatches_of(note_id);
    if d.is_empty() {
        return if v.ledger_empty() || !v.covering() || v.label != LABEL_COMPLETE {
            Answer::at(State::Unknown, Tok::NotDispatched)
        } else {
            Answer::at(State::Fail, Tok::NotDispatched)
        };
    }
    if d.iter().any(|e| !v.disputed(e)) {
        return Answer::pass();
    }
    Answer::at(State::Unknown, Tok::DispatchDisputed)
}

fn bench_check(b: &Bench, note: &Value) -> Answer {
    match b {
        Bench::Absent => Answer::at(State::Skipped, Tok::NoBench),
        Bench::Unresolved => Answer::at(State::Unknown, Tok::BenchUnresolved),
        Bench::Resolved(list) => {
            if list.iter().any(|a| a == member(note, doc::K_VERIFIER)) {
                Answer::pass()
            } else {
                Answer::at(State::Fail, Tok::NotOnBench)
            }
        }
    }
}


fn verdict(checks: &[Answer; 6]) -> &'static str {
    if checks.iter().any(|c| c.0 == State::Fail) {
        return VERDICT_FAIL;
    }
    let green = checks.iter().all(|c| c.0 != State::Unknown) && checks.iter().all(|c| c.0 != State::Skipped || matches!(c.1, Some(Tok::NoBench)));
    if green { VERDICT_GREEN } else { VERDICT_PARTIAL }
}


fn result(inp: &Inputs, view: &Option<View>, checks: [Answer; 6]) -> Value {
    Value::Obj(members(inp, view, &checks))
}


fn members(inp: &Inputs, view: &Option<View>, checks: &[Answer; 6]) -> Vec<(String, Value)> {
    let names = [CHECK_NOTE, CHECK_PASS, CHECK_CLOCK, CHECK_LEDGER, CHECK_ANCHOR, CHECK_BENCH];
    let mut rows: Vec<(String, Value)> = names.iter().zip(checks.iter()).map(|(n, a)| ((*n).to_string(), check_value(a))).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let (basis, root) = match view {
        Some(v) => (v.basis.clone(), Value::Str(v.root.clone())),
        None => (Value::Null, Value::Null),
    };
    vec![
        ("basis".to_string(), basis),
        ("bench".to_string(), bench_value(&inp.bench)),
        ("checks".to_string(), Value::Obj(rows)),
        ("current".to_string(), inp.current.value()),
        ("now".to_string(), inp.now.map_or(Value::Null, Value::Int)),
        ("root".to_string(), root),
        ("verdict".to_string(), Value::Str(verdict(checks).to_string())),
    ]
}

fn check_value(a: &Answer) -> Value {
    let token = match a.1 {
        None => Value::Null,
        Some(t) => match t.carried() {
            None => Value::Str(t.name().to_string()),
            Some(r) => Value::Arr(vec![Value::Str(t.name().to_string()), Value::Str(r.token.name().to_string())]),
        },
    };
    Value::Obj(vec![("state".to_string(), Value::Str(a.0.name().to_string())), ("token".to_string(), token)])
}

fn bench_value(b: &Bench) -> Value {
    match b {
        Bench::Absent => Value::Null,
        Bench::Unresolved => Value::Str("unresolved".to_string()),
        Bench::Resolved(list) => Value::Arr(list.iter().map(|a| Value::Str(a.clone())).collect()),
    }
}
