use std::collections::BTreeSet;

use galeed::json::{self, Value};
use galeed::{body, cryptox, hexform, sign};

use crate::literals;
use crate::token::{Reject, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Note,
    Pass,
    Report,
    Refusal,
    Service,
}

pub(crate) const K_KIND: &str = "kind";
pub(crate) const K_JUDGE: &str = "judge";
pub(crate) const K_CASE: &str = "case";
pub(crate) const K_VERIFIER: &str = "verifier";
pub(crate) const K_PROTOCOL: &str = "protocol";
pub(crate) const K_SCOPE_MD: &str = "scope_md";
pub(crate) const K_ISSUED: &str = "issued";
pub(crate) const K_DEADLINE: &str = "deadline";
pub(crate) const K_SIG: &str = "sig";
pub(crate) const K_NOTE_HASH: &str = "noteHash";
pub(crate) const K_PASS_HASH: &str = "passHash";
pub(crate) const K_WINDOW: &str = "window";
pub(crate) const K_FROM: &str = "from";
pub(crate) const K_TO: &str = "to";
pub(crate) const K_ORDER_REF: &str = "orderRef";
pub(crate) const K_MANIFEST: &str = "manifest";
pub(crate) const K_AT: &str = "at";
pub(crate) const K_NOTE_MD: &str = "note_md";
pub(crate) const K_PLACE_MD: &str = "place_md";
pub(crate) const K_PHOTOS: &str = "photos";
pub(crate) const K_SERVES: &str = "serves";

const NOTE_KEYS: [&str; 9] = [K_KIND, K_JUDGE, K_CASE, K_VERIFIER, K_PROTOCOL, K_SCOPE_MD, K_ISSUED, K_DEADLINE, K_SIG];
const PASS_KEYS: [&str; 6] = [K_KIND, K_VERIFIER, K_NOTE_HASH, K_WINDOW, K_ORDER_REF, K_SIG];
const REPORT_KEYS: [&str; 8] = [K_KIND, K_VERIFIER, K_NOTE_HASH, K_PROTOCOL, K_MANIFEST, K_AT, K_NOTE_MD, K_SIG];
const REFUSAL_KEYS: [&str; 9] = [K_KIND, K_VERIFIER, K_NOTE_HASH, K_PASS_HASH, K_AT, K_PLACE_MD, K_ORDER_REF, K_PHOTOS, K_SIG];
const SERVICE_KEYS: [&str; 4] = [K_KIND, K_VERIFIER, K_SERVES, K_AT];

impl Kind {
    pub const fn literal(self) -> &'static str {
        match self {
            Kind::Note => literals::NOTE,
            Kind::Pass => literals::PASS,
            Kind::Report => literals::REPORT,
            Kind::Refusal => literals::REFUSAL,
            Kind::Service => literals::SERVICE,
        }
    }
    const fn keys(self) -> &'static [&'static str] {
        match self {
            Kind::Note => &NOTE_KEYS,
            Kind::Pass => &PASS_KEYS,
            Kind::Report => &REPORT_KEYS,
            Kind::Refusal => &REFUSAL_KEYS,
            Kind::Service => &SERVICE_KEYS,
        }
    }
    const fn signer_key(self) -> &'static str {
        match self {
            Kind::Note => K_JUDGE,
            _ => K_VERIFIER,
        }
    }
}

pub fn doc_id(b: &[u8]) -> [u8; 32] {
    cryptox::sha256(b)
}

pub fn names(said: &str, of: &[u8; 32]) -> bool {
    said == hexform::encode(of)
}


fn canonical(b: &[u8]) -> Result<Value, Reject> {
    json::accept(b).map_err(Reject::from)
}

fn member_set(kind: Kind, members: &[(String, Value)]) -> Result<(), Reject> {
    let keys = kind.keys();
    if keys.iter().any(|k| !members.iter().any(|(m, _)| m == k)) {
        return Err(Reject::of(Token::DocMissing));
    }
    if members.iter().any(|(m, _)| !keys.iter().any(|k| k == m)) {
        return Err(Reject::of(Token::DocClosed));
    }
    Ok(())
}

fn kind_member(kind: Kind, v: &Value) -> Result<(), Reject> {
    match v.get(K_KIND).and_then(Value::as_str) {
        Some(s) if s == kind.literal() => Ok(()),
        _ => Err(Reject::of(Token::Kind)),
    }
}

fn row(v: &Value, key: &str, form: fn(&Value) -> bool, t: Token) -> Result<(), Reject> {
    match v.get(key) {
        Some(x) if form(x) => Ok(()),
        _ => Err(Reject::of(t)),
    }
}

