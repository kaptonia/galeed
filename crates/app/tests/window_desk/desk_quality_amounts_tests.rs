use super::*;

#[test]
fn a_members_figures_are_written_in_their_tokens_units_never_the_smallest_unit() {
    let d = std::env::temp_dir().join(format!("quality-amounts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let token = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c";
    crate::tokens::add(&d, galeed_cli::chain::first().id, token, "USDX", &|_| crate::tokens::Reading::Decimals(6, false)).unwrap();
    let nums = Value::Obj(vec![(
        key::AMOUNTS.to_string(),
        Value::Arr(vec![Value::Obj(vec![(key::AMOUNT.to_string(), Value::Str("20000000".into())), (key::TOKEN.to_string(), Value::Str(token.into()))])]),
    )]);
    let got = amounts_line(&crate::tokens::list(&d, galeed_cli::chain::first().id), &nums);
    assert_eq!(got.len(), 1);
    assert!(got[0].starts_with("20") && got[0].contains("USDX") && !got[0].contains("20000000"), "{got:?}");
    let _ = std::fs::remove_dir_all(&d);
}
