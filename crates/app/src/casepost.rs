use galeed::json::Value;
use galeed_casepost::book::{Find, Session};
use galeed_casepost::hexs;
use galeed_casepost::hidden::{self, Mark, Of};
use galeed_casepost::host::{Fact, Host, Keys, Known, Said, Set, Shelf, Store, Want};
use galeed_casepost::letter::{self, Case, Line, Type};
use galeed_casepost::member::{Members, Reading, SeatRead};
use galeed_casepost::post::{self, Book, CaseRef, Out, Stored};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const DIR: &str = "case-post";
pub const FIELDS: &str = "fields";
pub const SETTING: &str = "casePost";
pub const STATIONS_VAR: &str = "GALEED_DESK_POST_STATIONS";
pub const SEAT_WORD: &str = "judge";
pub const READ: crate::desk_task::Read = crate::desk_task::Read::CasePost;
pub const SEND: crate::desk_task::Read = crate::desk_task::Read::CasePostSend;

pub const E_NO_CASE: &str = "E_MSG_NO_CASE";
pub const NOT_STANDARD: &str = "casepost.not-standard";
pub const NOT_BINDING: &str = "casepost.not-binding";
pub const NOT_JUDGE: &str = "casepost.not-judge";
pub const NAMES: [&str; 4] = [E_NO_CASE, NOT_STANDARD, NOT_BINDING, NOT_JUDGE];

pub const LINE_ALL: &str = "all";
pub const ROLE_GROUP: &str = "group";

const K_SET_UP: &str = "setUp";
const K_ON: &str = "on";
const K_UNSENT: &str = "unsent";
const K_INBOX: &str = "inbox";
const K_FILES: &str = "files";

fn no(name: &str, detail: impl std::fmt::Display) -> Said {
    (name.to_string(), detail.to_string())
}

pub fn said_text((n, d): &Said) -> String {
    if d.is_empty() { n.clone() } else { crate::lang::with_detail(n, d) }
}

pub fn stations() -> galeed_casepost::table::Stations {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Some(t) = std::env::var(STATIONS_VAR).ok().and_then(|v| galeed_casepost::table::read_override(&v)) {
            galeed_casepost::table::set_stations(Some(t));
        }
    });
    galeed_casepost::table::stations()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Post {
    pub set_up: bool,
    pub on: bool,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
    pub unsent: bool,
}

impl Post {
    fn face(&self) -> Value {
        let list = |v: &[String]| Value::Arr(v.iter().map(|u| Value::Str(u.clone())).collect());
        Value::Obj(vec![(K_FILES.into(), list(&self.files)), (K_INBOX.into(), list(&self.inbox)), (K_ON.into(), Value::Bool(self.on)), (K_SET_UP.into(), Value::Bool(self.set_up))].into_iter().chain(self.unsent.then(|| (K_UNSENT.into(), Value::Bool(true)))).collect())
    }

    fn of(v: &Value) -> Option<Post> {
        let list = |k: &str| -> Option<Vec<String>> { v.get(k)?.as_arr()?.iter().map(|x| x.as_str().map(str::to_string)).collect() };
        let flag = |k: &str| matches!(v.get(k), Some(Value::Bool(true)));
        Some(Post { set_up: flag(K_SET_UP), on: flag(K_ON), inbox: list(K_INBOX)?, files: list(K_FILES)?, unsent: flag(K_UNSENT) })
    }

    pub fn set(&self) -> Option<Set> {
        self.set_up.then(|| Set { on: self.on, inbox: self.inbox.clone(), files: self.files.clone() })
    }
}

pub fn kept(data: &Path) -> Option<Post> {
    let g = galeed_store::global::read(data).ok()?;
    g.extra.iter().find(|(k, _)| k == SETTING).and_then(|(_, v)| Post::of(v))
}

pub fn settings(data: &Path) -> Post {
    kept(data).unwrap_or_else(|| {
        let s = stations();
        Post { set_up: false, on: false, inbox: s.inbox, files: s.files, unsent: false }
    })
}

pub fn write_settings(data: &Path, f: impl FnOnce(&mut Post) -> Result<(), Said>) -> Result<Post, Said> {
    let mut f = Some(f);
    let mut said: Option<Said> = None;
    let mut out = None;
    let base = settings(data);
    let done = galeed_store::global::update(data, |g| {
        let mut p = g.extra.iter().find(|(k, _)| k == SETTING).and_then(|(_, v)| Post::of(v)).unwrap_or_else(|| base.clone());
        if let Some(f) = f.take()
            && let Err(e) = f(&mut p)
        {
            said = Some(e);
            return Err(galeed_store::global::GlobalError::Io(String::new()));
        }
        g.extra.retain(|(k, _)| k != SETTING);
        g.extra.push((SETTING.to_string(), p.face()));
        out = Some(p);
        Ok(())
    });
    if let Some(s) = said {
        return Err(s);
    }
    done.map_err(|e| no(post::E_STORE, format!("{e:?}")))?;
    out.ok_or_else(|| no(post::E_STORE, SETTING))
}

fn shelf_word(s: Shelf) -> &'static str {
    match s {
        Shelf::Post => "post",
        Shelf::Outbox => "outbox",
    }
}

fn safe(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn shelf_dir(data: &Path, owner: &str, shelf: Shelf) -> Result<PathBuf, Said> {
    let root = crate::account::root_of(data, owner);
    let papers = galeed_store::places::papers_dir(data, &root).ok_or_else(|| no(post::E_STORE, format!("no home for {root}")))?;
    Ok(papers.join(DIR).join(shelf_word(shelf)))
}

pub fn record_dir(data: &Path, owner: &str, shelf: Shelf, name: &str) -> Result<PathBuf, Said> {
    if !safe(name) {
        return Err(no(post::E_STORE, format!("{name:?} is not a record name")));
    }
    Ok(shelf_dir(data, owner, shelf)?.join(name))
}

fn io_said(e: std::io::Error, at: &Path) -> Said {
    no(post::E_STORE, format!("{}: {e}", at.display()))
}

pub fn judges() -> Vec<(String, String)> {
    let Ok(ids) = galeed_cli::vault_own::port().identities() else { return Vec::new() };
    let mut out: Vec<(String, String)> = ids.into_iter().filter(|i| i.seat == crate::roles::Role::Judge.as_str() && !i.current_retired).map(|i| (i.current.to_ascii_lowercase(), SEAT_WORD.to_string())).collect();
    out.sort();
    out.dedup();
    out
}

pub fn owner_of(root: &str) -> Result<String, Said> {
    let ids = galeed_cli::vault_own::port().identities().map_err(|v| no(NOT_JUDGE, galeed::json::canonical_text(&v)))?;
    ids.into_iter()
        .find(|i| i.seat == crate::roles::Role::Judge.as_str() && (i.address.eq_ignore_ascii_case(root) || i.current.eq_ignore_ascii_case(root)))
        .map(|i| i.current.to_ascii_lowercase())
        .ok_or_else(|| no(NOT_JUDGE, root))
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub motion: crate::chatmoves::Motion,
    pub tabs: Vec<(String, u8)>,
    pub lines: Vec<(String, String)>,
    pub draft: String,
    pub attached: Option<PathBuf>,
    pub attach_pending: Option<PathBuf>,
    pub marks: Vec<(String, u64)>,
    pub said: Option<String>,
    pub closing: Option<String>,
    pub inbox_open: bool,
    pub shown: Option<Shown0>,
    pub inbox: Option<(u64, u64, Value)>,
    pub status: Option<(u64, Value)>,
    pub typed_inbox: String,
    pub typed_files: String,
    pub unsent: Option<String>,
    pub owner: Option<(String, Option<String>)>,
    pub set: Option<Post>,
    pub local: u64,
    pub loading: Option<(String, String, u64)>,
    pub picking: bool,
    pub inbox_loading: Option<u64>,
    pub status_loading: Option<u64>,
    pub carries: Option<(String, Result<(), String>)>,
    pub carries_loading: Option<String>,
    pub attached_shown: Option<(String, u64)>,
    pub store: Option<(String, u64, Result<Vec<crate::exhibits::Row>, String>)>,
    pub store_loading: Option<(String, u64)>,
    pub saving: Option<Saving>,
    pub adding: Option<Adding>,
}

#[derive(Clone, Debug, Default)]
pub struct Saving {
    pub key: String,
    pub manifest: Option<String>,
    pub dir: String,
    pub picking: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Adding {
    pub key: String,
    pub verifier: bool,
    pub files: Vec<PathBuf>,
    pub who: String,
    pub pack: String,
    pub picking: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Shown0 {
    pub key: String,
    pub line: String,
    pub generation: u64,
    pub lines: Option<Value>,
    pub list: Option<Value>,
    pub said: Option<String>,
}

impl Desk {
    pub fn tab(&self, key: &str) -> u8 {
        self.tabs.iter().find(|(k, _)| k == key).map_or(0, |(_, t)| *t)
    }

    pub fn set_tab(&mut self, key: &str, tab: u8) {
        self.tabs.retain(|(k, _)| k != key);
        self.tabs.push((key.to_string(), tab));
    }

    pub fn line(&self, key: &str) -> String {
        self.lines.iter().find(|(k, _)| k == key).map_or_else(|| LINE_ALL.to_string(), |(_, l)| l.clone())
    }

    pub fn set_line(&mut self, key: &str, line: &str) {
        self.lines.retain(|(k, _)| k != key);
        self.lines.push((key.to_string(), line.to_string()));
    }
}

pub struct Home {
    pub data: PathBuf,
    pub now: u64,
    receives: Receives,
    out: Queued,
}

type Queued = std::sync::Mutex<std::collections::BTreeSet<(String, String, String)>>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Receives {
    Nothing,
    Here,
    KeyElsewhere,
}

pub fn former_boxes(data: &Path) -> Vec<(String, String)> {
    let Ok(ids) = galeed_cli::vault_own::port().identities() else { return Vec::new() };
    let mut out: Vec<(String, String)> = Vec::new();
    for i in ids.iter().filter(|i| i.seat == crate::roles::Role::Judge.as_str()) {
        let keys = crate::moves::record_of(data, &crate::account::root_of(data, &i.current));
        let Some(owner) = keys.last() else { continue };
        out.extend(keys.iter().filter(|k| *k != owner && crate::moves::held_here(k)).map(|k| (owner.clone(), k.clone())));
    }
    out.sort();
    out.dedup();
    out
}


fn former_record(key: &str) -> String {
    format!("former-{}", key.trim_start_matches("0x").to_ascii_lowercase())
}

struct Before<'a>(&'a Home, String);

impl Store for Before<'_> {
    fn fields(&self, owner: &str, shelf: Shelf, _name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        self.0.fields(owner, shelf, &self.1)
    }

    fn part(&self, owner: &str, shelf: Shelf, _name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        self.0.part(owner, shelf, &self.1, part)
    }

    fn put(&self, owner: &str, shelf: Shelf, _name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        self.0.put(owner, shelf, &self.1, fields, parts)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        self.0.names(owner, shelf)
    }

    fn delete(&self, owner: &str, shelf: Shelf, _name: &str) -> Result<(), Said> {
        self.0.delete(owner, shelf, &self.1)
    }
}

fn take_in_formers(h: &Home) {
    for (owner, key) in former_boxes(&h.data) {
        let old = Before(h, former_record(&key));
        let _turn = post::guard();
        if !matches!(old.fields(&owner, Shelf::Post, post::SELF_ID), Ok(Some(_))) || h.fields(&owner, Shelf::Post, post::SELF_ID).is_err() {
            continue;
        }
        let (was, mut now) = (post::mine_of(&old, &owner), post::mine_of(h, &owner));
        let more: Vec<_> = was.wait.into_iter().filter(|(w, _)| !now.wait.iter().any(|(x, _)| x.id == w.id)).collect();
        now.wait.extend(more);
        now.seen = was.seen.into_iter().filter(|id| !now.seen.contains(id)).collect::<Vec<_>>().into_iter().chain(now.seen.iter().cloned()).collect();
        if post::save_mine(h, &owner, &now).is_ok() {
            let _ = old.delete(&owner, Shelf::Post, post::SELF_ID);
        }
    }
}

fn receiving_homes(data: &Path, now: u64) -> [Home; 2] {
    let h = laid(data, now);
    take_in_formers(&h);
    [Home { receives: Receives::Here, ..h }, Home { receives: Receives::KeyElsewhere, ..laid(data, now) }]
}

fn pulled(homes: &[Home; 2], only: Option<&Case>) -> Result<post::Pulled, Said> {
    let pull = |h: &Home| with_stations_named(h, || match only {
        None => galeed_casepost::listen::round(h, None),
        Some(c) => post::pull_case(h, None, c),
    });
    let mut p = pull(&homes[0])?;
    if !p.closing {
        let more = pull(&homes[1])?;
        p.kept += more.kept;
        p.closing |= more.closing;
    }
    Ok(p)
}

fn take_pushed(data: &Path, wraps: Vec<galeed_casepost::event::Event>) -> Result<usize, Said> {
    let homes = receiving_homes(data, crate::deskcore::now());
    let take = |h: &Home, wraps| with_stations_named(h, || post::take_pushed(h, wraps));
    Ok(take(&homes[0], wraps.clone())? + take(&homes[1], wraps)?)
}

fn caught_up(data: &Path, url: &str) {
    for h in &receiving_homes(data, crate::deskcore::now()) {
        post::caught_up(h, url);
    }
}

pub fn laid(data: &Path, now: u64) -> Home {
    let _ = stations();
    Home { data: data.to_path_buf(), now, receives: Receives::Nothing, out: Default::default() }
}

impl Store for Home {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        let p = record_dir(&self.data, owner, shelf, name)?.join(FIELDS);
        let Some(bytes) = galeed_store::local::read_opt(&p).map_err(|e| io_said(e, &p))? else { return Ok(None) };
        let v = galeed::json::read_open(&bytes).ok_or_else(|| no(post::E_STORE, format!("{} does not read", p.display())))?;
        let pairs = v.as_arr().ok_or_else(|| no(post::E_STORE, format!("{} is not a list", p.display())))?;
        pairs
            .iter()
            .map(|x| match x.as_arr().map(Vec::as_slice) {
                Some([Value::Str(k), Value::Str(v)]) => Ok((k.clone(), v.clone())),
                _ => Err(no(post::E_STORE, format!("{} holds a field out of form", p.display()))),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        if !safe(part) || part == FIELDS {
            return Err(no(post::E_STORE, format!("{part:?} is not a part name")));
        }
        let p = record_dir(&self.data, owner, shelf, name)?.join(part);
        galeed_store::local::read_opt(&p).map_err(|e| io_said(e, &p))
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let dir = record_dir(&self.data, owner, shelf, name)?;
        if let Some((bad, _)) = parts.iter().find(|(n, _)| !safe(n) || n == FIELDS) {
            return Err(no(post::E_STORE, format!("{bad:?} is not a part name")));
        }
        galeed_store::local::create_dir_all(&dir).map_err(|e| io_said(e, &dir))?;
        for (n, bytes) in parts {
            let p = dir.join(n);
            galeed_store::local::write(&p, bytes).map_err(|e| io_said(e, &p))?;
        }
        if let (Shelf::Post, Some(Value::Arr(ids))) = (shelf, parts.iter().find(|(n, _)| n == "queued").and_then(|(_, b)| galeed::json::read_open(b))) {
            self.out.lock().unwrap_or_else(|p| p.into_inner()).extend(ids.iter().filter_map(Value::as_str).map(|id| (owner.to_string(), name.to_string(), id.to_string())));
        }
        let v = Value::Arr(fields.iter().map(|(k, v)| Value::Arr(vec![Value::Str(k.clone()), Value::Str(v.clone())])).collect());
        let bytes = galeed::json::canonical(&v).map_err(|t| no(post::E_STORE, t.name()))?;
        let p = dir.join(FIELDS);
        galeed_store::local::write(&p, &bytes).map_err(|e| io_said(e, &p))
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        if self.receives == Receives::KeyElsewhere {
            return Ok(Vec::new());
        }
        let dir = shelf_dir(&self.data, owner, shelf)?;
        let listed = match galeed_store::local::list(&dir) {
            Ok(l) => l,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_said(e, &dir)),
        };
        Ok(listed.into_iter().filter(|c| c.dir && !c.raw && safe(&c.name) && galeed_store::local::exists(&dir.join(&c.name).join(FIELDS))).map(|c| c.name).collect())
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        let dir = record_dir(&self.data, owner, shelf, name)?;
        match galeed_store::local::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_said(e, &dir)),
            _ => Ok(()),
        }
    }
}

