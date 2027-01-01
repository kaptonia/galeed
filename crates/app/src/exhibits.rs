use crate::casepost::{self as cp, Home};
use crate::verdict::Committed;
use galeed::json::Value;
use galeed_casepost::book::{self, Find, Me, Session};
use galeed_casepost::hidden;
use galeed_casepost::host::Said;
use galeed_casepost::letter::{self, Case, Draft, Letter, Line, Type};
use galeed_casepost::post::{self, Book, CaseRef, Delivery, Out, Stored};
use galeed_casepost::transcript::{Original, Paper};
use std::path::{Path, PathBuf};

pub const CHECKING: &str = "checking";
pub const CHECKED: &str = "checked";
pub const UNMATCHED: &str = "unmatched";
pub const UNREAD: &str = "unread";

pub const OF_FILES: &str = "files";
pub const OF_MANIFEST: &str = "manifest";
pub const OF_CHAIN: &str = "chain";
pub const OF_LINE: &str = "line";
pub const LOCKED: &str = "locked";
pub const UNWRITTEN: &str = "unwritten";

pub const CLASS_PARTY: &str = "party";
pub const CLASS_VERIFIER: &str = "verifier";
pub const CLASS_SEAT: &str = "judge";

pub const ROW_WAITING: &str = "waiting";
pub const ROW_LANDED: &str = "landed";
pub const ROW_MISSING: &str = "missing";

pub const E_NOT_IN_STORE: &str = "E_EV_NOT_IN_STORE";
pub const E_NOT_CHECKED: &str = "E_EV_NOT_CHECKED";
pub const E_EXISTS: &str = "E_EV_EXISTS";
pub const E_UNSAVED: &str = "E_EV_UNSAVED";
pub const E_NO_FILES: &str = "E_EV_NO_FILES";
pub const E_NOT_COMMITTED: &str = "E_EV_NOT_COMMITTED";
pub const E_PACK: &str = "E_EV_PACK";
pub const E_CHAIN: &str = "E_EV_CHAIN";
pub const E_ON_CHAIN: &str = "E_EV_ON_CHAIN";
pub const E_SEALED: &str = "E_EV_SEALED";
pub const NAMES: [&str; 10] = [E_SEALED, E_NOT_IN_STORE, E_NOT_CHECKED, E_EXISTS, E_UNSAVED, E_NO_FILES, E_NOT_COMMITTED, E_PACK, E_CHAIN, E_ON_CHAIN];

fn no(name: &str, detail: impl std::fmt::Display) -> Said {
    (name.to_string(), detail.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub state: String,
    pub why: Option<String>,
}

impl Verdict {
    fn of(state: &str, why: Option<&str>) -> Verdict {
        Verdict { state: state.to_string(), why: why.map(str::to_string) }
    }

    pub fn settled(&self) -> bool {
        self.state == CHECKED || (self.state == UNMATCHED && self.why.as_deref() != Some(OF_CHAIN))
    }
}

pub fn verdict_in(b: &Book, id: &str) -> Verdict {
    match b.files.iter().find(|(i, _, _)| i == id) {
        Some((_, state, why)) => Verdict { state: state.clone(), why: why.clone() },
        None => Verdict::of(CHECKING, None),
    }
}

pub fn receipt_of<'a>(b: &'a Book, id: &str) -> Option<&'a Stored> {
    b.entries.iter().find(|e| e.mine && letter::read(&e.letter).is_some_and(|l| l.kind == Type::Receipt && l.replies.is_some_and(|r| galeed_casepost::hexs::lower(&r) == id)) && !b.deliveries(&e.letter.id_hex()).is_empty())
}

pub fn evidence_face(data: &Path, owner: &str, b: &Book, e: &Stored, l: &Letter) -> Value {
    let id = e.letter.id_hex();
    let words = cp::RoleWords::of(data, owner, &l.case);
    let v = verdict_in(b, &id);
    let manifest = l.manifest.clone().unwrap_or_default();
    let root = crate::account::root_of(data, owner);
    let kept = landed_of(data, &root, &l.case.venue, &l.case.case_id).into_iter().find(|x| x.manifest.eq_ignore_ascii_case(&manifest));
    let settled = v.settled();
    let it = item_of(kept.as_ref(), Some(&InBook { manifest: manifest.clone(), verdict: v.clone(), files: blobs_of(l) }));
    let v = if kept.is_some() && !settled { Verdict::of(CHECKED, None) } else { v };
    let receipt = receipt_of(b, &id).map_or(Value::Null, |r| {
        let rid = r.letter.id_hex();
        obj(vec![("id", s(&rid)), ("delivery", delivery_face(&words, &b.deliveries(&rid)))])
    });
    obj(vec![
        ("manifest", s(&manifest)),
        ("files", Value::Int(it.files.unwrap_or(0))),
        ("messages", it.messages.map_or(Value::Null, Value::Int)),
        ("note", it.note.map_or(Value::Null, Value::Str)),
        ("opened", it.opened.map_or(Value::Null, Value::Bool)),
        ("state", s(&v.state)),
        ("why", v.why.map_or(Value::Null, Value::Str)),
        ("receipt", receipt),
    ])
}

pub fn delivery_face(words: &cp::RoleWords, ds: &[Delivery]) -> Value {
    let to = ds.iter().map(|d| obj(vec![("address", s(&d.address)), ("role", s(&words.row(&d.seat))), ("state", s(&d.state)), ("why", d.why.clone().map_or(Value::Null, Value::Str))])).collect();
    obj(vec![("sending", Value::Bool(ds.iter().any(|d| d.state == "sending"))), ("to", Value::Arr(to))])
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(mut m: Vec<(&str, Value)>) -> Value {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn sha_hex(b: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(b))
}

pub fn targets_of(inbox: &[String]) -> Vec<String> {
    if inbox.is_empty() { post::directory() } else { book::targets(&post::directory(), inbox) }
}

pub fn send_tracked(h: &Home, owner: &str, c: &CaseRef, line: &Line, seat: Option<&str>, d: Draft) -> Result<Out, Said> {
    crate::casepost::card_first(h, owner);
    let now = h.now;
    let set = post::need_on(h)?;
    let rid = post::case_record(&c.case);
    let book0 = post::load(h, owner, &rid)?.unwrap_or_else(|| post::fresh(owner, c));
    match post::stands(h, owner, c.case.chain, 0) {
        post::Stand::Yes => {}
        post::Stand::HandedOver(now) => return Err((post::E_NOT_CURRENT.to_string(), format!("{owner} was handed over to {now} on chain {}", c.case.chain))),
        post::Stand::NotYet => return Err((post::E_CHAIN_UNREAD.to_string(), format!("the key of {owner} on chain {} is not read yet", c.case.chain))),
        post::Stand::Unread(s) => return Err(s),
    }
    let m = h.members(owner, &c.case)?;
    let me = Me::of(h, owner)?;
    let mut d = d;
    let mut dir = Session::new(&post::directory(), now);
    let mut targets: Vec<([u8; 32], Vec<String>)> = Vec::new();
    let mut rows: Vec<Delivery> = Vec::new();
    for x in m.on(line) {
        if x.address.eq_ignore_ascii_case(owner) || seat.is_some_and(|o| !o.eq_ignore_ascii_case(&x.stands_for)) {
            continue;
        }
        let row = |state: &str, why: Option<&str>| Delivery { address: x.address.clone(), seat: post::role_word(&m, &x.address), state: state.into(), why: why.map(str::to_string), stands_for: x.stands_for.clone() };
        if book0.member_closed(&x.address) {
            rows.push(row("closed", None));
            continue;
        }
        match dir.find(&x.address) {
            Find::Open { key, inbox, .. } => {
                targets.push((key, targets_of(&inbox)));
                rows.push(row("sending", None));
            }
            Find::Off { .. } => rows.push(row("off", None)),
            Find::NotSetUp => rows.push(row("none", None)),
            Find::Unreachable => rows.push(row("failed", Some(crate::casepost::WHY_DIRECTORY_DOWN))),
            Find::Conflict => rows.push(row("conflict", None)),
        }
    }
    dir.close();
    if let Some(o) = seat.filter(|_| rows.is_empty()) {
        return Err((post::E_UNSENT.to_string(), format!("no member of line {} sits for {o}", line.word())));
    }
    d.to = targets.iter().map(|(k, _)| *k).chain(std::iter::once(me.key)).collect();
    let letter = {
        let _g = post::guard();
        let mut b = post::load(h, owner, &rid)?.unwrap_or(book0);
        let letter = d.sign(&me.comm, b.next_at(now)).map_err(galeed_casepost::host::said)?;
        let seq = b.push(line.clone(), letter.clone(), Vec::new(), owner, true, now, crate::casepost::stamp());
        b.set_deliveries(&letter.id_hex(), rows.clone());
        b.save(h)?;
        (letter, seq)
    };
    let (letter, seq) = letter;
    for (k, relays) in &targets {
        let sent = book::deliver(&letter, &[], k, relays, &me.comm, now);
        let (state, why) = match &sent {
            Ok(x) if x.delivered() => ("delivered", None),
            Ok(x) => ("failed", Some(post::why_word(x.why().map(|r| r.name).unwrap_or(galeed_casepost::refuse::RELAY_DOWN)))),
            Err(r) => ("failed", Some(post::why_word(r.name))),
        };
        if let Some(r) = rows.iter_mut().find(|r| r.state == "sending") {
            r.state = state.into();
            r.why = why;
        }
    }
    let _ = book::deliver(&letter, &[], &me.key, &book::targets(&post::directory(), &set.inbox), &me.comm, now);
    let _g = post::guard();
    if let Some(mut b) = post::load(h, owner, &rid)? {
        b.set_deliveries(&letter.id_hex(), rows.clone());
        b.save(h)?;
    }
    Ok(Out { id: letter.id_hex(), seq, to: rows })
}

fn set_verdict(h: &Home, owner: &str, c: &CaseRef, id: &str, v: &Verdict) -> Result<(), Said> {
    let _g = post::guard();
    let mut b = post::book_of(h, owner, c)?;
    b.set_file(id, &v.state, v.why.clone());
    b.save(h)
}

pub struct Opened {
    pub raw: Vec<u8>,
    pub manifest: galeed_evidence::Manifest,
    pub files: Vec<(galeed_evidence::FileItem, Vec<u8>)>,
}

fn manifest_matches(raw: &[u8], said: &str) -> bool {
    galeed_evidence::check(raw).is_ok() && sha_hex(raw).eq_ignore_ascii_case(said)
}


pub fn open_parts(parts: &[Vec<u8>], said: &str, ids: &[galeed::cryptox::AgeIdentity]) -> Result<Opened, &'static str> {
    let opened: Vec<Vec<u8>> = parts.iter().flat_map(|p| ids.iter().filter_map(move |id| galeed_evidence::decrypt(id, p))).collect();
    let raw = opened.iter().find(|b| manifest_matches(b, said)).cloned().ok_or(OF_MANIFEST)?;
    let manifest = galeed_evidence::check(&raw).map_err(|_| OF_MANIFEST)?;
    let mut files = Vec::new();
    for item in &manifest.files {
        let found = opened.iter().find(|b| b.len() as u64 == item.bytes() && sha_hex(b).eq_ignore_ascii_case(item.sha256())).ok_or(OF_FILES)?;
        files.push((item.clone(), found.clone()));
    }
    Ok(Opened { raw, manifest, files })
}

pub fn on_chain(rows: &[Committed], manifest: &str, by: &[String]) -> bool {
    rows.iter().any(|r| r.manifest.eq_ignore_ascii_case(manifest) && by.iter().any(|b| b.eq_ignore_ascii_case(&r.by)))
}


fn unread_chain(why: &str) -> Verdict {
    Verdict::of(UNREAD, Some(&format!("{OF_CHAIN}: {why}")))
}

pub fn chain_verdict(read: Result<Vec<Committed>, String>, manifest: &str, by: &[String]) -> Option<Verdict> {
    match read {
        Err(why) => Some(unread_chain(&why)),
        Ok(rows) if !on_chain(&rows, manifest, by) => Some(Verdict::of(UNMATCHED, Some(OF_CHAIN))),
        Ok(_) => None,
    }
}

fn fetch_kind(name: &str) -> Option<&'static str> {
    (name == galeed_casepost::refuse::FILE_HASH).then_some(OF_FILES)
}


pub fn landable(items: &[galeed_evidence::FileItem], manifest: &str) -> bool {
    let mut taken: Vec<(String, &str)> = vec![(crate::verdict::MANIFEST_FILE.to_ascii_lowercase(), manifest)];
    for item in items {
        let Some(name) = crate::dossier::dossier_name(item.name()) else { return false };
        let folded = name.to_ascii_lowercase();
        match taken.iter().find(|(n, _)| *n == folded) {
            Some((_, sha)) if !sha.eq_ignore_ascii_case(item.sha256()) => return false,
            Some(_) => {}
            None => taken.push((folded, item.sha256())),
        }
    }
    true
}


fn write_pack(dir: &Path, o: &Opened) -> Result<(), String> {
    galeed_store::local::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (item, bytes) in &o.files {
        let name = crate::dossier::dossier_name(item.name()).ok_or_else(|| item.name().to_string())?;
        galeed_store::local::write(&dir.join(name), bytes).map_err(|e| e.to_string())?;
    }
    galeed_store::local::write(&dir.join(crate::verdict::MANIFEST_FILE), &o.raw).map_err(|e| e.to_string())
}

