use alloy_primitives::{Address, U256};
use alloy_sol_types::{sol, SolCall, SolError, SolEvent, SolValue};
use galeed::cryptox::keccak256;
use galeed::hexform;
use galeed::json::Value;
use galeed::literals::SPLIT_STANDARD;

sol! {
    struct Share {
        address payee;
        uint16 bps;
    }

    interface GaleedSplit {
        event Opened(address indexed instance, Share[] shares, address rest);
        event Paid(address indexed token, address indexed payee, uint256 amount);
        event Held(address indexed token, address indexed payee, uint256 amount);

        error BadTerms();
        error NotStandard();
        error NotInstance();
        error Busy();
        error NoBalance();
        error LowGas();

        function open(Share[] calldata shares, address rest) external returns (address instance);
        function termsOf(address instance) external view returns (Share[] memory shares, address rest);
        function release(address token) external;
        function owed(address payee, address token) external view returns (uint256);
    }

    interface Token {
        function balanceOf(address who) external view returns (uint256);
    }
}

pub const SALT_WORDS: &str = "galeed/split";
pub const ROWS_MAX: usize = 8;
pub const BPS_MAX: u32 = 10_000;
pub const RELEASE_GAS_FLOOR: u64 = 3_600_000;

pub const OPEN: &str = <GaleedSplit::openCall as SolCall>::SIGNATURE;
pub const RELEASE: &str = <GaleedSplit::releaseCall as SolCall>::SIGNATURE;
pub const PAID: &str = <GaleedSplit::Paid as SolEvent>::SIGNATURE;
pub const HELD: &str = <GaleedSplit::Held as SolEvent>::SIGNATURE;

const PROXY_HEAD: &str = "3d602d80600a3d3981f3363d3d373d3d3d363d73";
const PROXY_TAIL: &str = "5af43d82803e903d91602b57fd5bf3";

pub type Row = ([u8; 20], u16);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    shares: Vec<Row>,
    rest: [u8; 20],
}

impl Terms {
    pub fn new(shares: Vec<Row>, rest: [u8; 20]) -> Option<Terms> {
        let sum: u32 = shares.iter().map(|(_, b)| u32::from(*b)).sum();
        let whole = (1..=ROWS_MAX).contains(&shares.len()) && sum <= BPS_MAX && rest != [0u8; 20];
        (whole && shares.iter().all(|(p, b)| *p != [0u8; 20] && *b >= 1)).then_some(Terms { shares, rest })
    }

    pub fn shares(&self) -> &[Row] {
        &self.shares
    }

    pub fn rest(&self) -> [u8; 20] {
        self.rest
    }

