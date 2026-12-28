use crate::gstats::Class;
use crate::state::Shell;
use crate::watch::{Item, Seat};

pub fn whole(seats: impl IntoIterator<Item = Class>) -> Class {
    let rank = |c: &Class| match c {
        Class::Ended => 0,
        Class::Ruled => 1,
        Class::Offered => 2,
        Class::InFlight => 3,
        Class::Disputed => 4,
    };
    seats.into_iter().max_by_key(rank).unwrap_or(Class::Ended)
}


pub type Case = (u64, String, String);

pub fn case(chain: u64, at: &str, case_id: &str) -> Case {
    (chain, at.to_ascii_lowercase(), case_id.to_ascii_lowercase())
}

pub fn case_of(s: &Shell, i: usize) -> Case {
    let x = &s.seats[i];
    s.seat_items.get(i).map_or_else(|| case(0, &x.at, &x.case_id), |it| case(it.chain_id, x.venue_at(it), &x.case_id))
}

pub fn count(seats: impl IntoIterator<Item = Case>) -> usize {
    seats.into_iter().collect::<std::collections::HashSet<Case>>().len()
}


fn of_case(s: &Shell, chain: Option<u64>, at: &str, case_id: &str) -> Vec<usize> {
    let here = |x: &Seat, it: &Item| chain.is_none_or(|c| c == it.chain_id) && x.case_id.eq_ignore_ascii_case(case_id) && x.venue_at(it).eq_ignore_ascii_case(at);
    s.seats.iter().zip(&s.seat_items).enumerate().filter(|(_, (x, it))| here(x, it)).map(|(i, _)| i).collect()
}

pub fn to_rule(s: &Shell, at: &str, case_id: &str) -> Option<usize> {
    let all = of_case(s, None, at, case_id);
    let disputed = |i: &&usize| s.stage_at(**i).disputed();
    let ready = |i: &&usize| crate::resolve::not_to_rule(s.stage_at(**i), s.resolved.get(**i)).is_none();
    all.iter().filter(disputed).find(ready).or_else(|| all.iter().find(disputed)).or_else(|| all.iter().rev().find(|i| s.seats[**i].rungs > 0)).or(all.last()).copied()
}

pub fn claims_to_rule(s: &Shell, i: usize) -> Option<usize> {
    let (x, it) = (s.seats.get(i)?, s.seat_items.get(i)?);
    crate::standards::of(&x.code).filter(|k| k.claims && x.rungs == 0)?;
    Some(of_case(s, Some(it.chain_id), x.venue_at(it), &x.case_id).into_iter().filter(|k| s.seats[*k].rungs > 0 && s.stage_at(*k).disputed()).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_stands_where_its_most_open_seat_stands() {
        use Class::*;
        for (form, seats, want) in [
            ("a standing seat alone", vec![InFlight], InFlight),
            ("a standing seat and a claim in dispute", vec![InFlight, Disputed, Ruled], Disputed),
            ("its last claim ruled, the contract going on", vec![InFlight, Ruled, Ruled], InFlight),
            ("a judge who left and the next one's offer", vec![Ended, Offered], Offered),
            ("the contract over, one claim ruled and a later one closed", vec![Ended, Ruled, Ended], Ruled),
            ("the contract over and nothing ruled", vec![Ended, Ended], Ended),
        ] {
            assert_eq!(whole(seats), want, "{form} · victim: a guild told a contract still going on is settled");
        }
    }
}
