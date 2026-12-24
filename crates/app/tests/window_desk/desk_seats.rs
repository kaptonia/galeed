use super::*;

#[test]
fn the_seat_venue_form_follows_its_state_and_a_final_seat_has_none() {
    let seat = |accepted: u64, state: usize| crate::watch::Seat { accepted, state_name: galeed_venue::seat::STATES[state].into(), ..crate::watch::Seat::default() };
    let personal = galeed_cli::names::TRACK_PERSONAL;
    assert_eq!(venue_form_of(&seat(0, 0), personal), Some(seat_desk::VENUE_FORMS[0]), "个人轨要约席是拒单");
    assert_eq!(venue_form_of(&seat(0, 0), "guild"), Some(seat_desk::VENUE_FORMS[1]), "行会轨未接席是拒抽选");
    assert_eq!(venue_form_of(&seat(1, 0), personal), Some(seat_desk::VENUE_FORMS[2]), "已接未争是争议前");
    assert_eq!(venue_form_of(&seat(1, 1), personal), Some(seat_desk::VENUE_FORMS[3]), "争议中");
    for state in 2..6 {
        assert_eq!(venue_form_of(&seat(1, state), galeed_cli::names::TRACK_PERSONAL), None, "终局席无可退");
    }
}