fn secret_of(owner: &str) -> Result<crate::key::Secret, Said> {
    let a = crate::key::Address::parse(owner).ok_or_else(|| no(galeed_casepost::refuse::KEY, owner))?;
    crate::key::load(Some(&crate::places::key_slot(&a))).map_err(|f| no(galeed_casepost::refuse::KEY, f.said()))?.ok_or_else(|| no(galeed_casepost::refuse::KEY, format!("no key for {owner} here")))
}

fn comm_of(s: &crate::key::Secret) -> Result<[u8; 32], Said> {
    crate::sign::casepost_key(s).ok_or_else(|| no(galeed_casepost::refuse::KEY, "the messaging key could not be derived"))
}

pub fn bound(address: &str, key: &[u8; 32], text: &str) -> Result<(), Said> {
    if text == galeed_casepost::key::statement(address, key) {
        return Ok(());
    }
    Err(no(NOT_BINDING, "only this key's own binding statement is signed"))
}

impl Keys for Home {
    fn address(&self, owner: &str) -> Result<String, Said> {
        let a = owner.to_ascii_lowercase();
        if galeed::hexform::is_hex20(&a) { Ok(a) } else { Err(no(galeed_casepost::refuse::KEY, owner)) }
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        if info != galeed_casepost::KEY_INFO {
            return Err(no(galeed_casepost::refuse::KEY, format!("{info:?} is not the messaging key's purpose")));
        }
        let here = match self.receives {
            Receives::KeyElsewhere if !former_boxes(&self.data).iter().any(|(_, k)| k == owner) => self.stands_in(owner),
            _ => None,
        };
        comm_of(&secret_of(here.as_deref().unwrap_or(owner))?)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        let s = secret_of(owner)?;
        let mut comm = comm_of(&s)?;
        let key = galeed_casepost::event::xonly(&comm).map_err(galeed_casepost::host::said);
        comm.iter_mut().for_each(|b| *b = 0);
        bound(&self.address(owner)?, &key?, text)?;
        crate::sign::casepost_binding(&s, text).ok_or_else(|| no(galeed_casepost::refuse::KEY, "the statement could not be signed"))
    }
}

impl Host for Home {
    fn set(&self) -> Option<Set> {
        kept(&self.data).and_then(|p| p.set())
    }

    fn facts(&self, owner: &str, case: &Case, _since: u64) -> Known<Fact<Members>> {
        match known(self.members(owner, case), self.stamp()) {
            Known::Is(f) if self.receives != Receives::Nothing && !f.value.holds(&Line::Group, owner) => match self.current_of(owner, case.chain) {
                Ok(now) if now.eq_ignore_ascii_case(owner) => Known::Is(f),
                Ok(_) => Known::NotYet,
                Err(s) => Known::No(s),
            },
            got => got,
        }
    }

    fn current(&self, owner: &str, chain: u64, _since: u64) -> Known<Fact<String>> {
        known(self.current_of(owner, chain), self.stamp())
    }

    fn ask(&self, _owner: &str, _want: &Want) {}

    fn locals(&self) -> Vec<(String, String)> {
        let here = judges();
        if self.receives != Receives::KeyElsewhere {
            return here;
        }
        let mut away: Vec<(String, String)> = former_boxes(&self.data).into_iter().map(|(o, _)| (o, SEAT_WORD.to_string())).filter(|x| !here.contains(x)).collect();
        away.dedup();
        away
    }

    fn formers(&self, owner: &str) -> Vec<String> {
        let mine = former_boxes(&self.data).into_iter().filter(|(o, _)| o.eq_ignore_ascii_case(owner)).map(|(_, k)| k);
        let stands = (self.receives == Receives::KeyElsewhere).then(|| self.stands_in(owner)).flatten();
        mine.filter(|k| Some(k) != stands.as_ref()).collect()
    }

    fn title(&self, _case: &Case) -> String {
        String::new()
    }

    fn now(&self) -> u64 {
        self.now
    }

    fn stamp(&self) -> u64 {
        stamp()
    }
}

impl Home {
    fn stands_in(&self, owner: &str) -> Option<String> {
        let held: Vec<String> = former_boxes(&self.data).into_iter().filter(|(o, _)| o.eq_ignore_ascii_case(owner)).map(|(_, k)| k).collect();
        let order = crate::moves::record_of(&self.data, &crate::account::root_of(&self.data, owner));
        order.into_iter().rev().find(|k| held.contains(k))
    }

    pub fn members(&self, owner: &str, case: &Case) -> Result<Members, Said> {
        reading(&self.data, owner, case)?.members().map_err(galeed_casepost::host::said)
    }

    pub fn current_of(&self, owner: &str, chain: u64) -> Result<String, Said> {
        let (net, eps) = wire_on(&self.data, owner, chain)?;
        galeed_cli::v4::current_of(&net, &eps, chain, owner).map_err(|v| no(post::E_CHAIN_UNREAD, galeed::json::canonical_text(&v)))
    }
}

fn known<T>(got: Result<T, Said>, read: u64) -> Known<Fact<T>> {
    match got {
        Ok(value) => Known::Is(Fact { value, block: 0, read }),
        Err(s) => Known::No(s),
    }
}

pub fn stamp() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = u64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()).unwrap_or(u64::MAX);
    let mut last = LAST.load(std::sync::atomic::Ordering::SeqCst);
    loop {
        let next = now.max(last + 1);
        match LAST.compare_exchange(last, next, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst) {
            Ok(_) => return next,
            Err(seen) => last = seen,
        }
    }
}

fn wire_on(data: &Path, owner: &str, chain: u64) -> Result<(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints), Said> {
    let root = crate::account::root_of(data, owner);
    let w = crate::endpoints::chain_line(data, &root, chain).ok_or_else(|| no(post::E_CHAIN_UNREAD, crate::lang::with_detail(crate::endpoints::R_NO_NODES, chain)))?;
    crate::publish::Line::Wire(&w).open(chain).map_err(|e| no(post::E_CHAIN_UNREAD, e))
}

fn unread(e: &galeed_venue::read::ReadError) -> Said {
    no(post::E_CHAIN_UNREAD, galeed::json::canonical_text(&e.face()))
}

fn standing_read(e: galeed_venue::read::ReadError) -> Said {
    use galeed_venue::read::ReadError;
    match e {
        ReadError::Shape { .. } | ReadError::Refused { .. } => no(NOT_STANDARD, galeed::json::canonical_text(&e.face())),
        other => unread(&other),
    }
}

pub const CASE_WAIT_SECS: u64 = 24 * 60 * 60;

pub const NOT_SEEN_YET: &str = "case-not-seen-yet:";

static NOT_SEEN: std::sync::Mutex<Vec<(String, u64)>> = std::sync::Mutex::new(Vec::new());

fn unseated(judge: &str) -> bool {
    judge.trim_start_matches("0x").chars().all(|c| c == '0')
}

pub fn not_seen_yet(key: &str, now: u64) -> Said {
    let mut held = NOT_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let first = match held.iter().find(|(k, _)| k == key) {
        Some((_, t)) => *t,
        None => {
            held.push((key.to_string(), now));
            now
        }
    };
    if now.saturating_sub(first) < CASE_WAIT_SECS { no(post::E_CHAIN_UNREAD, &format!("{NOT_SEEN_YET}{key}")) } else { no(E_NO_CASE, key) }
}

const SEATS_OF_ANY: u64 = 64;

fn of_a_standard(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, c: &Case) -> Result<bool, Said> {
    use galeed_venue::deployment::{recognise, Recognised as R};
    match recognise(&net.wire, eps, c.chain, &c.venue, "") {
        R::Yes { code_hash, .. } | R::RedLine { got: code_hash, .. } => Ok(crate::standards::of(&code_hash).is_some()),
        R::NoCode { .. } => Ok(false),
        R::Unavailable { who, .. } => Err(no(post::E_CHAIN_UNREAD, crate::publish::said_unread(&who))),
    }
}

fn speaks(roles: &[String], parties: &[String]) -> bool {
    !roles.is_empty() && parties.len() >= roles.len()
}


fn roles_key(c: &Case) -> String {
    format!("roles:{}:{}", c.chain, c.venue.to_ascii_lowercase())
}

type RolesRead = std::collections::BTreeMap<(PathBuf, String, String), Vec<String>>;

static ROLES_READ: std::sync::Mutex<RolesRead> = std::sync::Mutex::new(RolesRead::new());

fn roles_read() -> std::sync::MutexGuard<'static, RolesRead> {
    ROLES_READ.lock().unwrap_or_else(|e| e.into_inner())
}

fn keep_roles(data: &Path, owner: &str, c: &Case, roles: &[String]) {
    use galeed_scan::kept::Record;
    let at = (data.to_path_buf(), crate::account::root_of(data, owner), roles_key(c));
    if roles_read().get(&at).is_some_and(|r| r == roles) {
        return;
    }
    let record = crate::checked::Checked::open(data, &at.1);
    record.keep(&at.2, Value::Str(roles.join(",")));
    record.save_said();
    roles_read().insert(at, roles.to_vec());
}

pub struct RoleWords(Vec<String>);

impl RoleWords {
    #[cfg(test)]
    pub(crate) fn said(roles: &[&str]) -> RoleWords {
        RoleWords(roles.iter().map(|r| r.to_string()).collect())
    }

    pub fn of(data: &Path, owner: &str, c: &Case) -> RoleWords {
        use galeed_scan::kept::Record;
        let at = (data.to_path_buf(), crate::account::root_of(data, owner), roles_key(c));
        if let Some(r) = roles_read().get(&at) {
            return RoleWords(r.clone());
        }
        let kept = crate::checked::Checked::open(data, &at.1).fact(&at.2);
        let roles: Option<Vec<String>> = kept.as_ref().and_then(Value::as_str).map(|r| r.split(',').map(str::to_string).collect());
        if let Some(r) = &roles {
            roles_read().insert(at, r.clone());
        }
        RoleWords(roles.unwrap_or_default())
    }


    fn party(&self, i: usize, book: &str) -> String {
        self.0.get(i).cloned().unwrap_or_else(|| book.to_string())
    }

    pub fn row(&self, book: &str) -> String {
        match book {
            "buyer" => self.party(0, book),
            "seller" => self.party(1, book),
            other => other.to_string(),
        }
    }

    pub fn member(&self, m: &Members, a: &str) -> String {
        let book = post::role_word(m, a);
        match m.roles_of(a).first() {
            Some(galeed_casepost::member::Role::Party(i)) => self.party(*i, &book),
            _ => book,
        }
    }

    fn rows(&self, to: &mut Value) {
        let Value::Arr(rows) = to else { return };
        for r in rows {
            if let Value::Obj(cells) = r {
                for (_, v) in cells.iter_mut().filter(|(k, _)| k == "role") {
                    *v = s(&self.row(v.as_str().unwrap_or_default()));
                }
            }
        }
    }

    fn sent(&self, mut said: Value) -> Value {
        if let Value::Obj(m) = &mut said {
            for (k, v) in m.iter_mut() {
                match (k.as_str(), v) {
                    ("to", v) => self.rows(v),
                    ("notice", Value::Obj(n)) => n.iter_mut().filter(|(k, _)| k == "to").for_each(|(_, v)| self.rows(v)),
                    _ => {}
                }
            }
        }
        said
    }

    fn judged(&self, got: Judged) -> Judged {
        got.map(|v| self.sent(v)).map_err(|(why, v)| (why, self.sent(v)))
    }
}

pub fn reading(data: &Path, owner: &str, c: &Case) -> Result<Reading, Said> {
    use galeed_venue::read::{self as vr, ReadError};
    let (net, eps) = wire_on(data, owner, c.chain)?;
    let id: [u8; 32] = galeed::hexform::decode(&c.case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| no(E_NO_CASE, &c.case_id))?;
    let roles = vr::party_roles(&net.wire, &eps, c.chain, &c.venue).map_err(standing_read)?.value;
    let mut seats = Vec::new();
    for k in 0..crate::complaints::file::SEATS_MOST {
        if k == SEATS_OF_ANY && !of_a_standard(&net, &eps, c)? {
            break;
        }
        match vr::seat_of(&net.wire, &eps, c.chain, &c.venue, &id, k) {
            Ok(s) => seats.push(s.value),
            Err(ReadError::Refused { .. }) => break,
            Err(ReadError::Unread { reading, .. }) if reading == vr::SOURCING_SINGLE && !seats.is_empty() => break,
            Err(e) => return Err(standing_read(e)),
        }
    }
    let first = match seats.first() {
        Some(f) if !unseated(&f.judge) || !f.parties.is_empty() => f,
        _ => return Err(not_seen_yet(&format!("{}:{}:{}", c.chain, c.venue, c.case_id).to_ascii_lowercase(), crate::deskcore::now())),
    };
    let parties: Vec<String> = first.parties.iter().map(|p| p.to_ascii_lowercase()).collect();
    if !speaks(&roles, &parties) {
        return Err(no(NOT_STANDARD, &c.venue));
    }
    keep_roles(data, owner, c, &roles);
    let n = galeed_casepost::member::role_count(&roles.join(","));
    let mut ask: Vec<String> = parties.iter().take(n).cloned().collect();
    ask.extend(seats.iter().map(|s| s.judge.to_ascii_lowercase()).filter(|j| !j.is_empty()));
    ask.sort();
    ask.dedup();
    let mut current = Vec::new();
    for a in ask {
        let now = galeed_cli::v4::current_of(&net, &eps, c.chain, &a).map_err(|v| no(post::E_CHAIN_UNREAD, galeed::json::canonical_text(&v)))?;
        current.push((a, now.to_ascii_lowercase()));
    }
    let seats = seats.iter().map(|s| SeatRead { judge: s.judge.to_ascii_lowercase(), state: u8::try_from(s.state).unwrap_or(u8::MAX), accepted: s.accepted }).collect();
    Ok(Reading { case: c.clone(), roles: roles.join(","), parties, seats, current })
}

pub fn case_ref(chain: u64, venue: &str, case_id: &str) -> Result<CaseRef, Said> {
    let case = Case::new(chain, venue, case_id).ok_or_else(|| no(E_NO_CASE, format!("{chain}/{venue}/{case_id}")))?;
    Ok(CaseRef { case, title: String::new(), seat: SEAT_WORD.to_string() })
}

static LIVE: AtomicBool = AtomicBool::new(false);
static PULLED_AT: AtomicU64 = AtomicU64::new(0);
static ROUND: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU64 = AtomicU64::new(0);
static LOCKED_AT: AtomicU64 = AtomicU64::new(0);
static UNLOCKED_AT: AtomicU64 = AtomicU64::new(0);

pub fn unlocked_at() -> Option<u64> {
    Some(UNLOCKED_AT.load(Ordering::SeqCst)).filter(|t| *t > 0)
}

pub fn pulled_at() -> Option<u64> {
    Some(PULLED_AT.load(Ordering::SeqCst)).filter(|t| *t > 0)
}

pub fn live() -> bool {
    LIVE.load(Ordering::SeqCst)
}

pub fn set_live(on: bool) {
    LIVE.store(on, Ordering::SeqCst);
}

static PUSHED: AtomicU64 = AtomicU64::new(0);

static WAKE: std::sync::Mutex<Option<crate::work::Handle>> = std::sync::Mutex::new(None);

pub fn pushed() -> u64 {
    PUSHED.load(Ordering::SeqCst)
}

pub fn wake_with(h: Option<crate::work::Handle>) {
    if let Some(h) = h {
        *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    }
}

pub(crate) fn note_pushed() {
    GEN.fetch_add(1, Ordering::SeqCst);
    PUSHED.fetch_add(1, Ordering::SeqCst);
    let wake = WAKE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(w) = wake {
        w.wake();
    }
}

pub fn generation() -> u64 {
    GEN.load(Ordering::SeqCst)
}

