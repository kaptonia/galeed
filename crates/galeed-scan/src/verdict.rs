use crate::txform::bytes;
use galeed::audit::{Verdict, VERDICT_COUNTED, VERDICT_UNPROVEN, VERDICT_VOID};
use galeed::json::Value;
use crate::scan::{Ask, ScanError, SOURCING_SINGLE};
use galeed_chain::endpoints::Endpoints;

pub const CODE_METHOD: &str = "eth_getCode";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boundary {
    Codeless,
    HasCode,
    Unconsulted,
}

fn ask(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, address: &str, block: u64, weakest: &mut &'static str) -> Boundary {
    let params = Value::Arr(vec![Value::Str(address.to_string()), Value::Str(block_tag(block))]);
    let who = bytes(address).and_then(|b| <[u8; 20]>::try_from(b).ok());
    if let Some(coded) = who.and_then(|w| galeed_chain::proved::code_at(chain_id, &w, block)) {
        if !coded {
            rpc.proved(chain_id, CODE_METHOD, &params, &Value::Str("0x".to_string()));
        }
        return if coded { Boundary::HasCode } else { Boundary::Codeless };
    }
    let reading = rpc.reading(eps, chain_id, CODE_METHOD, &params);
    let answer = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) => Ok(v.clone()),
        (None, Some(v)) => {
            *weakest = SOURCING_SINGLE;
            Ok(v.clone())
        }
        _ => Err(()),
    };
    match answer {
        Ok(Value::Str(code)) => match bytes(&code) {
            Some(b) if b.is_empty() => Boundary::Codeless,
            Some(_) => Boundary::HasCode,
            None => Boundary::Unconsulted,
        },
        _ => Boundary::Unconsulted,
    }
}

pub(crate) fn proved_codeless(rpc: &Ask<'_>, chain_id: u64, sender: &str, block: u64) {
    let mut at = vec![block];
    if block > 0 {
        at.push(block - 1);
    }
    for b in at {
        let params = Value::Arr(vec![Value::Str(sender.to_string()), Value::Str(block_tag(b))]);
        rpc.proved(chain_id, CODE_METHOD, &params, &Value::Str("0x".to_string()));
    }
}

pub fn block_tag(n: u64) -> String {
    format!("0x{n:x}")
}

pub fn decide(rpc: &Ask<'_>, eps: &Endpoints, chain_id: u64, sender: &str, block: u64, weakest: &mut &'static str) -> Result<Verdict, ScanError> {
    let before = if block == 0 { Boundary::Codeless } else { ask(rpc, eps, chain_id, sender, block - 1, weakest) };
    let after = ask(rpc, eps, chain_id, sender, block, weakest);
    Ok(match (before, after) {
        (Boundary::Unconsulted, _) | (_, Boundary::Unconsulted) => Verdict::Unproven,
        (Boundary::HasCode, _) | (_, Boundary::HasCode) => Verdict::Void,
        _ => Verdict::Counted,
    })
}


pub fn name(v: &Verdict) -> &'static str {
    match v {
        Verdict::Counted => VERDICT_COUNTED,
        Verdict::Unproven => VERDICT_UNPROVEN,
        Verdict::Void => VERDICT_VOID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_chain::rpc::{Endpoint, Trouble};
    use galeed_chain::endpoints::Nodes;
    use galeed_chain::wire::{self, W};

    fn nodes(rule: fn(&str) -> Result<W, Trouble>) -> Nodes {
        Nodes::new(move |name| {
            struct One(String, fn(&str) -> Result<W, Trouble>);
            impl Endpoint for One {
                fn call(&mut self, _m: &str, _p: &galeed_chain::json::Value) -> Result<W, Trouble> {
                    (self.1)(&self.0)
                }
                fn name(&self) -> String {
                    self.0.clone()
                }
                fn place(&self) -> String {
                    self.name()
                }
            }
            (format!("verdict#{name}"), Ok(Box::new(One(name.to_string(), rule)) as Box<dyn Endpoint + Send>))
        })
    }

    fn two() -> Endpoints {
        Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":1,"endpoints":["alpha","beta"]}]}"#).unwrap()
    }

    fn decide_on(n: &Nodes, block: u64, weakest: &mut &'static str) -> Verdict {
        decide(&Ask::new(n, None), &two(), 1, "0xab", block, weakest).unwrap()
    }

    fn call(code: &'static str, block: u64) -> Verdict {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        let n = Nodes::answering("verdict", &[("alpha", ex(code, block)), ("beta", ex(code, block))]);
        decide_on(&n, block, &mut weakest)
    }

    fn ex(code: &'static str, block: u64) -> Vec<(&'static str, Value, Result<Value, Value>)> {
        let q = |b: u64| Value::Arr(vec![Value::Str("0xab".into()), Value::Str(block_tag(b))]);
        vec![(CODE_METHOD, q(block.saturating_sub(1)), Ok(Value::Str(code.into()))), (CODE_METHOD, q(block), Ok(Value::Str(code.into())))]
    }

    fn pruned_alpha(e: &str) -> Result<W, Trouble> {
        if e == "alpha" { Err(Trouble::Node(r#"{"code":-32603,"message":"state at block #9 is pruned"}"#.into())) } else { Ok(wire::parse(b"\"0x\"").unwrap()) }
    }

    fn pruned_both(_: &str) -> Result<W, Trouble> {
        Err(Trouble::Node(r#"{"code":-32603,"message":"state at block #9 is pruned"}"#.into()))
    }

    #[test]
    fn a_pruned_endpoint_is_unread_and_the_other_stands_single_source() {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        assert_eq!(decide_on(&nodes(pruned_alpha), 10, &mut weakest), Verdict::Counted);
        assert_eq!(weakest, SOURCING_SINGLE, "一家修剪:另一家单源计入,不是不一致也不是 UNPROVEN");
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        assert_eq!(decide_on(&nodes(pruned_both), 10, &mut weakest), Verdict::Unproven, "各家都读不到才是读不到");
    }

    #[test]
    fn a_one_byte_zero_code_is_code_not_emptiness() {
        assert_eq!(call("0x00", 5), Verdict::Void);
        assert_eq!(call("0x0000", 5), Verdict::Void);
    }

    #[test]
    fn an_empty_code_still_counts_and_a_malformed_one_is_unproven() {
        assert_eq!(call("0x", 5), Verdict::Counted);
        assert_eq!(call("0xabc", 5), Verdict::Unproven, "位数奇即问不到");
        assert_eq!(call("ff", 5), Verdict::Unproven);
    }
}
