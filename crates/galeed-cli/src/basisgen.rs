use crate::cmd::{self, Misuse};
use crate::names as n;
use crate::net::Net;
use galeed::json::Value;
use galeed_scan::venue::{KEY_CHAIN_ID, KEY_CONTRACT, KEY_STANDARDS, KEY_VENUES};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone)]
struct Chain {
    from_block: u64,
    to_block: u64,
    addresses: BTreeSet<String>,
    classes: BTreeSet<String>,
    senders: BTreeSet<String>,
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

fn arr(v: &Value, k: &str) -> Vec<Value> {
    match v.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn int_at(v: &Value, k: &str) -> Option<u64> {
    match v.get(k)? {
        Value::Int(x) => Some(*x),
        _ => None,
    }
}

fn str_at(v: &Value, k: &str) -> Option<String> {
    v.get(k)?.as_str().map(lower)
}

fn window_value(chain_id: u64, c: &Chain) -> Value {
    let mut regs: Vec<Value> = c.addresses.iter().map(|a| Value::Str(a.clone())).collect();
    regs.extend(c.classes.iter().map(|h| Value::Obj(vec![(n::S_CODE_HASH.to_string(), Value::Str(h.clone()))])));
    Value::Obj(vec![
        (KEY_CHAIN_ID.to_string(), Value::Int(chain_id)),
        (n::S_FROM_BLOCK.to_string(), Value::Int(c.from_block)),
        (n::I_REGISTRIES.to_string(), Value::Arr(regs)),
        (n::I_SENDERS.to_string(), Value::Arr(c.senders.iter().map(|s| Value::Str(s.clone())).collect())),
        (n::I_TO_BLOCK.to_string(), Value::Int(c.to_block)),
    ])
}

fn basis_of(chains: &BTreeMap<u64, Chain>) -> Value {
    Value::Obj(vec![(n::I_CHAINS.to_string(), Value::Arr(chains.iter().map(|(id, c)| window_value(*id, c)).collect()))])
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatMaterial {
    pub senders: BTreeSet<String>,
    pub venues: BTreeMap<u64, BTreeSet<String>>,
    pub classes: BTreeMap<u64, BTreeSet<String>>,
}

impl SeatMaterial {
    pub fn of(root: &str, entries: &[Vec<u8>]) -> SeatMaterial {
        let accepted: Vec<galeed::envelope::Entry> = entries.iter().filter_map(|b| galeed::envelope::accept(b).ok()).collect();
        let values: Vec<Value> = accepted.iter().map(|e| e.value.clone()).collect();
        let mut senders: BTreeSet<String> = galeed::audit::lineage_local(&lower(root), &values).into_iter().map(|s| lower(&s)).collect();
        senders.insert(lower(root));
        let mut m = SeatMaterial { senders, ..SeatMaterial::default() };
        for body in accepted.iter().filter_map(|e| e.body_of_type(galeed::body::AMANAH)) {
            m.declare(body);
        }
        m
    }


    pub fn declare(&mut self, body: &Value) {
        let quoted = crate::v3::quote_declarations(body);
        for e in arr(body, KEY_VENUES).into_iter().chain(arr(&quoted, KEY_VENUES)) {
            if let (Some(c), Some(a)) = (int_at(&e, KEY_CHAIN_ID), str_at(&e, KEY_CONTRACT)) {
                self.venues.entry(c).or_default().insert(a);
            }
        }
        for e in arr(body, KEY_STANDARDS).into_iter().chain(arr(&quoted, KEY_STANDARDS)) {
            if let (Some(c), Some(h)) = (int_at(&e, KEY_CHAIN_ID), str_at(&e, n::S_CODE_HASH)) {
                self.classes.entry(c).or_default().insert(h);
            }
        }
    }

    pub fn window(&self, chain: u64, registry: Option<&str>, to_block: u64) -> Value {
        let mut c = Chain { from_block: 0, to_block, senders: self.senders.clone(), ..Chain::default() };
        c.addresses.extend(registry.map(lower));
        c.addresses.extend(self.venues.get(&chain).cloned().unwrap_or_default());
        c.classes.extend(self.classes.get(&chain).cloned().unwrap_or_default());
        basis_of(&BTreeMap::from([(chain, c)]))
    }
}

pub fn reader_window(chain: u64, registry: &str, keys: &[String], to_block: u64) -> Value {
    let c = Chain { from_block: 0, to_block, addresses: BTreeSet::from([lower(registry)]), senders: keys.iter().map(|k| lower(k)).collect(), ..Chain::default() };
    basis_of(&BTreeMap::from([(chain, c)]))
}

pub fn doc_basis(doc: &Value) -> Option<Value> {
    doc.get(galeed_roster::key::LEDGER).and_then(|l| l.get(galeed_roster::key::BASIS)).filter(|b| matches!(b, Value::Obj(_))).cloned()
}

pub fn seat_basis<'a>(net: &Net, at: impl Into<crate::ledger::At<'a>>, root: &str, chain: u64, registry: Option<&str>, docs: &[Value], also: Option<&Value>) -> Result<Result<Value, Value>, Misuse> {
    match seat_parts(at, root, chain, registry, docs, also) {
        Ok(parts) => with_heads(net, &parts),
        Err(face) => Ok(Err(face)),
    }
}

pub fn seat_parts<'a>(at: impl Into<crate::ledger::At<'a>>, root: &str, chain: u64, registry: Option<&str>, docs: &[Value], also: Option<&Value>) -> Result<Vec<Value>, Value> {
    if registry.is_none() && !docs.iter().any(|d| doc_basis(d).is_some()) {
        return Err(cmd::refused(crate::codes::Reason::NoBasis, vec![(n::K_DOC, Value::Int(docs.len() as u64))]));
    }
    let pile = at.into().pile().map_err(crate::ledger::store_refused)?;
    seat_parts_of(&pile.entries, root, chain, registry, docs, also)
}

pub fn seat_parts_of(entries: &[Vec<u8>], root: &str, chain: u64, registry: Option<&str>, docs: &[Value], also: Option<&Value>) -> Result<Vec<Value>, Value> {
    let widen: Vec<Value> = docs.iter().filter_map(doc_basis).collect();
    if registry.is_none() && widen.is_empty() {
        return Err(cmd::refused(crate::codes::Reason::NoBasis, vec![(n::K_DOC, Value::Int(docs.len() as u64))]));
    }
    let mut material = SeatMaterial::of(root, entries);
    if let Some(body) = also {
        material.declare(body);
    }
    let mut parts = vec![material.window(chain, registry, 0)];
    parts.extend(widen);
    Ok(parts)
}

thread_local! {
    static NARROWED: std::cell::RefCell<Vec<(u64, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn narrowed_take() -> Vec<(u64, String)> {
    NARROWED.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

fn narrow(chain: u64, why: &str) {
    NARROWED.with(|n| {
        let mut n = n.borrow_mut();
        if !n.iter().any(|(c, _)| *c == chain) {
            n.push((chain, why.to_string()));
        }
    });
}

pub fn only_chains(part: &Value, keep: &[u64]) -> Value {
    match part {
        Value::Obj(m) => Value::Obj(
            m.iter()
                .map(|(k, v)| match (k.as_str(), v) {
                    (n::I_CHAINS, Value::Arr(ws)) => (k.clone(), Value::Arr(ws.iter().filter(|w| int_at(w, KEY_CHAIN_ID).is_some_and(|c| keep.contains(&c))).cloned().collect())),
                    _ => (k.clone(), v.clone()),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

pub fn heads_narrowed(net: &Net, parts: &[Value]) -> Result<Result<Value, Value>, Misuse> {
    if parts.iter().any(|p| galeed_scan::scan::undeployed_in(p).is_some()) {
        return Ok(Ok(merge(parts, &BTreeMap::new())));
    }
    let asked = chain_ids_of(parts);
    if asked.len() > 1 {
        let served = net.served(&asked);
        for c in asked.iter().filter(|c| !served.contains(c)) {
            narrow(*c, galeed_chain::consensus::SOURCING_UNAVAILABLE);
        }
        if served.is_empty() {
            return Ok(Err(cmd::refused(crate::codes::Reason::NoBasis, vec![(n::K_CHAINS, Value::Arr(asked.iter().map(|c| Value::Int(*c)).collect()))])));
        }
        let eps = net.endpoints(&served)?;
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        let mut heads: BTreeMap<u64, u64> = BTreeMap::new();
        let mut first_face = None;
        for c in &served {
            match crate::exit::chain_head(net.read_value(&eps, *c, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)) {
                Ok(h) => {
                    heads.insert(*c, h);
                }
                Err(face) => {
                    narrow(*c, &crate::codes::said_by(&face).unwrap_or_else(|| galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string()));
                    first_face.get_or_insert(face);
                }
            }
        }
        if heads.is_empty() {
            return Ok(Err(first_face.unwrap_or(Value::Null)));
        }
        let keep: Vec<u64> = heads.keys().copied().collect();
        let kept: Vec<Value> = parts.iter().map(|p| only_chains(p, &keep)).collect();
        return Ok(Ok(merge(&kept, &heads)));
    }
    with_heads(net, parts)
}

pub fn with_heads(net: &Net, parts: &[Value]) -> Result<Result<Value, Value>, Misuse> {
    if parts.iter().any(|p| galeed_scan::scan::undeployed_in(p).is_some()) {
        return Ok(Ok(merge(parts, &BTreeMap::new())));
    }
    let chain_ids = chain_ids_of(parts);
    let eps = net.endpoints(&chain_ids)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let mut heads: BTreeMap<u64, u64> = BTreeMap::new();
    for c in &chain_ids {
        match crate::exit::chain_head(net.read_value(&eps, *c, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)) {
            Ok(h) => {
                heads.insert(*c, h);
            }
            Err(face) => return Ok(Err(face)),
        }
    }
    Ok(Ok(merge(parts, &heads)))
}

pub fn merge(parts: &[Value], heads: &BTreeMap<u64, u64>) -> Value {
    let mut chains: BTreeMap<u64, Chain> = BTreeMap::new();
    for p in parts {
        for w in arr(p, n::I_CHAINS) {
            let Some(id) = int_at(&w, KEY_CHAIN_ID) else { continue };
            let from = int_at(&w, n::S_FROM_BLOCK).unwrap_or(0);
            let to = int_at(&w, n::I_TO_BLOCK).unwrap_or(0);
            let c = chains.entry(id).or_insert(Chain { from_block: from, to_block: to, ..Default::default() });
            c.from_block = c.from_block.min(from);
            c.to_block = c.to_block.max(to);
            for e in arr(&w, n::I_REGISTRIES) {
                match &e {
                    Value::Str(a) => {
                        c.addresses.insert(lower(a));
                    }
                    Value::Obj(_) => {
                        if let Some(h) = str_at(&e, n::S_CODE_HASH) {
                            c.classes.insert(h);
                        }
                    }
                    _ => {}
                }
            }
            for e in arr(&w, n::I_SENDERS) {
                if let Value::Str(a) = &e {
                    c.senders.insert(lower(a));
                }
            }
        }
    }
    for (id, c) in &mut chains {
        if let Some(h) = heads.get(id) {
            c.to_block = c.to_block.max(*h);
        }
    }
    basis_of(&chains)
}

pub fn chain_ids_of(parts: &[Value]) -> Vec<u64> {
    let ids: BTreeSet<u64> = parts.iter().flat_map(|p| arr(p, n::I_CHAINS)).filter_map(|w| int_at(&w, KEY_CHAIN_ID)).collect();
    ids.into_iter().collect()
}

pub fn lists(basis: &Value, chain: u64, contract: &str, code_hash: &str) -> bool {
    arr(basis, n::I_CHAINS).iter().any(|w| {
        int_at(w, KEY_CHAIN_ID) == Some(chain)
            && arr(w, n::I_REGISTRIES).iter().any(|e| match e {
                Value::Str(a) => a.eq_ignore_ascii_case(contract),
                _ => str_at(e, n::S_CODE_HASH).is_some_and(|h| h.eq_ignore_ascii_case(code_hash)),
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::cryptox::Privkey;
    use galeed::json;

    fn v(s: &str) -> Value {
        json::read_open(s.as_bytes()).unwrap()
    }

    #[test]
    fn same_chain_segments_merge_into_one_and_a_true_duplicate_is_still_refused() {
        let w = |c: u64, from: u64, to: u64, reg: &str| format!(r#"{{"chainId":{c},"fromBlock":{from},"toBlock":{to},"registries":["{reg}"],"senders":[]}}"#);
        let (d1, d2) = ("0x00000000000000000000000000000000000000d1", "0x00000000000000000000000000000000000000d2");
        let part = |ws: &[String]| v(&format!(r#"{{"chains":[{}]}}"#, ws.join(",")));
        let input = |b: &Value| v(&format!(r#"{{"anchors":[],"basis":{},"root":"{d1}"}}"#, String::from_utf8(json::canonical(b).unwrap()).unwrap()));
        let same = [part(&[w(1, 0, 5, d1), w(1, 3, 9, d2)]), part(&[w(1, 7, 12, d2)])];
        assert_eq!(chain_ids_of(&same), vec![1]);
        let merged = merge(&same, &BTreeMap::new());
        let chains = arr(&merged, n::I_CHAINS);
        assert_eq!(chains.len(), 1, "同链并成一段");
        assert_eq!((int_at(&chains[0], n::S_FROM_BLOCK), int_at(&chains[0], n::I_TO_BLOCK)), (Some(0), Some(12)));
        assert_eq!(arr(&chains[0], n::I_REGISTRIES).len(), 2, "两段的登记项并起来");
        assert!(galeed::audit::read_input(&input(&merged)).is_some(), "并出来的是一份合法基准");
        let two = [part(&[w(1, 0, 5, d1)]), part(&[w(2, 0, 5, d2)])];
        assert_eq!(chain_ids_of(&two), vec![1, 2]);
        assert_eq!(arr(&merge(&two, &BTreeMap::new()), n::I_CHAINS).len(), 2);
        let dup = part(&[w(1, 0, 5, d1), w(1, 0, 5, d1)]);
        assert!(galeed::audit::read_input(&input(&dup)).is_none(), "同链同段两次仍拒");
    }

    #[test]
    fn merging_joins_the_ranges_and_dedupes_both_halves() {
        let a = v(r#"{"chains":[{"chainId":1,"fromBlock":0,"toBlock":10,"registries":["0x00000000000000000000000000000000000000aa"],"senders":["0x00000000000000000000000000000000000000dd"]}]}"#);
        let b = v(r#"{"chains":[{"chainId":1,"fromBlock":5,"toBlock":30,"registries":["0x00000000000000000000000000000000000000aa",{"codeHash":"0x1111111111111111111111111111111111111111111111111111111111111111"}],"senders":["0x00000000000000000000000000000000000000ee","0x00000000000000000000000000000000000000dd"]},
                                            {"chainId":2,"fromBlock":7,"toBlock":8,"registries":[],"senders":[]}]}"#);
        let m = merge(&[a, b], &BTreeMap::from([(1, 50)]));
        let ws = arr(&m, n::I_CHAINS);
        assert_eq!(ws.len(), 2, "两条链各一段");
        assert_eq!((int_at(&ws[0], n::S_FROM_BLOCK), int_at(&ws[0], n::I_TO_BLOCK)), (Some(0), Some(50)), "区间合并且推到头块");
        assert_eq!(arr(&ws[0], n::I_REGISTRIES).len(), 2, "同一枚地址两份只留一份");
        assert_eq!(arr(&ws[0], n::I_SENDERS).len(), 2);
        assert_eq!(arr(&ws[0], n::I_SENDERS)[0].as_str(), Some("0x00000000000000000000000000000000000000dd"), "并后按字节序重排");
        assert_eq!((int_at(&ws[1], n::S_FROM_BLOCK), int_at(&ws[1], n::I_TO_BLOCK)), (Some(7), Some(8)), "他链不被本链头块推");
        assert_eq!(m.as_obj().map(|m| m.len()), Some(1), "合并出的基准只一员 chains");
        let m2 = merge(&[v(r#"{"chains":[{"chainId":1,"fromBlock":0,"toBlock":90,"registries":[],"senders":[]}]}"#)], &BTreeMap::from([(1, 50)]));
        assert_eq!(int_at(&arr(&m2, n::I_CHAINS)[0], n::I_TO_BLOCK), Some(90), "头块不缩短区间");
    }

    #[test]
    fn the_seat_window_holds_every_lineage_key_and_every_declared_venue_of_every_version() {
        let dir = std::env::temp_dir().join(format!("galeed-seat-material-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (old, new) = (Privkey::from_bytes(&[3u8; 32]).unwrap(), Privkey::from_bytes(&[4u8; 32]).unwrap());
        let root = galeed::hexform::encode(&old.address());
        let next = galeed::hexform::encode(&new.address());
        let mint = |k: &Privkey, t: &'static str, body: Value| {
            let got = crate::v1::mint(crate::v1::Mint { key: Privkey::from_bytes(k.bytes()).unwrap(), root: root.clone(), dir: dir.clone(), entry_type: t, body });
            assert_eq!(got.get(n::K_OK), Some(&Value::Bool(true)), "{}", galeed::json::canonical_text(&got));
        };
        let hex = |b: u8| format!("0x{}", format!("{b:02x}").repeat(20));
        let code = |b: u8| format!("0x{}", format!("{b:02x}").repeat(32));
        mint(&old, galeed::body::GENESIS, v(r#"{"statement_md":"本席就任。"}"#));
        mint(&old, galeed::body::AMANAH, v(&format!(r#"{{"version":1,"text_md":"一","venues":[{{"chainId":1,"contract":"{}","codeHash":"{}"}}],"venueStandards":[{{"chainId":1,"codeHash":"{}"}}],"quotes":{{"1:{}":"0x"}}}}"#, hex(0xa1), code(1), code(2), hex(0xc9))));
        mint(&old, galeed::body::SUCCESSION, v(&format!(r#"{{"effective":1,"kind":"keyrotation","statement_md":"换钥。","to":"{next}"}}"#)));
        mint(&new, galeed::body::AMANAH, v(&format!(r#"{{"version":2,"text_md":"二","venues":[{{"chainId":1,"contract":"{}","codeHash":"{}"}},{{"chainId":2,"contract":"{}","codeHash":"{}"}}]}}"#, hex(0xb2), code(3), hex(0xe5), code(4))));
        let pile = crate::ledger::pile(&dir).expect("账本读得成");
        let w = SeatMaterial::of(&root, &pile.entries).window(1, Some(&hex(0x11)), 77);
        let ws = arr(&w, n::I_CHAINS);
        assert_eq!(ws.len(), 1, "只有所问那条链");
        assert_eq!((int_at(&ws[0], n::S_FROM_BLOCK), int_at(&ws[0], n::I_TO_BLOCK)), (Some(0), Some(77)), "自第 0 块到所给链头");
        let regs: Vec<String> = arr(&ws[0], n::I_REGISTRIES).iter().filter_map(|e| e.as_str().map(str::to_string)).collect();
        assert_eq!(regs, vec![hex(0x11), hex(0xa1), hex(0xb2), hex(0xc9)], "登记簿、旧版与新版声明的场所、报价键所名的场所;他链场所不进");
        assert_eq!(arr(&ws[0], n::I_REGISTRIES).iter().filter(|e| e.as_str().is_none()).count(), 1, "类项一枚");
        let senders: BTreeSet<String> = arr(&ws[0], n::I_SENDERS).iter().filter_map(|e| e.as_str().map(str::to_string)).collect();
        assert_eq!(senders, BTreeSet::from([root.clone(), next.clone()]), "根与继任的 to");
        assert!(lists(&w, 1, &hex(0xa1), "") && lists(&w, 1, "0x00", &code(2)) && lists(&w, 1, &hex(0xc9), "") && !lists(&w, 1, &hex(0xe5), ""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
