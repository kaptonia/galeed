use crate::fault::{Fault, Known};
use crate::home::{Home, Slot};

pub use galeed_seal::unfetched::{member, word, State, FILE};

pub fn fault(s: &State) -> Fault {
    match s {
        State::Unfetched => Fault::known(Known::LedgerNotFetched, String::new()),
        State::NewerElsewhere { missing, .. } => Fault::known(Known::NewerElsewhere, missing.to_string()),
    }
}

pub fn mark(home: &Home) -> Result<(), Fault> {
    write(home, &State::Unfetched)
}

pub fn came_from_elsewhere(home: &Home) -> Result<State, Fault> {
    if let Ok(Some(s)) = read(home) {
        return Ok(s);
    }
    mark(home)?;
    Ok(State::Unfetched)
}

pub fn write(home: &Home, s: &State) -> Result<(), Fault> {
    crate::local::put(&home.dir(Slot::Settings), FILE, crate::local::Doc::Unfetched, &galeed_seal::unfetched::render(s))
}

pub fn read(home: &Home) -> Result<Option<State>, Fault> {
    let p = home.dir(Slot::Settings).join(FILE);
    let Some(bytes) = crate::local::read(&p, crate::local::Doc::Unfetched)? else { return Ok(None) };
    Ok(Some(galeed_seal::unfetched::of_plain(&bytes, &p.display().to_string())?))
}

pub fn standing(home: &Home) -> Result<Option<State>, Fault> {
    match read(home)? {
        Some(State::NewerElsewhere { missing, lacks }) if !lacks.is_empty() => Ok(crate::sendx::mark_standing(Some(State::NewerElsewhere { missing, lacks }), &home.ledger()?.pile()?.items)),
        m => Ok(m),
    }
}

pub fn clear(home: &Home) -> Result<(), Fault> {
    let p = home.dir(Slot::Settings).join(FILE);
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(crate::fault::classify(&e, &p.display().to_string())),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tail {
    Pass { anchors: usize },
    NewerElsewhere { missing: usize, anchors: usize, lacks: Vec<String> },
}

pub fn land(home: &Home, items: &[Vec<u8>]) -> Result<usize, Fault> {
    let ledger = home.ledger()?;
    let mut have: Vec<[u8; 32]> = ledger.pile()?.items.iter().filter_map(|b| galeed::entry::check(b).ok()).map(|e| e.id).collect();
    let nk = crate::names::key()?;
    let mut sealed: Vec<(galeed_store::EntryName, Vec<u8>)> = Vec::new();
    for b in items {
        let e = galeed::entry::check(b).map_err(|t| Fault::known(Known::EntryRefused, format!("{t:?}")))?;
        if have.contains(&e.id) {
            continue;
        }
        let name = crate::local::entry_name_under(&nk, &e.id_hex())?;
        have.push(e.id);
        sealed.push((name, ledger.seal_entry(b)?));
    }
    let mut staged = Vec::new();
    for (name, bytes) in &sealed {
        match ledger.store().stage(name, bytes) {
            Ok(s) => staged.push(s),
            Err(t) => {
                for s in staged {
                    s.abandon();
                }
                return Err(Fault::known(Known::Ledger, format!("{t:?}")));
            }
        }
    }
    let mut n = 0;
    let mut rest = staged.into_iter();
    while let Some(s) = rest.next() {
        if let Err(t) = s.link().and_then(|l| l.seal()) {
            for left in rest {
                left.abandon();
            }
            return Err(Fault::known(Known::RestorePartial, format!("{t:?}")));
        }
        n += 1;
    }
    Ok(n)
}
