use crate::bridge::{Amount, On};
use galeed::json::Value;
use galeed_cli::names as n;
use std::path::Path;

pub const R_ADDRESS: &str = "eth-send.address";
pub const R_SELF: &str = "eth-send.self";
pub const R_AGAIN: &str = "eth-send.again";
pub const R_REVERTED: &str = "eth-send.reverted";

pub fn address(raw: &str, me: &str) -> Result<String, String> {
    let to = galeed_cli::addressing::read_address(raw, false).map_err(|f| crate::lang::with_detail(R_ADDRESS, f.word()))?;
    if to.eq_ignore_ascii_case(me) {
        return Err(R_SELF.to_string());
    }
    Ok(to.to_ascii_lowercase())
}

fn a_seat_here(to: &str) -> bool {
    let of = |r: &crate::identity::Row| crate::roles::Role::ALL.into_iter().filter_map(|s| r.address(s)).any(|a| a.hex().eq_ignore_ascii_case(to));
    crate::register::read().ok().flatten().is_some_and(|reg| reg.rows.iter().any(of))
}

fn listed(book: &crate::addrbook::Book, to: &str) -> bool {
    book.list().iter().any(|e| e.address.eq_ignore_ascii_case(to))
}

pub fn known(data: &Path, account: &str, to: &str) -> bool {
    a_seat_here(to) || listed(&crate::addrbook::book_at(data, account), to)
}

pub fn known_here(s: &crate::state::Shell, to: &str) -> bool {
    a_seat_here(to) || s.account().is_some_and(|a| listed(&crate::addrbook::book(s, &a), to))
}

pub fn twice(to: &str, again: Option<&str>, known: bool) -> Result<(), String> {
    match again.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) if a.eq_ignore_ascii_case(to) => Ok(()),
        None if known => Ok(()),
        _ => Err(R_AGAIN.to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    pub chain: u64,
    pub to: String,
    pub amount: u128,
    pub fee_cap: u128,
    pub held: u128,
}

impl Trial {
    pub fn face(&self) -> Vec<(&'static str, Value)> {
        vec![
            (crate::bridge::key::AMOUNT, Value::Str(self.amount.to_string())),
            (n::K_CHAIN, Value::Int(self.chain)),
            (crate::bridge::key::FEE_CAP, Value::Str(self.fee_cap.to_string())),
            (crate::bridge::key::HELD, Value::Str(self.held.to_string())),
            (n::O_TO, Value::Str(self.to.clone())),
        ]
    }
}

fn plain(to: &str) -> galeed_ethbridge::abi::Call {
    galeed_ethbridge::abi::Call { to: to.to_string(), data: Vec::new() }
}

fn bytes20(a: &str) -> Result<[u8; 20], String> {
    crate::key::Address::parse(a).map(|x| x.0).ok_or_else(|| crate::lang::with_detail(R_ADDRESS, a))
}

pub fn trial(me: &str, w: &crate::publish::Wire, to: &str, amount: Amount) -> Result<Trial, String> {
    let on = On::of(w)?;
    let (value, fees, held, _) = crate::bridge::priced(&on, plain(to), &bytes20(me)?, amount)?;
    Ok(Trial { chain: w.chain_id, to: to.to_string(), amount: value, fee_cap: fees.cap_wei(), held })
}

pub fn send(data: &Path, who: &crate::account::Signer, w: &crate::publish::Wire, to: &str, amount: Amount) -> crate::publish::Step {
    let went = || -> Result<String, String> {
        let account = who.account().to_string();
        let _acting = galeed_cli::net::acting_as(Some((data, account.as_str())));
        let key = crate::publish::key_for(data, who, crate::publish::Effect::KeyOwn).map_err(|r| r.name())?;
        let me = key.address();
        let to = address(to, &galeed::hexform::encode(&me))?;
        let on = On::of(w)?;
        let (value, fees, _, _) = crate::bridge::priced(&on, plain(&to), &me, amount)?;
        let (tx, receipt) = match amount {
            Amount::All => on.emptied(&key, &bytes20(&to)?, value, fees),
            Amount::Wei(_) => on.sent(&key, &galeed_anchor::tx::Call::WithValue { to: bytes20(&to)?, value, data: Vec::new() }, galeed_cli::net::Priced { fees, rest: false }, &|_| Ok(())),
        }
        .map_err(|f| crate::publish::says_of(&f))?;
        match galeed_cli::net::landed(Some(&receipt)) {
            Ok(_) => Ok(tx),
            Err(_) => Err(crate::lang::with_detail(R_REVERTED, tx)),
        }
    };
    match went() {
        Ok(tx) => crate::publish::Step { ok: true, says: tx, entry_id: String::new() },
        Err(says) => crate::publish::Step { ok: false, says, entry_id: String::new() },
    }
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub chain: u64,
    pub to: String,
    pub again: String,
    pub typed: String,
    pub all: bool,
    pub known: bool,
    pub trial: Option<(String, Amount, Result<Trial, String>)>,
    pub said: Option<String>,
}

