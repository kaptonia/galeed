use crate::ahead::{Header, Share, Want};
use crate::rpc::{Endpoint, Trouble};
use crate::wire::{Body, W};
use crate::json::Value;
use std::collections::BTreeMap;

const BLOCK: &str = "eth_getBlockByHash";
const BY_NUMBER: &str = "eth_getBlockByNumber";
const PROOF: &str = "eth_getProof";

#[derive(Clone, Default)]
pub struct TapeProofs {
    blocks: BTreeMap<[u8; 32], (Header, W)>,
    proofs: BTreeMap<([u8; 20], u64), W>,
}

fn first_text(params: &W, at: usize) -> Option<&str> {
    params.as_arr()?.get(at)?.as_str()
}

fn quantity(text: &str) -> Option<u64> {
    text.strip_prefix("0x").and_then(|x| u64::from_str_radix(x, 16).ok())
}

fn account(text: &str) -> Option<[u8; 20]> {
    galeed::hexform::decode(text)?.try_into().ok()
}

fn proof_nodes(answer: &W) -> Option<Vec<Vec<u8>>> {
    answer.member("accountProof")?.as_arr()?.iter().map(|x| x.as_str().and_then(galeed::hexform::decode)).collect()
}

impl TapeProofs {
    pub fn of(sections: &[(String, W)]) -> TapeProofs {
        let mut out = TapeProofs::default();
        if sections.len() < 2 {
            return out;
        }
        let said = |methods: &'static [&'static str]| {
            sections.iter().filter_map(|(_, s)| s.as_arr()).flatten().filter(move |x| x.member("method").and_then(W::as_str).is_some_and(|m| methods.contains(&m))).filter_map(|x| Some((x.member("params")?, x.member("result").filter(|r| !r.is_null())?)))
        };
        for (_, block) in said(&[BLOCK, BY_NUMBER]) {
            let Some(hash) = crate::ahead::header_rlp(block).map(|h| galeed::cryptox::keccak256(&h)) else { continue };
            if let Ok(h) = crate::ahead::header_of(block, &hash) {
                out.blocks.insert(hash, (h, block.clone()));
            }
        }
        for (params, answer) in said(&[PROOF]) {
            let (Some(who), Some(number)) = (first_text(params, 0).and_then(account), first_text(params, 2).and_then(quantity)) else { continue };
            let Some(nodes) = proof_nodes(answer) else { continue };
            if out.blocks.values().any(|(h, _)| h.number == number && crate::ahead::code_in(&h.state_root, &who, &nodes).is_ok()) {
                out.proofs.insert((who, number), answer.clone());
            }
        }
        out
    }

    pub fn read_ahead(&self, chain: u64, wants: &[Want]) {
        if !self.proofs.is_empty() {
            crate::ahead::read_ahead(&mut self.clone(), chain, wants, Share::WHOLE);
        }
    }

    fn held(&self, method: &str, params: &Value) -> Option<W> {
        let ps = params.as_arr()?;
        let text = |i: usize| ps.get(i).and_then(Value::as_str);
        match method {
            BLOCK => {
                let hash: [u8; 32] = galeed::hexform::decode(text(0)?)?.try_into().ok()?;
                self.blocks.get(&hash).map(|(_, w)| w.clone())
            }
            BY_NUMBER => {
                let number = quantity(text(0)?)?;
                let mut at = self.blocks.values().filter(|(h, _)| h.number == number);
                match (at.next(), at.next()) {
                    (Some((_, w)), None) => Some(w.clone()),
                    _ => None,
                }
            }
            PROOF => self.proofs.get(&(account(text(0)?)?, quantity(text(2)?)?)).cloned(),
            _ => None,
        }
    }
}

impl Endpoint for TapeProofs {
    fn call(&mut self, method: &str, params: &crate::json::Value) -> Result<W, Trouble> {
        self.held(method, params).ok_or_else(|| Trouble::NotServed(method.to_string()))
    }
    fn call_batch(&mut self, asks: &[crate::rpc::Ask<'_>]) -> Option<Result<crate::rpc::Batched, Trouble>> {
        Some(Ok(asks.iter().map(|(m, p)| self.held(m, p).map(Ok)).collect()))
    }
    fn name(&self) -> String {
        crate::nodes::RECORDING_RPC.to_string()
    }
    fn place(&self) -> String {
        self.name()
    }
}

pub fn sections_of(recording: &W) -> Vec<(String, W)> {
    match recording.member(crate::nodes::RECORDING_RPC).map(|r| &r.body) {
        Some(Body::Obj(names)) => names.clone(),
        _ => Vec::new(),
    }
}
