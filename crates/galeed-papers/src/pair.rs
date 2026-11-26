use crate::current::{Against, Current};
use crate::doc::{self, Kind};
use crate::token::Reject;
use galeed::json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Paired,
    RefusalPaired,
    NoteInvalid(Reject),
    PassInvalid(Reject),
    ReportInvalid(Reject),
    RefusalInvalid(Reject),
    ReportNoteMismatch,
    ReportVerifierUnresolved,
    ReportVerifierMismatch,
    ReportProtocolMismatch,
    RefusalNoteMismatch,
    RefusalPassMismatch,
    RefusalVerifierUnresolved,
    RefusalVerifierMismatch,
}

impl Verdict {
    pub const fn name(&self) -> &'static str {
        match self {
            Verdict::Paired => "PAIRED",
            Verdict::RefusalPaired => "REFUSAL_PAIRED",
            Verdict::NoteInvalid(_) => "NOTE_INVALID",
            Verdict::PassInvalid(_) => "PASS_INVALID",
            Verdict::ReportInvalid(_) => "REPORT_INVALID",
            Verdict::RefusalInvalid(_) => "REFUSAL_INVALID",
            Verdict::ReportNoteMismatch => "REPORT_NOTE_MISMATCH",
            Verdict::ReportVerifierUnresolved => "REPORT_VERIFIER_UNRESOLVED",
            Verdict::ReportVerifierMismatch => "REPORT_VERIFIER_MISMATCH",
            Verdict::ReportProtocolMismatch => "REPORT_PROTOCOL_MISMATCH",
            Verdict::RefusalNoteMismatch => "REFUSAL_NOTE_MISMATCH",
            Verdict::RefusalPassMismatch => "REFUSAL_PASS_MISMATCH",
            Verdict::RefusalVerifierUnresolved => "REFUSAL_VERIFIER_UNRESOLVED",
            Verdict::RefusalVerifierMismatch => "REFUSAL_VERIFIER_MISMATCH",
        }
    }
    pub const fn carried(&self) -> Option<Reject> {
        match self {
            Verdict::NoteInvalid(r) | Verdict::PassInvalid(r) | Verdict::ReportInvalid(r) | Verdict::RefusalInvalid(r) => Some(*r),
            _ => None,
        }
    }
}

fn member<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn pair(note_bytes: &[u8], report_bytes: &[u8], current: &Current) -> Verdict {
    let n = match doc::accept(Kind::Note, note_bytes) {
        Ok((v, id)) => (v, id),
        Err(t) => return Verdict::NoteInvalid(t),
    };
    let r = match doc::accept(Kind::Report, report_bytes) {
        Ok((v, _)) => v,
        Err(t) => return Verdict::ReportInvalid(t),
    };
    compare_report(&n.0, &n.1, &r, current)
}


fn compare_report(n: &Value, note_id: &[u8; 32], r: &Value, current: &Current) -> Verdict {
    if !doc::names(member(r, doc::K_NOTE_HASH), note_id) {
        return Verdict::ReportNoteMismatch;
    }
    match crate::current::against(member(r, doc::K_VERIFIER), current) {
        Against::Unresolved => return Verdict::ReportVerifierUnresolved,
        Against::Mismatch => return Verdict::ReportVerifierMismatch,
        Against::Holds => {}
    }
    if member(r, doc::K_PROTOCOL) != member(n, doc::K_PROTOCOL) {
        return Verdict::ReportProtocolMismatch;
    }
    Verdict::Paired
}

pub fn pair_refusal(note_bytes: &[u8], pass_bytes: &[u8], refusal_bytes: &[u8], current: &Current) -> Verdict {
    let n = match doc::accept(Kind::Note, note_bytes) {
        Ok(x) => x,
        Err(t) => return Verdict::NoteInvalid(t),
    };
    let p = match doc::accept(Kind::Pass, pass_bytes) {
        Ok((_, id)) => id,
        Err(t) => return Verdict::PassInvalid(t),
    };
    let f = match doc::accept(Kind::Refusal, refusal_bytes) {
        Ok((v, _)) => v,
        Err(t) => return Verdict::RefusalInvalid(t),
    };
    compare_refusal(&n.1, &p, &f, current)
}


pub fn refusal_moment(note_bytes: &[u8], pass_bytes: &[u8], refusal_bytes: &[u8], current: &Current) -> Result<u64, Verdict> {
    match pair_refusal(note_bytes, pass_bytes, refusal_bytes, current) {
        Verdict::RefusalPaired => match doc::accept(Kind::Refusal, refusal_bytes) {
            Ok((v, _)) => match v.get(doc::K_AT) {
                Some(Value::Int(at)) => Ok(*at),
                _ => Err(Verdict::RefusalInvalid(crate::token::Reject::of(crate::token::Token::RefusalAt))),
            },
            Err(t) => Err(Verdict::RefusalInvalid(t)),
        },
        other => Err(other),
    }
}


