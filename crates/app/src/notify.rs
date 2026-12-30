use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub const NOTIFIED_FILE: &str = galeed_store::places::fixed::NOTIFIED;
pub const KEY_FORMAT: &str = galeed_store::places::KEY_FORMAT_VERSION;
pub const KEY_DEADLINES: &str = "deadlineNotified";
pub const FORMAT_VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Nowhere,
    Verdicts,
    Ledger,
    Studio,
    Messages,
    Engaged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub key: String,
    pub title: String,
    pub body: String,
    pub go: Go,
}

pub const COMMITTED_PREFIX: &str = "committed:";
pub const MESSAGE_PREFIX: &str = "msg:";

pub fn message_note(chain: u64, venue: &str, case: &str, line: &str, seq: u64, words: &str) -> Note {
    Note { key: format!("{MESSAGE_PREFIX}{chain}:{venue}:{case}:{line}:{seq}"), title: crate::lang::t(crate::lang::Key::MsgTab).to_string(), body: words.to_string(), go: Go::Messages }
}

pub fn message_case(key: &str) -> Option<(u64, String, String)> {
    let mut parts = key.strip_prefix(MESSAGE_PREFIX)?.split(':');
    Some((parts.next()?.parse().ok()?, parts.next()?.to_string(), parts.next()?.to_string()))
}

pub fn target_of(key: &str) -> Go {
    if key.starts_with(COMMITTED_PREFIX) {
        return Go::Verdicts;
    }
    if key.starts_with(MESSAGE_PREFIX) {
        return Go::Messages;
    }
    match key.split(':').next().unwrap_or_default() {
        "unanchored" | "anchor" => Go::Ledger,
        "publish" => Go::Studio,
        "engaged" => Go::Engaged,
        _ => Go::Nowhere,
    }
}


pub fn to_handle(key: &str) -> bool {
    !matches!(target_of(key), Go::Nowhere | Go::Messages)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub notified: Vec<String>,
}

pub fn book_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(NOTIFIED_FILE))
}

impl Book {
    pub fn waiting(&self) -> usize {
        self.notified.iter().filter(|k| to_handle(k)).count()
    }

    pub fn read(data: &Path, addr: &str) -> Option<Book> {
        let Some(path) = book_path(data, addr) else { return None };
        let raw = match galeed_store::local::read_opt(&path) {
            Ok(Some(r)) => r,
            Ok(None) => return Some(Book::default()),
            Err(_) => return None,
        };
        let v = json::read_open(&raw)?;
        if v.get(KEY_FORMAT) != Some(&Value::Int(FORMAT_VERSION)) {
            return None;
        }
        let Some(Value::Arr(list)) = v.get(KEY_DEADLINES) else { return None };
        Some(Book { notified: list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect() })
    }

    pub fn keep(&mut self, data: &Path, addr: &str, before: &[String]) -> Result<(), String> {
        let _turn = crate::kept::changing();
        let mut now = Book::read(data, addr).ok_or_else(|| NOTIFIED_FILE.to_string())?;
        now.notified.extend(self.notified.iter().filter(|k| !before.contains(k)).cloned());
        now.write(data, addr)?;
        *self = now;
        Ok(())
    }

