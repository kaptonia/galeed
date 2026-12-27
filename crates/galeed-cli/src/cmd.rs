use crate::args::Args;
use crate::codes::{Exit, Reason};
use crate::names;
use crate::out::{self, Answer, Said, Subject};
use crate::verbs;
use galeed::cryptox::Privkey;
use galeed::hexform;
use galeed::json::{self, Value};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misuse {
    pub reason: Reason,
    pub subject: Subject,
    pub said: Said,
}

impl Misuse {
    pub fn new(reason: Reason, subject: Subject, said: Said) -> Misuse {
        Misuse { reason, subject, said }
    }

    pub fn flag(name: &'static str, said: Said) -> Misuse {
        Misuse::new(Reason::Args, Subject::flag(name), said)
    }

    pub fn flags(names: &[&'static str], said: Said) -> Misuse {
        Misuse::new(Reason::Args, Subject::Flags(names.to_vec()), said)
    }

    pub fn of_value(reason: Reason, a: &OsStr, said: Said) -> Misuse {
        Misuse::new(reason, subject_of(a), said)
    }

    pub fn text(&self) -> String {
        let (first, second) = self.lines();
        format!("{first}: {second}")
    }

    pub fn lines(&self) -> (String, &'static str) {
        (format!("{} {}", self.reason.as_str(), self.subject.spelled()), self.said.text())
    }
}

pub type Verb = Result<Value, Misuse>;

pub fn misuse<T>(name: &'static str, said: Said) -> Result<T, Misuse> {
    Err(Misuse::flag(name, said))
}

thread_local! {
    static GIVEN: std::cell::RefCell<Vec<(usize, usize, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn option_of(a: &OsStr) -> Option<&'static str> {
    let at = (a.as_encoded_bytes().as_ptr() as usize, a.len());
    GIVEN.with(|g| g.borrow().iter().find(|(p, l, _)| (*p, *l) == at).map(|(_, _, n)| *n))
}

pub fn subject_of(a: &OsStr) -> Subject {
    match option_of(a) {
        Some(o) => Subject::flag(o),
        None => given(a),
    }
}

fn given(a: &OsStr) -> Subject {
    let word = a.to_string_lossy().into_owned();
    let p = Path::new(a);
    let here = std::env::current_dir().ok().and_then(|h| p.strip_prefix(h).ok().map(|r| r.display().to_string()));
    std::iter::once(word.clone())
        .chain(here)
        .map(|w| out::typed(&w))
        .find(|s| matches!(s, Subject::Placed { .. }))
        .unwrap_or_else(|| out::typed(&word))
}

pub fn say_body_refused(member: &str) {
    let flags: Vec<String> = names::BODY_OPTIONS.iter().find(|(m, _)| *m == member).map_or_else(|| vec!["?".to_string()], |(_, o)| o.iter().map(|f| format!("{}{f}", names::OPTION_PREFIX)).collect());
    out::tell(&out::body_line(member, (&flags.join(" 与 "), &flags.join(" and "))));
}

pub fn canon(v: &Value) -> Result<Vec<u8>, Misuse> {
    json::canonical(v).map_err(|_| Misuse::new(Reason::Args, Subject::Program, Said::NotInt))
}

pub fn exit_of(v: &Value) -> Exit {
    match v.get(names::K_OK) {
        Some(Value::Bool(false)) => v.get(names::K_REASON).and_then(Value::as_str).and_then(crate::codes::reason_of).map_or(Exit::Denied, Reason::exit),
        _ => Exit::Affirmed,
    }
}

pub fn answer(result: Verb) -> Answer {
    match result.and_then(|v| galeed::answer::stamp_reason(v).map_err(|_| Misuse::new(Reason::Args, Subject::Program, Said::Answer))) {
        Ok(v) => {
            let over = exit_of(&v) != Exit::Affirmed && over_asks_in(&v);
            let a = match exit_of(&v) {
                Exit::Unanswered => out::unanswered_as_is(v),
                e => out::verbatim(e, v),
            };
            if over {
                a.telling(out::over_asks_line())
            } else {
                a
            }
        }
        Err(m) => out::misuse(m.reason, m.subject, m.said),
    }
}

pub fn over_asks_in(v: &Value) -> bool {
    match v {
        Value::Str(s) => s.split_whitespace().any(|w| w == galeed_chain::scan::OVER_ASKS),
        Value::Obj(m) => m.iter().any(|(k, x)| (k == galeed_chain::errors::K_KIND && x.as_str() == Some(galeed_chain::errors::KIND_OVER_ASKS)) || over_asks_in(x)),
        Value::Arr(a) => a.iter().any(over_asks_in),
        _ => false,
    }
}

pub fn verb(a: &Args, spec: &Spec, run: fn(&Opts) -> Verb) -> Answer {
    answer(Opts::of(a, spec).and_then(|o| {
        if let Some(refusal) = crate::keysource::open_data(&o)? {
            return Ok(refusal);
        }
        if crate::desk_own::writes_home(a.verb()) {
            if let Some(refusal) = crate::desk_own::held_by_the_desk(&o, !crate::app_own::ROWS.iter().any(|(v, _, _)| *v == a.verb())) {
                return Ok(refusal);
            }
        }
        let own_gate = names::KEY_VERBS.contains(&a.verb()) || names::VAULT_VERBS.contains(&a.verb());
        if !own_gate {
            if let Some(refusal) = crate::keysource::gate_local(&o)? {
                return Ok(refusal);
            }
        }
        crate::keysource::keep_bare(&o);
        o.claim(spec)?;
        run(&o)
    }))
}

pub fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Obj(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

pub fn non_normative(value: Option<u64>) -> Value {
    obj(vec![(names::K_NORMATIVE, Value::Bool(false)), (names::K_VALUE, value.map_or(Value::Null, Value::Int))])
}

pub fn refused(reason: Reason, more: Vec<(&str, Value)>) -> Value {
    let mut m = vec![(names::K_OK, Value::Bool(false)), (names::K_REASON, s(reason.as_str()))];
    m.extend(more);
    obj(m)
}

pub fn undeployed(chain: u64) -> Value {
    refused(Reason::DeskRule, vec![(names::K_DETAIL, Value::Int(chain)), (names::K_TOKEN, s(galeed_chain::logs::UNDEPLOYED))])
}

pub fn read_refused(reason: Reason, e: &galeed_venue::read::ReadError, mut more: Vec<(&str, Value)>) -> Value {
    match e {
        galeed_venue::read::ReadError::Undeployed { chain_id, .. } => undeployed(*chain_id),
        _ => {
            more.push((names::K_ERROR, e.face()));
            refused(reason, more)
        }
    }
}

pub fn code_read(c: galeed_anchor::codehash::CodeCheck, unread: Option<&str>, more: Vec<(&str, Value)>) -> Result<galeed_anchor::codehash::CodeCheck, Value> {
    if c.ok() || !matches!(c, galeed_anchor::codehash::CodeCheck::Unavailable { .. }) {
        return Ok(c);
    }
    let mut m = vec![(names::K_CODE_HASH, c.face())];
    m.extend(more);
    Err(match unread {
        Some(token) => refused_by(Reason::Read, token, m),
        None => refused(Reason::Read, m),
    })
}

pub fn registry_code(c: galeed_anchor::codehash::CodeCheck) -> Result<Value, Value> {
    let c = code_read(c, Some(names::REGISTRY_CHECK_UNREAD), Vec::new())?;
    if c.ok() {
        Ok(c.face())
    } else {
        Err(refused(Reason::CodeHash, vec![(names::K_CODE_HASH, c.face())]))
    }
}

pub fn no_randomness(e: &std::io::Error) -> Value {
    refused(Reason::Random, vec![(names::K_DETAIL, s(&e.to_string()))])
}

pub fn refused_by(reason: Reason, token: &str, more: Vec<(&str, Value)>) -> Value {
    let mut m = vec![(names::K_TOKEN, s(token))];
    m.extend(more);
    refused(reason, m)
}


pub fn with(v: Value, key: &str, x: Value) -> Value {
    match v {
        Value::Obj(mut m) => {
            m.retain(|(k, _)| k != key);
            m.push((key.to_string(), x));
            Value::Obj(m)
        }
        other => other,
    }
}

pub fn refusing(v: Value, reason: Reason, token: Option<&str>) -> Value {
    let v = with(with(v, names::K_OK, Value::Bool(false)), names::K_REASON, s(reason.as_str()));
    match token {
        Some(t) => with(v, names::K_TOKEN, s(t)),
        None => v,
    }
}

pub fn refused_as(face: Value, name: &str) -> Value {
    match crate::codes::reason_of(name).or_else(|| crate::codes::reason_by_word(name)) {
        Some(r) => refusing(face, r, None),
        None => refusing(face, Reason::Stopped, Some(name)),
    }
}

pub const ON: &str = "on";
pub const OFF: &str = "off";

pub struct Spec {
    pub single: &'static [&'static str],
    pub multi: &'static [&'static str],
    pub dirs: &'static [&'static str],
    pub switches: &'static [&'static str],
}

