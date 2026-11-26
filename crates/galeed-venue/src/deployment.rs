use galeed::cryptox;
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::consensus::at_head;
use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

pub use galeed_chain::consensus::{SOURCING_AGREED, SOURCING_SINGLE};

pub const CODE_METHOD: &str = "eth_getCode";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recognised {
    Yes { code_hash: String, sourcing: &'static str },
    RedLine { want: String, got: String, sourcing: &'static str },
    NoCode { sourcing: &'static str },
    Unavailable { reading: String, who: Vec<(String, String)> },
}

impl Recognised {
    pub fn ok(&self) -> bool {
        matches!(self, Recognised::Yes { .. })
    }
    pub fn sourcing(&self) -> &'static str {
        match self {
            Recognised::Yes { sourcing, .. } | Recognised::RedLine { sourcing, .. } | Recognised::NoCode { sourcing } => sourcing,
            Recognised::Unavailable { .. } => SOURCING_SINGLE,
        }
    }
    pub fn green(&self) -> bool {
        self.ok() && self.sourcing() == SOURCING_AGREED
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Recognised::Yes { .. } => "recognised",
            Recognised::RedLine { .. } => "red-line",
            Recognised::NoCode { .. } => "no-code",
            Recognised::Unavailable { .. } => "unavailable",
        }
    }
    pub fn face(&self) -> Value {
        let mut m = vec![("deployment".to_string(), Value::Str(self.kind().to_string()))];
        match self {
            Recognised::Yes { code_hash, .. } => m.push(("codeHash".to_string(), Value::Str(code_hash.clone()))),
            Recognised::RedLine { want, got, .. } => {
                m.push(("want".to_string(), Value::Str(want.clone())));
                m.push(("got".to_string(), Value::Str(got.clone())));
            }
            Recognised::NoCode { .. } => {}
            Recognised::Unavailable { reading, who } => {
                m.push(("reading".to_string(), Value::Str(reading.clone())));
                if !who.is_empty() {
                    m.push((galeed_chain::consensus::K_WHO.to_string(), galeed_chain::consensus::who_face(who)));
                }
            }
        }
        m.push(("obligation".to_string(), Value::Bool(self.ok())));
        if let Recognised::Yes { .. } | Recognised::RedLine { .. } | Recognised::NoCode { .. } = self {
            m.push(("green".to_string(), Value::Bool(self.green())));
            m.push(("sourcing".to_string(), Value::Str(self.sourcing().to_string())));
        }
        Value::Obj(m)
    }
}

pub fn code_bytes(s: &str) -> Option<Vec<u8>> {
    let d = s.strip_prefix("0x")?;
    if d.is_empty() {
        return Some(Vec::new());
    }
    hexform::decode_digits(d.as_bytes())
}

pub fn recognise(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, want: &str) -> Recognised {
    galeed::marks::mark(galeed::marks::Feature::A4);
    recognise_one(rpc, eps, chain_id, address, want)
}

pub fn codes_ahead(rpc: &Nodes, eps: &Endpoints, chain_id: u64, addresses: &[String]) {
    if addresses.len() < 2 || galeed_chain::action::current().is_none() {
        return;
    }
    let Ok((head, _)) = galeed_chain::consensus::head_block(rpc, eps, chain_id) else { return };
    let asks: Vec<galeed_chain::proved::Ask> = addresses.iter().map(|a| code_ask(a, head)).collect();
    galeed_chain::proved::ask_ahead(rpc, eps.of(chain_id), &asks);
}

pub fn code_ask(address: &str, head: u64) -> galeed_chain::proved::Ask {
    (CODE_METHOD.to_string(), Value::Arr(vec![Value::Str(address.to_string()), galeed_chain::consensus::block_tag(head)]))
}

fn recognise_one(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, want: &str) -> Recognised {
    let reading = at_head(rpc, eps, chain_id, CODE_METHOD, vec![Value::Str(address.to_string())]);
    let (code, sourcing) = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => (v.as_str().and_then(code_bytes), SOURCING_AGREED),
        (None, Some(v)) => (v.as_str().and_then(code_bytes), SOURCING_SINGLE),
        _ => (None, SOURCING_SINGLE),
    };
    let Some(code) = code else { return Recognised::Unavailable { reading: reading.kind().to_string(), who: reading.who() } };
    if code.is_empty() {
        return Recognised::NoCode { sourcing };
    }
    let got = hexform::encode(&cryptox::keccak256(&code));
    if got.eq_ignore_ascii_case(want) {
        Recognised::Yes { code_hash: got, sourcing }
    } else {
        Recognised::RedLine { want: want.to_string(), got, sourcing }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    const ADDR: &str = "0xabababababababababababababababababababab";

    fn setup(names: &[&str], code: &str) -> (Nodes, Endpoints) {
        let ex = || vec![("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str("0x5".into()))), (CODE_METHOD, Value::Arr(vec![Value::Str(ADDR.into()), Value::Str("0x5".into())]), Ok(Value::Str(code.into())))];
        let per: Vec<(&str, Vec<(&str, Value, Result<Value, Value>)>)> = names.iter().map(|n| (*n, ex())).collect();
        let list = names.iter().map(|n| format!(r#""{n}""#)).collect::<Vec<_>>().join(",");
        (Nodes::answering("deployment", &per), Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{list}]}}]}}"#).as_bytes()).unwrap())
    }

    #[test]
    fn a_mismatch_is_a_red_line_with_zero_obligation() {
        let code = [0x60u8, 0x80];
        let want = hexform::encode(&cryptox::keccak256(&code));
        let (r, e) = setup(&["a"], &hexform::encode(&code));
        let yes = recognise(&r, &e, 1, ADDR, &want);
        assert!(yes.ok());
        let no = recognise(&r, &e, 1, ADDR, &hexform::encode(&[9u8; 32]));
        assert_eq!(no.kind(), "red-line");
        assert!(!no.ok(), "不符即零义务");
        assert_eq!(no.face().get("obligation"), Some(&Value::Bool(false)));
        let (r0, e0) = setup(&["a"], "0x");
        assert_eq!(recognise(&r0, &e0, 1, ADDR, &want).kind(), "no-code");
    }

    #[test]
    fn one_endpoint_recognises_but_is_never_green() {
        let code = [0x60u8, 0x80];
        let want = hexform::encode(&cryptox::keccak256(&code));
        let (r, e) = setup(&["a"], &hexform::encode(&code));
        let yes = recognise(&r, &e, 1, ADDR, &want);
        assert!(yes.ok(), "码对得上,认得出来");
        assert!(!yes.green(), "只有一个端点说过话,绿不了");
        assert_eq!(yes.sourcing(), SOURCING_SINGLE);
        let face = yes.face();
        assert_eq!(face.get("green"), Some(&Value::Bool(false)));
        assert_eq!(face.get("sourcing"), Some(&Value::Str(SOURCING_SINGLE.to_string())));
    }

    #[test]
    fn two_agreeing_endpoints_are_green() {
        let code = [0x60u8, 0x80];
        let want = hexform::encode(&cryptox::keccak256(&code));
        let (r, e) = setup(&["a", "b"], &hexform::encode(&code));
        let yes = recognise(&r, &e, 1, ADDR, &want);
        assert!(yes.green(), "两个端点一致才绿");
        assert_eq!(yes.sourcing(), SOURCING_AGREED);
    }
}
