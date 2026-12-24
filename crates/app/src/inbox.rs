use galeed::hexform;
use galeed::json::{self, Value};
use galeed_papers::doc::{self, Kind};
use galeed_papers::door::{self, Bench, Inputs, Ledger};
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::INBOX;

#[cfg(test)]
thread_local! {
    pub static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn tally() {
    #[cfg(test)]
    WORK.with(|n| n.set(n.get() + 1));
}
pub const DECLARATION_FILE: &str = "abandon.md";
const DECLARATION_TYPE: &str = "text/markdown";

pub mod key {
    pub const ROWS: &str = "rows";
    pub const NOTE: &str = "note";
    pub const AUDIT: &str = "audit";
    pub const ABANDONED: &str = "abandoned";
    pub const REFUSALS: &str = "refusals";
    pub const NOTE_HASH: &str = "noteHash";
    pub const REPORT: &str = "report";
    pub const MANIFEST: &str = "manifest";
    pub const REASON: &str = "reason";
    pub const BYTES: &str = "bytes";
    pub const PASS: &str = "pass";
    pub const JUDGE: &str = "judge";
    pub const VERIFIER: &str = "verifier";
    pub const PROTOCOL: &str = "protocol";
    pub const CURRENT: &str = "current";
    pub const CASE: &str = "case";
    pub const ISSUED: &str = "issued";
    pub const DEADLINE: &str = "deadline";
    pub const SCOPE_MD: &str = "scope_md";
    pub const TRACKS: &str = "tracks";
    pub const TRACK: &str = "track";
    pub const GUILD: &str = "guild";
    pub const WHY: &str = "why";
    pub const AT: &str = "at";
}

pub const R_NOT_A_NOTE: &str = "inbox-not-a-dispatch";
pub const R_NOT_FOR_ME: &str = "inbox-not-for-me";
pub const R_UNKNOWN: &str = "inbox-unknown";
pub const R_REASON_EMPTY: &str = "abandon-reason-empty";
pub const R_NO_PASS: &str = "refusal-no-pass";

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub hash: String,
    pub bytes: Vec<u8>,
    pub judge: String,
    pub verifier: String,
    pub protocol: String,
    pub case: Value,
    pub issued: u64,
    pub deadline: u64,
    pub scope_md: String,
    pub audit: Option<Value>,
    pub abandoned: bool,
    pub current: Option<String>,
}

impl Note {
    pub fn of(bytes: &[u8], audit: Option<Value>) -> Option<Note> {
        let (v, id) = accept_note(bytes)?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let int = |k: &str| match v.get(k) {
            Some(Value::Int(i)) => *i,
            _ => 0,
        };
        Some(Note {
            hash: hexform::encode(&id),
            bytes: bytes.to_vec(),
            judge: s(key::JUDGE).to_ascii_lowercase(),
            verifier: s(key::VERIFIER).to_ascii_lowercase(),
            protocol: s(key::PROTOCOL),
            case: v.get(key::CASE).cloned().unwrap_or(Value::Null),
            issued: int(key::ISSUED),
            deadline: int(key::DEADLINE),
            scope_md: s(key::SCOPE_MD),
            audit,
            abandoned: false,
            current: None,
        })
    }

    pub fn moment(&self) -> Option<u64> {
        tally();
        let input = galeed::audit::read_input(self.audit.as_ref()?)?;
        let ids: Vec<String> = galeed::audit::kept_carried(&input)
            .into_iter()
            .filter(|bytes| {
                galeed::json::read_open(bytes).is_some_and(|e| {
                    e.get(galeed::envelope::KEY_ENTRY_TYPE).and_then(Value::as_str) == Some(galeed_papers::literals::DISPATCH)
                        && e.get(galeed::envelope::KEY_BODY).and_then(|b| b.get(key::NOTE_HASH)).and_then(Value::as_str).is_some_and(|h| h.eq_ignore_ascii_case(&self.hash))
                })
            })
            .map(|bytes| hexform::encode(&galeed::cryptox::sha256(bytes)))
            .collect();
        input.anchors.iter().filter(|a| a.verdict == galeed::audit::Verdict::Counted && ids.iter().any(|id| id.eq_ignore_ascii_case(&a.hash))).map(|a| a.block_timestamp).min()
    }
}

fn accept_note(bytes: &[u8]) -> Option<(Value, [u8; 32])> {
    doc::accept(Kind::Note, bytes).ok()
}


#[derive(Clone, Debug, PartialEq)]
pub struct InRow {
    pub note: Note,
    pub result: Value,
}

fn book_path(data: &Path, verifier: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, verifier).map(|p| p.join(BOOK_FILE))
}

fn book(data: &Path, verifier: &str) -> Result<Value, String> {
    Ok(crate::kept::load(book_path(data, verifier).as_deref())?.unwrap_or(Value::Obj(Vec::new())))
}

fn arr(v: &Value, k: &str) -> Vec<Value> {
    match v.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn write_book(data: &Path, verifier: &str, rows: Vec<Value>, abandoned: Vec<Value>, refusals: Vec<Value>) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let tracks = arr(&book(data, verifier)?, key::TRACKS);
    write_whole(data, verifier, rows, abandoned, refusals, tracks)
}

