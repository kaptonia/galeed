use crate::law::Destination;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked<S> {
    pub seat: S,
    pub answers: Vec<Vec<Destination>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To<S> {
    Own,
    Declared(Destination),
    Mixed(S, S),
}

fn accepts<S>(a: &Asked<S>, d: &Destination) -> bool {
    !a.answers.is_empty() && a.answers.iter().all(|one| one.contains(d))
}

fn wanted<S>(seats: &[Asked<S>]) -> Vec<&Destination> {
    let answers: Vec<&Vec<Destination>> = seats.iter().flat_map(|s| &s.answers).collect();
    let most = answers.iter().map(|a| a.len()).max().unwrap_or(0);
    let mut out: Vec<&Destination> = Vec::new();
    for d in (0..most).flat_map(|i| answers.iter().filter_map(move |a| a.get(i))) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

pub fn to<S: Clone>(seats: &[Asked<S>]) -> To<S> {
    if seats.iter().all(|s| s.answers.is_empty()) {
        return To::Own;
    }
    let order = wanted(seats);
    if let Some(d) = order.iter().find(|d| seats.iter().all(|s| accepts(s, d))) {
        return To::Declared((*d).clone());
    }
    let apart = |a: &Asked<S>, b: &Asked<S>| !order.iter().any(|d| accepts(a, d) && accepts(b, d));
    let pair = seats.iter().enumerate().find_map(|(i, a)| seats[i..].iter().find(|b| apart(a, b)).map(|b| (a, b)));
    let (a, b) = pair.unwrap_or((&seats[0], &seats[seats.len() - 1]));
    To::Mixed(a.seat.clone(), b.seat.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Share;

    fn at(n: u8) -> Destination {
        Destination::Address(format!("0x{}", format!("{n:02x}").repeat(20)))
    }

    fn table(bps: u64) -> Destination {
        Destination::Table(vec![Share { payee: format!("0x{}", "b1".repeat(20)), bps }])
    }

    fn one(seat: u8, answers: &[&[Destination]]) -> Asked<u8> {
        Asked { seat, answers: answers.iter().map(|a| a.to_vec()).collect() }
    }

    #[test]
    fn a_seat_goes_where_the_version_in_force_when_it_was_seated_says() {
        assert_eq!(to(&[one(1, &[&[at(1), at(2)]])]), To::Declared(at(1)), "a later version the broker agreed to is a destination too, never the first choice");
        assert_eq!(to::<u8>(&[]), To::Own);
        assert_eq!(to(&[one(1, &[]), one(2, &[])]), To::Own);
    }

    #[test]
    fn seats_that_differ_take_what_they_share() {
        assert_eq!(to(&[one(1, &[&[at(1), at(2)]]), one(2, &[&[at(2)]])]), To::Declared(at(2)), "victim: a judge whose fees stay at the venue when one address answers both seats");
        assert_eq!(to(&[one(1, &[&[at(1), at(2)]]), one(2, &[&[at(3)]])]), To::Mixed(1, 2));
        assert_eq!(to(&[one(1, &[&[table(100)]]), one(2, &[&[table(200)]])]), To::Mixed(1, 2), "two shares are two tables");
        assert_eq!(to(&[one(1, &[&[at(1)]]), one(2, &[])]), To::Mixed(1, 2), "one seat covered, one not");
    }

    #[test]
    fn the_answers_of_two_keys_of_one_guild_bind_one_seat_together() {
        assert_eq!(to(&[one(4, &[&[at(1), at(2)], &[at(2)]])]), To::Declared(at(2)));
        assert_eq!(to(&[one(4, &[&[at(1)], &[at(2)]])]), To::Mixed(4, 4), "one seat its own two answers part");
    }

    #[test]
    fn three_seats_that_meet_in_pairs_and_nowhere_together_register_nowhere() {
        let seats = [one(1, &[&[at(1), at(2)]]), one(2, &[&[at(2), at(3)]]), one(3, &[&[at(3), at(1)]])];
        assert!(matches!(to(&seats), To::Mixed(..)));
    }
}
