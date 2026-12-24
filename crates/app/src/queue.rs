use crate::fault::{Fault, Known};
use crate::home::{Home, Slot};
pub use galeed_seal::queue::{member, state, Block, Place, Pushed, Queue, Queued, Shape, Step, FILE, RESENDS_MAX};

pub fn place_in(rows: Option<&[crate::ledgerx::Row]>) -> impl Fn(&str) -> Option<Place> + '_ {
    move |id: &str| rows?.iter().find(|r| r.id.eq_ignore_ascii_case(id)).map(place_of)
}

pub fn place_of(r: &crate::ledgerx::Row) -> Place {
    Place { seq: r.seq, alone: matches!(r.kind, galeed::tokens::EntryType::Succession | galeed::tokens::EntryType::Migration), carried_on: None }
}

pub trait Kept: Sized {
    fn read(home: &Home) -> Result<Self, Fault>;
    fn write(&self, home: &Home) -> Result<(), Fault>;
}

impl Kept for Queue {
    fn read(home: &Home) -> Result<Queue, Fault> {
        crate::reads::touch();
        let p = home.dir(Slot::Settings).join(FILE);
        let chain = crate::settings::Settings::read(home)?.chain_id().unwrap_or(0);
        let Some(bytes) = crate::local::read(&p, crate::local::Doc::Queue)? else {
            return Ok(Queue { chain, ..Queue::default() });
        };
        Queue::parse(&bytes, chain).map_err(|s| unparsed(&p, s))
    }

    fn write(&self, home: &Home) -> Result<(), Fault> {
        crate::local::put(&home.dir(Slot::Settings), FILE, crate::local::Doc::Queue, &self.to_bytes())?;
        crate::reads::wrote(crate::reads::Copies::Queue);
        Ok(())
    }
}

pub fn unparsed(p: &std::path::Path, s: Shape) -> Fault {
    let at = p.display().to_string();
    Fault::known(
        Known::QueueShape,
        crate::lang::both_of(|| match &s {
            Shape::Json(t) => format!("{at}: {t}"),
            Shape::NoQueued => crate::lang::filln(crate::lang::Key::Tail200, &[&at]),
            Shape::BadRow => crate::lang::filln(crate::lang::Key::Tail201, &[&at]),
            Shape::Missing(k) => format!("{at}: {k}"),
        }),
    )
}

pub use galeed_send::keep::Inclusion;

pub fn amend<T>(home: &Home, f: impl FnOnce(&mut Queue) -> T) -> Result<(T, Queue), Fault> {
    galeed_send::keep::amend(&crate::sendx::Desk::of(home), f)
}

pub fn settle(home: &Home, ids: &[String], anchored: bool, at: Option<&Inclusion>) -> Result<(usize, Queue), Fault> {
    galeed_send::keep::settle(&crate::sendx::Desk::of(home), ids, anchored, at)
}

pub fn follow(home: &Home, on_chain: &[(String, u64)], owed: &[(String, bool)], others: &[u64], at: u64) -> Result<Queue, Fault> {
    galeed_send::keep::follow(&crate::sendx::Desk::of(home), on_chain, owed, others, at).map(|q| crate::placing::passed(home, q, None))
}

pub use galeed_send::keep::Owed;

pub fn uncovered(q: &Queue, pile: &[Vec<u8>], published: &[String]) -> Vec<String> {
    galeed_send::keep::uncovered(q, pile, published)
}

pub fn caught_up(home: &Home, chain: u64, others: &[u64], at: u64, published: &[String], owed: Owed, report: &galeed::json::Value) -> Result<Queue, Fault> {
    if crate::placing::set_of(&crate::settings::Settings::read(home)?).len() < 2 {
        return galeed_send::keep::caught_up(&crate::sendx::Desk::of(home), chain, others, at, published, |_| Ok(owed)).map(|(q, _)| q);
    }
    let read = [&[chain][..], others].concat();
    crate::placing::caught_up(home, &read, at, published, &owed, report).map(|q| crate::placing::passed(home, q, Some(&read)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastBatch {
    pub tx: String,
    pub chain: u64,
    pub stands: Stands,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stands {
    Awaited(usize),
    Included(usize),
    Ended { confirmed: bool, sent: usize, dropped: usize },
}

pub fn last_batch(q: &Queue, sent: Option<&crate::task::Done>) -> Option<LastBatch> {
    if let Some((txs, chain, ids)) = q.submitted().pop() {
        return txs.last().map(|tx| LastBatch { tx: tx.clone(), chain, stands: Stands::Awaited(ids.len()) });
    }
    if let Some(crate::task::Done::Anchored { tx, chain, confirmed, sent, dropped, .. }) = sent {
        return Some(LastBatch { tx: tx.clone(), chain: *chain, stands: Stands::Ended { confirmed: *confirmed, sent: *sent, dropped: *dropped } });
    }
    let top = q.blocks.iter().max_by_key(|b| b.block)?;
    let n = q.blocks.iter().filter(|b| b.tx == top.tx && b.chain == top.chain).count();
    Some(LastBatch { tx: top.tx.clone(), chain: top.chain, stands: Stands::Included(n) })
}
