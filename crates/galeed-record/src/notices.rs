use galeed_recordkit::v2::doc::{accept, Accepted};
use galeed_recordkit::v2::read::{member_of, Member};

fn read(g: &[u8]) -> Option<(Accepted, Member)> {
    let a = accept(g).ok()?;
    let m = member_of(&a);
    Some((a, m))
}

pub fn carries(g: &[u8]) -> bool {
    read(g).is_some_and(|(_, m)| m.carried)
}

pub fn copy_stands(g: &[u8], copy: &[Vec<u8>], key: Option<&str>) -> bool {
    carries(g) || !crate::book::behind_book(copy, key)
}