pub fn land(data: &Path, root: &str, case_id: &str, manifest: &str, o: &Opened, by: &str, now: u64) -> Result<PathBuf, String> {
    let dir = crate::verdict::pack_dir(data, root, case_id, manifest).ok_or_else(|| root.to_string())?;
    let whole = galeed_store::local::is_file(&dir.join(crate::verdict::MANIFEST_FILE));
    match write_pack(&dir, o).and_then(|()| crate::dossier::landed(data, root, case_id, manifest, Some(by), now)) {
        Ok(()) => Ok(dir),
        Err(why) => {
            if !whole {
                let _ = galeed_store::local::remove_dir_all(&dir);
            }
            Err(why)
        }
    }
}

pub struct Checking<'a> {
    pub data: &'a Path,
    pub owner: &'a str,
    pub now: u64,
    pub ids: Result<Vec<galeed::cryptox::AgeIdentity>, String>,
}

pub type ChainOf<'a> = dyn FnMut(&str) -> Result<(Vec<Committed>, Vec<String>), String> + 'a;

fn stopped() -> bool {
    galeed_casepost::halt::on()
}

fn receipt(h: &Home, owner: &str, c: &CaseRef, e: &Stored, l: &Letter, said: &str) -> Result<Out, Said> {
    let mut r = Draft::new(&c.case, &e.line, Type::Receipt);
    r.replies = Some(e.letter.id);
    r.got = l.blobs.iter().map(|b| b.ox).collect();
    r.manifest = Some(said.to_string());
    let Line::Party(seat) = &e.line else { return Err((post::E_NOT_MINE.to_string(), e.line.word())) };
    send_tracked(h, owner, c, &e.line, Some(seat), r)
}

impl Checking<'_> {
    pub fn one(&self, c: &CaseRef, e: &Stored, chain: &mut ChainOf<'_>, receipted: bool) -> Option<Verdict> {
        let h = cp::laid(self.data, self.now);
        let Some(l) = letter::read(&e.letter) else { return Some(Verdict::of(UNMATCHED, Some(OF_MANIFEST))) };
        let party = match &e.line {
            Line::Party(a) => a.clone(),
            Line::Group => return Some(Verdict::of(UNMATCHED, Some(OF_LINE))),
        };
        let Some(said) = l.manifest.clone() else { return Some(Verdict::of(UNMATCHED, Some(OF_MANIFEST))) };
        let me = match Me::of(&h, self.owner) {
            Ok(m) => m,
            Err((n, _)) => return Some(Verdict::of(UNREAD, Some(&n))),
        };
        let mut d = Session::new(&post::directory(), self.now);
        let also = match d.find(&e.from) {
            Find::Open { files, .. } => files,
            _ => Vec::new(),
        };
        d.close();
        let mut parts: Vec<Vec<u8>> = Vec::new();
        for b in &l.blobs {
            let Some(key) = e.keys.iter().find(|k| galeed_casepost::file::sha256(k.as_slice()) == b.key_hash) else { return Some(Verdict::of(UNMATCHED, Some(OF_FILES))) };
            match book::get_file(b, key, &also, &me.comm, self.now) {
                Ok(p) => parts.push(p),
                Err(r) => match fetch_kind(r.name) {
                    Some(k) => return Some(Verdict::of(UNMATCHED, Some(k))),
                    None => return Some(Verdict::of(UNREAD, Some(r.name))),
                },
            }
        }
        let ids = match &self.ids {
            Ok(ids) if !ids.is_empty() => ids,
            Ok(_) => return Some(Verdict::of(UNREAD, Some(LOCKED))),
            Err(why) => return Some(Verdict::of(UNREAD, Some(&format!("{LOCKED}: {why}")))),
        };
        let opened = match open_parts(&parts, &said, ids) {
            Ok(o) => o,
            Err(which) => return Some(Verdict::of(UNMATCHED, Some(which))),
        };
        let (rows, mut by) = match chain(&party) {
            Ok(x) => x,
            Err(why) => return Some(unread_chain(&why)),
        };
        by.push(e.from.to_ascii_lowercase());
        if let Some(v) = chain_verdict(Ok(rows), &said, &by) {
            return Some(v);
        }
        if !landable(&opened.manifest.files, &said) {
            return Some(Verdict::of(UNMATCHED, Some(OF_MANIFEST)));
        }
        if stopped() {
            return None;
        }
        let root = crate::account::root_of(self.data, self.owner);
        if let Err(why) = land(self.data, &root, &c.case.case_id, &said, &opened, &party, self.now) {
            return Some(Verdict::of(UNREAD, Some(&format!("{UNWRITTEN}: {why}"))));
        }
        if !receipted && !stopped() {
            let _ = receipt(&h, self.owner, c, e, &l, &said);
        }
        Some(Verdict::of(CHECKED, None))
    }
}

pub enum Done {
    Yes,
    ReceiptOnly,
    No,
}

pub fn done_of(v: &Verdict, registered: bool, receipted: bool) -> Done {
    match (v.state.as_str(), registered, receipted) {
        (CHECKED, true, true) => Done::Yes,
        (CHECKED, true, false) => Done::ReceiptOnly,
        (CHECKED, false, _) => Done::No,
        _ if v.settled() => Done::Yes,
        _ => Done::No,
    }
}


pub type Wire = (galeed_cli::net::Net, galeed_chain::endpoints::Endpoints);

fn open_case(data: &Path, owner: &str, chain: u64) -> Result<Wire, String> {
    let root = crate::account::root_of(data, owner);
    let w = crate::endpoints::chain_line(data, &root, chain).ok_or_else(|| crate::endpoints::R_NO_NODES.to_string())?;
    crate::publish::Line::Wire(&w).open(chain).map_err(|e| e.to_string())
}

pub fn submitted(read: &crate::publish::CommittedRead) -> Vec<Committed> {
    read.every.clone()
}


pub(crate) fn committed_on(w: &Wire, c: &CaseRef) -> Result<Vec<Committed>, String> {
    let ask = crate::publish::CommittedAsk { contract: c.case.venue.clone(), case_id: c.case.case_id.clone(), from_block: w.1.start(c.case.chain), page_blocks: None };
    crate::publish::committed_all(&w.0, &w.1, c.case.chain, &ask).map(|r| submitted(&r)).map_err(|r| r.says())
}

pub fn committed_of(data: &Path, owner: &str, c: &CaseRef) -> Result<Vec<Committed>, String> {
    committed_on(&open_case(data, owner, c.case.chain)?, c)
}

fn said_text((name, detail): Said) -> String {
    if detail.is_empty() { name } else { format!("{name}: {detail}") }
}

pub fn check_owner(data: &Path, owner: &str, now: u64, only: Option<&Case>) -> usize {
    let h = cp::laid(data, now);
    let Ok(books) = post::books(&h, owner) else { return 0 };
    let root = crate::account::root_of(data, owner);
    let mut ck = Checking { data, owner, now, ids: Err(String::new()) };
    let mut have_ids = false;
    let mut checked = 0;
    for b in books {
        let Some(case) = b.case.clone().filter(|c| only.is_none_or(|o| o == c)) else { continue };
        let c = CaseRef { case, title: String::new(), seat: cp::SEAT_WORD.to_string() };
        let mut wire: Option<Result<Wire, String>> = None;
        let mut rows: Option<Result<Vec<Committed>, String>> = None;
        let mut keys: Vec<(String, Result<Vec<String>, String>)> = Vec::new();
        let mut chain = |party: &str| -> Result<(Vec<Committed>, Vec<String>), String> {
            let w = wire.get_or_insert_with(|| open_case(data, owner, c.case.chain)).as_ref().map_err(Clone::clone)?;
            let r = rows.get_or_insert_with(|| committed_on(w, &c)).clone()?;
            let k = match keys.iter().find(|(p, _)| p.eq_ignore_ascii_case(party)) {
                Some((_, k)) => k.clone(),
                None => {
                    let k = stands_for(&w.0, &w.1, c.case.chain, party).map_err(said_text);
                    keys.push((party.to_string(), k.clone()));
                    k
                }
            }?;
            Ok((r, k))
        };
        let landed = crate::dossier::registered_by(data, &root);
        for e in &b.entries {
            if stopped() {
                return checked;
            }
            if e.mine {
                continue;
            }
            let Some(l) = letter::read(&e.letter).filter(|l| l.kind == Type::Evidence) else { continue };
            let id = e.letter.id_hex();
            let v = verdict_in(&b, &id);
            let registered = l.manifest.as_deref().is_some_and(|m| landed.iter().any(|r| r.case.eq_ignore_ascii_case(&c.case.case_id) && r.manifest.eq_ignore_ascii_case(m)));
            let receipted = receipt_of(&b, &id).is_some();
            match done_of(&v, registered, receipted) {
                Done::Yes => continue,
                Done::ReceiptOnly => {
                    if let Some(m) = l.manifest.as_deref() {
                        let _ = receipt(&h, owner, &c, e, &l, m);
                    }
                    continue;
                }
                Done::No => {}
            }
            if !have_ids {
                ck.ids = crate::keybind::identities(data, &crate::account::Signer::of(data, owner));
                have_ids = true;
            }
            let Some(v) = ck.one(&c, e, &mut chain, receipted) else { return checked };
            let _ = set_verdict(&h, owner, &c, &id, &v);
            checked += 1;
        }
    }
    checked
}

pub fn check_all(data: &Path, now: u64, only: Option<&Case>) -> usize {
    if stopped() {
        return 0;
    }
    cp::judges().iter().map(|(owner, _)| check_owner(data, owner, now, only)).sum()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landed {
    pub manifest: String,
    pub at: u64,
    pub by: Option<String>,
    pub files: u64,
    pub messages: Option<u64>,
    pub note: Option<String>,
    pub sealed: bool,
    pub refused: Option<String>,
    pub papers: Vec<(String, Paper)>,
    pub unverified: Vec<Unverified>,
    pub listed: Vec<([u8; 32], bool)>,
}

pub const SEEN_HIDDEN: &str = "hidden";
pub const SEEN_SAME: &str = "same";
pub const SEEN_NONE: &str = "none";
pub const SEEN_UNREAD: &str = "unread";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Hidden(u64),
    Same(u64),
    None,
    Unread,
}

