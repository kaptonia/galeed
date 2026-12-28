use crate::node::Endpoint;
use crate::{Code, End, Trouble, Why};
use std::path::PathBuf;
use galeed_chain::nonce::Own;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    Send,
}

impl Exit {
    pub const ALL: [Exit; 1] = [Exit::Send];
}

pub trait Held {
    type Fail: From<Trouble>;
    fn pile(&self) -> Result<Vec<Vec<u8>>, Self::Fail>;
    fn behind(&self, lacks: &[String]) -> Self::Fail;
    fn unread(&self, f: Self::Fail) -> Self::Fail;
    fn unread_on(&self, chains: &[u64], f: Self::Fail) -> Self::Fail {
        let _ = chains;
        self.unread(f)
    }
    fn placed(&self) -> Vec<Placed> {
        Vec::new()
    }
}

impl<E: End> Held for E {
    type Fail = E::Fail;
    fn pile(&self) -> Result<Vec<Vec<u8>>, E::Fail> {
        End::pile(self)
    }
    fn behind(&self, lacks: &[String]) -> E::Fail {
        End::behind(self, lacks)
    }
    fn unread(&self, f: E::Fail) -> E::Fail {
        End::unread(self, f)
    }
    fn unread_on(&self, chains: &[u64], f: E::Fail) -> E::Fail {
        End::unread_on(self, chains, f)
    }
    fn placed(&self) -> Vec<Placed> {
        End::read_queue(self).map(|q| placed_in(&q)).unwrap_or_default()
    }
}

