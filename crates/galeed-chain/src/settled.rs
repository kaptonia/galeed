use std::sync::Arc;

pub use zikaron_anchor::settled::*;

pub const FORM: &str = "galeed.settled-logs/2";

fn renamed(part: &[u8], from: &str, to: &str) -> Vec<u8> {
    let (from, to) = (format!("\"form\":\"{from}\""), format!("\"form\":\"{to}\""));
    match part.windows(from.len()).position(|w| w == from.as_bytes()) {
        Some(at) => [&part[..at], to.as_bytes(), &part[at + from.len()..]].concat(),
        None => part.to_vec(),
    }
}

struct Lent<'a>(&'a dyn Keep);

impl Keep for Lent<'_> {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.load(part).map(|held| renamed(&held, FORM, zikaron_anchor::settled::FORM))
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        self.0.save(part, &renamed(plain, zikaron_anchor::settled::FORM, FORM))
    }
    fn parts(&self) -> Vec<String> {
        self.0.parts()
    }
    fn hold(&self) -> Option<Box<dyn std::any::Any>> {
        self.0.hold()
    }
    fn public(&self) -> bool {
        self.0.public()
    }
}

pub fn read_whole(k: &dyn Keep) -> Book {
    zikaron_anchor::settled::read_whole(&Lent(k))
}

struct Named(Arc<dyn Keep>);

impl Keep for Named {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        Lent(&*self.0).load(part)
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        Lent(&*self.0).save(part, plain)
    }
    fn parts(&self) -> Vec<String> {
        self.0.parts()
    }
    fn hold(&self) -> Option<Box<dyn std::any::Any>> {
        self.0.hold()
    }
    fn public(&self) -> bool {
        self.0.public()
    }
}

pub(crate) fn named(keeper: Arc<dyn Keep>) -> Arc<dyn Keep> {
    Arc::new(Named(keeper))
}
