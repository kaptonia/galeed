use super::*;

#[test]
fn the_preview_shows_the_address_it_goes_out_from() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[5u8; 16], "guild");
    let moved = "0x00000000000000000000000000000000000000c8";
    let mut s = Shell::new(d.clone());
    s.seat_key = Some(me.clone());
    assert_eq!(s.account().as_deref(), Some(me.as_str()), "未换钥:户即本钥");
    let before = scroll_sections(&s, &me, &roster::Draft::default());
    assert_eq!(before[0].1, roster::written_address(&me));
    crate::moves::keep_moved(&d, &me, &me, moved).expect("记户");
    let after = scroll_sections(&s, &me, &roster::Draft::default());
    assert_eq!(after[0].1, moved, "换钥后预览现钥:{after:?}");
    assert_eq!(after[1].1, galeed_roster::pointer_string(s.wire.chain_id, moved), "指针同一址");
}
