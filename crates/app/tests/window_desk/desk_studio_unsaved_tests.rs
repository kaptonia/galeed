use super::*;

#[test]
fn a_change_marks_only_the_tab_that_shows_it() {
    let kept = Draft { items: vec![amanah::Item::default()], ..Draft::default() };
    assert_eq!(tabs_changed(&kept, &kept), [false; 7], "没改即无一页签标");
    let text = Draft { text_md: "x".into(), ..kept.clone() };
    assert_eq!(tabs_changed(&text, &kept), [false, false, false, false, true, false, false]);
    let mut venue = kept.clone();
    venue.items[0].contract = "0x1".into();
    assert_eq!(tabs_changed(&venue, &kept), [false, true, false, false, false, false, false]);
    let mut mode = kept.clone();
    mode.items[0].acceptance.mode = "x".into();
    assert_eq!(tabs_changed(&mode, &kept), [true, false, false, false, false, false, false]);
    let more = Draft { items: vec![amanah::Item::default(), amanah::Item::default()], ..kept.clone() };
    assert!(tabs_changed(&more, &kept)[1], "多一个场所标场所页签");
}
