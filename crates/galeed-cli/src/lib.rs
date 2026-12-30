#![forbid(unsafe_code)]

pub const V1: &str = "V1";

pub fn seam() {
    galeed::trace::mark(V1);
}

pub mod addressing;
pub mod app_own;
pub mod args;
pub mod basisgen;
pub mod bundle;
pub mod chain;
pub mod cmd;
pub mod codes;
pub mod codes_own;
pub mod desk;
pub mod desk_own;
pub mod deskport;
pub mod door_fast;
pub mod rows_own;
pub mod exit;
pub mod flagsays;
pub mod handoff;
pub mod handoff_own;
pub mod keysource;
pub mod landings;
pub mod ledger;
pub mod logs;
pub mod mcp;
pub mod mcptools;
pub mod named;
pub mod names;
pub mod net;
pub mod out;
pub mod outside;
pub mod papers;
pub mod seated;
pub mod service;
pub mod succession;
pub mod units;
pub mod v1;
pub mod v3;
pub mod v4;
pub mod v5;
pub mod v6;
pub mod v7;
pub mod vault_own;
pub mod sealed;
pub mod sealedsend;
pub mod secretfile;
pub mod verbs;
pub mod verbs_own;
pub mod zikaron;
