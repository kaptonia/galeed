use crate::lang::{t, Key};
use galeed_cli::units;
use crate::tokens::Coins;
use galeed_store::global::TokenRow;
use std::path::Path;
use std::sync::Mutex;

#[derive(Clone, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct Raw(String);

impl Raw {
    pub fn of(text: &str) -> Raw {
        Raw(text.trim().to_string())
    }

    pub fn units(n: u128) -> Raw {
        Raw(n.to_string())
    }

    pub fn value(&self) -> Option<u128> {
        if self.0.starts_with("0x") || self.0.starts_with("0X") {
            return galeed_cli::v7::hex_amount(&self.0);
        }
        self.0.parse().ok()
    }

    fn digits(&self) -> String {
        self.value().map_or_else(|| self.0.clone(), |n| n.to_string())
    }

    pub fn or_zero(&self) -> u128 {
        self.value().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn key_part(&self) -> &str {
        &self.0
    }

    pub fn word(&self) -> Option<[u8; 32]> {
        galeed_cli::v7::amount_word(&self.0)
    }

    pub fn face(&self) -> galeed::json::Value {
        galeed::json::Value::Str(self.0.clone())
    }
}

impl From<&str> for Raw {
    fn from(text: &str) -> Raw {
        Raw::of(text)
    }
}

impl std::fmt::Debug for Raw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Raw({:?})", self.0)
    }
}

pub fn words() -> units::Words<'static> {
    units::Words { smallest: t(Key::MoneyRawUnit), unlisted: t(Key::StudioTokenUnlisted) }
}

type Learned = Vec<(u64, String, u8)>;

fn learned() -> &'static Mutex<Learned> {
    static LEARNED: std::sync::OnceLock<Mutex<Learned>> = std::sync::OnceLock::new();
    LEARNED.get_or_init(|| Mutex::new(Vec::new()))
}

fn learned_of(chain: u64, token: &str) -> Option<u8> {
    learned().lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(c, a, _)| *c == chain && a.eq_ignore_ascii_case(token)).map(|(_, _, d)| *d)
}

#[cfg(test)]
thread_local! {
    pub static LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn decimals(coins: &Coins, token: &str) -> Option<u8> {
    #[cfg(test)]
    LOOKUPS.with(|n| n.set(n.get() + 1));
    crate::tokens::decimals_in(coins, token).or_else(|| learned_of(coins.chain(), token))
}

pub fn learn(data: &Path, addr: &str, chain: u64, token: &str) {
    if token.trim().is_empty() || crate::tokens::decimals_in(&crate::tokens::list(data, chain), token).is_some() || learned_of(chain, token).is_some() {
        return;
    }
    if let crate::tokens::Reading::Decimals(d, _) = crate::tokens::read_chain(&crate::endpoints::read_line(data, addr, chain), token) {
        learned().lock().unwrap_or_else(|e| e.into_inner()).push((chain, token.to_ascii_lowercase(), d));
    }
}

pub fn ask_decimals(data: &Path, addr: &str, chain: u64, token: &str) -> units::Asked {
    let line = crate::endpoints::chain_line(data, addr, chain).unwrap_or_else(|| crate::endpoints::seat_line(data, addr));
    match crate::tokens::read_chain(&line, token.trim()) {
        crate::tokens::Reading::Decimals(d, _) => units::Asked::Decimals(d),
        crate::tokens::Reading::NoDecimals => units::Asked::NoFunction,
        crate::tokens::Reading::NoCode => units::Asked::NoContract,
        crate::tokens::Reading::Unreachable | crate::tokens::Reading::OneNode => units::Asked::Unreached,
    }
}

pub fn action_decimals(data: &Path, addr: &str, rows: &[TokenRow], chain: u64, token: &str) -> Result<u8, &'static str> {
    action_decimals_by(rows, token, &mut || ask_decimals(data, addr, chain, token))
}

