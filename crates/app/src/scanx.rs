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
    let s = galeed_send::scanx::scan_from_kept(eps, basis, starts, record).map_err(|t| nodes_named(Fault::from(t)))?;
    Ok(Scanned { fragment: s.fragment, single_source: s.sourcing != galeed_scan::scan::SOURCING_AGREED, asked: eps.len(), unanswered: s.silent })
}

pub fn unread_chain(face: &Value) -> Option<u64> {
    use galeed_scan::scan::{NO_AUDIT, RECEIPT_UNREADABLE};
    face.get(galeed_cli::names::K_REASON).and_then(Value::as_str).filter(|r| [NO_AUDIT, RECEIPT_UNREADABLE].contains(r))?;
    face.get(galeed::tokens::Key::ChainId.as_str()).and_then(Value::as_int)
}

pub fn nodes_named(f: Fault) -> Fault {
    let Some((chain, face)) = galeed::json::read_open(f.tail().as_bytes()).and_then(|v| Some((unread_chain(&v)?, v))) else { return f };
    let who: Vec<(String, String)> = galeed_chain::consensus::who_in(&face).into_iter().map(|(at, said)| (crate::lang::who_named(&crate::lang::at_chain(chain, at.trim_start_matches("https://"))), said)).collect();
    let Value::Obj(members) = face else { return f };
    let said = crate::publish::says_of(&Value::Obj(members.into_iter().filter(|(k, _)| k != galeed_chain::consensus::K_WHO).chain((!who.is_empty()).then(|| (galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(&who)))).collect()));
    f.said_as(Some(crate::lang::both_of(|| crate::deskcore::refusal_sentence(&crate::actions::Refusal::named(said.clone())))))
}

pub fn receipt_said(name: &str, rest: &[&str]) -> Option<(String, Option<String>)> {
    use crate::lang::{fill1, filln, t, Key, Who};
    if name != galeed_scan::scan::RECEIPT_UNREADABLE {
        return None;
    }
    let who = rest.iter().find_map(|d| crate::lang::who_of_detail(d)).unwrap_or_default();
    let place = |w: &Who| match w {
        Who::Named(at) => crate::lang::chain_of_place(at).map_or(at.as_str(), |(_, host)| host).trim_start_matches("https://").trim_start_matches("http://").to_string(),
        Who::Nth(n) => n.to_string(),
    };
    let (none, other): (Vec<&(Who, String)>, Vec<&(Who, String)>) = who.iter().partition(|(_, said)| said.starts_with(galeed_scan::scan::NO_RECEIPT));
    let mut parts: Vec<String> = none.iter().map(|(w, _)| fill1(Key::RefusalWhoNoReceipt, &place(w))).collect();
    parts.extend(other.iter().map(|(w, said)| {
        let status = said.split(' ').next().and_then(|x| x.strip_prefix("HTTP_"));
        if status == Some("429") || galeed_chain::said::says_rate_limited(&galeed_chain::rpc::Trouble::Node(said.clone())) {
            return format!("{}: {}", place(w), t(Key::NetSaidLimited));
        }
        filln(Key::RefusalWhoNode, &[&place(w), &status.map_or_else(|| said.clone(), |x| format!("HTTP {x}"))])
    }));
    parts.extend(rest.iter().filter(|d| galeed::hexform::is_hex32(d)).map(|d| d.to_string()));
    let chain = rest.iter().find_map(|d| chain_detail(d));
    let head = t(Key::RefusalReceiptUnreadable);
    let head = chain.map_or_else(|| head.to_string(), |c| format!("{} \u{b7} {head}", crate::own::chains_said(&[c])));
    Some((head, (!parts.is_empty()).then(|| parts.join(t(Key::RefusalDetailJoin)))))
}

pub fn chain_detail(d: &str) -> Option<u64> {
    d.strip_prefix(galeed::tokens::Key::ChainId.as_str())?.strip_prefix('=')?.trim().parse().ok()
}

