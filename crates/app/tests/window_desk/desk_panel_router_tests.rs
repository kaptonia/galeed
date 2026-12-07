use super::*;

#[test]
fn the_router_keys_table_and_its_refusal_in_words() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    assert_eq!(router_table("").unwrap(), galeed_anchor::router::catch_all(), "none chosen: one catch-all uniform rule");
    let dir = std::env::temp_dir().join(format!("gd-t86-router-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("rules.json");
    std::fs::write(&bad, r#"[{"mode":"random"}]"#).unwrap();
    let said = router_table(&bad.display().to_string()).unwrap_err();
    assert_eq!(crate::desk_fault::Fault::of(said.clone()).human(), "规则表的格式不对", "{said}");
    std::fs::write(&bad, "not json").unwrap();
    let said = router_table(&bad.display().to_string()).unwrap_err();
    assert_eq!(crate::desk_fault::Fault::of(said.clone()).human(), "规则表的格式不对", "{said}");
    std::fs::write(&bad, r#"[{"mode":"weighted","pool":["0x00000000000000000000000000000000000000a1"],"weights":[]}]"#).unwrap();
    let table = router_table(&bad.display().to_string()).unwrap();
    assert_eq!(galeed_venue::seat::router_rules_of(&table).err(), Some("bad-weights"));
    assert_eq!(crate::desk_fault::Fault::of(galeed_cli::names::PANEL_ROUTER_TABLE).human(), "路由器规则表通不过标准的核对");
    let _ = std::fs::remove_dir_all(&dir);
}
