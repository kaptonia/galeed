use crate::node::Endpoint;
use crate::{Code, End, Trouble, Why};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    Send,
}

impl Exit {
    pub const ALL: [Exit; 1] = [Exit::Send];
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub root: PathBuf,
    pub lanes: Vec<Lane>,
    pub own: Option<String>,
    pub basis: Option<galeed::json::Value>,
}

#[derive(Clone, Debug)]
pub struct Lane {
    pub chain: u64,
    pub registry: [u8; 20],
    pub from_block: u64,
    pub eps: Vec<Endpoint>,
}

impl Ask {
    pub fn anchoring(&self) -> &Lane {
        &self.lanes[0]
    }

    pub fn from_block_of(&self, chain: u64) -> Option<u64> {
        self.lanes.iter().find(|l| l.chain == chain).map(|l| l.from_block)
    }
}

pub fn ask(root: PathBuf, ground: &galeed_seal::ground::Ground, eps: &[Endpoint], own: Option<String>) -> Result<Ask, Trouble> {
    let chain = ground.chain_id.ok_or_else(|| Trouble::text(Code::NoChainId, ""))?;
    let registry = ground.registry.ok_or_else(|| Trouble::text(Code::NoRegistry, ""))?;
    let of = |c: u64| -> Vec<Endpoint> { eps.iter().filter(|e| e.chain == c).cloned().collect() };
    let first = Lane { chain, registry, from_block: ground.from_block, eps: of(chain) };
    if first.eps.is_empty() {
        return Err(Trouble::text(Code::NoEndpoint, chain.to_string()));
    }
    let mut lanes = vec![first];
    for c in ground.other_chains() {
        if let Some((registry, from_block)) = ground.window_of(c) {
            lanes.push(Lane { chain: c, registry, from_block, eps: of(c) });
        }
    }
    Ok(Ask { root, lanes, own, basis: None })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub senders: Vec<String>,
    pub anchored: Vec<String>,
    pub on_chain: Vec<(u64, String)>,
    pub verified: Vec<String>,
    pub missing: Vec<String>,
    pub unread: Vec<Why>,
    pub single_source: bool,
}

fn bare(s: &str) -> String {
    s.trim().trim_start_matches("0x").to_ascii_lowercase()
}

