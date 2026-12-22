use crate::endpoints::Nodes;
use crate::errors::ChainError;
use crate::rpc::{Broke, Trouble};

const FATE: &str = "fate\u{1f}";
const ANSWERED: &str = "answered";
const FAILED: &str = "failed\u{1f}";

fn key(place: &str) -> String {
    format!("{FATE}{place}")
}

pub fn answered(place: &str) {
    crate::action::heard(&key(place), ANSWERED);
}

pub fn failed(place: &str, words: &str) {
    crate::action::heard(&key(place), &format!("{FAILED}{words}"));
}

pub fn failed_of(place: &str) -> Option<String> {
    crate::action::heard_from(&key(place)).and_then(|f| f.strip_prefix(FAILED).map(str::to_string))
}

pub fn seen(a: &crate::rpc::Asked<'_>) {
    use crate::rpc::Ended;
    let words = match &a.ended {
        Ended::Answered { .. } => return answered(a.place),
        Ended::Broke("other") if crate::endpoints::stopped() => return,
        Ended::Rejected(w) => (*w).to_string(),
        Ended::Deadline => "deadline".to_string(),
        Ended::Closed => "closed".to_string(),
        Ended::Status(code) => format!("status {code}"),
        Ended::Broke(kind) => (*kind).to_string(),
        Ended::Unserved => "unserved".to_string(),
        Ended::Contradiction => "contradiction".to_string(),
    };
    failed(a.place, &format!("{}: {words}", a.method))
}

pub fn heard(place: &str, method: &str, got: &Result<(), &Trouble>) {
    match got {
        Ok(()) => answered(place),
        Err(t) if crate::oneread::passes_over(method, t) => failed(place, &format!("{method}: {}", crate::errors::tail_of(&words_of(t)))),
        Err(_) => {}
    }
}

pub fn out(place: &str, t: &Trouble) {
    if failed_of(place).is_none() {
        match crate::consensus::wrong_chain_of(t) {
            Some(_) => failed(place, &words_of(t)),
            None => heard(place, crate::consensus::CHAIN_ID_METHOD, &Err(t)),
        }
    }
}

fn words_of(t: &Trouble) -> String {
    match t {
        Trouble::Node(w) | Trouble::NotServed(w) | Trouble::Contradiction(w) => w.clone(),
        Trouble::Transport(b) => b.evidence(),
    }
}

pub fn with_unread(nodes: &Nodes, names: &[String], mut unread: Vec<ChainError>) -> Vec<ChainError> {
    for n in names {
        if unread.iter().any(|e| e.endpoint == *n) {
            continue;
        }
        if let Some(words) = failed_of(&nodes.place(n)) {
            unread.push(ChainError::of(n, crate::judge::Missing::Trouble(Trouble::Transport(Broke::Said(words)))));
        }
    }
    unread
}
