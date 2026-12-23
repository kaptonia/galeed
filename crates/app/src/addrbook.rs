use galeed_addrbook::{Bad, Entry, Hit, Write};
use std::path::Path;

pub const R_ADDRESS: &str = "addrbook.address";
pub const R_LABEL: &str = "addrbook.label";
pub const R_NAMED: &str = "addrbook.named";
pub const R_NOT_IN: &str = "addrbook.not-in";
pub const R_VENUE: &str = "addrbook.venue";
pub const REFUSALS: [&str; 5] = [R_ADDRESS, R_LABEL, R_NAMED, R_NOT_IN, R_VENUE];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub me: String,
    pub entries: Option<Result<Vec<Entry>, (String, String)>>,
    pub venues: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Add,
    Edit(String),
    Readdress(String),
    Delete(String),
    Party(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub mode: Mode,
    pub label: String,
    pub to: String,
}

impl Form {
    pub fn of(mode: Mode, label: &str) -> Form {
        Form { mode, label: label.to_string(), to: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Add { to: String, label: String },
    Rename { to: String, label: String },
    Readdress { was: String, to: String },
    Remove { to: String },
    Pin { to: String, label: String },
}

impl Book {
    pub fn list(&self) -> &[Entry] {
        match &self.entries {
            Some(Ok(e)) => e,
            _ => &[],
        }
    }

    pub fn hits(&self, q: &str) -> Vec<Hit> {
        galeed_addrbook::search(self.list(), &[], q)
    }
}

pub fn checksum(a: &str) -> Option<String> {
    let a = a.trim();
    galeed_addrbook::shape_ok(a).then(|| galeed_cli::v4::referral::checksum(&a[2..].to_ascii_lowercase()))
}

pub fn refusal(bad: &Bad) -> String {
    match bad {
        Bad::Address => R_ADDRESS.to_string(),
        Bad::Label => R_LABEL.to_string(),
        Bad::Named(label) => crate::lang::with_detail(R_NAMED, label.clone()),
        Bad::NotIn => R_NOT_IN.to_string(),
    }
}


pub fn listable(address: &str, venues: &[String]) -> bool {
    galeed_addrbook::shape_ok(address) && !venues.iter().any(|v| galeed_addrbook::same(v, address))
}

pub fn entries(labels: Vec<(String, String)>, venues: &[String]) -> Vec<Entry> {
    galeed_addrbook::fold(labels.into_iter().filter(|(a, _)| listable(a, venues)))
}

pub fn venues(s: &crate::state::Shell) -> Result<Vec<String>, String> {
    s.my_subscriptions()?;
    Ok(s.subscription_rows().into_iter().map(|r| r.key).collect())
}

pub fn book(s: &crate::state::Shell, owner: &str) -> Book {
    let (venues, got) = match venues(s) {
        Ok(v) => {
            let got = crate::roster::labels_now(&s.data, owner).map(|l| entries(l.to_vec(), &v));
            (v, got)
        }
        Err(e) => (Vec::new(), Err(e)),
    };
    Book { me: owner.to_ascii_lowercase(), entries: Some(got.map_err(|e| (e, String::new()))), venues }
}

pub fn book_at(data: &Path, owner: &str) -> Book {
    let mut s = crate::state::Shell::new(data.to_path_buf());
    s.ledger = Some(crate::ledger::read(data, owner));
    book(&s, owner)
}

pub fn writes(book: &Book, all: &[Entry], c: &Change) -> Result<Vec<Write>, String> {
    let target = match c {
        Change::Add { to, .. } | Change::Readdress { to, .. } => Some(to),
        _ => None,
    };
    if let Some(to) = target.filter(|to| galeed_addrbook::shape_ok(to) && !listable(to, &book.venues)) {
        return Err(crate::lang::with_detail(R_VENUE, to.trim().to_ascii_lowercase()));
    }
    book_writes(book, all, c).map_err(|b| refusal(&b))
}

fn book_writes(book: &Book, all: &[Entry], c: &Change) -> Result<Vec<Write>, Bad> {
    let list = book.list();
    match c {
        Change::Add { to, label } => galeed_addrbook::add(all, to, label, checksum),
        Change::Rename { to, label } => galeed_addrbook::rename(list, to, label),
        Change::Readdress { was, to } => match galeed_addrbook::readdress(list, was, to, checksum) {
            Ok(w) => match w.last().and_then(|(a, _)| galeed_addrbook::named(all, a)) {
                Some(e) => Err(Bad::Named(e.label.clone())),
                None => Ok(w),
            },
            bad => bad,
        },
        Change::Remove { to } => galeed_addrbook::remove(list, to),
        Change::Pin { to, label } => Ok(galeed_addrbook::pin(all, to, label)),
    }
}

pub fn change(data: &Path, owner: &str, book: &Book, c: &Change) -> Result<Vec<Write>, String> {
    if let Some(Err((name, _))) = &book.entries {
        return Err(name.clone());
    }
    let _turn = crate::kept::changing();
    let labels = crate::roster::labels(data, owner)?;
    let now = Book { me: book.me.clone(), entries: Some(Ok(entries(labels.clone(), &book.venues))), venues: book.venues.clone() };
    let w = writes(&now, &galeed_addrbook::fold(labels), c)?;
    crate::roster::set_labels(data, owner, &w)?;
    Ok(w)
}

pub fn pin(data: &Path, owner: &str, addr: &str, label: &str) -> Result<(), String> {
    pinned(data, owner, addr, label).map(|_| ())
}

pub fn pinned(data: &Path, owner: &str, addr: &str, label: &str) -> Result<Vec<Write>, String> {
    let _turn = crate::kept::changing();
    let all = galeed_addrbook::fold(crate::roster::labels(data, owner)?);
    let w = galeed_addrbook::pin(&all, addr, label);
    crate::roster::set_labels(data, owner, &w)?;
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0x1111111111111111111111111111111111111111";
    const V: &str = "0x22222222222222222222222222222222abcdef22";
    const CASE: &str = "0x3333333333333333333333333333333333333333333333333333333333333333";

    #[test]
    fn the_book_lists_named_addresses_and_leaves_out_case_notes_and_this_seats_venues() {
        let labels = vec![(A.to_string(), "Lin".to_string()), (V.to_string(), "Venue".to_string()), (CASE.to_string(), "note".to_string())];
        assert_eq!(entries(labels, &[V.to_string()]), vec![Entry { address: A.to_string(), label: "Lin".to_string() }], "victim: a judge sees a venue contract or a case note offered as a person to send to");
    }

    fn home(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("addrbook-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        galeed_store::identity::bed(&d, A).expect("a home");
        d
    }

    fn numbered(i: u64) -> String {
        format!("0x{i:040}")
    }

    #[test]
    fn names_changed_in_the_window_and_behind_it_at_the_same_time_all_stay() {
        let d = home("both");
        let start = std::sync::Barrier::new(2);
        let none = Book { me: A.to_string(), entries: Some(Ok(Vec::new())), venues: Vec::new() };
        std::thread::scope(|s| {
            s.spawn(|| {
                let _held = crate::kept::holding();
                start.wait();
                for i in 0..30 {
                    let _ = crate::roster::labels_now(&d, A).expect("the page draws the book");
                    change(&d, A, &none, &Change::Add { to: numbered(100 + i), label: format!("window {i}") }).expect("added in the window");
                }
            });
            s.spawn(|| {
                start.wait();
                for i in 0..30 {
                    pin(&d, A, &numbered(200 + i), &format!("behind {i}")).expect("added behind it");
                }
            });
        });
        let kept = crate::roster::labels(&d, A).expect("the book reads");
        let lost: Vec<String> = (0..30).flat_map(|i| [numbered(100 + i), numbered(200 + i)]).filter(|a| !kept.iter().any(|(k, _)| k == a)).collect();
        assert_eq!(lost, Vec::<String>::new(), "victim: a judge whose saved name is written over by a command answered at the same moment");
        assert_eq!(crate::roster::labels_now(&d, A).expect("read").len(), 60);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_page_drawn_between_a_write_behind_it_and_its_landing_keeps_no_older_book() {
        let d = home("drawn");
        let _held = crate::kept::holding();
        crate::roster::set_labels(&d, A, &[(V.to_string(), "first".to_string())]).unwrap();
        assert_eq!(crate::roster::labels(&d, A).unwrap(), vec![(V.to_string(), "first".to_string())]);
        std::thread::scope(|s| s.spawn(|| pin(&d, A, V, "second").unwrap()).join()).expect("the other thread");
        assert_eq!(crate::roster::labels_now(&d, A).unwrap().as_slice(), &[(V.to_string(), "second".to_string())], "drawn before the window hears the command landed");
        let behind = std::thread::scope(|s| s.spawn(|| book_at(&d, A).list().to_vec()).join()).expect("the other thread");
        assert_eq!(behind, vec![Entry { address: V.to_string(), label: "second".to_string() }], "victim: the next command of a script works from the name before the last");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_change_is_worked_out_from_the_book_on_disk_not_the_one_on_the_page() {
        let d = home("page");
        crate::roster::set_labels(&d, A, &[(V.to_string(), "Lin".to_string())]).unwrap();
        let page = book_at(&d, A);
        pin(&d, A, V, "Wang").unwrap();
        let to = numbered(7);
        change(&d, A, &page, &Change::Readdress { was: V.to_string(), to: to.clone() }).expect("moved");
        assert_eq!(crate::roster::labels(&d, A).unwrap(), vec![(to, "Wang".to_string())], "victim: a contact moved to a new address under the name it had before");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_mixed_case_address_is_held_to_its_checksum() {
        let good = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
        assert_eq!(checksum(good).as_deref(), Some(good));
        let book = Book { me: A.to_string(), entries: Some(Ok(Vec::new())), venues: Vec::new() };
        assert!(writes(&book, &[], &Change::Add { to: good.to_string(), label: "x".into() }).is_ok());
        let bad = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD";
        assert_eq!(writes(&book, &[], &Change::Add { to: bad.to_string(), label: "x".into() }), Err(R_ADDRESS.to_string()), "victim: a mistyped address saved under a trusted name");
    }

    #[test]
    fn naming_from_a_detail_clears_a_case_note_the_book_does_not_list() {
        let book = Book { me: A.to_string(), entries: Some(Ok(Vec::new())), venues: Vec::new() };
        let all = vec![Entry { address: CASE.to_string(), label: "note".to_string() }];
        assert_eq!(writes(&book, &all, &Change::Pin { to: CASE.to_string(), label: String::new() }), Ok(vec![(CASE.to_string(), String::new())]), "victim: a judge whose case note can no longer be cleared");
    }

    #[test]
    fn an_address_the_book_hides_under_another_name_is_refused_as_named_and_never_renamed() {
        let book = Book { me: A.to_string(), entries: Some(Ok(vec![Entry { address: A.to_string(), label: "Lin".to_string() }])), venues: Vec::new() };
        let all = vec![Entry { address: A.to_string(), label: "Lin".to_string() }, Entry { address: V.to_string(), label: "Venue".to_string() }];
        assert_eq!(writes(&book, &all, &Change::Add { to: V.to_string(), label: "Wang".into() }), Err(refusal(&Bad::Named("Venue".into()))), "victim: a judge whose venue name is overwritten by a contact the book then never lists");
        assert_eq!(writes(&book, &all, &Change::Readdress { was: A.to_string(), to: V.to_string() }), Err(refusal(&Bad::Named("Venue".into()))), "victim: a contact moved onto a venue drops out of the book and renames the venue");
        assert_eq!(writes(&book, &all, &Change::Pin { to: "0x4444444444444444444444444444444444444444".into(), label: String::new() }), Ok(Vec::new()), "an empty name on an unnamed party writes nothing, so nothing is said removed");
    }

    #[test]
    fn a_venue_of_this_seat_is_never_written_as_a_book_entry_named_or_not() {
        let lin = Entry { address: A.to_string(), label: "Lin".to_string() };
        let book = Book { me: A.to_string(), entries: Some(Ok(vec![lin.clone()])), venues: vec![V.to_string()] };
        let venue = crate::lang::with_detail(R_VENUE, V.to_string());
        let mixed = format!("0x{}", V[2..].to_ascii_uppercase());
        assert_ne!(mixed, V, "the other case is another string; victim: one who breaks the case-blind match and is not caught");
        for all in [vec![lin.clone()], vec![lin.clone(), Entry { address: V.to_string(), label: "Venue".to_string() }]] {
            assert_eq!(writes(&book, &all, &Change::Add { to: V.to_string(), label: "Wang".into() }), Err(venue.clone()), "victim: a judge told the venue was saved to the address book that never lists it");
            assert_eq!(writes(&book, &all, &Change::Add { to: mixed.clone(), label: "Wang".into() }), Err(venue.clone()), "the same venue in any case");
            assert_eq!(writes(&book, &all, &Change::Readdress { was: A.to_string(), to: V.to_string() }), Err(venue.clone()), "victim: a contact moved onto a venue drops out of the book");
        }
        assert_eq!(writes(&book, &[lin.clone()], &Change::Pin { to: V.to_string(), label: "Venue".into() }), Ok(vec![(V.to_string(), "Venue".to_string())]), "the venue is still named where it is shown");
        assert_eq!(writes(&book, &[lin], &Change::Add { to: "0x4444444444444444444444444444444444444444".into(), label: "Wang".into() }), Ok(vec![("0x4444444444444444444444444444444444444444".to_string(), "Wang".to_string())]));
    }

    #[test]
    fn every_refusal_carries_its_name() {
        assert_eq!(refusal(&Bad::Named("Lin".into())), crate::lang::with_detail(R_NAMED, "Lin".to_string()));
        for b in [Bad::Address, Bad::Label, Bad::NotIn] {
            assert!(REFUSALS.contains(&refusal(&b).as_str()));
        }
    }
}
