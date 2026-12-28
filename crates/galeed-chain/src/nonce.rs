use crate::endpoints::{Endpoints, Nodes};
use crate::node::{Endpoint, NodeAddr};
use crate::trouble::Trouble;

pub use zikaron_anchor::nonce::{Gap, Own};

pub fn pick(eps: &[Endpoint], chain: u64, from: &[u8; 20], own: &[Own]) -> Option<u64> {
    crate::here();
    zikaron_anchor::nonce::pick(eps, chain, from, seen(own))
}


pub fn next(eps: &[Endpoint], chain: u64, from: &[u8; 20], own: &[Own]) -> Result<u64, Trouble> {
    crate::here();
    zikaron_anchor::nonce::next(eps, chain, from, seen(own))
}

pub fn gap(eps: &[Endpoint], chain: u64, from: &[u8; 20], own: &[Own], nonce: u64) -> Option<Gap> {
    crate::here();
    zikaron_anchor::nonce::gap(eps, chain, from, seen(own), nonce)
}


fn seen(own: &[Own]) -> &[Own] {
    own
}


fn rows(nodes: &Nodes, eps: &Endpoints, chain: u64) -> Vec<Endpoint> {
    let mut places: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for name in eps.of(chain) {
        let place = nodes.place(name);
        if !places.contains(&place) {
            places.push(place);
            out.push(Endpoint::at(chain, NodeAddr::new(name.clone())));
        }
    }
    out
}

pub fn joined(rows: impl IntoIterator<Item = Own>) -> Vec<Own> {
    let mut out: Vec<Own> = Vec::new();
    for o in rows {
        if !out.iter().any(|x| x.tx == o.tx) {
            out.push(o);
        }
    }
    out
}

fn past(picked: u64, landed: &[Own], own: &[Own]) -> u64 {
    let Some(used) = landed.iter().map(|o| o.nonce).max() else { return picked };
    if picked > used {
        return picked;
    }
    let mut at = used.saturating_add(1);
    while own.iter().any(|o| o.nonce == at) {
        at = at.saturating_add(1);
    }
    at
}

pub fn next_through<E>(nodes: &Nodes, eps: &Endpoints, chain: u64, from: &[u8; 20], own: &[Own], unheard: impl FnOnce() -> Result<u64, E>) -> Result<u64, E> {
    let mine = |o: &Own| o.chain.is_none_or(|c| c == chain) && o.from.is_none_or(|f| f == *from);
    let landed = crate::phase::landed_numbers(chain, from);
    let own = joined(landed.iter().chain(own).filter(|o| mine(o)).cloned());
    let picked = match crate::node::through(nodes, || pick(&rows(nodes, eps, chain), chain, from, &own)) {
        Some(n) => n,
        None => unheard()?,
    };
    Ok(past(picked, &landed, &own))
}

