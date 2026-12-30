use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use galeed::json::{self, Value};

pub const FORM: &str = "galeed-desk.door/1";

pub const CAP: usize = 1 << 20;

pub fn place(machine: &Path, home: &Path) -> PathBuf {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut bytes = real(machine).into_os_string().into_encoded_bytes();
    bytes.push(0);
    bytes.extend(real(home).into_os_string().into_encoded_bytes());
    let digest = galeed::cryptox::sha256(&bytes);
    galeed_os::door::place(machine, &galeed::hexform::encode(&digest[..8]))
}

mod member {
    pub const FORM: &str = "form";
    pub const VERB: &str = "verb";
    pub const HOME: &str = "home";
    pub const ARGS: &str = "args";
    pub const REPLY: &str = "reply";
    pub const ENTRY_ID: &str = "entryId";
    pub const LEDGER: &str = "ledger";
    pub const SEQ: &str = "seq";
    pub const TX: &str = "tx";
    pub const BLOCK: &str = "block";
    pub const STATUS: &str = "status";
    pub const WAITED: &str = "waited";
    pub const DETAIL: &str = "detail";
    pub const KIT_ID: &str = "kitId";
    pub const PATH: &str = "path";
    pub const ENTRIES: &str = "entries";
    pub const FILES: &str = "files";
    pub const DROPPED: &str = "dropped";
    pub const COUNT: &str = "count";
    pub const CODE: &str = "code";
    pub const TAIL: &str = "tail";
    pub const NETWORK: &str = "network";
    pub const ZH: &str = "zh";
    pub const EN: &str = "en";
    pub const NAMES: &str = "names";
    pub const BODY: &str = "body";
    pub const ANSWER: &str = "answer";
    pub const RULE: &str = "rule";
    pub const OWN: &str = "own";
    pub const LANDING: &str = "landing";
    pub const NEXT_ZH: &str = "nextZh";
    pub const NEXT_EN: &str = "nextEn";
    pub const TOKEN: &str = "token";
    pub const HELD: &str = "held";
    pub const OWED: &str = "owed";
}

pub const OUTCOME_LOST: &str = "OUTCOME_LOST";

pub use crate::doorrules::{desk_reason, Own, Rule, DESK};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub verb: String,
    pub home: String,
    pub args: Vec<(String, String)>,
}

impl Request {
    pub fn one(&self, flag: &str) -> Option<&str> {
        self.args.iter().find(|(k, _)| k == flag).map(|(_, v)| v.as_str())
    }

