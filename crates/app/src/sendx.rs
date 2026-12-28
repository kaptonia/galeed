use crate::fault::Fault;
use crate::home::Home;
use crate::queue::Kept;

pub struct Desk {
    home: Home,
    writer: bool,
}

impl Desk {
    pub fn open(root: &std::path::Path) -> Result<Desk, Fault> {
        crate::chainx::speak();
        Ok(Desk { home: Home::open(root)?, writer: false })
    }

    pub fn of(home: &Home) -> Desk {
        crate::chainx::speak();
        Desk { home: Home::bare(home.root().to_path_buf()), writer: false }
    }
}

pub fn write_gates(root: &std::path::Path) -> Result<(), Fault> {
    galeed_send::shut::check(&Desk::open(root)?)
}

pub use galeed_send::shut::standing as mark_standing;

pub fn lift_met(root: &std::path::Path) -> Result<(), Fault> {
    let mut d = Desk::open(root)?;
    d.writer = true;
    galeed_send::shut::lift(&d)
}

impl galeed_send::End for Desk {
    type Fail = Fault;

    fn code_of(f: &Fault) -> Option<String> {
        f.which().map(|k| k.as_str().to_string())
    }

    fn put_out(f: Fault, tx: &str) -> Fault {
        f.sent_out(tx.to_string())
    }

    fn read_queue(&self) -> Result<crate::queue::Queue, Fault> {
        crate::queue::Queue::read(&self.home)
    }

    fn write_queue(&self, q: &crate::queue::Queue) -> Result<(), Fault> {
        q.write(&self.home)
    }

    fn pile(&self) -> Result<Vec<Vec<u8>>, Fault> {
        Ok(self.home.ledger()?.pile()?.items)
    }

    fn behind(&self, lacks: &[String]) -> Fault {
        let state = crate::restorex::State::lacking(lacks);
        match crate::restorex::write(&self.home, &state) {
            Ok(()) => crate::restorex::fault(&state).worded(Some(crate::lang::Key::ExitBehind), Some(crate::lang::Key::ExitBehindSay)),
            Err(f) => f,
        }
    }

    fn unread(&self, f: Fault) -> Fault {
        if f.which() == Some(crate::fault::Known::Broken) {
            return f;
        }
        f.worded(None, Some(crate::lang::Key::ExitRetryLater))
    }

    fn witnessed(&self, single: bool) -> Result<(), Fault> {
        crate::exit::witnessed_at(&format!("send:{}", self.home.root().display()), single).map_err(|r| r.as_family())
    }

    fn mark(&self) -> Result<Option<crate::restorex::State>, Fault> {
        crate::restorex::read(&self.home)
    }

    fn lift(&self) -> Result<(), Fault> {
        if self.writer {
            crate::restorex::clear(&self.home)?;
        }
        Ok(())
    }

    fn checked(&self, read: &mut dyn FnMut(Option<&dyn galeed_chain::endpoints::Record>)) {
        let record = crate::checked::Checked::at_home(self.home.root());
        read(Some(&record));
        record.save_said();
    }

    fn machine(&self) -> Result<std::path::PathBuf, Fault> {
        crate::home::machine_dir()
    }

    fn sent_beside(&self) -> Vec<galeed_chain::nonce::Own> {
        let sent = crate::home::machine_dir().map(|m| galeed_cli::net::sent_from(&m)).unwrap_or_default();
        sent.into_iter().chain(galeed_cli::net::queued()).collect()
    }

    fn note(&self, n: galeed_send::Note) {
        match n {
            galeed_send::Note::Stage(at) => crate::task::stage_at(crate::task::Kind::Anchor, at),
            galeed_send::Note::Balance => crate::trace::mark(crate::feature::Feature::H4),
        }
    }
}

pub mod record {
    use crate::fault::Fault;
    pub use galeed_send::checked::{forget_logs_in, hold_at, is_logs, logs_file, DIR, LOGS};

    pub struct Desk;

    impl galeed_send::checked::FailSaid for Fault {
        fn said(&self) -> String {
            self.raw()
        }
        fn locked(&self) -> bool {
            self.which() == Some(crate::fault::Known::Locked)
        }
    }

    impl galeed_send::checked::Room for Desk {
        type Fail = Fault;

        fn read(&self, file: &str) -> Option<Vec<u8>> {
            let p = crate::home::machine_dir().ok()?.join(DIR).join(file);
            crate::local::read(&p, crate::local::Doc::Checked).ok().flatten()
        }

        fn put(&self, file: &str, plain: &[u8]) -> Result<(), Fault> {
            let machine = crate::home::machine_dir()?;
            crate::task::aside(|| crate::local::put(&machine.join(DIR), file, crate::local::Doc::Checked, plain))
        }

        fn hold(&self, file: &str) -> Option<galeed_os::LockFile> {
            hold_at(&crate::home::machine_dir().ok()?.join(DIR), file)
        }

        fn files(&self) -> Vec<String> {
            crate::home::machine_dir().map(|m| galeed_send::checked::files_in(&m.join(DIR))).unwrap_or_default()
        }

        fn remove(&self, file: &str) {
            if let Ok(m) = crate::home::machine_dir() {
                let _ = std::fs::remove_file(m.join(DIR).join(file));
            }
        }
    }

    pub fn settled_keeper() -> std::sync::Arc<dyn galeed_chain::settled::Keep> {
        match key_now() {
            Some(key) => std::sync::Arc::new(KeptAt { key, logs: galeed_send::checked::Logs(Desk) }),
            None => std::sync::Arc::new(galeed_send::checked::Logs(Desk)),
        }
    }

    fn key_now() -> Option<[u8; 32]> {
        crate::keybox::local_key().ok().map(|k| galeed::cryptox::sha256(k.bytes()))
    }

    struct KeptAt {
        key: [u8; 32],
        logs: galeed_send::checked::Logs<Desk>,
    }

    impl KeptAt {
        fn moved(&self) -> bool {
            key_now().is_some_and(|k| k != self.key)
        }
    }

    impl galeed_chain::settled::Keep for KeptAt {
        fn load(&self, part: &str) -> Option<Vec<u8>> {
            if self.moved() {
                return None;
            }
            galeed_chain::settled::Keep::load(&self.logs, part)
        }

        fn save(&self, part: &str, plain: &[u8]) -> Result<(), galeed_chain::settled::Unkept> {
            if self.moved() {
                return Err(galeed_chain::settled::Unkept::KeyChanged);
            }
            galeed_chain::settled::Keep::save(&self.logs, part, plain)
        }

        fn parts(&self) -> Vec<String> {
            galeed_chain::settled::Keep::parts(&self.logs)
        }

        fn hold(&self) -> Option<Box<dyn std::any::Any>> {
            galeed_chain::settled::Keep::hold(&self.logs)
        }

        fn public(&self) -> bool {
            galeed_chain::settled::Keep::public(&self.logs)
        }
    }

    pub fn bare_keeper(machine: std::path::PathBuf) -> std::sync::Arc<dyn galeed_chain::settled::Keep> {
        std::sync::Arc::new(galeed_send::checked::Logs(galeed_send::checked::Plain(machine)))
    }
}

pub fn forget_sent_logs(machine: &std::path::Path) -> Result<bool, crate::fault::Fault> {
    galeed_send::sent::forget_logs(machine).map_err(|e| crate::fault::classify(&e, &machine.join(galeed_send::sent::DIR).display().to_string()))
}
