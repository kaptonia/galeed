use super::*;

fn two_cases() -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[7u8; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    for c in ["a1", "b2"] {
        s.seats.push(watch::Seat { case_id: format!("0x{}", c.repeat(32)), ..watch::Seat::default() });
    }
    s.cases_read = true;
    (turn, s)
}

fn key_of(s: &Shell, i: usize) -> String {
    crate::verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key()
}

#[test]
fn a_dispatch_frame_lands_on_its_own_case() {
    let (_turn, mut s) = two_cases();
    let (a, b) = (key_of(&s, 0), key_of(&s, 1));
    assert_eq!(Frame::parse(&Frame::DispatchDraft(a.clone()).name()), Some(Frame::DispatchDraft(a.clone())), "the frame's name carries the case key");
    assert_eq!(s.dispatch_on(&a), Some(0));
    assert_eq!(s.pick.key(), a);
    assert_eq!(s.dispatch_on(&b), Some(1), "forward to the other case's page");
    assert_eq!(s.pick.key(), b);
    assert_eq!(s.dispatch_on(&a), Some(0), "back: the first case again");
    assert_eq!(s.pick.key(), a, "picked again, not the case picked last");
    assert_eq!(s.dispatch_on("0x0~0x9~0"), None, "a case not read picks nothing");
    assert_eq!(s.pick.key(), a);
}

#[test]
fn a_hand_pointer_does_not_follow_into_another_case() {
    let (_turn, mut s) = two_cases();
    let (a, b) = (key_of(&s, 0), key_of(&s, 1));
    s.dispatch_on(&a);
    s.dispatch_hand_pointer = "0x00000000000000000000000000000000000000c3".into();
    s.dispatch_on(&a);
    assert!(!s.dispatch_hand_pointer.is_empty(), "the same case keeps it");
    s.dispatch_on(&b);
    assert!(s.dispatch_hand_pointer.is_empty(), "another case starts with none");
}