fn write_whole(data: &Path, verifier: &str, rows: Vec<Value>, abandoned: Vec<Value>, refusals: Vec<Value>, tracks: Vec<Value>) -> Result<(), String> {
    let path = book_path(data, verifier).ok_or_else(|| verifier.to_string())?;
    crate::kept::rewrite(
        &crate::kept::changing(),
        &path,
        &Value::Obj(vec![
            (key::ABANDONED.to_string(), Value::Arr(abandoned)),
            (key::REFUSALS.to_string(), Value::Arr(refusals)),
            (key::ROWS.to_string(), Value::Arr(rows)),
            (key::TRACKS.to_string(), Value::Arr(tracks)),
        ]),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Track {
    Personal,
    Guild(String),
    Unread(String),
}

pub fn tracks(data: &Path, verifier: &str) -> Result<Vec<(String, Track, u64)>, String> {
    Ok(tracks_of(&book(data, verifier)?))
}

fn tracks_of(b: &Value) -> Vec<(String, Track, u64)> {
    arr(b, key::TRACKS)
        .iter()
        .filter_map(|t| {
            let hash = t.get(key::NOTE_HASH)?.as_str()?.to_string();
            let at = match t.get(key::AT) {
                Some(Value::Int(n)) => *n,
                _ => 0,
            };
            let track = match (t.get(key::GUILD).and_then(Value::as_str), t.get(key::WHY).and_then(Value::as_str)) {
                (Some(g), _) => Track::Guild(g.to_string()),
                (None, Some(w)) => Track::Unread(w.to_string()),
                (None, None) => Track::Personal,
            };
            Some((hash, track, at))
        })
        .collect()
}

pub fn check_tracks(data: &Path, verifier: &str, line: &crate::publish::Line, chain: u64, registry: &str, now: u64) -> Result<usize, String> {
    check_tracks_where(data, verifier, line, chain, registry, now, &|_| true)
}

pub fn check_tracks_over(data: &Path, verifier: &str, w: &crate::publish::Wire, now: u64) -> Result<usize, String> {
    let set = crate::endpoints::home_chains(data, verifier).unwrap_or_default();
    let first = w.chain_id;
    if set.len() < 2 {
        return check_tracks(data, verifier, &crate::publish::Line::Wire(w), first, &w.registry, now);
    }
    let lines: Vec<(u64, crate::publish::Wire)> = set.iter().map(|c| (*c, if *c == first { w.clone() } else { crate::endpoints::read_line(data, verifier, *c) })).collect();
    let (d, a, others) = (data.to_path_buf(), verifier.to_string(), set);
    let got = crate::endpoints::together(lines, move |c, wl: crate::publish::Wire| {
        let keep = |n: &Note| {
            let at = case_chain_of(n);
            at == c || (c == first && !others.contains(&at))
        };
        check_tracks_where(&d, &a, &crate::publish::Line::Wire(&wl), c, &wl.registry, now, &keep)
    });
    let mut n = 0;
    let mut said = None;
    for (c, g) in got {
        match g {
            crate::endpoints::Got::Read(k) => n += k,
            other => said = said.or(crate::endpoints::said_of(&other).map(|w| crate::lang::with_detail(&w, c))),
        }
    }
    said.map_or(Ok(n), Err)
}

pub fn case_chain_of(n: &Note) -> u64 {
    match n.case.get(galeed_cli::names::B_CHAIN_ID) {
        Some(Value::Int(c)) => *c,
        _ => 0,
    }
}

pub fn check_tracks_where(data: &Path, verifier: &str, line: &crate::publish::Line, chain: u64, registry: &str, now: u64, keep: &dyn Fn(&Note) -> bool) -> Result<usize, String> {
    let Some(listed) = crate::served::listed(data, verifier) else { return Ok(0) };
    let known = tracks(data, verifier)?;
    let mut judged: Vec<(String, Track)> = Vec::new();
    let open: Vec<Note> = all_notes(data, verifier)?
        .into_iter()
        .filter(|n| !n.abandoned && keep(n))
        .filter(|n| !known.iter().any(|(h, t, _)| *h == n.hash && !matches!(t, Track::Unread(_))) && !crate::served::guilds_listing(&listed, std::slice::from_ref(&n.judge)).is_empty())
        .collect();
    let mut judges: Vec<String> = open.iter().map(|n| crate::amanah::canon_addr(&n.judge)).collect();
    judges.sort();
    judges.dedup();
    galeed_scan::scan::expect(&judges);
    let set = crate::endpoints::home_chains(data, verifier).unwrap_or_default();
    for j in &judges {
        let notes: Vec<&Note> = open.iter().filter(|n| crate::amanah::canon_addr(&n.judge) == *j).collect();
        let cases: Vec<&Value> = notes.iter().map(|n| &n.case).collect();
        for (n, got) in notes.iter().zip(crate::doorcheck::tracks_of(line, chain, registry, j, &cases, &set)) {
            let track = match got {
                Ok(None) => Track::Personal,
                Ok(Some(g)) => Track::Guild(g),
                Err(why) => Track::Unread(why),
            };
            judged.push((n.hash.clone(), track));
        }
    }
    if judged.is_empty() {
        return Ok(0);
    }
    let _turn = crate::kept::changing();
    let b = book(data, verifier)?;
    let mut rows: Vec<Value> = arr(&b, key::TRACKS).into_iter().filter(|t| !judged.iter().any(|(h, _)| t.get(key::NOTE_HASH).and_then(Value::as_str) == Some(h.as_str()))).collect();
    for (h, t) in &judged {
        let mut m = vec![(key::AT.to_string(), Value::Int(now)), (key::NOTE_HASH.to_string(), Value::Str(h.clone()))];
        match t {
            Track::Guild(g) => m.push((key::GUILD.to_string(), Value::Str(g.clone()))),
            Track::Unread(w) => m.push((key::WHY.to_string(), Value::Str(w.clone()))),
            Track::Personal => {}
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        rows.push(Value::Obj(m));
    }
    let n = judged.iter().filter(|(_, t)| !matches!(t, Track::Unread(_))).count();
    write_whole(data, verifier, arr(&b, key::ROWS), arr(&b, key::ABANDONED), arr(&b, key::REFUSALS), rows)?;
    galeed::marks::mark(galeed::marks::Feature::R2);
    Ok(n)
}

pub const R_OUTSIDE: &str = "inbox-outside";
pub const R_TRACK_UNCHECKED: &str = "inbox-track-unchecked";
pub const R_LIST_UNREAD: &str = "inbox-list-unread";
pub const RELATION_REFUSALS: [&str; 3] = [R_OUTSIDE, R_TRACK_UNCHECKED, R_LIST_UNREAD];

pub fn standing(data: &Path, verifier: &str, note_hash: &str) -> Result<Vec<crate::served::Pairing>, String> {
    let note = find(data, verifier, note_hash)?;
    match relation(crate::served::listed(data, verifier).as_ref(), &tracks(data, verifier)?, &note) {
        Relation::Served(p) => Ok(p),
        Relation::Outside => Err(R_OUTSIDE.to_string()),
        Relation::TrackUnchecked(_) => Err(R_TRACK_UNCHECKED.to_string()),
        Relation::ListUnread => Err(R_LIST_UNREAD.to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Served(Vec<crate::served::Pairing>),
    TrackUnchecked(Option<String>),
    Outside,
    ListUnread,
}

pub fn seat_keys(note: &Note) -> Vec<String> {
    tally();
    let mut out = vec![note.judge.clone()];
    if let Some(i) = note.audit.as_ref().and_then(galeed::audit::read_input) {
        for b in galeed::audit::kept_carried(&i) {
            if let Some(j) = galeed::envelope::accept(b).ok().and_then(|e| e.value.get(galeed::envelope::KEY_JUDGE).and_then(Value::as_str).map(str::to_ascii_lowercase)) {
                if !out.contains(&j) {
                    out.push(j);
                }
            }
        }
    }
    out
}

pub fn relation(listed: Option<&crate::served::Listed>, tracks: &[(String, Track, u64)], note: &Note) -> Relation {
    relation_by(listed, tracks, note, &seat_keys(note))
}

pub fn relation_by(listed: Option<&crate::served::Listed>, tracks: &[(String, Track, u64)], note: &Note, keys: &[String]) -> Relation {
    let Some(l) = listed.filter(|l| matches!(l.said, crate::served::Said::Service(_) | crate::served::Said::None)) else { return Relation::ListUnread };
    let own = crate::served::pairings(l, keys);
    if !own.is_empty() {
        return Relation::Served(own);
    }
    if crate::served::guilds_listing(l, std::slice::from_ref(&note.judge)).is_empty() {
        return Relation::Outside;
    }
    match tracks.iter().find(|(h, _, _)| *h == note.hash).map(|(_, t, _)| t) {
        Some(Track::Guild(g)) => {
            let via = crate::served::pairings(l, std::slice::from_ref(g));
            if via.is_empty() {
                Relation::Outside
            } else {
                Relation::Served(via)
            }
        }
        Some(Track::Personal) => Relation::Outside,
        Some(Track::Unread(why)) => Relation::TrackUnchecked(Some(why.clone())),
        None => Relation::TrackUnchecked(None),
    }
}

pub fn all_notes(data: &Path, verifier: &str) -> Result<Vec<Note>, String> {
    Ok(notes_of(&book(data, verifier)?))
}

fn notes_of(b: &Value) -> Vec<Note> {
    let gone: Vec<String> = arr(b, key::ABANDONED).iter().filter_map(|a| a.get(key::NOTE_HASH).and_then(Value::as_str).map(str::to_string)).collect();
    arr(b, key::ROWS)
        .iter()
        .filter_map(|r| {
            let bytes = hexform::decode_form(r.get(key::NOTE).and_then(Value::as_str)?);
            let audit = r.get(key::AUDIT).filter(|a| !matches!(a, Value::Null)).cloned();
            let mut n = Note::of(&bytes, audit)?;
            n.abandoned = gone.iter().any(|g| g.eq_ignore_ascii_case(&n.hash));
            n.current = r.get(key::CURRENT).and_then(Value::as_str).map(str::to_string);
            Some(n)
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Read {
    pub notes: Vec<Note>,
    pub tracks: Vec<(String, Track, u64)>,
    pub refusals: Vec<Kept>,
}

impl Read {
    pub fn find(&self, hash: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.hash.eq_ignore_ascii_case(hash))
    }
}

pub fn read(data: &Path, verifier: &str) -> Result<Read, String> {
    let _turn = crate::kept::changing();
    let b = book(data, verifier)?;
    Ok(Read { notes: notes_of(&b), tracks: tracks_of(&b), refusals: refusals_of(&b) })
}

pub fn named_protocols(data: &Path, verifier: &str) -> Result<Vec<String>, String> {
    Ok(all_notes(data, verifier)?.into_iter().map(|n| n.protocol).collect())
}

pub fn piles(data: &Path, verifier: &str) -> Result<Vec<(String, Vec<Vec<u8>>)>, String> {
    Ok(piles_of(&all_notes(data, verifier)?))
}

pub fn piles_of(notes: &[Note]) -> Vec<(String, Vec<Vec<u8>>)> {
    notes.iter().filter_map(|n| n.audit.as_ref().and_then(galeed::audit::read_input).map(|i| (n.judge.clone(), galeed::audit::kept_carried(&i).into_iter().map(<[u8]>::to_vec).collect()))).collect()
}

pub fn mine(data: &Path, verifier: &str, bytes: &[u8], audit: Option<Value>) -> Result<Note, String> {
    let note = Note::of(bytes, audit).ok_or_else(|| R_NOT_A_NOTE.to_string())?;
    if !crate::moves::of_record(data, verifier, &note.verifier) {
        return Err(R_NOT_FOR_ME.to_string());
    }
    Ok(note)
}

pub fn import(data: &Path, verifier: &str, bytes: &[u8], audit: Option<Value>, now: u64) -> Result<InRow, String> {
    let _ = mine(data, verifier, bytes, audit.clone())?;
    import_under(data, verifier, bytes, audit, &crate::moves::own_current_here(data, verifier), now)
}

pub fn import_under(data: &Path, verifier: &str, bytes: &[u8], audit: Option<Value>, current: &galeed_papers::current::Current, now: u64) -> Result<InRow, String> {
    let note = mine(data, verifier, bytes, audit.clone())?;
    let current = current_text(current);
    let note = Note { current: Some(current.clone()), ..note };
    let _turn = crate::kept::changing();
    let b = book(data, verifier)?;
    let mut rows: Vec<Value> = arr(&b, key::ROWS).into_iter().filter(|r| r.get(key::NOTE).and_then(Value::as_str).map(hexform::decode_form).is_none_or(|x| x != bytes)).collect();
    rows.push(Value::Obj(vec![(key::AUDIT.to_string(), audit.unwrap_or(Value::Null)), (key::CURRENT.to_string(), Value::Str(current)), (key::NOTE.to_string(), Value::Str(hexform::encode(bytes)))]));
    write_book(data, verifier, rows, arr(&b, key::ABANDONED), arr(&b, key::REFUSALS))?;
    galeed::marks::mark(galeed::marks::Feature::R2);
    Ok(InRow { result: six_checks(data, verifier, &note, now), note })
}

pub fn scan(data: &Path, verifier: &str, note_hash: &str, w: &crate::publish::Wire) -> Result<Note, String> {
    let (net, _) = crate::publish::net_with_wire(w)?;
    scan_on(data, verifier, note_hash, &net, w.chain_id, &w.registry)
}

pub fn scan_on(data: &Path, verifier: &str, note_hash: &str, net: &galeed_cli::net::Net, chain: u64, registry: &str) -> Result<Note, String> {
    let note = find(data, verifier, note_hash)?;
    let value = match galeed_cli::papers::producer_input(net, chain, &registry.trim().to_lowercase(), &note.judge) {
        Err(m) => return Err(m.text()),
        Ok(Err(face)) => return Err(crate::roster::reason_of(&face)),
        Ok(Ok((_, galeed_cli::ledger::Scanned::Failed(face)))) => return Err(crate::roster::reason_of(&face)),
        Ok(Ok((_, galeed_cli::ledger::Scanned::Input { value, .. }))) => value,
    };
    let _turn = crate::kept::changing();
    let b = book(data, verifier)?;
    let rows: Vec<Value> = arr(&b, key::ROWS)
        .into_iter()
        .map(|r| {
            let same = r.get(key::NOTE).and_then(Value::as_str).map(hexform::decode_form).is_some_and(|x| x == note.bytes);
            if same {
                let mut m = vec![(key::AUDIT.to_string(), value.clone()), (key::NOTE.to_string(), Value::Str(hexform::encode(&note.bytes)))];
                if let Some(c) = &note.current {
                    m.push((key::CURRENT.to_string(), Value::Str(c.clone())));
                }
                m.sort_by(|a, b| a.0.cmp(&b.0));
                Value::Obj(m)
            } else {
                r
            }
        })
        .collect();
    write_book(data, verifier, rows, arr(&b, key::ABANDONED), arr(&b, key::REFUSALS))?;
    galeed::marks::mark(galeed::marks::Feature::R2);
    Ok(Note { audit: Some(value), ..note })
}

pub fn six_checks(data: &Path, verifier: &str, note: &Note, now: u64) -> Value {
    tally();
    let pass = pass_for_door(data, verifier, note);
    let current = note.current.as_deref().and_then(galeed_papers::current::Current::parse).unwrap_or(galeed_papers::current::Current::Unresolved);
    door::decide(&Inputs { note: &note.bytes, pass: pass.as_deref(), now: Some(now), ledger: ledger_of(note.audit.as_ref()), bench: Bench::Absent, current })
}

pub fn current_text(c: &galeed_papers::current::Current) -> String {
    match c {
        galeed_papers::current::Current::Key(k) => k.clone(),
        galeed_papers::current::Current::Unresolved => galeed_papers::current::UNRESOLVED.to_string(),
    }
}

fn pass_for_door(data: &Path, verifier: &str, note: &Note) -> Option<Vec<u8>> {
    let _ = (data, verifier, note);
    None
}


fn ledger_of(audit: Option<&Value>) -> Ledger {
    let Some(a) = audit else { return Ledger::Absent };
    match galeed::audit::read_input(a) {
        None => Ledger::Invalid,
        Some(i) => rooted(i).map_or(Ledger::Absent, Ledger::Given),
    }
}

pub use galeed_cli::papers::{genesis_root, rooted};

pub fn checks_turn(notes: &[Note], now: u64) -> u64 {
    notes.iter().filter(|n| now > n.deadline).count() as u64
}


pub fn queue(data: &Path, verifier: &str, now: u64) -> Result<Vec<InRow>, String> {
    Ok(queue_of(data, verifier, &all_notes(data, verifier)?, now))
}

pub fn queue_of(data: &Path, verifier: &str, notes: &[Note], now: u64) -> Vec<InRow> {
    let rows: Vec<InRow> = notes.iter().filter(|n| !n.abandoned).map(|n| InRow { result: six_checks(data, verifier, n, now), note: n.clone() }).collect();
    ordered(rows)
}

pub fn ordered_of(rows: Vec<InRow>) -> Vec<InRow> {
    ordered(rows)
}

fn ordered(rows: Vec<InRow>) -> Vec<InRow> {
    by_deadline(rows, |r| &r.note)
}

fn by_deadline<T>(mut rows: Vec<T>, note: impl Fn(&T) -> &Note) -> Vec<T> {
    rows.sort_by(|a, b| note(a).deadline.cmp(&note(b).deadline).then_with(|| note(a).hash.cmp(&note(b).hash)));
    rows
}


pub fn open_notes(data: &Path, verifier: &str) -> Result<Vec<Note>, String> {
    Ok(by_deadline(all_notes(data, verifier)?.into_iter().filter(|n| !n.abandoned).collect(), |n| n))
}

pub fn find(data: &Path, verifier: &str, note_hash: &str) -> Result<Note, String> {
    all_notes(data, verifier)?.into_iter().find(|n| n.hash.eq_ignore_ascii_case(note_hash)).ok_or_else(|| R_UNKNOWN.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abandoned {
    pub report: Vec<u8>,
    pub manifest: Vec<u8>,
    pub declaration: Vec<u8>,
}

pub fn declaration_manifest(note: &Note, verifier: &str, reason: &str) -> Result<Vec<u8>, galeed::token::Token> {
    let item = galeed_evidence::FileItem::listed(DECLARATION_FILE, reason.as_bytes(), DECLARATION_TYPE).map_err(|_| galeed::token::Token::ValueCharset)?;
    galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: note.case.clone(), party: verifier.to_string(), files: vec![item], note_md: None })
}

pub fn abandon(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, reason: &str, now: u64) -> Result<Abandoned, Value> {
    let named = |r: &str| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r.to_string()))]);
    if reason.trim().is_empty() {
        return Err(named(R_REASON_EMPTY));
    }
    let note = find(data, verifier, note_hash).map_err(|r| named(&r))?;
    let manifest = declaration_manifest(&note, verifier, reason).map_err(|t| named(t.name()))?;
    let digest = galeed_evidence::digest(&manifest).map_err(|f| named(f.name()))?;
    let report = galeed_cli::papers::report_doc(key, &galeed::hexform::encode(&key.address()), &note.bytes, paired_protocol(&note, &digest), &hexform::encode(&digest), now, reason)?;
    let _turn = crate::kept::changing();
    let b = book(data, verifier).map_err(|r| named(&r))?;
    let mut gone = arr(&b, key::ABANDONED);
    gone.push(Value::Obj(vec![
        (key::MANIFEST.to_string(), Value::Str(hexform::encode(&manifest))),
        (key::NOTE_HASH.to_string(), Value::Str(note.hash.clone())),
        (key::REASON.to_string(), Value::Str(reason.to_string())),
        (key::REPORT.to_string(), Value::Str(hexform::encode(&report))),
    ]));
    write_book(data, verifier, arr(&b, key::ROWS), gone, arr(&b, key::REFUSALS)).map_err(|r| named(&r))?;
    galeed::marks::mark(galeed::marks::Feature::R2);
    Ok(Abandoned { report, manifest, declaration: reason.as_bytes().to_vec() })
}

pub fn resign_abandoned(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey) -> Result<Vec<Value>, String> {
    let me = hexform::encode(&key.address());
    let _turn = crate::kept::changing();
    let b = book(data, verifier)?;
    let mut gone = arr(&b, key::ABANDONED);
    let mut out = Vec::new();
    for row in gone.iter_mut() {
        let Some(note_hash) = row.get(key::NOTE_HASH).and_then(Value::as_str).map(str::to_ascii_lowercase) else { continue };
        let Some(old) = row.get(key::REPORT).and_then(Value::as_str).map(hexform::decode_form) else { continue };
        let Ok((report, _)) = doc::accept(doc::Kind::Report, &old) else { continue };
        let text = |k: &str| report.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        if text(key::VERIFIER).eq_ignore_ascii_case(&me) {
            continue;
        }
        let at = match report.get(galeed_cli::names::D_AT) {
            Some(Value::Int(i)) => *i,
            _ => 0,
        };
        let signed = find(data, verifier, &note_hash).map_err(|r| Value::Str(r)).and_then(|note| galeed_cli::papers::report_doc(key, &me, &note.bytes, &text(galeed_cli::names::D_PROTOCOL), &text(galeed_cli::names::D_MANIFEST), at, &text(galeed_cli::names::D_NOTE_MD)));
        match signed {
            Ok(bytes) => {
                if let Value::Obj(m) = row {
                    m.retain(|(k, _)| k != key::REPORT);
                    m.push((key::REPORT.to_string(), Value::Str(hexform::encode(&bytes))));
                    m.sort_by(|a, b| a.0.cmp(&b.0));
                }
                out.push(Value::Obj(vec![(key::NOTE_HASH.to_string(), Value::Str(note_hash)), (key::REPORT.to_string(), Value::Str(hexform::encode(&doc::doc_id(&bytes))))]));
            }
            Err(f) => out.push(Value::Obj(vec![(key::NOTE_HASH.to_string(), Value::Str(note_hash)), ("refused".to_string(), f)])),
        }
    }
    if out.is_empty() {
        return Ok(out);
    }
    write_book(data, verifier, arr(&b, key::ROWS), gone, arr(&b, key::REFUSALS))?;
    Ok(out)
}

fn paired_protocol<'a>(note: &'a Note, digest: &[u8]) -> &'a str {
    let _ = digest;
    &note.protocol
}


#[allow(clippy::too_many_arguments)]
pub fn refusal(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, pass_hash: &str, at: u64, place: &str, order: &str, photos: Vec<String>) -> Result<Vec<u8>, Value> {
    let named = |r: &str| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r.to_string()))]);
    let note = find(data, verifier, note_hash).map_err(|r| named(&r))?;
    let pass = crate::passes::issued_for(data, verifier, &note.hash)
        .map_err(|r| named(&r))?
        .into_iter()
        .find(|p| hexform::encode(&doc::doc_id(p)).eq_ignore_ascii_case(pass_hash))
        .ok_or_else(|| named(R_NO_PASS))?;
    let current = match crate::moves::own_current_here(data, verifier) {
        galeed_papers::current::Current::Key(k) => k,
        galeed_papers::current::Current::Unresolved => hexform::encode(&key.address()),
    };
    if !galeed_cli::papers::pass_under_current(&pass, &current) {
        return Err(named(R_PASS_LEFT_KEY));
    }
    let bytes = galeed_cli::papers::refusal_doc(key, &galeed::hexform::encode(&key.address()), &note.bytes, &pass, at, place, order, photos, &current)?;
    let _turn = crate::kept::changing();
    let b = book(data, verifier).map_err(|r| named(&r))?;
    let mut list = arr(&b, key::REFUSALS);
    list.push(Value::Obj(vec![(key::BYTES.to_string(), Value::Str(hexform::encode(&bytes))), (key::NOTE_HASH.to_string(), Value::Str(note.hash.clone())), (key::PASS.to_string(), Value::Str(hexform::encode(&pass)))]));
    write_book(data, verifier, arr(&b, key::ROWS), arr(&b, key::ABANDONED), list).map_err(|r| named(&r))?;
    galeed::marks::mark(galeed::marks::Feature::R2);
    Ok(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub note_hash: String,
    pub bytes: Vec<u8>,
    pub pass: Option<Vec<u8>>,
}