    pub fn write(&self, data: &Path, addr: &str) -> Result<(), String> {
        let path = book_path(data, addr).ok_or_else(|| addr.to_string())?;
        if let Some(parent) = path.parent() {
            galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut names = self.notified.clone();
        names.sort();
        names.dedup();
        let v = Value::Obj(vec![
            (KEY_DEADLINES.to_string(), Value::Arr(names.into_iter().map(Value::Str).collect())),
            (KEY_FORMAT.to_string(), Value::Int(FORMAT_VERSION)),
        ]);
        galeed_store::local::write(&path, &json::canonical(&v).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
    }

    pub fn fresh(&mut self, key: &str) -> bool {
        if self.notified.iter().any(|k| k == key) {
            return false;
        }
        self.notified.push(key.to_string());
        true
    }

}

pub fn send_via(to: &crate::platform::desk::Notifier, note: &Note) -> Result<(), String> {
    crate::platform::desk::notify(to, &note.title, &note.body)
}


pub fn locked_note(what: &str, locked_line: &str) -> String {
    crate::lang::with_detail(what, locked_line)
}


pub fn gap_line(verb: crate::lang::Key, short: u64) -> String {
    crate::lang::fill1(verb, &short.to_string())
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub sent: usize,
    pub duplicates: usize,
    pub errors: Vec<String>,
}

pub fn run_via(book: &mut Book, notes: &[Note], to: &crate::platform::desk::Notifier) -> Sent {
    let mut out = Sent::default();
    for n in notes {
        if !book.fresh(&n.key) {
            out.duplicates += 1;
            continue;
        }
        match send_via(to, n) {
            Ok(()) => out.sent += 1,
            Err(e) => {
                book.notified.retain(|k| k != &n.key);
                out.errors.push(e);
            }
        }
    }
    out
}

pub const SEND_READ: crate::desk_task::Read = crate::desk_task::Read::NotifySend;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivered {
    Unread,
    Done { out: Sent, book: Book, unwritten: bool },
}

pub fn deliver(data: &Path, addr: &str, notes: &[Note], to: &crate::platform::desk::Notifier) -> Delivered {
    let Some(mut book) = Book::read(data, addr) else { return Delivered::Unread };
    let before = book.notified.clone();
    let out = run_via(&mut book, notes, to);
    let unwritten = out.sent > 0 && book.keep(data, addr, &before).is_err();
    Delivered::Done { out, book, unwritten }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-notify-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    const A: &str = "0x1111111111111111111111111111111111111111";

    #[test]
    fn one_deadline_is_only_ever_said_once() {
        let mut b = Book::default();
        assert!(b.fresh("deadline:case-7"), "头一遍说得出去");
        assert!(!b.fresh("deadline:case-7"), "第二遍不说");
        assert!(b.fresh("deadline:case-8"), "另一个期限是另一件事");
        assert_eq!(b.notified.len(), 2);
    }

    #[test]
    fn what_another_run_said_meanwhile_stays_said() {
        let d = tmp("beside");
        galeed_store::identity::bed(&d, A).unwrap();
        let mut mine = Book::read(&d, A).unwrap();
        let before = mine.notified.clone();
        mine.fresh("deadline:case-7");
        let mut other = Book::read(&d, A).unwrap();
        other.fresh("silence:case-8");
        other.keep(&d, A, &[]).unwrap();
        mine.keep(&d, A, &before).unwrap();
        assert_eq!(Book::read(&d, A).unwrap().notified, vec!["deadline:case-7".to_string(), "silence:case-8".to_string()], "victim: a reminder shown twice because the note of the first was written over");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_book_round_trips_and_refuses_a_version_it_does_not_know() {
        let d = tmp("book");
        galeed_store::identity::bed(&d, A).unwrap();
        let mut b = Book::default();
        b.fresh("deadline:case-7");
        b.write(&d, A).unwrap();
        let back = Book::read(&d, A).expect("读得回来");
        assert_eq!(back.notified, vec!["deadline:case-7".to_string()]);
        let path = book_path(&d, A).unwrap();
        std::fs::write(&path, json::canonical(&Value::Obj(vec![(KEY_FORMAT.to_string(), Value::Int(99))])).unwrap()).unwrap();
        assert!(Book::read(&d, A).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_book_is_an_empty_one_not_an_error() {
        let d = tmp("empty");
        assert_eq!(Book::read(&d, A), Some(Book::default()));
        assert!(Book::read(&d, "不是地址").is_none(), "地址形不合即答不出账");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_shortfall_is_an_action_with_the_number_in_it() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let verb = crate::lang::Key::ALL.into_iter().find(|k| crate::lang::both(*k).0.contains("{0}") && !crate::lang::both(*k).0.contains("{1}")).expect("一句一格的话");
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!(gap_line(verb, 3), crate::lang::both(verb).0.replace("{0}", "3"));
        assert!(gap_line(verb, 0).contains('0'), "零也是一个数,照写");
    }

    #[test]
    fn the_received_commit_notice_opens_the_verdict_page() {
        assert_eq!(target_of("committed:0xabc"), Go::Verdicts);
        assert_eq!(target_of("unanchored:3"), Go::Ledger);
        assert_eq!(target_of("publish:v2"), Go::Studio);
        assert_eq!(target_of("没有这一类"), Go::Nowhere);
    }

    #[test]
    fn the_rail_counts_only_the_rows_that_open_somewhere() {
        let b = Book { notified: vec!["committed:0xabc".into(), "withdraw:0x1:0x2:5".into(), "unanchored:3".into(), "silence:0x9".into()] };
        assert_eq!(b.waiting(), 2, "开得到一页的两行才数;右侧留空的两行不数");
        assert_eq!(b.notified.iter().filter(|k| to_handle(k)).count(), b.waiting());
    }

    #[test]
    fn the_locked_note_names_the_thing_it_held_back() {
        let line = locked_note("发锚", "已锁定,解锁后补齐");
        assert!(line.contains("发锚"), "说得出是哪一件");
        assert!(line.contains("已锁定"), "也说得出为什么");
    }
}
