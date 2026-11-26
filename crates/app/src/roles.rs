#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Judge,
    Guild,
    Verifier,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Judge, Role::Guild, Role::Verifier];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Judge => galeed::literals::SEAT_JUDGE,
            Role::Guild => galeed::literals::SEAT_GUILD,
            Role::Verifier => galeed::literals::SEAT_VERIFIER,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Judge => crate::lang::t(crate::lang::Key::IdSeatAuthor),
            Role::Guild => crate::lang::t(crate::lang::Key::IdSeatGrantee),
            Role::Verifier => crate::lang::t(crate::lang::Key::IdSeatVerifier),
        }
    }

    pub fn other(self) -> Role {
        match self {
            Role::Judge => Role::Guild,
            Role::Guild => Role::Verifier,
            Role::Verifier => Role::Judge,
        }
    }
}
