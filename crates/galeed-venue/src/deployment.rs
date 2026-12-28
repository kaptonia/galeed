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
    let (code, sourcing) = match code_at_head(rpc, eps, chain_id, address) {
        Ok(x) => x,
        Err(unavailable) => return unavailable,
    };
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

fn code_at_head(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str) -> Result<(Vec<u8>, &'static str), Recognised> {
    let reading = at_head(rpc, eps, chain_id, CODE_METHOD, vec![Value::Str(address.to_string())]);
    let (code, sourcing) = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => (v.as_str().and_then(code_bytes), SOURCING_AGREED),
        (None, Some(v)) => (v.as_str().and_then(code_bytes), SOURCING_SINGLE),
        _ => (None, SOURCING_SINGLE),
    };
    let Some(code) = code else { return Err(Recognised::Unavailable { reading: reading.kind().to_string(), who: reading.who() }) };
    if code.is_empty() && reading.agreed_value().is_none() {
        return Err(Recognised::Unavailable { reading: reading.kind().to_string(), who: reading.who_said() });
    }
    Ok((code, sourcing))
}

pub fn contract_hash(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str) -> Result<Option<String>, Recognised> {
    use galeed_chain::delegation::{key_code, KeyCode};
    let (code, _) = code_at_head(rpc, eps, chain_id, address)?;
    Ok(matches!(key_code(&code), KeyCode::Other).then(|| hexform::encode(&cryptox::keccak256(&code))))
}

const PROXY_CREATES: [u8; 10] = [0x3d, 0x60, 0x2d, 0x80, 0x60, 0x0a, 0x3d, 0x39, 0x81, 0xf3];
pub const PROXY_RUNS: [u8; 10] = [0x36, 0x3d, 0x3d, 0x37, 0x3d, 0x3d, 0x3d, 0x36, 0x3d, 0x73];
pub const PROXY_ENDS: [u8; 15] = [0x5a, 0xf4, 0x3d, 0x82, 0x80, 0x3e, 0x90, 0x3d, 0x91, 0x60, 0x2b, 0x57, 0xfd, 0x5b, 0xf3];

fn minimal_proxy(code: &[u8]) -> bool {
    code.len() == PROXY_RUNS.len() + 20 + PROXY_ENDS.len() && code.starts_with(&PROXY_RUNS) && code.ends_with(&PROXY_ENDS)
}

pub fn stands_under(code: &[u8], case_id: &[u8; 32], address: &str) -> bool {
    let Some(deployer) = code_bytes(galeed_anchor::chelek::DEPLOYER).and_then(|b| <[u8; 20]>::try_from(b).ok()) else { return false };
    let init: Vec<u8> = PROXY_CREATES.iter().chain(code).copied().collect();
    hexform::encode(&galeed_anchor::deploy::create2(&deployer, case_id, &init)).eq_ignore_ascii_case(address)
}

pub fn case_stands(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, opened_at: u64) -> Result<bool, crate::read::ReadError> {
    let code = match code_at_head(rpc, eps, chain_id, address) {
        Ok((code, _)) => code,
        Err(Recognised::Unavailable { reading, who }) => return Err(crate::read::ReadError::Unread { what: CODE_METHOD, reading, who }),
        Err(_) => return Ok(false),
    };
    if !minimal_proxy(&code) {
        return Ok(true);
    }
    Ok(crate::read::cases_said(rpc, eps, chain_id, address, opened_at)?.iter().any(|id| stands_under(&code, id, address)))
}



#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoFirst {
    Head,
    NoCode,
    OtherCode,
    OneNode,
    Disagree(u64),
    NoHistory(u64),
}

impl NoFirst {
    pub fn code(&self) -> String {
        match self {
            NoFirst::Head => "head".to_string(),
            NoFirst::NoCode => "no-code".to_string(),
            NoFirst::OtherCode => "other-code".to_string(),
            NoFirst::OneNode => "one-node".to_string(),
            NoFirst::Disagree(b) => format!("disagree:{b}"),
            NoFirst::NoHistory(b) => format!("no-history:{b}"),
        }
    }

    pub fn absent(&self) -> bool {
        matches!(self, NoFirst::NoCode | NoFirst::OtherCode)
    }
}

fn code_then(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, block: u64) -> Result<Vec<u8>, NoFirst> {
    let params = Value::Arr(vec![Value::Str(address.to_string()), galeed_chain::consensus::block_tag(block)]);
    let reading = galeed_chain::consensus::load_bearing(rpc, eps, chain_id, CODE_METHOD, &params);
    match reading {
        galeed_chain::consensus::Reading::Agreed { value, .. } => value.as_str().and_then(code_bytes).ok_or(NoFirst::NoHistory(block)),
        galeed_chain::consensus::Reading::SingleSource { .. } => Err(NoFirst::OneNode),
        galeed_chain::consensus::Reading::Disagreed { .. } => Err(NoFirst::Disagree(block)),
        galeed_chain::consensus::Reading::Unavailable { .. } => Err(NoFirst::NoHistory(block)),
    }
}

