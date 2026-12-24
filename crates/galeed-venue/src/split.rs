use crate::deployment::{self, Recognised};
use crate::read::{eth_call, weaker, ReadError, Sourced};
use galeed::hexform;
use galeed::literals::{SPLIT_CODE_HASH, SPLIT_STANDARD};
use galeed_anchor::split::{self as abi, Row, Terms};
use galeed_chain::endpoints::{Endpoints, Nodes};

pub use alloy_primitives::U256;

pub const CODE: &str = "split-code";
pub const TERMS: &str = "termsOf";
pub const OWED: &str = "owed";
pub const BALANCE: &str = "balanceOf";

pub fn standard_code(rpc: &Nodes, eps: &Endpoints, chain_id: u64) -> Result<Sourced<String>, ReadError> {
    match deployment::recognise(rpc, eps, chain_id, SPLIT_STANDARD, SPLIT_CODE_HASH) {
        Recognised::Yes { code_hash, sourcing } => Ok(Sourced { value: code_hash, sourcing }),
        Recognised::RedLine { got, sourcing, .. } => Ok(Sourced { value: got, sourcing }),
        Recognised::NoCode { sourcing } => Ok(Sourced { value: abi::no_code_hash(), sourcing }),
        Recognised::Unavailable { reading, who } => Err(ReadError::Unread { what: CODE, reading, who }),
    }
}

pub fn terms_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, instance: &[u8; 20]) -> Result<Sourced<(Vec<Row>, [u8; 20])>, ReadError> {
    let got = eth_call(rpc, eps, chain_id, SPLIT_STANDARD, &abi::terms_of_data(instance), TERMS)?;
    let value = abi::terms_answer(&got.value).ok_or(ReadError::Shape { what: TERMS })?;
    Ok(Sourced { value, sourcing: got.sourcing })
}

fn amount(rpc: &Nodes, eps: &Endpoints, chain_id: u64, at: &[u8; 20], data: &[u8], what: &'static str) -> Result<Sourced<U256>, ReadError> {
    let got = eth_call(rpc, eps, chain_id, &hexform::encode(at), data, what)?;
    let value = abi::amount_answer(&got.value).ok_or(ReadError::Shape { what })?;
    Ok(Sourced { value, sourcing: got.sourcing })
}

pub fn balance_of(rpc: &Nodes, eps: &Endpoints, chain_id: u64, token: &[u8; 20], who: &[u8; 20]) -> Result<Sourced<U256>, ReadError> {
    amount(rpc, eps, chain_id, token, &abi::balance_data(who), BALANCE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub balance: U256,
    pub owed: Vec<([u8; 20], U256)>,
}

impl Held {
    pub fn unsplit(&self) -> U256 {
        abi::unsplit(self.balance, &self.owed.iter().map(|(_, o)| *o).collect::<Vec<_>>())
    }

    pub fn anything(&self) -> bool {
        self.balance > U256::ZERO
    }
}

pub fn held(rpc: &Nodes, eps: &Endpoints, chain_id: u64, terms: &Terms, token: &[u8; 20]) -> Result<Sourced<Held>, ReadError> {
    let instance = terms.instance();
    let balance = amount(rpc, eps, chain_id, token, &abi::balance_data(&instance), BALANCE)?;
    let mut sourcing = balance.sourcing;
    let mut owed = Vec::new();
    for p in terms.payees() {
        let got = amount(rpc, eps, chain_id, &instance, &abi::owed_data(&p, token), OWED)?;
        sourcing = weaker(sourcing, got.sourcing);
        owed.push((p, got.value));
    }
    Ok(Sourced { value: Held { balance: balance.value, owed }, sourcing })
}
