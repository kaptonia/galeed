use crate::rpc::Endpoint;
use crate::wire::W;

pub use crate::carried::{lineage_filter, topic0};
pub use zikaron_anchor::scan::*;

fn floor(chain: u64, filter: &LogFilter, from: u64) -> u64 {
    crate::deploy::logs_from(chain, &filter.addresses, from)
}

pub fn logs_over_window(ep: &mut dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64) -> Result<Vec<W>, Refusal> {
    crate::here();
    zikaron_anchor::scan::logs_over_window(ep, chain, filter, floor(chain, filter, from), to)
}

pub fn logs_judged_over(ep: &mut dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: &str) -> Result<Vec<W>, Refusal> {
    crate::here();
    zikaron_anchor::scan::logs_judged_over(ep, chain, filter, floor(chain, filter, from), to, nodes)
}

pub fn log_asks(ep: &dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: Option<&str>) -> Vec<crate::rpc::Ask<'static>> {
    zikaron_anchor::scan::log_asks(ep, chain, filter, floor(chain, filter, from), to, nodes)
}

pub fn logs_ahead<'e>(nodes: &mut [&mut (dyn Endpoint + Send + 'e)], chain: u64, reads: &[(&LogFilter, u64, u64)], nodes_list: Option<&str>) {
    crate::here();
    let reads: Vec<(&LogFilter, u64, u64)> = reads.iter().map(|(f, from, to)| (*f, floor(chain, f, *from), *to)).collect();
    zikaron_anchor::scan::logs_ahead(nodes, chain, &reads, nodes_list)
}

pub fn logs_agreed(nodes: Vec<Box<dyn Endpoint + Send>>, chain: u64, filter: &LogFilter, from: u64, to: u64) -> AgreedLogs {
    crate::here();
    let _all = (!crate::nodes::only_shown()).then(crate::action::unhurried);
    zikaron_anchor::scan::logs_agreed(nodes, chain, filter, floor(chain, filter, from), to)
}