impl Spec {
    pub fn accepts(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let local = self.single.iter().any(|n| *n == names::O_DATA || *n == names::O_LEDGER);
        let mut single: Vec<&'static str> = self.single.to_vec();
        if local {
            for u in [names::O_VAULT] {
                if !single.contains(&u) {
                    single.push(u);
                }
            }
        }
        if self.multi.contains(&names::O_RPC) && !single.contains(&names::O_PROXY) {
            single.push(names::O_PROXY);
        }
        let mut multi: Vec<&'static str> = self.multi.to_vec();
        if crate::verbs_own::reads_through(&multi) && !multi.contains(&names::O_LOG_INDEX) {
            multi.push(names::O_LOG_INDEX);
        }
        (single, multi)
    }
}

#[derive(Default)]
pub struct Opts {
    single: BTreeMap<&'static str, OsString>,
    multi: BTreeMap<&'static str, Vec<OsString>>,
    switches: BTreeMap<&'static str, bool>,
}

impl Opts {
    pub fn of(a: &Args, spec: &Spec) -> Result<Opts, Misuse> {
        let mut o = Opts::default();
        let (single, multi) = spec.accepts();
        for name in single {
            if let Some(v) = a.one(name) {
                o.turn(spec, name, OsStr::new(&v))?;
                o.single.insert(name, OsString::from(v));
            }
        }
        for name in multi {
            let given = a.many(name);
            if !given.is_empty() {
                o.multi.insert(name, given.into_iter().map(OsString::from).collect());
            }
        }
        o.keep_given();
        Ok(o)
    }

