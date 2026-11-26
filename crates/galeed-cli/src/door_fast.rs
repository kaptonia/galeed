use crate::net::Net;
use galeed::audit::Input;
use galeed::json::Value;
use galeed_papers::bench::{Seating, Track};
use galeed_papers::view::View;
use galeed_scan::fast::{self, Structure, Untested};
use std::collections::BTreeSet;
use std::rc::Rc;

pub const R_DOOR_UNDECIDED: &str = "door-undecided";

pub const N_NOT_DISPATCHED: &str = "not-dispatched";

pub const N_UNSETTLED: &str = "unsettled";

#[derive(Clone)]
pub struct Ask {
    note: Option<([u8; 32], String)>,
    bench: Option<(String, Seating)>,
    progress: Option<Rc<dyn Fn(bool)>>,
}

impl Ask {
    pub fn of(note: &[u8], bench: Option<(String, Seating)>) -> Ask {
        let note = galeed_papers::doc::check(galeed_papers::doc::Kind::Note, note)
            .ok()
            .and_then(|id| galeed::json::read_open(note).and_then(|v| v.get(galeed::envelope::KEY_JUDGE).and_then(Value::as_str).map(|j| (id, j.to_ascii_lowercase()))));
        Ask { note, bench, progress: None }
    }

    pub fn telling(mut self, progress: Rc<dyn Fn(bool)>) -> Ask {
        self.progress = Some(progress);
        self
    }

    fn counted_in_hand(&self, f: &Input) -> bool {
        let Some((id, _)) = &self.note else { return false };
        let view = View::of(f);
        view.dispatches_of(id).iter().any(|e| !view.disputed(e))
    }

    pub fn wants(&self, hash: &str, bytes: Option<&[u8]>, more: &BTreeSet<String>) -> bool {
        if more.contains(hash) || self.bench.as_ref().is_some_and(|(w, _)| w == hash) {
            return true;
        }
        let Some(b) = bytes else { return false };
        if fast::always(b) {
            return true;
        }
        let Ok(e) = galeed::envelope::accept(b) else { return false };
        let dispatch = self.note.as_ref().is_some_and(|(id, _)| {
            e.body_of_type(galeed_papers::literals::DISPATCH).and_then(|b| b.get(crate::names::D_NOTE_HASH)).and_then(Value::as_str).is_some_and(|h| galeed_papers::doc::names(h, id))
        });
        dispatch || self.bench.as_ref().is_some_and(|(w, _)| pool_copy(&e, w))
    }
}

fn pool_copy(e: &galeed::envelope::Entry, word: &str) -> bool {
    e.body_of_type(galeed::body::AMANAH).is_some_and(|b| names_text(b, word))
}

fn names_text(body: &Value, word: &str) -> bool {
    body.get("text_md").and_then(Value::as_str).is_some_and(|t| galeed_roster::text_word(t) == word)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settle {
    Serve,
    Prove(BTreeSet<String>),
    Undecided(&'static str),
}

pub fn settle(f: &Input, untested: &[Untested], ask: &Ask) -> Settle {
    if untested.is_empty() {
        return Settle::Serve;
    }
    let left: BTreeSet<String> = untested.iter().filter(|u| ask.wants(&u.hash, u.bytes.as_deref(), &BTreeSet::new())).map(|u| u.hash.clone()).collect();
    if !left.is_empty() {
        return Settle::Prove(left);
    }
    let broken = match fast::structure(f, untested) {
        Structure::Prove(h) => return Settle::Prove(h),
        Structure::Broken => true,
        Structure::Clean => false,
    };
    let view = View::of(f);
    if let Some((id, judge)) = &ask.note {
        if !broken && view.in_lineage(judge) && view.dispatches_of(id).is_empty() && view.covering() && !unproven_alone(f, untested) {
            return Settle::Undecided(N_NOT_DISPATCHED);
        }
    }
    if let Some((word, seating)) = &ask.bench {
        if galeed_papers::bench::covenant_for(&view, word, Track::Named, seating).is_none() {
            let mut copies: Vec<&galeed_papers::view::Entry> = view.entries().iter().filter(|e| names_text(&e.body, word)).collect();
            copies.sort_by(|a, b| (b.seq, b.id.as_bytes()).cmp(&(a.seq, a.id.as_bytes())));
            for e in copies {
                if galeed_papers::bench::covenant_for(&view, word, Track::Pool, seating).is_some_and(|c| c.id == e.id) {
                    break;
                }
                let line = fast::later_on_line(f, untested, &e.id);
                let more: BTreeSet<String> = untested.iter().filter(|u| line.contains(&u.hash)).map(|u| u.hash.clone()).collect();
                if !more.is_empty() {
                    return Settle::Prove(more);
                }
            }
        }
    }
    Settle::Serve
}

fn unproven_alone(f: &Input, untested: &[Untested]) -> bool {
    let report = galeed::audit::audit(f);
    let hashes = |k: &str, h: &str| -> BTreeSet<String> {
        match report.get(k) {
            Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get(h).and_then(Value::as_str).map(str::to_string)).collect(),
            _ => BTreeSet::new(),
        }
    };
    let counted: BTreeSet<String> = hashes("anchored", "entry_id").union(&hashes("missing", "hash")).cloned().collect();
    let named: BTreeSet<&str> = untested.iter().map(|u| u.hash.as_str()).collect();
    hashes("unproven", "hash").iter().any(|h| !counted.contains(h) && !named.contains(h.as_str()))
}

pub enum Fast<T> {
    Read(T),
    Undecided(&'static str),
}

pub fn read<T>(net: &Net, ask: &Ask, mut read: impl FnMut() -> T, input_of: impl Fn(&T) -> Option<&Input>) -> Fast<T> {
    let mut more: BTreeSet<String> = BTreeSet::new();
    let ask = Rc::new(ask.clone());
    loop {
        let (a, m) = (ask.clone(), more.clone());
        net.picking(Some(Rc::new(move |hash: &str, bytes: Option<&[u8]>| a.wants(hash, bytes, &m))));
        let t = read();
        let untested: Vec<Untested> = net.untested().iter().map(galeed_scan::scan::Candidate::untested).collect();
        net.picking(None);
        let Some(f) = input_of(&t) else { return Fast::Read(t) };
        match settle(f, &untested, &ask) {
            Settle::Serve => return Fast::Read(t),
            Settle::Undecided(why) => return Fast::Undecided(why),
            Settle::Prove(h) => {
                if let Some(p) = &ask.progress {
                    p(ask.counted_in_hand(f));
                }
                let before = more.len();
                more.extend(h);
                if more.len() == before {
                    return Fast::Undecided(N_UNSETTLED);
                }
            }
        }
    }
}
