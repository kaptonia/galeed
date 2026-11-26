use super::*;

#[test]
fn a_kit_is_picked_by_its_id_whatever_order_the_list_comes_back_in() {
    let kit = |id: &str| Value::Obj(vec![("id".to_string(), Value::Str(id.into()))]);
    let pick = KitPick::Listed("b".into());
    assert_eq!(kit_choice(&pick, &[kit("a"), kit("b")], ""), Ok(crate::reports::Kit::Listed("b".into())));
    assert_eq!(kit_choice(&pick, &[kit("b"), kit("c"), kit("a")], ""), Ok(crate::reports::Kit::Listed("b".into())), "重排后仍是 b");
    assert_eq!(kit_choice(&pick, &[kit("a")], ""), Err(KIT_GONE), "b 不在即拒,不落到别的");
}
