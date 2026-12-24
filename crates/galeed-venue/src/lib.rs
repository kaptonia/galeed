#![forbid(unsafe_code)]

pub mod abi;
#[cfg(not(target_arch = "wasm32"))]
pub mod deployment;
#[cfg(not(target_arch = "wasm32"))]
pub mod errors;
#[cfg(not(target_arch = "wasm32"))]
pub mod multi;
#[cfg(not(target_arch = "wasm32"))]
pub mod quote;
#[cfg(not(target_arch = "wasm32"))]
pub mod read;
pub mod seat;
#[cfg(not(target_arch = "wasm32"))]
pub mod split;
#[cfg(not(target_arch = "wasm32"))]
pub mod write;