impl Kept {
    pub fn id(&self) -> String {
        tally();
        hexform::encode(&doc::doc_id(&self.bytes))
    }
}

pub fn refusals(data: &Path, verifier: &str) -> Result<Vec<Kept>, String> {
    Ok(refusals_of(&book(data, verifier)?))
}

fn refusals_of(b: &Value) -> Vec<Kept> {
    arr(b, key::REFUSALS)
        .iter()
        .filter_map(|r| {
            Some(Kept {
                note_hash: r.get(key::NOTE_HASH).and_then(Value::as_str)?.to_string(),
                bytes: hexform::decode_form(r.get(key::BYTES).and_then(Value::as_str)?),
                pass: r.get(key::PASS).and_then(Value::as_str).map(hexform::decode_form),
            })
        })
        .collect()
}

pub fn refusal_at(data: &Path, verifier: &str, k: &Kept) -> Option<u64> {
    refusal_at_of(&find(data, verifier, &k.note_hash).ok()?, k)
}

pub fn refusal_at_of(note: &Note, k: &Kept) -> Option<u64> {
    tally();
    let kept = galeed::json::read_open(&k.bytes).and_then(|v| v.get(galeed_cli::names::D_VERIFIER).and_then(Value::as_str).map(str::to_ascii_lowercase));
    let current = kept.map_or(galeed_papers::current::Current::Unresolved, galeed_papers::current::Current::Key);
    galeed_papers::pair::refusal_moment(&note.bytes, k.pass.as_deref()?, &k.bytes, &current).ok()
}

