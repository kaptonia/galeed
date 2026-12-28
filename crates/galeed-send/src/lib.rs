#![forbid(unsafe_code)]

pub mod agree;
pub mod behind;
pub mod batch;
pub mod checked;
pub mod fingerprint;
pub mod gate;
pub mod keep;
pub mod node;
pub mod scanx;
pub mod sent;
pub mod shut;

pub use galeed_chain::trouble::{node_said, said, Code, Trouble, Why};

#[derive(Clone, PartialEq, Debug)]
pub enum Refused {
    KeyHasCode(String),
    EntryMissing(String),
    Sent(Trouble),
}

impl Refused {
    pub fn code(&self) -> &'static str {
        match self {
            Refused::KeyHasCode(_) => "KEY_HAS_CODE",
            Refused::EntryMissing(_) => "ENTRY_MISSING",
            Refused::Sent(t) => t.code.as_str(),
        }
    }

    pub fn tail(&self) -> String {
        match self {
            Refused::KeyHasCode(tail) | Refused::EntryMissing(tail) => tail.clone(),
            Refused::Sent(t) => said(&t.why),
        }
    }
}

impl From<Trouble> for Refused {
    fn from(t: Trouble) -> Refused {
        Refused::Sent(t)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note {
    Stage(u8),
    Balance,
}

pub trait End {
    type Fail: From<Trouble> + From<galeed_seal::Trouble>;
    fn code_of(f: &Self::Fail) -> Option<String>;
    fn put_out(f: Self::Fail, tx: &str) -> Self::Fail;
    fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Self::Fail>;
    fn write_queue(&self, q: &galeed_seal::queue::Queue) -> Result<(), Self::Fail>;
    fn pile(&self) -> Result<Vec<Vec<u8>>, Self::Fail>;
    fn behind(&self, lacks: &[String]) -> Self::Fail;
    fn unread(&self, f: Self::Fail) -> Self::Fail;
    fn unread_on(&self, chains: &[u64], f: Self::Fail) -> Self::Fail {
        let _ = chains;
        self.unread(f)
    }
    fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Self::Fail>;
    fn lift(&self) -> Result<(), Self::Fail>;
    fn machine(&self) -> Result<std::path::PathBuf, Self::Fail>;
    fn sent_beside(&self) -> Vec<galeed_chain::nonce::Own> {
        Vec::new()
    }
    fn tail(&self) -> Result<(), Self::Fail> {
        Ok(())
    }
    fn note(&self, _n: Note) {}
    fn witnessed(&self, _single: bool) -> Result<(), Self::Fail> {
        Ok(())
    }
    fn checked(&self, read: &mut dyn FnMut(Option<&dyn galeed_chain::endpoints::Record>)) {
        read(None)
    }
}

pub trait Facts {
    fn known(&self) -> galeed_chain::scan::Known;
    fn known_single(&self) -> galeed_chain::scan::Known {
        self.known()
    }
    fn add(&self, runs: &[(Vec<u64>, galeed_chain::scan::Sightings)], thin: &[u64]);
}

type Added = (Vec<(Vec<u64>, galeed_chain::scan::Sightings)>, Vec<u64>);

pub struct Collected {
    known: galeed_chain::scan::Known,
    single: galeed_chain::scan::Known,
    added: std::sync::Mutex<Vec<Added>>,
}

impl Collected {
    pub fn of(f: &dyn Facts) -> Collected {
        Collected { known: f.known(), single: f.known_single(), added: std::sync::Mutex::new(Vec::new()) }
    }

    pub fn replay(&self, f: &dyn Facts) {
        let added = std::mem::take(&mut *self.added.lock().unwrap_or_else(|e| e.into_inner()));
        for (runs, thin) in added {
            f.add(&runs, &thin);
        }
    }
}

impl Facts for Collected {
    fn known(&self) -> galeed_chain::scan::Known {
        self.known.clone()
    }
    fn known_single(&self) -> galeed_chain::scan::Known {
        self.single.clone()
    }
    fn add(&self, runs: &[(Vec<u64>, galeed_chain::scan::Sightings)], thin: &[u64]) {
        self.added.lock().unwrap_or_else(|e| e.into_inner()).push((runs.to_vec(), thin.to_vec()));
    }
}

pub struct Bare;

impl Facts for Bare {
    fn known(&self) -> galeed_chain::scan::Known {
        galeed_chain::scan::Known::default()
    }
    fn add(&self, _runs: &[(Vec<u64>, galeed_chain::scan::Sightings)], _thin: &[u64]) {}
}
