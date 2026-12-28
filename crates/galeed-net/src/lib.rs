#![forbid(unsafe_code)]

use std::io::Write;
use std::time::Duration;

mod own;

pub use own::{check_chain, check_chain_with_roots};
pub use zikaron_net::*;

pub const USER_AGENT: &str = "GALEED";

pub mod env {
    pub const TIMEOUT_SECS: &str = "GALEED_DESK_TIMEOUT_SECS";
    pub const TIMEOUT_MS: &str = "GALEED_DESK_TIMEOUT_MS";
    pub const MAX_ANSWER_BYTES: &str = "GALEED_DESK_MAX_ANSWER_BYTES";
}

pub const LOOPBACK_ONLY_NAME: &str = "GALEED_LOOPBACK_ONLY";

const HOST: Host = Host { user_agent: USER_AGENT, timeout_secs: env::TIMEOUT_SECS, timeout_ms: env::TIMEOUT_MS, max_answer_bytes: env::MAX_ANSWER_BYTES };

pub fn here() {
    static HERE: std::sync::Once = std::sync::Once::new();
    HERE.call_once(|| {
        let set = |var: &str| std::env::var_os(var).is_some_and(|v| !v.is_empty());
        assert!(!set(LOOPBACK_ONLY_NAME) || set(LOOPBACK_ONLY_VAR), "{LOOPBACK_ONLY_NAME} is set without {LOOPBACK_ONLY_VAR}: the transport reads the second, and nothing would hold this process to loopback");
        assert!(zikaron_net::host_is(HOST), "the transport was given another product's name before this one's");
    });
}

pub fn limits() -> Limits {
    here();
    Limits::from_env()
}

pub fn follow_the_system() {
    here();
    zikaron_net::follow_the_system();
}

pub fn follow_the_terminal() {
    here();
    zikaron_net::follow_the_terminal();
}

pub fn read_system_with(read: fn() -> Option<SystemProxies>) {
    here();
    zikaron_net::read_system_with(read);
}

pub fn way_for(t: &Target, wait: Duration) -> Reading {
    here();
    zikaron_net::way_for(t, wait)
}

pub fn way_shown(t: &Target) -> Reading {
    here();
    zikaron_net::way_shown(t)
}

pub fn way_shown_under(t: &Target, choice: &Choice) -> Reading {
    here();
    zikaron_net::way_shown_under(t, choice)
}

pub fn exchange(t: &Target, request: &[u8], limits: &Limits) -> Result<Vec<u8>, Fail> {
    here();
    zikaron_net::exchange(t, request, limits)
}

pub fn exchange_sent(t: &Target, head: &[u8], body: &[u8], limits: &Limits, sent: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, Fail> {
    here();
    zikaron_net::exchange_sent(t, head, body, limits, sent)
}

pub fn line(t: &Target, limits: &Limits) -> Result<Line, Fail> {
    here();
    zikaron_net::line(t, limits)
}

pub fn post_json(t: &Target, body: &[u8], limits: &Limits, how: Ask) -> Result<Answer, Fail> {
    here();
    zikaron_net::post_json(t, body, limits, how)
}

pub fn post(t: &Target, content_type: &str, body: &[u8], limits: &Limits, how: Ask) -> Result<Answer, Fail> {
    here();
    zikaron_net::post(t, content_type, body, limits, how)
}

pub fn get(t: &Target, limits: &Limits) -> Result<Answer, Fail> {
    here();
    zikaron_net::get(t, limits)
}

pub fn pull(url: &str, p: &Pull, out: &mut dyn Write, seen: &mut dyn FnMut(u64, Option<u64>)) -> Result<Pulled, Fail> {
    here();
    zikaron_net::pull(url, p, out, seen)
}

pub fn pull_headed(url: &str, p: &Pull, headers: &[(&str, &str)], out: &mut dyn Write, seen: &mut dyn FnMut(u64, Option<u64>)) -> Result<Pulled, Fail> {
    here();
    zikaron_net::pull_headed(url, p, headers, out, seen)
}