    pub fn parse(args: &[OsString], spec: &Spec) -> Result<Opts, Misuse> {
        let mut o = Opts::default();
        let (single, multi) = spec.accepts();
        let mut i = 0;
        while i < args.len() {
            let at = i + 1;
            let Some(tok) = args[i].to_str() else { return Err(Misuse::new(Reason::Args, Subject::Placed { at, bytes: args[i].len() }, Said::NotUtf8)) };
            let Some(name) = tok.strip_prefix(names::OPTION_PREFIX).filter(|n| !n.is_empty()) else {
                return Err(Misuse::new(Reason::Args, Subject::Placed { at, bytes: tok.len() }, Said::NotAFlag));
            };
            let value = match args.get(i + 1) {
                Some(v) if !v.to_str().is_some_and(|t| t.starts_with(names::OPTION_PREFIX)) => v,
                _ => return Err(Misuse::new(Reason::Args, flag_or_place(name, at), Said::NeedsValue)),
            };
            if let Some(name) = single.iter().find(|n| **n == name) {
                o.turn(spec, name, value)?;
                if o.single.insert(name, value.clone()).is_some() {
                    return Err(Misuse::flag(name, Said::Repeated));
                }
            } else if let Some(name) = multi.iter().find(|n| **n == name) {
                o.multi.entry(name).or_default().push(value.clone());
            } else {
                return Err(Misuse::new(Reason::Args, flag_or_place(name, at), Said::NotThisVerbsFlag));
            }
            i += 2;
        }
        o.keep_given();
        o.claim(spec)?;
        Ok(o)
    }

    fn keep_given(&self) {
        GIVEN.with(|g| {
            let mut g = g.borrow_mut();
            g.clear();
            g.extend(self.single.iter().map(|(n, v)| (v.as_encoded_bytes().as_ptr() as usize, v.len(), *n)));
            g.extend(self.multi.iter().flat_map(|(n, vs)| vs.iter().map(move |v| (v.as_encoded_bytes().as_ptr() as usize, v.len(), *n))));
        });
    }

    pub fn claim(&self, spec: &Spec) -> Result<(), Misuse> {
        self.claim_outputs(spec)?;
        if let Some(a) = self.single.get(names::O_SENDS_OUT) {
            claim_sends_trace(a)?;
        }
        Ok(())
    }

    fn claim_outputs(&self, spec: &Spec) -> Result<(), Misuse> {
        for name in names::OUTPUT_OPTIONS {
            if let Some(a) = self.single.get(name) {
                let kind = if spec.dirs.contains(&name) { OutputKind::Dir } else { OutputKind::File };
                claim_kind(&path(a)?, kind).map_err(|_| Misuse::flag(name, Said::Unwritable))?;
            }
        }
        Ok(())
    }


    pub fn get(&self, name: &str) -> Option<&OsString> {
        self.single.get(name)
    }

