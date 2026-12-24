use std::cmp::Ordering;

const MOST: &str = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
pub const ZERO: &str = "0";

pub fn is_uint(s: &str) -> bool {
    !s.is_empty() && s.len() <= MOST.len() && s.bytes().all(|b| b.is_ascii_digit()) && (s.len() == 1 || !s.starts_with('0')) && cmp(s, MOST) != Ordering::Greater
}

fn cmp(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn trimmed(digits: Vec<u8>) -> String {
    let s: String = digits.into_iter().map(|d| char::from(b'0' + d)).collect();
    match s.trim_start_matches('0') {
        "" => ZERO.to_string(),
        t => t.to_string(),
    }
}

pub fn sum(a: &str, b: &str) -> String {
    let at = |s: &str, i: usize| s.len().checked_sub(i + 1).map_or(0, |k| s.as_bytes()[k] - b'0');
    let mut carry = 0;
    let mut out: Vec<u8> = (0..=a.len().max(b.len()))
        .map(|i| {
            let d = at(a, i) + at(b, i) + carry;
            carry = d / 10;
            d % 10
        })
        .collect();
    out.reverse();
    trimmed(out)
}

pub fn part(amount: &str, bps: u64) -> String {
    let mut carry: u64 = 0;
    let mut product: Vec<u8> = Vec::with_capacity(amount.len() + 20);
    for d in amount.bytes().rev() {
        let x = u64::from(d - b'0') * bps + carry;
        product.push((x % 10) as u8);
        carry = x / 10;
    }
    while carry > 0 {
        product.push((carry % 10) as u8);
        carry /= 10;
    }
    let kept: Vec<u8> = product.into_iter().skip(4).rev().collect();
    trimmed(kept)
}

pub fn of_be(bytes: &[u8]) -> String {
    let mut digits: Vec<u8> = vec![0];
    for b in bytes {
        let mut carry = u32::from(*b);
        for d in digits.iter_mut().rev() {
            let v = u32::from(*d) * 256 + carry;
            *d = (v % 10) as u8;
            carry = v / 10;
        }
        while carry > 0 {
            digits.insert(0, (carry % 10) as u8);
            carry /= 10;
        }
    }
    trimmed(digits)
}

pub fn less(a: &str, b: &str) -> Option<String> {
    if cmp(a, b) == Ordering::Less {
        return None;
    }
    let at = |s: &str, i: usize| s.len().checked_sub(i + 1).map_or(0, |k| i32::from(s.as_bytes()[k] - b'0'));
    let mut borrow = 0;
    let mut out: Vec<u8> = (0..a.len())
        .map(|i| {
            let d = at(a, i) - at(b, i) - borrow;
            borrow = i32::from(d < 0);
            (d + 10 * borrow) as u8
        })
        .collect();
    out.reverse();
    Some(trimmed(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_rounded_down_and_never_wraps() {
        assert_eq!(part("1", 9_999), "0");
        assert_eq!(part("10000", 1_250), "1250");
        assert_eq!(part("19999", 5_000), "9999");
        assert_eq!(part(ZERO, 10_000), "0");
        assert_eq!(part(MOST, 10_000), MOST, "victim: a judge whose whole fee, shared whole, reads as less");
        let two = sum(MOST, MOST);
        assert_eq!(two, "231584178474632390847141970017375815706539969331281128078915168015826259279870", "the sum may exceed a uint");
        assert_eq!(part(&two, 5_000), MOST);
    }

    #[test]
    fn a_word_reads_as_its_digits_and_a_larger_amount_is_never_taken_from_a_smaller() {
        assert_eq!((of_be(&[0xff; 32]).as_str(), of_be(&[]).as_str(), of_be(&[1, 0]).as_str()), (MOST, ZERO, "256"));
        assert_eq!((less("1000", "1").as_deref(), less("7", "7").as_deref(), less("9", "10")), (Some("999"), Some(ZERO), None));
    }

    #[test]
    fn an_amount_has_one_spelling_and_stops_at_the_words_width() {
        assert!(is_uint("0") && is_uint(MOST));
        for bad in ["", "00", "01", "-1", "1.0", " 1", "115792089237316195423570985008687907853269984665640564039457584007913129639936"] {
            assert!(!is_uint(bad), "{bad}");
        }
    }
}