pub fn unread_on(said: &str, chain: u64) -> bool {
    if let Some(face) = said.find('{').and_then(|i| galeed::json::read_open(&said.as_bytes()[i..])) {
        return unread_chain(&face) == Some(chain);
    }
    let of_chain = |d: &str| chain_detail(d) == Some(chain);
    let of_node = |d: &str| crate::lang::who_of_detail(d).is_some_and(|w| w.iter().any(|(n, _)| matches!(n, crate::lang::Who::Named(at) if crate::lang::chain_of_place(at).is_some_and(|(c, _)| c == chain))));
    let mut parts = said.split(crate::lang::DETAIL_JOIN);
    let head = parts.next().unwrap_or_default();
    [galeed_scan::scan::NO_AUDIT, galeed_scan::scan::RECEIPT_UNREADABLE].contains(&head) && parts.any(|d| of_chain(d) || of_node(d))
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

#[cfg(test)]
mod unread_tests {
    use super::*;
    use crate::publish::says_of;
    use galeed_scan::scan::ScanError;

    const TX: &str = "0xc167a69f132f006ef016bbcc32bb9adf2746b371ed4bfcfd73417c9fa2543308";

    fn unread(a: &str, b: &str) -> ScanError {
        ScanError::ReceiptUnreadable { chain_id: 11_155_420, tx: TX.into(), unread: vec![(a.into(), r#"{"code":-32005,"message":"over rate limit"}"#.into()), (b.into(), format!("{}{b} 16", galeed_scan::scan::NO_RECEIPT))] }
    }

    #[test]
    fn the_notice_the_ledger_page_and_the_network_page_say_one_sentence_naming_chain_node_and_transaction() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let own = nodes_named(Fault::known(crate::fault::Known::Unreachable, galeed::json::canonical_text(&unread("https://one.example", "https://two.example").face())));
        let net = galeed_cli::net::Net::of_rows(&[galeed_cli::net::Row { chain: 11_155_420, nodes: vec!["https://one.example/key-of-mine".into(), "https://two.example".into()], start: None }]).ok().expect("a net");
        let desk = says_of(&crate::audit::named_by(&net, unread("rpc-1", "rpc-2").face()));
        for l in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            crate::lang::set(l);
            let said = own.human().to_string();
            assert_eq!(said, crate::window::desk::ledger::audit_words(&desk), "{l:?}: one sentence in both places");
            for part in ["OP Sepolia", "one.example", crate::lang::t(crate::lang::Key::NetSaidLimited), "two.example", TX] {
                assert!(said.contains(part), "victim: a judge not told which node to change; {part}: {said}");
            }
            assert!(!said.contains("key-of-mine") && !said.contains("NO_RECEIPT") && !said.contains('{') && !said.contains("https"), "{said}");
            assert!(said.contains(&crate::lang::t(crate::lang::Key::RefusalWhoNoReceipt).replace("{0}", "")), "{said}");
            eprintln!("{said}");
        }
        crate::lang::set(crate::lang::Lang::Zh);
        for words in [own.tail(), desk.as_str()] {
            assert!(unread_on(words, 11_155_420) && !unread_on(words, 1) && !unread_on(words, 84_532), "{words}");
        }
        assert!(!unread_on("chain-unreadable", 11_155_420) && !unread_on("", 11_155_420));
    }

    #[test]
    fn a_reading_that_names_no_node_still_names_its_chain() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let face = ScanError::NotBorne { chain_id: 11_155_420, what: "logs", reading: "unavailable".into(), who: Vec::new(), unread: Vec::new() }.face();
        let said = says_of(&face);
        assert!(unread_on(&said, 11_155_420) && !unread_on(&said, 1), "{said}");
        assert!(crate::window::desk::ledger::audit_words(&said).contains("OP Sepolia"), "{said}");
        let other = Fault::known(crate::fault::Known::Unreachable, "plain words");
        assert_eq!(nodes_named(other.clone()).human(), other.human(), "any other failure keeps its words");
    }
}