    pub fn req(&self, name: &'static str) -> Result<&OsString, Misuse> {
        self.single.get(name).ok_or_else(|| Misuse::flag(name, Said::Missing))
    }

    pub fn many(&self, name: &str) -> &[OsString] {
        self.multi.get(name).map_or(&[], Vec::as_slice)
    }

    fn turn(&mut self, spec: &Spec, name: &'static str, value: &OsStr) -> Result<(), Misuse> {
        if spec.switches.contains(&name) {
            let on = match value.to_str() {
                Some(ON) => true,
                Some(OFF) => false,
                _ => return Err(Misuse::flag(name, Said::NotOnOff)),
            };
            self.switches.insert(name, on);
        }
        Ok(())
    }

    pub fn on(&self, name: &'static str) -> Result<bool, Misuse> {
        match self.switches.get(name) {
            Some(on) => Ok(*on),
            None if self.single.contains_key(name) => Err(Misuse::flag(name, Said::NotOnOff)),
            None => Ok(false),
        }
    }
}

fn flag_or_place(word: &str, at: usize) -> Subject {
    match verbs::flag_named(word) {
        Some(name) => Subject::flag(name),
        None => Subject::Placed { at, bytes: word.len() + names::OPTION_PREFIX.len() },
    }
}

pub fn place_of(word: &str) -> usize {
    match given(OsStr::new(word)) {
        Subject::Placed { at, .. } => at,
        _ => 0,
    }
}

pub fn text(a: &OsStr) -> Result<&str, Misuse> {
    a.to_str().ok_or_else(|| Misuse::of_value(Reason::Args, a, Said::NotUtf8))
}

pub fn path(a: &OsStr) -> Result<PathBuf, Misuse> {
    let given = match a.to_str().and_then(|t| t.strip_prefix(names::HOME_PREFIX)) {
        Some(rest) => match galeed_os::home() {
            Ok(home) => home.join(rest),
            Err(_) => return Err(Misuse::of_value(Reason::Unreadable, a, Said::NoHome)),
        },
        None => PathBuf::from(a),
    };
    if given.is_absolute() {
        return Ok(given);
    }
    std::env::current_dir().map(|here| here.join(&given)).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unreadable))
}


pub fn places_of(mut argv: Vec<OsString>) -> Vec<OsString> {
    if !argv.first().and_then(|v| v.to_str()).is_some_and(|v| names::ARGS_VERBS.contains(&v)) {
        return argv;
    }
    let mut i = 1;
    while i + 1 < argv.len() {
        let flag = argv[i].to_str().and_then(|f| f.strip_prefix(names::OPTION_PREFIX)).unwrap_or_default();
        if names::ARGS_PATHS.contains(&flag) {
            if let Ok(p) = path(&argv[i + 1]) {
                argv[i + 1] = p.into_os_string();
            }
        }
        i += 2;
    }
    argv
}

pub fn read(a: &OsStr) -> Result<Vec<u8>, Misuse> {
    let p = path(a)?;
    galeed_store::local::read(&p).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unreadable))
}

pub fn read_text(a: &OsStr) -> Result<String, Misuse> {
    String::from_utf8(read(a)?).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::NotUtf8))
}

pub fn read_json(a: &OsStr) -> Result<Value, Misuse> {
    json::read_open(&read(a)?).ok_or_else(|| Misuse::of_value(Reason::Unreadable, a, Said::NotJson))
}

pub fn chain(o: &Opts) -> Result<u64, Misuse> {
    let kept: Vec<u64> = crate::net::home_kept(o).iter().map(|c| c.chain_id).collect();
    let home = if kept.is_empty() { crate::net::home_chains() } else { kept };
    match (o.get(names::O_CHAIN), home.first()) {
        (None, Some(root)) => Ok(*root),
        _ => chain_in(o, &home),
    }
}

pub fn chain_in(o: &Opts, home: &[u64]) -> Result<u64, Misuse> {
    let Some(a) = o.get(names::O_CHAIN) else { return Ok(crate::chain::first().id) };
    let n = int(a)?;
    if crate::chain::admits(n, home) {
        Ok(n)
    } else {
        Err(Misuse::new(Reason::OtherChain, Subject::flag(names::O_CHAIN), Said::ChainNotListed))
    }
}


pub fn int(a: &OsStr) -> Result<u64, Misuse> {
    let t = text(a)?;
    if !shape_ok(Shape::Int, t) {
        return Err(Misuse::of_value(Reason::Args, a, Said::NotInt));
    }
    Ok(match json::accept(t.as_bytes()) {
        Ok(Value::Int(n)) => n,
        _ => t.parse().unwrap_or(0),
    })
}

