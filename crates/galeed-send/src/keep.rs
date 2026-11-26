use crate::End;
use galeed_seal::queue::Queue;

static AMEND: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn amend<E: End, T>(end: &E, f: impl FnOnce(&mut Queue) -> T) -> Result<(T, Queue), E::Fail> {
    let _g = AMEND.lock().unwrap_or_else(|e| e.into_inner());
    let mut q = end.read_queue()?;
    let out = f(&mut q);
    end.write_queue(&q)?;
    Ok((out, q))
}

pub fn read<E: End>(end: &E) -> Result<Queue, E::Fail> {
    let _g = AMEND.lock().unwrap_or_else(|e| e.into_inner());
    end.read_queue()
}

pub fn settle<E: End>(end: &E, ids: &[String], anchored: bool, at: Option<&Inclusion>) -> Result<(usize, Queue), E::Fail> {
    if !anchored {
        return Ok((0, read(end)?));
    }
    amend(end, |q| match at {
        Some(i) => q.included_out(ids, &i.tx, i.chain, i.block),
        None => q.anchored_out(ids),
    })
}

pub fn follow<E: End>(end: &E, on_chain: &[(String, u64)], owed: &[(String, bool)], others: &[u64], at: u64) -> Result<Queue, E::Fail> {
    amend(end, |q| {
        let mut chains: Vec<u64> = on_chain.iter().map(|(_, c)| *c).collect();
        chains.sort_unstable();
        chains.dedup();
        for c in chains {
            let ids: Vec<String> = on_chain.iter().filter(|(_, x)| *x == c).map(|(id, _)| id.clone()).collect();
            q.seen_out_on(&ids, c);
        }
        for (id, alone) in owed {
            let _ = q.push_entry(id, *alone, others, at);
        }
    })
    .map(|(_, q)| q)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inclusion {
    pub tx: String,
    pub chain: u64,
    pub block: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owed {
    pub entries: Vec<String>,
    pub unanchored: Vec<String>,
    pub complete: bool,
}

pub fn whole(label: &str, asked: usize, unanswered: usize) -> bool {
    use galeed::tokens::Label;
    (label == Label::Complete.as_str() || label == Label::Gaps.as_str()) && asked > 0 && unanswered == 0
}

pub use crate::scanx::{owed_on, uncovered};

#[allow(clippy::too_many_arguments)]
pub fn caught_up<E: End>(end: &E, chain: u64, others: &[u64], at: u64, published: &[String], read: impl FnOnce(&[Vec<u8>]) -> Option<Owed>) -> Result<Queue, E::Fail> {
    let q = self::read(end)?;
    let pile = end.pile()?;
    let owe = uncovered(&q, &pile, published);
    if owe.is_empty() {
        return Ok(q);
    }
    let Some(owed) = read(&pile) else { return Ok(q) };
    let places = galeed_seal::queue::Place::of_pile(&pile);
    amend(end, |q| {
        for id in &owe {
            if owed.unanchored.contains(id) {
                let p = places.get(id).copied();
                let _ = q.push_placed(id, p.is_some_and(|p| p.alone), p.and_then(|p| p.carried_on), others, at);
            } else if owed.entries.contains(id) {
                if !q.anchored.iter().any(|(x, c)| x == id && *c == chain) {
                    q.anchored.push((id.clone(), chain));
                }
            } else if owed.complete && !q.passed.contains(id) {
                q.passed.push(id.clone());
            }
        }
    })
    .map(|(_, q)| q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Code, Trouble};
    use galeed::json::Value;

    const KEY: [u8; 32] = [0x3c; 32];

    struct Pile(std::cell::RefCell<Queue>, Vec<Vec<u8>>);

    impl End for Pile {
        type Fail = Trouble;
        fn code_of(f: &Trouble) -> Option<String> {
            Some(f.code.as_str().to_string())
        }
        fn read_queue(&self) -> Result<Queue, Trouble> {
            Ok(self.0.borrow().clone())
        }
        fn write_queue(&self, q: &Queue) -> Result<(), Trouble> {
            *self.0.borrow_mut() = q.clone();
            Ok(())
        }
        fn pile(&self) -> Result<Vec<Vec<u8>>, Trouble> {
            Ok(self.1.clone())
        }
        fn behind(&self, lacks: &[String]) -> Trouble {
            Trouble::text(Code::NewerElsewhere, lacks.len().to_string())
        }
        fn unread(&self, f: Trouble) -> Trouble {
            f
        }
        fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Trouble> {
            Ok(None)
        }
        fn lift(&self) -> Result<(), Trouble> {
            Ok(())
        }
        fn machine(&self) -> Result<std::path::PathBuf, Trouble> {
            Ok(std::path::PathBuf::new())
        }
    }

    fn entry(typ: &str, seq: u64, prev: Option<&[u8]>, body: Value) -> Vec<u8> {
        let key = galeed::cryptox::Privkey::from_bytes(&KEY).expect("a key");
        let author = galeed::hexform::encode(&key.address());
        let prev = prev.map(|p| galeed::hexform::encode(&galeed::cryptox::sha256(p)));
        galeed::envelope::assemble(&author, typ, seq, prev.as_deref(), body, |unsigned| galeed::sign::sign_as(&key, unsigned, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| galeed::hexform::encode(&s.sig)))
            .expect("signed")
            .expect("canonical")
    }

    fn note(n: u8) -> Value {
        Value::Obj(vec![("note_md".into(), Value::Str(format!("note {n}")))])
    }

    fn id(b: &[u8]) -> String {
        galeed::hexform::encode(&galeed::cryptox::sha256(b)).to_ascii_lowercase()
    }

    #[test]
    fn the_queue_follows_only_a_reading_that_is_whole_and_keeps_as_read_only_from_a_complete_one() {
        let g = entry(galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("works".into()))]));
        let h1 = entry(galeed::body::ANNOTATION, 1, Some(&g), note(1));
        let h2 = entry(galeed::body::ANNOTATION, 2, Some(&h1), note(2));
        let pile = vec![g.clone(), h1.clone(), h2.clone()];
        let fresh = || Pile(std::cell::RefCell::new(Queue { chain: 7, ..Queue::default() }), pile.clone());
        let owed = |complete| Owed { entries: vec![id(&g), id(&h1)], unanchored: vec![id(&h1)], complete };
        let end = fresh();
        let q = caught_up(&end, 7, &[], 1, &[], |_| None).expect("queue");
        assert!(q.items.is_empty() && q.anchored.is_empty() && q.passed.is_empty(), "a reading not whole writes nothing");
        assert_eq!(uncovered(&q, &pile, &[]).len(), 3, "and leaves every entry uncovered");
        let end = fresh();
        let q = caught_up(&end, 7, &[], 1, &[], |_| Some(owed(false))).expect("queue");
        assert!(q.has(&id(&h1)), "owed: queued");
        assert!(q.anchored.iter().any(|(x, c)| *x == id(&g) && *c == 7), "on chain: recorded");
        assert!(q.passed.is_empty(), "short of complete: nothing kept as read");
        assert_eq!(uncovered(&q, &pile, &[]), vec![id(&h2)], "read again next time");
        let end = fresh();
        let q = caught_up(&end, 7, &[], 1, &[], |_| Some(owed(true))).expect("queue");
        assert_eq!(q.passed, vec![id(&h2)], "complete: kept as read");
        assert!(uncovered(&q, &pile, &[]).is_empty());
    }
}
