use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::BLOCK_TIMES;

mod key {
    pub const ROWS: &str = "rows";
    pub const CHAIN: &str = "chainId";
    pub const BLOCK: &str = "block";
    pub const SECS: &str = "secs";
    pub const SINGLE: &str = "single";
    pub const TXS: &str = "txs";
    pub const TX: &str = "tx";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub secs: u64,
    pub single: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    blocks: Vec<(u64, u64, Moment)>,
    txs: Vec<(u64, String, u64, bool)>,
}

impl Known {
    pub fn of(&self, chain: u64, block: u64) -> Option<Moment> {
        self.blocks.iter().find(|(c, b, _)| *c == chain && *b == block).map(|(_, _, m)| *m)
    }

    pub fn put(&mut self, chain: u64, block: u64, m: Moment) {
        match self.blocks.iter_mut().find(|(c, b, _)| *c == chain && *b == block) {
            Some(row) => row.2 = m,
            None => self.blocks.push((chain, block, m)),
        }
    }

    pub fn tx_block(&self, chain: u64, tx: &str) -> Option<(u64, bool)> {
        self.txs.iter().find(|(c, t, _, _)| *c == chain && t.eq_ignore_ascii_case(tx)).map(|(_, _, b, s)| (*b, *s))
    }

    pub fn of_tx(&self, chain: u64, tx: &str) -> Option<Moment> {
        let (block, single) = self.tx_block(chain, tx)?;
        self.of(chain, block).map(|m| Moment { secs: m.secs, single: m.single || single })
    }

    fn put_tx(&mut self, chain: u64, tx: &str, block: u64, single: bool) {
        let tx = tx.to_ascii_lowercase();
        match self.txs.iter_mut().find(|(c, t, _, _)| *c == chain && *t == tx) {
            Some(row) => (row.2, row.3) = (block, single),
            None => self.txs.push((chain, tx, block, single)),
        }
    }

    pub fn merge(&mut self, other: Known) {
        for (c, b, m) in other.blocks {
            if !(m.single && self.of(c, b).is_some_and(|x| !x.single)) {
                self.put(c, b, m);
            }
        }
        for (c, t, b, single) in other.txs {
            if !(single && self.tx_block(c, &t).is_some_and(|(_, s)| !s)) {
                self.put_tx(c, &t, b, single);
            }
        }
    }

    fn face(&self) -> Value {
        let rows = self
            .blocks
            .iter()
            .map(|(c, b, m)| {
                Value::Obj(vec![
                    (key::BLOCK.to_string(), Value::Int(*b)),
                    (key::CHAIN.to_string(), Value::Int(*c)),
                    (key::SECS.to_string(), Value::Int(m.secs)),
                    (key::SINGLE.to_string(), Value::Bool(m.single)),
                ])
            })
            .collect();
        let txs = self
            .txs
            .iter()
            .map(|(c, t, b, s)| {
                Value::Obj(vec![
                    (key::BLOCK.to_string(), Value::Int(*b)),
                    (key::CHAIN.to_string(), Value::Int(*c)),
                    (key::SINGLE.to_string(), Value::Bool(*s)),
                    (key::TX.to_string(), Value::Str(t.clone())),
                ])
            })
            .collect();
        Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows)), (key::TXS.to_string(), Value::Arr(txs))])
    }

    fn of_face(v: &Value) -> Known {
        let int = |r: &Value, k: &str| match r.get(k) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        let single = |r: &Value| matches!(r.get(key::SINGLE), Some(Value::Bool(true)));
        let arr = |k: &str| match v.get(k) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        };
        Known {
            blocks: arr(key::ROWS).iter().filter_map(|r| Some((int(r, key::CHAIN)?, int(r, key::BLOCK)?, Moment { secs: int(r, key::SECS)?, single: single(r) }))).collect(),
            txs: arr(key::TXS).iter().filter_map(|r| Some((int(r, key::CHAIN)?, r.get(key::TX)?.as_str()?.to_string(), int(r, key::BLOCK)?, single(r)))).collect(),
        }
    }
}

fn book_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(BOOK_FILE))
}

pub fn known(data: &Path, addr: &str) -> Known {
    match crate::kept::load(book_path(data, addr).as_deref()) {
        Ok(Some(v)) => Known::of_face(&v),
        _ => Known::default(),
    }
}

pub fn settle(data: &Path, addr: &str, rpc: &Nodes, eps: &Endpoints, chain: u64, blocks: &[u64]) -> Known {
    settle_book(data, addr, rpc, eps, chain, blocks, known(data, addr))
}

fn settle_book(data: &Path, addr: &str, rpc: &Nodes, eps: &Endpoints, chain: u64, blocks: &[u64], mut book: Known) -> Known {
    let mut asked: Vec<u64> = Vec::new();
    let mut moved = false;
    let mut wanted: Vec<u64> = blocks.iter().copied().filter(|b| !book.of(chain, *b).is_some_and(|m| !m.single)).collect();
    wanted.sort_unstable();
    wanted.dedup();
    galeed_chain::chaintime::times_ahead(rpc, eps, chain, &wanted);
    for b in blocks {
        if asked.contains(b) || book.of(chain, *b).is_some_and(|m| !m.single) {
            continue;
        }
        asked.push(*b);
        let t = galeed_chain::chaintime::block_time(rpc, eps, chain, *b);
        if let Some(secs) = t.seconds {
            book.put(chain, *b, Moment { secs, single: t.single });
            moved = true;
        }
    }
    keep_if(data, addr, &book, moved);
    book
}

