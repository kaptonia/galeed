use super::*;

#[test]
fn a_refusal_carries_the_network_as_its_number_and_the_page_says_its_name() {
    crate::lang::set(crate::lang::Lang::Zh);
    for why in [crate::endpoints::R_NO_NODES, "chain-unreadable"] {
        let bare = refusal_sentence(&Refusal::named(why.to_string()));
        let said = refusal_sentence(&Refusal::named(format!("{why}:chain=10")));
        assert!(said.starts_with(&bare) && said.contains("OP Mainnet"), "victim: one told a network cannot be read and not which: {said}");
    }
}

#[test]
fn a_node_named_in_a_scans_answer_is_carried_by_its_networks_number_and_read_by_its_name() {
    let place = crate::lang::who_named(&crate::lang::at_chain(10, "one.example"));
    let detail = crate::lang::who_detail(&[(place, "null".to_string())]);
    assert!(detail.starts_with("@10 \u{b7} one.example="), "victim: a script whose detail reads differently in each language: {detail}");
    let said = [crate::lang::Lang::Zh, crate::lang::Lang::En].map(|l| {
        crate::lang::set(l);
        refusal_sentence(&Refusal::named(format!("chain-unreadable:{detail}")))
    });
    assert!(said.iter().all(|s| s.contains("OP Mainnet \u{b7} one.example")), "{said:?}");
    crate::lang::set(crate::lang::Lang::Zh);
}
