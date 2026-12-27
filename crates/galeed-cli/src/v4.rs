use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::ledger;
use crate::logs;
use crate::keysource;
use crate::names as n;
use crate::seated;
use crate::net::Net;
use crate::succession;
use galeed::audit;
use galeed::cryptox::{self, Privkey};
use galeed::envelope;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_anchor::{abi as rabi, codehash, tx};
use galeed_chain::chaintime::hex_quantity;
use galeed_chain::endpoints::Endpoints;
use galeed_roster as ro;


use galeed_venue::{deployment, read, write};
use std::ffi::OsString;

mod build;
pub use build::*;
mod diff;
pub use diff::*;
mod fetch;
pub use fetch::*;
mod route;
pub use route::*;
mod publish;
pub use publish::*;
mod panel;
pub use panel::*;
mod pool;
pub use pool::*;
mod engage;
pub use engage::*;
mod bench;
pub use bench::*;
mod book;
pub use book::*;
mod dues;
pub use dues::*;
pub mod payout;
pub mod company;
pub mod router;
pub(crate) use company::proposal_status;






const NET: [&str; 3] = [n::O_CHAIN, n::O_REPLAY, n::O_RECORD];

pub(crate) const ROUTER_DEPLOY: Spec = Spec { single: &[n::O_DATA, n::O_RULES, n::O_KEY, n::O_VAULT, n::O_AS, n::O_CHAIN, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const BUILD: Spec = Spec { single: &[n::O_DOC, n::O_BASE, n::O_GUILD, n::O_CHAIN, n::O_OUT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const COVENANT_PUBLISH: Spec = Spec { single: &[n::O_DATA, n::O_AS, n::O_KEY, n::O_VERSION, n::O_TEXT, n::O_QUOTES, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD, n::O_VAULT], multi: &[n::O_VENUE, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const GUILD_CARD_PUBLISH: Spec = Spec { single: &[n::O_DATA, n::O_AS, n::O_KEY, n::O_NAME, n::O_HOME_PAGE, n::O_NOTE_MD, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD, n::O_VAULT], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const DIFF: Spec = Spec { single: &[n::O_BUILD, n::O_LOGS, n::O_CHAIN, n::O_GUILD, n::O_RECEIPT_OUT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const FETCH: Spec = Spec { single: &[n::O_START_BLOCK, n::O_REGISTRY, n::O_FROM_BLOCK, n::O_OUT, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_WHO, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const VERIFY: Spec = Spec { single: &[n::O_LOGS, n::O_GUILD, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const PROPOSAL_STATUS: Spec = Spec { single: &[n::O_START_BLOCK, n::O_COMPANY, n::O_FILE, n::O_NOW, n::O_FROM_BLOCK_COMPANY, n::O_ID, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const BENCH_REPORT: Spec = Spec { single: &[n::O_START_BLOCK, n::O_LOGS, n::O_GUILD, n::O_REGISTRY, n::O_NOW, n::O_ENGAGEMENTS, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };

fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn int_at(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

fn arr_at<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn strs(v: &[String]) -> Value {
    Value::Arr(v.iter().map(|x| cmd::s(x)).collect())
}

fn volume(n_: Option<u64>) -> Value {
    cmd::non_normative(n_)
}