    pub fn many(&self, flag: &str) -> Vec<&str> {
        self.args.iter().filter(|(k, _)| k == flag).map(|(_, v)| v.as_str()).collect()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, galeed::token::Token> {
        let args = self.args.iter().map(|(k, v)| Value::Arr(vec![Value::Str(k.clone()), Value::Str(v.clone())])).collect();
        json::canonical(&Value::Obj(vec![
            (member::ARGS.into(), Value::Arr(args)),
            (member::FORM.into(), Value::Str(FORM.into())),
            (member::HOME.into(), Value::Str(self.home.clone())),
            (member::VERB.into(), Value::Str(self.verb.clone())),
        ]))
    }

    pub fn of_bytes(b: &[u8]) -> Option<Request> {
        let v = form_of(b)?;
        let mut args = Vec::new();
        for a in v.member(member::ARGS)?.as_arr()? {
            match a.as_arr().map(|x| x.as_slice()) {
                Some([Value::Str(k), Value::Str(x)]) => args.push((k.clone(), x.clone())),
                _ => return None,
            }
        }
        Some(Request { verb: v.member(member::VERB)?.as_str()?.to_string(), home: v.member(member::HOME)?.as_str()?.to_string(), args })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Wrote { entry_id: String, ledger: String, seq: u64 },
    Anchored { tx: String, block: u64 },
    Reverted { tx: String, status: u64 },
    NotYet { tx: String, waited: u64 },
    Unheard { tx: String, detail: String },
    Voided { tx: String },
    OnChain { names: Vec<String>, tx: String, block: u64 },
    Kit { kit_id: String, path: String, entries: u64, files: u64, dropped: Vec<String> },
    Queued { count: u64 },
    OnDesktop,
    Refused { code: String, tail: String, network: bool, zh: String, en: String, own: Option<Own>, landing: Option<String>, next: Option<(String, String)> },
    RuleRefused { rule: Rule, token: Option<String>, entry_id: Option<String>, names: Option<Vec<String>>, zh: String, en: String },
    Closed,
    Answer { body: Value },
    Done { answer: String },
    Unchecked { answer: String, unread: u64 },
    Judged { answer: String, code: String, network: bool, zh: String, en: String },
    Beside { reply: Box<Reply>, held: Vec<String>, owed: Vec<String> },
}

mod kind {
    pub const WROTE: &str = "wrote";
    pub const ANCHORED: &str = "anchored";
    pub const REVERTED: &str = "reverted";
    pub const NOT_YET: &str = "notYet";
    pub const UNHEARD: &str = "unheard";
    pub const VOIDED: &str = "voided";
    pub const ON_CHAIN: &str = "onChain";
    pub const KIT: &str = "kit";
    pub const QUEUED: &str = "queued";
    pub const ON_DESKTOP: &str = "onDesktop";
    pub const REFUSED: &str = "refused";
    pub const RULE_REFUSED: &str = "ruleRefused";
    pub const CLOSED: &str = "closed";
    pub const ANSWER: &str = "answer";
    pub const DONE: &str = "done";
    pub const UNCHECKED: &str = "unchecked";
    pub const JUDGED: &str = "judged";
}

impl Reply {
    pub fn to_bytes(&self) -> Result<Vec<u8>, galeed::token::Token> {
        let s = |x: &str| Value::Str(x.to_string());
        let mut ms: Vec<(String, Value)> = vec![(member::FORM.into(), s(FORM))];
        let mut put = |k: &str, v: Value| ms.push((k.to_string(), v));
        match self {
            Reply::Wrote { entry_id, ledger, seq } => {
                put(member::REPLY, s(kind::WROTE));
                put(member::ENTRY_ID, s(entry_id));
                put(member::LEDGER, s(ledger));
                put(member::SEQ, Value::Int(*seq));
            }
            Reply::Anchored { tx, block } => {
                put(member::REPLY, s(kind::ANCHORED));
                put(member::TX, s(tx));
                put(member::BLOCK, Value::Int(*block));
            }
            Reply::Reverted { tx, status } => {
                put(member::REPLY, s(kind::REVERTED));
                put(member::TX, s(tx));
                put(member::STATUS, Value::Int(*status));
            }
            Reply::NotYet { tx, waited } => {
                put(member::REPLY, s(kind::NOT_YET));
                put(member::TX, s(tx));
                put(member::WAITED, Value::Int(*waited));
            }
            Reply::Unheard { tx, detail } => {
                put(member::REPLY, s(kind::UNHEARD));
                put(member::TX, s(tx));
                put(member::DETAIL, s(detail));
            }
            Reply::Voided { tx } => {
                put(member::REPLY, s(kind::VOIDED));
                put(member::TX, s(tx));
            }
            Reply::OnChain { names, tx, block } => {
                put(member::REPLY, s(kind::ON_CHAIN));
                put(member::NAMES, Value::Arr(names.iter().map(|x| s(x)).collect()));
                put(member::TX, s(tx));
                put(member::BLOCK, Value::Int(*block));
            }
            Reply::Kit { kit_id, path, entries, files, dropped } => {
                put(member::REPLY, s(kind::KIT));
                put(member::KIT_ID, s(kit_id));
                put(member::PATH, s(path));
                put(member::ENTRIES, Value::Int(*entries));
                put(member::FILES, Value::Int(*files));
                put(member::DROPPED, Value::Arr(dropped.iter().map(|x| s(x)).collect()));
            }
            Reply::Queued { count } => {
                put(member::REPLY, s(kind::QUEUED));
                put(member::COUNT, Value::Int(*count));
            }
            Reply::OnDesktop => put(member::REPLY, s(kind::ON_DESKTOP)),
            Reply::Refused { code, tail, network, zh, en, own, landing, next } => {
                put(member::REPLY, s(kind::REFUSED));
                put(member::CODE, s(code));
                put(member::TAIL, s(tail));
                put(member::NETWORK, Value::Bool(*network));
                put(member::ZH, s(zh));
                put(member::EN, s(en));
                if let Some(o) = own {
                    put(member::OWN, s(o.as_str()));
                }
                if let Some(l) = landing {
                    put(member::LANDING, s(l));
                }
                if let Some((zh, en)) = next {
                    put(member::NEXT_ZH, s(zh));
                    put(member::NEXT_EN, s(en));
                }
            }
            Reply::RuleRefused { rule, token, entry_id, names, zh, en } => {
                put(member::REPLY, s(kind::RULE_REFUSED));
                put(member::RULE, s(rule.as_str()));
                if let Some(t) = token {
                    put(member::TOKEN, s(t));
                }
                if let Some(e) = entry_id {
                    put(member::ENTRY_ID, s(e));
                }
                if let Some(ns) = names {
                    put(member::NAMES, Value::Arr(ns.iter().map(|x| s(x)).collect()));
                }
                put(member::ZH, s(zh));
                put(member::EN, s(en));
            }
            Reply::Closed => put(member::REPLY, s(kind::CLOSED)),
            Reply::Answer { body } => {
                put(member::REPLY, s(kind::ANSWER));
                put(member::BODY, body.clone());
            }
            Reply::Done { answer } => {
                put(member::REPLY, s(kind::DONE));
                put(member::ANSWER, s(answer));
            }
            Reply::Unchecked { answer, unread } => {
                put(member::REPLY, s(kind::UNCHECKED));
                put(member::ANSWER, s(answer));
                put(member::COUNT, Value::Int(*unread));
            }
            Reply::Beside { reply, held, owed } => {
                if let Some(Value::Obj(inner)) = json::read_open(&reply.to_bytes()?) {
                    inner.into_iter().filter(|(k, _)| k != member::FORM).for_each(|(k, v)| put(&k, v));
                }
                for (k, ids) in [(member::HELD, held), (member::OWED, owed)] {
                    if !ids.is_empty() {
                        put(k, Value::Arr(ids.iter().map(|x| s(x)).collect()));
                    }
                }
            }
            Reply::Judged { answer, code, network, zh, en } => {
                put(member::REPLY, s(kind::JUDGED));
                put(member::ANSWER, s(answer));
                put(member::CODE, s(code));
                put(member::NETWORK, Value::Bool(*network));
                put(member::ZH, s(zh));
                put(member::EN, s(en));
            }
        }
        ms.sort_by(|a, b| a.0.cmp(&b.0));
        json::canonical(&Value::Obj(ms))
    }

    pub fn of_bytes(b: &[u8]) -> Option<Reply> {
        let v = form_of(b)?;
        let reply = Reply::of_form(&v)?;
        let ids = |k: &str| match v.member(k) {
            None => Some(Vec::new()),
            Some(x) => x.as_arr()?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>(),
        };
        let (held, owed) = (ids(member::HELD)?, ids(member::OWED)?);
        Some(match held.is_empty() && owed.is_empty() {
            true => reply,
            false => Reply::Beside { reply: Box::new(reply), held, owed },
        })
    }

    fn of_form(v: &Value) -> Option<Reply> {
        let s = |k: &str| v.member(k).and_then(|x| x.as_str()).map(str::to_string);
        let n = |k: &str| match v.member(k) {
            Some(Value::Int(x)) => Some(*x),
            _ => None,
        };
        Some(match v.member(member::REPLY)?.as_str()? {
            kind::WROTE => Reply::Wrote { entry_id: s(member::ENTRY_ID)?, ledger: s(member::LEDGER)?, seq: n(member::SEQ)? },
            kind::ANCHORED => Reply::Anchored { tx: s(member::TX)?, block: n(member::BLOCK)? },
            kind::REVERTED => Reply::Reverted { tx: s(member::TX)?, status: n(member::STATUS)? },
            kind::NOT_YET => Reply::NotYet { tx: s(member::TX)?, waited: n(member::WAITED)? },
            kind::UNHEARD => Reply::Unheard { tx: s(member::TX)?, detail: s(member::DETAIL)? },
            kind::VOIDED => Reply::Voided { tx: s(member::TX)? },
            kind::ON_CHAIN => Reply::OnChain {
                names: v.member(member::NAMES)?.as_arr()?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?,
                tx: s(member::TX)?,
                block: n(member::BLOCK)?,
            },
            kind::KIT => Reply::Kit {
                kit_id: s(member::KIT_ID)?,
                path: s(member::PATH)?,
                entries: n(member::ENTRIES)?,
                files: n(member::FILES)?,
                dropped: v.member(member::DROPPED)?.as_arr()?.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?,
            },
            kind::QUEUED => Reply::Queued { count: n(member::COUNT)? },
            kind::ON_DESKTOP => Reply::OnDesktop,
            kind::REFUSED => Reply::Refused {
                code: s(member::CODE)?,
                tail: s(member::TAIL)?,
                network: match v.member(member::NETWORK)? {
                    Value::Bool(b) => *b,
                    _ => return None,
                },
                zh: s(member::ZH)?,
                en: s(member::EN)?,
                own: match s(member::OWN) {
                    None => None,
                    Some(o) => Some(Own::of_str(&o)?),
                },
                landing: s(member::LANDING),
                next: match (s(member::NEXT_ZH), s(member::NEXT_EN)) {
                    (Some(zh), Some(en)) => Some((zh, en)),
                    _ => None,
                },
            },
            kind::RULE_REFUSED => Reply::RuleRefused {
                rule: Rule::of_str(&s(member::RULE)?)?,
                token: s(member::TOKEN),
                entry_id: s(member::ENTRY_ID),
                names: match v.member(member::NAMES) {
                    None => None,
                    Some(x) => Some(x.as_arr()?.iter().map(|y| y.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?),
                },
                zh: s(member::ZH)?,
                en: s(member::EN)?,
            },
            kind::CLOSED => Reply::Closed,
            kind::ANSWER => Reply::Answer { body: v.member(member::BODY)?.clone() },
            kind::DONE => Reply::Done { answer: s(member::ANSWER)? },
            kind::UNCHECKED => Reply::Unchecked { answer: s(member::ANSWER)?, unread: n(member::COUNT)? },
            kind::JUDGED => Reply::Judged {
                answer: s(member::ANSWER)?,
                code: s(member::CODE)?,
                network: match v.member(member::NETWORK)? {
                    Value::Bool(b) => *b,
                    _ => return None,
                },
                zh: s(member::ZH)?,
                en: s(member::EN)?,
            },
            _ => return None,
        })
    }
}

fn form_of(b: &[u8]) -> Option<Value> {
    let v = json::read_open(b)?;
    (v.member(member::FORM)?.as_str()? == FORM).then_some(v)
}

#[derive(Debug)]
pub enum Unread {
    Short,
    TooLarge(usize),
    Io(std::io::Error),
}

pub fn put(w: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    let n = u32::try_from(bytes.len()).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "a frame over four gigabytes"))?;
    w.write_all(&n.to_be_bytes())?;
    w.write_all(bytes)?;
    w.flush()
}

pub fn take(r: &mut impl Read) -> Result<Vec<u8>, Unread> {
    let mut head = [0u8; 4];
    read_all(r, &mut head)?;
    let n = u32::from_be_bytes(head) as usize;
    if n > CAP {
        return Err(Unread::TooLarge(n));
    }
    let mut body = vec![0u8; n];
    read_all(r, &mut body)?;
    Ok(body)
}

fn read_all(r: &mut impl Read, buf: &mut [u8]) -> Result<(), Unread> {
    match r.read_exact(buf) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(Unread::Short),
        Err(e) => Err(Unread::Io(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_replies_read_back_as_written() {
        let q = Request { verb: "annotate".into(), home: "/h".into(), args: vec![("subject".into(), "ab".into()), ("note".into(), "x y\n".into()), ("note".into(), "again".into())] };
        assert_eq!(Request::of_bytes(&q.to_bytes().expect("a request writes")), Some(q.clone()));
        assert_eq!(q.one("subject"), Some("ab"));
        assert_eq!(q.many("note"), vec!["x y\n", "again"]);
        let all = [
            Reply::Wrote { entry_id: "e".into(), ledger: "/l".into(), seq: 3 },
            Reply::Anchored { tx: "t".into(), block: 9 },
            Reply::Reverted { tx: "t".into(), status: 0 },
            Reply::NotYet { tx: "t".into(), waited: 30 },
            Reply::Unheard { tx: "t".into(), detail: "no node".into() },
            Reply::Voided { tx: "t".into() },
            Reply::OnChain { names: vec!["h1".into(), "h2".into()], tx: "t".into(), block: 7 },
            Reply::Kit { kit_id: "k".into(), path: "/o".into(), entries: 2, files: 0, dropped: vec![".DS_Store".into()] },
            Reply::Queued { count: 4 },
            Reply::Beside { reply: Box::new(Reply::Anchored { tx: "t".into(), block: 7 }), held: vec!["h1".into()], owed: Vec::new() },
            Reply::Beside { reply: Box::new(Reply::OnChain { names: vec!["h1".into()], tx: "t".into(), block: 7 }), held: Vec::new(), owed: vec!["h1".into(), "h2".into()] },
            Reply::OnDesktop,
            Reply::Refused { code: "LOCKED".into(), tail: "t".into(), network: true, zh: "锁".into(), en: "locked".into(), own: None, landing: None, next: None },
            Reply::Refused { code: "LEDGER_NOT_FETCHED".into(), tail: String::new(), network: false, zh: "未取".into(), en: "unfetched".into(), own: Some(Own::ReadOnly), landing: None, next: None },
            Reply::Refused { code: "HANDED_OFF".into(), tail: "0xab".into(), network: false, zh: "交".into(), en: "handed".into(), own: Some(Own::HandedOff), landing: None, next: None },
            Reply::Refused { code: "UNREACHABLE".into(), tail: "n".into(), network: true, zh: "达".into(), en: "reach".into(), own: Some(Own::SendRefused), landing: None, next: None },
            Reply::RuleRefused { rule: Rule::Annotation, token: Some("SUBJECT_MISSING".into()), entry_id: Some("0xe".into()), names: None, zh: "无主语".into(), en: "no subject".into() },
            Reply::RuleRefused { rule: Rule::WouldBreak, token: None, entry_id: Some("0xe".into()), names: Some(vec!["GAP".into()]), zh: "断".into(), en: "break".into() },
            Reply::Closed,
            Reply::Refused { code: "DISAGREE".into(), tail: "2 differ".into(), network: true, zh: "异".into(), en: "differ".into(), own: Some(Own::ChainUnread), landing: None, next: None },
        ];
        for r in all {
            assert_eq!(Reply::of_bytes(&r.to_bytes().expect("a reply writes")), Some(r.clone()), "{r:?}");
            assert_eq!(Request::of_bytes(&r.to_bytes().expect("a reply writes")), None, "a reply is not a request");
        }
        assert_eq!(Reply::of_bytes(br#"{"form":"galeed-desk.door/2","reply":"closed"}"#), None, "another form");
        assert_eq!(Reply::of_bytes(br#"{"form":"galeed-desk.door/1","reply":"other"}"#), None, "not a reply this form has");
        assert_eq!(Reply::of_bytes(b"not json"), None);
        assert_eq!(Request::of_bytes(br#"{"args":[["a"]],"form":"galeed-desk.door/1","home":"/h","verb":"v"}"#), None, "an argument is a pair");
    }

    #[test]
    fn every_own_reason_reads_back_by_its_word() {
        for o in Own::ALL {
            assert_eq!(Own::of_str(o.as_str()), Some(o));
            let back = Reply::Refused { code: "C".into(), tail: "t".into(), network: false, zh: "z".into(), en: "e".into(), own: Some(o), landing: None, next: None };
            assert_eq!(Reply::of_bytes(&back.to_bytes().expect("a reply writes")), Some(back.clone()));
        }
        let words: std::collections::BTreeSet<&str> = Own::ALL.iter().map(|o| o.as_str()).collect();
        assert_eq!(words.len(), Own::ALL.len());
        assert_eq!(Reply::of_bytes(br#"{"code":"C","en":"e","form":"galeed-desk.door/1","network":false,"own":"other","reply":"refused","tail":"t","zh":"z"}"#), None, "a reason this version does not know");
    }

    #[test]
    fn every_rule_reads_back_by_its_word() {
        for r in Rule::ALL {
            assert_eq!(Rule::of_str(r.as_str()), Some(r));
            let back = Reply::RuleRefused { rule: r, token: None, entry_id: None, names: None, zh: "z".into(), en: "e".into() };
            assert_eq!(Reply::of_bytes(&back.to_bytes().expect("a reply writes")), Some(back.clone()));
        }
        let words: std::collections::BTreeSet<&str> = Rule::ALL.iter().map(|r| r.as_str()).collect();
        assert_eq!(words.len(), Rule::ALL.len());
        assert_eq!(Rule::of_str("ledger"), None);
    }

    #[test]
    fn a_frame_reads_whole_or_not_at_all() {
        let mut buf = Vec::new();
        put(&mut buf, b"hello").expect("put");
        assert_eq!(take(&mut buf.as_slice()).expect("take"), b"hello");
        assert!(matches!(take(&mut &buf[..6]), Err(Unread::Short)));
        assert!(matches!(take(&mut &b""[..]), Err(Unread::Short)));
        let over = ((CAP + 1) as u32).to_be_bytes();
        assert!(matches!(take(&mut &over[..]), Err(Unread::TooLarge(n)) if n == CAP + 1));
        let at = (CAP as u32).to_be_bytes();
        assert!(matches!(take(&mut &at[..]), Err(Unread::Short)), "the cap itself is taken (here cut short)");
    }

    #[test]
    fn a_door_is_named_by_its_places_as_the_system_resolves_them() {
        let d = std::env::temp_dir().join(format!("glg-door-{}", std::process::id()));
        let (m, h, o) = (d.join("m"), d.join("h"), d.join("o"));
        for x in [&m, &h, &o] {
            std::fs::create_dir_all(x).expect("dir");
        }
        let a = place(&m, &h);
        assert_eq!(a, place(&m, &h.join(".").join("..").join("h")), "the same place spelled otherwise");
        assert_ne!(a, place(&m, &o), "another home");
        let name = a.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        assert!(name.starts_with(galeed_os::door::NAME_HEAD) && !name.contains("glg-door"), "the name never says the paths: {name}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