pub fn locked_at() -> Option<u64> {
    Some(LOCKED_AT.load(Ordering::SeqCst)).filter(|t| *t > 0)
}

pub const ROUND_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

static RESET_AFTER: AtomicBool = AtomicBool::new(false);

fn stop_round(now: u64) {
    galeed_casepost::halt::set(true);
    let until = std::time::Instant::now() + ROUND_WAIT;
    while ROUND.load(Ordering::SeqCst) && std::time::Instant::now() < until {
        std::thread::sleep(galeed_net::SLICE);
    }
    LOCKED_AT.store(now, Ordering::SeqCst);
}

pub fn leave(now: u64) {
    stop_round(now);
    if ROUND.load(Ordering::SeqCst) {
        RESET_AFTER.store(true, Ordering::SeqCst);
    } else {
        galeed_casepost::halt::set(false);
    }
}

pub fn hold(now: u64) {
    RESET_AFTER.store(false, Ordering::SeqCst);
    stop_round(now);
}

pub fn back() {
    RESET_AFTER.store(false, Ordering::SeqCst);
    galeed_casepost::halt::set(false);
    if locked_at().is_some() {
        UNLOCKED_AT.store(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), Ordering::SeqCst);
    }
}

pub fn round(data: &Path, now: u64) -> Result<post::Pulled, Said> {
    round_of(data, now, None)
}

fn round_of(data: &Path, now: u64, only: Option<&Case>) -> Result<post::Pulled, Said> {
    if galeed_casepost::halt::on() {
        return Ok(post::Pulled { kept: 0, reached: 0, down: Vec::new(), closing: true });
    }
    ROUND.store(true, Ordering::SeqCst);
    cards_kept_out(&laid(data, now));
    let homes = receiving_homes(data, now);
    let got = pulled(&homes, only);
    if only.is_none() {
        galeed_casepost::listen::facts_changed(&homes[0], None, &Threads);
    }
    if live() {
        live_start(data);
    }
    if got.as_ref().is_ok_and(|p| !p.closing) {
        crate::exhibits::check_all(data, now, only);
    }
    ROUND.store(false, Ordering::SeqCst);
    if RESET_AFTER.swap(false, Ordering::SeqCst) {
        galeed_casepost::halt::set(false);
    }
    if let Some(p) = got.as_ref().ok().filter(|p| !p.closing) {
        *LAST_ROUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(Reached { reached: p.reached as u64, down: p.down.clone() });
        if reached_any(p) {
            PULLED_AT.store(now, Ordering::SeqCst);
        }
        GEN.fetch_add(1, Ordering::SeqCst);
    }
    got
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reached {
    pub reached: u64,
    pub down: Vec<String>,
}

static LAST_ROUND: std::sync::Mutex<Option<Reached>> = std::sync::Mutex::new(None);

pub fn last_round() -> Option<Reached> {
    LAST_ROUND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn reached_any(p: &post::Pulled) -> bool {
    p.reached > 0
}

pub fn all_down(r: &Reached) -> bool {
    r.reached == 0 && !r.down.is_empty()
}

pub fn catches_up() -> bool {
    true
}


pub fn pull_once(data: &Path, now: u64, only: Option<&Case>) -> Option<u64> {
    if live() {
        return pulled_at();
    }
    static ONCE: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| round_of(data, now, only).ok().and_then(|p| if reached_any(&p) { Some(now) } else { pulled_at() }))
}


fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(mut m: Vec<(&str, Value)>) -> Value {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn opt_n(n: Option<u64>) -> Value {
    n.map_or(Value::Null, Value::Int)
}

pub fn line_word(l: &Line) -> String {
    match l {
        Line::Group => LINE_ALL.to_string(),
        Line::Party(a) => a.clone(),
    }
}

fn party_now<'a>(m: &'a Members, a: &str) -> Option<&'a str> {
    m.parties.iter().find(|p| p.stands_for.eq_ignore_ascii_case(a)).map(|p| p.address.as_str())
}

pub fn role_of(w: &RoleWords, m: Option<&Members>, a: &str) -> String {
    let holder = |m: &Members| if m.roles_of(a).is_empty() { party_now(m, a).unwrap_or(a).to_string() } else { a.to_string() };
    m.map(|m| w.member(m, &holder(m))).unwrap_or_default()
}

pub fn line_role(w: &RoleWords, m: Option<&Members>, l: &Line) -> String {
    match (l, m) {
        (Line::Group, _) => ROLE_GROUP.to_string(),
        (Line::Party(a), Some(m)) => m.parties.iter().find(|p| p.stands_for == *a).map(|p| w.member(m, &p.address)).unwrap_or_default(),
        _ => String::new(),
    }
}

pub fn unread_on(b: &Book, line: &Line) -> u64 {
    let r = b.read_of(line);
    b.entries.iter().filter(|e| e.line == *line && !e.mine && e.seq > r && letter::read(&e.letter).is_some_and(|l| l.kind != Type::Receipt)).count() as u64
}

pub fn lines_of(m: Option<&Members>, me: &str) -> Vec<Line> {
    match m {
        Some(m) => m.lines().into_iter().filter(|l| m.holds(l, me)).collect(),
        None => vec![Line::Group],
    }
}

pub const K_HIDDEN: &str = "hidden";
pub const K_WHAT: &str = "what";

pub fn hidden_of(b: &Book, e: &Stored, m: Option<&Members>) -> Option<Mark> {
    let l = letter::read(&e.letter).filter(|l| l.kind == Type::Note && l.line == Line::Group && e.line == Line::Group)?;
    let judge = e.mine || e.from.eq_ignore_ascii_case(&b.owner) || m.is_some_and(|m| m.judges.iter().any(|j| j.address.eq_ignore_ascii_case(&e.from)) && !m.parties.iter().any(|p| p.address.eq_ignore_ascii_case(&e.from)));
    hidden::read(&l.event.content).filter(|_| !judge)
}


fn hidden_face(x: &Mark) -> Value {
    obj(vec![("fingerprint", s(&hexs::lower(&x.print))), (K_WHAT, s(x.of.word()))])
}

pub fn hidden_said(row: &Value) -> Option<&'static str> {
    let what = row.get(K_HIDDEN)?.get(K_WHAT)?.as_str()?;
    Some(crate::lang::t(match Of::ALL.into_iter().find(|o| o.word() == what)? {
        Of::Address => crate::lang::Key::MsgHidAddress,
        Of::File => crate::lang::Key::MsgHidFile,
        Of::Message => crate::lang::Key::MsgHidText,
    }))
}

pub struct Shown<'a> {
    pub data: &'a Path,
    pub me: &'a str,
    pub book: &'a Book,
    pub members: Option<&'a Members>,
    pub words: RoleWords,
}

impl Shown<'_> {
    fn who(&self, a: &str) -> Value {
        let former = !a.eq_ignore_ascii_case(self.me) && self.members.is_some_and(|m| m.roles_of(a).is_empty() && party_now(m, a).is_none());
        obj(vec![("address", s(a)), ("former", Value::Bool(former)), ("me", Value::Bool(a.eq_ignore_ascii_case(self.me))), ("role", s(&role_of(&self.words, self.members, a)))])
    }

    pub fn message(&self, e: &Stored) -> Option<Value> {
        let l = letter::read(&e.letter)?;
        let id = e.letter.id_hex();
        let unread = !e.mine && e.seq > self.book.read_of(&e.line);
        let kind = match l.kind {
            Type::Note => "text",
            Type::File => "file",
            Type::Evidence => "evidence",
            Type::Receipt => return None,
            Type::Added | Type::Closed | Type::Opened => "system",
        };
        let mut m = vec![("seq", Value::Int(e.seq)), ("id", s(&id)), ("at", Value::Int(e.letter.created_at)), ("gotAt", Value::Int(e.got_at)), ("from", self.who(&e.from)), ("unread", Value::Bool(unread)), ("line", s(&line_word(&e.line))), ("kind", s(kind)), ("text", s(&e.letter.content))];
        if let Some(x) = hidden_of(self.book, e, self.members) {
            m.push((K_HIDDEN, hidden_face(&x)));
        }
        if let Some(b) = l.blobs.first().filter(|_| l.kind == Type::File) {
            let (state, path) = self.book.file_state(&id);
            let path = path.filter(|p| Path::new(p).is_file());
            let state = if e.mine { "sent".to_string() } else if state == "fetched" && path.is_none() { "new".to_string() } else { state };
            m.push(("file", obj(vec![("name", s(&b.name)), ("bytes", Value::Int(b.bytes.saturating_sub(16))), ("sha256", s(&hexs::prefixed(&b.ox))), ("state", s(&state)), ("path", path.map_or(Value::Null, Value::Str))])));
        }
        if l.kind == Type::Evidence {
            m.push(("evidence", crate::exhibits::evidence_face(self.data, self.me, self.book, e, &l)));
        }
        if matches!(l.kind, Type::Added | Type::Closed | Type::Opened) {
            let event = match (l.kind, e.mine) {
                (Type::Added, _) => "judgeAdded",
                (Type::Closed, true) => "selfClosed",
                (Type::Closed, false) => "memberClosed",
                (Type::Opened, true) => "selfReopened",
                _ => "memberReopened",
            };
            m.push(("system", obj(vec![("event", s(event)), ("class", l.class.clone().map_or(Value::Null, Value::Str)), ("manifest", l.manifest.clone().map_or(Value::Null, Value::Str))])));
        }
        if e.mine && l.kind != Type::Evidence {
            let ds = self.book.deliveries(&id);
            let to = ds.iter().map(|d| obj(vec![("address", s(&d.address)), ("role", s(&self.words.row(&d.seat))), ("state", s(&d.state)), ("why", d.why.clone().map_or(Value::Null, Value::Str))])).collect();
            m.push(("delivery", obj(vec![("sending", Value::Bool(ds.iter().any(|d| d.state == "sending"))), ("to", Value::Arr(to))])));
        }
        Some(obj(m))
    }
}

fn case_members(c: &Case) -> Vec<(&'static str, Value)> {
    vec![("chain", Value::Int(c.chain)), ("contract", s(&c.venue)), ("case", s(&c.case_id))]
}

pub struct Ask<'a> {
    pub data: &'a Path,
    pub me: &'a str,
    pub now: u64,
    pub pulled: Option<u64>,
}

pub fn letter_waits(data: &Path, owner: &str, case: &Case) -> bool {
    let home = laid(data, crate::deskcore::now());
    let wait = post::mine_of(&home, owner).wait;
    if wait.is_empty() {
        return false;
    }
    let comms: Vec<[u8; 32]> = std::iter::once(owner.to_string()).chain(home.formers(owner)).filter_map(|k| galeed_casepost::book::Me::of(&home, &k).ok().map(|m| m.comm)).collect();
    wait.iter().any(|(w, _)| matches!(galeed_casepost::book::unwrap(w, &comms), galeed_casepost::book::Unwrapped::Letter { letter, .. } if letter.case == *case))
}

impl Ask<'_> {
    fn home(&self) -> Home {
        laid(self.data, self.now)
    }

    pub fn tail(&self) -> Vec<(&'static str, Value)> {
        let mut out = vec![("live", Value::Bool(live())), ("pulledAt", opt_n(self.pulled))];
        if let Some(r) = last_round().filter(all_down) {
            out.push(("relaysDown", Value::Arr(r.down.iter().map(|u| s(u)).collect())));
        }
        out
    }

    pub fn book(&self, c: &CaseRef) -> Result<Book, Said> {
        post::book_of(&self.home(), self.me, c)
    }

    pub fn members(&self, c: &CaseRef) -> Result<Members, Said> {
        self.home().members(self.me, &c.case).map_err(|(n, d)| if n == post::E_CHAIN_UNREAD && d.starts_with(NOT_SEEN_YET) { (E_NO_CASE.to_string(), d) } else { (n, d) })
    }

    pub fn states(&self, m: &Members) -> Vec<(String, String)> {
        let mut dir = Session::new(&post::directory(), self.now);
        let mut out: Vec<(String, String)> = Vec::new();
        for x in m.parties.iter().chain(m.judges.iter()) {
            if x.address.eq_ignore_ascii_case(self.me) || out.iter().any(|(y, _)| *y == x.address) {
                continue;
            }
            let st = match dir.find(&x.address) {
                Find::Open { .. } => "ok",
                Find::Off { .. } => "closed",
                Find::NotSetUp => "none",
                Find::Unreachable => "unreachable",
                Find::Conflict => "conflict",
            };
            out.push((x.address.clone(), st.to_string()));
        }
        dir.close();
        out
    }

    pub fn lines(&self, c: &CaseRef, states: bool) -> Result<Value, Said> {
        let post = settings(self.data);
        let book = self.book(c)?;
        let m = self.members(c);
        let said = m.as_ref().err().cloned();
        let m = m.ok();
        let mine = lines_of(m.as_ref(), self.me);
        let words = RoleWords::of(self.data, self.me, &c.case);
        let states = m.as_ref().filter(|_| states && post.set_up && post.on).map(|m| self.states(m)).unwrap_or_default();
        let lines: Vec<Value> = mine.iter().map(|l| obj(vec![("line", s(&line_word(l))), ("role", s(&line_role(&words, m.as_ref(), l))), ("unread", Value::Int(unread_on(&book, l))), ("readThrough", Value::Int(book.read_of(l)))])).collect();
        let mut members: Vec<Value> = Vec::new();
        let mut seen: Vec<String> = vec![self.me.to_ascii_lowercase()];
        let me_state = if !post.set_up { "none" } else if !post.on || book.closed { "closed" } else { "ok" };
        members.push(obj(vec![("address", s(self.me)), ("me", Value::Bool(true)), ("role", s(SEAT_WORD)), ("state", s(me_state))]));
        if let Some(m) = &m {
            for x in m.parties.iter().chain(m.judges.iter()) {
                if seen.contains(&x.address) {
                    continue;
                }
                seen.push(x.address.clone());
                let state = if book.member_closed(&x.address) { "closed".to_string() } else { states.iter().find(|(a, _)| *a == x.address).map(|(_, st)| st.clone()).unwrap_or_else(|| "unknown".into()) };
                members.push(obj(vec![("address", s(&x.address)), ("me", Value::Bool(false)), ("role", s(&role_of(&words, Some(m), &x.address))), ("state", s(&state))]));
            }
        }
        let mut out = vec![
            ("ok", Value::Bool(true)),
            ("setUp", Value::Bool(post.set_up)),
            ("on", Value::Bool(post.on)),
            ("receiving", Value::Bool(!book.closed)),
            ("muted", Value::Bool(book.mute)),
            ("unread", Value::Int(mine.iter().map(|l| unread_on(&book, l)).sum())),
            ("lines", Value::Arr(lines)),
            ("members", Value::Arr(members)),
            ("membersSaid", said.map_or(Value::Null, |x| s(&x.0))),
            (K_IN_CASE, m.as_ref().map_or(Value::Null, |m| Value::Bool(m.parties.iter().chain(m.judges.iter()).any(|x| x.address.eq_ignore_ascii_case(self.me))))),
        ];
        out.extend(case_members(&c.case));
        out.extend(self.tail());
        Ok(obj(out))
    }

    pub fn line(&self, c: &CaseRef, word: &str) -> Result<Line, Said> {
        match self.members(c) {
            Ok(m) => post::line_of(word, &m, self.me),
            Err(_) if word == LINE_ALL || word == "group" => Ok(Line::Group),
            Err(e) => Err(e),
        }
    }

    pub fn list(&self, c: &CaseRef, line_word_given: &str, after: u64, count: usize, only_unread: bool, one: Option<&str>) -> Result<Value, Said> {
        let book = self.book(c)?;
        let m = self.members(c);
        let said = m.as_ref().err().map(|e| e.0.clone());
        let m = m.ok();
        let line = match &m {
            Some(m) => post::line_of(line_word_given, m, self.me)?,
            None if line_word_given == LINE_ALL || line_word_given == "group" => Line::Group,
            None => Line::of(&line_word_given.to_ascii_lowercase()).ok_or_else(|| no(post::E_ARGS, line_word_given))?,
        };
        if let Some(i) = one
            && !book.entries.iter().any(|e| e.letter.id_hex() == i)
        {
            return Err(no(post::E_NO_MESSAGE, i));
        }
        let sh = Shown { data: self.data, me: self.me, book: &book, members: m.as_ref(), words: RoleWords::of(self.data, self.me, &c.case) };
        let picked: Vec<Value> = book.entries.iter().filter(|e| e.line == line && e.seq > after && one.is_none_or(|i| e.letter.id_hex() == i)).filter(|e| !only_unread || (!e.mine && e.seq > book.read_of(&e.line))).filter_map(|e| sh.message(e)).collect();
        let more = picked.len() > count;
        let picked: Vec<Value> = picked.into_iter().take(count).collect();
        let cursor = picked.iter().filter_map(|v| v.get("seq").and_then(Value::as_int)).max().unwrap_or(after);
        let mut out = vec![("ok", Value::Bool(true)), ("line", s(&line_word(&line))), ("cursor", Value::Int(cursor)), ("more", Value::Bool(more)), ("messages", Value::Arr(picked))];
        if let Some(said) = said {
            out.push(("membersSaid", s(&said)));
        }
        out.extend(case_members(&c.case));
        out.extend(self.tail());
        Ok(obj(out))
    }

    pub fn conversations(&self) -> Result<Vec<(u64, Value, u64, bool)>, Said> {
        let books = post::books(&self.home(), self.me)?;
        let mut rows: Vec<(u64, Value, u64, bool)> = Vec::new();
        for b in &books {
            let Some(c) = &b.case else { continue };
            let mut lines: Vec<Line> = b.entries.iter().map(|e| e.line.clone()).collect();
            lines.sort();
            lines.dedup();
            for l in &lines {
                let real = |e: &&Stored| e.line == *l && letter::read(&e.letter).is_some_and(|x| x.kind != Type::Receipt);
                let Some(newest) = b.entries.iter().rev().find(real) else { continue };
                let last = b.entries.iter().rev().find(|e| e.line == *l && letter::read(&e.letter).is_some_and(|x| matches!(x.kind, Type::Note | Type::File | Type::Evidence))).unwrap_or(newest);
                let lk = letter::read(&last.letter);
                let kind = match lk.as_ref().map(|x| x.kind) {
                    Some(Type::File) => "file",
                    Some(Type::Evidence) => "evidence",
                    Some(Type::Note) => "text",
                    _ => "system",
                };
                let name = lk.and_then(|x| x.blobs.first().map(|b| b.name.clone())).unwrap_or_default();
                let unread = unread_on(b, l);
                let mut said = vec![("seq", Value::Int(last.seq)), ("from", s(&last.from)), ("me", Value::Bool(last.mine)), ("kind", s(kind)), ("text", s(&last.letter.content)), ("name", s(&name)), ("at", Value::Int(last.letter.created_at)), ("gotAt", Value::Int(last.got_at))];
                if let Some(x) = hidden_of(b, last, None) {
                    said.push((K_HIDDEN, hidden_face(&x)));
                }
                let mut row = vec![
                    ("line", s(&line_word(l))),
                    ("unread", Value::Int(unread)),
                    ("muted", Value::Bool(b.mute)),
                    ("last", obj(said)),
                ];
                row.extend(case_members(c));
                rows.push((newest.got_at, obj(row), unread, b.mute));
            }
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(rows)
    }

    pub fn inbox(&self) -> Result<(u64, Value), Said> {
        let rows = self.conversations()?;
        let count = rows.iter().filter(|(_, _, u, m)| *u > 0 && !*m).count() as u64;
        let mut out = vec![("ok", Value::Bool(true)), ("count", Value::Int(count)), ("setUp", Value::Bool(settings(self.data).set_up)), ("conversations", Value::Arr(rows.into_iter().map(|(_, r, _, _)| r).collect()))];
        out.extend(self.tail());
        Ok((count, obj(out)))
    }

    pub fn status(&self, check: bool) -> Result<Value, Said> {
        let post = settings(self.data);
        let home = self.home();
        let comm = galeed_casepost::book::Me::of(&home, self.me).ok();
        let key = comm.as_ref().map(|m| hexs::lower(&m.key));
        let checked = |url: &str, relay: bool| -> Value {
            let state = if !check {
                "unknown".to_string()
            } else if relay {
                match galeed_casepost::relay::Relay::open(url) {
                    Ok(r) => {
                        r.close();
                        "ok".to_string()
                    }
                    Err(_) => "unreachable".to_string(),
                }
            } else {
                comm.as_ref().map_or("unreachable", |m| galeed_casepost::blossom::probe(url, &m.comm, self.now).word()).to_string()
            };
            obj(vec![("state", s(&state)), ("url", s(url))])
        };
        let mine = post::mine_of(&home, self.me);
        let published = mine.published.iter().map(|(_, t)| *t).max();
        let set_up_at = if mine.since > 0 { Some(mine.since) } else { mine.published.iter().map(|(_, t)| *t).min() };
        let mut out = vec![
            ("ok", Value::Bool(true)),
            ("address", s(self.me)),
            ("key", key.map_or(Value::Null, Value::Str)),
            ("setUp", Value::Bool(post.set_up)),
            ("on", Value::Bool(post.on)),
            ("inbox", Value::Arr(post.inbox.iter().map(|u| checked(u, true)).collect())),
            ("files", Value::Arr(post.files.iter().map(|u| checked(u, false)).collect())),
            ("publishedAt", opt_n(published)),
            ("setUpAt", opt_n(set_up_at)),
        ];
        out.extend(self.tail());
        Ok(obj(out))
    }
}