#[derive(Clone, Copy)]
pub enum Shape {
    Int,
    Address,
    Word,
}

pub fn shape_ok(shape: Shape, t: &str) -> bool {
    match shape {
        Shape::Int => matches!(json::accept(t.as_bytes()), Ok(Value::Int(_))),
        Shape::Address => hexform::is_hex20(&t.to_ascii_lowercase()),
        Shape::Word => hexform::is_hex32(&t.to_ascii_lowercase()),
    }
}


pub fn hex32(a: &OsStr) -> Result<[u8; 32], Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V4);
    let t = text(a)?;
    if !hexform::is_hex32(t) {
        return Err(Misuse::of_value(Reason::Args, a, Said::NotHex32));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&hexform::decode_form(t));
    Ok(out)
}

pub fn address(a: &OsStr) -> Result<String, Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V4);
    let t = text(a)?.to_ascii_lowercase();
    if !shape_ok(Shape::Address, &t) {
        return Err(Misuse::of_value(Reason::Args, a, Said::NotHex20));
    }
    Ok(t)
}

pub fn address_bytes(a: &OsStr) -> Result<(String, [u8; 20]), Misuse> {
    let t = address(a)?;
    let bytes = hexform::decode_digits(t.trim_start_matches("0x").as_bytes()).filter(|b| b.len() == 20).ok_or_else(|| Misuse::of_value(Reason::Args, a, Said::NotHex20))?;
    let mut out = [0u8; 20];
    out.copy_from_slice(&bytes);
    Ok((t, out))
}

pub fn word(a: &OsStr) -> Result<String, Misuse> {
    let t = text(a)?.to_ascii_lowercase();
    if !shape_ok(Shape::Word, &t) {
        return Err(Misuse::of_value(Reason::Args, a, Said::NotHex32));
    }
    Ok(t)
}

pub fn word_bytes(a: &OsStr) -> Result<(String, [u8; 32]), Misuse> {
    let t = word(a)?;
    let bytes = hexform::decode_digits(t.trim_start_matches("0x").as_bytes()).filter(|b| b.len() == 32).ok_or_else(|| Misuse::of_value(Reason::Args, a, Said::NotHex32))?;
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok((t, out))
}

pub fn key_bytes(a: &OsStr) -> Result<[u8; 32], Misuse> {
    galeed::marks::mark(galeed::marks::Feature::V1);
    let raw = secret_file(a)?;
    let body = key_line(&raw);
    let digits = body.strip_prefix(b"0x").unwrap_or(body);
    let bytes = (digits.len() == 64).then(|| hexform::decode_digits(digits)).flatten();
    let got = bytes.and_then(|b| {
        let mut k = [0u8; 32];
        k.copy_from_slice(&b);
        Privkey::from_bytes(&k).map(|_| k)
    });
    got.ok_or_else(|| Misuse::of_value(Reason::Key, a, Said::NotKey))
}

fn key_line(raw: &[u8]) -> &[u8] {
    galeed::cryptox::file_secret(raw).trim_ascii()
}


pub const KEY_FILE_CAP: u64 = 4096;

pub fn secret_file(a: &OsStr) -> Result<Vec<u8>, Misuse> {
    let p = path(a)?;
    let placed = |reason: Reason, said: Said| Misuse::new(reason, given(a), said);
    if galeed_store::local::root_of(&p).is_none() {
        if !std::fs::metadata(&p).is_ok_and(|m| m.is_file()) {
            return Err(placed(Reason::Unreadable, Said::Unreadable));
        }
        match galeed_os::is_owner_only(&p) {
            Ok(true) => {}
            Ok(false) => return Err(placed(Reason::Key, Said::KeyFileOpen)),
            Err(_) => return Err(placed(Reason::Unreadable, Said::Unreadable)),
        }
        if std::fs::metadata(&p).map_or(0, |m| m.len()) > KEY_FILE_CAP {
            return Err(placed(Reason::Key, Said::TooLong));
        }
    }
    return read(a);
}

pub fn key(a: &OsStr) -> Result<Privkey, Misuse> {
    let k = key_bytes(a)?;
    Privkey::from_bytes(&k).ok_or_else(|| Misuse::of_value(Reason::Key, a, Said::NotKey))
}

