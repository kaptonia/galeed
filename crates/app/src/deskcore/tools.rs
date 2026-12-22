
pub const SECTIONS: [&str; 4] = ["tools.verifiers", "archive.title", "tools.referral", "tools.addrbook"];

pub const GUILD_SECTIONS: [&str; 5] = ["tools.verifiers", "seatreport.title", SECTIONS[REFERRAL_AT], "tools.dues", SECTIONS[BOOK_AT]];

pub const REFERRAL_AT: usize = 2;

pub const DUES_AT: usize = 3;

pub const BOOK_AT: usize = 3;
