pub use crate::carried::{
    batch_len, calldata_len, calldata_max, hashes_of, held, held_among, held_among_asks, latest_among, on_chain, registry_calldata, sign_at, target, Held, NotSaid, OnChain, ANCHOR_CARRIED, ANCHOR_CARRIED_MANY,
};
pub use zikaron_anchor::send::{
    again, base_fee_of, block_time_params, confirm, confirm_each, data_fee, earlier, estimate_call, estimate_gas, estimate_within, head_of, nonce_params, read_head, sign_plain, submit, tip_of, tip_params, unheld, value_of_raw, Again, Confirm,
    Earlier, Fees, NoGas, Unheld, Unsigned, DATA_FEE_ORACLE, GAS_MAX, MAX_FEE, ONE_ASK, PRIORITY_FEE, RECEIPT_BACKOFF, REPLACE_BUMP_PERCENT, TIP_BLOCKS, TIP_PERCENTILE,
};

pub const GAS_LIMIT: u64 = 1 << 24;

pub use zikaron_anchor::send::limit_for;


pub fn ceiled(fees: Fees) -> Fees {
    Fees { gas_limit: GAS_LIMIT, ..fees }
}

pub fn fallback() -> Fees {
    ceiled(Fees::fallback())
}

pub fn fees_of(base_fee: Option<u64>, tip: Option<u64>) -> Fees {
    ceiled(Fees::of(base_fee, tip))
}

pub fn read_fees(ep: &mut dyn crate::rpc::Endpoint) -> Fees {
    ceiled(zikaron_anchor::send::read_fees(ep))
}

pub fn fee_cap_wei() -> u128 {
    fallback().cap_wei()
}

pub fn with_estimate(fees: Fees, estimate: u64) -> Fees {
    Fees { gas_limit: limit_for(estimate), ..fees }
}

pub fn replacing(old: Fees, now: Fees) -> Fees {
    Fees::replacing(old, now)
}

