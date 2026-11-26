use crate::doc::{self, Kind};
use crate::literals::{payload_cap, PAYLOAD_PREFIX};
use crate::token::{Reject, Token};

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const DOT: u8 = b'.';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    Plain(Token),
    Count(Token, u64),
    Inner(Token, Reject),
}

pub struct Decoded {
    pub pass: Vec<u8>,
    pub note: Vec<u8>,
}

fn b64_encode(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..c.len() + 1 {
            out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 0x3F) as usize]));
        }
    }
    out
}

fn b64_decode(seg: &[u8]) -> Option<Vec<u8>> {
    if seg.is_empty() || seg.len() % 4 == 1 {
        return None;
    }
    let mut bits: u32 = 0;
    let mut have = 0u32;
    let mut out = Vec::with_capacity(seg.len() / 4 * 3);
    for c in seg {
        let v = ALPHABET.iter().position(|a| a == c)? as u32;
        bits = (bits << 6) | v;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push(((bits >> have) & 0xFF) as u8);
        }
    }
    if have > 0 && bits & ((1 << have) - 1) != 0 {
        return None;
    }
    Some(out)
}

fn within_cap(len: usize) -> bool {
    len <= payload_cap()
}


pub fn encode(pass_bytes: &[u8], note_bytes: &[u8]) -> Result<String, Fail> {
    if let Err(t) = doc::check(Kind::Pass, pass_bytes) {
        return Err(Fail::Inner(Token::PayloadPass, t));
    }
    if let Err(t) = doc::check(Kind::Note, note_bytes) {
        return Err(Fail::Inner(Token::PayloadNote, t));
    }
    let text = format!("{PAYLOAD_PREFIX}{}{}{}", b64_encode(pass_bytes), char::from(DOT), b64_encode(note_bytes));
    if !within_cap(text.len()) {
        return Err(Fail::Plain(Token::PayloadCap));
    }
    Ok(text)
}

pub fn decode(t: &[u8]) -> Result<Decoded, Fail> {
    let rest = head(t)?;
    let segs: Vec<&[u8]> = rest.split(|c| *c == DOT).collect();
    if segs.len() != 2 {
        return Err(Fail::Count(Token::PayloadSegments, (segs.len() - 1) as u64));
    }
    let pass = segment(0, segs[0], Kind::Pass, Token::PayloadPass)?;
    let note = segment(1, segs[1], Kind::Note, Token::PayloadNote)?;
    Ok(Decoded { pass, note })
}


fn head(t: &[u8]) -> Result<&[u8], Fail> {
    let Some(rest) = t.strip_prefix(PAYLOAD_PREFIX.as_bytes()) else {
        return Err(Fail::Plain(Token::PayloadPrefix));
    };
    if !within_cap(t.len()) {
        return Err(Fail::Plain(Token::PayloadCap));
    }
    Ok(rest)
}

fn segment(k: u64, seg: &[u8], kind: Kind, outer: Token) -> Result<Vec<u8>, Fail> {
    let b = decode_segment(seg).ok_or(Fail::Count(Token::PayloadB64, k))?;
    match doc::check(kind, &b) {
        Ok(_) => Ok(b),
        Err(t) => Err(Fail::Inner(outer, t)),
    }
}

fn decode_segment(seg: &[u8]) -> Option<Vec<u8>> {
    b64_decode(seg)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_round_trips_and_refuses_the_non_canonical_tail() {
        for n in 1..8usize {
            let b: Vec<u8> = (0..n).map(|i| (i as u8).wrapping_mul(37)).collect();
            let t = b64_encode(&b);
            assert!(!t.contains('='), "无填充");
            assert_eq!(b64_decode(t.as_bytes()).as_deref(), Some(&b[..]), "n = {n}");
        }
        assert_eq!(b64_decode(b"A"), None);
        assert_eq!(b64_decode(b"AAAAA"), None);
        assert_eq!(b64_decode(b"AQ").as_deref(), Some(&[0x01u8][..]));
        assert_eq!(b64_decode(b"AR"), None);
        assert_eq!(b64_decode(b""), None);
        assert_eq!(b64_decode(b"AA+A"), None);
    }

    #[test]
    fn the_cap_is_the_version_forty_byte_mode_capacity() {
        assert_eq!(payload_cap(), 2953, "登记簿 data.payloadCap");
        assert!(within_cap(payload_cap()));
        assert!(!within_cap(payload_cap() + 1));
    }

    #[test]
    fn the_prefix_is_read_before_the_cap() {
        let long = vec![b'x'; payload_cap() + 1];
        assert_eq!(decode(&long).err(), Some(Fail::Plain(Token::PayloadPrefix)));
        let mut over = PAYLOAD_PREFIX.as_bytes().to_vec();
        over.resize(payload_cap() + 1, b'A');
        assert_eq!(decode(&over).err(), Some(Fail::Plain(Token::PayloadCap)));
    }
}
