use crate::node::Endpoint;

pub fn node_list(eps: &[Endpoint], chain: u64) -> String {
    galeed_chain::settled::nodes_of(galeed_chain::endpoints::places_of(eps.iter().filter(|e| e.chain == chain).map(|e| e.url.for_transport())).iter().map(String::as_str))
}

pub fn scan_tail(r: &galeed_chain::scan::Refusal) -> String {
    format!("{}:{}", r.code(), r.detail())
}