pub fn action_decimals_by(rows: &[TokenRow], token: &str, ask: &mut dyn FnMut() -> units::Asked) -> Result<u8, &'static str> {
    use galeed_store::global as g;
    let row = rows.iter().find(|r| r.address.eq_ignore_ascii_case(token.trim()));
    let source = match row.map(|r| r.decimals_source.as_str()) {
        None => units::Source::Absent,
        Some(g::DECIMALS_FACTORY) => units::Source::Shipped,
        Some(g::DECIMALS_CHAIN) => units::Source::Chain,
        Some(g::DECIMALS_MANUAL) => units::Source::Typed,
        Some(_) => units::Source::Pending,
    };
    units::action_decimals((source, row.and_then(|r| r.decimals)), ask)
}

pub fn name(rows: &Coins, token: &str) -> String {
    crate::tokens::label_in(rows, token).unwrap_or_else(|| units::unlisted(token, &words()))
}

pub fn figure(decimals: Option<u8>, raw: &Raw) -> String {
    units::figure(&raw.digits(), decimals, units::Form::Full, &words())
}

pub fn figure_amount(decimals: Option<u8>, raw: &Raw) -> galeed_ui::layer::Amount {
    let (shown, whole) = units::pair(&raw.digits(), decimals, None, &words());
    galeed_ui::layer::Amount::new(shown, whole)
}

pub fn show(rows: &Coins, token: &str, raw: &Raw) -> String {
    let (d, n) = (decimals(rows, token), name(rows, token));
    units::amount(&raw.digits(), d, &n, units::Form::Full, &words())
}

pub fn amount(rows: &Coins, token: &str, raw: &Raw) -> galeed_ui::layer::Amount {
    let (d, n) = (decimals(rows, token), name(rows, token));
    let (shown, whole) = units::pair(&raw.digits(), d, Some(&n), &words());
    galeed_ui::layer::Amount::new(shown, whole)
}

pub fn cell(rows: &Coins, token: &str, raw: &Raw) -> galeed_ui::own::table::Cell {
    let a = amount(rows, token, raw);
    galeed_ui::own::table::Cell::Money(a.shown, a.whole)
}

pub fn figure_cell(decimals: Option<u8>, raw: &Raw) -> galeed_ui::own::table::Cell {
    let a = figure_amount(decimals, raw);
    galeed_ui::own::table::Cell::Money(a.shown, a.whole)
}

pub fn integer(raw: &Raw) -> String {
    raw.digits()
}

pub fn prefill(decimals: Option<u8>, raw: &Raw) -> String {
    let digits = raw.digits();
    if let Some(typed) = digits.strip_prefix(REFUSED_MARK) {
        return typed.to_string();
    }
    let raw = digits.as_str();
    match decimals {
        Some(d) if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) => units::units_text(raw, d, false),
        _ => raw.to_string(),
    }
}

pub const R_UNSAVED: &str = "amount-unsaved";

const REFUSED_MARK: char = '!';

pub fn kept(cell: &str) -> Result<(), &'static str> {
    let c = cell.trim();
    if !c.starts_with(REFUSED_MARK) && c.bytes().all(|b| b.is_ascii_digit()) { Ok(()) } else { Err(R_UNSAVED) }
}

pub fn typed_into(cell: &mut String, decimals: Option<u8>, text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        cell.clear();
        return Ok(());
    }
    let Some(d) = decimals else {
        *cell = format!("{REFUSED_MARK}{}", text.trim());
        return Ok(());
    };
    match typed(d, text) {
        Ok(raw) => {
            *cell = raw;
            Ok(())
        }
        Err(why) => {
            *cell = format!("{REFUSED_MARK}{}", text.trim());
            Err(why)
        }
    }
}

