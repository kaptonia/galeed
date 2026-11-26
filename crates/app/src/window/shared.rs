use super::*;

pub(super) fn eth_exact(wei: u128) -> String {
    const WEI: u128 = 1_000_000_000_000_000_000;
    let frac = format!("{:018}", wei % WEI);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        (wei / WEI).to_string()
    } else {
        format!("{}.{frac}", wei / WEI)
    }
}

pub(super) fn held_amount(wei: u128, say: impl Fn(&str) -> String) -> galeed_ui::layer::Amount {
    galeed_ui::layer::Amount::new(say(&eth_held(wei)), say(&eth_exact(wei)))
}

pub(super) fn no_amount(words: impl Into<String>) -> galeed_ui::layer::Amount {
    let w = words.into();
    galeed_ui::layer::Amount::new(w.clone(), w)
}

impl Win {

    pub(super) fn read_detail(&mut self, want: Option<&str>) {
        let got = match (want, self.shell.home.as_ref()) {
            (Some(w), Some(home)) => Some(crate::ledgerx::detail(home, w)),
            _ => None,
        };
        match got {
            Some(Ok(d)) => {
                self.opened = Some(d);
                self.ux.u3.opened_tried = None;
            }
            Some(Err(f)) => {
                self.opened = None;
                self.shell.trouble(f);
            }
            None => {}
        }
    }

}

#[cfg(test)]
mod amounts {
    use super::{eth_cap, eth_held};

    const ETH: u128 = 1_000_000_000_000_000_000;
    const GWEI: u128 = 1_000_000_000;

    #[test]
    fn zero_is_zero() {
        assert_eq!(eth_cap(0), "0");
        assert_eq!(eth_held(0), "0");
    }

    #[test]
    fn one_wei_is_not_zero() {
        assert_eq!(eth_cap(1), "0.000000000000000001");
        assert_eq!(eth_held(1), "0.000000000000000001");
    }

    #[test]
    fn exactly_at_the_fourth_decimal() {
        assert_eq!(eth_cap(ETH / 10_000), "0.0001");
        assert_eq!(eth_held(ETH / 10_000), "0.0001");
    }

    #[test]
    fn six_gwei() {
        assert_eq!(eth_cap(6 * GWEI), "0.000000006");
        assert_eq!(eth_held(6 * GWEI), "0.000000006");
    }

    #[test]
    fn small_amounts_keep_three_significant_digits() {
        assert_eq!(eth_cap(94_500_000_000_000), "0.0000945");
        assert_eq!(eth_held(94_500_000_000_000), "0.0000945");
        assert_eq!(eth_cap(420_000_000_000_000), "0.00042");
        assert_eq!(eth_held(420_000_000_000_000), "0.00042");
        assert_eq!(eth_cap(94_512_345_678_901), "0.0000946");
        assert_eq!(eth_held(94_512_345_678_901), "0.0000945");
    }

    #[test]
    fn whole_amounts_keep_four_decimals() {
        assert_eq!(eth_cap(2 * ETH), "2.0000");
        assert_eq!(eth_held(2 * ETH), "2.0000");
        assert_eq!(eth_cap(2 * ETH + 1), "2.0001");
        assert_eq!(eth_held(2 * ETH + 1), "2.0000");
        assert_eq!(eth_held(12_345_678_900_000_000_000), "12.3456");
        assert_eq!(eth_cap(12_345_678_900_000_000_000), "12.3457");
    }

    #[test]
    fn the_top_of_u128() {
        assert_eq!(eth_cap(u128::MAX), "340282366920938463463.3747");
        assert_eq!(eth_held(u128::MAX), "340282366920938463463.3746");
    }

    #[test]
    fn rounding_up_carries_across_places() {
        assert_eq!(eth_cap(99_950_000_000_000), "0.0001");
        assert_eq!(eth_held(99_950_000_000_000), "0.0000999");
        assert_eq!(eth_cap(999_999_999_999_999_999), "1.0000");
        assert_eq!(eth_held(999_999_999_999_999_999), "0.9999");
    }
}

pub(super) fn user_kind_key(k: galeed::tokens::EntryType) -> Key {
    match k {
        galeed::tokens::EntryType::Genesis => Key::WizGenesisTitle,
        galeed::tokens::EntryType::Succession => Key::TagHandover,
        other => kind_key(other),
    }
}
