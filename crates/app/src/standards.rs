use crate::lang::{fill1, t, Key};
use galeed_venue::quote::field;
use galeed_venue::read::{DrawForm, PanelAt};

#[derive(Debug, PartialEq, Eq)]
pub struct Role {
    pub word: &'static str,
    pub name: Key,
    pub sells: bool,
    pub takes_all: Option<Key>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Amount,
    Periods,
    Period,
    Time,
    Block,
    Count,
    Index,
    Flag,
    Word(&'static [Key]),
    Hash,
    Address,
}

#[derive(Debug, PartialEq, Eq)]
pub struct View {
    pub function: &'static str,
    pub cells: &'static [Kind],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Datum {
    pub function: &'static str,
    pub at: usize,
    pub name: Key,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Standard {
    pub codes: &'static [&'static str],
    pub roles: &'static [Role],
    pub parties: &'static [Key],
    pub complaint: &'static str,
    pub lapse_split: bool,
    pub claims: bool,
    pub amounts: [Key; 2],
    pub draw: DrawForm,
    pub quote: &'static [(&'static [&'static str], Key)],
    pub views: &'static [View],
    pub shown: &'static [Datum],
    pub phase: Option<(&'static str, usize)>,
}

pub const TABLE: [Standard; 2] = [
    Standard {
        codes: &["0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519", "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f"],
        roles: &[
            Role { word: "buyer", name: Key::RoleBuyer, sells: false, takes_all: Some(Key::OutcomeAllRefundBuyer) },
            Role { word: "seller", name: Key::RoleSeller, sells: true, takes_all: Some(Key::OutcomeAllPaySeller) },
        ],
        parties: &[Key::PartyBuyerKey, Key::PartySellerKey, Key::PartySellerFund, Key::PartyBuyerPayout, Key::PartySellerPayout],
        complaint: "eravon.complaint/1",
        lapse_split: true,
        claims: false,
        amounts: [Key::ColAmount, Key::ColAmount],
        draw: DrawForm { words: 16, ended_from: 4, pending: 8, deadline: 9, draw_block: 10, panel: PanelAt::Words { index: 11, hash: 12, root: 14, router: 15 } },
        quote: &[],
        views: &[
            View { function: "feeQuoted", cells: &[Kind::Amount, Kind::Amount, Kind::Count, Kind::Count, Kind::Time] },
            View {
                function: "status",
                cells: &[
                    Kind::Word(&[]),
                    Kind::Count,
                    Kind::Amount,
                    Kind::Amount,
                    Kind::Amount,
                    Kind::Amount,
                    Kind::Time,
                    Kind::Time,
                    Kind::Flag,
                    Kind::Time,
                    Kind::Block,
                    Kind::Index,
                    Kind::Hash,
                    Kind::Count,
                    Kind::Address,
                    Kind::Address,
                ],
            },
        ],
        shown: &[],
        phase: Some(("status", 0)),
    },
    Standard {
        codes: &["0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281"],
        roles: &[
            Role { word: "serving", name: Key::RoleServing, sells: true, takes_all: None },
            Role { word: "paying", name: Key::RolePaying, sells: false, takes_all: None },
        ],
        parties: &[Key::PartyServingKey, Key::PartyPayingKey, Key::PartyServingPayout, Key::PartyServingFund, Key::PartyPayingFund],
        complaint: "miknah.complaint/1",
        lapse_split: false,
        claims: true,
        amounts: [Key::AmountDepositBond, Key::AmountClaimed],
        draw: DrawForm { words: 17, ended_from: 3, pending: 12, deadline: 14, draw_block: 13, panel: PanelAt::View },
        quote: &[(&field::AMOUNT_CAP, Key::StudioFieldPeriodFeeCap), (&field::PREMIUM, Key::StudioFieldPeriodStandby)],
        views: &[
            View {
                function: "status",
                cells: &[
                    Kind::Word(&[]),
                    Kind::Word(&[]),
                    Kind::Flag,
                    Kind::Time,
                    Kind::Flag,
                    Kind::Period,
                    Kind::Time,
                    Kind::Periods,
                    Kind::Count,
                    Kind::Index,
                    Kind::Count,
                    Kind::Count,
                    Kind::Flag,
                    Kind::Block,
                    Kind::Time,
                    Kind::Periods,
                    Kind::Period,
                ],
            },
            View { function: "escrow", cells: &[Kind::Amount; 12] },
            View { function: "head", cells: &[Kind::Hash, Kind::Index, Kind::Amount, Kind::Amount, Kind::Periods] },
        ],
        shown: &[
            Datum { function: "status", at: 7, name: Key::VenueSettled },
            Datum { function: "head", at: 3, name: Key::VenuePeriodFee },
            Datum { function: "escrow", at: 1, name: Key::VenueReserve },
            Datum { function: "escrow", at: 10, name: Key::VenueStandbyHeld },
        ],
        phase: None,
    },
];

pub fn of(code_hash: &str) -> Option<&'static Standard> {
    let code = code_hash.trim();
    TABLE.iter().find(|s| s.codes.iter().any(|c| c.eq_ignore_ascii_case(code)))
}

pub fn draw_forms() -> [DrawForm; 2] {
    TABLE.each_ref().map(|s| s.draw)
}

pub fn amount_words(code_hash: &str, rungs: u64) -> Key {
    of(code_hash).map_or(Key::ColAmount, |s| s.amounts[usize::from(rungs > 0)])
}

pub fn role(word: &str) -> Option<&'static Role> {
    TABLE.iter().flat_map(|s| s.roles).find(|r| r.word == word)
}

pub fn role_words(word: &str) -> String {
    role(word).map_or_else(|| word.to_string(), |r| t(r.name).to_string())
}

pub fn of_complaint(form: &str) -> Option<&'static Standard> {
    TABLE.iter().find(|s| s.complaint == form)
}