pub fn read<E: End>(ask: &Ask, end: &E) -> Result<Reading, E::Fail> {
    let pile = end.pile()?;
    let mut verified: Vec<String> = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).map(|e| bare(&e.id_hex())).collect();
    verified.sort();
    verified.dedup();
    let senders = lineage(&pile, ask.own.as_deref(), None);
    let lane = ask.anchoring();
    let basis = match &ask.basis {
        Some(b) => crate::scanx::to_heads(&lane.eps, b)?,
        None => {
            let (head, _) = crate::node::head_block(&lane.eps, lane.chain)?;
            let registry = galeed::hexform::encode(&lane.registry);
            crate::scanx::basis_of(lane.chain, &registry, lane.from_block, head.max(lane.from_block), &senders)
        }
    };
    let mut got = None;
    end.checked(&mut |record| got = Some(crate::scanx::scan_kept(&lane.eps, &basis, record)));
    let scanned = got.unwrap_or_else(|| crate::scanx::scan(&lane.eps, &basis))?;
    let several = crate::node::places(&lane.eps) >= 2;
    let single_source = several && scanned.sourcing != galeed_scan::scan::SOURCING_AGREED;
    let fragment = scanned.fragment;
    let mut on_chain: Vec<(u64, String)> = match fragment.member("anchors") {
        Some(galeed::json::Value::Arr(a)) => a
            .iter()
            .filter_map(|x| match (x.member("chainId"), x.member("hash").and_then(galeed::json::Value::as_str)) {
                (Some(galeed::json::Value::Int(c)), Some(h)) => Some((*c, bare(h))),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    on_chain.sort();
    on_chain.dedup();
    let (anchored, missing) = crate::scanx::behind(&pile, &fragment, ask.own.as_deref(), &verified)?;
    Ok(Reading { senders, anchored, on_chain, verified, missing, unread: Vec::new(), single_source })
}

pub fn lineage(pile: &[Vec<u8>], own: Option<&str>, moved_to: Option<&str>) -> Vec<String> {
    let mut senders: Vec<String> = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).map(|e| e.author).collect();
    senders.extend(own.map(str::to_string));
    senders.extend(moved_to.map(str::to_string));
    let mut senders: Vec<String> = senders.iter().map(|s| format!("0x{}", bare(s))).collect();
    senders.sort();
    senders.dedup();
    senders
}

pub fn lineage_bytes(lineage: &[String]) -> Vec<[u8; 20]> {
    lineage.iter().filter_map(|s| galeed::hexform::decode(s).and_then(|b| b.try_into().ok())).collect()
}

pub fn tail<E: End>(ask: &Ask, end: &E) -> Result<(Vec<String>, usize), E::Fail> {
    let r = read(ask, end)?;
    Ok((r.missing, r.anchored.len()))
}

#[derive(Clone, Debug)]
pub struct Pass {
    reading: Reading,
    root: PathBuf,
}

impl Pass {
    pub fn reading(&self) -> &Reading {
        &self.reading
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }
}

pub fn pass<E: End>(ask: &Ask, end: &E) -> Result<Pass, E::Fail> {
    let r = read(ask, end).map_err(|f| end.unread(f))?;
    judged(r, ask, end)
}

fn judged<E: End>(r: Reading, ask: &Ask, end: &E) -> Result<Pass, E::Fail> {
    if !r.missing.is_empty() {
        return Err(end.behind(&r.missing));
    }
    end.witnessed(r.single_source)?;
    Ok(Pass { reading: r, root: ask.root.clone() })
}


#[cfg(test)]
mod tests {
    use super::*;

    struct Told(std::cell::Cell<bool>);

    impl End for Told {
        type Fail = crate::Trouble;
        fn code_of(f: &crate::Trouble) -> Option<String> {
            Some(f.code.as_str().to_string())
        }
        fn read_queue(&self) -> Result<galeed_seal::queue::Queue, crate::Trouble> {
            Ok(galeed_seal::queue::Queue::default())
        }
        fn write_queue(&self, _: &galeed_seal::queue::Queue) -> Result<(), crate::Trouble> {
            Ok(())
        }
        fn pile(&self) -> Result<Vec<Vec<u8>>, crate::Trouble> {
            Ok(Vec::new())
        }
        fn behind(&self, lacks: &[String]) -> crate::Trouble {
            crate::Trouble::text(crate::Code::NewerElsewhere, lacks.len().to_string())
        }
        fn lift(&self) -> Result<(), crate::Trouble> {
            Ok(())
        }
        fn unread(&self, f: crate::Trouble) -> crate::Trouble {
            f
        }
        fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, crate::Trouble> {
            Ok(None)
        }
        fn machine(&self) -> Result<PathBuf, crate::Trouble> {
            Ok(PathBuf::new())
        }
        fn witnessed(&self, single: bool) -> Result<(), crate::Trouble> {
            if single && !self.0.replace(true) {
                return Err(crate::Trouble::text(crate::Code::Disagree, "one-witness"));
            }
            Ok(())
        }
    }

    #[test]
    fn a_reading_one_node_bore_is_the_ends_to_decide_and_a_missing_anchor_refuses_first() {
        let ask = Ask { root: PathBuf::from("/h"), lanes: Vec::new(), own: None, basis: None };
        let end = Told(std::cell::Cell::new(false));
        let one = Reading { single_source: true, ..Reading::default() };
        assert_eq!(judged(one.clone(), &ask, &end).unwrap_err().code, crate::Code::Disagree, "第一次按下:只有一家作证,交给人定");
        assert!(judged(one.clone(), &ask, &end).is_ok(), "再按一次即发");
        assert!(judged(Reading::default(), &ask, &Told(std::cell::Cell::new(false))).is_ok(), "两家作证照过");
        let behind = Reading { single_source: true, missing: vec!["ab".into()], ..Reading::default() };
        assert_eq!(judged(behind, &ask, &Told(std::cell::Cell::new(false))).unwrap_err().code, crate::Code::NewerElsewhere, "缺条目先拒");
    }
}
