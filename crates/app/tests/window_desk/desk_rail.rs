use super::*;

#[test]
fn each_seat_lists_the_windows_own_rail_with_the_pages_its_items_open() {
    let [judge, guild, verifier] = galeed::literals::SEATS;
    for (seat, role) in [(judge, crate::roles::Role::Judge), (guild, crate::roles::Role::Guild), (verifier, crate::roles::Role::Verifier)] {
        let window: Vec<Key> = crate::nav::rail(role).iter().flat_map(|g| g.items.iter()).map(|i| i.name).collect();
        let listed: Vec<Key> = items(seat).iter().map(|(_, k, _)| *k).collect();
        assert_eq!(listed, window, "{seat}:列的正是窗口画的那一列");
    }
    for seat in [guild, verifier] {
        assert!(items(seat).iter().any(|(_, _, p)| *p == Page::Ledger), "{seat} 有账本");
    }
    assert!(items(judge).iter().any(|(_, _, p)| *p == Page::Wallet));
}

#[test]
fn no_seat_lists_one_page_twice() {
    for seat in crate::state::SEATS {
        let mut pages: Vec<String> = items(seat).iter().map(|(_, _, p)| format!("{p:?}")).collect();
        let before = pages.len();
        pages.sort();
        pages.dedup();
        assert_eq!(pages.len(), before, "{seat} 的列里没有重复的去处");
    }
}