pub fn refusal_fields(k: &Kept) -> (Option<String>, usize) {
    tally();
    let v = galeed::json::read_open(&k.bytes);
    let signer = v.as_ref().and_then(|v| v.get(galeed_cli::names::D_VERIFIER)).and_then(Value::as_str).map(str::to_ascii_lowercase);
    let photos = match v.as_ref().and_then(|v| v.get(galeed_cli::names::D_PHOTOS)) {
        Some(Value::Arr(a)) => a.len(),
        _ => 0,
    };
    (signer, photos)
}

pub fn refusal_place_of(k: &Kept) -> String {
    tally();
    galeed_papers::doc::refusal_place(&k.bytes).unwrap_or_default()
}

pub const R_PASS_LEFT_KEY: &str = galeed_cli::names::R_PASS_LEFT_KEY;

pub const R_NO_PASS_KEPT: &str = "refusal-pass-not-kept";

pub fn refusal_bundle(data: &Path, verifier: &str, k: &Kept) -> Result<Vec<u8>, String> {
    let note = find(data, verifier, &k.note_hash)?;
    let pass = k.pass.as_ref().ok_or_else(|| R_NO_PASS_KEPT.to_string())?;
    galeed_cli::papers::refusal_bundle(&note.bytes, pass, &exported(&k.bytes))
}

