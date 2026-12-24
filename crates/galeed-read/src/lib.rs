#![deny(unsafe_code)]

pub mod consent;
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod page;
pub mod precheck;
pub mod reader;
pub mod report;
#[path = "../../galeed-os/src/version.rs"]
mod version;
pub mod views;
pub mod wire;

use galeed::json::{self, Value};
use galeed_payout::reads::Item;
use galeed_payout::{answer, doc, harness, law};
use std::cell::RefCell;
use wire::{canon, obj, s, Wire};

pub const EXIT_ANSWERED: u32 = 0;
pub const EXIT_MISUSE: u32 = 2;

pub fn version() -> String {
    version::of(env!("CARGO_PKG_VERSION"))
}

pub fn about() -> Value {
    let core = galeed::literals::datum_text(galeed::literals::DATA_SPLIT_CODE_HASH).unwrap_or_default();
    obj(vec![("law", s(galeed_payout::KIND)), ("lib", s(&version())), ("splitCodeHash", s(&core)), ("splitStandard", s(galeed::literals::SPLIT_STANDARD))])
}

pub fn offline(command: &str, file: &[u8]) -> Option<Vec<u8>> {
    let v = json::read_open(file)?;
    let out = match command {
        harness::CMD_READ_DOC => answer::document(&doc::read_document(&galeed_roster::harness::publication_of(&v)?)),
        harness::CMD_READ_BODY => v.is_obj().then(|| answer::body(&doc::read_body(&v)))?,
        harness::CMD_VERDICT => harness::verdict(&v)?,
        harness::CMD_OVERALL => answer::overall(law::overall(v.as_arr()?.iter().map(|w| w.as_str().and_then(law::Verdict::of_word)).collect::<Option<Vec<_>>>()?)),
        _ => return None,
    };
    json::canonical(&out).ok()
}

enum Ask {
    Check(report::Query),
    Precheck(precheck::Precheck),
    Consent(consent::Consent),
}

pub struct Session {
    ask: Ask,
    wire: Wire,
}

pub const KIND_CHECK: &str = "open";
pub const KIND_PRECHECK: &str = "precheck";
pub const KIND_CONSENT: &str = "consent";

fn stage(needs: &[(Item, Value)]) -> &'static str {
    let any = |of: &[Item]| needs.iter().any(|(i, _)| of.contains(i));
    if any(&[Item::Head, Item::Documents, Item::Consents, Item::Anchors, Item::Proofs, Item::Root]) {
        "documents"
    } else if any(&[Item::Book]) {
        "keys"
    } else if any(&[Item::Seats, Item::Seat, Item::Venue, Item::Judge, Item::Times]) {
        "cases"
    } else {
        "payouts"
    }
}

impl Session {
    pub fn open(kind: &str, query: &Value) -> Option<Session> {
        let ask = match kind {
            KIND_CHECK => Ask::Check(report::Query::of(query)?),
            KIND_PRECHECK => Ask::Precheck(precheck::Precheck::of(query)?),
            KIND_CONSENT => Ask::Consent(consent::Consent::of(query)?),
            _ => return None,
        };
        Some(Session { ask, wire: Wire::default() })
    }

    fn run(&self) -> Value {
        self.wire.clear();
        match &self.ask {
            Ask::Check(q) => report::run(q, &self.wire),
            Ask::Precheck(q) => precheck::run(q, &self.wire),
            Ask::Consent(q) => consent::run(q, &self.wire),
        }
    }

    pub fn step(&mut self, replies: &Value) -> Option<Value> {
        self.wire.take(replies)?;
        let report = self.run();
        let needs = self.wire.needs();
        if needs.is_empty() {
            return Some(obj(vec![("kind", s("done")), ("report", report)]));
        }
        let progress = obj(vec![("done", Value::Int(self.wire.answers())), ("stage", s(stage(&needs))), ("total", Value::Null)]);
        Some(obj(vec![("kind", s("need")), ("partial", report), ("progress", progress), ("requests", Value::Arr(needs.into_iter().map(|(_, v)| v).collect()))]))
    }

    pub fn cancel(&self) -> Value {
        self.run()
    }
}

thread_local! {
    static OPEN: RefCell<Vec<Option<Session>>> = const { RefCell::new(Vec::new()) };
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str()
}

fn asked(v: &Value) -> Option<Value> {
    let at = |v: &Value| v.get("session").and_then(Value::as_int).and_then(|n| usize::try_from(n).ok());
    match text(v, "do")? {
        "about" => Some(about()),
        "start" => {
            let one = Session::open(text(v, "kind")?, v.get("query")?)?;
            OPEN.with(|o| {
                let mut o = o.borrow_mut();
                o.push(Some(one));
                Some(Value::Int(o.len() as u64 - 1))
            })
        }
        "step" => OPEN.with(|o| o.borrow_mut().get_mut(at(v)?)?.as_mut()?.step(v.get("replies")?)),
        "cancel" => OPEN.with(|o| o.borrow_mut().get_mut(at(v)?)?.take().map(|x| x.cancel())),
        "close" => OPEN.with(|o| o.borrow_mut().get_mut(at(v)?).map(|x| *x = None).map(|()| Value::Null)),
        _ => None,
    }
}

const RUNS: [&str; 4] = [harness::CMD_READ_DOC, harness::CMD_READ_BODY, harness::CMD_VERDICT, harness::CMD_OVERALL];

pub fn answered(command: u32, bytes: &[u8]) -> (u32, Vec<u8>) {
    let out = match RUNS.get(command as usize) {
        Some(c) => offline(c, bytes),
        None => json::read_open(bytes).and_then(|v| asked(&v)).map(|v| canon(&v)),
    };
    out.map_or((EXIT_MISUSE, Vec::new()), |b| (EXIT_ANSWERED, b))
}
