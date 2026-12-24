#![forbid(unsafe_code)]

pub const A2: &str = "A2";

pub fn seam() {
    galeed::trace::mark(A2);
}

pub mod action;
pub mod ahead;
pub mod deploy;
pub mod endpoints;
pub mod input;
pub mod judge;
pub mod node;
pub mod oneread;
pub mod patience;
pub mod proofs;
pub mod rest;
pub mod rlp;
pub mod scan;
pub mod send;
pub mod settled;
pub mod rpc;
pub mod said;
pub mod trie;
pub mod trouble;
pub mod tx;
pub mod wire;

pub mod body;
pub mod book;
pub mod chaintime;
pub mod consensus;
pub mod delegation;
pub mod errors;
pub mod fates;
pub mod judge_own;
pub mod known_index;
pub mod logs;
pub mod nodes;
pub mod phase;
pub mod proved;
pub mod runs;
pub mod tape_proofs;
pub mod said_own;
pub mod settle;
pub mod tasks;
