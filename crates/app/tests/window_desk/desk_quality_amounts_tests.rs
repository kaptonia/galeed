use super::*;

#[test]
fn a_members_figures_are_written_in_the_units_of_each_chains_token_never_the_smallest_unit() {
    let _turn = crate::desk_port::bench::turn();
    let d = std::env::temp_dir().join(format!("quality-amounts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (first, other) = (galeed_cli::chain::first().id, 10);
    let token = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c";
    crate::tokens::add(&d, first, token, "USDX", &|_| crate::tokens::Reading::Decimals(6, false)).unwrap();
    crate::tokens::add(&d, other, token, "USDX", &|_| crate::tokens::Reading::Decimals(18, false)).unwrap();
    let mut s = Shell::new(d.clone());
    s.reread_tokens();
    let seat = |chain: u64, raw: &str| (crate::watch::Item { chain_id: chain, ..Default::default() }, crate::watch::Seat { token: token.into(), amount: crate::money::Raw::of(raw), ..Default::default() });
    let p = Profile { seats: vec![seat(first, "20000000"), seat(other, "3000000000000000000"), seat(other, "4000000000000000000")], ..Profile::default() };
    let got = amounts_line(&s, &p);
    assert_eq!(got.len(), 2, "one sum a chain: {got:?}");
    assert!(got[0].starts_with("20") && got[0].contains("USDX") && !got[0].contains("20000000"), "{got:?}");
    assert!(got[1].starts_with('7') && got[1].contains("USDX"), "victim: one who reads seven whole coins as a figure of twenty digits: {got:?}");
    let _ = std::fs::remove_dir_all(&d);
}
