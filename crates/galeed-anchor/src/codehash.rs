use galeed::cryptox;
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::consensus::at_head;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

pub const CODE_METHOD: &str = "eth_getCode";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeCheck {
    Match { code_hash: [u8; 32] },
    Differs { want: [u8; 32], got: [u8; 32] },
    NoCode,
    Unavailable { reading: String, who: Vec<(String, String)> },
}

impl CodeCheck {
    pub fn ok(&self) -> bool {
        matches!(self, CodeCheck::Match { .. })
    }

    pub fn kind(&self) -> &'static str {
        match self {
            CodeCheck::Match { .. } => "match",
            CodeCheck::Differs { .. } => "differs",
            CodeCheck::NoCode => "no-code",
            CodeCheck::Unavailable { .. } => "unavailable",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("codeHash".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            CodeCheck::Match { code_hash } => m.push(("got".to_string(), Value::Str(hexform::encode(code_hash)))),
            CodeCheck::Differs { want, got } => {
                m.push(("want".to_string(), Value::Str(hexform::encode(want))));
                m.push(("got".to_string(), Value::Str(hexform::encode(got))));
            }
            CodeCheck::NoCode => {}
            CodeCheck::Unavailable { reading, who } => {
                m.push(("reading".to_string(), Value::Str(reading.clone())));
                if !who.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(who)));
                }
            }
        }
        Value::Obj(m)
    }
}

pub fn verify(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &[u8; 20], want: &[u8; 32]) -> CodeCheck {
    galeed::marks::mark(galeed::marks::Feature::A2);
    let reading = at_head(rpc, eps, chain_id, CODE_METHOD, vec![Value::Str(hexform::encode(address))]);
    let Some(code) = reading.agreed_value().and_then(Value::as_str).and_then(hex_bytes) else {
        return CodeCheck::Unavailable { reading: reading.kind().to_string(), who: reading.who_said() };
    };
    if code.is_empty() {
        return CodeCheck::NoCode;
    }
    let got = cryptox::keccak256(&code);
    if got == *want { CodeCheck::Match { code_hash: got } } else { CodeCheck::Differs { want: *want, got } }
}


pub fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    let d = s.strip_prefix("0x")?;
    if d.is_empty() {
        return Some(Vec::new());
    }
    hexform::decode_digits(d.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_chain::endpoints::Nodes;

    const ADDR: &str = "0xabababababababababababababababababababab";

    fn setup(names: &[&str], code: &str) -> (Nodes, Endpoints) {
        let ex = |head: &str| {
            vec![
                ("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str(head.into()))),
                (CODE_METHOD, Value::Arr(vec![Value::Str(ADDR.into()), Value::Str("0x10".into())]), Ok(Value::Str(code.into()))),
            ]
        };
        let per: Vec<(&str, Vec<(&str, Value, Result<Value, Value>)>)> = names.iter().enumerate().map(|(i, n)| (*n, ex(if i == 0 { "0x10" } else { "0x11" }))).collect();
        let list = names.iter().map(|n| format!(r#""{n}""#)).collect::<Vec<_>>().join(",");
        (Nodes::answering("codehash", &per), Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{list}]}}]}}"#).as_bytes()).unwrap())
    }

    #[test]
    fn the_chain_wins_and_the_three_states_are_apart() {
        let code = [0x60u8, 0x80, 0x60, 0x40];
        let want = cryptox::keccak256(&code);
        let (r, e) = setup(&["a", "b"], &hexform::encode(&code));
        assert_eq!(verify(&r, &e, 1, &[0xab; 20], &want), CodeCheck::Match { code_hash: want });
        let other = [9u8; 32];
        match verify(&r, &e, 1, &[0xab; 20], &other) {
            CodeCheck::Differs { want: w, got } => assert_eq!((w, got), (other, want)),
            x => panic!("该是不符:{x:?}"),
        }
        let (r0, e0) = setup(&["a", "b"], "0x");
        assert_eq!(verify(&r0, &e0, 1, &[0xab; 20], &want), CodeCheck::NoCode, "没码不是不符");
        assert_eq!(verify(&r0, &Endpoints::empty(), 1, &[0xab; 20], &want).kind(), "unavailable");
    }

    #[test]
    fn a_single_source_read_is_not_a_green_check() {
        let (r, e) = setup(&["a"], "0x60");
        let c = verify(&r, &e, 1, &[0xab; 20], &cryptox::keccak256(&[0x60]));
        assert_eq!(c, CodeCheck::Unavailable { reading: "single-source".into(), who: Vec::new() }, "单源不算比过");
        assert!(!c.ok());
    }
}