pub fn settle(cell: &mut String, decimals: &mut dyn FnMut() -> Result<u8, &'static str>) -> Result<(), &'static str> {
    let Some(text) = cell.trim().strip_prefix(REFUSED_MARK).map(str::to_string) else { return Ok(()) };
    let d = decimals()?;
    *cell = typed(d, &text)?;
    Ok(())
}

pub fn typed(decimals: u8, text: &str) -> Result<String, &'static str> {
    units::units_of(text, decimals)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_typing_is_never_kept_whatever_its_text_reads_as() {
        let over = "1".to_string() + &"0".repeat(80);
        let two_256 = "115792089237316195423570985008687907853269984665640564039457584007913129639936";
        for (d, text) in [(Some(6u8), over.as_str()), (Some(0u8), two_256), (None, two_256)] {
            let mut cell = String::new();
            let _ = typed_into(&mut cell, d, text);
            assert_eq!(kept(&cell), Err(R_UNSAVED), "拒过或待定的不存:{cell}");
            assert_eq!(prefill(d, &Raw::of(&cell)), text, "格里照原样显出所敲");
        }
        let mut cell = String::new();
        typed_into(&mut cell, Some(6), "1.5").unwrap();
        assert_eq!((cell.as_str(), kept(&cell)), ("1500000", Ok(())));
    }

    #[test]
    fn a_typing_waits_for_the_decimals_and_the_action_settles_it() {
        let mut cell = String::new();
        assert_eq!(typed_into(&mut cell, None, "1.5"), Ok(()), "打字不拦");
        assert_eq!(prefill(None, &Raw::of(&cell)), "1.5", "字留着");
        assert_eq!(settle(&mut cell, &mut || Err(units::TOKEN_DECIMALS_UNREAD)), Err(units::TOKEN_DECIMALS_UNREAD));
        assert_eq!(prefill(None, &Raw::of(&cell)), "1.5", "拒了字还在");
        assert_eq!(settle(&mut cell, &mut || Ok(6)), Ok(()));
        assert_eq!((cell.as_str(), kept(&cell)), ("1500000", Ok(())), "链通了同一步即过、存对");
        let mut asked = false;
        assert_eq!(settle(&mut cell, &mut || { asked = true; Ok(6) }), Ok(()));
        assert!(!asked, "整数格不再问");
    }

    #[test]
    fn a_written_amount_round_trips_through_a_field_and_unknown_decimals_stay_raw() {
        for d in [18u8, 6] {
            let raw = typed(d, "0.5").unwrap();
            assert_eq!(raw, format!("5{}", "0".repeat(d as usize - 1)), "存的是最小单位整数");
            assert_eq!(figure(Some(d), &Raw::of(&raw)), "0.5", "再显示仍是 0.5");
            assert_eq!(prefill(Some(d), &Raw::of(&raw)), "0.5", "格内预填取原值换算");
        }
        assert_eq!(typed(6, "0.0000001"), Err(units::AMOUNT_TOO_PRECISE), "小数位超了即拒");
        assert_eq!(figure_amount(Some(18), &Raw::of("999999999000000000")).shown, "0.999999…", "向下截不进位");
        let raw = figure_amount(None, &Raw::of("300"));
        assert_eq!((raw.shown.as_str(), raw.cut()), (format!("300 {}", t(Key::MoneyRawUnit)).as_str(), false), "小数位未定:最小单位整数,不截短");
        assert_eq!(prefill(None, &Raw::of("300")), "300");
        assert_eq!(figure(Some(6), &Raw::of("0x00000000000000000000000000000000000000000000000000000000000f4240")), "1", "链上一字(十六进制)照整数写");
    }
}

#[cfg(test)]
mod raw_tests {
    use super::*;

    struct Probe<T>(std::marker::PhantomData<T>);

    trait Undrawn {
        fn drawn(&self) -> bool {
            false
        }
    }

    impl<T> Undrawn for &Probe<T> {}

    trait Drawn {
        fn drawn(&self) -> bool {
            true
        }
    }

    impl<T: std::fmt::Display> Drawn for Probe<T> {}

    #[test]
    fn an_amount_as_the_chain_gives_it_has_no_display_and_is_drawn_only_through_this_module() {
        assert!(!(&Probe::<Raw>(std::marker::PhantomData)).drawn(), "Raw is drawn as it is");
        assert!((&Probe::<String>(std::marker::PhantomData)).drawn(), "the probe reads a Display");
        let raw = Raw::units(1_000_000);
        assert_eq!(figure(Some(6), &raw), "1");
    }
}