fn rows_of(o: &Out) -> Value {
    Value::Arr(o.to.iter().map(|d| obj(vec![("address", s(&d.address)), ("role", s(&d.seat)), ("state", s(&d.state)), ("why", d.why.clone().map_or(Value::Null, Value::Str))])).collect())
}

pub fn out_of(o: &Out) -> Value {
    obj(vec![("ok", Value::Bool(true)), ("id", s(&o.id)), ("seq", Value::Int(o.seq)), ("to", rows_of(o))])
}

pub struct Put {
    out: Vec<(&'static str, Value)>,
    published: Vec<(String, Option<Said>)>,
}

impl Put {
    pub fn untaken(&self) -> Option<Said> {
        let whys: Vec<(&String, &Said)> = self.published.iter().map(|(u, why)| why.as_ref().map(|w| (u, w))).collect::<Option<_>>()?;
        let (_, (name, _)) = whys.first()?;
        let each: Vec<String> = whys.iter().map(|(u, (_, d))| if d.starts_with(u.as_str()) { d.clone() } else { format!("{u}: {d}") }).collect();
        Some(no(name, each.join("; ")))
    }

    pub fn members(&self) -> Vec<(&'static str, Value)> {
        let why = |w: &Said| obj(vec![("token", s(&w.0)), ("detail", s(&w.1))]);
        let rows = self.published.iter().map(|(u, w)| obj(vec![("url", s(u)), ("ok", Value::Bool(w.is_none())), ("why", w.as_ref().map_or(Value::Null, why))])).collect();
        self.out.iter().cloned().chain([("published", Value::Arr(rows))]).collect()
    }

    pub fn told(self) -> Result<Value, Said> {
        match self.untaken() {
            Some(said) => Err(said),
            None => Ok(obj([vec![("ok", Value::Bool(true))], self.members()].concat())),
        }
    }
}

fn announced(data: &Path, now: u64, p: &Post, out: Vec<(&'static str, Value)>) -> Result<Put, Said> {
    let published = p.set().map(|set| post::publish_every(&laid(data, now), &set, true)).unwrap_or_default();
    let put = Put { out, published };
    let unsent = put.untaken().is_some();
    if unsent != p.unsent {
        write_settings(data, |p| {
            p.unsent = unsent;
            Ok(())
        })?;
    }
    Ok(put)
}

pub fn announce_unsent(data: &Path, now: u64) {
    if let Some(p) = kept(data).filter(|p| p.unsent) {
        let _ = announced(data, now, &p, Vec::new());
    }
}

pub fn switch(data: &Path, now: u64, on: bool) -> Result<Put, Said> {
    let p = write_settings(data, |p| {
        p.set_up = true;
        p.on = on;
        if p.inbox.is_empty() {
            p.inbox = stations().inbox;
        }
        Ok(())
    })?;
    let put = announced(data, now, &p, vec![("on", Value::Bool(p.on)), ("setUp", Value::Bool(p.set_up))]);
    if on {
        back();
    }
    put
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    Inbox,
    Files,
}

pub fn station(data: &Path, now: u64, which: Station, url: &str, add: bool) -> Result<Put, Said> {
    let p = write_settings(data, |p| {
        let unsent = p.unsent;
        let list = match which {
            Station::Inbox => &mut p.inbox,
            Station::Files => &mut p.files,
        };
        let again = |e: &Said| unsent && e.0 == if add { post::E_STATION_HAVE } else { post::E_STATION_NOT_IN };
        match post::station(list, url, add, which == Station::Inbox) {
            Err(e) if again(&e) => Ok(()),
            got => got,
        }
    })?;
    let list = |l: &[String]| Value::Arr(l.iter().map(|u| s(u)).collect());
    let out = vec![("setUp", Value::Bool(p.set_up)), ("inbox", list(&p.inbox)), ("files", list(&p.files))];
    announced(data, now, &p, out)
}

pub fn land_file(dir: &Path, name: &str, plain: &[u8]) -> Result<PathBuf, Said> {
    let clean = galeed_casepost::file::clean_name(name).ok_or_else(|| no(galeed_casepost::refuse::FILE_NAME, name))?;
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((st, e)) if !st.is_empty() => (st.to_string(), format!(".{e}")),
        _ => (clean.clone(), String::new()),
    };
    for n in 1..=50 {
        let candidate = if n == 1 { dir.join(&clean) } else { dir.join(format!("{stem} ({n}){ext}")) };
        return match crate::received::place(&candidate, plain) {
            Ok(()) => Ok(candidate),
            Err(crate::received::Unplaced::Exists) => continue,
            Err(crate::received::Unplaced::Unwritten(e)) => Err(no(crate::exhibits::E_UNSAVED, e)),
            Err(crate::received::Unplaced::Unmarked(e)) => Err(no(crate::received::E_UNMARKED, e)),
        };
    }
    Err(no(galeed_casepost::refuse::FILE_NAME, format!("fifty files named like {clean} are already in {}", dir.display())))
}

pub fn fetch(data: &Path, now: u64, me: &str, c: &CaseRef, id: &str, dir: &Path) -> Result<Value, Said> {
    let h = laid(data, now);
    let (e, f) = post::fetch_file(&h, me, c, id)?;
    let at = land_file(dir, &f.blob.name, &f.plain)?;
    let shown = at.display().to_string();
    let receipt = post::fetched(&h, me, c, &e, &f, &shown)?;
    Ok(obj(vec![("ok", Value::Bool(true)), ("file", s(&shown)), ("bytes", Value::Int(f.plain.len() as u64)), ("sha256", s(&hexs::prefixed(&galeed_casepost::file::sha256(&f.plain)))), ("receipt", s(&receipt))]))
}

pub(crate) fn card_first(h: &Home, me: &str) {
    if let Some(set) = kept(&h.data).and_then(|p| p.set()).filter(|set| !(listening(&h.data) && post::told_anywhere(h, me, set))) {
        let _ = post::publish(h, me, &set, false);
    }
}

fn cards_kept_out(h: &Home) {
    let Some(set) = kept(&h.data).and_then(|p| p.set()).filter(|s| s.on) else { return };
    for (owner, _) in h.locals() {
        if galeed_casepost::halt::on() {
            return;
        }
        let _ = post::publish(h, &owner, &set, false);
    }
}

pub fn listening(data: &Path) -> bool {
    STATIONS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(d, _)| d == data)
}

pub type Judged = Result<Value, (Said, Value)>;

fn kept_out(h: &dyn Host, me: &str, c: &CaseRef, e: Said) -> Said {
    let turned_away = matches!(e.0.as_str(), post::E_ARGS | galeed_casepost::refuse::NOT_MEMBER);
    if turned_away && matches!(post::stands(h, me, c.case.chain, 0), post::Stand::HandedOver(_)) {
        return no(post::E_NOT_CURRENT, format!("{me} is no longer this seat's key on chain {}; the message was not sent", c.case.chain));
    }
    e
}

fn bare(s: Said) -> (Said, Value) {
    (s, Value::Null)
}

pub fn send(data: &Path, now: u64, me: &str, c: &CaseRef, line: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Result<Value, Said> {
    send_judged(data, now, me, c, line, text, file).map_err(|(s, _)| s)
}

pub fn send_judged(data: &Path, now: u64, me: &str, c: &CaseRef, line: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Judged {
    let h = laid(data, now);
    card_first(&h, me);
    let entered = post::enter(&h, me, c, post::Entry::note(line, text, file)).map_err(|e| bare(kept_out(&h, me, c, e)))?;
    let sent = post::deliver(&h, me, c, &entered.id, &Threads).map_err(bare)?;
    RoleWords::of(data, me, &c.case).judged(judged(sent, &Aim::All))
}

pub fn resend(data: &Path, now: u64, me: &str, c: &CaseRef, id: &str) -> Result<Value, Said> {
    resend_judged(data, now, me, c, id).map_err(|(s, _)| s)
}

pub fn resend_judged(data: &Path, now: u64, me: &str, c: &CaseRef, id: &str) -> Judged {
    let h = laid(data, now);
    card_first(&h, me);
    let aim = aim_of(&h, me, c, id);
    let sent = post::resend(&h, me, c, id, None, &Threads).map_err(bare)?;
    RoleWords::of(data, me, &c.case).judged(judged(sent, &aim))
}

pub enum Aim {
    All,
    Rows(Vec<post::Delivery>),
}

pub(crate) fn aim_of(h: &dyn Host, me: &str, c: &CaseRef, id: &str) -> Aim {
    let Ok(b) = post::book_of(h, me, c) else { return Aim::All };
    let rows = b.deliveries(id);
    if rows.is_empty() {
        return Aim::All;
    }
    Aim::Rows(rows.into_iter().filter(|d| !d.done()).collect())
}

fn aimed(o: &post::Out, aim: &Aim) -> post::Out {
    let to = match aim {
        Aim::All => o.to.clone(),
        Aim::Rows(rows) => o.to.iter().filter(|d| rows.iter().any(|r| d.same_seat(r) && d.seat == r.seat)).cloned().collect(),
    };
    post::Out { id: o.id.clone(), seq: o.seq, to }
}

fn unsent_of(o: &post::Out) -> Option<(usize, usize)> {
    let failed = o.to.iter().filter(|d| d.state == post::FAILED).count();
    let tried = o.to.iter().filter(|d| ![post::NONE, post::OFF, post::CLOSED].contains(&d.state.as_str())).count();
    (failed > 0).then_some((failed, tried))
}

fn undone(_whole: &post::Out, this_time: &post::Out) -> Option<(usize, usize)> {
    unsent_of(this_time)
}


pub const K_IN_CASE: &str = "inCase";

fn no_longer_in(o: &post::Out) -> bool {
    let mut failed = o.to.iter().filter(|d| d.state == post::FAILED).peekable();
    failed.peek().is_some() && failed.all(|d| d.why.as_deref() == Some(post::NOT_MEMBER)) && !o.reached()
}

pub fn unsent(sent: &post::Sent) -> bool {
    match sent {
        post::Sent::Done(o) => !o.to.is_empty() && !o.reached() && o.to.iter().any(|d| d.state == post::FAILED),
        post::Sent::Pending(_) => false,
    }
}

pub fn answer_of(sent: post::Sent, aim: &Aim) -> Result<Value, Said> {
    judged(sent, aim).map_err(|(s, _)| s)
}

pub fn judged(sent: post::Sent, aim: &Aim) -> Judged {
    let (this_time, done) = match &sent {
        post::Sent::Done(o) => (aimed(o, aim), true),
        post::Sent::Pending(o) => (aimed(o, aim), false),
    };
    let whole = sent.out();
    let rows = out_of(&whole);
    if this_time.handed_over() {
        return Err((no(post::E_NOT_CURRENT, format!("message {} was signed by a key that is no longer this seat's key; it was not sent", this_time.id)), rows));
    }
    if done && no_longer_in(&this_time) {
        return Err((no(galeed_casepost::refuse::NOT_MEMBER, format!("this seat is no longer in the case; message {} was sent to no one and cannot be resent", this_time.id)), rows));
    }
    if let (true, Some((failed, tried))) = (done, undone(&whole, &this_time)) {
        return Err((no(post::E_UNSENT, format!("no relay took message {} for {failed} of the {tried} it was sent to this time; it is kept and can be resent", this_time.id)), rows));
    }
    Ok(rows)
}

pub const WHY_DIRECTORY_DOWN: &str = "directoryDown";

fn station_named(l: post::Landing) -> post::Landing {
    match l {
        post::Landing::Row { id, mut row, card: None } if row.state == post::FAILED && row.why.as_deref() == Some(galeed_casepost::outbox::WHY_RELAY_DOWN) => {
            row.why = Some(WHY_DIRECTORY_DOWN.to_string());
            post::Landing::Row { id, row, card: None }
        }
        l => l,
    }
}

fn with_stations_named<T>(h: &Home, send: impl FnOnce() -> T) -> T {
    let since = stamp();
    let got = send();
    name_the_directory(h, since);
    got
}

fn name_the_directory(h: &Home, since: u64) {
    let sent = std::mem::take(&mut *h.out.lock().unwrap_or_else(|p| p.into_inner()));
    for (owner, name, id) in sent {
        let _turn = post::guard();
        let Ok(Some(mut b)) = post::load(h, &owner, &name) else { continue };
        let mine = post::mine_of(h, &owner);
        let answered = |a: &str| mine.card(a, stamp()).is_some_and(|c| c.at >= since);
        let mut rows = b.deliveries(&id);
        let mut named = false;
        for d in rows.iter_mut().filter(|d| d.state == post::FAILED && d.why.as_deref() == Some(galeed_casepost::outbox::WHY_RELAY_DOWN) && !answered(&d.address)) {
            d.why = Some(WHY_DIRECTORY_DOWN.to_string());
            named = true;
        }
        if named {
            b.set_deliveries(&id, rows);
            let _ = b.save(h);
        }
    }
}

pub struct Threads;

impl galeed_casepost::host::Fan for Threads {
    fn all(&self, jobs: Vec<galeed_casepost::host::Job>, each: &mut dyn FnMut(post::Landing)) {
        let (tx, rx) = std::sync::mpsc::channel::<post::Landing>();
        let mut n = 0;
        for j in jobs {
            let tx = tx.clone();
            let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(j)));
            let mine = slot.clone();
            let started = crate::task::start_named("post-send", move || {
                if let Some(j) = mine.lock().ok().and_then(|mut g| g.take()) {
                    let _ = tx.send(j());
                }
            });
            if started.is_ok() {
                n += 1;
            } else if let Some(j) = slot.lock().ok().and_then(|mut g| g.take()) {
                each(station_named(j()));
            }
        }
        drop(tx);
        for _ in 0..n {
            match rx.recv() {
                Ok(l) => each(station_named(l)),
                Err(_) => break,
            }
        }
    }
}

