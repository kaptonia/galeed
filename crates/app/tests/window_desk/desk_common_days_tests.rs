#[test]
fn a_typed_count_of_days_is_whole_or_refused_and_an_empty_field_keeps_the_old_one() {
    assert_eq!(super::days_typed("", 9).ok(), Some(9));
    assert_eq!(super::days_typed(" 7 ", 9).ok(), Some(7));
    for bad in ["3o", "-5", "１４", "2.5"] {
        assert!(super::days_typed(bad, 9).is_err(), "{bad}");
    }
}