impl Standard {
    pub fn takes(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r.word == role)
    }

    pub fn view(&self, function: &str, cells: usize) -> Option<&'static View> {
        self.views.iter().find(|v| v.function == function && v.cells.len() == cells)
    }

    pub fn fits(&self, parties: &[String]) -> bool {
        parties.len() == self.parties.len()
    }
}

pub fn parties_named<'a>(code_hash: &str, parties: &'a [String]) -> Option<Vec<(Key, &'a str)>> {
    of(code_hash).filter(|s| s.fits(parties)).map(|s| s.parties.iter().copied().zip(parties.iter().map(String::as_str)).collect())
}

pub fn sides<'a>(code_hash: &str, parties: &'a [String]) -> Option<Vec<(&'static Role, &'a str)>> {
    of(code_hash).filter(|s| s.fits(parties)).map(|s| s.roles.iter().zip(parties.iter().map(String::as_str)).collect())
}

pub fn field_words(code_hash: &str, name: &str) -> Option<Key> {
    of(code_hash).and_then(|s| s.quote.iter().find(|(family, _)| field::is(name, family)).map(|(_, k)| *k)).or_else(|| crate::amanah::field_words(name))
}


pub fn seat_words(code_hash: &str, seat: u64, rungs: u64) -> Option<String> {
    of(code_hash).filter(|s| s.claims).map(|_| if rungs == 0 { t(Key::SeatStanding).to_string() } else { fill1(Key::SeatClaimN, &seat.to_string()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARLIER: &str = "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f";
    const MIKNAH: &str = "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281";

    fn five() -> Vec<String> {
        (1..=5).map(|i| format!("0x{i:040x}")).collect()
    }

    #[test]
    fn a_standard_is_known_by_its_code_and_an_unknown_code_is_none() {
        let p = five();
        let (new, other) = ("0x231091139F91A9D0914D6E477CB7B93AAAC3DC3BBFFD0CF452FE6F1FD0CF5519", format!("0x{}", "00".repeat(32)));
        assert_eq!((of(new), of(EARLIER)), (Some(&TABLE[0]), Some(&TABLE[0])), "both contracts of the escrow standard");
        assert_eq!(of(MIKNAH), Some(&TABLE[1]));
        for code in [other.as_str(), ""] {
            assert_eq!((of(code), parties_named(code, &p), sides(code, &p), seat_words(code, 1, 3)), (None, None, None, None), "victim: a judge shown the roles of a standard this contract is not");
            assert_eq!(field_words(code, "amountCap"), Some(Key::StudioFieldAmountCap));
        }
        assert_eq!((parties_named(MIKNAH, &p[..2]), sides(EARLIER, &p[..2])), (None, None), "two parties are not the five the standard has");
    }

    #[test]
    fn each_standard_names_its_own_roles_addresses_and_quote() {
        let p = five();
        let named = |code: &str| parties_named(code, &p).unwrap().into_iter().map(|(k, _)| crate::lang::both(k)).collect::<Vec<_>>();
        assert_eq!(named(MIKNAH), [("服务方钥", "Provider key"), ("付款方钥", "Payer key"), ("服务方收款", "Provider payout"), ("服务方金库", "Provider vault"), ("付款方金库", "Payer vault")]);
        assert_eq!(sides(MIKNAH, &p).unwrap().iter().map(|(r, a)| (r.word, *a)).collect::<Vec<_>>(), [("serving", p[0].as_str()), ("paying", p[1].as_str())]);
        assert_eq!((field_words(MIKNAH, "amountCap"), field_words(MIKNAH, "premiumBps"), field_words(MIKNAH, "rulingWindow")), (Some(Key::StudioFieldPeriodFeeCap), Some(Key::StudioFieldPeriodStandby), Some(Key::StudioFieldRulingWindow)));
        assert_eq!((field_words(EARLIER, "amountCap"), field_words(EARLIER, "premiumBps")), (Some(Key::StudioFieldAmountCap), Some(Key::StudioFieldPremium)));
        assert_eq!((seat_words(EARLIER, 0, 3), seat_words(MIKNAH, 0, 0).is_some_and(|w| w == t(Key::SeatStanding))), (None, true));
        assert!(seat_words(MIKNAH, 2, 3).is_some_and(|w| w.contains('2')));
        assert_eq!([(EARLIER, 0), (EARLIER, 3), (MIKNAH, 0), (MIKNAH, 3), ("", 3)].map(|(c, r)| crate::lang::both(amount_words(c, r)).0), ["标的", "标的", "押金与保证金", "所诉", "标的"], "victim: a judge who prices a ruling by a deposit taken for what is claimed");
        assert_eq!(role_words("escrowagent"), "escrowagent", "a role no standard here has is said as its contract says it");
    }

    #[test]
    fn a_word_or_a_form_belongs_to_one_standard_and_every_preset_is_in_the_table() {
        let mut words: Vec<&str> = TABLE.iter().flat_map(|s| s.roles.iter().map(|r| r.word)).chain(TABLE.iter().map(|s| s.complaint)).chain(TABLE.iter().flat_map(|s| s.codes.iter().copied())).collect();
        let n = words.len();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), n);
        for p in crate::amanah::kinds::presets() {
            for code in p.codes() {
                assert!(of(code).is_some(), "{} is offered and its cases name no role: {code}", p.name_en);
            }
        }
        assert!(TABLE.iter().all(|s| s.roles.len() <= s.parties.len()));
        assert!(TABLE.iter().enumerate().all(|(i, s)| TABLE[..i].iter().all(|x| x.draw.words != s.draw.words)), "a draw is told from another by its count of words");
    }
}