impl Seen {
    pub fn word(self) -> &'static str {
        match self {
            Seen::Hidden(_) => SEEN_HIDDEN,
            Seen::Same(_) => SEEN_SAME,
            Seen::None => SEEN_NONE,
            Seen::Unread => SEEN_UNREAD,
        }
    }

    pub fn got_at(self) -> Option<u64> {
        match self {
            Seen::Hidden(t) | Seen::Same(t) => Some(t),
            Seen::None | Seen::Unread => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attached {
    Matched,
    Missing,
    NotReceived,
}

impl Attached {
    pub fn word(self) -> &'static str {
        match self {
            Attached::Matched => "matched",
            Attached::Missing => "missing",
            Attached::NotReceived => "notReceived",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub file: String,
    pub id: String,
    pub line: String,
    pub from: String,
    pub role: Option<(&'static str, String)>,
    pub at: u64,
    pub kind: Type,
    pub words: String,
    pub seen: Option<Seen>,
    pub attached: Option<Attached>,
}

impl Handed {
    pub fn face(&self) -> Value {
        obj(vec![
            ("file", s(&self.file)),
            ("id", s(&self.id)),
            ("line", s(&self.line)),
            ("from", s(&self.from)),
            ("role", self.role.as_ref().map_or(Value::Null, |(class, role)| s(if *class == CLASS_SEAT { class } else { role }))),
            ("at", Value::Int(self.at)),
            ("kind", s(if self.kind == Type::File { "file" } else { "text" })),
            ("case", s(if self.seen.is_some() { "this" } else { "other" })),
            ("seen", self.seen.map_or(Value::Null, |x| s(x.word()))),
            ("gotAt", self.seen.and_then(Seen::got_at).map_or(Value::Null, Value::Int)),
            ("attached", self.attached.map_or(Value::Null, |x| s(x.word()))),
        ])
    }
}

fn seen_of(book: Option<&Book>, party: &dyn Fn(&str) -> bool, o: &Original) -> Seen {
    let Some(b) = book else { return Seen::Unread };
    match hidden::held(b, party, &o.letter, &o.from) {
        Some(stand) => Seen::Hidden(stand.got_at),
        None => b.entries.iter().find(|e| e.letter.id == o.letter.id).map_or(Seen::None, |e| Seen::Same(e.got_at)),
    }
}


fn attached_of(listed: &[([u8; 32], bool)], o: &Original) -> Option<Attached> {
    let all: Vec<[u8; 32]> = listed.iter().map(|(x, _)| *x).collect();
    let here: Vec<[u8; 32]> = listed.iter().filter(|(_, here)| *here).map(|(x, _)| *x).collect();
    Some(match (hidden::file_among(&o.letter, &here)?, hidden::file_among(&o.letter, &all)?) {
        (true, _) => Attached::Matched,
        (false, true) => Attached::NotReceived,
        (false, false) => Attached::Missing,
    })
}

fn handed(l: &Landed, ins: &Ins) -> Vec<Handed> {
    let party = |a: &str| ins.parties.iter().any(|(x, _)| x.eq_ignore_ascii_case(a));
    let mut out = Vec::new();
    for (file, paper) in &l.papers {
        for o in galeed_casepost::transcript::originals(paper) {
            let Some(x) = letter::read(&o.letter) else { continue };
            let role = match ins.parties.iter().find(|(a, _)| a.eq_ignore_ascii_case(&o.from)) {
                Some((_, role)) => Some((CLASS_PARTY, role.clone())),
                None => has(&ins.selves, &o.from).then(|| (CLASS_SEAT, String::new())),
            };
            out.push(Handed {
                file: file.clone(),
                id: o.letter.id_hex(),
                line: cp::line_word(&x.line),
                role,
                at: o.letter.created_at,
                kind: x.kind,
                words: match x.blobs.first() {
                    Some(b) if o.letter.content.is_empty() => b.name.clone(),
                    Some(b) => format!("{} · {}", b.name, o.letter.content),
                    None => o.letter.content.clone(),
                },
                seen: ins.case.as_ref().is_some_and(|c| *c == x.case).then(|| seen_of(ins.book.as_ref(), &party, &o)),
                attached: attached_of(&l.listed, &o),
                from: o.from,
            });
        }
    }
    out.sort_by_key(|x| x.at);
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InBook {
    pub manifest: String,
    pub verdict: Verdict,
    pub files: u64,
}

fn blobs_of(l: &Letter) -> u64 {
    l.blobs.len().saturating_sub(1) as u64
}

fn letters_in(b: &Book) -> Vec<InBook> {
    let mut out: Vec<InBook> = Vec::new();
    for e in b.entries.iter().filter(|e| !e.mine) {
        let Some(l) = letter::read(&e.letter).filter(|l| l.kind == Type::Evidence) else { continue };
        let Some(manifest) = l.manifest.as_ref().map(|m| m.to_ascii_lowercase()) else { continue };
        out.retain(|x| x.manifest != manifest);
        out.push(InBook { manifest, verdict: verdict_in(b, &e.letter.id_hex()), files: blobs_of(&l) });
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub state: &'static str,
    pub why: Option<String>,
    pub at: Option<u64>,
    pub files: Option<u64>,
    pub messages: Option<u64>,
    pub note: Option<String>,
    pub opened: Option<bool>,
}

pub fn item_of(landed: Option<&Landed>, letter: Option<&InBook>) -> Item {
    if let Some(l) = landed {
        return Item { state: ROW_LANDED, why: None, at: Some(l.at), files: Some(l.files), messages: l.messages, note: l.note.clone(), opened: Some(!l.sealed) };
    }
    let Some(b) = letter else { return Item { state: ROW_MISSING, ..Item::default() } };
    let state = match b.verdict.state.as_str() {
        UNMATCHED if b.verdict.settled() => UNMATCHED,
        UNREAD => UNREAD,
        _ => CHECKING,
    };
    Item { state, why: b.verdict.why.clone().filter(|_| state != CHECKING), files: Some(b.files), ..Item::default() }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ins {
    pub chain: Vec<Committed>,
    pub landed: Vec<Landed>,
    pub parties: Vec<(String, String)>,
    pub selves: Vec<String>,
    pub added: Vec<String>,
    pub letters: Vec<InBook>,
    pub case: Option<letter::Case>,
    pub book: Option<Book>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub class: &'static str,
    pub role: String,
    pub n: u64,
    pub manifest: String,
    pub by: String,
    pub block: Option<u64>,
    pub at: Option<u64>,
    pub state: &'static str,
    pub files: Option<u64>,
    pub messages: Option<u64>,
    pub note: Option<String>,
    pub opened: Option<bool>,
    pub why: Option<String>,
    pub refused: Option<String>,
    pub letters: Vec<Handed>,
    pub unverified: Vec<Unverified>,
}

impl Row {
    pub fn savable(&self) -> bool {
        self.state == ROW_LANDED && self.opened != Some(false)
    }

    pub fn face(&self) -> Value {
        obj(vec![
            ("class", s(self.class)),
            ("role", s(&self.role)),
            ("n", Value::Int(self.n)),
            ("manifest", s(&self.manifest)),
            ("by", s(&self.by)),
            ("block", self.block.map_or(Value::Null, Value::Int)),
            ("at", self.at.map_or(Value::Null, Value::Int)),
            ("state", s(self.state)),
            ("files", self.files.map_or(Value::Null, Value::Int)),
            ("messages", self.messages.map_or(Value::Null, Value::Int)),
            ("note", self.note.clone().map_or(Value::Null, Value::Str)),
            ("opened", self.opened.map_or(Value::Null, Value::Bool)),
            ("why", self.why.clone().map_or(Value::Null, Value::Str)),
            ("refused", self.refused.clone().map_or(Value::Null, Value::Str)),
            ("letters", Value::Arr(self.letters.iter().map(Handed::face).collect())),
            ("unverified", Value::Arr(self.unverified.iter().map(|u| s(&u.file)).collect())),
            ("unverifiedWhy", Value::Arr(self.unverified.iter().map(|u| obj(vec![("file", s(&u.file)), (galeed_cli::names::K_TOKEN, s(u.why))])).collect())),
        ])
    }
}

fn has(list: &[String], a: &str) -> bool {
    list.iter().any(|x| x.eq_ignore_ascii_case(a))
}

fn class_of<'a>(ins: &'a Ins, c: &Committed) -> Option<(&'static str, &'a str)> {
    if has(&ins.selves, &c.by) {
        return Some((CLASS_SEAT, ""));
    }
    if let Some((_, role)) = ins.parties.iter().find(|(a, _)| a.eq_ignore_ascii_case(&c.by)) {
        return Some((CLASS_PARTY, role.as_str()));
    }
    has(&ins.added, &c.manifest).then_some((CLASS_VERIFIER, ""))
}


fn in_order(chain: &[Committed]) -> Vec<Committed> {
    let mut v = chain.to_vec();
    v.sort_by_key(|c| (c.block, c.log_index));
    v
}


pub fn rows(ins: &Ins) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut counts: Vec<(String, u64)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let landed = |m: &str| ins.landed.iter().find(|l| l.manifest.eq_ignore_ascii_case(m));
    for c in in_order(&ins.chain) {
        if has(&seen, &c.manifest) {
            continue;
        }
        let Some((class, role)) = class_of(ins, &c) else { continue };
        seen.push(c.manifest.to_ascii_lowercase());
        let n = if class == CLASS_VERIFIER {
            ins.added.iter().position(|m| m.eq_ignore_ascii_case(&c.manifest)).map_or(0, |i| i as u64 + 1)
        } else {
            let key = format!("{class}/{role}");
            let k = match counts.iter_mut().find(|(x, _)| *x == key) {
                Some((_, k)) => {
                    *k += 1;
                    *k
                }
                None => {
                    counts.push((key, 1));
                    1
                }
            };
            k
        };
        let kept = landed(&c.manifest);
        let it = match &ins.book {
            None if kept.is_none() => Item { state: UNREAD, ..Item::default() },
            _ => item_of(kept, ins.letters.iter().find(|b| b.manifest.eq_ignore_ascii_case(&c.manifest))),
        };
        out.push(Row {
            class,
            role: role.to_string(),
            n,
            manifest: c.manifest.to_ascii_lowercase(),
            by: c.by.to_ascii_lowercase(),
            block: Some(c.block),
            at: it.at,
            state: it.state,
            files: it.files,
            messages: it.messages,
            note: it.note,
            opened: it.opened,
            why: it.why,
            refused: None,
            letters: kept.map(|l| handed(l, ins)).unwrap_or_default(),
            unverified: kept.map(|l| l.unverified.clone()).unwrap_or_default(),
        });
    }
    let mut waiting: Vec<&Landed> = ins.landed.iter().filter(|l| l.by.as_deref().is_some_and(|b| has(&ins.selves, b)) && !has(&seen, &l.manifest)).collect();
    waiting.sort_by_key(|l| l.at);
    let base = out.iter().filter(|r| r.class == CLASS_SEAT).count() as u64;
    for (i, l) in waiting.into_iter().enumerate() {
        out.push(Row { class: CLASS_SEAT, role: String::new(), n: base + i as u64 + 1, manifest: l.manifest.to_ascii_lowercase(), by: l.by.clone().unwrap_or_default(), block: None, at: Some(l.at), state: ROW_WAITING, files: Some(l.files), messages: l.messages, note: l.note.clone(), opened: Some(!l.sealed), why: None, refused: l.refused.clone(), letters: handed(l, ins), unverified: l.unverified.clone() });
    }
    out
}

pub fn stored_in(rows: &[Row]) -> Vec<String> {
    rows.iter().filter(|r| r.state == ROW_LANDED).map(|r| r.manifest.clone()).collect()
}

pub fn entered(rows: &[Row], every: &[Committed], _: &[Committed]) -> Vec<Committed> {
    let of = |r: &Row| every.iter().find(|c| c.manifest.eq_ignore_ascii_case(&r.manifest) && c.by.eq_ignore_ascii_case(&r.by) && Some(c.block) == r.block).cloned();
    rows.iter().filter(|r| r.state == ROW_LANDED).filter_map(of).collect()
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unverified {
    pub file: String,
    pub why: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    pub papers: Vec<(String, Paper)>,
    pub unverified: Vec<Unverified>,
    pub others: u64,
}

impl Records {
    pub fn messages(&self) -> Option<u64> {
        (!self.papers.is_empty()).then(|| self.papers.iter().map(|(_, p)| p.letters.len() as u64).sum())
    }
}

fn failed(out: &mut Records, name: &str, why: &'static str) {
    out.unverified.push(Unverified { file: name.to_string(), why });
}


pub fn records_in(files: &[(galeed_evidence::FileItem, Vec<u8>)]) -> Records {
    let mut out = Records::default();
    for (item, bytes) in files {
        let marked = std::str::from_utf8(bytes).ok().filter(|t| t.contains(galeed_casepost::transcript::BLOCK_OPEN));
        match marked.map(|t| galeed_casepost::transcript::verify(t, None)) {
            Some(Ok((paper, _))) => {
                out.papers.push((item.name().to_string(), paper));
                continue;
            }
            Some(Err(r)) => failed(&mut out, item.name(), r.name),
            None => {}
        }
        out.others += 1;
    }
    out
}

pub fn landed_of(data: &Path, root: &str, venue: &str, case_id: &str) -> Vec<Landed> {
    let mut out = Vec::new();
    for r in crate::dossier::registered_by(data, root) {
        if !r.case.eq_ignore_ascii_case(case_id) {
            continue;
        }
        let Some(dir) = crate::dossier::unpacked_at(data, root, case_id, &r.manifest) else { continue };
        let Some(raw) = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok() else { continue };
        let Ok(m) = galeed_evidence::check(&raw) else { continue };
        if !crate::governing::venue_of(&m.subject_ref, case_id).is_some_and(|v| v.eq_ignore_ascii_case(venue)) {
            continue;
        }
        let of = committed_by(&dir, &raw, &m, &r.manifest).unwrap_or_else(|| m.clone());
        let items = &of.files;
        let files: Vec<(galeed_evidence::FileItem, Vec<u8>)> = items.iter().filter_map(|f| Some((f.clone(), galeed_store::local::read(&dir.join(crate::dossier::dossier_name(f.name())?)).ok()?))).collect();
        let read = records_in(&files);
        let n = read.others + (items.len() - files.len()) as u64;
        let listed = items.iter().filter_map(|f| Some((galeed::hexform::decode(f.sha256())?.try_into().ok()?, files.iter().any(|(x, _)| x.sha256() == f.sha256())))).collect();
        let sealed = files.len() < items.len() && crate::verdict::sealed_place(&dir).is_some();
        out.push(Landed { manifest: r.manifest.to_ascii_lowercase(), at: r.at, by: r.by, files: n, messages: read.messages(), note: note_in(&of), sealed, refused: r.refused, papers: read.papers, unverified: read.unverified, listed });
    }
    out
}

fn note_in(m: &galeed_evidence::Manifest) -> Option<String> {
    m.note_md.as_ref().map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

pub fn note_of(data: &Path, root: &str, case_id: &str, manifest: &str) -> Option<String> {
    crate::kept::held("exhibits.note", &format!("{}/{root}/{case_id}/{manifest}", data.display()), || {
        let dir = crate::dossier::unpacked_at(data, root, case_id, manifest)?;
        let raw = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok()?;
        let m = galeed_evidence::check(&raw).ok()?;
        note_in(&committed_by(&dir, &raw, &m, manifest).unwrap_or(m))
    })
}

fn committed_by(dir: &Path, raw: &[u8], m: &galeed_evidence::Manifest, manifest: &str) -> Option<galeed_evidence::Manifest> {
    match crate::verdict::committed_in(dir, crate::dossier::Layout::Dossier, raw, m, manifest)? {
        crate::verdict::Committing::Itself => Some(m.clone()),
        crate::verdict::Committing::Evidence(ev) => Some(ev),
    }
}

pub fn has_records(data: &Path, root: &str, case_id: &str, manifest: &str) -> bool {
    crate::kept::held("exhibits.records", &format!("{}/{root}/{case_id}/{manifest}", data.display()), || {
        let marked = |b: Vec<u8>| std::str::from_utf8(&b).is_ok_and(|t| t.contains(galeed_casepost::transcript::BLOCK_OPEN));
        let of = |dir: PathBuf| {
            let raw = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok()?;
            let m = galeed_evidence::check(&raw).ok()?;
            let m = committed_by(&dir, &raw, &m, manifest).unwrap_or(m);
            Some(m.files.iter().filter_map(|f| crate::dossier::dossier_name(f.name())).any(|n| galeed_store::local::read(&dir.join(n)).is_ok_and(marked)))
        };
        crate::dossier::unpacked_at(data, root, case_id, manifest).and_then(of).unwrap_or_default()
    })
}

pub fn role_text(class: &str, role: &str) -> String {
    use crate::lang::{t, Key};
    match (class, role) {
        (CLASS_VERIFIER, _) => t(Key::IdSeatVerifier).to_string(),
        (CLASS_SEAT, _) => t(Key::IdSeatAuthor).to_string(),
        (_, "") => t(Key::ColParties).to_string(),
        (_, party) => crate::standards::role_words(party),
    }
}

pub fn code_of(r: &Row) -> String {
    format!("{}-{}", role_text(r.class, &r.role), r.n)
}

fn net_on(data: &Path, owner: &str, chain: u64) -> Result<Wire, Said> {
    open_case(data, owner, chain).map_err(|e| no(E_CHAIN, e))
}

pub fn party_keys(party: &str, record_keys: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = std::iter::once(party).chain(record_keys.iter().map(String::as_str)).map(str::to_ascii_lowercase).collect();
    keys.sort();
    keys.dedup();
    keys
}

pub fn stands_for(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, party: &str) -> Result<Vec<String>, Said> {
    let keys = galeed_cli::v4::chain_record_keys(net, eps, chain, party).map_err(|f| no(E_CHAIN, galeed::json::canonical_text(&f)))?;
    Ok(party_keys(party, &keys))
}

pub fn ins_for(data: &Path, owner: &str, venue: &str, case_id: &str, chain: Vec<Committed>, parties: Vec<(String, String)>, added: Vec<String>) -> Ins {
    let root = crate::account::root_of(data, owner);
    Ins { chain, landed: landed_of(data, &root, venue, case_id), parties, selves: selves_of(data, owner), added, letters: Vec::new(), case: None, book: None }
}

pub fn added_in(data: &Path, owner: &str, chain: u64, venue: &str, case_id: &str) -> Vec<String> {
    crate::casepost::case_ref(chain, venue, case_id).ok().and_then(|c| post::book_of(&cp::laid(data, crate::deskcore::now()), owner, &c).ok()).map(|b| added_of(&b)).unwrap_or_default()
}

fn parties_of(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, c: &CaseRef) -> Result<Vec<(String, String)>, Said> {
    use galeed_venue::read as vr;
    let unread = |e: vr::ReadError| no(E_CHAIN, galeed::json::canonical_text(&e.face()));
    let id: [u8; 32] = galeed::hexform::decode(&c.case.case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| no(cp::E_NO_CASE, &c.case.case_id))?;
    let seat = vr::seat_of(&net.wire, eps, c.case.chain, &c.case.venue, &id, 0).map_err(unread)?.value;
    let roles = match vr::party_roles(&net.wire, eps, c.case.chain, &c.case.venue) {
        Ok(r) => r.value,
        Err(e @ vr::ReadError::Unread { .. }) => return Err(unread(e)),
        Err(_) => Vec::new(),
    };
    let mut out = Vec::new();
    for (i, p) in seat.parties.iter().enumerate() {
        let role = roles.get(i).cloned().unwrap_or_default();
        for k in stands_for(net, eps, c.case.chain, p)? {
            out.push((k, role.clone()));
        }
    }
    Ok(out)
}

pub fn selves_of(data: &Path, owner: &str) -> Vec<String> {
    let root = crate::account::root_of(data, owner);
    let mut out = vec![root.to_ascii_lowercase(), owner.to_ascii_lowercase()];
    if let Some((r, dir)) = crate::publish::ledger_at(data, &root) {
        out.extend(galeed_cli::ledger::lineage_keys(&dir, &r).into_iter().map(|k| k.to_ascii_lowercase()));
    }
    out.sort();
    out.dedup();
    out
}

pub fn added_of(b: &Book) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in b.entries.iter().filter(|e| e.mine) {
        if let Some(l) = letter::read(&e.letter).filter(|l| l.kind == Type::Added && l.class.as_deref() == Some(CLASS_VERIFIER)) {
            if let Some(m) = l.manifest.map(|m| m.to_ascii_lowercase()).filter(|m| !out.contains(m)) {
                out.push(m);
            }
        }
    }
    out
}

pub fn ins_with(data: &Path, owner: &str, c: &CaseRef, w: &Wire, chain: Vec<Committed>) -> Result<Ins, Said> {
    let parties = parties_of(&w.0, &w.1, c)?;
    let book = post::book_of(&cp::laid(data, crate::deskcore::now()), owner, c).ok();
    let (added, letters) = book.as_ref().map(|b| (added_of(b), letters_in(b))).unwrap_or_default();
    Ok(Ins { letters, case: Some(c.case.clone()), book, ..ins_for(data, owner, &c.case.venue, &c.case.case_id, chain, parties, added) })
}

pub fn ins_of(data: &Path, owner: &str, c: &CaseRef) -> Result<Ins, Said> {
    let w = net_on(data, owner, c.case.chain)?;
    let chain = committed_on(&w, c).map_err(|why| no(E_CHAIN, why))?;
    ins_with(data, owner, c, &w, chain)
}

pub fn names_in(rows: &[Row]) -> Vec<(String, String)> {
    rows.iter().filter(|r| r.state == ROW_LANDED).map(|r| (r.manifest.clone(), code_of(r))).collect()
}

fn case_members(c: &CaseRef) -> Vec<(&'static str, Value)> {
    vec![("chain", Value::Int(c.case.chain)), ("contract", s(&c.case.venue)), ("case", s(&c.case.case_id))]
}

pub fn rows_on(data: &Path, owner: &str, c: &CaseRef) -> Result<Vec<Row>, Said> {
    let mut out = ins_of(data, owner, c).map(|ins| rows(&ins))?;
    if out.iter().any(|r| r.state == ROW_MISSING) {
        let ask = cp::Ask { data, me: owner, now: crate::deskcore::now(), pulled: cp::pulled_at() };
        mark_unread(&mut out, cp::letter_waits(data, owner, &c.case) || ask.members(c).is_err_and(|e| e.0 == post::E_CHAIN_UNREAD));
    }
    Ok(out)
}

fn mark_unread(rows: &mut [Row], unread: bool) {
    if unread {
        rows.iter_mut().filter(|r| r.state == ROW_MISSING).for_each(|r| r.why = Some(post::E_CHAIN_UNREAD.to_string()));
    }
}

pub fn list(data: &Path, owner: &str, c: &CaseRef) -> Result<Value, Said> {
    let rows: Vec<Value> = rows_on(data, owner, c)?.iter().map(|r| {
        let mut f = r.face();
        if let Value::Obj(m) = &mut f {
            m.push(("code".to_string(), s(&code_of(r))));
            m.sort_by(|a, b| a.0.cmp(&b.0));
        }
        f
    }).collect();
    let mut out = vec![("ok", Value::Bool(true)), ("rows", Value::Arr(rows))];
    out.extend(case_members(c));
    Ok(obj(out))
}

pub fn committed_raw(dir: &Path, manifest: &str) -> Option<Vec<u8>> {
    let raw = galeed_store::local::read(&dir.join(crate::verdict::MANIFEST_FILE)).ok()?;
    if sha_hex(&raw).eq_ignore_ascii_case(manifest) {
        return Some(raw);
    }
    let m = galeed_evidence::check(&raw).ok()?;
    m.files.iter().find_map(|f| {
        let b = galeed_store::local::read(&dir.join(crate::dossier::dossier_name(f.name())?)).ok()?;
        galeed_evidence::digest(&b).ok().filter(|d| galeed::hexform::encode(d).eq_ignore_ascii_case(manifest)).map(|_| b)
    })
}

fn clear_first(targets: &[PathBuf]) -> Result<(), Said> {
    match targets.iter().find(|t| galeed_store::local::exists(t)) {
        Some(t) => Err(no(E_EXISTS, t.display())),
        None => Ok(()),
    }
}


fn take_back(written: &[PathBuf]) {
    for p in written {
        let _ = galeed_store::local::remove_file(p);
    }
}


fn folder_of(r: &Row) -> String {
    code_of(r)
}


fn plan_of(data: &Path, owner: &str, c: &CaseRef, r: &Row) -> Result<Vec<(String, Vec<u8>)>, Said> {
    if r.state != ROW_LANDED {
        return Err(no(E_NOT_CHECKED, code_of(r)));
    }
    if !r.savable() {
        return Err(no(E_SEALED, code_of(r)));
    }
    let root = crate::account::root_of(data, owner);
    let at = crate::dossier::unpacked_at(data, &root, &c.case.case_id, &r.manifest).ok_or_else(|| no(E_NOT_IN_STORE, &r.manifest))?;
    let raw = galeed_store::local::read(&at.join(crate::verdict::MANIFEST_FILE)).map_err(|e| no(E_NOT_IN_STORE, e))?;
    let m = galeed_evidence::check(&raw).map_err(|_| no(E_NOT_IN_STORE, &r.manifest))?;
    let items = committed_by(&at, &raw, &m, &r.manifest).ok_or_else(|| no(E_NOT_IN_STORE, &r.manifest))?.files;
    let committed = committed_raw(&at, &r.manifest).ok_or_else(|| no(E_NOT_IN_STORE, &r.manifest))?;
    let mut plan: Vec<(String, Vec<u8>)> = Vec::new();
    for f in &items {
        let rel = crate::dossier::disk_path(f.name()).ok_or_else(|| no(E_UNSAVED, f.name()))?;
        let rel = if rel == crate::verdict::MANIFEST_FILE { crate::dossier::dossier_name(f.name()).ok_or_else(|| no(E_UNSAVED, f.name()))? } else { rel };
        let bytes = galeed_store::local::read(&at.join(crate::dossier::dossier_name(f.name()).ok_or_else(|| no(E_UNSAVED, f.name()))?)).map_err(|e| no(E_NOT_IN_STORE, e))?;
        if bytes.len() as u64 != f.bytes() || !sha_hex(&bytes).eq_ignore_ascii_case(f.sha256()) {
            return Err(no(E_NOT_IN_STORE, f.name()));
        }
        plan.push((rel, bytes));
    }
    plan.push((crate::verdict::MANIFEST_FILE.to_string(), committed));
    Ok(plan)
}

fn write_out(r: &Row, plan: &[(String, Vec<u8>)], dir: &Path) -> Result<Value, Said> {
    let folder = folder_of(r);
    let base = dir.join(&folder);
    clear_first(&plan.iter().map(|(rel, _)| base.join(rel)).collect::<Vec<_>>())?;
    galeed_store::local::create_dir_all(&base).map_err(|e| no(E_UNSAVED, e))?;
    let mut written: Vec<PathBuf> = Vec::new();
    for (rel, bytes) in plan {
        match crate::governing::save_to(&base, rel, bytes) {
            Ok(p) => written.push(p),
            Err(why) => {
                take_back(&written);
                let name = match why {
                    crate::governing::R_EXISTS => E_EXISTS,
                    crate::received::E_UNMARKED => why,
                    _ => E_UNSAVED,
                };
                return Err(no(name, base.join(rel).display()));
            }
        }
    }
    Ok(obj(vec![("ok", Value::Bool(true)), ("manifest", s(&r.manifest)), ("code", s(&folder)), ("dir", s(&base.display().to_string())), ("files", Value::Arr(written.iter().map(|p| s(&p.display().to_string())).collect()))]))
}

pub fn save(data: &Path, owner: &str, c: &CaseRef, manifest: Option<&str>, dir: &Path) -> Result<Value, Said> {
    save_rows(data, owner, c, &rows_on(data, owner, c)?, manifest, dir)
}

pub fn save_rows(data: &Path, owner: &str, c: &CaseRef, all: &[Row], manifest: Option<&str>, dir: &Path) -> Result<Value, Said> {
    let made = || galeed_store::local::create_dir_all(dir).map_err(|e| no(E_UNSAVED, e));
    match manifest {
        Some(m) => {
            let r = all.iter().find(|r| r.manifest.eq_ignore_ascii_case(m)).ok_or_else(|| no(E_NOT_IN_STORE, m))?;
            let plan = plan_of(data, owner, c, r)?;
            made()?;
            write_out(r, &plan, dir)
        }
        None => {
            let each: Vec<Value> = all.iter().filter(|r| r.state == ROW_LANDED).map(|r| match plan_of(data, owner, c, r).and_then(|plan| made().and_then(|()| write_out(r, &plan, dir))) {
                Ok(v) => v,
                Err((name, detail)) => obj(vec![("ok", Value::Bool(false)), ("manifest", s(&r.manifest)), ("code", s(&code_of(r))), ("token", s(&name)), ("detail", s(&detail))]),
            }).collect();
            let mut out = vec![("ok", Value::Bool(true)), ("rows", Value::Arr(each))];
            out.extend(case_members(c));
            Ok(obj(out))
        }
    }
}

fn code_hash_at(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, at: &str) -> Result<String, Said> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let v = net.read_value(eps, chain, "eth_getCode", Value::Arr(vec![s(at), s("latest")]), &mut weakest).map_err(|v| no(E_CHAIN, galeed::json::canonical_text(&v)))?;
    let code = v.as_str().and_then(galeed_anchor::codehash::hex_bytes).filter(|b| !b.is_empty()).ok_or_else(|| no(E_CHAIN, at))?;
    Ok(galeed::hexform::encode(&galeed::cryptox::keccak256(&code)))
}

fn announce(h: &Home, owner: &str, c: &CaseRef, class: &str, manifest: &str) -> Result<Out, Said> {
    let mut d = Draft::new(&c.case, &Line::Group, Type::Added);
    d.class = Some(class.to_string());
    d.manifest = Some(manifest.to_string());
    send_tracked(h, owner, c, &Line::Group, None, d)
}


fn added_face(words: &cp::RoleWords, o: &Out) -> Value {
    obj(vec![("id", s(&o.id)), ("seq", Value::Int(o.seq)), ("delivery", delivery_face(words, &o.to))])
}

pub fn listed_name(name: &str, bytes: &[u8]) -> String {
    if galeed_evidence::FileItem::listed(name, bytes, "application/octet-stream").is_ok() {
        return name.to_string();
    }
    let ext = std::path::Path::new(name).extension().and_then(|e| e.to_str()).filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric())).map(|e| format!(".{}", e.to_ascii_lowercase())).unwrap_or_default();
    format!("file-{}{ext}", &sha_hex(bytes)[2..14])
}

fn announced(b: &Book, class: &str, manifest: &str) -> bool {
    b.entries.iter().filter(|e| e.mine).any(|e| letter::read(&e.letter).is_some_and(|l| l.kind == Type::Added && l.class.as_deref() == Some(class) && l.manifest.as_deref().is_some_and(|m| m.eq_ignore_ascii_case(manifest))))
}

fn announce_once(data: &Path, owner: &str, c: &CaseRef, class: &str, manifest: &str, now: u64) -> Result<Value, Said> {
    let h = cp::laid(data, now);
    if post::book_of(&h, owner, c).is_ok_and(|b| announced(&b, class, manifest)) {
        return Ok(Value::Null);
    }
    announce(&h, owner, c, class, manifest).map(|o| added_face(&cp::RoleWords::of(data, owner, &c.case), &o))
}

fn self_commit(data: &Path, owner: &str, key: &galeed::cryptox::Privkey, c: &CaseRef, w: &Wire, manifest: &str) -> Result<Value, Value> {
    let selves = selves_of(data, owner);
    let on = committed_on(w, c).map_err(|why| obj(vec![("ok", Value::Bool(false)), ("token", s(E_CHAIN)), ("detail", s(&why))]))?;
    if on.iter().any(|r| r.manifest.eq_ignore_ascii_case(manifest) && has(&selves, &r.by)) {
        return Ok(Value::Null);
    }
    let case: [u8; 32] = galeed::hexform::decode(&c.case.case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| obj(vec![("ok", Value::Bool(false)), ("token", s(cp::E_NO_CASE))]))?;
    let m32: [u8; 32] = galeed::hexform::decode(manifest).and_then(|b| b.try_into().ok()).ok_or_else(|| obj(vec![("ok", Value::Bool(false)), ("token", s(E_NO_FILES))]))?;
    let sent = galeed_cli::v3::commit_if_open(&w.0, &w.1, c.case.chain, key, &c.case.venue, case, m32);
    if sent.get("ok") == Some(&Value::Bool(true)) { Ok(sent.get("txHash").cloned().unwrap_or(Value::Null)) } else { Err(sent) }
}

fn waiting_answer(data: &Path, owner: &str, c: &CaseRef, manifest: &str, sent: Value) -> Value {
    let said = ["token", "refused", "reason"].iter().find_map(|k| sent.get(k).and_then(Value::as_str)).unwrap_or(E_CHAIN).to_string();
    let root = crate::account::root_of(data, owner);
    let _ = crate::dossier::refused(data, &root, &c.case.case_id, manifest, &said);
    let mut v = sent;
    if let Value::Obj(m) = &mut v {
        m.push(("manifest".to_string(), s(manifest)));
        m.push(("state".to_string(), s(ROW_WAITING)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    v
}

fn self_done(data: &Path, owner: &str, c: &CaseRef, manifest: &str, tx: Value, names: Option<&[String]>, now: u64) -> Result<Value, Said> {
    let added = announce_once(data, owner, c, CLASS_SEAT, manifest, now)?;
    let mut out = vec![("ok", Value::Bool(true)), ("class", s(CLASS_SEAT)), ("manifest", s(manifest)), ("tx", tx), ("added", added)];
    if let Some(n) = names {
        out.push(("names", Value::Arr(n.iter().map(|x| s(x)).collect())));
    }
    out.extend(case_members(c));
    Ok(obj(out))
}

pub fn add_self(data: &Path, owner: &str, key: &galeed::cryptox::Privkey, c: &CaseRef, files: &[(String, Vec<u8>)], now: u64) -> Result<Value, Said> {
    if files.is_empty() {
        return Err(no(E_NO_FILES, "no file"));
    }
    let mut items = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (name, bytes) in files {
        let listed = listed_name(name, bytes);
        if names.contains(&listed) {
            return Err(no(E_NO_FILES, name));
        }
        items.push(galeed_evidence::FileItem::listed(&listed, bytes, "application/octet-stream").map_err(|e| no(E_NO_FILES, format!("{name}: {}", e.name())))?);
        names.push(listed);
    }
    let w = net_on(data, owner, c.case.chain)?;
    let code_hash = code_hash_at(&w.0, &w.1, c.case.chain, &c.case.venue)?;
    let subject = subject_of(c, &code_hash);
    let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject, party: owner.to_ascii_lowercase(), files: items.clone(), note_md: None }).map_err(|t| no(E_NO_FILES, t.name()))?;
    let manifest = sha_hex(&raw);
    let root = crate::account::root_of(data, owner);
    let checked = galeed_evidence::check(&raw).map_err(|_| no(E_NO_FILES, &manifest))?;
    let opened = Opened { raw, manifest: checked, files: items.into_iter().zip(files.iter().map(|(_, b)| b.clone())).collect() };
    land(data, &root, &c.case.case_id, &manifest, &opened, owner, now).map_err(|e| no(E_UNSAVED, e))?;
    match self_commit(data, owner, key, c, &w, &manifest) {
        Ok(tx) => self_done(data, owner, c, &manifest, tx, Some(&names), now),
        Err(sent) => Ok(waiting_answer(data, owner, c, &manifest, sent)),
    }
}

fn waiting_row(data: &Path, owner: &str, c: &CaseRef, manifest: &str) -> Result<Landed, Said> {
    let root = crate::account::root_of(data, owner);
    let selves = selves_of(data, owner);
    landed_of(data, &root, &c.case.venue, &c.case.case_id)
        .into_iter()
        .find(|l| l.manifest.eq_ignore_ascii_case(manifest) && l.by.as_deref().is_some_and(|b| has(&selves, b)))
        .ok_or_else(|| no(E_NOT_IN_STORE, manifest))
}

pub fn retry_self(data: &Path, owner: &str, key: &galeed::cryptox::Privkey, c: &CaseRef, manifest: &str, now: u64) -> Result<Value, Said> {
    let l = waiting_row(data, owner, c, manifest)?;
    let w = net_on(data, owner, c.case.chain)?;
    match self_commit(data, owner, key, c, &w, &l.manifest) {
        Ok(tx) => {
            let root = crate::account::root_of(data, owner);
            crate::dossier::landed(data, &root, &c.case.case_id, &l.manifest, Some(owner), now).map_err(|e| no(E_UNSAVED, e))?;
            self_done(data, owner, c, &l.manifest, tx, None, now)
        }
        Err(sent) => Ok(waiting_answer(data, owner, c, &l.manifest, sent)),
    }
}

fn removed(r: std::io::Result<()>) -> Result<(), Said> {
    match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(no(E_UNSAVED, e)),
        _ => Ok(()),
    }
}

pub fn drop_self(data: &Path, owner: &str, c: &CaseRef, manifest: &str) -> Result<Value, Said> {
    let l = waiting_row(data, owner, c, manifest)?;
    let w = net_on(data, owner, c.case.chain)?;
    let selves = selves_of(data, owner);
    if committed_on(&w, c).map_err(|why| no(E_CHAIN, why))?.iter().any(|r| r.manifest.eq_ignore_ascii_case(&l.manifest) && has(&selves, &r.by)) {
        return Err(no(E_ON_CHAIN, &l.manifest));
    }
    let root = crate::account::root_of(data, owner);
    let dir = crate::verdict::pack_dir(data, &root, &c.case.case_id, &l.manifest).ok_or_else(|| no(E_NOT_IN_STORE, &l.manifest))?;
    crate::dossier::unregister(data, &root, &c.case.case_id, &l.manifest).map_err(|e| no(E_UNSAVED, e))?;
    removed(galeed_store::local::remove_dir_all(&dir))?;
    let mut out = vec![("ok", Value::Bool(true)), ("manifest", s(&l.manifest)), ("dropped", Value::Bool(true))];
    out.extend(case_members(c));
    Ok(obj(out))
}

pub fn add_verifier(data: &Path, owner: &str, c: &CaseRef, verifier: &str, pack: &Path, now: u64) -> Result<Value, Said> {
    let w = net_on(data, owner, c.case.chain)?;
    let chain = committed_on(&w, c).map_err(|why| no(E_CHAIN, why))?;
    let under = |keys: &[String]| {
        let theirs: Vec<Committed> = chain.iter().filter(|r| has(keys, &r.by)).cloned().collect();
        crate::verdict::pack_submission(pack, &theirs).cloned()
    };
    let row = match under(&[verifier.to_string()]) {
        Some(row) => row,
        None => under(&stands_for(&w.0, &w.1, c.case.chain, verifier)?).ok_or_else(|| no(E_NOT_COMMITTED, verifier))?,
    };
    let root = crate::account::root_of(data, owner);
    let p = crate::verdict::take_pack(data, &root, &c.case.case_id, &row.manifest, pack, now);
    if !p.unpacked {
        return Err(no(E_PACK, p.says));
    }
    crate::dossier::landed(data, &root, &c.case.case_id, &row.manifest, Some(&row.by), now).map_err(|e| no(E_UNSAVED, e))?;
    let added = announce_once(data, owner, c, CLASS_VERIFIER, &row.manifest, now)?;
    let mut out = vec![("ok", Value::Bool(true)), ("class", s(CLASS_VERIFIER)), ("manifest", s(&row.manifest)), ("by", s(&row.by.to_ascii_lowercase())), ("block", Value::Int(row.block)), ("added", added)];
    out.extend(case_members(c));
    Ok(obj(out))
}

pub const SAVE_DIR: &str = "evidenceDir";

pub fn folder_word(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let t = cleaned.trim().trim_matches('.').to_string();
    if t.is_empty() { "-".to_string() } else { t }
}

pub fn save_dir(data: &Path) -> PathBuf {
    let kept = galeed_store::global::read(data).ok().and_then(|g| g.extra.iter().find(|(k, _)| k == SAVE_DIR).and_then(|(_, v)| v.as_str().map(PathBuf::from)));
    kept.filter(|d| galeed_store::local::is_dir(d)).unwrap_or_else(|| crate::actions::documents_dir().join(crate::lang::t(crate::lang::Key::VerdictTabEvidence)))
}

pub fn save_place(dir: &Path, parties: Option<&str>) -> PathBuf {
    parties.map_or_else(|| dir.to_path_buf(), |p| dir.join(folder_word(p)))
}

pub fn keep_save_dir(data: &Path, dir: &Path) {
    let v = Value::Str(dir.display().to_string());
    let _ = galeed_store::global::update(data, |g| {
        g.extra.retain(|(k, _)| k != SAVE_DIR);
        g.extra.push((SAVE_DIR.to_string(), v.clone()));
        Ok(())
    });
}

pub fn save_into(data: &Path, owner: &str, c: &CaseRef, manifest: Option<&str>, dir: &Path, parties: Option<&str>) -> Result<Value, Said> {
    let got = save(data, owner, c, manifest, &save_place(dir, parties))?;
    if galeed_store::local::is_dir(dir) {
        keep_save_dir(data, dir);
    }
    Ok(got)
}

pub fn read_files(paths: &[PathBuf]) -> Result<Vec<(String, Vec<u8>)>, Said> {
    paths.iter().map(|p| {
        let bytes = galeed_store::local::read(p).map_err(|e| no(E_NO_FILES, format!("{}: {e}", p.display())))?;
        Ok((p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), bytes))
    }).collect()
}

pub fn code_hash_on(data: &Path, owner: &str, c: &CaseRef) -> Result<String, Said> {
    let w = net_on(data, owner, c.case.chain)?;
    code_hash_at(&w.0, &w.1, c.case.chain, &c.case.venue)
}

pub fn subject_of(c: &CaseRef, code_hash: &str) -> Value {
    Value::Obj(vec![("chainId".into(), Value::Int(c.case.chain)), ("codeHash".into(), s(code_hash)), ("contract".into(), s(&c.case.venue.to_ascii_lowercase())), ("id".into(), s(&c.case.case_id)), ("kind".into(), s(galeed::body::KIND_EVM))])
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: &str = "0x00000000000000000000000000000000000000b1";
    const S: &str = "0x00000000000000000000000000000000000000c1";
    const V: &str = "0x00000000000000000000000000000000000000e1";
    const J: &str = "0x00000000000000000000000000000000000000d1";

    #[test]
    fn a_receipts_delivery_names_each_party_in_the_contracts_own_words() {
        let to = |a: &str, seat: &str| Delivery { address: a.into(), seat: seat.into(), state: "delivered".into(), why: None, stands_for: String::new() };
        let roles = |words: &cp::RoleWords| delivery_face(words, &[to(B, "buyer"), to(S, "seller"), to(J, "judge")]).get("to").and_then(Value::as_arr).map(|a| a.iter().filter_map(|r| r.get("role")?.as_str().map(str::to_string)).collect::<Vec<_>>());
        assert_eq!(roles(&cp::RoleWords::said(&["serving", "paying"])).unwrap(), ["serving", "paying", "judge"], "victim: one matching people by role, told a service contract has a buyer and a seller");
        assert_eq!(roles(&cp::RoleWords::said(&[])).unwrap(), ["buyer", "seller", "judge"]);
    }

    fn row(by: &str, block: u64, log_index: u64, seed: u8) -> Committed {
        Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: format!("0x{}", format!("{seed:02x}").repeat(32)), by: by.into(), block, log_index, verifier: None, note_hash: None, produced: false }
    }

    fn landed(c: &Committed, at: u64) -> Landed {
        Landed { manifest: c.manifest.clone(), at, by: Some(c.by.clone()), files: 2, messages: Some(4), ..Landed::default() }
    }

    fn ins(chain: Vec<Committed>, landed: Vec<Landed>, added: Vec<String>) -> Ins {
        Ins { chain, landed, parties: vec![(B.into(), "buyer".into()), (S.into(), "seller".into())], selves: vec![J.into()], added, book: Some(Book::default()), ..Ins::default() }
    }

    fn codes(rows: &[Row]) -> Vec<(String, u64, &'static str)> {
        rows.iter().map(|r| (format!("{}/{}", r.class, r.role), r.n, r.state)).collect()
    }

    #[test]
    fn each_class_is_numbered_by_its_place_on_chain_and_a_later_pack_never_renumbers_an_earlier_one() {
        let (b1, s1, b2) = (row(B, 5, 1, 0x11), row(S, 5, 0, 0x22), row(B, 9, 0, 0x33));
        let first = rows(&ins(vec![b1.clone(), s1.clone()], vec![landed(&b1, 100), landed(&s1, 50)], vec![]));
        assert_eq!(codes(&first), vec![("party/seller".into(), 1, ROW_LANDED), ("party/buyer".into(), 1, ROW_LANDED)], "victim: a judge whose buyer-1 turns into buyer-2 when a later pack lands; the landing time never orders");
        let later = rows(&ins(vec![b2.clone(), b1.clone(), s1.clone()], vec![landed(&b1, 100), landed(&s1, 50), landed(&b2, 1)], vec![]));
        let buyer = |m: &str| later.iter().find(|r| r.manifest == m).map(|r| r.n);
        assert_eq!((buyer(&b1.manifest), buyer(&b2.manifest)), (Some(1), Some(2)), "the earlier pack keeps its number");
    }

    #[test]
    fn a_pack_not_here_while_the_case_s_members_are_not_read_is_not_said_to_be_missing() {
        let (b1, s1) = (row(B, 5, 0, 0x11), row(S, 6, 0, 0x22));
        let mut got = rows(&ins(vec![b1, s1.clone()], vec![landed(&s1, 50)], vec![]));
        let of = |rows: &[Row], state: &str| rows.iter().find(|r| r.state == state).map(|r| r.why.clone());
        mark_unread(&mut got, false);
        assert_eq!(of(&got, ROW_MISSING), Some(None), "members read and no letter waits: not received, as before");
        mark_unread(&mut got, true);
        assert_eq!(of(&got, ROW_MISSING), Some(Some(post::E_CHAIN_UNREAD.to_string())), "victim: a judge told the buyer's evidence did not come, while it waits here for the chain to be read");
        assert_eq!(of(&got, ROW_LANDED), Some(None), "one that landed is untouched");
    }

    #[test]
    fn a_pack_on_chain_that_never_reached_this_desk_is_listed_as_not_received() {
        let b1 = row(B, 5, 0, 0x11);
        let got = rows(&ins(vec![b1.clone()], vec![], vec![]));
        assert_eq!(codes(&got), vec![("party/buyer".into(), 1, ROW_MISSING)], "victim: a judge who cannot tell that a party submitted and nothing arrived");
    }

    #[test]
    fn the_seat_s_own_pack_waits_until_the_chain_shows_it_and_a_verifier_is_numbered_by_the_judges_added_letters() {
        let j1 = row(J, 7, 0, 0x44);
        let waiting = Landed { manifest: j1.manifest.clone(), at: 10, by: Some(J.into()), files: 1, ..Landed::default() };
        assert_eq!(codes(&rows(&ins(vec![], vec![waiting.clone()], vec![]))), vec![("judge/".into(), 1, ROW_WAITING)]);
        assert_eq!(codes(&rows(&ins(vec![j1.clone()], vec![waiting], vec![]))), vec![("judge/".into(), 1, ROW_LANDED)], "seen on chain, the same number, now landed");
        let (v1, v2) = (row(V, 3, 0, 0x55), row(V, 8, 0, 0x66));
        let got = rows(&ins(vec![v1.clone(), v2.clone()], vec![landed(&v1, 1), landed(&v2, 2)], vec![v2.manifest.clone(), v1.manifest.clone()]));
        let n = |m: &str| got.iter().find(|r| r.manifest == m).map(|r| (r.class, r.n));
        assert_eq!((n(&v2.manifest), n(&v1.manifest)), (Some((CLASS_VERIFIER, 1)), Some((CLASS_VERIFIER, 2))), "a verifier pack the judge added first is verifier-1, whatever its block");
        assert!(rows(&ins(vec![row(V, 3, 0, 0x77)], vec![], vec![])).is_empty(), "a pack from an address the judge never added is not in the store");
    }

    #[test]
    fn one_answer_says_where_each_item_stands_and_carries_its_note() {
        let on = [row(B, 1, 0, 0x11), row(B, 2, 0, 0x22), row(B, 3, 0, 0x33), row(B, 4, 0, 0x44), row(B, 5, 0, 0x55), row(B, 6, 0, 0x66)];
        let letter = |c: &Committed, v: Verdict| InBook { manifest: c.manifest.clone(), verdict: v, files: 3 };
        let mut all = ins(on.to_vec(), vec![Landed { sealed: true, files: 5, ..landed(&on[2], 9) }, Landed { note: Some("第二份替换第一份".into()), ..landed(&on[3], 9) }], vec![]);
        all.letters = vec![letter(&on[1], Verdict::of(CHECKING, None)), letter(&on[4], Verdict::of(UNMATCHED, Some(OF_FILES))), letter(&on[5], Verdict::of(UNREAD, Some(LOCKED)))];
        let got = rows(&all);
        let said: Vec<_> = got.iter().map(|r| (r.state, r.why.clone(), r.files, r.opened, r.savable(), r.at)).collect();
        assert_eq!(said, vec![
            (ROW_MISSING, None, None, None, false, None),
            (CHECKING, None, Some(3), None, false, None),
            (ROW_LANDED, None, Some(5), Some(false), false, Some(9)),
            (ROW_LANDED, None, Some(2), Some(true), true, Some(9)),
            (UNMATCHED, Some(OF_FILES.into()), Some(3), None, false, None),
            (UNREAD, Some(LOCKED.into()), Some(3), None, false, None),
        ], "victim: a judge told nothing came while the letter is in the box, or shown 0 files for a pack still sealed");
        assert_eq!(got[3].note.as_deref(), Some("第二份替换第一份"));
        let unread = rows(&Ins { letters: Vec::new(), book: None, ..all });
        assert_eq!(unread.iter().map(|r| r.state).collect::<Vec<_>>(), [UNREAD, UNREAD, ROW_LANDED, ROW_LANDED, UNREAD, UNREAD], "victim: a party said to have handed over nothing, while it is this machine's own record that did not read");
    }

    #[test]
    fn a_sealed_item_is_refused_by_name_and_nothing_is_made_where_it_would_have_gone() {
        let data = tmp("sealed");
        let case = format!("0x{}", "01".repeat(32));
        let id = galeed::cryptox::AgeIdentity::generate();
        let o = opened_named(&[("a.txt", b"one"), ("b.txt", b"two")]);
        let said = sha_hex(&o.raw);
        land(&data, J, &case, &said, &o, B, 1).expect("landed");
        let dir = crate::verdict::pack_dir(&data, J, &case, &said).expect("a pack folder");
        for (item, bytes) in &o.files {
            let name = crate::dossier::dossier_name(item.name()).expect("a name");
            std::fs::remove_file(dir.join(&name)).unwrap();
            std::fs::write(dir.join(format!("{name}{}", crate::reports::CIPHER_SUFFIX)), galeed::cryptox::age_encrypt(&id.recipient(), bytes).expect("sealed")).unwrap();
        }
        let venue = format!("0x{}", "aa".repeat(20));
        let held = landed_of(&data, J, &venue, &case);
        assert_eq!(held.iter().map(|l| (l.files, l.sealed)).collect::<Vec<_>>(), vec![(2, true)], "as many files as the manifest lists");
        let c = cp::case_ref(1, &venue, &case).map_err(|e| e.0).expect("a case");
        let on = Committed { manifest: said.clone(), ..row(B, 1, 0, 0x11) };
        let got = rows(&ins(vec![on], held, vec![]));
        let to = data.join("out");
        assert_eq!(save_rows(&data, J, &c, &got, Some(&said), &to).map_err(|e| e.0), Err(E_SEALED.to_string()));
        assert!(!to.exists(), "victim: a judge left with an empty folder named after the case");
        let all = save_rows(&data, J, &c, &got, None, &to).map_err(|e| e.0).expect("answered row by row");
        assert_eq!(all.get("rows").and_then(Value::as_arr).and_then(|a| a[0].get("token")).and_then(Value::as_str), Some(E_SEALED));
        assert!(!to.exists());
        for (item, bytes) in &o.files {
            std::fs::write(dir.join(crate::dossier::dossier_name(item.name()).expect("a name")), bytes).unwrap();
        }
        let got = rows(&ins(vec![Committed { manifest: said.clone(), ..row(B, 1, 0, 0x11) }], landed_of(&data, J, &venue, &case), vec![]));
        assert!(save_rows(&data, J, &c, &got, Some(&said), &to).is_ok() && to.is_dir(), "opened, it saves");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_chain_not_read_is_not_a_chain_that_does_not_match() {
        let by = vec![B.to_string()];
        let m = "0x".to_string() + &"11".repeat(32);
        let unread = chain_verdict(Err("nodes down".into()), &m, &by).expect("decided");
        assert_eq!(unread.state, UNREAD, "victim: a party whose good evidence is marked not on chain because a node was down");
        assert!(!unread.settled(), "checked again on the next round");
        let none = chain_verdict(Ok(vec![]), &m, &by).expect("decided");
        assert_eq!((none.state.as_str(), none.why.as_deref()), (UNMATCHED, Some(OF_CHAIN)));
        assert!(!none.settled(), "a commit that lands later is still found");
        assert_eq!(chain_verdict(Ok(vec![row(B, 1, 0, 0x11)]), &m, &by), None);
        assert_eq!(chain_verdict(Ok(vec![row(S, 1, 0, 0x11)]), &m, &by).map(|v| v.state), Some(UNMATCHED.to_string()), "committed by another address is no match");
        assert_eq!(fetch_kind(galeed_casepost::refuse::FILE_HASH), Some(OF_FILES));
        assert_eq!(fetch_kind(galeed_casepost::refuse::FILE_GONE), None, "a file server that does not answer leaves it unread");
        assert!(Verdict::of(UNMATCHED, Some(OF_FILES)).settled() && Verdict::of(CHECKED, None).settled());
    }

    fn subject() -> Value {
        Value::Obj(vec![("chainId".into(), Value::Int(1)), ("codeHash".into(), s(&format!("0x{}", "ab".repeat(32)))), ("contract".into(), s(&format!("0x{}", "aa".repeat(20)))), ("id".into(), s(&format!("0x{}", "01".repeat(32)))), ("kind".into(), s(galeed::body::KIND_EVM))])
    }

    fn opened_named(files: &[(&str, &[u8])]) -> Opened {
        let items: Vec<galeed_evidence::FileItem> = files.iter().enumerate().map(|(i, (_, b))| galeed_evidence::FileItem::listed(&format!("file-{i}.txt"), b, "text/plain").expect("listed")).collect();
        let built = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject(), party: B.into(), files: items, note_md: None }).expect("built");
        let mut v = galeed::json::accept(&built).expect("canonical");
        if let Value::Obj(m) = &mut v {
            for (_, x) in m.iter_mut().filter(|(k, _)| k == galeed_evidence::key::FILES) {
                if let Value::Arr(xs) = x {
                    for (item, (name, _)) in xs.iter_mut().zip(files) {
                        if let Value::Obj(f) = item {
                            for (_, n) in f.iter_mut().filter(|(fk, _)| fk == galeed_evidence::key::NAME) {
                                *n = s(name);
                            }
                        }
                    }
                }
            }
        }
        let raw = galeed::json::canonical(&v).expect("canonical");
        let manifest = galeed_evidence::check(&raw).expect("a manifest from another writer: any non-empty name passes the check");
        let files = manifest.files.iter().cloned().zip(files.iter().map(|(_, b)| b.to_vec())).collect();
        Opened { raw, manifest, files }
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-exhibits-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_manifest_whose_names_cannot_land_is_decided_from_the_letter_alone() {
        let lands = |files: &[(&str, &[u8])]| {
            let o = opened_named(files);
            landable(&o.manifest.files, &sha_hex(&o.raw))
        };
        for bad in ["../outside.txt", "/etc/outside.txt", "a/../b.txt", "./a.txt", ".hidden", "a//b.txt", "a\\b.txt", "c:d.txt"] {
            assert!(!lands(&[("ok.txt", b"one"), (bad, b"two")]), "victim: a party never told why the evidence named {bad} gets no receipt, fetched again every round");
        }
        assert!(!lands(&[("Photo.txt", b"one"), ("photo.txt", b"two")]), "victim: a judge whose dossier keeps one part's bytes under the other's name on a disk that ignores case");
        assert!(!lands(&[("MANIFEST.JSON", b"one")]), "victim: a party whose part is overwritten by the manifest on a disk that ignores case");
        assert!(lands(&[("Photo.txt", b"one"), ("photo.txt", b"one")]), "the same bytes twice land as one file and read back right");
        assert!(lands(&[("manifest.json", b"one"), ("%6Danifest.json", b"two"), ("zikaron-kit/a/x.txt", b"three"), ("a/b.txt", b"four"), ("a%2Fb.txt", b"five")]), "names the escape keeps one to one all land");
    }

    #[test]
    fn a_landing_that_fails_on_this_machine_leaves_no_half_pack_and_keeps_a_whole_one() {
        let data = tmp("land");
        let case = format!("0x{}", "0c".repeat(32));
        let o = opened_named(&[("a.txt", b"one"), ("b.txt", b"two")]);
        let said = sha_hex(&o.raw);
        let dir = crate::verdict::pack_dir(&data, J, &case, &said).expect("a pack folder");
        std::fs::create_dir_all(dir.join("b.txt")).unwrap();
        assert!(land(&data, J, &case, &said, &o, B, 1).is_err(), "a folder in the way of the second part fails the write as a full disk would");
        assert!(!dir.exists(), "victim: a judge whose dossier keeps an unregistered half pack the store never lists");
        land(&data, J, &case, &said, &o, B, 1).expect("the next round lands it whole");
        assert!(crate::dossier::registered_by(&data, J).iter().any(|r| r.manifest == said));
        std::fs::remove_file(dir.join("b.txt")).unwrap();
        std::fs::create_dir_all(dir.join("b.txt")).unwrap();
        assert!(land(&data, J, &case, &said, &o, B, 2).is_err());
        assert!(dir.join("a.txt").is_file() && dir.join(crate::verdict::MANIFEST_FILE).is_file(), "a pack that was whole before the failed landing is kept");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn parts_are_matched_to_the_manifest_by_their_bytes_not_their_names() {
        let id = galeed::cryptox::AgeIdentity::generate();
        let seal = |b: &[u8]| galeed::cryptox::age_encrypt(&id.recipient(), b).expect("sealed");
        let subject = Value::Obj(vec![("chainId".into(), Value::Int(1)), ("codeHash".into(), s(&format!("0x{}", "ab".repeat(32)))), ("contract".into(), s(&format!("0x{}", "aa".repeat(20)))), ("id".into(), s(&format!("0x{}", "01".repeat(32)))), ("kind".into(), s(galeed::body::KIND_EVM))]);
        let files = [("zikaron-kit/a/x.txt", b"one".to_vec()), ("b.txt", b"two".to_vec())];
        let items: Vec<galeed_evidence::FileItem> = files.iter().map(|(n, b)| galeed_evidence::FileItem::listed(n, b, "text/plain").expect("listed")).collect();
        let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject.clone(), party: B.into(), files: items, note_md: None }).expect("built");
        let said = sha_hex(&raw);
        let parts = vec![seal(b"two"), seal(&raw), seal(b"one")];
        let o = open_parts(&parts, &said, std::slice::from_ref(&id)).map_err(|w| w.to_string()).expect("opened whatever the names and order");
        assert_eq!(o.files.iter().map(|(f, b)| (f.name().to_string(), b.clone())).collect::<Vec<_>>(), vec![("zikaron-kit/a/x.txt".to_string(), b"one".to_vec()), ("b.txt".to_string(), b"two".to_vec())], "victim: a judge told a disclosure pack's original does not match because its name was washed");
        assert_eq!(open_parts(&[seal(b"two"), seal(&raw)], &said, std::slice::from_ref(&id)).err(), Some(OF_FILES), "a listed file that is missing");
        let other = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject, party: B.into(), files: Vec::new(), note_md: Some("x".into()) }).expect("built");
        assert_eq!(open_parts(&[seal(&other), seal(b"one"), seal(b"two")], &said, std::slice::from_ref(&id)).err(), Some(OF_MANIFEST), "a sealed manifest other than the one the letter names");
    }

    #[test]
    fn a_case_saves_in_its_own_folder_and_the_folder_shown_stays_the_same() {
        let (_turn, d) = crate::desk_port::bench::empty();
        let root = std::env::temp_dir().join(format!("galeed-save-dir-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for case in ["甲 × 乙", "甲 × 丙"] {
            keep_save_dir(&d, &root);
            assert_eq!(save_dir(&d), root, "victim: a judge whose folder goes one deeper each time they save");
            assert_eq!(save_place(&save_dir(&d), Some(case)), root.join(folder_word(case)));
        }
        assert_eq!(save_place(&root, None), root, "a command line folder is taken as given");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_part_named_as_the_manifest_never_lands_on_it() {
        let m = crate::verdict::MANIFEST_FILE;
        let named = crate::dossier::dossier_name(m).expect("a name");
        assert_ne!(named, m, "victim: a party whose file called manifest.json is overwritten by the manifest and lost after the receipt");
        assert_ne!(crate::dossier::dossier_name("%6Danifest.json"), Some(named), "the escape stays one to one");
    }

    #[test]
    fn a_letter_is_done_only_when_its_pack_is_registered_and_its_receipt_is_in_the_book() {
        let checked = Verdict::of(CHECKED, None);
        assert!(matches!(done_of(&checked, true, true), Done::Yes));
        assert!(matches!(done_of(&checked, true, false), Done::ReceiptOnly), "victim: a party whose receipt failed once and never came");
        assert!(matches!(done_of(&checked, false, true), Done::No), "a registry row lost to a racing writer is put back");
        assert!(matches!(done_of(&Verdict::of(UNMATCHED, Some(OF_LINE)), false, false), Done::Yes), "a group-line letter is decided at the door and not fetched each round");
        assert!(matches!(done_of(&Verdict::of(UNMATCHED, Some(OF_CHAIN)), false, false), Done::No));
        assert!(matches!(done_of(&Verdict::of(UNREAD, Some(LOCKED)), false, false), Done::No));
    }

    #[test]
    fn a_folder_name_is_the_number_and_never_a_path() {
        assert_eq!(folder_word("林小满 × Lumen/工作室"), "林小满 × Lumen-工作室");
        assert_eq!(folder_word(".."), "-");
    }
}

#[cfg(test)]
mod entered_tests {
    use super::*;

    #[test]
    fn evidence_is_entered_under_the_one_the_store_names_not_the_first_to_put_it_on_chain() {
        let m = |n: u8| format!("0x{}", format!("{n:02x}").repeat(32));
        let put = |n: u8, by: &str, block: u64| Committed { chain: 1, case_id: String::new(), at: String::new(), manifest: m(n), by: by.into(), block, log_index: 0, verifier: None, note_hash: None, produced: true };
        let row = |n: u8, by: &str, block: u64, state: &'static str| Row { class: CLASS_PARTY, role: String::new(), n: 1, manifest: m(n), by: by.into(), block: Some(block), state, ..Row::default() };
        let every = vec![put(1, "0xBystander", 5), put(1, "0xParty", 9), put(2, "0xparty", 11), put(3, "0xparty", 12)];
        let got = entered(&[row(1, "0xparty", 9, ROW_LANDED), row(2, "0xparty", 11, ROW_LANDED), row(3, "0xparty", 12, ROW_MISSING)], &every, &every[..1]);
        assert_eq!(got.iter().map(|c| (c.by.as_str(), c.block)).collect::<Vec<_>>(), [("0xParty", 9), ("0xparty", 11)], "victim: a party whose evidence is entered in the ruling under someone else's name");
    }
}

#[cfg(test)]
mod removed_tests {
    use super::*;

    #[test]
    fn an_item_dropped_from_the_store_whose_folder_stays_on_disk_is_refused_as_unsaved_and_one_already_gone_is_not() {
        let kept = removed(Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
        assert!(matches!(&kept, Err((name, detail)) if name == E_UNSAVED && !detail.is_empty()), "{kept:?}");
        assert_eq!(removed(Err(std::io::Error::from(std::io::ErrorKind::NotFound))), Ok(()));
        assert_eq!(removed(Ok(())), Ok(()));
        let v = crate::cli_app::post_said(kept.map(|_| Value::Null)).expect("an answer");
        assert_eq!(v.get(galeed_cli::names::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(galeed_cli::names::K_TOKEN).and_then(Value::as_str), Some(E_UNSAVED), "{v:?}");
        assert_eq!(galeed_cli::cmd::exit_of(&v), galeed_cli::codes::Exit::Denied, "{v:?}");
    }
}

#[cfg(test)]
mod handed_tests {
    use super::*;
    use galeed_casepost::event::Event;
    use galeed_casepost::hidden::{Before, Mark, Of};
    use galeed_casepost::host::Keys;
    use galeed_casepost::letter::{Blob, Case};
    use galeed_casepost::transcript::{render, Params};

    const NOW: u64 = 1_765_000_000;

    struct Raw([u8; 32]);

    impl Keys for Raw {
        fn address(&self, _: &str) -> Result<String, Said> {
            Ok(address_of(&self.0))
        }
        fn derive(&self, _: &str, _: &str) -> Result<[u8; 32], Said> {
            crate::key::Secret::take(self.0).and_then(|s| crate::sign::casepost_key(&s)).ok_or_else(|| no("key", ""))
        }
        fn sign(&self, _: &str, text: &str) -> Result<[u8; 65], Said> {
            crate::key::Secret::take(self.0).and_then(|s| crate::sign::casepost_binding(&s, text)).ok_or_else(|| no("key", ""))
        }
    }

    fn address_of(sk: &[u8; 32]) -> String {
        galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(sk).expect("a key").address())
    }

    struct Side(Raw, Me);

    fn side(seed: u8) -> Side {
        let raw = Raw([seed; 32]);
        let me = Me::of(&raw, "").map_err(|e| e.1).expect("a messaging key");
        Side(raw, me)
    }

    impl Side {
        fn note_on(&self, c: &Case, line: &Line, text: &str, at: u64) -> Event {
            let mut d = Draft::new(c, line, Type::Note);
            d.content = text.into();
            d.sign(&self.1.comm, at).expect("signed")
        }
        fn note(&self, c: &Case, text: &str, at: u64) -> Event {
            self.note_on(c, &Line::Group, text, at)
        }
        fn file(&self, c: &Case, name: &str, bytes: &[u8], at: u64) -> Event {
            let mut d = Draft::new(c, &Line::Group, Type::File);
            d.blobs = vec![Blob { name: name.into(), x: [1; 32], ox: galeed::cryptox::sha256(bytes), bytes: bytes.len() as u64 + 16, key_hash: [1; 32], nonce: [1; 12], urls: vec!["https://f.example/x".into()] }];
            d.sign(&self.1.comm, at).expect("signed")
        }
        fn stand(&self, c: &Case, of: Of, e: &Event, at: u64) -> Event {
            self.note(c, &hidden::write(&Mark { of, print: hidden::print_of(e) }, &Before::default()).expect("written"), at)
        }
    }

    fn record(letters: Vec<Event>, by: &[&Side]) -> String {
        let bindings = by.iter().map(|s| book::binding(&s.0, "", &s.1, true, NOW).map_err(|e| e.1).expect("a binding")).collect();
        render(&Paper { params: Params { zone_minutes: 480, made: NOW, line: "group".into(), by: by[0].1.address.clone(), people: Vec::new(), words: vec![("title".into(), "聊天记录".into())] }, letters, bindings }).expect("rendered")
    }

    fn short_of_bindings(html: &str) -> String {
        render(&Paper { bindings: Vec::new(), ..galeed_casepost::transcript::read(html).expect("a record") }).expect("rendered")
    }

    fn landed_with(tag: &str, c: &Case, by: &str, files: &[(&str, &[u8])]) -> (PathBuf, Committed) {
        let data = std::env::temp_dir().join(format!("galeed-handed-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("dir");
        let subject = subject_of(&CaseRef { case: c.clone(), title: String::new(), seat: String::new() }, &format!("0x{}", "cc".repeat(32)));
        let items: Vec<galeed_evidence::FileItem> = files.iter().map(|(n, b)| galeed_evidence::FileItem::listed(n, b, "text/html").expect("listed")).collect();
        let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject, party: by.into(), files: items.clone(), note_md: None }).expect("built");
        let (manifest, checked) = (sha_hex(&raw), galeed_evidence::check(&raw).expect("a manifest"));
        let o = Opened { raw, manifest: checked, files: items.into_iter().zip(files.iter().map(|(_, b)| b.to_vec())).collect() };
        land(&data, JUDGE, &c.case_id, &manifest, &o, by, 1).expect("landed");
        let on = Committed { chain: 1, case_id: c.case_id.clone(), at: c.venue.clone(), manifest, by: by.into(), block: 5, log_index: 0, verifier: None, note_hash: None, produced: true };
        (data, on)
    }

    const JUDGE: &str = "0x00000000000000000000000000000000000000d1";

    fn book_with(c: &Case, held: &[(&Event, &Side, u64)]) -> Book {
        let mut b = Book { owner: JUDGE.into(), case: Some(c.clone()), ..Book::default() };
        for (e, from, at) in held {
            let line = letter::read(e).expect("a letter").line;
            b.push(line, (*e).clone(), Vec::new(), &from.1.address, false, *at, 0);
        }
        b
    }

    fn row_of(data: &Path, on: &Committed, c: &Case, sides: [&Side; 2], own: &Side, book: Option<Book>) -> Row {
        let parties = vec![(sides[0].1.address.clone(), "buyer".into()), (sides[1].1.address.clone(), "seller".into())];
        let ins = Ins { chain: vec![on.clone()], landed: landed_of(data, JUDGE, &c.venue, &c.case_id), parties, selves: vec![JUDGE.into(), own.1.address.clone()], case: Some(c.clone()), book, ..Ins::default() };
        rows(&ins).into_iter().next().expect("the item")
    }

    fn case(n: &str) -> Case {
        Case::new(1, "0x00000000000000000000000000000000000000aa", n).expect("a case")
    }

    #[test]
    fn a_machine_backup_brings_the_record_of_a_cases_messages_to_an_empty_machine_letter_for_letter() {
        use galeed_casepost::post;
        const PW: &str = "a long backup password";
        let (buyer, seller, own) = (side(0x61), side(0x62), side(0x63));
        let c = case("0x9");
        let (address, open, never) = (buyer.note(&c, "收货地址:杭州市余杭区文一西路 12 号", NOW), seller.note(&c, "书脊有破损", NOW + 1), seller.note(&c, "没有寄到的一句", NOW + 2));
        let stand = buyer.stand(&c, Of::Address, &address, NOW);
        let out = std::env::temp_dir().join(format!("galeed-book-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let (turn, data, me) = crate::desk_port::bench::vault(&[0x64; 16], "judge");
        crate::desk_port::bench::no_station(&turn);
        let r = CaseRef { case: c.clone(), title: "一册书".into(), seat: "judge".into() };
        let mut b = post::fresh(&me, &r);
        b.push(Line::Group, stand, vec![[7; 32]], &buyer.1.address, false, 1_120, 1_121);
        b.push(Line::Group, open.clone(), Vec::new(), &seller.1.address, false, 1_130, 1_131);
        b.set_read(&Line::Group, 1);
        b.save(&crate::casepost::laid(&data, NOW)).map_err(|e| e.1).expect("kept");
        let was = post::book_of(&crate::casepost::laid(&data, NOW), &me, &r).map_err(|e| e.1).expect("read");
        assert_eq!(was.entries.len(), 2);
        let made = crate::backup::export(&out, PW, NOW).expect("a backup");
        drop(turn);
        let (_turn, data) = crate::desk_port::bench::empty();
        crate::kept::forget();
        assert!(!data.join("papers").exists() && crate::register::now_row_listed().ok().flatten().is_none(), "an empty machine");
        crate::keybox::set_pin(crate::desk_port::bench::PIN).expect("a passcode");
        crate::backup::restore(&made.path, PW, crate::backup::From::FirstRun).expect("restored");
        crate::kept::forget();
        let now = post::book_of(&crate::casepost::laid(&data, NOW), &me, &r).map_err(|e| e.1).expect("read");
        assert_eq!(now, was, "victim: a judge who moved to another machine by a backup and cannot check what a party hands in");
        let html = record(vec![address, open, never], &[&buyer, &seller]);
        let (store, on) = landed_with("restored", &c, &buyer.1.address, &[("talk.html", html.as_bytes())]);
        let row = row_of(&store, &on, &c, [&buyer, &seller], &own, Some(now));
        let mut seen: Vec<Option<Seen>> = row.letters.iter().map(|h| h.seen).collect();
        seen.sort_by_key(|s| format!("{s:?}"));
        assert_eq!(seen, [Some(Seen::Hidden(1_120)), Some(Seen::None), Some(Seen::Same(1_130))], "the letters it had are known again, and the one it never had is not");
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn each_message_handed_over_is_set_against_what_this_machine_received() {
        let (buyer, seller, own, other) = (side(0x51), side(0x52), side(0x53), side(0x54));
        let (c, elsewhere) = (case("0x1"), case("0x2"));
        let address = buyer.note(&c, "收货地址:杭州市余杭区文一西路 12 号", NOW);
        let slip = seller.file(&c, "slip.pdf", b"the slip", NOW + 1);
        let photo = seller.file(&c, "photo.png", b"the photo", NOW + 2);
        let open = buyer.note(&c, "书脊有破损", NOW + 3);
        let never = buyer.note(&c, "照片里的破损是运输造成的", NOW + 4);
        let as_address = seller.file(&c, "map.png", b"a map", NOW + 5);
        let aside = buyer.note_on(&c, &Line::Party(buyer.1.address.clone()), "只对判官说的一句", NOW + 6);
        let foreign = buyer.note(&elsewhere, "另一单里的一句", NOW + 7);
        let outside = other.note(&c, "外人的一句", NOW + 8);
        let mine = own.note(&c, "判官说的一句", NOW + 9);
        let all = vec![address.clone(), slip.clone(), photo.clone(), open.clone(), never.clone(), as_address.clone(), aside.clone(), foreign, outside, mine.clone()];
        let html = record(all, &[&buyer, &seller, &own, &other]);
        let edited = record(vec![open.clone()], &[&buyer]).replacen("破损", "完好", 1);
        let unbound = short_of_bindings(&record(vec![open.clone(), never.clone()], &[&buyer]));
        let (data, on) = landed_with("each", &c, &buyer.1.address, &[("talk.html", html.as_bytes()), ("edited.html", edited.as_bytes()), ("unbound.html", unbound.as_bytes()), ("slip.pdf", b"the slip"), ("note.txt", b"plain")]);
        let stands = [
            (buyer.stand(&c, Of::Address, &address, NOW), &buyer, 1_120),
            (buyer.stand(&c, Of::Address, &address, NOW + 50), &buyer, 1_900),
            (seller.stand(&c, Of::File, &slip, NOW), &seller, 1_126),
            (seller.stand(&c, Of::Address, &as_address, NOW), &seller, 1_127),
            (buyer.stand(&c, Of::Message, &aside, NOW), &buyer, 1_128),
        ];
        let mut held: Vec<(&Event, &Side, u64)> = stands.iter().map(|(e, s, at)| (e, *s, *at)).collect();
        held.push((&open, &buyer, 1_118));
        let row = row_of(&data, &on, &c, [&buyer, &seller], &own, Some(book_with(&c, &held)));
        let said: Vec<(Option<Seen>, Option<Attached>)> = row.letters.iter().map(|h| (h.seen, h.attached)).collect();
        assert_eq!(said, [
            (Some(Seen::Hidden(1_120)), None),
            (Some(Seen::Hidden(1_126)), Some(Attached::Matched)),
            (Some(Seen::None), Some(Attached::Missing)),
            (Some(Seen::Same(1_118)), None),
            (Some(Seen::None), None),
            (Some(Seen::None), Some(Attached::Missing)),
            (Some(Seen::None), None),
            (None, None),
            (Some(Seen::None), None),
            (Some(Seen::None), None),
        ], "victim: a judge who cannot tell the message sent then from one written since: the first stand-in's moment; a stand-in of another kind, on another line or in another case covers nothing");
        let roles: Vec<Option<(&str, &str)>> = row.letters.iter().map(|h| h.role.as_ref().map(|(k, r)| (*k, r.as_str()))).collect();
        let (b, s) = (Some((CLASS_PARTY, "buyer")), Some((CLASS_PARTY, "seller")));
        assert_eq!(roles, [b, s, s, b, b, s, b, b, None, Some((CLASS_SEAT, ""))]);
        assert_eq!((row.messages, row.files), (Some(10), Some(4)), "victim: a judge shown a changed record as one more plain file");
        let mut told: Vec<(&str, &str)> = row.unverified.iter().map(|u| (u.file.as_str(), u.why)).collect();
        told.sort_unstable();
        assert_eq!(told, [("edited.html", galeed_casepost::refuse::TRANSCRIPT_CHANGED), ("unbound.html", galeed_casepost::refuse::TRANSCRIPT_UNBOUND)], "victim: a party whose two untouched messages came with no binding, told to the judge as a changed record");
        let face = row.face();
        let cell = |k: &str| face.get(k).and_then(Value::as_arr).cloned().unwrap_or_default();
        let mut names: Vec<String> = cell("unverified").iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        names.sort();
        assert_eq!(names, ["edited.html", "unbound.html"], "the names as they were");
        let why = |f: &str| cell("unverifiedWhy").iter().find(|r| r.get("file").and_then(Value::as_str) == Some(f)).and_then(|r| r.get("token").and_then(Value::as_str).map(str::to_string));
        assert_eq!((why("edited.html").as_deref(), why("unbound.html").as_deref()), (Some("E_MSG_TRANSCRIPT_CHANGED"), Some("E_MSG_TRANSCRIPT_UNBOUND")), "victim: a script that reads one answer for both");
        let text = galeed::json::canonical_text(&row.face());
        assert!(!text.contains("文一西路") && !text.contains("slip.pdf") && text.contains("edited.html"), "victim: a party whose address is printed in a listing: {text}");
        assert_eq!(row.letters[0].words, "收货地址:杭州市余杭区文一西路 12 号", "the page has the words");

        let unread = row_of(&data, &on, &c, [&buyer, &seller], &own, None);
        assert!(unread.letters.iter().enumerate().all(|(i, h)| h.seen == if i == 7 { None } else { Some(Seen::Unread) }), "victim: a party said never to have sent what this machine's unread record may hold: {:?}", unread.letters);
        assert_eq!(row.letters.iter().map(|h| h.attached).collect::<Vec<_>>(), unread.letters.iter().map(|h| h.attached).collect::<Vec<_>>());

        let dir = crate::verdict::pack_dir(&data, JUDGE, &c.case_id, &on.manifest).expect("a pack folder");
        std::fs::remove_file(dir.join(crate::dossier::dossier_name("slip.pdf").expect("a name"))).expect("gone");
        let half = row_of(&data, &on, &c, [&buyer, &seller], &own, Some(book_with(&c, &held)));
        assert_eq!(half.letters[1].attached, Some(Attached::NotReceived), "listed, its bytes not here");
        let talk = dir.join(crate::dossier::dossier_name("talk.html").expect("a name"));
        std::fs::rename(&talk, dir.join(format!("talk.html{}", crate::reports::CIPHER_SUFFIX))).expect("still sealed");
        let sealed = row_of(&data, &on, &c, [&buyer, &seller], &own, Some(book_with(&c, &held)));
        assert_eq!((sealed.opened, sealed.letters.len(), sealed.messages), (Some(false), 0, None), "still sealed: nothing is said of what it holds");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_stand_in_received_under_the_key_before_still_answers_for_what_is_handed_over() {
        let turn = crate::desk_port::bench::turn();
        crate::desk_port::bench::no_station(&turn);
        let (buyer, seller, own) = (side(0x55), side(0x56), side(0x57));
        let c = case("0x3");
        let address = buyer.note(&c, "收货地址", NOW);
        let html = record(vec![address.clone()], &[&buyer]);
        let (data, on) = landed_with("moved", &c, &buyer.1.address, &[("talk.html", html.as_bytes())]);
        let (old, new) = ("0x00000000000000000000000000000000000000c1", "0x00000000000000000000000000000000000000c2");
        std::fs::create_dir_all(galeed_store::places::identity_dir(&data, old).expect("the old key's place")).expect("dir");
        galeed_store::identity::keep_record(&data, old, &[new.to_string()]).expect("the record names the key taken on");
        crate::account::forget();
        let (h, r) = (cp::laid(&data, NOW), CaseRef { case: c.clone(), title: String::new(), seat: cp::SEAT_WORD.into() });
        let mut b = post::book_of(&h, old, &r).map_err(|e| e.1).expect("a book");
        b.push(Line::Group, buyer.stand(&c, Of::Address, &address, NOW), Vec::new(), &buyer.1.address, false, 1_120, 0);
        b.save(&h).map_err(|e| e.1).expect("saved");
        let seen = |b: Option<Book>| row_of(&data, &on, &c, [&buyer, &seller], &own, b).letters[0].seen;
        assert_eq!(seen(post::book_of(&h, new, &r).ok()), Some(Seen::Hidden(1_120)), "victim: a party whose address was sent before the judge changed keys, told it was never received");
        assert_eq!(seen(Some(book_with(&c, &[]))), Some(Seen::None), "the evidence first");
        assert_eq!(seen(Some(book_with(&c, &[(&buyer.stand(&c, Of::Address, &address, NOW), &buyer, 1_300)]))), Some(Seen::Hidden(1_300)), "and the stand-in after it: read again, never kept");
        let _ = std::fs::remove_dir_all(&data);
    }
}
