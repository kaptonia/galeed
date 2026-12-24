use crate::chaintime::ChainNow;
use crate::lang::{t, Key};
use crate::watch::Seat;
use galeed_ui::palette::Tone;
use galeed_venue::seat::STATES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Offer,
    OfferPast,
    InHand,
    InHandPast,
    Disputed,
    DisputedPast,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Offers,
    InHand,
    Ended,
}

impl Shelf {
    pub const ALL: [Shelf; 3] = [Shelf::Offers, Shelf::InHand, Shelf::Ended];

    pub fn label(self) -> &'static str {
        t(match self {
            Shelf::Offers => Key::WatchGroupOffers,
            Shelf::InHand => Key::GuildColInFlight,
            Shelf::Ended => Key::CasesFilterEnded,
        })
    }
}

pub fn taken_on(accepted: u64) -> bool {
    accepted > 0
}

impl Stage {
    pub fn of(seat: &Seat, now: ChainNow) -> Stage {
        Stage::at(seat.accepted, &seat.state_name, seat.window_end, now)
    }

    pub fn at(accepted: u64, state_name: &str, window_end: u64, now: ChainNow) -> Stage {
        if galeed_venue::seat::is_final(state_name) {
            return Stage::Ended;
        }
        let past = crate::seat_desk::past_window(window_end, now);
        match (taken_on(accepted), state_name == STATES[1], past) {
            (false, _, false) => Stage::Offer,
            (false, _, true) => Stage::OfferPast,
            (_, true, false) => Stage::Disputed,
            (_, true, true) => Stage::DisputedPast,
            (_, false, false) => Stage::InHand,
            (_, false, true) => Stage::InHandPast,
        }
    }

    pub fn past(self) -> bool {
        matches!(self, Stage::OfferPast | Stage::InHandPast | Stage::DisputedPast)
    }

    pub fn offered(self) -> bool {
        matches!(self, Stage::Offer | Stage::OfferPast)
    }

    pub fn disputed(self) -> bool {
        matches!(self, Stage::Disputed | Stage::DisputedPast)
    }

    pub fn ended(self) -> bool {
        self == Stage::Ended
    }

    pub fn shelf(self) -> Shelf {
        match self {
            Stage::Offer => Shelf::Offers,
            Stage::InHand | Stage::InHandPast | Stage::Disputed | Stage::DisputedPast => Shelf::InHand,
            Stage::OfferPast | Stage::Ended => Shelf::Ended,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Stage::Offer => Tone::Blue,
            Stage::InHand => Tone::Ok,
            Stage::OfferPast | Stage::InHandPast | Stage::Disputed | Stage::DisputedPast => Tone::Warn,
            Stage::Ended => Tone::Grey,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_moment_of_a_seat_is_one_stage_and_a_clock_not_read_is_not_past() {
        let at = |accepted: u64, state: &str, now: u64| Stage::at(accepted, state, 100, ChainNow::at(now));
        for (accepted, state, now, stage, shelf) in [
            (0, STATES[0], 50, Stage::Offer, Shelf::Offers),
            (0, STATES[0], 0, Stage::Offer, Shelf::Offers),
            (0, STATES[0], 101, Stage::OfferPast, Shelf::Ended),
            (9, STATES[0], 100, Stage::InHand, Shelf::InHand),
            (9, STATES[0], 101, Stage::InHandPast, Shelf::InHand),
            (9, STATES[1], 50, Stage::Disputed, Shelf::InHand),
            (9, STATES[1], 101, Stage::DisputedPast, Shelf::InHand),
            (9, STATES[2], 101, Stage::Ended, Shelf::Ended),
            (0, STATES[5], 101, Stage::Ended, Shelf::Ended),
        ] {
            let got = at(accepted, state, now);
            assert_eq!((got, got.shelf()), (stage, shelf), "{accepted} {state} {now}");
            assert_eq!(got.past(), got.tone() == Tone::Warn && got != Stage::Disputed, "{got:?}: what is past is never green");
        }
        assert_eq!(Stage::at(0, STATES[0], 0, ChainNow::at(9_999)), Stage::Offer, "no window, no clock");
    }
}