fn exported(bytes: &[u8]) -> Vec<u8> {
    bytes.to_vec()
}


fn refusal_bundle_name(k: &Kept) -> String {
    format!("refusal-{}{}", k.id().trim_start_matches("0x"), json::FILE_EXT)
}

pub fn export_refusal(data: &Path, verifier: &str, k: &Kept) -> Result<std::path::PathBuf, String> {
    let bytes = refusal_bundle(data, verifier, k)?;
    let at = crate::actions::export_dir(data, None).join(refusal_bundle_name(k));
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}

pub use galeed_cli::papers::withdrawal as withdrawal_key;

pub const R_NOT_ABANDONED: &str = "inbox-not-abandoned";

pub fn withdrawal_bundle(data: &Path, verifier: &str, note_hash: &str) -> Result<Vec<u8>, String> {
    let note = find(data, verifier, note_hash)?;
    let row = arr(&book(data, verifier)?, key::ABANDONED)
        .into_iter()
        .rev()
        .find(|r| r.get(key::NOTE_HASH).and_then(Value::as_str).is_some_and(|h| h.eq_ignore_ascii_case(&note.hash)));
    let row = row.ok_or_else(|| R_NOT_ABANDONED.to_string())?;
    let hex = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| R_NOT_ABANDONED.to_string());
    let v = Value::Obj(vec![
        (withdrawal_key::NOTE.to_string(), Value::Str(hexform::encode(&note.bytes))),
        (withdrawal_key::REPORT.to_string(), Value::Str(hex(key::REPORT)?)),
        (withdrawal_key::STATEMENT.to_string(), Value::Str(hex(key::MANIFEST)?)),
    ]);
    json::canonical(&v).map_err(|t| t.name().to_string())
}

