use galeed::json::{self, Value};
use std::path::Path;

pub const UNREADABLE: &str = "kept-unreadable";

#[cfg(test)]
thread_local! {
    pub static LOADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
    static HELD: std::cell::RefCell<Option<Vec<(std::path::PathBuf, Result<Option<Value>, String>)>>> = const { std::cell::RefCell::new(None) };
}

pub fn hold() {
    galeed_store::local::on_write(let_go);
    HELD.with(|h| {
        let mut h = h.borrow_mut();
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
        HELD.with(|h| *h.borrow_mut() = None);
        HELD_ANY.with(|h| h.borrow_mut().clear());
    }
}

#[cfg(test)]
pub fn holding() -> Holding {
    hold();
    Holding
}

fn let_go(path: &Path) {
    HELD.with(|h| {
        if let Some(held) = h.borrow_mut().as_mut() {
            held.retain(|(p, _)| !p.starts_with(path));
        }
    });
}

#[cfg(test)]
thread_local! {
    pub static DISK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    pub static DISK_WHERE: std::cell::RefCell<Option<Option<String>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn count_disk() {
    let _ = galeed_store::local::on_read(|| {
        DISK.with(|n| n.set(n.get() + 1));
        DISK_WHERE.with(|w| {
            if let Some(at @ None) = w.borrow_mut().as_mut() {
                *at = Some(std::backtrace::Backtrace::force_capture().to_string());
            }
        });
    });
}

#[cfg(test)]
thread_local! {
    pub static FORGETS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn forget() {
    #[cfg(test)]
    FORGETS.with(|n| n.set(n.get() + 1));
    HELD.with(|h| {
        if let Some(v) = h.borrow_mut().as_mut() {
            v.clear();
        }
    });
    HELD_ANY.with(|h| h.borrow_mut().clear());
}

thread_local! {
    static HELD_ANY: std::cell::RefCell<Vec<(&'static str, String, Box<dyn std::any::Any>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn held<T: Clone + 'static>(kind: &'static str, key: &str, ask: impl FnOnce() -> T) -> T {
    if HELD.with(|h| h.borrow().is_none()) {
        return ask();
    }
    if let Some(v) = HELD_ANY.with(|h| h.borrow().iter().find(|(k, q, _)| *k == kind && q == key).and_then(|(_, _, b)| b.downcast_ref::<T>().cloned())) {
        return v;
    }
    let v = ask();
    HELD_ANY.with(|h| h.borrow_mut().push((kind, key.to_string(), Box::new(v.clone()))));
    v
}

pub fn forget_kind(kind: &'static str) {
    HELD_ANY.with(|h| h.borrow_mut().retain(|(k, _, _)| *k != kind));
}

pub fn load(path: Option<&Path>) -> Result<Option<Value>, String> {
    let Some(path) = path else { return Ok(None) };
    if let Some(got) = HELD.with(|h| h.borrow().as_ref().and_then(|v| v.iter().find(|(p, _)| p == path).map(|(_, r)| r.clone()))) {
        return got;
    }
    #[cfg(test)]
    LOADS.with(|n| n.set(n.get() + 1));
    let got = match galeed_store::local::read(path) {
        Ok(raw) => json::read_open(&raw).map(Some).ok_or_else(|| UNREADABLE.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(said_of(&e)),
    };
    HELD.with(|h| {
        if let Some(v) = h.borrow_mut().as_mut() {
            v.push((path.to_path_buf(), got.clone()));
        }
    });
    got
}

pub fn said_of(e: &std::io::Error) -> String {
    match galeed_store::local::unread_of(e) {
        Some(w) => crate::lang::with_detail(galeed_store::local::LOCAL_SEAL, format!("{}.{w}", galeed_store::local::LOCAL_SEAL)),
        None => galeed_store::local::refusal_of(e).unwrap_or(UNREADABLE).to_string(),
    }
}

pub fn rewrite(path: &Path, v: &Value) -> Result<(), String> {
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
        rewrite(&p, &Value::Int(1)).unwrap();
        assert_eq!(load(Some(&p)), Ok(Some(Value::Int(1))));
        std::fs::write(&p, b"{\"rows\":[").unwrap();
        assert_eq!(load(Some(&p)), Err(UNREADABLE.to_string()), "在而读不成不与还没有同值");
        assert_eq!(rewrite(&p, &Value::Int(2)), Err(UNREADABLE.to_string()));
        assert_eq!(std::fs::read(&p).unwrap(), b"{\"rows\":[", "读不懂的档一个字节也不动");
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
