use std::io::Write;
use std::path::Path;

pub const E_UNMARKED: &str = "received-unmarked";

pub enum Unplaced {
    Exists,
    Unwritten(std::io::Error),
    Unmarked(std::io::Error),
}

pub fn place(at: &Path, bytes: &[u8]) -> Result<(), Unplaced> {
    drop(galeed_os::owner_only(galeed_os::Options::new().write(true).create_new(true)).open(at).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { Unplaced::Exists } else { Unplaced::Unwritten(e) })?);
    let done = mark(at).map_err(Unplaced::Unmarked).and_then(|()| write(at, bytes).map_err(Unplaced::Unwritten));
    if done.is_err() {
        let _ = std::fs::remove_file(at);
    }
    done
}

fn mark(at: &Path) -> std::io::Result<()> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    fails::on_mark().and_then(|()| galeed_os::from_outside(at, now))
}


fn write(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = galeed_os::Options::new().write(true).open(at)?;
    let (first, rest) = bytes.split_at(bytes.len() / 2);
    f.write_all(first).and_then(|()| fails::on_write()).and_then(|()| f.write_all(rest)).and_then(|()| f.sync_all())
}

#[cfg(not(test))]
mod fails {
    pub fn on_mark() -> std::io::Result<()> {
        Ok(())
    }

    pub fn on_write() -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
pub mod fails {
    use std::cell::Cell;

    pub const WRITE_AT: &str = "GALEED_RECEIVED_WRITE_FAILS_AT";
    pub const MARK_AT: &str = "GALEED_RECEIVED_MARK_FAILS_AT";

    fn given(name: &str) -> u64 {
        std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(0)
    }

    thread_local! {
        static WRITE: Cell<u64> = Cell::new(given(WRITE_AT));
        static MARK: Cell<u64> = Cell::new(given(MARK_AT));
    }

    pub fn at(write: u64, mark: u64) {
        WRITE.with(|c| c.set(write));
        MARK.with(|c| c.set(mark));
    }

    fn due(left: &'static std::thread::LocalKey<Cell<u64>>) -> std::io::Result<()> {
        let n = left.with(|c| c.replace(c.get().saturating_sub(1)));
        if n == 1 { Err(std::io::Error::from(std::io::ErrorKind::StorageFull)) } else { Ok(()) }
    }

    pub fn on_mark() -> std::io::Result<()> {
        due(&MARK)
    }

    pub fn on_write() -> std::io::Result<()> {
        due(&WRITE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gl-received-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_file_put_down_for_the_user_says_it_came_from_outside_whatever_its_name() {
        let d = folder("mark");
        for name in ["合同.txt", "运行我.command", "没有扩展名"] {
            let at = d.join(name);
            assert!(place(&at, b"#!/bin/sh\n").is_ok());
            assert_eq!(std::fs::read(&at).unwrap(), b"#!/bin/sh\n");
            assert!(galeed_os::is_from_outside(&at).unwrap(), "victim: a judge who double-clicks a program sent to him and is asked nothing: {name}");
        }
        assert!(matches!(place(&d.join("合同.txt"), b"other"), Err(Unplaced::Exists)));
        assert_eq!(std::fs::read(d.join("合同.txt")).unwrap(), b"#!/bin/sh\n", "a file already there is left as it was");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_cannot_be_marked_or_written_whole_is_not_left_there() {
        let d = folder("fails");
        let at = d.join("a.pdf");
        fails::at(1, 0);
        assert!(matches!(place(&at, b"0123456789"), Err(Unplaced::Unwritten(_))) && !at.exists(), "victim: a judge who opens half a file");
        {
            fails::at(0, 1);
            assert!(matches!(place(&at, b"0123456789"), Err(Unplaced::Unmarked(_))) && !at.exists(), "one that opens with nothing asked is not kept");
        }
        fails::at(2, 0);
        assert!(place(&at, b"0123456789").is_ok() && matches!(place(&d.join("b.pdf"), b"x"), Err(Unplaced::Unwritten(_))), "the second write is the one that fails");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        fails::at(0, 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