fn withdrawal_bundle_name(note_hash: &str) -> String {
    format!("withdrawal-{}{}", note_hash.trim().trim_start_matches("0x").to_ascii_lowercase(), json::FILE_EXT)
}

pub fn export_withdrawal(data: &Path, verifier: &str, note_hash: &str, dir: Option<&Path>) -> Result<std::path::PathBuf, String> {
    let bytes = withdrawal_bundle(data, verifier, note_hash)?;
    let at = crate::actions::export_dir(data, dir).join(withdrawal_bundle_name(note_hash));
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}

pub fn abandoned(data: &Path, verifier: &str) -> Result<Vec<(String, Vec<u8>, String)>, String> {
    Ok(arr(&book(data, verifier)?, key::ABANDONED)
        .iter()
        .filter_map(|r| {
            Some((
                r.get(key::NOTE_HASH).and_then(Value::as_str)?.to_string(),
                hexform::decode_form(r.get(key::REPORT).and_then(Value::as_str)?),
                r.get(key::REASON).and_then(Value::as_str).unwrap_or_default().to_string(),
            ))
        })
        .collect())
}

pub fn till_deadline(note: &Note, now: u64) -> i128 {
    i128::from(note.deadline) - i128::from(now)
}

pub fn verdict_of(result: &Value) -> String {
    result.get("verdict").and_then(Value::as_str).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note_of(judge: &str, audit: Option<Value>) -> Note {
        Note { hash: "0xaa".into(), bytes: Vec::new(), judge: judge.into(), verifier: String::new(), protocol: String::new(), case: Value::Null, issued: 0, deadline: 0, scope_md: String::new(), audit, abandoned: false, current: None }
    }

    fn listed(serves: &[&str], elements: Vec<galeed_cli::service::Element>) -> crate::served::Listed {
        crate::served::Listed { said: crate::served::Said::Service(serves.iter().map(|a| a.to_string()).collect()), current: String::new(), owed: crate::served::Owed::Nothing, read_at: 1, sourcing: "agreed".into(), elements, since: Vec::new() }
    }

    fn el(e: &str, addrs: &[&str], judges: Option<&[&str]>) -> galeed_cli::service::Element {
        galeed_cli::service::Element { element: e.into(), addrs: addrs.iter().map(|a| a.to_string()).collect(), guild_judges: judges.map(|j| j.iter().map(|a| a.to_string()).collect()), names_me: galeed_cli::service::Counter::Mutual }
    }

    const J: &str = "0x00000000000000000000000000000000000000d1";
    const G: &str = "0x00000000000000000000000000000000000000d2";

    #[test]
    fn a_note_is_marked_against_the_list_and_never_refused_for_its_relation() {
        let l = listed(&[J], vec![el(J, &[J], None)]);
        assert_eq!(relation(Some(&l), &[], &note_of(J, None)), Relation::Served(vec![crate::served::Pairing { element: J.into(), address: J.into() }]));
        assert_eq!(relation(Some(&l), &[], &note_of(G, None)), Relation::Outside, "关系外的标出");
        assert_eq!(relation(None, &[], &note_of(J, None)), Relation::ListUnread);
    }

    #[test]
    fn a_guild_seat_stands_only_on_the_track_judged_on_chain() {
        let l = listed(&[G], vec![el(G, &[G], Some(&[J]))]);
        let n = note_of(J, None);
        assert_eq!(relation(Some(&l), &[], &n), Relation::TrackUnchecked(None), "离线即轨未核");
        assert_eq!(relation(Some(&l), &[("0xaa".into(), Track::Unread("chain".into()), 1)], &n), Relation::TrackUnchecked(Some("chain".into())));
        assert_eq!(relation(Some(&l), &[("0xaa".into(), Track::Guild(G.into()), 1)], &n), Relation::Served(vec![crate::served::Pairing { element: G.into(), address: G.into() }]), "联网判成行会轨即在役");
        assert_eq!(relation(Some(&l), &[("0xaa".into(), Track::Personal, 1)], &n), Relation::Outside, "个人轨不借行会的名单");
    }

    fn state(result: &Value, k: &str) -> Option<String> {
        result.get("checks").and_then(|c| c.get(k)).and_then(|c| c.get("state")).and_then(Value::as_str).map(str::to_string)
    }

    fn checked(audit: &[u8]) -> Value {
        let note = include_bytes!("../testdata/door/d001_note.json");
        let audit = json::read_open(audit).unwrap();
        door::decide(&Inputs { note: &note[..], pass: None, now: Some(1250), ledger: ledger_of(Some(&audit)), bench: Bench::Absent, current: galeed_papers::current::Current::Unresolved })
    }

    #[test]
    fn entries_that_arrive_only_carried_are_read_by_the_inbox_door() {
        let r = checked(include_bytes!("../testdata/door/d021_audit_dispatch_carried.json"));
        assert_eq!((state(&r, "ledger").as_deref(), state(&r, "anchor").as_deref()), (Some("PASS"), Some("PASS")), "只以携带字节到场的派遣照新核答");
        let r = checked(include_bytes!("../testdata/door/d024_audit_not_dispatched_complete.json"));
        assert_eq!((state(&r, "ledger").as_deref(), state(&r, "anchor").as_deref()), (Some("PASS"), Some("FAIL")), "携带来的创世认得出根:有账本,只是没派");
    }

    #[test]
    fn a_dispatch_moment_comes_from_the_audit_input_only() {
        let note = include_bytes!("../testdata/door/d001_note.json");
        let with = |a: &[u8]| Note::of(&note[..], Some(json::read_open(a).unwrap())).unwrap().moment();
        assert_eq!(with(include_bytes!("../testdata/door/d021_audit_dispatch_carried.json")), Some(1500));
        assert_eq!(with(include_bytes!("../testdata/door/d024_audit_not_dispatched_complete.json")), None, "没派即无时刻");
        assert_eq!(Note::of(&note[..], None).unwrap().moment(), None, "无审计输入即无时刻");
    }

    struct Retiring {
        ma: String,
        mc: String,
        genesis: Vec<u8>,
        sent: Vec<u8>,
        hand: Vec<u8>,
        late: Vec<u8>,
        stranger: Vec<u8>,
    }

    const SENT_NOTE: &str = "0x00000000000000000000000000000000000000000000000000000000000000a1";
    const LATE_NOTE: &str = "0x00000000000000000000000000000000000000000000000000000000000000a2";

    fn retiring() -> Retiring {
        use galeed::cryptox::{self, Privkey};
        let key = |n: u8| Privkey::from_bytes(&[n; 32]).unwrap();
        let (m, c) = (key(9), key(11));
        let (ma, mb, mc) = (hexform::encode(&m.address()), hexform::encode(&key(10).address()), hexform::encode(&c.address()));
        let signed = |k: &Privkey, who: &str, ty: &str, seq: u64, prev: Option<&[u8]>, body: Value| {
            let pid = prev.map(|p| hexform::encode(&cryptox::sha256(p)));
            galeed::envelope::assemble(who, ty, seq, pid.as_deref(), body, |b: &[u8]| galeed::sign::sign_as(k, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig))).unwrap().unwrap()
        };
        let read = |t: String| json::read_open(t.as_bytes()).unwrap();
        let genesis = signed(&m, &ma, galeed::body::GENESIS, 0, None, read(r#"{"statement_md":"seat"}"#.into()));
        let sent = signed(&m, &ma, galeed_papers::literals::DISPATCH, 1, Some(&genesis), read(format!(r#"{{"{}":"{SENT_NOTE}"}}"#, key::NOTE_HASH)));
        let hand = signed(&m, &ma, galeed::body::SUCCESSION, 2, Some(&sent), read(format!(r#"{{"to":"{mb}","kind":"keyrotation","effective":0,"statement_md":""}}"#)));
        let late = signed(&m, &ma, galeed_papers::literals::DISPATCH, 3, Some(&hand), read(format!(r#"{{"{}":"{LATE_NOTE}"}}"#, key::NOTE_HASH)));
        let stranger = signed(&c, &mc, galeed::body::GENESIS, 0, None, read(r#"{"statement_md":"another"}"#.into()));
        Retiring { ma, mc, genesis, sent, hand, late, stranger }
    }

    fn audit_of(r: &Retiring, rows: &[(&[u8], u64)]) -> Value {
        let anchors: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(i, (entry, at))| format!(r#"{{"chainId":1,"blockNumber":{},"blockTimestamp":{at},"tx":"0x{:064x}","sender":"{}","hash":"{}","verdict":"counted","entry":"{}"}}"#, i + 1, i + 1, r.ma, hexform::encode(&galeed::cryptox::sha256(entry)), hexform::encode(entry)))
            .collect();
        json::read_open(format!(r#"{{"root":"{}","anchors":[{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":1000,"registries":["0x1111111111111111111111111111111111111111"],"senders":["{}"]}}]}}}}"#, r.ma, anchors.join(","), r.ma).as_bytes()).unwrap()
    }

    fn note_on(hash: &str, judge: &str, audit: Option<Value>) -> Note {
        Note { hash: hash.into(), ..note_of(judge, audit) }
    }

    fn pile(r: &Retiring, audit: &Value) -> Vec<Vec<u8>> {
        piles_of(&[note_on(SENT_NOTE, &r.ma, Some(audit.clone()))]).remove(0).1
    }

    #[test]
    fn a_dispatch_the_retired_key_signs_and_carries_after_retiring_is_neither_cited_nor_timed_nor_a_seat_key() {
        let r = retiring();
        let before = audit_of(&r, &[(&r.genesis, 10), (&r.sent, 20), (&r.stranger, 25), (&r.hand, 30), (&r.late, 31)]);
        let mut want = vec![r.genesis.clone(), r.sent.clone(), r.stranger.clone(), r.hand.clone()];
        want.sort();
        assert_eq!(pile(&r, &before), want, "signed and carried before the hand-off: counted; carried after it: not");
        assert_eq!(note_on(SENT_NOTE, &r.ma, Some(before.clone())).moment(), Some(20), "a dispatch carried before retiring keeps its block time");
        assert_eq!(note_on(LATE_NOTE, &r.ma, Some(before.clone())).moment(), None, "a dispatch the retired key carried after retiring has no block time");
        assert!(seat_keys(&note_on(SENT_NOTE, &r.ma, Some(before))).contains(&r.mc), "a key carried before retiring is a seat key");
        let after = audit_of(&r, &[(&r.genesis, 10), (&r.sent, 20), (&r.hand, 30), (&r.stranger, 31)]);
        assert!(!seat_keys(&note_on(SENT_NOTE, &r.ma, Some(after.clone()))).contains(&r.mc), "a key the retired key carried after retiring is no seat key");
        assert!(!pile(&r, &after).contains(&r.stranger));
    }

    #[test]
    fn the_hand_offs_own_second_is_judged_where_the_audit_judges_it() {
        let r = retiring();
        for (form, rows) in [
            ("signed past the retiring seq in the hand-off's second", vec![(&r.genesis[..], 10), (&r.sent[..], 20), (&r.hand[..], 30), (&r.late[..], 30)]),
            ("signed below the retiring seq in the hand-off's second", vec![(&r.genesis[..], 10), (&r.sent[..], 30), (&r.hand[..], 30), (&r.late[..], 31)]),
        ] {
            let audit = audit_of(&r, &rows);
            let input = galeed::audit::read_input(&audit).unwrap();
            let kept: Vec<Vec<u8>> = galeed::audit::kept_carried(&input).into_iter().map(<[u8]>::to_vec).collect();
            assert_eq!(pile(&r, &audit), kept, "{form}: the cited pile is the audit's");
            let sent_at = rows.iter().find(|(e, _)| *e == &r.sent[..]).map(|(_, at)| *at);
            assert_eq!(note_on(SENT_NOTE, &r.ma, Some(audit.clone())).moment(), sent_at.filter(|_| kept.contains(&r.sent)), "{form}");
            assert_eq!(note_on(LATE_NOTE, &r.ma, Some(audit)).moment(), None, "{form}: past the retiring seq is not counted");
        }
    }

    #[test]
    fn an_audit_input_that_does_not_read_leaves_the_three_readers_as_they_were() {
        let r = retiring();
        let bad = json::read_open(br#"{"root":"not-an-address","anchors":[],"basis":{}}"#).unwrap();
        let n = note_on(SENT_NOTE, &r.ma, Some(bad));
        assert_eq!(n.moment(), None);
        assert_eq!(seat_keys(&n), vec![r.ma.clone()]);
        assert!(piles_of(&[n]).is_empty());
    }
}
