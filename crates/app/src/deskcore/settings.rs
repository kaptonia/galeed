use crate::state::SEATS;

pub const ADD_PATHS: [&str; 4] = ["settings.add.new", "settings.add.import", "settings.add.restore", "settings.add.derive"];

pub fn seat_has(name: &str, seat: &str) -> bool {
    match SECTIONS.iter().find(|(n, _)| *n == name) {
        Some((_, seats)) => seats.contains(&seat),
        None => true,
    }
}

pub const WHERE_ROWS: [&str; 1] = ["common.dir-path"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSeen {
    pub chain: u64,
    pub address: String,
    pub quotes: Vec<String>,
    pub read: crate::tokens::Reading,
}

pub const ROTATE_KEY: &str = "settings.rotate";

pub const SECTIONS: [(&str, &[&str]); 6] = [
    (SECTION_KEYS, &SEATS),
    ("network", &SEATS),
    ("tokens", &[SEATS[0], SEATS[1]]),
    ("company", COMPANY_SEATS),
    ("zikaron", &[SEATS[0], SEATS[2]]),
    (SECTION_DATA, &SEATS),
];

pub const SECTION_KEYS: &str = "keys";

pub const SECTION_DATA: &str = "data";

pub(crate) const COMPANY_SEATS: &[&str] = &[];