pub const LIVE_RETRY_FIRST: std::time::Duration = std::time::Duration::from_secs(1);
pub const LIVE_RETRY_MOST: std::time::Duration = std::time::Duration::from_secs(60);
const LIVE_SLICE: std::time::Duration = std::time::Duration::from_millis(250);

static STATIONS: std::sync::Mutex<Vec<(PathBuf, String)>> = std::sync::Mutex::new(Vec::new());

fn keys_here(h: &Home) -> Vec<[u8; 32]> {
    let formers = former_boxes(&h.data).into_iter().map(|(_, k)| k);
    let mut v: Vec<[u8; 32]> = h.locals().into_iter().map(|(o, _)| o).chain(formers).filter_map(|o| galeed_casepost::book::Me::of(h, &o).ok().map(|m| m.comm)).collect();
    v.sort();
    v.dedup();
    v
}

fn since_here(data: &Path, url: &str) -> u64 {
    receiving_homes(data, crate::deskcore::now()).iter().flat_map(|h| h.locals().into_iter().map(|(o, _)| post::since(h, &o, url)).collect::<Vec<_>>()).min().unwrap_or(0)
}

fn rest(d: std::time::Duration) {
    let mut waited = std::time::Duration::ZERO;
    while waited < d && !galeed_casepost::halt::on() {
        std::thread::sleep(LIVE_SLICE);
        waited += LIVE_SLICE;
    }
}

pub fn live_start(data: &Path) {
    let Some(set) = kept(data).and_then(|p| p.set()).filter(|s| s.on) else { return };
    for url in galeed_casepost::book::targets(&post::directory(), &set.inbox) {
        {
            let mut on = STATIONS.lock().unwrap_or_else(|e| e.into_inner());
            if on.iter().any(|(d, u)| d == data && *u == url) {
                continue;
            }
            on.push((data.to_path_buf(), url.clone()));
        }
        let data = data.to_path_buf();
        let _ = crate::task::start_named("post-live", move || live_station(&data, &url));
    }
}

fn live_station(data: &Path, url: &str) {
    let mut retry = LIVE_RETRY_FIRST;
    while !galeed_casepost::halt::on() {
        let h = laid(data, crate::deskcore::now());
        let comms = keys_here(&h);
        if comms.is_empty() {
            rest(retry);
            continue;
        }
        let since = since_here(data, url);
        let Ok(mut live) = galeed_casepost::relay::Live::open(url, post::live_filter(&comms, since), comms.clone(), h.now) else {
            rest(retry);
            retry = (retry * 2).min(LIVE_RETRY_MOST);
            continue;
        };
        retry = LIVE_RETRY_FIRST;
        loop {
            if galeed_casepost::halt::on() {
                live.close();
                break;
            }
            match live.take(LIVE_SLICE) {
                Ok(heard) => {
                    let mut wraps = Vec::new();
                    for x in heard {
                        match x {
                            galeed_casepost::relay::Heard::Wrap(e) => wraps.push(e),
                            galeed_casepost::relay::Heard::CaughtUp => caught_up(data, url),
                        }
                    }
                    if !wraps.is_empty() && take_pushed(data, wraps).is_ok_and(|n| n > 0) {
                        PULLED_AT.store(crate::deskcore::now(), Ordering::SeqCst);
                        note_pushed();
                    }
                }
                Err(_) => break,
            }
        }
        rest(retry);
    }
    STATIONS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(d, u)| !(d == data && u == url));
}

pub fn mark_read(data: &Path, now: u64, me: &str, c: &CaseRef, line: &Line, through: Option<u64>) -> Result<Value, Said> {
    let b = post::mark_read(&laid(data, now), me, c, line, through)?;
    let mut out = vec![("ok", Value::Bool(true)), ("line", s(&line_word(line))), ("through", Value::Int(b.read_of(line))), ("unread", Value::Int(unread_on(&b, line)))];
    out.extend(case_members(&c.case));
    Ok(obj(out))
}

pub fn mute(data: &Path, now: u64, me: &str, c: &CaseRef, on: bool) -> Result<Value, Said> {
    let b = post::mute(&laid(data, now), me, c, on)?;
    let mut out = vec![("ok", Value::Bool(true)), ("muted", Value::Bool(b.mute))];
    out.extend(case_members(&c.case));
    Ok(obj(out))
}

pub const NOTICE_UNSENT: &str = "receiving is changed; the notice to the members was not delivered; send it again with judge-message-resend --message and the notice's id";

pub fn receiving(data: &Path, now: u64, me: &str, c: &CaseRef, on: bool) -> Result<Value, Said> {
    let h = laid(data, now);
    card_first(&h, me);
    let mut sw = with_stations_named(&h, || post::receiving(&h, me, c, on))?;
    if let (post::Sent::Done(o), Ok(b)) = (&mut sw.told, post::book_of(&h, me, c)) {
        o.to = b.told(&o.id);
    }
    let mut out = switched(sw);
    out.extend(case_members(&c.case));
    Ok(RoleWords::of(data, me, &c.case).sent(obj(out)))
}

pub fn switched(sw: post::Switched) -> Vec<(&'static str, Value)> {
    let told = !unsent(&sw.told);
    let notice = sw.told.out();
    let mut out = vec![("ok", Value::Bool(true)), ("receiving", Value::Bool(!sw.book.closed)), ("told", Value::Bool(told)), ("notice", obj(vec![("id", s(&notice.id)), ("seq", Value::Int(notice.seq)), ("to", rows_of(&notice))]))];
    if !told {
        out.push(("noticeSaid", s(NOTICE_UNSENT)));
    }
    out
}


pub fn notes(data: &Path, me: &str, now: u64) -> Vec<crate::notify::Note> {
    let a = Ask { data, me, now, pulled: None };
    let Ok(rows) = a.conversations() else { return Vec::new() };
    let set = settings(data);
    if !set.set_up || !set.on {
        return Vec::new();
    }
    rows.into_iter()
        .filter(|(_, _, unread, muted)| *unread > 0 && !*muted)
        .filter_map(|(_, r, _, _)| {
            let last = r.get("last")?;
            let (chain, venue, case, line) = (r.get("chain")?.as_int()?, r.get("contract")?.as_str()?, r.get("case")?.as_str()?, r.get("line")?.as_str()?);
            let seq = last.get("seq")?.as_int()?;
            let words = match last.get("kind")?.as_str()? {
                "file" => last.get("name")?.as_str()?.to_string(),
                _ => hidden_said(last).or_else(|| last.get("text")?.as_str())?.to_string(),
            };
            Some(crate::notify::message_note(chain, venue, case, line, seq, &words))
        })
        .collect()
}

#[cfg(test)]
fn bare_home(d: &Path, now: u64) -> Home {
    Home { data: d.to_path_buf(), now, receives: Receives::Nothing, out: Default::default() }
}

#[cfg(test)]
mod case_wait_tests {
    use super::*;

    #[test]
    fn a_letter_stopped_before_any_relay_was_known_was_stopped_at_the_directory() {
        use galeed_casepost::host::Fan;
        let row = |state: &str, why: Option<&str>| post::Delivery { address: "0xb1".into(), seat: "buyer".into(), state: state.into(), why: why.map(str::to_string), stands_for: String::new() };
        let card = || post::Card { address: "0xb1".into(), key: [0; 32], inbox: Vec::new(), files: Vec::new(), at: 0 };
        let down = galeed_casepost::outbox::WHY_RELAY_DOWN;
        for (state, why, known, want) in [(post::FAILED, Some(down), false, Some(WHY_DIRECTORY_DOWN)), (post::FAILED, Some(down), true, Some(down)), (post::FAILED, Some("filesDown"), false, Some("filesDown")), ("none", None, false, None)] {
            let l = post::Landing::Row { id: "m".into(), row: row(state, why), card: known.then(card) };
            let mut got = Vec::new();
            Threads.all(vec![Box::new(move || l)], &mut |l| if let post::Landing::Row { row, .. } = l { got.push(row.why) });
            assert_eq!(got, [want.map(str::to_string)], "{state} {why:?} {known}");
        }
    }