pub fn out_in(q: &galeed_seal::queue::Queue) -> Vec<Own> {
    let mut out: Vec<Own> = Vec::new();
    for step in q.items.iter().map(|i| &i.step) {
        let (Some((txs, chain)), Some(nonce)) = (step.awaited(), step.nonce()) else { continue };
        for tx in txs {
            let Some(hash) = galeed::hexform::decode(&tx).and_then(|b| <[u8; 32]>::try_from(b).ok()) else { continue };
            if !out.iter().any(|o| o.tx == hash) {
                out.push(q.raw_of(&tx).and_then(Own::of_raw).unwrap_or(Own { chain: Some(chain), from: None, nonce, tx: hash }));
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Placed {
    pub id: String,
    pub chain: u64,
    pub sent: bool,
}

pub fn placed_in(q: &galeed_seal::queue::Queue) -> Vec<Placed> {
    let mut out: Vec<Placed> = q.items.iter().map(|i| Placed { id: bare(&i.id), chain: i.step.awaited().map_or(i.chain, |(_, c)| c), sent: i.step.in_flight() }).collect();
    out.extend(q.anchored.iter().map(|(id, c)| Placed { id: bare(id), chain: *c, sent: true }));
    out.extend(q.blocks.iter().map(|b| Placed { id: bare(&b.id), chain: b.chain, sent: true }));
    out.sort();
    out.dedup();
    out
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
    let chain = ground.chain_id().ok_or_else(|| Trouble::text(Code::NoChainId, ""))?;
    let registry = ground.registry().ok_or_else(|| Trouble::text(Code::NoRegistry, ""))?;
    let of = |c: u64| -> Vec<Endpoint> { eps.iter().filter(|e| e.chain == c).cloned().collect() };
    let first = Lane { chain, registry, from_block: ground.from_block(), eps: of(chain) };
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
    pub unread_codes: Vec<Code>,
    pub on_unread: Vec<String>,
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
        Some(b) => crate::scanx::to_heads(&lane.eps, &crate::scanx::basis_on(b, &[lane.chain]))?,
        None => {
            let (head, _) = crate::node::head_block(&lane.eps, lane.chain)?;
            let registry = galeed::hexform::encode(&lane.registry);
            crate::scanx::basis_of(lane.chain, &registry, lane.from_block, head.max(lane.from_block), &senders)
        }
    };
    let mut got = None;
    end.checked(&mut |record| got = Some(crate::scanx::scan_kept(&lane.eps, &basis, record)));
    let scanned = got.unwrap_or_else(|| crate::scanx::scan(&lane.eps, &basis))?;
    let others: Vec<galeed_chain::endpoints::Each<Lane>> = ask.lanes.iter().skip(1).map(|l| galeed_chain::endpoints::Each::new(l.chain, l.clone(), None)).collect();
    let (given, listed) = (senders.clone(), ask.basis.clone());
    let others = if others.is_empty() { Vec::new() } else { galeed_chain::endpoints::each_chain(others, move |_, l: Lane| read_lane(&l, &given, listed.as_ref()), |_, _| {}) };
    let several = crate::node::places(&lane.eps) >= 2;
    let mut single_source = several && scanned.sourcing != galeed_scan::scan::SOURCING_AGREED;
    let mut fragments = vec![scanned.fragment];
    let (mut unread, mut unread_chains) = (Vec::new(), Vec::new());
    let mut unread_codes: Vec<Code> = Vec::new();
    let unlisted = ask.basis.as_ref().map(crate::scanx::chains_in).unwrap_or_default().into_iter().filter(|c| ask.lanes.iter().all(|l| l.chain != *c));
    let others = others.into_iter().chain(unlisted.map(|c| (c, galeed_chain::endpoints::Got::Failed(Trouble::text(Code::NoEndpoint, c.to_string())))));
    for (chain, got) in others {
        let got = match got {
            galeed_chain::endpoints::Got::Read(r) => Ok(r),
            galeed_chain::endpoints::Got::Failed(t) => Err(t),
            galeed_chain::endpoints::Got::Late | galeed_chain::endpoints::Got::Lost => Err(Trouble::text(Code::Unreachable, chain.to_string())),
        };
        match got {
            Ok((fragment, single)) => {
                single_source |= single;
                fragments.push(fragment);
            }
            Err(t) => {
                unread_chains.push(chain);
                unread_codes.push(t.code);
                unread.push(Why::AtChain { chain, why: Box::new(Why::Each(vec![Why::Text(t.code.as_str().to_string()), t.why])) });
            }
        }
    }
    let fragment = crate::scanx::merged(&fragments);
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
    let unanchored: Vec<String> = verified.iter().filter(|h| anchored.binary_search(h).is_err()).cloned().collect();
    let on_unread = on_unread_of(&unanchored, &unread_chains, &end.placed());
    Ok(Reading { senders, anchored, on_chain, verified, missing, unread, unread_codes, on_unread, single_source })
}

fn read_lane(lane: &Lane, senders: &[String], listed: Option<&galeed::json::Value>) -> Result<(galeed::json::Value, bool), Trouble> {
    if lane.eps.is_empty() {
        return Err(Trouble::text(Code::NoEndpoint, lane.chain.to_string()));
    }
    let (head, _) = crate::node::head_block(&lane.eps, lane.chain)?;
    let registry = galeed::hexform::encode(&lane.registry);
    let basis = crate::scanx::basis_of(lane.chain, &registry, lane.from_block, head.max(lane.from_block), senders);
    let basis = listed.map_or_else(|| basis.clone(), |l| crate::scanx::widened(&basis, l));
    let scanned = crate::scanx::scan(&lane.eps, &basis)?;
    let single = crate::node::places(&lane.eps) >= 2 && scanned.sourcing != galeed_scan::scan::SOURCING_AGREED;
    Ok((scanned.fragment, single))
}

pub fn on_unread_of(unanchored: &[String], unread: &[u64], placed: &[Placed]) -> Vec<String> {
    if unread.is_empty() {
        return Vec::new();
    }
    unanchored
        .iter()
        .filter(|id| {
            let at: Vec<&Placed> = placed.iter().filter(|p| p.id == bare(id)).collect();
            at.is_empty() || at.iter().any(|p| p.sent && (p.chain == 0 || unread.contains(&p.chain)))
        })
        .cloned()
        .collect()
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Touches {
    All,
    Only(Vec<String>),
    None,
}

impl Touches {
    pub fn held<'a>(&self, on_unread: &'a [String]) -> Vec<&'a String> {
        match self {
            Touches::All => on_unread.iter().collect(),
            Touches::Only(ids) => on_unread.iter().filter(|h| ids.iter().any(|i| bare(i) == bare(h))).collect(),
            Touches::None => Vec::new(),
        }
    }
}

pub fn pass<E: End>(ask: &Ask, end: &E, touches: &Touches) -> Result<Pass, E::Fail> {
    let r = read(ask, end).map_err(|f| end.unread(f))?;
    judged(r, ask, end, touches)
}

fn judged<E: End>(r: Reading, ask: &Ask, end: &E, touches: &Touches) -> Result<Pass, E::Fail> {
    if !r.missing.is_empty() {
        return Err(end.behind(&r.missing));
    }
    if !touches.held(&r.on_unread).is_empty() {
        let chains: Vec<u64> = r.unread.iter().filter_map(|w| match w {
            Why::AtChain { chain, .. } => Some(*chain),
            _ => None,
        }).collect();
        let code = r.unread_codes.first().copied().unwrap_or(Code::Unreachable);
        return Err(end.unread_on(&chains, Trouble::new(code, Why::Each(r.unread.clone())).into()));
    }
    end.witnessed(r.single_source)?;
    Ok(Pass { reading: r, root: ask.root.clone() })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::tests::Told;

    struct Witnessed(std::cell::Cell<bool>);

    impl End for Witnessed {
        type Fail = Told;
        fn code_of(f: &Told) -> Option<String> {
            Some(f.0.code.as_str().to_string())
        }
        fn put_out(f: Told, _tx: &str) -> Told {
            f
        }
        fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Told> {
            Ok(galeed_seal::queue::Queue::default())
        }
        fn write_queue(&self, _: &galeed_seal::queue::Queue) -> Result<(), Told> {
            Ok(())
        }
        fn pile(&self) -> Result<Vec<Vec<u8>>, Told> {
            Ok(Vec::new())
        }
        fn behind(&self, lacks: &[String]) -> Told {
            Told(crate::Trouble::text(crate::Code::NewerElsewhere, lacks.len().to_string()))
        }
        fn lift(&self) -> Result<(), Told> {
            Ok(())
        }
        fn unread(&self, f: Told) -> Told {
            f
        }
        fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Told> {
            Ok(None)
        }
        fn machine(&self) -> Result<PathBuf, Told> {
            Ok(PathBuf::new())
        }
        fn witnessed(&self, single: bool) -> Result<(), Told> {
            if single && !self.0.replace(true) {
                return Err(crate::Trouble::text(crate::Code::Disagree, "one-witness").into());
            }
            Ok(())
        }
    }

    #[test]
    fn a_reading_one_node_bore_is_the_ends_to_decide_and_a_missing_anchor_refuses_first() {
        let ask = Ask { root: PathBuf::from("/h"), lanes: Vec::new(), own: None, basis: None };
        let end = Witnessed(std::cell::Cell::new(false));
        let one = Reading { single_source: true, ..Reading::default() };
        assert_eq!(judged(one.clone(), &ask, &end, &Touches::All).unwrap_err().0.code, crate::Code::Disagree, "第一次按下:只有一家作证,交给人定");
        assert!(judged(one.clone(), &ask, &end, &Touches::All).is_ok(), "再按一次即发");
        assert!(judged(Reading::default(), &ask, &Witnessed(std::cell::Cell::new(false)), &Touches::All).is_ok(), "两家作证照过");
        let behind = Reading { single_source: true, missing: vec!["ab".into()], ..Reading::default() };
        assert_eq!(judged(behind, &ask, &Witnessed(std::cell::Cell::new(false)), &Touches::All).unwrap_err().0.code, crate::Code::NewerElsewhere, "缺条目先拒");
    }
}