pub fn settle_wire(data: &Path, addr: &str, wire: &crate::publish::Wire, blocks: &[u64]) -> Known {
    match crate::publish::net_with_wire(wire) {
        Ok((net, eps)) => settle(data, addr, &net.wire, &eps, wire.chain_id, blocks),
        Err(_) => known(data, addr),
    }
}

pub fn settle_txs(data: &Path, addr: &str, rpc: &Nodes, eps: &Endpoints, chain: u64, txs: &[String]) -> Known {
    let mut book = known(data, addr);
    let mut moved = false;
    let asks: Vec<galeed_chain::proved::Ask> = txs.iter().filter(|t| !book.tx_block(chain, t).is_some_and(|(_, single)| !single)).map(|t| ("eth_getTransactionReceipt".to_string(), galeed::json::Value::Arr(vec![galeed::json::Value::Str(t.to_ascii_lowercase())]))).collect();
    galeed_chain::proved::ask_ahead(rpc, eps.of(chain), &asks);
    for tx in txs {
        if book.tx_block(chain, tx).is_some_and(|(_, single)| !single) {
            continue;
        }
        if let Some((block, single)) = galeed_chain::chaintime::tx_block(rpc, eps, chain, tx) {
            book.put_tx(chain, tx, block, single);
            moved = true;
        }
    }
    let blocks: Vec<u64> = txs.iter().filter_map(|t| book.tx_block(chain, t).map(|(b, _)| b)).collect();
    keep_if(data, addr, &book, moved);
    settle_book(data, addr, rpc, eps, chain, &blocks, book)
}

pub fn settle_txs_wire(data: &Path, addr: &str, wire: &crate::publish::Wire, txs: &[String]) -> Known {
    match crate::publish::net_with_wire(wire) {
        Ok((net, eps)) => settle_txs(data, addr, &net.wire, &eps, wire.chain_id, txs),
        Err(_) => known(data, addr),
    }
}

fn held_here(data: &Path, addr: &str) -> bool {
    match galeed_store::local::seat_dir(data, addr) {
        Some(found) => found.is_some(),
        None => galeed_store::places::identity_dir(data, addr).is_some_and(|d| d.is_dir()),
    }
}

fn keep_if(data: &Path, addr: &str, book: &Known, moved: bool) {
    if moved && held_here(data, addr) {
        if let Some(path) = book_path(data, addr) {
            let turn = crate::kept::changing();
            let mut now = known(data, addr);
            now.merge(book.clone());
            let _ = crate::kept::rewrite(&turn, &path, &now.face());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_chain::endpoints::Nodes;
    use galeed::json::Value;

    fn block(n: &str, t: &str) -> (&'static str, Value, Result<Value, Value>) {
        let at = |s: &str| Value::Str(s.to_string());
        ("eth_getBlockByNumber", Value::Arr(vec![at(n), Value::Bool(false)]), Ok(Value::Obj(vec![("number".into(), at(n)), ("timestamp".into(), at(t))])))
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":7,"endpoints":["a","b"]}]}"#).unwrap()
    }

    #[test]
    fn the_book_is_kept_only_under_an_identity_the_data_directory_holds() {
        let d = std::env::temp_dir().join(format!("blocktime-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let addr = "0x2222222222222222222222222222222222222222";
        let r = Nodes::answering("blocktime-held", &[("a", vec![block("0x2a", "0x64")]), ("b", vec![block("0x2a", "0x64")])]);
        let k = settle(&d, addr, &r, &eps(), 7, &[42]);
        assert_eq!(k.of(7, 42), Some(Moment { secs: 100, single: false }), "读到的照答");
        assert!(!galeed_store::places::identity_dir(&d, addr).is_some_and(|p| p.exists()), "不替这一址新建身份目录");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_book_round_trips_and_a_single_source_moment_keeps_its_mark() {
        let mut k = Known::default();
        k.put(7, 42, Moment { secs: 100, single: false });
        k.put_tx(7, "0xAA", 42, true);
        k.put(7, 43, Moment { secs: 112, single: true });
        assert_eq!(Known::of_face(&k.face()), k);
        assert_eq!(k.of(7, 43), Some(Moment { secs: 112, single: true }));
        assert_eq!(k.of(8, 42), None, "另一条链的同号块不是这一块");
        assert_eq!(k.of_tx(7, "0xaa"), Some(Moment { secs: 100, single: true }), "回执单源即时刻带单源标");
    }

    #[test]
    fn moments_are_read_once_agreed_or_marked_single_source_and_unread_stays_unread() {
        let d = std::env::temp_dir().join(format!("blocktime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let addr = "0x1111111111111111111111111111111111111111";
        std::fs::create_dir_all(galeed_store::places::papers_dir(&d, addr).unwrap()).unwrap();
        let r = Nodes::answering("blocktime", &[("a", vec![block("0x2a", "0x64"), block("0x2b", "0x70")]), ("b", vec![block("0x2a", "0x64")])]);
        let e = eps();
        let k = settle(&d, addr, &r, &e, 7, &[42, 43, 44, 42]);
        assert_eq!(k.of(7, 42), Some(Moment { secs: 100, single: false }), "两端点一致");
        assert_eq!(k.of(7, 43), Some(Moment { secs: 112, single: true }), "单源带标");
        assert_eq!(k.of(7, 44), None, "读不出即未读,不是零");
        assert_eq!(known(&d, addr), k, "读过的落进簿里");
        let _ = std::fs::remove_dir_all(&d);
    }
}
