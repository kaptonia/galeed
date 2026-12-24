use galeed::json::{self, Value};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

pub const UNREADABLE: &str = "kept-unreadable";

#[cfg(test)]
thread_local! {
    pub static LOADS: Cell<usize> = const { Cell::new(0) };
}

type Doc = Result<Option<Value>, String>;

struct Asked {
    kind: &'static str,
    key: String,
    read: Vec<PathBuf>,
    said: Box<dyn std::any::Any>,
}

thread_local! {
    static HELD: RefCell<Option<Vec<(PathBuf, Doc)>>> = const { RefCell::new(None) };
    static HELD_ANY: RefCell<Vec<Asked>> = const { RefCell::new(Vec::new()) };
    static READING: RefCell<Vec<Vec<PathBuf>>> = const { RefCell::new(Vec::new()) };
    static FOLLOWED: Cell<u64> = const { Cell::new(0) };
}

#[derive(Clone)]
enum Change {
    File(PathBuf),
    Kind(&'static str),
}

struct Changes {
    dropped: u64,
    list: VecDeque<Change>,
}

const CHANGES_KEPT: usize = 4096;

static CHANGES: Mutex<Changes> = Mutex::new(Changes { dropped: 0, list: VecDeque::new() });
static MADE: AtomicU64 = AtomicU64::new(0);

fn tell(c: Change) {
    let mut all = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
    if all.list.len() == CHANGES_KEPT {
        all.list.pop_front();
        all.dropped += 1;
    }
    all.list.push_back(c);
    MADE.store(all.dropped + all.list.len() as u64, Ordering::Release);
}

fn follow() -> u64 {
    let from = FOLLOWED.get();
    if MADE.load(Ordering::Acquire) == from {
        return from;
    }
    let (made, fresh) = {
        let all = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = from.checked_sub(all.dropped).map(|n| all.list.iter().skip(n as usize).cloned().collect::<Vec<Change>>());
        (all.dropped + all.list.len() as u64, fresh)
    };
    FOLLOWED.set(made);
    match fresh {
        Some(changes) => changes.iter().for_each(let_go),
        None => clear(),
    }
    made
}

fn let_go(c: &Change) {
    match c {
        Change::File(path) => {
            HELD.with_borrow_mut(|h| {
                if let Some(held) = h.as_mut() {
                    held.retain(|(p, _)| !p.starts_with(path));
                }
            });
            HELD_ANY.with_borrow_mut(|h| h.retain(|a| !a.read.iter().any(|p| p.starts_with(path) || path.starts_with(p))));
        }
        Change::Kind(kind) => HELD_ANY.with_borrow_mut(|h| h.retain(|a| a.kind != *kind)),
    }
}

fn clear() {
    HELD.with_borrow_mut(|h| {
        if let Some(v) = h.as_mut() {
            v.clear();
        }
    });
    HELD_ANY.with_borrow_mut(Vec::clear);
}

fn wrote(path: &Path) {
    tell(Change::File(path.to_path_buf()));
    for (p, n) in WATCHED.lock().unwrap_or_else(PoisonError::into_inner).iter_mut() {
        if p.starts_with(path) || path.starts_with(&*p) {
            *n += 1;
        }
    }
}

static WATCHED: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(Vec::new());

pub fn writes_of(path: &Path) -> u64 {
    let mut all = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    match all.iter().find(|(p, _)| p == path) {
        Some((_, n)) => *n,
        None => {
            all.push((path.to_path_buf(), 0));
            0
        }
    }
}

fn read_here(path: &Path) {
    READING.with_borrow_mut(|r| {
        if let Some(now) = r.last_mut().filter(|now| !now.iter().any(|p| p == path)) {
            now.push(path.to_path_buf());
        }
    });
}

pub(crate) fn leans_on(path: &Path) {
    read_here(path);
}

fn on_disk(path: &Path) {
    read_here(path);
    #[cfg(test)]
    counted();
}

struct Reading;

impl Reading {
    fn begin() -> Reading {
        READING.with_borrow_mut(|r| r.push(Vec::new()));
        Reading
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        let read = READING.with_borrow_mut(Vec::pop).unwrap_or_default();
        read.iter().for_each(|p| read_here(p));
    }
}

pub fn hold() {
    galeed_store::local::on_write(wrote);
    galeed_store::local::on_read(on_disk);
    HELD.with_borrow_mut(|h| {
        if h.is_none() {
            *h = Some(Vec::new());
        }
    });
}

#[cfg(test)]
pub struct Holding;

#[cfg(test)]
impl Drop for Holding {
    fn drop(&mut self) {
        HELD.with_borrow_mut(|h| *h = None);
        HELD_ANY.with_borrow_mut(Vec::clear);
    }
}

#[cfg(test)]
pub fn holding() -> Holding {
    hold();
    Holding
}

#[cfg(test)]
thread_local! {
    pub static DISK: Cell<usize> = const { Cell::new(0) };
    pub static DISK_WHERE: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    pub static FORGETS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub fn count_disk() {
    let _ = galeed_store::local::on_read(on_disk);
}

#[cfg(test)]
fn counted() {
    DISK.with(|n| n.set(n.get() + 1));
    DISK_WHERE.with(|w| {
        if let Some(at @ None) = w.borrow_mut().as_mut() {
            *at = Some(std::backtrace::Backtrace::force_capture().to_string());
        }
    });
}

pub fn forget() {
    #[cfg(test)]
    FORGETS.with(|n| n.set(n.get() + 1));
    clear();
}

fn holds() -> bool {
    HELD.with_borrow(Option::is_some)
}

pub fn held<T: Clone + 'static>(kind: &'static str, key: &str, ask: impl FnOnce() -> T) -> T {
    if !holds() {
        return ask();
    }
    let at = follow();
    let got = HELD_ANY.with_borrow(|h| h.iter().find(|a| a.kind == kind && a.key == key).and_then(|a| Some((a.said.downcast_ref::<T>()?.clone(), a.read.clone()))));
    if let Some((said, read)) = got {
        read.iter().for_each(|p| read_here(p));
        return said;
    }
    let reading = Reading::begin();
    let said = ask();
    let read = READING.with_borrow(|r| r.last().cloned()).unwrap_or_default();
    drop(reading);
    if FOLLOWED.get() == at {
        HELD_ANY.with_borrow_mut(|h| h.push(Asked { kind, key: key.to_string(), read, said: Box::new(said.clone()) }));
    }
    said
}

pub fn forget_kind(kind: &'static str) {
    tell(Change::Kind(kind));
}

pub fn from_disk(path: &Path) -> Doc {
    match galeed_store::local::read(path) {
        Ok(raw) => json::read_open(&raw).map(Some).ok_or_else(|| UNREADABLE.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(said_of(&e)),
    }
}

pub fn load(path: Option<&Path>) -> Doc {
    let Some(path) = path else { return Ok(None) };
    let at = follow();
    if let Some(got) = HELD.with_borrow(|h| h.as_ref().and_then(|v| v.iter().find(|(p, _)| p == path).map(|(_, r)| r.clone()))) {
        read_here(path);
        return got;
    }
    #[cfg(test)]
    LOADS.with(|n| n.set(n.get() + 1));
    let got = from_disk(path);
    HELD.with_borrow_mut(|h| {
        if let Some(v) = h.as_mut().filter(|_| FOLLOWED.get() == at) {
            v.push((path.to_path_buf(), got.clone()));
        }
    });
    got
}

pub use galeed_store::local::{changing, Changing};

pub fn said_of(e: &std::io::Error) -> String {
    match galeed_store::local::unread_of(e) {
        Some(w) => crate::lang::with_detail(galeed_store::local::LOCAL_SEAL, format!("{}.{w}", galeed_store::local::LOCAL_SEAL)),
        None => galeed_store::local::refusal_of(e).unwrap_or(UNREADABLE).to_string(),
    }
}

pub fn rewrite(_turn: &Changing, path: &Path, v: &Value) -> Result<(), String> {
    load(Some(path))?;
    if let Some(parent) = path.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    galeed_store::local::write(path, &json::canonical(v).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_readable_and_unreadable_are_three_states_and_the_unreadable_one_is_never_overwritten() {
        let d = std::env::temp_dir().join(format!("kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("book.json");
        assert_eq!(load(Some(&p)), Ok(None), "不在即还没有");
        rewrite(&changing(), &p, &Value::Int(1)).unwrap();
        assert_eq!(load(Some(&p)), Ok(Some(Value::Int(1))));
        std::fs::write(&p, b"{\"rows\":[").unwrap();
        assert_eq!(load(Some(&p)), Err(UNREADABLE.to_string()), "在而读不成不与还没有同值");
        assert_eq!(rewrite(&changing(), &p, &Value::Int(2)), Err(UNREADABLE.to_string()));
        assert_eq!(std::fs::read(&p).unwrap(), b"{\"rows\":[", "读不懂的档一个字节也不动");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn elsewhere<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|s| s.spawn(f).join()).expect("the other thread")
    }

    #[test]
    fn a_file_written_on_another_thread_is_read_anew_on_every_thread_that_holds_it() {
        let d = std::env::temp_dir().join(format!("kept-threads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (p, q) = (d.join("book.json"), d.join("beside.json"));
        let _held = holding();
        galeed_store::local::write(&p, b"1").unwrap();
        galeed_store::local::write(&q, b"7").unwrap();
        let asks = Cell::new(0);
        let word = || held("kept.test.word", "", || {
            asks.set(asks.get() + 1);
            load(Some(&p)).unwrap()
        });
        assert_eq!((load(Some(&p)), word()), (Ok(Some(Value::Int(1))), Some(Value::Int(1))));
        elsewhere(|| galeed_store::local::write(&p, b"2").unwrap());
        assert_eq!(load(Some(&p)), Ok(Some(Value::Int(2))), "victim: a script whose rename is answered ok and read back as the old name");
        assert_eq!(word(), Some(Value::Int(2)), "an answer worked out from that file goes with it");
        let before = asks.get();
        elsewhere(|| galeed_store::local::write(&q, b"8").unwrap());
        assert_eq!((word(), asks.get()), (Some(Value::Int(2)), before), "a file it never read leaves it held");
        elsewhere(|| forget_kind("kept.test.word"));
        assert_eq!((word(), asks.get()), (Some(Value::Int(2)), before + 1), "forgotten by name on another thread: asked again");
        for n in 0..CHANGES_KEPT as u64 + 8 {
            tell(Change::Kind(if n == 0 { "kept.test.word" } else { "kept.test.other" }));
        }
        assert_eq!((word(), asks.get()), (Some(Value::Int(2)), before + 2), "further behind than the list goes back: everything asked again");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_watched_file_counts_the_writes_made_to_it_on_any_thread_and_no_others() {
        let d = std::env::temp_dir().join(format!("kept-writes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (p, q) = (d.join("book.json"), d.join("beside.json"));
        let _held = holding();
        assert_eq!(writes_of(&p), 0);
        elsewhere(|| galeed_store::local::write(&p, b"1").unwrap());
        let one = writes_of(&p);
        assert!(one > 0, "victim: a judge whose list still says not received after the pack was taken in from a folder");
        galeed_store::local::write(&q, b"1").unwrap();
        forget();
        assert_eq!(writes_of(&p), one, "another file, or letting go of what is held, asks nothing again");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_change_made_while_a_file_is_read_is_not_covered_by_the_older_reading() {
        let d = std::env::temp_dir().join(format!("kept-midway-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("book.json");
        let _held = holding();
        galeed_store::local::write(&p, b"1").unwrap();
        let first = held("kept.test.midway", "", || {
            let was = load(Some(&p)).unwrap();
            elsewhere(|| galeed_store::local::write(&p, b"2").unwrap());
            let _ = load(Some(&p));
            was
        });
        assert_eq!(first, Some(Value::Int(1)));
        assert_eq!(held("kept.test.midway", "", || load(Some(&p)).unwrap()), Some(Value::Int(2)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_threads_that_each_read_then_write_lose_no_change() {
        let d = std::env::temp_dir().join(format!("kept-turns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("count.json");
        let add = || {
            for _ in 0..40 {
                let turn = changing();
                let _again = changing();
                let n = match load(Some(&p)).unwrap() {
                    Some(Value::Int(n)) => n,
                    _ => 0,
                };
                rewrite(&turn, &p, &Value::Int(n + 1)).unwrap();
            }
        };
        std::thread::scope(|s| {
            s.spawn(|| {
                let _held = holding();
                add();
            });
            s.spawn(add);
            s.spawn(add);
        });
        assert_eq!(from_disk(&p), Ok(Some(Value::Int(120))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_book_changed_beside_rewrite_is_let_go_on_the_window_thread() {
        let d = std::env::temp_dir().join(format!("kept-letgo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("room").join("book.json");
        let _held = holding();
        assert_eq!(load(Some(&p)), Ok(None), "持住「还没有」");
        galeed_store::local::write(&p, b"1").unwrap();
        assert_eq!(load(Some(&p)), Ok(Some(Value::Int(1))), "直写之后本线程读到新份");
        galeed_store::local::write_onto(&p, Some(b"1"), b"2").unwrap();
        assert_eq!(load(Some(&p)), Ok(Some(Value::Int(2))), "照读改写之后读到新份");
        galeed_store::local::remove_dir_all(&d.join("room")).unwrap();
        assert_eq!(load(Some(&p)), Ok(None), "整间删掉之后读作还没有");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent<T> {
    pub draft: Box<T>,
    pub disk: Option<T>,
}

impl<T: PartialEq> Sent<T> {
    pub fn stands(&self, now: &Option<T>) -> bool {
        *now == self.disk
    }
}
