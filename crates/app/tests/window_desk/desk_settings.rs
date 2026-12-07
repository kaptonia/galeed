use super::*;

#[test]
fn the_seat_table_is_the_decided_table() {
    let names: Vec<&str> = SECTIONS.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["keys", "network", "tokens", "company", "zikaron", "data"]);
    for (name, _) in SECTIONS {
        let at = named(name).unwrap_or_else(|| panic!("{name} is a section of the settings list"));
        for k in [at.key(), at.note(crate::roles::Role::Judge)] {
            let (zh, en) = crate::lang::both(k);
            assert!(!zh.is_empty() && !en.is_empty(), "{name}: {k:?}");
        }
    }
    for gone in ["address", "account", "backup", "machine", "payout", "chain", "seat", "archive", "guild"] {
        assert!(!names.contains(&gone), "{gone} merged or withdrawn");
        assert!(named(gone).is_none(), "{gone} is no section");
    }
}

#[test]
fn each_seat_has_its_sections() {
    use crate::nav::Section as S;
    use crate::roles::Role;
    let mine = |role: Role| crate::nav::sections(role).into_iter().filter(|x| SECTIONS.iter().any(|(n, _)| *n == x.as_str())).map(S::as_str).collect::<Vec<_>>();
    assert_eq!(mine(Role::Judge), ["keys", "network", "data", "tokens", "zikaron"]);
    assert_eq!(mine(Role::Guild), ["keys", "network", "data", "tokens"], "company mode hidden while CHELEK is not live; the guild's audit rows live under local data");
    assert_eq!(mine(Role::Verifier), ["keys", "network", "data", "zikaron"]);
    for role in Role::ALL {
        let all = crate::nav::sections(role);
        assert!(!all.contains(&S::Token) && !all.contains(&S::OldData), "the pages under a section are not listed");
        assert_eq!(all.iter().filter(|x| **x == S::Keys).count(), 1, "one list: each section once");
    }
    assert!(KEYED.iter().all(|k| SECTIONS.iter().any(|(n, _)| n == k)), "the sections that need the key are in the table");
    assert_eq!(MACHINE_SEATS, [SEATS[0], SEATS[2]], "\"This computer\" is the judge's and the verifier's only");
}

#[test]
fn a_page_under_a_section_goes_back_to_it() {
    use crate::nav::{history_of, Place, Route, Section as S};
    for (page, above) in [(S::Token, S::Tokens), (S::OldData, S::Data)] {
        let (_, h) = history_of(Place::Settings(page), crate::roles::Role::Judge);
        assert_eq!(h.back, vec![Route::Root(Place::SettingsHome), Route::Section(above)], "{page:?}");
        assert_eq!(h.cur, Route::Section(page));
    }
}