pub fn gap_through(nodes: &Nodes, eps: &Endpoints, chain: u64, from: &[u8; 20], own: &[Own], nonce: u64) -> Option<Gap> {
    let own = joined(crate::phase::landed_numbers(chain, from).into_iter().chain(own.iter().cloned()));
    crate::node::through(nodes, || gap(&rows(nodes, eps, chain), chain, from, &own, nonce))
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::json::Value;

    const CHAIN: u64 = 1;
    const ME: [u8; 20] = [0xab; 20];
    const COUNT: &str = "eth_getTransactionCount";

    fn own(nonce: u64) -> Own {
        Own { chain: Some(CHAIN), from: Some(ME), nonce, tx: [nonce as u8; 32] }
    }

    fn eps() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["a","b"]}]}"#).unwrap()
    }

    struct Says {
        latest: Option<u64>,
        pending: Option<u64>,
        holds: Vec<u64>,
    }

    fn says(latest: u64, pending: u64, holds: &[u64]) -> Says {
        Says { latest: Some(latest), pending: Some(pending), holds: holds.to_vec() }
    }

    fn nodes(tag: &str, both: [Says; 2]) -> Nodes {
        crate::patience::set_waits(Some(std::time::Duration::ZERO));
        let who = Value::Str(galeed::hexform::encode(&ME));
        let row = |x: &Says| {
            let said = |n: Option<u64>| n.map_or_else(|| Err(galeed::json::read_open(br#"{"message":"busy"}"#).unwrap()), |n| Ok(Value::Str(format!("0x{n:x}"))));
            let mut out = vec![(COUNT, Value::Arr(vec![who.clone(), Value::Str("latest".into())]), said(x.latest)), (COUNT, Value::Arr(vec![who.clone(), Value::Str("pending".into())]), said(x.pending))];
            out.extend((0..12u64).map(|n| {
                let tx = Value::Obj(vec![("from".into(), who.clone()), ("nonce".into(), Value::Str(format!("0x{n:x}")))]);
                ("eth_getTransactionByHash", Value::Arr(vec![Value::Str(galeed::hexform::encode(&[n as u8; 32]))]), Ok(if x.holds.contains(&n) { tx } else { Value::Null }))
            }));
            out
        };
        Nodes::answering(tag, &[("a", row(&both[0])), ("b", row(&both[1]))])
    }

    fn next_of(tag: &str, both: [Says; 2], own: &[Own]) -> Result<u64, &'static str> {
        next_through(&nodes(tag, both), &eps(), CHAIN, &ME, own, || Err("unheard"))
    }

    #[test]
    fn a_number_one_node_alone_counts_is_no_reason_to_step_over_the_empty_one() {
        assert_eq!(next_of("gap-alone", [says(5, 6, &[]), says(5, 5, &[])], &[]), Ok(5), "victim: a judge whose every later transaction waits for ever behind one that a node knew and let go");
        assert_eq!(next_of("two-count", [says(5, 6, &[]), says(5, 6, &[])], &[]), Ok(6));
        assert_eq!(next_of("mine-held", [says(5, 6, &[5]), says(5, 5, &[])], &[own(5)]), Ok(6), "victim: a judge whose anchoring batch, known to one node so far, is replaced by the registration sent right after it");
        assert_eq!(next_of("private", [says(5, 6, &[]), says(5, 5, &[])], &[own(5)]), Ok(6), "a node that keeps its pool to itself counts it and shows no hash");
        assert_eq!(next_of("dropped", [says(5, 5, &[]), says(5, 5, &[])], &[own(5)]), Ok(5));
    }

    #[test]
    fn what_waits_is_counted_whichever_node_is_behind_and_whatever_block_is_pinned() {
        let _round = crate::phase::open();
        crate::phase::landed(CHAIN, 9);
        assert_eq!(next_of("t126", [says(5, 7, &[]), says(5, 7, &[])], &[]), Ok(7), "victim: a send still in the pool, replaced by the next one that was given its number");
    }

    #[test]
    fn the_second_send_of_one_run_takes_the_number_after_the_first_while_every_node_is_behind() {
        let behind = || [says(5, 5, &[]), says(5, 5, &[])];
        {
            let _round = crate::phase::open();
            crate::phase::landed_number(own(5));
            assert_eq!(next_of("t129", behind(), &[]), Ok(6), "victim: a judge whose old key keeps its balance, the second send refused for a number already used");
            assert_eq!(next_of("t129-behind-its-own", behind(), &[own(6)]), Ok(7), "one more of this key's stands in the queue");
            assert_eq!(next_of("t129-further", [says(5, 8, &[]), says(5, 8, &[])], &[]), Ok(8), "what the nodes count further stands");
            assert_eq!(next_through(&nodes("t129-other-key", behind()), &eps(), CHAIN, &[0xcd; 20], &[], || Ok::<u64, ()>(3)), Ok(3), "another key's landing says nothing of this one");
        }
        assert_eq!(next_of("t129-over", behind(), &[]), Ok(5), "a new run starts from what the nodes say");
    }

    #[test]
    fn a_number_nobody_answers_is_asked_for_again_the_way_every_reading_is() {
        let silent = || Says { latest: None, pending: None, holds: Vec::new() };
        assert_eq!(next_of("silent", [silent(), silent()], &[]), Err("unheard"));
        assert_eq!(next_of("one-answers", [says(5, 6, &[]), silent()], &[]), Ok(6), "one node alone answers: its own count, as before");
    }

    #[test]
    fn a_kept_number_behind_an_empty_one_is_named_and_a_silent_node_never_makes_one() {
        let at = |tag: &str, both: [Says; 2], own: &[Own], nonce: u64| gap_through(&nodes(tag, both), &eps(), CHAIN, &ME, own, nonce);
        assert_eq!(at("gap", [says(5, 5, &[]), says(5, 5, &[])], &[own(6)], 6), Some(Gap { next: 5, nonce: 6 }));
        assert_eq!(at("none", [says(5, 5, &[]), says(5, 5, &[])], &[own(5)], 5), None);
        assert_eq!(at("filled", [says(5, 6, &[5]), says(5, 5, &[])], &[own(5), own(6)], 6), None, "the one before it waits in a pool");
        assert_eq!(at("silent", [says(5, 5, &[]), Says { latest: None, pending: None, holds: Vec::new() }], &[own(6)], 6), None, "victim: one refused a resend because a node was down");
    }

    #[test]
    fn the_questions_go_to_the_nodes_of_the_caller_and_one_place_is_asked_once() {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        struct One(String, std::sync::Arc<std::sync::Mutex<Vec<String>>>);
        impl crate::rpc::Endpoint for One {
            fn call(&mut self, m: &str, _: &crate::json::Value) -> Result<crate::wire::W, crate::rpc::Trouble> {
                self.1.lock().unwrap().push(format!("{} {m}", self.0));
                Ok(crate::wire::parse(b"\"0x5\"").unwrap())
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let log = asked.clone();
        let nodes = Nodes::new(move |name| ("one-place".into(), Ok(Box::new(One(name.to_string(), log.clone())) as Box<dyn crate::rpc::Endpoint + Send>)));
        assert_eq!(next_through(&nodes, &eps(), CHAIN, &ME, &[], || Err(())), Ok(5));
        assert_eq!(*asked.lock().unwrap(), [format!("a {COUNT}"), format!("a {COUNT}")], "victim: one whose node written twice vouches for itself");
    }
}
