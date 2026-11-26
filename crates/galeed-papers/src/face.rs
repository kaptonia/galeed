use crate::pair::Verdict;
use crate::payload::Fail;
use crate::token::{Reject, Token};
use galeed::hexform;
use galeed::json::Value;

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Obj(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn accepted(doc_id: &[u8; 32]) -> Value {
    obj(vec![("doc_id", s(&hexform::encode(doc_id))), ("ok", Value::Bool(true))])
}

pub fn rejected(r: &Reject) -> Value {
    let mut m = Vec::new();
    if let Some(i) = r.index {
        m.push(("index", Value::Int(i)));
    }
    m.push(("ok", Value::Bool(false)));
    m.push(("token", s(r.token.name())));
    obj(m)
}

pub fn verdict(v: &Verdict) -> Value {
    let mut m = Vec::new();
    if let Some(r) = v.carried() {
        if let Some(i) = r.index {
            m.push(("index", Value::Int(i)));
        }
        m.push(("token", s(r.token.name())));
    }
    m.push(("verdict", s(v.name())));
    obj(m)
}

pub fn payload(text: &str) -> Value {
    obj(vec![("payload", s(text))])
}

pub fn decoded(pass: &[u8], note: &[u8]) -> Value {
    obj(vec![("note", s(&hexform::encode(note))), ("ok", Value::Bool(true)), ("pass", s(&hexform::encode(pass)))])
}

pub fn failed(f: &Fail) -> Value {
    let mut m = Vec::new();
    let t = match f {
        Fail::Plain(t) => *t,
        Fail::Count(t, n) => {
            m.push((if matches!(t, Token::PayloadSegments) { "count" } else { "index" }, Value::Int(*n)));
            *t
        }
        Fail::Inner(t, r) => {
            m.push(("inner", s(r.token.name())));
            *t
        }
    };
    m.push(("ok", Value::Bool(false)));
    m.push(("token", s(t.name())));
    obj(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::json;

    #[test]
    fn every_face_is_written_in_canonical_member_order() {
        let sorted = |v: &Value| {
            let Value::Obj(m) = v else { panic!("答话是对象") };
            let k: Vec<&String> = m.iter().map(|(k, _)| k).collect();
            let mut want = k.clone();
            want.sort();
            k == want
        };
        let faces = [
            accepted(&[0u8; 32]),
            rejected(&Reject::of(Token::Doc)),
            rejected(&Reject::at(Token::RefusalPhoto, 2)),
            verdict(&Verdict::Paired),
            verdict(&Verdict::NoteInvalid(Reject::of(Token::Kind))),
            payload("galeed-pass:AA.AA"),
            decoded(b"p", b"n"),
            failed(&Fail::Plain(Token::PayloadCap)),
            failed(&Fail::Count(Token::PayloadSegments, 3)),
            failed(&Fail::Count(Token::PayloadB64, 1)),
            failed(&Fail::Inner(Token::PayloadNote, Reject::of(Token::NoteWindow))),
        ];
        for f in &faces {
            assert!(sorted(f), "{}", json::canonical_text(f));
        }
    }
}

pub fn service(r: &crate::service::Reading) -> Value {
    use crate::service::Reading;
    let mut m = Vec::new();
    match r {
        Reading::Service(list) => m.push(("serves", Value::Arr(list.iter().map(|a| s(a)).collect()))),
        Reading::Unread(rej) => {
            if let Some(i) = rej.index {
                m.push(("index", Value::Int(i)));
            }
            m.push(("token", s(rej.token.name())));
        }
        Reading::None | Reading::Mismatch => {}
    }
    m.push(("verdict", s(r.name())));
    obj(m)
}

pub fn serving(yes: bool) -> Value {
    obj(vec![("serving", Value::Bool(yes))])
}
