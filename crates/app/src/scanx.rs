use crate::fault::Fault;
use galeed::json::Value;
pub use galeed_send::scanx::{basis_on, signed_after_hand_off};

pub struct Scanned {
    pub fragment: Value,
    pub single_source: bool,
    pub asked: usize,
    pub unanswered: Vec<String>,
}

pub fn scan(eps: &[crate::chainx::Endpoint], basis: &Value) -> Result<Scanned, Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    scan_from(eps, basis, &[])
}

pub fn scan_from(eps: &[crate::chainx::Endpoint], basis: &Value, starts: &[(u64, u64)]) -> Result<Scanned, Fault> {
    scan_from_kept(eps, basis, starts, None)
}

pub fn scan_from_kept(eps: &[crate::chainx::Endpoint], basis: &Value, starts: &[(u64, u64)], record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<Scanned, Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    let s = galeed_send::scanx::scan_from_kept(eps, basis, starts, record)?;
    Ok(Scanned { fragment: s.fragment, single_source: s.sourcing != galeed_scan::scan::SOURCING_AGREED, asked: eps.len(), unanswered: s.silent })
}

pub fn anchored_by(eps: &[crate::chainx::Endpoint], index: Option<galeed_seal::ground::Chain>, chain: u64, registry: &str, from_block: u64, sender: &str) -> Result<Vec<String>, Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    let _own = galeed_chain::action::open(galeed_chain::action::keeper());
    galeed_send::node::read_index_table(galeed_send::node::index_table(&galeed_seal::ground::Ground { list: index.into_iter().collect(), ..galeed_seal::ground::Ground::default() }));
    let head = galeed_send::scanx::head_now(eps, chain)?;
    let got = galeed_send::scanx::anchors(eps, chain, registry, from_block, head.max(from_block), &[sender.to_string()])?;
    Ok(match got.get("anchors") {
        Some(Value::Arr(xs)) => xs.iter().filter_map(|x| x.get("hash").and_then(Value::as_str).map(str::to_string)).collect(),
        _ => Vec::new(),
    })
}

pub fn serving_head(eps: &[crate::chainx::Endpoint], chain: u64) -> Result<u64, Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    Ok(galeed_send::scanx::serving_head(eps, chain)?.0)
}

pub fn serving_time(eps: &[crate::chainx::Endpoint], chain: u64) -> Result<u64, Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    Ok(galeed_send::scanx::serving_time(eps, chain)?.0)
}

pub fn fence_after(urls: &[crate::chainx::NodeAddr], chain: u64, before: &[(u64, u64)]) -> Result<(), Fault> {
    crate::publish::asking();
    crate::chainx::speak();
    Ok(galeed_send::batch::fence_after(urls, chain, before)?)
}
