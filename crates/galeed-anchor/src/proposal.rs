use galeed::cryptox;
use galeed::hexform;
use galeed::json::{self, Value};

pub const VERSION: &str = "chelek.proposal/1";
pub const ZERO_VALUE: &str = "0";

const TYPE_CALL: &str = "Call(address to,uint256 value,bytes data)";
const TYPE_ISSUE: &str = "Issue(address holder,address payer,uint256 seats,uint256 amount)";
const TYPE_PROPOSAL_HEAD: &str = "Proposal(uint256 chain,uint256 window,Call[] calls,address token,uint256 share,Issue[] issue)";

pub mod key {
    pub const V: &str = "v";
    pub const CHAIN: &str = "chain";
    pub const CALLS: &str = "calls";
    pub const DOCUMENTS: &str = "documents";
    pub const TAGS: &str = "tags";
    pub const NOTE_MD: &str = "note_md";
    pub const TOKEN: &str = "token";
    pub const TO: &str = "to";
    pub const VALUE: &str = "value";
    pub const DATA: &str = "data";
    pub const SHA256: &str = "sha256";
    pub const KIND: &str = "kind";
    pub const NAME: &str = "name";
}

pub const KIND_ABI: &str = "abi";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PCall {
    pub to: [u8; 20],
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Original {
    pub kind: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Original {
    pub fn sha256(&self) -> [u8; 32] {
        cryptox::sha256(&self.bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub chain: u64,
    pub calls: Vec<PCall>,
    pub documents: Vec<([u8; 32], String, String)>,
    pub tags: Vec<String>,
    pub note_md: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unwritable(pub String);

pub fn assemble(chain: u64, calls: Vec<PCall>, originals: &[Original], tags: Vec<String>, note_md: String) -> (Proposal, Vec<Original>) {
    let mut kept: Vec<Original> = Vec::new();
    for o in originals {
        if !kept.iter().any(|k| k.sha256() == o.sha256()) {
            kept.push(o.clone());
        }
    }
    let documents = kept.iter().map(|o| (o.sha256(), o.kind.clone(), o.name.clone())).collect();
    (Proposal { chain, calls, documents, tags, note_md }, kept)
}

fn skeleton(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ('\u{20}'..='\u{7e}').contains(&c))
}

impl Proposal {
    pub fn value(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        Value::Obj(vec![
            (key::V.to_string(), s(VERSION)),
            (key::CHAIN.to_string(), Value::Int(self.chain)),
            (
                key::CALLS.to_string(),
                Value::Arr(self.calls.iter().map(|c| Value::Obj(vec![(key::TO.to_string(), s(&hexform::encode(&c.to))), (key::VALUE.to_string(), s(ZERO_VALUE)), (key::DATA.to_string(), s(&hexform::encode(&c.data)))])).collect()),
            ),
            (
                key::DOCUMENTS.to_string(),
                Value::Arr(self.documents.iter().map(|(h, k, n)| Value::Obj(vec![(key::SHA256.to_string(), s(&hexform::encode(h))), (key::KIND.to_string(), s(k)), (key::NAME.to_string(), s(n))])).collect()),
            ),
            (key::TAGS.to_string(), Value::Arr(self.tags.iter().map(|t| s(t)).collect())),
            (key::NOTE_MD.to_string(), s(&self.note_md)),
        ])
    }

    pub fn bytes(&self) -> Result<Vec<u8>, Unwritable> {
        for (_, k, n) in &self.documents {
            if !skeleton(k) || k.contains(' ') {
                return Err(Unwritable(format!("{}.{}", key::DOCUMENTS, key::KIND)));
            }
            if !skeleton(n) {
                return Err(Unwritable(format!("{}.{}", key::DOCUMENTS, key::NAME)));
            }
        }
        if self.tags.iter().any(|t| !skeleton(t)) {
            return Err(Unwritable(key::TAGS.to_string()));
        }
        json::canonical(&self.value()).map_err(|t| Unwritable(t.name().to_string()))
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Proposal> {
        let v = json::read_open(bytes)?;
        let Value::Obj(m) = &v else { return None };
        if m.len() != 6 || v.get(key::V).and_then(Value::as_str) != Some(VERSION) {
            return None;
        }
        let Some(Value::Int(chain)) = v.get(key::CHAIN) else { return None };
        let arr = |k: &str| match v.get(k) {
            Some(Value::Arr(a)) => Some(a.clone()),
            _ => None,
        };
        let hex = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).filter(|s| s.starts_with("0x")).map(hexform::decode_form);
        let calls = arr(key::CALLS)?.iter().map(|c| Some(PCall { to: hex(c, key::TO)?.try_into().ok()?, data: hex(c, key::DATA)? })).collect::<Option<Vec<_>>>()?;
        let documents = arr(key::DOCUMENTS)?
            .iter()
            .map(|d| Some((hex(d, key::SHA256)?.try_into().ok()?, d.get(key::KIND)?.as_str()?.to_string(), d.get(key::NAME)?.as_str()?.to_string())))
            .collect::<Option<Vec<_>>>()?;
        let tags = arr(key::TAGS)?.iter().map(|t| t.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?;
        let p = Proposal { chain: *chain, calls, documents, tags, note_md: v.get(key::NOTE_MD)?.as_str()?.to_string() };
        (p.bytes().ok()?.as_slice() == bytes).then_some(p)
    }

    pub fn digest(&self) -> [u8; 32] {
        digest_of(self.chain, &self.calls)
    }
}

pub fn proposal_hash(bytes: &[u8]) -> [u8; 32] {
    cryptox::sha256(bytes)
}

fn word_u64(n: u64) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&n.to_be_bytes());
    w
}

fn word_addr(a: &[u8; 20]) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[12..].copy_from_slice(a);
    w
}

fn digest_of(chain: u64, calls: &[PCall]) -> [u8; 32] {
    let th_call = cryptox::keccak256(TYPE_CALL.as_bytes());
    let mut hashed = Vec::new();
    for c in calls {
        let mut b = th_call.to_vec();
        b.extend_from_slice(&word_addr(&c.to));
        b.extend_from_slice(&[0u8; 32]);
        b.extend_from_slice(&cryptox::keccak256(&c.data));
        hashed.extend_from_slice(&cryptox::keccak256(&b));
    }
    let th = cryptox::keccak256(format!("{TYPE_PROPOSAL_HEAD}{TYPE_CALL}{TYPE_ISSUE}").as_bytes());
    let mut b = th.to_vec();
    b.extend_from_slice(&word_u64(chain));
    b.extend_from_slice(&[0u8; 32]);
    b.extend_from_slice(&cryptox::keccak256(&hashed));
    b.extend_from_slice(&[0u8; 32]);
    b.extend_from_slice(&[0u8; 32]);
    b.extend_from_slice(&cryptox::keccak256(&[]));
    cryptox::keccak256(&b)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readings {
    pub structural: bool,
    pub contribution: bool,
}

pub fn readings(bytes: &[u8]) -> Readings {
    let Some(v) = json::read_open(bytes) else { return Readings { structural: true, contribution: true } };
    let selectors: Vec<[u8; 4]> = crate::chelek::STRUCTURAL.iter().map(|s| crate::abi::selector(s)).collect();
    let calls = match v.get(key::CALLS) {
        Some(Value::Arr(a)) => a.as_slice(),
        _ => &[],
    };
    let structural = v.get("issue").is_some()
        || calls.iter().any(|c| c.get(key::DATA).and_then(Value::as_str).map(hexform::decode_form).is_some_and(|d| d.len() >= 4 && selectors.iter().any(|s| d[..4] == s[..])));
    Readings { structural, contribution: v.get(key::TOKEN).is_some() }
}


pub fn file_name(hash: &[u8; 32]) -> String {
    format!("{}.json", hexform::encode(hash).trim_start_matches("0x"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_are_canonical_and_read_back() {
        let p = Proposal {
            chain: 1,
            calls: vec![PCall { to: [7u8; 20], data: vec![0x89, 0xe4, 0x9d, 0x54, 1] }],
            documents: vec![([2u8; 32], KIND_ABI.into(), "book.abi.json".into())],
            tags: vec!["galeed".into(), "engage".into()],
            note_md: "承接名录:2 位成员。".into(),
        };
        let b = p.bytes().unwrap();
        assert!(b.starts_with(b"{\"calls\":[{\"data\":\"0x89e49d5401\""), "成员按字节序");
        assert!(b.ends_with(b"\"tags\":[\"galeed\",\"engage\"],\"v\":\"chelek.proposal/1\"}"));
        assert_eq!(readings(&b), Readings { structural: false, contribution: false });
        assert_eq!(Proposal::from_bytes(&b), Some(p.clone()), "读回即原物");
        assert_ne!(p.digest(), [0u8; 32]);
    }

    #[test]
    fn a_structural_selector_is_read_back_whatever_the_target() {
        let data = crate::abi::selector(crate::chelek::STRUCTURAL[1]).to_vec();
        let p = Proposal { chain: 1, calls: vec![PCall { to: [7u8; 20], data }], documents: vec![], tags: vec!["galeed".into()], note_md: String::new() };
        assert!(readings(&p.bytes().unwrap()).structural);
    }

    #[test]
    fn originals_are_kept_once_and_named_by_sha256() {
        let a = Original { kind: KIND_ABI.into(), name: "a.json".into(), bytes: b"[]".to_vec() };
        let (p, kept) = assemble(1, vec![], &[a.clone(), a.clone()], vec!["galeed".into()], String::new());
        assert_eq!((p.documents.len(), kept.len()), (1, 1));
        assert_eq!(file_name(&a.sha256()).len(), 64 + 5);
    }
}