impl Sheet {
    pub fn new(chain: u64) -> Sheet {
        Sheet { chain, to: String::new(), again: String::new(), typed: String::new(), all: false, known: false, trial: None, said: None }
    }

    pub fn amount(&self) -> Result<Option<Amount>, &'static str> {
        crate::bridge::amount_asked(&self.typed, self.all)
    }

    pub fn asked(&self, me: &str) -> Option<(String, Amount)> {
        let to = address(&self.to, me).ok()?;
        Some((to, self.amount().ok().flatten()?))
    }

    pub fn tried(&self, me: &str) -> Option<&Result<Trial, String>> {
        let (to, amount) = self.asked(me)?;
        self.trial.as_ref().filter(|(t, a, _)| *t == to && *a == amount).map(|(_, _, r)| r)
    }

    pub fn ready(&self, me: &str) -> bool {
        matches!(self.tried(me), Some(Ok(_))) && address(&self.to, me).is_ok_and(|to| twice(&to, Some(&self.again), self.known).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "0x44bd000000000000000000000000000000005cd9";
    const TO: &str = "0x7a500000000000000000000000000000000085c3";

    #[test]
    fn an_address_no_one_here_knows_is_typed_twice_and_a_known_one_once() {
        assert_eq!(twice(TO, None, false), Err(R_AGAIN.into()), "victim: one who mistypes a character and sends to nobody");
        assert_eq!(twice(TO, Some("0x7a500000000000000000000000000000000085c4"), true), Err(R_AGAIN.into()), "typed and not the same: refused even for a known one");
        assert_eq!((twice(TO, Some(&TO.to_uppercase().replace("0X", "0x")), false), twice(TO, Some(" "), true)), (Ok(()), Ok(())));
    }

    #[test]
    fn what_is_no_address_the_zero_one_and_the_keys_own_are_refused_before_any_node_is_asked() {
        for bad in ["", "0x12", "0x0000000000000000000000000000000000000000", "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD"] {
            assert!(address(bad, ME).is_err_and(|w| w.starts_with(R_ADDRESS)), "{bad}");
        }
        assert_eq!(address(&ME.to_uppercase().replace("0X", "0x"), ME), Err(R_SELF.into()), "victim: one who pays a fee to move nothing");
        assert_eq!(address(TO, ME), Ok(TO.into()));
    }

    #[test]
    fn a_price_read_for_another_address_or_amount_sends_nothing() {
        let trial = |to: &str| Ok(Trial { chain: 1, to: to.into(), amount: 5, fee_cap: 1, held: 10 });
        let mut sh = Sheet { to: TO.into(), again: TO.into(), typed: "0.5".into(), ..Sheet::new(1) };
        assert!(!sh.ready(ME), "nothing priced yet");
        let asked = sh.asked(ME).expect("an address and an amount");
        sh.trial = Some((asked.0.clone(), asked.1, trial(TO)));
        assert!(sh.ready(ME));
        sh.typed = "0.6".into();
        assert!(!sh.ready(ME), "victim: one who changes the amount and presses at the price of the old one");
        sh.typed = "0.5".into();
        sh.again = "0x7a500000000000000000000000000000000085c4".into();
        assert!(!sh.ready(ME));
        sh.again = TO.into();
        sh.trial = Some((asked.0, asked.1, Err(crate::bridge::R_SHORT.into())));
        assert!(!sh.ready(ME), "too little: the key stays grey");
    }
}
