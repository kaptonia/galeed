pub fn named(labels: &[(String, String)], _chain: u64, key: &str) -> Option<String> {
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    let k = crate::roster::written_address(key);
    labels.iter().find(|(a, _)| *a == k).map(|(_, l)| l.clone()).or_else(|| crate::amanah::kinds::by_code(key).map(|p| p.name().to_string()))
}

pub fn name_of(labels: &[(String, String)], chain: u64, key: &str) -> String {
    named(labels, chain, key).unwrap_or_else(|| crate::deskcore::rail::short(key.trim()))
}

pub fn key_parts(key: &str) -> Option<(u64, &str)> {
    let mut parts = key.split(crate::amanah::KEY_SEP);
    let chain = parts.next().and_then(|c| c.trim().parse().ok()).unwrap_or(0);
    parts.next().map(|v| (chain, v))
}

pub fn of_quote_key(labels: &[(String, String)], key: &str) -> String {
    key_parts(key).map(|(chain, v)| name_of(labels, chain, v)).unwrap_or_default()
}

pub fn on_chain(name: String, home: &[u64], chain_word: impl FnOnce() -> String) -> String {
    if home.len() < 2 {
        return name;
    }
    format!("{name} \u{b7} {}", chain_word())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_venue_is_named_with_its_chain_only_in_a_home_on_two_chains_or_more() {
        assert_eq!(on_chain("0xcf7e…0fc9".into(), &[1], || unreachable!()), "0xcf7e…0fc9", "一条链的家字面不变");
        assert_eq!(on_chain("0xcf7e…0fc9".into(), &[], || unreachable!()), "0xcf7e…0fc9");
        assert_eq!(on_chain("0xcf7e…0fc9".into(), &[1, 424_291], || "424291".into()), "0xcf7e…0fc9 \u{b7} 424291", "两条链的家名里带链名");
        assert_eq!(key_parts(&crate::amanah::quote_key(10, "0xab", Some("0xcd"))), Some((10, "0xab")));
    }

    #[test]
    fn a_venue_is_named_by_the_note_then_the_preset_then_short() {
        let eravon = "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f";
        let (new, preset) = (crate::amanah::kinds::presets()[0].name().to_string(), crate::amanah::kinds::presets()[1].name().to_string());
        assert_eq!(name_of(&[], 11155111, "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519"), new);
        assert_ne!(new, preset, "victim: a judge who cannot tell which contract a case is on");
        assert_eq!(name_of(&[], 11155111, eravon), preset);
        assert_eq!(name_of(&[(crate::roster::written_address(eravon), "我的担保".into())], 11155111, eravon), "我的担保");
        assert_eq!(name_of(&[], 11155420, eravon), preset, "the code names the venue on a chain outside the table too");
        assert_eq!(name_of(&[], 5, &format!("0x{}", "00".repeat(32))), crate::deskcore::rail::short(&format!("0x{}", "00".repeat(32))));
        let addr = format!("0x{}", "44".repeat(20));
        assert_eq!(name_of(&[], 11155111, &addr), crate::deskcore::rail::short(&addr));
        assert_eq!(of_quote_key(&[], &crate::amanah::quote_key(11155111, eravon, Some(&addr))), preset);
    }
}
