use crate::seat_desk::{self, Stampable};
use crate::state::Shell;

pub fn stampable(s: &Shell) -> Vec<Stampable> {
    s.seats
        .iter()
        .enumerate()
        .filter(|(i, x)| seat_desk::window_passed(x, s.now_on(s.seat_items.get(*i).map_or(0, |it| it.chain_id))))
        .map(|(i, x)| Stampable {
            chain: s.seat_items.get(i).map_or(0, |it| it.chain_id),
            case_id: x.case_id.clone(),
            seat: x.seat,
            contract: s.seat_items.get(i).map(|it| x.venue_at(it).to_string()).unwrap_or_default(),
            to: if x.disputed() { galeed_venue::seat::STATES[4].to_string() } else { galeed_venue::seat::STATES[5].to_string() },
            self_harm: x.disputed(),
        })
        .collect()
}

pub(crate) const NOTE: &str = "exit.note";

pub(crate) const BATCH: &str = "stamp.batch";