    pub fn payees(&self) -> Vec<[u8; 20]> {
        let mut out: Vec<[u8; 20]> = Vec::new();
        for p in self.shares.iter().map(|(p, _)| *p).chain([self.rest]) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    fn rows(&self) -> Vec<Share> {
        self.shares.iter().map(|(p, b)| Share { payee: Address::from(*p), bps: *b }).collect()
    }

    pub fn instance(&self) -> [u8; 20] {
        let salt = keccak256(&(self.rows(), Address::from(self.rest)).abi_encode_params());
        let mut init = hexform::decode_digits(PROXY_HEAD.as_bytes()).unwrap_or_default();
        init.extend_from_slice(&standard());
        init.extend(hexform::decode_digits(PROXY_TAIL.as_bytes()).unwrap_or_default());
        crate::deploy::create2(&standard(), &salt, &init)
    }
}

pub fn salt() -> [u8; 32] {
    galeed::cryptox::keccak256(SALT_WORDS.as_bytes())
}

pub fn checked(init: &[u8], deployer: &[u8; 20]) -> Result<(), String> {
    let at = galeed::hexform::encode(&crate::deploy::create2(deployer, &salt(), init));
    if at != galeed::literals::SPLIT_STANDARD {
        return Err(format!("split standard address {at} is not the family's {}: nothing sent", galeed::literals::SPLIT_STANDARD));
    }
    Ok(())
}

pub fn standard() -> [u8; 20] {
    hexform::decode_form(SPLIT_STANDARD).try_into().unwrap_or([0u8; 20])
}

pub fn no_code_hash() -> String {
    hexform::encode(&keccak256(b""))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SplitCall {
    Open(Terms),
    Release { terms: Terms, token: [u8; 20] },
}

impl SplitCall {
    pub fn to_and_data(&self) -> ([u8; 20], Vec<u8>) {
        match self {
            SplitCall::Open(t) => (standard(), GaleedSplit::openCall { shares: t.rows(), rest: Address::from(t.rest) }.abi_encode()),
            SplitCall::Release { terms, token } => (terms.instance(), GaleedSplit::releaseCall { token: Address::from(*token) }.abi_encode()),
        }
    }
}

mod key {
    pub const DOES: &str = "does";
    pub const SHARES: &str = "shares";
    pub const REST: &str = "rest";
    pub const TOKEN: &str = "token";
    pub const PAYEE: &str = "payee";
    pub const BPS: &str = "bps";
}

const DOES_OPEN: &str = "open";
const DOES_RELEASE: &str = "release";

pub fn shares_value(rows: &[Row]) -> Value {
    Value::Arr(rows.iter().map(|(p, b)| Value::Obj(vec![(key::BPS.to_string(), Value::Int(u64::from(*b))), (key::PAYEE.to_string(), Value::Str(hexform::encode(p)))])).collect())
}

fn address(v: &Value, k: &str) -> Option<[u8; 20]> {
    let s = v.get(k)?.as_str().filter(|s| hexform::is_hex20(s))?;
    hexform::decode_form(s).try_into().ok()
}

impl SplitCall {
    pub fn members(&self) -> Vec<(String, Value)> {
        let (does, terms, token) = match self {
            SplitCall::Open(t) => (DOES_OPEN, t, None),
            SplitCall::Release { terms, token } => (DOES_RELEASE, terms, Some(token)),
        };
        let mut out = vec![
            (key::DOES.to_string(), Value::Str(does.to_string())),
            (key::SHARES.to_string(), shares_value(&terms.shares)),
            (key::REST.to_string(), Value::Str(hexform::encode(&terms.rest))),
        ];
        out.extend(token.map(|t| (key::TOKEN.to_string(), Value::Str(hexform::encode(t)))));
        out
    }

    pub fn of_members(v: &Value) -> Option<SplitCall> {
        let row = |r: &Value| -> Option<Row> {
            r.as_obj().filter(|m| m.len() == 2)?;
            Some((address(r, key::PAYEE)?, u16::try_from(r.get(key::BPS)?.as_int()?).ok()?))
        };
        let terms = Terms::new(v.get(key::SHARES)?.as_arr()?.iter().map(row).collect::<Option<_>>()?, address(v, key::REST)?)?;
        match (v.get(key::DOES)?.as_str()?, v.get(key::TOKEN)) {
            (DOES_OPEN, None) => Some(SplitCall::Open(terms)),
            (DOES_RELEASE, Some(_)) => Some(SplitCall::Release { terms, token: address(v, key::TOKEN)? }),
            _ => None,
        }
    }
}

pub fn terms_of_data(instance: &[u8; 20]) -> Vec<u8> {
    GaleedSplit::termsOfCall { instance: Address::from(*instance) }.abi_encode()
}

pub fn terms_answer(b: &[u8]) -> Option<(Vec<Row>, [u8; 20])> {
    let r = GaleedSplit::termsOfCall::abi_decode_returns(b).ok()?;
    Some((r.shares.iter().map(|s| (s.payee.into_array(), s.bps)).collect(), r.rest.into_array()))
}

pub fn owed_data(payee: &[u8; 20], token: &[u8; 20]) -> Vec<u8> {
    GaleedSplit::owedCall { payee: Address::from(*payee), token: Address::from(*token) }.abi_encode()
}

pub fn balance_data(who: &[u8; 20]) -> Vec<u8> {
    Token::balanceOfCall { who: Address::from(*who) }.abi_encode()
}

pub fn amount_answer(b: &[u8]) -> Option<U256> {
    (b.len() == 32).then(|| U256::from_be_slice(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub payee: [u8; 20],
    pub paid: bool,
    pub amount: U256,
}

pub fn told(topics: &[Vec<u8>], data: &[u8], token: &[u8; 20]) -> Option<Told> {
    let [sig, about, payee] = topics else { return None };
    let paid = match sig.as_slice() {
        s if s == GaleedSplit::Paid::SIGNATURE_HASH.as_slice() => true,
        s if s == GaleedSplit::Held::SIGNATURE_HASH.as_slice() => false,
        _ => return None,
    };
    let address = |w: &[u8]| -> Option<[u8; 20]> { (w.len() == 32 && w[..12].iter().all(|b| *b == 0)).then(|| w[12..].try_into().ok()).flatten() };
    (address(about)? == *token).then_some(())?;
    Some(Told { payee: address(payee)?, paid, amount: amount_answer(data)? })
}

pub fn unsplit(balance: U256, kept: &[U256]) -> U256 {
    kept.iter().fold(balance, |left, k| left.saturating_sub(*k))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    BadTerms,
    NotStandard,
    NotInstance,
    Busy,
    NoBalance,
    LowGas,
}

impl Refused {
    pub const ALL: [(Refused, [u8; 4], &'static str); 6] = [
        (Refused::BadTerms, GaleedSplit::BadTerms::SELECTOR, "split-bad-terms"),
        (Refused::NotStandard, GaleedSplit::NotStandard::SELECTOR, "split-not-standard"),
        (Refused::NotInstance, GaleedSplit::NotInstance::SELECTOR, "split-not-instance"),
        (Refused::Busy, GaleedSplit::Busy::SELECTOR, "split-busy"),
        (Refused::NoBalance, GaleedSplit::NoBalance::SELECTOR, "split-no-balance"),
        (Refused::LowGas, GaleedSplit::LowGas::SELECTOR, "split-low-gas"),
    ];

    pub fn of(data: &[u8]) -> Option<Refused> {
        let head: [u8; 4] = data.get(..4)?.try_into().ok()?;
        Refused::ALL.iter().find(|(_, s, _)| *s == head).map(|(r, _, _)| *r)
    }

    pub fn name(self) -> &'static str {
        Refused::ALL.iter().find(|(r, _, _)| *r == self).map_or("", |(_, _, n)| n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Terms {
        Terms::new(vec![([0xb1; 20], 1_250), ([0xa1; 20], 500)], [0xe1; 20]).unwrap()
    }

    #[test]
    fn terms_outside_their_form_are_no_terms_and_open_nothing() {
        let a = [1u8; 20];
        assert!(Terms::new(vec![], a).is_none());
        assert!(Terms::new(vec![(a, 1); 8], a).is_some() && Terms::new(vec![(a, 1); 9], a).is_none());
        assert!(Terms::new(vec![(a, 5_000), (a, 5_000)], a).is_some() && Terms::new(vec![(a, 5_000), (a, 5_001)], a).is_none());
        assert!(Terms::new(vec![(a, 0)], a).is_none() && Terms::new(vec![([0; 20], 1)], a).is_none());
        assert!(Terms::new(vec![(a, 1)], [0; 20]).is_none(), "victim: a judge with no payout wallet whose own share would go nowhere");
    }

    #[test]
    fn a_split_call_goes_to_the_standard_or_to_the_instance_its_own_terms_open() {
        let t = terms();
        let (to, data) = SplitCall::Open(t.clone()).to_and_data();
        assert_eq!((hexform::encode(&to).as_str(), &data[..4]), (SPLIT_STANDARD, crate::abi::selector(OPEN).as_slice()));
        let (to, data) = SplitCall::Release { terms: t.clone(), token: [7; 20] }.to_and_data();
        assert_eq!((to, &data[..4], data.len()), (t.instance(), crate::abi::selector(RELEASE).as_slice(), 36));
        let turned = Terms::new(t.shares().iter().rev().copied().collect(), t.rest()).unwrap();
        assert_ne!(turned.instance(), t.instance(), "the order of the rows is part of the terms");
        assert_ne!(Terms::new(t.shares().to_vec(), [0xe2; 20]).unwrap().instance(), t.instance(), "and so is who takes the rest");
    }

    #[test]
    fn the_standard_is_where_the_family_records_it() {
        let deployer: [u8; 20] = hexform::decode_form(crate::chelek::DEPLOYER).try_into().unwrap();
        let creation: [u8; 32] = hexform::decode_form(&galeed::literals::datum_text(galeed::literals::DATA_SPLIT_CREATION_HASH).unwrap()).try_into().unwrap();
        let mut b = vec![0xffu8];
        b.extend(deployer);
        b.extend(keccak256(SALT_WORDS.as_bytes()));
        b.extend(creation);
        assert_eq!(hexform::encode(&keccak256(&b)[12..]), SPLIT_STANDARD);
        let mut proxy = hexform::decode_digits(&PROXY_HEAD.as_bytes()[20..]).unwrap();
        proxy.extend(standard());
        proxy.extend(hexform::decode_digits(PROXY_TAIL.as_bytes()).unwrap());
        assert_eq!((proxy.len(), Some(hexform::encode(&keccak256(&proxy)))), (45, galeed::literals::datum_text(galeed::literals::DATA_SPLIT_INSTANCE_CODE_HASH)));
        assert_eq!(galeed::literals::datum_text(galeed::literals::DATA_SPLIT_STANDARD).as_deref(), Some(SPLIT_STANDARD));
        assert_eq!(galeed::literals::datum_text(galeed::literals::DATA_SPLIT_CODE_HASH).as_deref(), Some(galeed::literals::SPLIT_CODE_HASH));
    }

    #[test]
    fn a_reverted_split_is_told_by_its_own_name() {
        for (hex, name) in [("8dc59921", "split-bad-terms"), ("6795c763", "split-not-instance"), ("4a48966d", "split-low-gas"), ("c2caa2a6", "split-no-balance")] {
            let data = hexform::decode_digits(hex.as_bytes()).unwrap();
            assert_eq!(Refused::of(&data).map(Refused::name), Some(name));
        }
        assert_eq!(Refused::of(&[1, 2, 3]), None);
    }

    #[test]
    fn what_is_unsplit_is_the_balance_less_what_is_kept_for_each() {
        let n = |x: u64| U256::from(x);
        assert_eq!(unsplit(n(100), &[n(30), n(20)]), n(50));
        assert_eq!(unsplit(n(10), &[n(30)]), n(0), "a token that shrank leaves nothing new to split");
    }
}
