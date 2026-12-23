use crate::ledger::{LedgerDir, Pile, Stored, Survey};
use crate::{EntryName, Trouble};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const LOCKED: &str = "local-locked";
pub const LOCKED_OUT: &str = "locked";
pub const LOCAL_SEAL: &str = "local-seal";
pub const SEAL_FAILED: &str = "seal-failed";
pub const CREATE_SEAL_FAILED: &str = "create-seal-failed";
pub const K_FILE: &str = "file";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub name: String,
    pub dir: bool,
    pub raw: bool,
}

pub trait Sealed: Send + Sync {
    fn root_of(&self, path: &Path) -> Option<PathBuf>;
    fn opened_root(&self) -> Option<PathBuf>;
    fn is_open(&self) -> bool;
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    fn write(&self, path: &Path, plain: &[u8]) -> io::Result<()>;
    fn write_onto(&self, path: &Path, seen: Option<&[u8]>, plain: &[u8]) -> io::Result<()>;
    fn list(&self, dir: &Path) -> io::Result<Vec<Child>>;
    fn is_file(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn create_dir_all(&self, dir: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
    fn remove_dir_all(&self, dir: &Path) -> io::Result<()>;
    fn seat_dir(&self, root: &Path, address: &str) -> Option<PathBuf>;
    fn machine_room(&self, root: &Path) -> Option<PathBuf>;
    fn seats(&self, root: &Path) -> Vec<String>;
    fn append(&self, dir: &Path, name: &EntryName, bytes: &[u8]) -> Result<Stored, Trouble>;
    fn pile(&self, dir: &Path) -> Result<Pile, Trouble>;
    fn survey(&self, dir: &Path) -> Result<Survey, Trouble>;
}

static SEALED: OnceLock<&'static dyn Sealed> = OnceLock::new();

pub fn install(s: &'static dyn Sealed) -> bool {
    SEALED.set(s).is_ok()
}

fn desk() -> Option<&'static dyn Sealed> {
    SEALED.get().copied()
}

static ON_READ: OnceLock<fn(&Path)> = OnceLock::new();

pub fn on_read(f: fn(&Path)) -> bool {
    ON_READ.set(f).is_ok()
}

fn asked(path: &Path) {
    if let Some(f) = ON_READ.get() {
        f(path);
    }
}

static ON_WRITE: OnceLock<fn(&Path)> = OnceLock::new();

pub fn on_write(f: fn(&Path)) -> bool {
    ON_WRITE.set(f).is_ok()
}

fn changed<T>(path: &Path, done: io::Result<T>) -> io::Result<T> {
    if let Some(f) = ON_WRITE.get() {
        f(path);
    }
    done
}

struct Turn {
    by: Option<std::thread::ThreadId>,
    deep: usize,
}

static TURN: std::sync::Mutex<Turn> = std::sync::Mutex::new(Turn { by: None, deep: 0 });
static FREE: std::sync::Condvar = std::sync::Condvar::new();

pub struct Changing(std::marker::PhantomData<*const ()>);

pub fn changing() -> Changing {
    let me = std::thread::current().id();
    let mut turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    while turn.by.is_some_and(|by| by != me) {
        turn = FREE.wait(turn).unwrap_or_else(std::sync::PoisonError::into_inner);
    }
    turn.by = Some(me);
    turn.deep += 1;
    Changing(std::marker::PhantomData)
}

impl Drop for Changing {
    fn drop(&mut self) {
        let mut turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        turn.deep -= 1;
        if turn.deep == 0 {
            turn.by = None;
            FREE.notify_one();
        }
    }
}

#[derive(Debug)]
pub struct Named(pub &'static str);

impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Named {}

pub fn named(name: &'static str) -> io::Error {
    let kind = if name == LOCKED { io::ErrorKind::PermissionDenied } else { io::ErrorKind::InvalidData };
    io::Error::new(kind, Named(name))
}

pub fn refusal_of(e: &io::Error) -> Option<&'static str> {
    if unread_of(e).is_some() {
        return Some(LOCAL_SEAL);
    }
    e.get_ref().and_then(|x| x.downcast_ref::<Named>()).map(|n| n.0)
}

#[derive(Debug)]
pub struct Unread(pub &'static str);

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{LOCAL_SEAL}: {}", self.0)
    }
}

impl std::error::Error for Unread {}

pub fn unread(word: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, Unread(word))
}

pub fn unread_of(e: &io::Error) -> Option<&'static str> {
    e.get_ref().and_then(|x| x.downcast_ref::<Unread>()).map(|u| u.0)
}

pub fn root_of(path: &Path) -> Option<PathBuf> {
    desk().and_then(|d| d.root_of(path))
}


fn sealed(path: &Path) -> Option<&'static dyn Sealed> {
    root_of(path).and_then(|_| desk())
}

pub fn is_open(root: &Path) -> bool {
    root_of(root).is_some_and(|r| desk().is_some_and(|d| d.is_open() && d.opened_root() == Some(r)))
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    asked(path);
    match sealed(path) {
        Some(d) => d.read(path),
        None => std::fs::read(path),
    }
}

