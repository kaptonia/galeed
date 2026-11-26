use galeed_glue::door::Reply;

#[test]
fn an_integer_past_the_law_bound_is_refused_by_name_and_writes_no_frame() {
    let bound = (1u64 << 53) - 1;
    let at = Reply::Wrote { entry_id: "e".into(), ledger: "/l".into(), seq: bound };
    assert!(at.to_bytes().is_ok(), "exactly the bound writes");
    let past = Reply::Wrote { entry_id: "e".into(), ledger: "/l".into(), seq: bound + 1 };
    assert_eq!(past.to_bytes().map_err(|t| t.name()), Err("E_NUMBER"), "one past it is the canonical form's refusal");
    let widest = Reply::Anchored { tx: "t".into(), block: u64::MAX };
    assert_eq!(widest.to_bytes().map_err(|t| t.name()), Err("E_NUMBER"));
}
