pub fn named(labels: &[(String, String)], chain: u64, key: &str) -> Option<String> {
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    let k = crate::roster::written_address(key);
    labels.iter().find(|(a, _)| *a == k).map(|(_, l)| l.clone()).or_else(|| crate::amanah::kinds::preset_for(chain, key).map(|p| p.name().to_string()))
}

pub fn name_of(labels: &[(String, String)], chain: u64, key: &str) -> String {
    named(labels, chain, key).unwrap_or_else(|| crate::window::desk::rail::short(key.trim()))
}

pub fn of_quote_key(labels: &[(String, String)], key: &str) -> String {
    let mut parts = key.split(crate::amanah::KEY_SEP);
    let chain = parts.next().and_then(|c| c.trim().parse().ok()).unwrap_or(0);
    parts.next().map(|v| name_of(labels, chain, v)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_venue_is_named_by_the_note_then_the_preset_then_short() {
        let eravon = "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f";
        let preset = crate::amanah::kinds::presets()[0].name().to_string();
        assert_eq!(name_of(&[], 11155111, eravon), preset);
        assert_eq!(name_of(&[(crate::roster::written_address(eravon), "我的担保".into())], 11155111, eravon), "我的担保");
        assert_eq!(name_of(&[], 5, eravon), crate::window::desk::rail::short(eravon));
        let addr = format!("0x{}", "44".repeat(20));
        assert_eq!(name_of(&[], 11155111, &addr), crate::window::desk::rail::short(&addr));
        assert_eq!(of_quote_key(&[], &crate::amanah::quote_key(11155111, eravon, Some(&addr))), preset);
    }
}
