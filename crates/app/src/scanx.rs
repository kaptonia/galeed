use crate::fault::Fault;
use galeed::json::Value;
pub use galeed_send::scanx::signed_after_hand_off;

pub struct Scanned {
    pub fragment: Value,
    pub single_source: bool,
    pub asked: usize,
    pub unanswered: Vec<String>,
}

pub fn scan(eps: &[crate::chainx::Endpoint], basis: &Value) -> Result<Scanned, Fault> {
    crate::chainx::speak();
    scan_from(eps, basis, &[])
}

pub fn scan_from(eps: &[crate::chainx::Endpoint], basis: &Value, starts: &[(u64, u64)]) -> Result<Scanned, Fault> {
    scan_from_kept(eps, basis, starts, None)
}

pub fn scan_from_kept(eps: &[crate::chainx::Endpoint], basis: &Value, starts: &[(u64, u64)], record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<Scanned, Fault> {
    crate::chainx::speak();
    let s = galeed_send::scanx::scan_from_kept(eps, basis, starts, record)?;
    Ok(Scanned { fragment: s.fragment, single_source: s.sourcing != galeed_scan::scan::SOURCING_AGREED, asked: eps.len(), unanswered: s.silent })
}

pub fn serving_head(eps: &[crate::chainx::Endpoint], chain: u64) -> Result<u64, Fault> {
    crate::chainx::speak();
    Ok(galeed_send::scanx::serving_head(eps, chain)?.0)
}

pub fn serving_time(eps: &[crate::chainx::Endpoint], chain: u64) -> Result<u64, Fault> {
    crate::chainx::speak();
    Ok(galeed_send::scanx::serving_time(eps, chain)?.0)
}

pub fn fence_after(urls: &[crate::chainx::NodeAddr], chain: u64, before: &[(u64, u64)]) -> Result<(), Fault> {
    crate::chainx::speak();
    Ok(galeed_send::batch::fence_after(urls, chain, before)?)
}