fn resolved(p: &Path) -> PathBuf {
    let mut cur = p.to_path_buf();
    for _ in 0..names::SYMLINK_HOPS {
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => match std::fs::read_link(&cur) {
                Ok(to) if to.is_absolute() => cur = to,
                Ok(to) => cur = parent_of(&cur).join(to),
                Err(_) => break,
            },
            _ => break,
        }
    }
    cur
}

fn parent_of(p: &Path) -> &Path {
    p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(names::CURRENT_DIR))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    File,
    Dir,
}

pub fn claim_kind(p: &Path, kind: OutputKind) -> std::io::Result<()> {
    if galeed_store::local::root_of(p).is_some() {
        return match kind {
            OutputKind::File if galeed_store::local::is_dir(p) => Err(std::io::Error::other(names::OUT_IS_DIR)),
            OutputKind::Dir if galeed_store::local::is_file(p) => Err(std::io::Error::other(names::OUT_NOT_DIR)),
            _ => claim(p),
        };
    }
    let real = resolved(p);
    match (std::fs::metadata(&real), kind) {
        (Ok(m), OutputKind::File) if m.is_dir() => Err(std::io::Error::other(names::OUT_IS_DIR)),
        (Ok(m), OutputKind::Dir) if !m.is_dir() => Err(std::io::Error::other(names::OUT_NOT_DIR)),
        (Err(_), _) if !std::fs::metadata(parent_of(&real)).is_ok_and(|m| m.is_dir()) => Err(std::io::Error::other(names::OUT_PARENT_MISSING)),
        _ => claim(p),
    }
}

pub fn claim(p: &Path) -> std::io::Result<()> {
    let probe_in = |dir: &Path| -> std::io::Result<()> {
        let probe = dir.join(names::probe_name(std::process::id()));
        std::fs::OpenOptions::new().write(true).create_new(true).open(&probe)?;
        std::fs::remove_file(&probe)
    };
    if let Some(root) = galeed_store::local::root_of(p) {
        return if galeed_store::local::is_open(&root) { Ok(()) } else { Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, galeed_store::local::LOCKED)) };
    }
    let p = resolved(p);
    match std::fs::metadata(&p) {
        Ok(m) if m.is_dir() => probe_in(&p),
        Ok(m) if !m.is_file() => std::fs::OpenOptions::new().write(true).open(&p).map(|_| ()),
        Ok(_) => probe_in(parent_of(&p)),
        Err(_) => {
            std::fs::create_dir_all(parent_of(&p))?;
            probe_in(parent_of(&p))
        }
    }
}

pub fn write(a: &OsStr, bytes: &[u8]) -> Result<(), Misuse> {
    write_path(&path(a)?, bytes).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unwritable))
}

pub fn write_secret(a: &OsStr, bytes: &[u8]) -> Result<(), Misuse> {
    let p = path(a)?;
    if galeed_store::local::root_of(&p).is_some() {
        return galeed_store::local::write_private(&p, bytes).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unwritable));
    }
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unwritable))?;
    }
    galeed_store::places::rewrite_private(&p, bytes).map_err(|_| Misuse::of_value(Reason::Unreadable, a, Said::Unwritable))
}

pub fn write_path(p: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let p = resolved(p);
    if galeed_store::local::root_of(&p).is_some() {
        return galeed_store::local::write(&p, bytes);
    }
    if std::fs::metadata(&p).is_ok_and(|m| !m.is_file() && !m.is_dir()) {
        use std::io::Write;
        return galeed_os::Options::new().write(true).open(&p)?.write_all(bytes);
    }
    std::fs::create_dir_all(parent_of(&p))?;
    galeed_store::places::rewrite(&p, bytes)
}

pub fn sends_trace(rows: &[Value]) -> Result<Vec<u8>, Misuse> {
    canon(&obj(vec![(names::T_SENDS, Value::Arr(rows.to_vec()))]))
}

fn traces() -> &'static std::sync::Mutex<BTreeMap<OsString, Vec<Value>>> {
    static TRACES: std::sync::OnceLock<std::sync::Mutex<BTreeMap<OsString, Vec<Value>>>> = std::sync::OnceLock::new();
    TRACES.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()))
}

fn claim_sends_trace(a: &OsString) -> Result<(), Misuse> {
    let mut all = traces().lock().unwrap_or_else(|e| e.into_inner());
    if all.contains_key(a) {
        return Ok(());
    }
    write(a, &sends_trace(&[])?)?;
    all.insert(a.clone(), Vec::new());
    Ok(())
}

