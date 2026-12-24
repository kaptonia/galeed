#![forbid(unsafe_code)]

pub mod abi;
#[cfg(not(target_arch = "wasm32"))]
pub mod chelek;
#[cfg(not(target_arch = "wasm32"))]
pub mod codehash;
#[cfg(not(target_arch = "wasm32"))]
pub mod company;
pub mod deploy;
#[cfg(not(target_arch = "wasm32"))]
pub mod forms;
#[cfg(not(target_arch = "wasm32"))]
pub mod kitcap;
#[cfg(not(target_arch = "wasm32"))]
pub mod proposal;
#[cfg(not(target_arch = "wasm32"))]
pub mod router;
pub mod split;
#[cfg(not(target_arch = "wasm32"))]
pub mod trie;
#[cfg(not(target_arch = "wasm32"))]
pub mod tx;
