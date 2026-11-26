use galeed_roster::{DecodeError, Kind, Logs};

use crate::doc;
use crate::token::{Reject, Token};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Service(Vec<String>),
    None,
    Unread(Reject),
    Mismatch,
}

pub const SERVICE: &str = "SERVICE";
pub const SERVICE_NONE: &str = "SERVICE_NONE";
pub const SERVICE_UNREAD: &str = "SERVICE_UNREAD";
pub const SERVICE_MISMATCH: &str = "SERVICE_MISMATCH";

impl Reading {
    pub const fn name(&self) -> &'static str {
        match self {
            Reading::Service(_) => SERVICE,
            Reading::None => SERVICE_NONE,
            Reading::Unread(_) => SERVICE_UNREAD,
            Reading::Mismatch => SERVICE_MISMATCH,
        }
    }
}

fn step_token(e: DecodeError) -> Reject {
    match e {
        DecodeError::Hash => Reject::of(Token::Hash),
        DecodeError::Json => Reject::of(Token::Core(galeed::token::Token::Json)),
        _ => Reject::of(Token::Kind),
    }
}

pub fn service_of(v: &str, logs: &Logs) -> Reading {
    let Some(candidate) = logs.candidate_of(v, Kind::Verifier) else { return Reading::None };
    read_candidate(v, candidate)
}


fn read_candidate(v: &str, candidate: &galeed_roster::Publication) -> Reading {
    if let Err(e) = galeed_roster::kind_read(candidate) {
        return Reading::Unread(step_token(e));
    }
    match doc::serves_of(&candidate.document) {
        Err(r) => Reading::Unread(r),
        Ok((verifier, _)) if verifier != v => Reading::Mismatch,
        Ok((_, serves)) => Reading::Service(serves),
    }
}

pub fn serving(v: &str, s: &str, logs: &Logs) -> bool {
    matches!(service_of(v, logs), Reading::Service(list) if list.iter().any(|x| x == s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::literals;
    use galeed_roster::Publication;

    const V: &str = "0x00000000000000000000000000000000000000aa";
    const S1: &str = "0x00000000000000000000000000000000000000b1";
    const S2: &str = "0x00000000000000000000000000000000000000b2";

    fn logs(pubs: Vec<Publication>) -> Logs {
        Logs { publications: pubs, ..Logs::default() }
    }

    fn record(verifier: &str, serves: &[&str], kind: &str) -> Vec<u8> {
        let list = serves.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(",");
        format!(r#"{{"at":1,"kind":"{kind}","serves":[{list}],"verifier":"{verifier}"}}"#).into_bytes()
    }

    #[test]
    fn the_latest_record_of_this_kind_answers_and_a_roster_from_the_same_address_is_read_apart() {
        let older = Publication::of(V, 1, 0, &record(V, &[S1], literals::SERVICE));
        let newer = Publication::of(V, 2, 0, &record(V, &[S1, S2], literals::SERVICE));
        let roster = Publication::of(V, 3, 0, br#"{"kind":"galeed.roster/1"}"#);
        let l = logs(vec![roster, newer, older]);
        assert_eq!(service_of(V, &l), Reading::Service(vec![S1.into(), S2.into()]), "名册在后也挡不住服务记录:同址各读各的");
        assert!(serving(V, S2, &l) && !serving(V, V, &l));
        assert_eq!(service_of(S1, &l), Reading::None);
    }

    #[test]
    fn a_later_version_or_an_unreadable_latest_declines_the_whole_list() {
        let good = Publication::of(V, 1, 0, &record(V, &[S1], literals::SERVICE));
        let later = Publication::of(V, 2, 0, &record(V, &[], "galeed.verifier/2"));
        assert_eq!(service_of(V, &logs(vec![good.clone(), later])), Reading::Unread(Reject::of(Token::Kind)), "后代版本读成 E_KIND,不回退旧单");
        let mut bad_hash = Publication::of(V, 3, 0, &record(V, &[S1], literals::SERVICE));
        bad_hash.word = galeed::hexform::encode(&[0u8; 32]);
        assert_eq!(service_of(V, &logs(vec![good.clone(), bad_hash])), Reading::Unread(Reject::of(Token::Hash)), "读不出的发布挡所有 kind");
        let not_json = Publication::of(V, 3, 0, b"[");
        assert_eq!(service_of(V, &logs(vec![good.clone(), not_json])), Reading::Unread(Reject::of(Token::Core(galeed::token::Token::Json))));
        let dup = Publication::of(V, 4, 0, &record(V, &[S1, S1], literals::SERVICE));
        assert_eq!(service_of(V, &logs(vec![good, dup])), Reading::Unread(Reject::at(Token::ServiceDup, 1)));
    }

    #[test]
    fn a_record_naming_someone_else_is_a_mismatch_and_an_empty_list_serves_nobody() {
        assert_eq!(service_of(V, &logs(vec![Publication::of(V, 1, 0, &record(S1, &[S2], literals::SERVICE))])), Reading::Mismatch);
        let empty = logs(vec![Publication::of(V, 1, 0, &record(V, &[], literals::SERVICE))]);
        assert_eq!(service_of(V, &empty), Reading::Service(vec![]));
        assert!(!serving(V, S1, &empty));
    }
}