pub fn read_opt(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn read_seen(path: &Path) -> io::Result<Option<(Vec<u8>, Vec<u8>)>> {
    Ok(read_opt(path)?.map(|b| (b.clone(), b)))
}

pub fn write(path: &Path, plain: &[u8]) -> io::Result<()> {
    let done = match sealed(path) {
        Some(d) => d.write(path, plain),
        None => path
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| crate::places::rewrite_private(path, plain)),
    };
    changed(path, done)
}

pub fn write_private(path: &Path, plain: &[u8]) -> io::Result<()> {
    write(path, plain)
}

pub fn write_onto(path: &Path, seen: Option<&[u8]>, plain: &[u8]) -> io::Result<()> {
    let done = match sealed(path) {
        Some(d) => d.write_onto(path, seen, plain),
        None => crate::places::rewrite_private_onto(path, seen, plain),
    };
    changed(path, done)
}

pub fn write_unless_same(path: &Path, plain: &[u8]) -> io::Result<bool> {
    if read_opt(path)?.as_deref() == Some(plain) {
        return Ok(false);
    }
    write(path, plain)?;
    Ok(true)
}

pub fn write_plain(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let done = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| crate::places::rewrite_onto(path, None, bytes));
    changed(path, done)
}

pub fn read_plain(path: &Path) -> io::Result<Vec<u8>> {
    asked(path);
    std::fs::read(path)
}

pub fn is_file(path: &Path) -> bool {
    asked(path);
    match sealed(path) {
        Some(d) => d.is_file(path),
        None => path.is_file(),
    }
}

pub fn is_dir(path: &Path) -> bool {
    asked(path);
    match sealed(path) {
        Some(d) => d.is_dir(path),
        None => path.is_dir(),
    }
}

pub fn exists(path: &Path) -> bool {
    is_file(path) || is_dir(path)
}

pub fn list(dir: &Path) -> io::Result<Vec<Child>> {
    asked(dir);
    let mut out = match sealed(dir) {
        Some(d) => d.list(dir)?,
        None => {
            let mut v = Vec::new();
            for e in std::fs::read_dir(dir)? {
                let e = e?;
                let ft = e.file_type()?;
                let name = e.file_name();
                v.push(Child { name: name.to_string_lossy().into_owned(), dir: ft.is_dir(), raw: name.to_str().is_none() || ft.is_symlink() });
            }
            v
        }
    };
    out.sort_by(|a, b| a.name.cmp(&b.name));
    
    Ok(out)
}

pub fn create_dir_all(dir: &Path) -> io::Result<()> {
    match sealed(dir) {
        Some(d) => d.create_dir_all(dir),
        None => std::fs::create_dir_all(dir),
    }
}

pub fn remove_file(path: &Path) -> io::Result<()> {
    let done = match sealed(path) {
        Some(d) => d.remove_file(path),
        None => std::fs::remove_file(path),
    };
    changed(path, done)
}

pub fn remove_dir_all(dir: &Path) -> io::Result<()> {
    let done = match sealed(dir) {
        Some(d) => d.remove_dir_all(dir),
        None => std::fs::remove_dir_all(dir),
    };
    changed(dir, done)
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    match (sealed(from), sealed(to)) {
        (None, None) => changed(from, changed(to, galeed_os::replace(from, to))),
        _ => {
            let plain = read(from)?;
            write(to, &plain)?;
            remove_file(from)
        }
    }
}

pub fn modified(path: &Path) -> io::Result<std::time::SystemTime> {
    asked(path);
    std::fs::metadata(path)?.modified()
}

pub fn len(path: &Path) -> io::Result<u64> {
    asked(path);
    Ok(std::fs::metadata(path)?.len())
}

pub fn seat_dir(root: &Path, address: &str) -> Option<Option<PathBuf>> {
    sealed(root).map(|d| d.seat_dir(root, address))
}

pub fn machine_room(root: &Path) -> Option<Option<PathBuf>> {
    sealed(root).map(|d| d.machine_room(root))
}

pub fn seats(root: &Path) -> Option<Vec<String>> {
    asked(root);
    sealed(root).map(|d| d.seats(root))
}

pub fn append(dir: &Path, name: &EntryName, bytes: &[u8]) -> Result<Stored, Trouble> {
    match sealed(dir) {
        Some(d) => d.append(dir, name, bytes),
        None => LedgerDir::open_or_create(dir)?.append(name, bytes),
    }
}

pub fn pile(dir: &Path) -> Result<Pile, Trouble> {
    asked(dir);
    match sealed(dir) {
        Some(d) => d.pile(dir),
        None => plain_pile(dir),
    }
}

fn plain_pile(dir: &Path) -> Result<Pile, Trouble> {
    LedgerDir::open(dir)?.pile()
}


pub fn survey(dir: &Path) -> Result<Survey, Trouble> {
    asked(dir);
    match sealed(dir) {
        Some(d) => d.survey(dir),
        None => LedgerDir::open(dir)?.survey(),
    }
}