    #[test]
    fn whatever_sent_it_a_notice_that_reached_no_directory_says_the_directory_was_down() {
        let (turn, d) = crate::desk_port::bench::empty();
        crate::desk_port::bench::no_station(&turn);
        let h = laid(&d, 9);
        let (me, down) = ("0x00000000000000000000000000000000000000d1", galeed_casepost::outbox::WHY_RELAY_DOWN);
        let c = case_ref(1, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case");
        let row = |a: &str, state: &str, why: Option<&str>| post::Delivery { address: a.into(), seat: "buyer".into(), state: state.into(), why: why.map(str::to_string), stands_for: String::new() };
        let card = |a: &str| post::Card { address: a.into(), key: [3; 32], inbox: Vec::new(), files: Vec::new(), at: stamp() };
        let keep = |a: &str| {
            let mut m = post::mine_of(&h, me);
            m.keep_card(card(a));
            post::save_mine(&h, me, &m).expect("kept");
        };
        let (none, found, before) = ("0x00000000000000000000000000000000000000b1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000b3");
        let mut b = post::fresh(me, &c);
        b.set_deliveries("earlier", vec![row(none, post::FAILED, Some(down))]);
        b.save(&h).expect("saved");
        keep(before);
        with_stations_named(&h, || {
            b.queued.push("notice".into());
            b.set_deliveries("notice", [none, found, before].map(|a| row(a, post::SENDING, None)).to_vec());
            b.save(&h).expect("saved");
            keep(found);
            b.queued.clear();
            b.set_deliveries("notice", [none, found, before].map(|a| row(a, post::FAILED, Some(down))).to_vec());
            b.save(&h).expect("saved");
        });
        let b = post::book_of(&h, me, &c).expect("the book");
        let whys = |id: &str| b.deliveries(id).into_iter().filter_map(|r| r.why).collect::<Vec<_>>();
        assert_eq!(whys("notice"), [WHY_DIRECTORY_DOWN, down, WHY_DIRECTORY_DOWN], "victim: a judge sent to look at the buyer's relay while the directory is down; a relay the directory did give is still the relay");
        assert_eq!(whys("earlier"), [down], "one sent before this is left as it was said then");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_case_the_judges_node_does_not_show_yet_waits_a_day_before_its_letters_are_let_go() {
        let key = "1:0xv:0xcase-not-yet";
        assert_eq!(not_seen_yet(key, 1_000).0, post::E_CHAIN_UNREAD, "victim: a judge whose node is a block behind, losing the party's first letter for good");
        assert_eq!(not_seen_yet(key, 1_000 + CASE_WAIT_SECS - 1).0, post::E_CHAIN_UNREAD, "still waiting inside the day");
        assert_eq!(not_seen_yet(key, 1_000 + CASE_WAIT_SECS).0, E_NO_CASE, "a case that never shows is let go after the day");
        assert!(unseated("0x0000000000000000000000000000000000000000") && !unseated("0x00000000000000000000000000000000000000a1"));
    }
}

#[cfg(test)]
pub(crate) mod sent_tests {
    use super::*;

    pub(crate) fn row(state: &str) -> post::Delivery {
        post::Delivery { address: format!("0x{}", "22".repeat(20)), seat: "party".into(), state: state.into(), why: None, stands_for: String::new() }
    }

    pub(crate) fn out(states: &[&str]) -> Out {
        Out { id: "ab".repeat(32), seq: 3, to: states.iter().map(|x| row(x)).collect() }
    }

    #[test]
    fn a_letter_no_relay_took_is_refused_unsent_and_kept_whatever_road_it_came_by() {
        let refused = answer_of(post::Sent::Done(out(&[post::FAILED, post::FAILED])), &Aim::All);
        assert_eq!(refused.as_ref().err().map(|e| e.0.as_str()), Some(post::E_UNSENT), "victim: a judge told the message went while no relay took it");
        assert!(refused.err().is_some_and(|e| e.1.contains("kept")), "the refusal says the letter is kept");
        assert_eq!(answer_of(post::Sent::Done(out(&[post::FAILED, post::OFF])), &Aim::All).err().map(|e| e.0), Some(post::E_UNSENT.to_string()), "one failed and one off: none delivered, a relay did not take it");
        let part = answer_of(post::Sent::Done(out(&[post::FAILED, post::DELIVERED])), &Aim::All);
        assert_eq!(part.as_ref().err().map(|e| e.0.as_str()), Some(post::E_UNSENT), "one delivered and one no relay took: not all sent, refused");
        assert!(part.err().is_some_and(|e| e.1.contains("1 of the 2")), "the refusal says how many of those sent to took nothing");
        for (states, form) in [(&[post::DELIVERED, post::OFF][..], "one delivered, one does not receive"), (&[post::OFF, post::CLOSED, post::NONE][..], "none can receive, no relay refused"), (&[][..], "nobody to send to")] {
            let v = answer_of(post::Sent::Done(out(states)), &Aim::All).unwrap_or_else(|e| panic!("{form}: {e:?}"));
            assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{form}");
        }
        let pending = answer_of(post::Sent::Pending(out(&[post::FAILED])), &Aim::All).expect("a letter still being sent waits for resume");
        assert_eq!(pending.get("ok"), Some(&Value::Bool(true)));
    }

    #[test]
    fn a_switch_whose_notice_no_relay_took_is_answered_as_switched_and_says_the_notice_did_not_go() {
        let closed = post::Book { closed: true, ..post::Book::default() };
        let v = obj(switched(post::Switched { book: closed.clone(), told: post::Sent::Done(out(&[post::FAILED, post::FAILED])) }));
        assert_eq!((v.get("ok"), v.get("receiving"), v.get("told")), (Some(&Value::Bool(true)), Some(&Value::Bool(false)), Some(&Value::Bool(false))), "victim: a judge told receiving was not changed while it was, or told the members know while none was told: {v:?}");
        assert!(v.get("noticeSaid").and_then(Value::as_str).is_some_and(|w| w.contains("receiving is changed") && w.contains("judge-message-resend")), "{v:?}");
        assert_eq!(v.get("notice").and_then(|n| n.get("id")).and_then(Value::as_str), Some("ab".repeat(32).as_str()), "the notice's id to resend it");
        let v = obj(switched(post::Switched { book: closed, told: post::Sent::Done(out(&[post::DELIVERED, post::FAILED])) }));
        assert_eq!((v.get("told"), v.get("noticeSaid")), (Some(&Value::Bool(true)), None), "one member told: told");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_messaging_key_and_the_binding_signature_are_those_the_other_house_derives_from_the_same_identity() {
        let s = crate::key::Secret::take([0x11; 32]).expect("a key of the curve");
        let comm = crate::sign::casepost_key(&s).expect("derived");
        assert_eq!(hexs::lower(&comm), "110f1df9bb85b74cebc6b2a3d34259192beb444f7f2c9793ef35aefa46cf44bc", "victim: one identity used in both products, given two messaging keys and two bindings the readers judge a conflict");
        let key = galeed_casepost::event::xonly(&comm).expect("xonly");
        assert_eq!(hexs::lower(&key), "ce9328d61bb442077bef587338ee375ec4decbf754f65a51c2c0d31ded2521da");
        let address = "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a";
        let st = galeed_casepost::key::statement(address, &key);
        let sig = crate::sign::casepost_binding(&s, &st).expect("signed");
        assert_eq!(hexs::prefixed(&sig), "0x0d4af7002efa8d271694d4b8c9bb845648e5fa3ca0d8d5efe7d7ee1e9814f78a6c251882131d7a299a511ccbbc50435121d613308c0627bf233074db84a661f91b");
    }

    #[test]
    fn only_the_statement_the_host_makes_itself_is_signed() {
        let key = [7u8; 32];
        let a = "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a";
        assert!(bound(a, &key, &galeed_casepost::key::statement(a, &key)).is_ok());
        for other in ["Sign in to example.org", "", &galeed_casepost::key::statement("0x0000000000000000000000000000000000000001", &key), &galeed_casepost::key::statement(a, &[8u8; 32])] {
            assert_eq!(bound(a, &key, other).map_err(|e| e.0), Err(NOT_BINDING.to_string()), "victim: a judge whose identity key is made to sign another protocol's text: {other:?}");
        }
    }

    fn sealed(h: &Home, n: u64, k: &str) -> galeed_casepost::event::Event {
        let mut draft = letter::Draft::new(&case_ref(1, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case").case, &Line::Group, Type::Note);
        draft.content = format!("words {n}");
        let to = galeed_casepost::book::Me::of(h, k).expect("a messaging key").key;
        galeed_casepost::wrap::wrap(&draft.sign(&[7; 32], n).expect("signed"), &[], &to, h.now).expect("sealed")
    }

    fn letter(n: u64) -> galeed_casepost::event::Event {
        let mut id = [0u8; 32];
        id[..8].copy_from_slice(&n.to_be_bytes());
        galeed_casepost::event::Event { id, pubkey: [1; 32], created_at: 1_700_000_000 + n, kind: galeed_casepost::KIND_LETTER, tags: Vec::new(), content: format!("第 {n} 封"), sig: [0; 64] }
    }

    #[test]
    fn a_book_past_sixty_four_letters_still_reads_its_first_segment() {
        let d = std::env::temp_dir().join(format!("galeed-casepost-book-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        let h = bare_home(&d, 1);
        let me = "0x00000000000000000000000000000000000000d1";
        let c = case_ref(1, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case");
        for n in 0..70u64 {
            let mut b = post::book_of(&h, me, &c).expect("loads");
            b.push(Line::Group, letter(n), Vec::new(), "0x00000000000000000000000000000000000000b1", false, n, n);
            b.save(&h).expect("saves");
        }
        let b = post::book_of(&h, me, &c).expect("loads");
        assert_eq!(b.entries.len(), 70, "victim: a judge whose case passes sixty-four letters and then does not open (E_MSG_STORE)");
        assert_eq!(b.entries[0].letter.content, "第 0 封", "the first segment is the one written first, kept by every later put");
        assert_eq!(b.segs, 2);
        let names = h.names(me, Shelf::Post).expect("names");
        assert_eq!(names, vec![post::case_record(&c.case)], "only directories with a fields file are records");
        h.delete(me, Shelf::Post, &names[0]).expect("deleted");
        assert!(h.names(me, Shelf::Post).expect("names").is_empty());
        assert!(h.fields(me, Shelf::Post, "../x").is_err(), "a record name that climbs out is refused");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_key_taken_on_in_the_same_home_publishes_its_own_card_and_keeps_the_homes_marks() {
        let d = std::env::temp_dir().join(format!("galeed-casepost-rotate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let old = "0x00000000000000000000000000000000000000c1";
        let new = "0x00000000000000000000000000000000000000c2";
        let third = "0x00000000000000000000000000000000000000c3";
        std::fs::create_dir_all(galeed_store::places::identity_dir(&d, old).expect("the old key's place")).expect("dir");
        galeed_store::identity::keep_record(&d, old, &[new.to_string(), third.to_string()]).expect("the record names the keys taken on");
        crate::account::forget();
        assert_eq!((crate::account::root_of(&d, new), crate::account::root_of(&d, third)), (old.to_string(), old.to_string()), "one home: the keys taken on share the old key's place");
        let h = bare_home(&d, 1_700_000_000);
        let relay = "ws://127.0.0.1:9";
        let m = post::Mine { since: 1_699_000_000, marks: vec![(relay.into(), 1_699_500_000)], seen: vec!["ab".repeat(32)], ..post::Mine::default() };
        let mut m = m;
        m.told(old, relay, 1_699_999_000);
        post::save_mine(&h, old, &m).expect("the old key publishes");
        for k in [new, third] {
            let read = post::mine_of(&h, k);
            assert!(galeed_casepost::book::due(read.told_at(k, relay), h.now), "{k}: victim: a judge whose new key's card is held back as just published, its letters dropped by members who cannot tell the sender, theirs never reaching it");
            assert_eq!((read.since, read.marks.clone(), read.seen.clone()), (m.since, m.marks.clone(), m.seen.clone()), "{k}: the home's set-up time, read marks and seen letters stay with the home");
        }
        assert!(!galeed_casepost::book::due(post::mine_of(&h, old).told_at(old, relay), h.now), "the old key's own card stays not due");
        let mut n = post::mine_of(&h, new);
        n.told(new, relay, 1_699_999_500);
        post::save_mine(&h, new, &n).expect("the new key publishes");
        assert_eq!(post::mine_of(&h, old).told_at(old, relay), Some(1_699_999_000), "one key's publishing writes over no other key's");
        assert_eq!(post::mine_of(&h, new).told_at(new, relay), Some(1_699_999_500));
        assert!(post::mine_of(&h, third).told_at(third, relay).is_none(), "a third key in the home: still its own, not due");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_window_that_listens_sends_a_letter_without_waiting_to_put_its_card_out_again() {
        let (turn, d, me) = crate::desk_port::bench::vault(&[0x7a; 16], "judge");
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a station that answers nothing");
        l.set_nonblocking(true).expect("asked without waiting");
        let silent = format!("ws://{}", l.local_addr().expect("addr"));
        let stand = "ws://127.0.0.1:9".to_string();
        crate::desk_port::bench::stations(&turn, &stand, &silent, "http://127.0.0.1:9");
        write_settings(&d, |p| {
            (p.set_up, p.on, p.inbox) = (true, true, vec![silent.clone()]);
            Ok(())
        })
        .expect("receiving on");
        let h = laid(&d, 1_700_000_000);
        let mut m = post::mine_of(&h, &me);
        m.told(&me, &stand, h.now - 10);
        post::save_mine(&h, &me, &m).expect("told where one station stands");
        STATIONS.lock().unwrap().push((d.clone(), stand.clone()));
        card_first(&h, &me);
        assert!(l.accept().is_err(), "victim: a judge whose every letter waits on the one station that never took the card");
        STATIONS.lock().unwrap().retain(|(x, _)| *x != d);
        assert!(!(listening(&d) && post::told_anywhere(&h, &me, &h.set().expect("on"))), "a command, which listens to nothing, still puts it out first");
    }

    #[test]
    fn a_self_record_from_before_keeps_its_marks_and_publishes_once_more() {
        let d = std::env::temp_dir().join(format!("galeed-casepost-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let me = "0x00000000000000000000000000000000000000d2";
        let h = bare_home(&d, 1_700_000_000);
        let relay = "ws://127.0.0.1:9";
        let before = vec![("since".to_string(), "1699000000".to_string()), (format!("mark:{relay}"), "1699500000".to_string()), (format!("pub@{me}:{relay}"), "1699999000".to_string())];
        h.put(me, Shelf::Post, post::SELF_ID, &before, &[("seen".to_string(), galeed::json::canonical(&Value::Arr(vec![Value::Str("ab".repeat(32))])).expect("bytes"))]).expect("a record as written before");
        let read = post::mine_of(&h, me);
        assert_eq!((read.since, read.marks.clone(), read.seen.clone()), (1_699_000_000, vec![(relay.to_string(), 1_699_500_000)], vec!["ab".repeat(32)]), "victim: a judge whose old letters come in again and whose unread counts jump when the record changes form");
        assert!(read.told_at(me, relay).is_none(), "a time written the way before is not read: one more publishing, then its own");
        let mut m = read;
        m.told(me, relay, 1_700_000_000);
        post::save_mine(&h, me, &m).expect("published");
        assert_eq!(post::mine_of(&h, me).told_at(me, relay), Some(1_700_000_000), "written back under this key");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn after_a_key_taken_on_in_the_same_home_the_old_book_reads_and_the_old_key_is_named_former() {
        let d = std::env::temp_dir().join(format!("galeed-casepost-after-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let old = "0x00000000000000000000000000000000000000e1";
        let new = "0x00000000000000000000000000000000000000e2";
        let buyer = "0x00000000000000000000000000000000000000b1";
        std::fs::create_dir_all(galeed_store::places::identity_dir(&d, old).expect("the old key's place")).expect("dir");
        galeed_store::identity::keep_record(&d, old, &[new.to_string()]).expect("the record names the key taken on");
        crate::account::forget();
        let h = bare_home(&d, 1);
        let c = case_ref(1, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case");
        let mut b = post::book_of(&h, old, &c).expect("loads");
        b.push(Line::Group, letter(1), Vec::new(), buyer, false, 1, 1);
        b.push(Line::Group, letter(2), Vec::new(), old, true, 2, 2);
        b.save(&h).expect("saves");
        let b = post::book_of(&h, new, &c).expect("the new key opens the same case book");
        assert_eq!(b.entries.iter().map(|e| e.letter.content.clone()).collect::<Vec<_>>(), vec!["第 1 封".to_string(), "第 2 封".to_string()], "victim: a judge whose letters from before the change are gone from the case");
        let r = galeed_casepost::member::Reading { case: c.case.clone(), roles: "buyer,seller".into(), parties: vec![buyer.into(), "0x00000000000000000000000000000000000000b2".into()], seats: vec![galeed_casepost::member::SeatRead { judge: old.into(), state: galeed_casepost::member::SEATED, accepted: 1 }], current: vec![(old.into(), new.into())] };
        let m = r.members().expect("members");
        let shown = Shown { data: &d, me: new, book: &b, members: Some(&m), words: RoleWords::of(&d, new, &c.case) };
        let said = |a: &str| { let v = shown.who(a); (v.get("me").cloned(), v.get("former").cloned()) };
        assert_eq!(said(new), (Some(Value::Bool(true)), Some(Value::Bool(false))), "the key in office is me");
        assert_eq!(said(old), (Some(Value::Bool(false)), Some(Value::Bool(true))), "the old key's letters are the seat's former key, not another member");
        let moved = galeed_casepost::member::Reading { current: vec![(old.into(), new.into()), (buyer.into(), "0x00000000000000000000000000000000000000b9".into())], ..r.clone() }.members().expect("members");
        let shown = Shown { data: &d, me: new, book: &b, members: Some(&moved), words: RoleWords::said(&["serving", "paying"]) };
        let of = |a: &str| { let v = shown.who(a); (v.get("former").cloned(), v.get("role").and_then(Value::as_str).map(str::to_string)) };
        assert_eq!((of(buyer), of("0x00000000000000000000000000000000000000b9")), ((Some(Value::Bool(false)), Some("serving".into())), (Some(Value::Bool(false)), Some("serving".into()))), "victim: a judge shown a party's own words, written before he changed his key, as a former judge's");
        assert_eq!(of(old), (Some(Value::Bool(true)), Some(String::new())), "a judge who left the seat is still named so");
        assert!(lines_of(Some(&m), new).contains(&Line::Group) && lines_of(Some(&m), old).is_empty(), "the lines are the new key's; the old key holds none");
        let role = |w: &RoleWords, a: &str| (role_of(w, Some(&m), a), w.row(&post::role_word(&m, a)));
        let seller = "0x00000000000000000000000000000000000000b2";
        let both = |w: &str| (w.to_string(), w.to_string());
        let unread = RoleWords::of(&d, new, &c.case);
        assert_eq!((role(&unread, buyer), role(&unread, seller), role(&unread, new)), (both("buyer"), both("seller"), both(SEAT_WORD)), "a case whose roles were not read since: as its book has them");
        keep_roles(&d, old, &c.case, &["serving".to_string(), "paying".to_string()]);
        roles_read().retain(|(at, _, _), _| *at != d);
        let read = RoleWords::of(&d, new, &c.case);
        assert_eq!((role(&read, buyer), role(&read, seller), role(&read, new)), (both("serving"), both("paying"), both(SEAT_WORD)), "victim: a judge of a service contract who reads that a buyer wrote to it, when it has none");
        let sent = read.sent(obj(vec![("to", Value::Arr(vec![obj(vec![("role", s("seller")), ("why", s("seller"))])])), ("notice", obj(vec![("to", Value::Arr(vec![obj(vec![("role", s("buyer"))])]))]))]));
        assert_eq!(galeed::json::canonical_text(&sent), r#"{"notice":{"to":[{"role":"serving"}]},"to":[{"role":"paying","why":"seller"}]}"#);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_a_party_hid_is_one_line_in_the_conversation_the_list_and_the_notice_and_one_broken_rule_makes_it_words() {
        use galeed_casepost::hidden::{self, Before, Mark, Of};
        use galeed_casepost::letter::{Blob, Draft};
        let (turn, d) = crate::desk_port::bench::empty();
        crate::desk_port::bench::stations(&turn, "ws://127.0.0.1:9", "ws://127.0.0.1:9", "http://127.0.0.1:9");
        write_settings(&d, |p| {
            (p.set_up, p.on) = (true, true);
            Ok(())
        })
        .expect("receiving on");
        crate::lang::set(crate::lang::Lang::Zh);
        let (me, buyer, seller, judge) = ("0x00000000000000000000000000000000000000d1", "0x00000000000000000000000000000000000000b1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000d2");
        let h = laid(&d, 9);
        let lines = |of: Of| hidden::write(&Mark { of, print: [0xd9; 32] }, &Before { sign: "发送了地址信息(对判官隐藏)".into(), print: "指纹".into() }).expect("written");
        let forms: [(&str, &str, bool, Line, Type, String, Option<(&str, &str)>); 8] = [
            ("an address", buyer, false, Line::Group, Type::Note, lines(Of::Address), Some(("address", "发送了地址信息 · 对判官隐藏"))),
            ("a file", seller, false, Line::Group, Type::Note, lines(Of::File), Some(("file", "发送了文件 · 对判官隐藏"))),
            ("a message", seller, false, Line::Group, Type::Note, lines(Of::Message), Some(("message", "发送了一条消息 · 对判官隐藏"))),
            ("the judge's own two lines", me, true, Line::Group, Type::Note, lines(Of::Address), None),
            ("on a private line", buyer, false, Line::Party(buyer.into()), Type::Note, lines(Of::Address), None),
            ("the caption of a file", buyer, false, Line::Group, Type::File, lines(Of::Address), None),
            ("one word more", buyer, false, Line::Group, Type::Note, format!("{}\n", lines(Of::Address)), None),
            ("plain words", buyer, false, Line::Group, Type::Note, "你好".into(), None),
        ];
        for (i, (what, from, mine, line, kind, text, want)) in forms.iter().enumerate() {
            let c = case_ref(1, "0x00000000000000000000000000000000000000aa", &format!("0x{:x}", i + 1)).expect("a case");
            let mut draft = Draft::new(&c.case, line, *kind);
            draft.content = text.clone();
            if *kind == Type::File {
                draft.blobs = vec![Blob { name: "a.pdf".into(), x: [1; 32], ox: [2; 32], bytes: 20, key_hash: [1; 32], nonce: [1; 12], urls: vec!["https://f.example/x".into()] }];
            }
            let letter = draft.sign(&[7; 32], 5).expect("signed");
            let mut b = post::book_of(&h, me, &c).expect("a book");
            b.push(line.clone(), letter, Vec::new(), from, *mine, 6, 0);
            b.save(&h).expect("saved");
            let r = Reading { case: c.case.clone(), roles: "buyer,seller".into(), parties: vec![buyer.into(), seller.into()], seats: vec![SeatRead { judge: me.into(), state: galeed_casepost::member::SEATED, accepted: 1 }], current: vec![] }.members().expect("members");
            let shown = |m: Option<&Members>| Shown { data: &d, me, book: &b, members: m, words: RoleWords::of(&d, me, &c.case) }.message(&b.entries[0]).expect("a message");
            let a = Ask { data: &d, me, now: 9, pulled: None };
            let rows = a.conversations().expect("the list");
            let last = rows.iter().map(|(_, r, _, _)| r).find(|r| r.get("case").and_then(Value::as_str) == Some(c.case.case_id.as_str())).and_then(|r| r.get("last")).cloned().expect("its last");
            for (place, v) in [("in the conversation", shown(Some(&r))), ("in the conversation, its members not read", shown(None)), ("last in the list", last)] {
                let face = v.get(K_HIDDEN).map(|x| (x.get(K_WHAT).and_then(Value::as_str).unwrap_or_default(), x.get("fingerprint").and_then(Value::as_str).unwrap_or_default().to_string()));
                assert_eq!(face, want.map(|(w, _)| (w, "d9".repeat(32))), "{what}, {place}");
                assert_eq!(hidden_said(&v), want.map(|(_, says)| says), "victim: a judge shown two odd lines and sixty-four digits: {what}, {place}");
                assert_eq!(v.get("text").and_then(Value::as_str), Some(text.as_str()), "the text as before, for what already reads it");
            }
            let bodies: Vec<String> = notes(&d, me, 9).into_iter().map(|n| n.body).collect();
            if let Some((_, says)) = want {
                assert!(bodies.iter().any(|w| w.contains(says)) && !bodies.iter().any(|w| w.contains(&"d9".repeat(32))), "{what}: {bodies:?}");
            }
            b.set_read(line, 9);
            b.save(&h).expect("read");
        }
        let c = case_ref(1, "0x00000000000000000000000000000000000000aa", "0x99").expect("a case");
        let mut draft = Draft::new(&c.case, &Line::Group, Type::Note);
        draft.content = lines(Of::Address);
        let mut b = post::book_of(&h, me, &c).expect("a book");
        b.push(Line::Group, draft.sign(&[7; 32], 5).expect("signed"), Vec::new(), judge, false, 6, 0);
        let seat = |j: &str| SeatRead { judge: j.into(), state: galeed_casepost::member::RULED, accepted: 1 };
        let m = Reading { case: c.case.clone(), roles: "buyer,seller".into(), parties: vec![buyer.into(), seller.into()], seats: vec![seat(judge), seat(me)], current: vec![] }.members().expect("members");
        assert_eq!(hidden_of(&b, &b.entries[0], Some(&m)), None, "another judge's two lines are words");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn judge_whose_key_moved(entropy: u8, held: bool) -> (std::sync::MutexGuard<'static, ()>, PathBuf, String, String, galeed_casepost::event::Event) {
        let (turn, d, old) = crate::desk_port::bench::vault(&[entropy; 16], "judge");
        crate::desk_port::bench::stations(&turn, "ws://127.0.0.1:9", "ws://127.0.0.1:9", "http://127.0.0.1:9");
        write_settings(&d, |p| {
            (p.set_up, p.on) = (true, true);
            Ok(())
        })
        .expect("receiving on");
        let h = laid(&d, 1_700_000_000);
        let sealed = sealed(&h, 1, &old);
        let m = post::Mine { since: 1_699_000_000, marks: vec![("ws://127.0.0.1:9".into(), h.now)], seen: vec!["ab".repeat(32)], wait: vec![(sealed.clone(), 5)], ..post::Mine::default() };
        post::save_mine(&h, &old, &m).expect("a letter waits under the old key");
        let port = galeed_cli::vault_own::port();
        let new = if held { port.add_existing(&[entropy ^ 0x3c; 32], "judge", "next", 2).ok().expect("the new key comes in") } else { "0x00000000000000000000000000000000000000f2".to_string() };
        crate::moves::settle_landed(&d, &crate::account::root_of(&d, &old), &old, &new).expect("the office moves");
        (turn, d, old, new, sealed)
    }

    #[test]
    fn a_letter_waiting_under_a_key_that_left_office_waits_on_under_it_and_both_keys_are_listened_for() {
        let (_turn, d, old, new, sealed) = judge_whose_key_moved(0x71, true);
        let relay = "ws://127.0.0.1:9";
        assert_eq!(former_boxes(&d), vec![(new.clone(), old.clone())]);
        let [h, away] = receiving_homes(&d, 1_700_000_100);
        assert_eq!((h.locals(), h.formers(&new), away.locals()), (vec![(new.clone(), SEAT_WORD.to_string())], vec![old], Vec::new()));
        let _ = post::rejudge(&h);
        let kept = post::mine_of(&h, &new);
        assert_eq!(kept.wait, vec![(sealed, 5)], "victim: a party whose letter was fetched and waits to be checked when the key changes, dropped as sealed to nobody here");
        assert_eq!((post::since(&h, &new, relay), kept.seen.len()), (1_699_000_000, 1), "the old key's own mark starts over from the day receiving was set up, so a letter that came while no station answered is asked for");
        assert_eq!(keys_here(&h).len(), 2, "victim: a judge whose window listens for the new key alone");
        caught_up(&d, relay);
        assert!(post::since(&h, &new, relay) > 1_700_000_100, "and moves on once the station has answered for both");
    }

    #[test]
    fn letters_waiting_in_a_record_kept_for_a_former_key_are_all_there_once_after_the_two_are_one() {
        let (_turn, d, old, new, first) = judge_whose_key_moved(0x73, true);
        let h = laid(&d, 1_700_000_100);
        let (second, third) = (sealed(&h, 2, &old), sealed(&h, 3, &new));
        let apart = Before(&h, former_record(&old));
        let mine = |seen: &str, wait: Vec<(galeed_casepost::event::Event, u64)>| post::Mine { since: 1_699_000_000, seen: vec![seen.repeat(32)], wait, ..post::Mine::default() };
        post::save_mine(&apart, &new, &mine("cd", vec![(first.clone(), 5), (second.clone(), 6)])).expect("the record a version before kept for the old key");
        post::save_mine(&h, &new, &mine("ab", vec![(first.clone(), 5), (third.clone(), 7)])).expect("the seat's own record");
        let file = record_dir(&d, &new, Shelf::Post, post::SELF_ID).expect("a place").join(FIELDS);
        let whole = std::fs::read(&file).expect("the record");
        std::fs::write(&file, b"cut short").expect("damaged");
        let _ = receiving_homes(&d, 1_700_000_200);
        assert_eq!(std::fs::read(&file).expect("the record"), b"cut short", "victim: a judge whose record could not be read once, written over with what little the other one held");
        assert!(matches!(apart.fields(&new, Shelf::Post, post::SELF_ID), Ok(Some(_))), "and the old key's is kept until the two can be made one");
        std::fs::write(&file, &whole).expect("readable again");
        for turn in 0..2 {
            let [h, _] = receiving_homes(&d, 1_700_000_200);
            let _ = post::rejudge(&h);
            let now = post::mine_of(&h, &new);
            let mut got: Vec<u64> = now.wait.iter().map(|(w, at)| { assert!([&first, &second, &third].contains(&w)); *at }).collect();
            got.sort_unstable();
            assert_eq!(got, vec![5, 6, 7], "round {turn}; victim: a judge who changed the key and updates, and never sees the letters that were waiting to be checked");
            assert_eq!(now.seen, vec!["cd".repeat(32), "ab".repeat(32)], "what either had dealt with is not taken again");
            assert!(matches!(apart.fields(&new, Shelf::Post, post::SELF_ID), Ok(None)), "one record from now on");
        }
    }

    #[test]
    fn a_letter_waiting_for_its_case_to_be_read_is_known_to_be_here_for_that_case_alone() {
        let (turn, d, me) = crate::desk_port::bench::vault(&[0x77; 16], "judge");
        crate::desk_port::bench::stations(&turn, "ws://127.0.0.1:9", "ws://127.0.0.1:9", "http://127.0.0.1:9");
        let h = laid(&d, 1_700_000_000);
        let of = |n: &str| case_ref(1, "0x00000000000000000000000000000000000000aa", n).expect("a case").case;
        let mut draft = letter::Draft::new(&of("0x01"), &Line::Group, Type::Note);
        draft.content = "words".into();
        let key = galeed_casepost::book::Me::of(&h, &me).expect("a messaging key").key;
        let sealed = galeed_casepost::wrap::wrap(&draft.sign(&[7; 32], 5).expect("signed"), &[], &key, h.now).expect("sealed");
        assert!(!letter_waits(&d, &me, &of("0x01")), "nothing waits");
        post::save_mine(&h, &me, &post::Mine { wait: vec![(sealed, 5)], ..post::Mine::default() }).expect("a letter waits");
        assert!(letter_waits(&d, &me, &of("0x01")), "victim: a judge told the evidence did not come while its letter is on this machine, waiting for the chain");
        assert!(!letter_waits(&d, &me, &of("0x02")), "another case's evidence did not come");
    }

    #[test]
    fn a_home_whose_office_went_to_a_key_elsewhere_still_takes_the_letters_sealed_to_its_own() {
        let (_turn, d, old, new, sealed) = judge_whose_key_moved(0x72, false);
        let [h, away] = receiving_homes(&d, 1_700_000_100);
        assert!(h.locals().is_empty(), "no key in office here");
        assert_eq!(former_boxes(&d), vec![(new.clone(), old)]);
        assert_eq!(keys_here(&h).len(), 1);
        assert_eq!((away.locals(), away.formers(&new)), (vec![(new.clone(), SEAT_WORD.to_string())], Vec::new()));
        let ring = post::Ring::of(&away, &new).ok().expect("the key held here opens for the seat");
        assert_eq!(ring.comms(), keys_here(&h));
        assert_eq!(post::rejudge(&away), 0);
        assert_eq!(post::mine_of(&away, &new).wait, vec![(sealed, 5)], "victim: a judge who took the seat to another machine, and whose letters sealed to the key left here are dropped");
        assert!(post::publish(&away, &new, &away.set().expect("on"), true).is_empty(), "nothing is put out for a key that is not here");
        assert!(post::books(&away, &new).expect("read").is_empty(), "and nothing is sent on for it");
    }

    fn shipped_code(root: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<String>)> {
        let mut files = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(at) = stack.pop() {
            for e in std::fs::read_dir(&at).expect("a source folder").flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p);
                }
            }
        }
        let mut tests: std::collections::BTreeSet<std::path::PathBuf> = std::collections::BTreeSet::new();
        let mut code: Vec<(std::path::PathBuf, Vec<String>)> = Vec::new();
        for f in &files {
            let text = std::fs::read_to_string(f).expect("a source file");
            let lines: Vec<&str> = text.lines().collect();
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let dir = f.parent().expect("a folder");
            let under = if stem == "lib" || stem == "mod" || stem == "main" || f.parent().is_some_and(|d| d.ends_with("bin")) { dir.to_path_buf() } else { dir.join(stem) };
            let mut kept: Vec<String> = Vec::new();
            let mut i = 0;
            while i < lines.len() {
                if lines[i].trim_end() == "#[cfg(test)]" {
                    let next = lines.get(i + 1).copied().unwrap_or("");
                    if let Some(m) = next.strip_prefix("mod ").and_then(|r| r.trim_end().strip_suffix(';')) {
                        tests.insert(under.join(format!("{m}.rs")));
                        tests.insert(under.join(m).join("mod.rs"));
                        kept.extend([String::new(), String::new()]);
                        i += 2;
                        continue;
                    }
                    kept.push(String::new());
                    i += 1;
                    let open = lines.get(i).is_some_and(|l| l.trim_end().ends_with('{'));
                    while i < lines.len() {
                        let l = lines[i].trim_end();
                        kept.push(String::new());
                        i += 1;
                        if (open && l == "}") || (!open && l.ends_with(';')) {
                            break;
                        }
                    }
                    continue;
                }
                kept.push(lines[i].to_string());
                i += 1;
            }
            code.push((f.clone(), kept));
        }
        code.into_iter().filter(|(f, _)| !tests.contains(f)).collect()
    }

    #[test]
    fn every_road_that_signs_a_letter_with_this_key_puts_its_card_out_first() {
        let mouths: Vec<String> = ["enter", "deliver", "resend", "receiving", "send", "simple"].iter().map(|m| format!("post::{m}(")).chain([format!("book::{}(", "deliver"), format!(".{}(&me.comm", "sign")]).collect();
        let first = format!("{}(", "card_first");
        let opens = |t: &str| ["fn ", "pub fn ", "pub(crate) fn ", "pub(super) fn "].iter().any(|p| t.starts_with(p));
        let mut roads = 0;
        let mut bare = Vec::new();
        for (p, lines) in shipped_code(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
            for (i, l) in lines.iter().enumerate() {
                if !mouths.iter().any(|m| l.contains(m.as_str())) {
                    continue;
                }
                roads += 1;
                let start = (0..=i).rev().find(|j| opens(lines[*j].trim_start())).unwrap_or(0);
                if !lines[start..i].iter().any(|x| x.contains(first.as_str())) {
                    bare.push(format!("{}:{}", p.display(), i + 1));
                }
            }
        }
        assert!(roads >= 4, "the roads are found: {roads}");
        assert!(bare.is_empty(), "victim: a judge just given a new key in the same home whose letter on this road goes out before the new card, dropped by members who cannot tell the sender: {bare:?}");
    }
}

pub fn notify_all(data: &Path, now: u64, program: &crate::platform::desk::Notifier) -> usize {
    let mut sent = 0;
    for (owner, _) in judges() {
        let notes = notes(data, &owner, now);
        if notes.is_empty() {
            continue;
        }
        let root = crate::account::root_of(data, &owner);
        if let crate::notify::Delivered::Done { out, .. } = crate::notify::deliver(data, &root, &notes, program) {
            sent += out.sent;
        }
    }
    sent
}

pub const LEAVING: [&str; 7] = ["Quit", "Lock", "RestoreBackup", "OpenHome", "ChangeHome", "MigrateHome", "SwitchIdentity"];

pub fn leaves(action: &str) -> bool {
    LEAVING.contains(&action)
}

pub fn download_dir(data: &Path) -> PathBuf {
    std::env::var_os(galeed_os::HOME_VAR).map(PathBuf::from).map(|h| h.join("Downloads")).filter(|d| d.is_dir()).unwrap_or_else(|| data.to_path_buf())
}

pub fn attachment(at: &Path) -> Option<(String, u64)> {
    let len = std::fs::metadata(at).ok()?.len();
    Some((at.file_name()?.to_string_lossy().into_owned(), len))
}

pub fn send_with(data: &Path, now: u64, me: &str, c: &CaseRef, line: &str, text: &str, file: Option<&Path>) -> Result<Value, Said> {
    let file = match file {
        Some(p) => {
            let bytes = std::fs::read(p).map_err(|e| no(galeed_casepost::refuse::FILE_NAME, format!("{}: {e}", p.display())))?;
            Some((p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), bytes))
        }
        None => None,
    };
    send(data, now, me, c, line, text, file)
}

pub fn asks_stations() {
    static ON: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ON.get_or_init(|| {
        if galeed_cli::net::asks_on() {
            galeed_casepost::observe::set(Some(std::sync::Arc::new(|s: &galeed_casepost::observe::Seen| galeed_cli::net::asks_put(&station_line(s)))));
        }
    });
}

pub fn station_line(s: &galeed_casepost::observe::Seen) -> Vec<u8> {
    let mut row: Vec<(String, Value)> = vec![
        ("at".into(), Value::Int(s.started_ms)),
        ("pid".into(), Value::Int(u64::from(std::process::id()))),
        ("node".into(), Value::Str(galeed::hexform::encode(&galeed::cryptox::sha256(s.url.trim().as_bytes())).trim_start_matches("0x").to_string())),
        ("kind".into(), Value::Str("station".into())),
        ("method".into(), Value::Str(s.act.to_string())),
        ("ms".into(), Value::Int(s.took_ms)),
        ("ended".into(), Value::Str(s.outcome.to_string())),
        ("role".into(), Value::Str(s.role.word().to_string())),
    ];
    if let Some(r) = s.refusal {
        row.push(("refusal".into(), Value::Str(r.to_string())));
    }
    row.sort_by(|a, b| a.0.cmp(&b.0));
    let mut line = galeed::json::canonical_text(&Value::Obj(row)).into_bytes();
    line.push(b'\n');
    line
}

#[cfg(test)]
mod station_build_tests {
    fn sections(text: &str) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for l in text.lines() {
            let t = l.trim();
            if t.starts_with('[') && t.ends_with(']') {
                out.push((t.trim_matches(|c| c == '[' || c == ']').to_string(), Vec::new()));
            } else if let Some(last) = out.last_mut() {
                last.1.push(t.to_string());
            }
        }
        out
    }

    fn sources(at: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(at).expect("a source folder").flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn the_station_table_is_set_by_one_door_that_wants_the_turn_and_by_the_programs_own_start() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut files, word) = (Vec::new(), format!("{}{}", "set_stat", "ions("));
        for d in ["src", "tests"] {
            sources(&root.join(d), &mut files);
        }
        let named = |p: &std::path::Path| p.strip_prefix(root).expect("under this crate").components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/");
        let mut at: Vec<(String, usize)> = files.iter().map(|p| (named(p), std::fs::read_to_string(p).expect("a source").matches(&word).count())).filter(|(_, n)| *n > 0).collect();
        at.sort();
        assert_eq!(at, [("src/casepost.rs".to_string(), 1), ("tests/common/desk_bench.rs".to_string(), 1)], "victim: one whose run is red because another test in the same process put its own stations in the table");
    }

    #[test]
    fn every_crate_that_builds_on_the_case_post_tests_it_with_the_stations_it_must_set() {
        let post = format!("{}-{} ", "galeed", "casepost");
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut on_it, mut bare) = (Vec::new(), Vec::new());
        for e in std::fs::read_dir(&crates).expect("the crates folder").flatten() {
            let Ok(text) = std::fs::read_to_string(e.path().join("Cargo.toml")) else { continue };
            let s = sections(&text);
            let in_section = |name: &str| s.iter().filter(|(n, _)| n == name).flat_map(|(_, l)| l.iter()).find(|l| l.starts_with(&post)).cloned();
            if in_section("dependencies").is_none() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            on_it.push(name.clone());
            if !in_section("dev-dependencies").is_some_and(|l| l.contains("\"testing\"")) {
                bare.push(name);
            }
        }
        assert!(on_it.iter().any(|n| n == "app"), "the crates on the case post are found: {on_it:?}");
        assert!(bare.is_empty(), "victim: one running these crates' tests outside the loopback sandbox whose test letters go to the public relays, since stations left unset read as the shipped ones: {bare:?}");
    }
}

#[cfg(test)]
mod handed_over_tests {
    use super::*;
    use galeed_casepost::host::{Fact, InTurn, Keys, Known, Set as PostSet, Store, Want};
    use galeed_casepost::member::{Reading, SeatRead, SEATED};
    use std::cell::RefCell;

    pub(super) struct Rotated {
        pub(super) home: Home,
        pub(super) secrets: Vec<(String, [u8; 32])>,
        pub(super) current: RefCell<String>,
        pub(super) members: RefCell<galeed_casepost::member::Members>,
    }

    impl Store for Rotated {
        fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
            Store::fields(&self.home, owner, shelf, name)
        }
        fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
            Store::part(&self.home, owner, shelf, name, part)
        }
        fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
            Store::put(&self.home, owner, shelf, name, fields, parts)
        }
        fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
            Store::names(&self.home, owner, shelf)
        }
        fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
            Store::delete(&self.home, owner, shelf, name)
        }
    }

    impl Rotated {
        fn secret(&self, owner: &str) -> Result<crate::key::Secret, Said> {
            let s = self.secrets.iter().find(|(a, _)| a.eq_ignore_ascii_case(owner)).map(|(_, s)| *s).ok_or_else(|| no(galeed_casepost::refuse::KEY, owner))?;
            crate::key::Secret::take(s).ok_or_else(|| no(galeed_casepost::refuse::KEY, owner))
        }
    }

    impl Keys for Rotated {
        fn address(&self, owner: &str) -> Result<String, Said> {
            Ok(owner.to_ascii_lowercase())
        }
        fn derive(&self, owner: &str, _info: &str) -> Result<[u8; 32], Said> {
            comm_of(&self.secret(owner)?)
        }
        fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
            crate::sign::casepost_binding(&self.secret(owner)?, text).ok_or_else(|| no(galeed_casepost::refuse::KEY, owner))
        }
    }

    impl Host for Rotated {
        fn set(&self) -> Option<PostSet> {
            Some(PostSet { on: true, inbox: vec!["ws://127.0.0.1:1".into()], files: vec!["http://127.0.0.1:2".into()] })
        }
        fn facts(&self, _owner: &str, _case: &galeed_casepost::letter::Case, _since: u64) -> Known<Fact<galeed_casepost::member::Members>> {
            Known::Is(Fact { value: self.members.borrow().clone(), block: 0, read: stamp() })
        }
        fn current(&self, _owner: &str, _chain: u64, _since: u64) -> Known<Fact<String>> {
            Known::Is(Fact { value: self.current.borrow().clone(), block: 0, read: stamp() })
        }
        fn ask(&self, _owner: &str, _want: &Want) {}
        fn locals(&self) -> Vec<(String, String)> {
            Vec::new()
        }
        fn title(&self, _case: &galeed_casepost::letter::Case) -> String {
            String::new()
        }
        fn now(&self) -> u64 {
            self.home.now
        }
        fn stamp(&self) -> u64 {
            stamp()
        }
    }

    pub(super) fn address_of(s: &[u8; 32]) -> String {
        galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(s).expect("a key").address())
    }

    fn states(w: &Rotated, me: &str, c: &post::CaseRef, id: &str) -> Vec<String> {
        post::book_of(w, me, c).expect("the book").deliveries(id).into_iter().map(|d| d.state).collect()
    }

    #[test]
    fn a_letter_the_old_key_kept_unsent_is_never_sent_by_the_key_taken_on_in_the_same_home_on_any_road() {
        let turn = crate::desk_port::bench::turn();
        crate::desk_port::bench::no_station(&turn);
        let d = std::env::temp_dir().join(format!("galeed-casepost-handed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (s_old, s_new) = ([0x71u8; 32], [0x72u8; 32]);
        let (old, new) = (address_of(&s_old), address_of(&s_new));
        let (buyer, seller) = ("0x00000000000000000000000000000000000000b1".to_string(), "0x00000000000000000000000000000000000000b2".to_string());
        std::fs::create_dir_all(galeed_store::places::identity_dir(&d, &old).expect("the old key's place")).expect("dir");
        galeed_store::identity::keep_record(&d, &old, std::slice::from_ref(&new)).expect("the record names the key taken on");
        crate::account::forget();
        let c = case_ref(31_337, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case");
        let reading = |current: Vec<(String, String)>| Reading { case: c.case.clone(), roles: "buyer,seller".into(), parties: vec![buyer.clone(), seller.clone()], seats: vec![SeatRead { judge: old.clone(), state: SEATED, accepted: 1 }], current }.members().expect("members");
        let w = Rotated { home: bare_home(&d, 1_700_000_000), secrets: vec![(old.clone(), s_old), (new.clone(), s_new)], current: RefCell::new(old.clone()), members: RefCell::new(reading(Vec::new())) };
        let kept = post::enter(&w, &old, &c, post::Entry::note("all", "换钥之前存下", None)).expect("kept, not sent");
        assert!(states(&w, &old, &c, &kept.id).iter().all(|s| s == post::SENDING), "kept unsent under the old key: {:?}", states(&w, &old, &c, &kept.id));
        *w.current.borrow_mut() = new.clone();
        *w.members.borrow_mut() = reading(vec![(old.clone(), new.clone())]);
        assert_eq!(post::book_of(&w, &new, &c).expect("the shared book").entries.iter().filter(|e| e.letter.id_hex() == kept.id).count(), 1, "the key taken on opens the same book, the old letter in it");
        let resumed = post::resume(&w, &new, &InTurn);
        let after_resume = states(&w, &new, &c, &kept.id);
        assert!(!after_resume.is_empty() && after_resume.iter().all(|s| s == post::NOT_CURRENT), "the listening round's resume: victim: a member handed a letter signed by a key the judge gave up, sent after the hand-over ({resumed} sent): {after_resume:?}");
        let resent = post::resend(&w, &new, &c, &kept.id, None, &InTurn).expect("decided");
        assert!(states(&w, &new, &c, &kept.id).iter().all(|s| s == post::NOT_CURRENT), "resend leaves it not sent");
        let said = answer_of(resent, &Aim::All).expect_err("a resend that sent nothing is not answered sent");
        assert_eq!(said.0, post::E_NOT_CURRENT, "victim: a script reading ok, told a letter went out that no member was sent: {said:?}");
        assert!(said.1.contains(&kept.id) && !said.1.contains(&new), "said of the key that signed it, not the key in office: {said:?}");
        let refused = |w: &Rotated| kept_out(w, &old, &c, post::enter(w, &old, &c, post::Entry::note("all", "旧钥再写", None)).map(|o| o.id).expect_err("the old key is on no line"));
        assert_eq!(refused(&w).0, post::E_NOT_CURRENT, "victim: a judge whose key was handed on, told it is not a member of its own case");
        assert_eq!(post::book_of(&w, &new, &c).expect("the book").entries.len(), 1, "nothing of it is kept");
        *w.current.borrow_mut() = old.clone();
        assert_eq!(refused(&w).0, galeed_casepost::refuse::NOT_MEMBER, "a seat that left the case with its key as it was is no member");
        *w.current.borrow_mut() = new.clone();
        let fresh = post::send(&w, &new, &c, "all", "换钥之后新写", None).expect("the new key's letter is taken");
        assert!(fresh.to.iter().all(|r| r.state != post::NOT_CURRENT), "a letter the key in office writes goes on as usual: {:?}", fresh.to);
        let again = answer_of(post::resend(&w, &new, &c, &fresh.id, None, &InTurn).expect("decided"), &Aim::All);
        assert!(again.as_ref().err().is_none_or(|s| s.0 != post::E_NOT_CURRENT), "the key in office resends its own letter as usual (here no station is reachable, so not taken): {again:?}");
        let _ = post::receiving(&w, &new, &c, false);
        assert!(states(&w, &new, &c, &kept.id).iter().all(|s| s == post::NOT_CURRENT), "switching receiving sends nothing of the old key's");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod this_time_tests {
    use super::handed_over_tests::Rotated;
    use super::*;
    use galeed_casepost::host::InTurn;
    use galeed_casepost::member::{Reading, SeatRead, SEATED};
    use std::cell::RefCell;

    fn row(address: &str, seat: &str, state: &str) -> post::Delivery {
        post::Delivery { address: address.into(), seat: seat.into(), state: state.into(), why: None, stands_for: address.into() }
    }

    #[test]
    fn a_resend_is_judged_on_the_rows_it_was_sent_to_never_on_rows_reached_before() {
        let turn = crate::desk_port::bench::turn();
        crate::desk_port::bench::no_station(&turn);
        let d = std::env::temp_dir().join(format!("galeed-casepost-this-time-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (s_old, s_new) = ([0x73u8; 32], [0x74u8; 32]);
        let (old, new) = (handed_over_tests::address_of(&s_old), handed_over_tests::address_of(&s_new));
        let (buyer, seller) = ("0x00000000000000000000000000000000000000b1".to_string(), "0x00000000000000000000000000000000000000b2".to_string());
        std::fs::create_dir_all(galeed_store::places::identity_dir(&d, &old).expect("the old key's place")).expect("dir");
        galeed_store::identity::keep_record(&d, &old, std::slice::from_ref(&new)).expect("the record names the key taken on");
        crate::account::forget();
        let c = case_ref(31_337, "0x00000000000000000000000000000000000000aa", "0x01").expect("a case");
        let reading = |current: Vec<(String, String)>| Reading { case: c.case.clone(), roles: "buyer,seller".into(), parties: vec![buyer.clone(), seller.clone()], seats: vec![SeatRead { judge: old.clone(), state: SEATED, accepted: 1 }], current }.members().expect("members");
        let w = Rotated { home: bare_home(&d, 1_700_000_000), secrets: vec![(old.clone(), s_old), (new.clone(), s_new)], current: RefCell::new(old.clone()), members: RefCell::new(reading(Vec::new())) };
        let id = post::enter(&w, &old, &c, post::Entry::note("all", "买方已收到,卖方还没有", None)).expect("kept").id;
        let reached_before = |w: &Rotated| {
            let mut b = post::book_of(w, &old, &c).expect("the book");
            b.set_deliveries(&id, vec![row(&buyer, "buyer", post::DELIVERED), row(&seller, "seller", post::SENDING)]);
            b.save(w).expect("saved");
        };
        reached_before(&w);
        let aim = aim_of(&w, &old, &c, &id);
        let said = answer_of(post::resend(&w, &old, &c, &id, None, &InTurn).expect("decided"), &aim);
        assert_eq!(said.as_ref().err().map(|s| s.0.as_str()), Some(post::E_UNSENT), "victim: a judge told a resent letter went out while the one member it was sent to this time got nothing: {said:?}");
        assert!(said.as_ref().err().is_some_and(|s| s.1.contains("this time")), "the words say this time, not that the letter never reached anyone: {said:?}");
        reached_before(&w);
        *w.current.borrow_mut() = new.clone();
        *w.members.borrow_mut() = reading(vec![(old.clone(), new.clone())]);
        let aim = aim_of(&w, &new, &c, &id);
        let said = answer_of(post::resend(&w, &new, &c, &id, None, &InTurn).expect("decided"), &aim);
        assert_eq!(said.as_ref().err().map(|s| s.0.as_str()), Some(post::E_NOT_CURRENT), "the key that signed it was handed over: not sent this time, said so: {said:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_resend_that_reaches_some_of_those_it_was_sent_to_is_refused_by_the_rest() {
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000a2", "0x00000000000000000000000000000000000000a3");
        let out = post::Out { id: "cd".repeat(32), seq: 4, to: vec![row(a, "buyer", post::DELIVERED), row(b, "seller", post::DELIVERED), row(c, "judge", post::FAILED)] };
        let aim = Aim::Rows(vec![row(b, "seller", post::FAILED), row(c, "judge", post::FAILED)]);
        let said = answer_of(post::Sent::Done(out), &aim);
        assert_eq!(said.as_ref().err().map(|s| s.0.as_str()), Some(post::E_UNSENT), "one of the two sent to this time took nothing: refused: {said:?}");
        assert!(said.err().is_some_and(|s| s.1.contains("1 of the 2")), "counted over the rows sent to this time");
    }
}