pub fn trace_send(a: &OsString, row: Value) -> Result<(), Misuse> {
    let mut all = traces().lock().unwrap_or_else(|e| e.into_inner());
    let rows = all.entry(a.clone()).or_default();
    rows.push(row);
    write(a, &sends_trace(rows)?)
}

pub(crate) fn forget_traces() {
    traces().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub fn moment(o: &Opts, name: &'static str) -> Result<u64, Misuse> {
    match (o.get(name), o.get(names::O_NOW)) {
        (Some(v), _) | (None, Some(v)) => int(v),
        (None, None) => Err(Misuse::flags(&[name, names::O_NOW], Said::NeedsMoment)),
    }
}


#[cfg(test)]
#[cfg(unix)]
mod key_file_tests {
    #[cfg(unix)]
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_key_file_takes_white_space_at_both_ends_and_none_inside() {
        let d = std::env::temp_dir().join(format!("galeed-keyline-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let hexkey = "11".repeat(32);
        let at = |tag: &str, tail: &str| {
            let p = d.join(tag);
            std::fs::write(&p, format!("{hexkey}{tail}")).unwrap();
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
            key_bytes(p.as_os_str())
        };
        let bare = at("bare", "").expect("无行尾");
        assert_eq!(at("lf", "\n").expect("\\n"), bare);
        assert_eq!(at("crlf", "\r\n").expect("\\r\\n"), bare, "三种秘密档一个规矩");
        assert_eq!(at("two", "\r\n\r\n").expect("两个行尾"), bare);
        assert_eq!(at("cr", "\r").expect("单个 \\r"), bare);
        assert!(at("inner", "\n00").is_err(), "钥身之内有空白即不是钥");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    #[test]
    fn the_chain_is_a_row_of_the_table_given_or_the_first_and_any_other_is_refused_by_name() {
        let spec = Spec { single: &[names::O_CHAIN], multi: &[], dirs: &[], switches: &[] };
        let of = |args: &[&str]| Opts::parse(&args.iter().map(OsString::from).collect::<Vec<_>>(), &spec).unwrap();
        assert_eq!(chain(&of(&[])).unwrap(), crate::chain::first().id);
        for p in &crate::chain::ROWS {
            assert_eq!(chain(&of(&["--chain", &p.id.to_string()])).unwrap(), p.id);
        }
        for other in ["5", "31337", "0"] {
            let m = chain(&of(&["--chain", other])).unwrap_err();
            assert_eq!((m.reason, m.said), (Reason::OtherChain, Said::ChainNotListed), "{other}");
        }
        assert_eq!(chain(&of(&["--chain", "x"])).unwrap_err().reason, Reason::Args);
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    fn given(flag: &str, value: &str) -> Vec<OsString> {
        vec![OsString::from(format!("{}{flag}", names::OPTION_PREFIX)), OsString::from(value)]
    }

    #[test]
    fn a_switch_of_any_verb_is_on_or_off_and_any_other_value_is_refused_before_the_verb_runs() {
        let mut seen = 0;
        for (verb, spec, _) in crate::rows_own::ROWS.iter().chain(crate::app_own::ROWS) {
            for f in spec.switches {
                seen += 1;
                for (value, on) in [(ON, true), (OFF, false)] {
                    assert_eq!(Opts::parse(&given(f, value), spec).and_then(|o| o.on(f)), Ok(on), "{verb} --{f} {value}");
                }
                for bad in ["true", "ON", "1", ""] {
                    let m = Opts::parse(&given(f, bad), spec).map(|_| ()).expect_err("refused");
                    assert_eq!((m.reason, m.subject, m.said), (Reason::Args, Subject::flag(f), Said::NotOnOff), "victim: one who writes {verb} --{f} {bad:?} to look only, and it is signed and sent");
                }
            }
        }
        assert!(seen > 30, "the switches are found in the verb table: {seen}");
    }

    #[test]
    fn a_flag_read_as_a_switch_that_its_verb_does_not_list_as_one_is_refused_whatever_its_value() {
        let spec = Spec { single: &[names::O_SPLIT], multi: &[], dirs: &[], switches: &[] };
        for value in [ON, OFF, "true"] {
            let o = Opts::parse(&given(names::O_SPLIT, value), &spec).expect("the verb takes any text here");
            assert_eq!(o.on(names::O_SPLIT).map_err(|m| m.said), Err(Said::NotOnOff), "victim: one who uses a new switch whose wrong value reads as off");
        }
        assert_eq!(Opts::parse(&[], &spec).and_then(|o| o.on(names::O_SPLIT)), Ok(false));
    }
}

#[cfg(test)]
mod over_asks_tests {
    use super::*;

    #[test]
    fn a_refusal_where_every_node_gave_way_by_the_cap_is_told_the_familys_two_sentences() {
        let gave_way = galeed_chain::errors::ChainError::over_asks("http://a.test/", 7, "eth_getLogs OVER_ASKS 7 {\"code\":-32012}".into());
        let faced = refused(Reason::Read, vec![(names::K_ERROR, galeed_chain::consensus::Reading::Unavailable { errors: vec![gave_way] }.face())]);
        assert_eq!(answer(Ok(faced)).told, Some(out::over_asks_line()), "a reading's face");
        let detailed = refused(Reason::Read, vec![(names::K_DETAIL, s("http://a.test/: eth_getLogs OVER_ASKS 7 {\"code\":-32012}"))]);
        assert_eq!(answer(Ok(detailed)).told, Some(out::over_asks_line()), "a node's evidence in the detail");
        let other = refused(Reason::Read, vec![(names::K_DETAIL, s("http://a.test/: eth_getLogs {\"code\":-32012}"))]);
        assert_ne!(answer(Ok(other)).told, Some(out::over_asks_line()), "a refusal of another kind");
        assert!(out::over_asks_line().contains(galeed_glue::book::OVER_ASKS_NEXT_WORDS.1) || out::over_asks_line().contains(galeed_glue::book::OVER_ASKS_NEXT_WORDS.0));
    }
}

#[cfg(test)]
mod code_read_tests {
    use super::*;
    use galeed_anchor::codehash::CodeCheck;

    #[test]
    fn a_code_that_could_not_be_read_is_answered_as_unread_and_only_one_read_as_differing_or_absent_as_a_mismatch() {
        let unread = CodeCheck::Unavailable { reading: galeed_chain::consensus::SOURCING_SINGLE.into(), who: vec![("rpc-2".into(), "rate limit exceeded".into())] };
        let refused = registry_code(unread).expect_err("unread is refused");
        assert_eq!((refused.get(names::K_REASON).and_then(Value::as_str), exit_of(&refused).code()), (Some("E_UNREACHABLE"), 4), "victim: one told the registry's code does not match while a node did not answer: {refused:?}");
        assert_eq!(refused.get(names::K_TOKEN).and_then(Value::as_str), Some(names::REGISTRY_CHECK_UNREAD));
        assert_eq!(galeed_chain::consensus::who_in(&refused), vec![("rpc-2".to_string(), "rate limit exceeded".to_string())], "the node and its words carried");
        for c in [CodeCheck::Differs { want: [1; 32], got: [2; 32] }, CodeCheck::NoCode] {
            let refused = registry_code(c.clone()).expect_err("a mismatch is refused");
            assert_eq!((refused.get(names::K_REASON).and_then(Value::as_str), exit_of(&refused).code()), (Some("E_CODE_HASH"), 1), "{c:?}");
        }
        assert!(registry_code(CodeCheck::Match { code_hash: [3; 32] }).is_ok());
    }

    #[test]
    fn every_code_check_in_the_command_line_is_judged_by_the_one_place() {
        let mouths = [format!("codehash::{}(", "verify"), format!("{}(&net.wire", "identity"), format!("CodeCheck::{} {{", "Unavailable")];
        let seams = [format!("{}(", "code_read"), format!("{}(", "registry_code")];
        let opens = |t: &str| ["fn ", "pub fn ", "pub(crate) fn ", "pub(super) fn "].iter().any(|p| t.starts_with(p));
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("cmd.rs");
        let (mut checks, mut bare) = (0, Vec::new());
        let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).expect("a source folder").flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") || p == here {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("a source file");
                let lines: Vec<&str> = text.lines().collect();
                for (i, l) in lines.iter().enumerate() {
                    if !mouths.iter().any(|m| l.contains(m.as_str())) {
                        continue;
                    }
                    checks += 1;
                    let start = (0..=i).rev().find(|j| opens(lines[*j].trim_start())).unwrap_or(0);
                    let end = (i + 1..lines.len()).find(|j| opens(lines[*j].trim_start())).unwrap_or(lines.len());
                    if !lines[start..end].iter().any(|x| seams.iter().any(|s| x.contains(s.as_str()))) {
                        bare.push(format!("{}:{}", p.display(), i + 1));
                    }
                }
            }
        }
        assert!(checks >= 7, "the code checks are found: {checks}");
        assert!(bare.is_empty(), "victim: a script told a contract's code does not match, a refusal it never asks again, when the code could not be read: {bare:?}");
    }
}