pub fn first_code(rpc: &Nodes, eps: &Endpoints, chain_id: u64, address: &str, want: Option<&str>) -> Result<u64, NoFirst> {
    let head = match galeed_chain::consensus::head_block(rpc, eps, chain_id) {
        Ok((n, r)) if r.green() => n,
        Ok((_, galeed_chain::consensus::Reading::SingleSource { .. })) => return Err(NoFirst::OneNode),
        _ => return Err(NoFirst::Head),
    };
    let now = match code_then(rpc, eps, chain_id, address, head) {
        Err(NoFirst::NoHistory(_)) => return Err(NoFirst::Head),
        other => other?,
    };
    if now.is_empty() {
        return Err(NoFirst::NoCode);
    }
    if want.is_some_and(|w| !hexform::encode(&cryptox::keccak256(&now)).eq_ignore_ascii_case(w.trim())) {
        return Err(NoFirst::OtherCode);
    }
    let (mut none, mut some) = (0u64, head);
    while some - none > 1 {
        let mid = none + (some - none) / 2;
        if code_then(rpc, eps, chain_id, address, mid)?.is_empty() {
            none = mid;
        } else {
            some = mid;
        }
    }
    Ok(some.max(1))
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
        let (r0, e0) = setup(&["a", "b"], "0x");
        assert_eq!(recognise(&r0, &e0, 1, ADDR, &want).kind(), "no-code");
        let (r1, e1) = setup(&["a"], "0x");
        assert_eq!(recognise(&r1, &e1, 1, ADDR, &want).kind(), "unavailable", "one node alone does not make a no");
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

    fn chain_of(nodes: &[(&str, u64, u64, Option<u64>)]) -> (Nodes, Endpoints) {
        let per: Vec<(&str, Vec<(&str, Value, Result<Value, Value>)>)> = nodes
            .iter()
            .map(|(name, head, first, pruned_below)| {
                let mut ex: Vec<(&str, Value, Result<Value, Value>)> = vec![("eth_blockNumber", Value::Arr(vec![]), Ok(Value::Str(format!("0x{head:x}"))))];
                for b in 1..=*head {
                    let q = Value::Arr(vec![Value::Str(ADDR.into()), Value::Str(format!("0x{b:x}"))]);
                    let a = if pruned_below.is_some_and(|p| b < p) { Err(Value::Str("missing trie node".into())) } else { Ok(Value::Str(if b >= *first { "0x6080".into() } else { "0x".into() })) };
                    ex.push((CODE_METHOD, q, a));
                }
                (*name, ex)
            })
            .collect();
        let list = nodes.iter().map(|(n, ..)| format!(r#""{n}""#)).collect::<Vec<_>>().join(",");
        (Nodes::answering("first-code", &per), Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":1,"endpoints":[{list}]}}]}}"#).as_bytes()).unwrap())
    }

    #[test]
    fn the_first_block_with_code_is_found_only_where_every_read_is_agreed_and_each_failure_is_named() {
        let code = hexform::encode(&cryptox::keccak256(&[0x60u8, 0x80]));
        let (r, e) = chain_of(&[("a", 40, 11, None), ("b", 40, 11, None)]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Ok(11));
        assert_eq!(first_code(&r, &e, 1, ADDR, Some(&code)), Ok(11), "the code there is the one asked for");
        assert_eq!(first_code(&r, &e, 1, ADDR, Some(&hexform::encode(&[9u8; 32]))), Err(NoFirst::OtherCode), "other code at the address: not searched");
        let (r, e) = chain_of(&[("a", 40, 1, None), ("b", 40, 1, None)]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Ok(1), "code from the first block");
        let (r, e) = chain_of(&[("a", 40, 41, None), ("b", 40, 41, None)]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Err(NoFirst::NoCode), "no code at the head");
        let (r, e) = chain_of(&[("a", 40, 11, None)]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Err(NoFirst::OneNode), "one node alone is not agreement");
        let (r, e) = chain_of(&[("a", 40, 11, None), ("b", 40, 13, None)]);
        assert!(matches!(first_code(&r, &e, 1, ADDR, None), Err(NoFirst::Disagree(b)) if (11..13).contains(&b)), "nodes apart at a block: named with the block");
        let (r, e) = chain_of(&[("a", 40, 11, Some(30)), ("b", 40, 11, Some(30))]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Err(NoFirst::NoHistory(20)), "no node keeps the state of an older block");
        let (r, e) = chain_of(&[("a", 40, 11, None), ("b", 40, 11, Some(30))]);
        assert_eq!(first_code(&r, &e, 1, ADDR, None), Err(NoFirst::OneNode), "one node keeps history, the other not: one answer alone");
        assert_eq!(NoFirst::NoHistory(20).code(), "no-history:20");
    }
}