fn is_str(v: &Value) -> bool {
    body::is_prose(v)
}

fn int_of(v: &Value, key: &str) -> Option<u64> {
    match v.get(key) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn window_form(v: &Value) -> bool {
    let Some(m) = v.as_obj() else { return false };
    m.len() == 2 && body::is_int(v.get(K_FROM).unwrap_or(&Value::Null)) && body::is_int(v.get(K_TO).unwrap_or(&Value::Null))
}

fn photos(v: &Value) -> Result<(), Reject> {
    let Some(Value::Arr(a)) = v.get(K_PHOTOS) else {
        return Err(Reject::of(Token::RefusalPhotos));
    };
    let mut seen: Vec<&str> = Vec::with_capacity(a.len());
    for (i, e) in a.iter().enumerate() {
        let Some(s) = e.as_str().filter(|s| hexform::is_hex32(s)) else {
            return Err(Reject::at(Token::RefusalPhoto, i as u64));
        };
        seen.push(s);
    }
    let mut met: BTreeSet<&str> = BTreeSet::new();
    if let Some(i) = (0..seen.len()).find(|i| !met.insert(seen[*i])) {
        return Err(Reject::at(Token::RefusalDupPhoto, i as u64));
    }
    if let Some(i) = (1..seen.len()).find(|i| seen[*i].as_bytes() < seen[*i - 1].as_bytes()) {
        return Err(Reject::at(Token::RefusalPhotoOrder, i as u64));
    }
    Ok(())
}


fn rows(kind: Kind, v: &Value) -> Result<(), Reject> {
    match kind {
        Kind::Note => {
            row(v, K_JUDGE, body::is_hex20, Token::NoteJudge)?;
            row(v, K_CASE, body::subject_ref, Token::NoteCase)?;
            row(v, K_VERIFIER, body::is_hex20, Token::NoteVerifier)?;
            row(v, K_PROTOCOL, body::is_hex32, Token::NoteProtocol)?;
            row(v, K_SCOPE_MD, is_str, Token::NoteScope)?;
            row(v, K_ISSUED, body::is_int, Token::NoteIssued)?;
            row(v, K_DEADLINE, body::is_int, Token::NoteDeadline)?;
            match (int_of(v, K_ISSUED), int_of(v, K_DEADLINE)) {
                (Some(i), Some(d)) if i <= d => Ok(()),
                _ => Err(Reject::of(Token::NoteWindow)),
            }
        }
        Kind::Pass => {
            row(v, K_VERIFIER, body::is_hex20, Token::PassVerifier)?;
            row(v, K_NOTE_HASH, body::is_hex32, Token::PassNote)?;
            row(v, K_WINDOW, window_form, Token::PassWindow)?;
            let w = v.get(K_WINDOW).unwrap_or(&Value::Null);
            match (int_of(w, K_FROM), int_of(w, K_TO)) {
                (Some(f), Some(t)) if f <= t => Ok(()),
                _ => Err(Reject::of(Token::PassWindowOrder)),
            }?;
            row(v, K_ORDER_REF, is_str, Token::PassOrder)
        }
        Kind::Report => {
            row(v, K_VERIFIER, body::is_hex20, Token::ReportVerifier)?;
            row(v, K_NOTE_HASH, body::is_hex32, Token::ReportNote)?;
            row(v, K_PROTOCOL, body::is_hex32, Token::ReportProtocol)?;
            row(v, K_MANIFEST, body::is_hex32, Token::ReportManifest)?;
            row(v, K_AT, body::is_int, Token::ReportAt)?;
            row(v, K_NOTE_MD, is_str, Token::ReportText)
        }
        Kind::Refusal => {
            row(v, K_VERIFIER, body::is_hex20, Token::RefusalVerifier)?;
            row(v, K_NOTE_HASH, body::is_hex32, Token::RefusalNote)?;
            row(v, K_PASS_HASH, body::is_hex32, Token::RefusalPass)?;
            row(v, K_AT, body::is_int, Token::RefusalAt)?;
            row(v, K_PLACE_MD, is_str, Token::RefusalPlace)?;
            row(v, K_ORDER_REF, is_str, Token::RefusalOrder)?;
            photos(v)
        }
        Kind::Service => {
            row(v, K_VERIFIER, body::is_hex20, Token::ServiceVerifier)?;
            serves(v)?;
            row(v, K_AT, body::is_int, Token::ServiceAt)
        }
    }
}

fn serves(v: &Value) -> Result<(), Reject> {
    let Some(Value::Arr(a)) = v.get(K_SERVES) else {
        return Err(Reject::of(Token::ServiceServes));
    };
    let mut seen: Vec<&str> = Vec::with_capacity(a.len());
    for (i, e) in a.iter().enumerate() {
        let Some(s) = e.as_str().filter(|s| hexform::is_hex20(s)) else {
            return Err(Reject::at(Token::ServiceAddress, i as u64));
        };
        seen.push(s);
    }
    let mut met: BTreeSet<&str> = BTreeSet::new();
    if let Some(i) = (0..seen.len()).find(|i| !met.insert(seen[*i])) {
        return Err(Reject::at(Token::ServiceDup, i as u64));
    }
    if let Some(i) = (1..seen.len()).find(|i| seen[*i].as_bytes() < seen[*i - 1].as_bytes()) {
        return Err(Reject::at(Token::ServiceOrder, i as u64));
    }
    Ok(())
}

pub fn serves_of(b: &[u8]) -> Result<(String, Vec<String>), Reject> {
    let (v, _) = accept(Kind::Service, b)?;
    let list = match v.get(K_SERVES) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    Ok((v.get(K_VERIFIER).and_then(Value::as_str).unwrap_or_default().to_string(), list))
}

fn signature(kind: Kind, members: &[(String, Value)], signer: &str, sig_hex: &str) -> Result<(), Reject> {
    let addr = recover(kind, members, sig_hex)?;
    if hexform::encode(&addr) != signer {
        return Err(Reject::of(Token::Core(galeed::token::Token::SigSigner)));
    }
    Ok(())
}


fn recover(kind: Kind, members: &[(String, Value)], sig_hex: &str) -> Result<[u8; 20], Reject> {
    use galeed::token::Token as Core;
    let raw = hexform::decode_form(sig_hex);
    let mut r = [0u8; 32];
    let mut s = [0u8; 32];
    r.copy_from_slice(&raw[..32]);
    s.copy_from_slice(&raw[32..64]);
    let v = raw[64];
    if v != 27 && v != 28 {
        return Err(Reject::of(Token::Core(Core::SigV)));
    }
    if !cryptox::in_range(&r) || !cryptox::in_range(&s) {
        return Err(Reject::of(Token::Core(Core::SigRange)));
    }
    if !cryptox::is_low_s(&s) {
        return Err(Reject::of(Token::Core(Core::SigHighS)));
    }
    let presig = cryptox::sha256(&sign::b6_of(members).map_err(|t| Reject::of(Token::Core(t)))?);
    let d = sign::digest(&sign::message(kind.literal().as_bytes(), &presig));
    cryptox::recover_address(&d, &r, &s, v - 27).ok_or(Reject::of(Token::Core(Core::SigRecover)))
}

pub fn accept(kind: Kind, b: &[u8]) -> Result<(Value, [u8; 32]), Reject> {
    let v = canonical(b)?;
    let members = v.as_obj().ok_or(Reject::of(Token::Doc))?;
    member_set(kind, members)?;
    kind_member(kind, &v)?;
    let id = tail(kind, b, &v, members)?;
    Ok((v, id))
}


fn tail(kind: Kind, b: &[u8], v: &Value, members: &[(String, Value)]) -> Result<[u8; 32], Reject> {
    rows(kind, v)?;
    if kind == Kind::Service {
        return Ok(doc_id(b));
    }
    let sig = v.get(K_SIG).and_then(Value::as_str).filter(|s| hexform::is_hex65(s));
    let Some(sig) = sig else {
        return Err(Reject::of(Token::Core(galeed::token::Token::SigForm)));
    };
    let signer = v.get(kind.signer_key()).and_then(Value::as_str).unwrap_or_default();
    signature(kind, members, signer, sig)?;
    Ok(doc_id(b))
}

pub fn check(kind: Kind, b: &[u8]) -> Result<[u8; 32], Reject> {
    accept(kind, b).map(|(_, id)| id)
}

pub fn pass_terms(b: &[u8]) -> Option<(u64, u64, String)> {
    let (v, _) = accept(Kind::Pass, b).ok()?;
    let w = v.get(K_WINDOW)?;
    let at = |k: &str| match w.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    Some((at(K_FROM)?, at(K_TO)?, v.get(K_ORDER_REF).and_then(Value::as_str).unwrap_or_default().to_string()))
}

pub fn refusal_place(b: &[u8]) -> Option<String> {
    let (v, _) = accept(Kind::Refusal, b).ok()?;
    v.get(K_PLACE_MD).and_then(Value::as_str).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> cryptox::Privkey {
        let mut b = [0u8; 32];
        b[31] = n;
        cryptox::Privkey::from_bytes(&b).expect("标量在 [1, n − 1]")
    }

    fn signed(kind: Kind, mut members: Vec<(String, Value)>, k: &cryptox::Privkey) -> Vec<u8> {
        members.push((K_SIG.to_string(), Value::Str(hexform::encode(&[0u8; 65]))));
        members.sort_by(|a, b| a.0.cmp(&b.0));
        let seat = sign::seat_of_domain(kind.literal()).expect("四域各登记在一席");
        let s = sign::sign_as(k, &sign::b6_of(&members).unwrap(), &seat, kind.literal()).expect("四域已登记");
        for m in members.iter_mut() {
            if m.0 == K_SIG {
                m.1 = Value::Str(hexform::encode(&s.sig));
            }
        }
        json::canonical(&Value::Obj(members)).unwrap()
    }

    fn s(x: &str) -> Value {
        Value::Str(x.to_string())
    }

    fn note_members(judge: &str) -> Vec<(String, Value)> {
        let h32 = hexform::encode(&[0x11u8; 32]);
        vec![
            (K_KIND.into(), s(Kind::Note.literal())),
            (K_JUDGE.into(), s(judge)),
            (K_CASE.into(), Value::Obj(vec![("kind".into(), s("hash")), ("sha256".into(), s(&h32))])),
            (K_VERIFIER.into(), s(&hexform::encode(&[0x22u8; 20]))),
            (K_PROTOCOL.into(), s(&h32)),
            (K_SCOPE_MD.into(), s("")),
            (K_ISSUED.into(), Value::Int(1)),
            (K_DEADLINE.into(), Value::Int(2)),
        ]
    }

    #[test]
    fn a_note_signed_by_its_judge_passes_and_a_stranger_does_not() {
        let a = key(1);
        let b = key(2);
        let ja = hexform::encode(&a.address());
        let good = signed(Kind::Note, note_members(&ja), &a);
        assert!(check(Kind::Note, &good).is_ok());
        let bad = signed(Kind::Note, note_members(&ja), &b);
        assert_eq!(check(Kind::Note, &bad), Err(Reject::of(Token::Core(galeed::token::Token::SigSigner))));
    }

    #[test]
    fn a_pass_offered_as_a_note_is_missing_members_before_kind_is_read() {
        let a = key(1);
        let h32 = hexform::encode(&[0x11u8; 32]);
        let pass = signed(
            Kind::Pass,
            vec![
                (K_KIND.into(), s(Kind::Pass.literal())),
                (K_VERIFIER.into(), s(&hexform::encode(&a.address()))),
                (K_NOTE_HASH.into(), s(&h32)),
                (K_WINDOW.into(), Value::Obj(vec![(K_FROM.into(), Value::Int(1)), (K_TO.into(), Value::Int(2))])),
                (K_ORDER_REF.into(), s("")),
            ],
            &a,
        );
        assert!(check(Kind::Pass, &pass).is_ok());
        assert_eq!(check(Kind::Note, &pass), Err(Reject::of(Token::DocMissing)));
    }

    #[test]
    fn photos_carry_the_index_of_the_first_offender() {
        let good = hexform::encode(&[0x01u8; 32]);
        let big = hexform::encode(&[0x02u8; 32]);
        let arr = |v: Vec<&str>| Value::Arr(v.into_iter().map(s).collect());
        let wrap = |a: Value| Value::Obj(vec![(K_PHOTOS.into(), a)]);
        assert_eq!(photos(&wrap(arr(vec![&good, &big]))), Ok(()));
        assert_eq!(photos(&wrap(arr(vec![&good, "0x00"]))), Err(Reject::at(Token::RefusalPhoto, 1)));
        assert_eq!(photos(&wrap(arr(vec![&good, &good]))), Err(Reject::at(Token::RefusalDupPhoto, 1)));
        assert_eq!(photos(&wrap(arr(vec![&big, &good]))), Err(Reject::at(Token::RefusalPhotoOrder, 1)));
        assert_eq!(photos(&wrap(Value::Null)), Err(Reject::of(Token::RefusalPhotos)));
    }

    #[test]
    fn window_is_exactly_two_ints() {
        let w = |m: Vec<(String, Value)>| window_form(&Value::Obj(m));
        assert!(w(vec![(K_FROM.into(), Value::Int(1)), (K_TO.into(), Value::Int(1))]));
        assert!(!w(vec![(K_FROM.into(), Value::Int(1))]));
        assert!(!w(vec![(K_FROM.into(), Value::Int(1)), (K_TO.into(), Value::Int(1)), ("x".into(), Value::Int(1))]));
        assert!(!w(vec![(K_FROM.into(), s("1")), (K_TO.into(), Value::Int(1))]));
    }
}