fn compare_refusal(note_id: &[u8; 32], pass_id: &[u8; 32], f: &Value, current: &Current) -> Verdict {
    if !doc::names(member(f, doc::K_NOTE_HASH), note_id) {
        return Verdict::RefusalNoteMismatch;
    }
    if !doc::names(member(f, doc::K_PASS_HASH), pass_id) {
        return Verdict::RefusalPassMismatch;
    }
    match crate::current::against(member(f, doc::K_VERIFIER), current) {
        Against::Unresolved => Verdict::RefusalVerifierUnresolved,
        Against::Mismatch => Verdict::RefusalVerifierMismatch,
        Against::Holds => Verdict::RefusalPaired,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::*;
    use crate::testkit::{addr, key};
    use galeed::hexform;

    fn s(x: &str) -> Value {
        Value::Str(x.to_string())
    }

    fn signed(kind: Kind, mut members: Vec<(String, Value)>, k: &galeed::cryptox::Privkey) -> Vec<u8> {
        members.push((K_SIG.to_string(), s(&hexform::encode(&[0u8; 65]))));
        members.sort_by(|a, b| a.0.cmp(&b.0));
        let seat = galeed::sign::seat_of_domain(kind.literal()).unwrap();
        let sig = galeed::sign::sign_as(k, &galeed::sign::b6_of(&members).unwrap(), &seat, kind.literal()).unwrap();
        for m in members.iter_mut() {
            if m.0 == K_SIG {
                m.1 = s(&hexform::encode(&sig.sig));
            }
        }
        galeed::json::canonical(&Value::Obj(members)).unwrap()
    }

    #[test]
    fn a_refusal_is_read_at_its_own_moment_and_only_when_it_pairs() {
        let (judge, verifier) = (key(1), key(2));
        let h32 = hexform::encode(&[0x11u8; 32]);
        let note = signed(
            Kind::Note,
            vec![
                (K_KIND.into(), s(Kind::Note.literal())),
                (K_JUDGE.into(), s(&addr(&judge))),
                (K_CASE.into(), Value::Obj(vec![("kind".into(), s("hash")), ("sha256".into(), s(&h32))])),
                (K_VERIFIER.into(), s(&addr(&verifier))),
                (K_PROTOCOL.into(), s(&h32)),
                (K_SCOPE_MD.into(), s("")),
                (K_ISSUED.into(), Value::Int(1)),
                (K_DEADLINE.into(), Value::Int(2000)),
            ],
            &judge,
        );
        let pass = signed(
            Kind::Pass,
            vec![
                (K_KIND.into(), s(Kind::Pass.literal())),
                (K_VERIFIER.into(), s(&addr(&verifier))),
                (K_NOTE_HASH.into(), s(&hexform::encode(&doc_id(&note)))),
                (K_WINDOW.into(), Value::Obj(vec![(K_FROM.into(), Value::Int(1000)), (K_TO.into(), Value::Int(1500))])),
                (K_ORDER_REF.into(), s("")),
            ],
            &verifier,
        );
        let refusal = |at: Value, note_hash: &str, signer: &galeed::cryptox::Privkey| {
            signed(
                Kind::Refusal,
                vec![
                    (K_KIND.into(), s(Kind::Refusal.literal())),
                    (K_VERIFIER.into(), s(&addr(&verifier))),
                    (K_NOTE_HASH.into(), s(note_hash)),
                    (K_PASS_HASH.into(), s(&hexform::encode(&doc_id(&pass)))),
                    (K_AT.into(), at),
                    (K_PLACE_MD.into(), s("门口")),
                    (K_ORDER_REF.into(), s("")),
                    (K_PHOTOS.into(), Value::Arr(vec![])),
                ],
                signer,
            )
        };
        let note_id = hexform::encode(&doc_id(&note));
        let cur = Current::Key(addr(&verifier));
        assert_eq!(refusal_moment(&note, &pass, &refusal(Value::Int(1234), &note_id, &verifier), &cur), Ok(1234), "时刻只取记录自己的 at");
        assert_eq!(refusal_moment(&note, &pass, &refusal(Value::Int(1234), &h32, &verifier), &cur), Err(Verdict::RefusalNoteMismatch), "不配对即无时刻");
        assert!(matches!(refusal_moment(&note, &pass, &refusal(Value::Int(1234), &note_id, &judge), &cur), Err(Verdict::RefusalInvalid(_))), "别人签的记录读不出时刻");
        assert!(matches!(refusal_moment(&note, &pass, &refusal(s("1234"), &note_id, &verifier), &cur), Err(Verdict::RefusalInvalid(_))), "at 不是整数即拒,不回落链钟");
        assert_eq!(refusal_moment(&note, &pass, &refusal(Value::Int(1234), &note_id, &verifier), &Current::Key(addr(&judge))), Err(Verdict::RefusalVerifierMismatch));
        assert_eq!(refusal_moment(&note, &pass, &refusal(Value::Int(1234), &note_id, &verifier), &Current::Unresolved), Err(Verdict::RefusalVerifierUnresolved));
    }
}
