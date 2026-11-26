use crate::node::Endpoint;
use crate::{Code, Trouble, Why};
use galeed::json::Value;

pub fn on_chain_of(report: &Value) -> Vec<String> {
    let rows = |k: &str| match report.get(k) {
        Some(Value::Arr(x)) => x.clone(),
        _ => Vec::new(),
    };
    let ids = |rows: Vec<Value>, k: &str| rows.iter().filter_map(|r| r.get(k).and_then(Value::as_str).map(str::to_string)).collect::<Vec<_>>();
    let mut out = ids(rows("anchored"), "entry_id");
    out.extend(ids(rows("missing"), "hash"));
    out.extend(ids(rows("unproven"), "hash"));
    out
}

pub fn behind(pile: &[Vec<u8>], fragment: &Value, own: Option<&str>, held: &[String]) -> Result<(Vec<String>, Vec<String>), Trouble> {
    let bare = |s: &str| s.trim().trim_start_matches("0x").to_ascii_lowercase();
    let genesis = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author);
    let Some(root) = genesis.as_deref().or(own) else { return Ok((Vec::new(), Vec::new())) };
    let root = galeed::hexform::prefixed(&bare(root));
    let no_label = || Trouble::text(Code::ChainShape, galeed::audit::NO_LABEL);
    let input = galeed_chain::input::assemble(fragment, &root).ok_or_else(no_label)?;
    let report = galeed::audit::read_input(&input).map(|i| galeed::audit::audit(&i)).ok_or_else(no_label)?;
    if report.get("label").and_then(Value::as_str).unwrap_or_default().is_empty() {
        return Err(no_label());
    }
    if galeed::audit::broken_chain(&report) {
        return Err(Trouble::text(Code::Broken, galeed::audit::LABEL_BROKEN_CHAIN));
    }
    let mut on_chain: Vec<String> = on_chain_of(&report).iter().map(|h| bare(h)).collect();
    on_chain.sort();
    on_chain.dedup();
    let missing = on_chain.iter().filter(|h| !held.contains(h)).cloned().collect();
    Ok((on_chain, missing))
}


pub fn uncovered(q: &galeed_seal::queue::Queue, pile: &[Vec<u8>], published: &[String]) -> Vec<String> {
    let _ = published;
    pile.iter()
        .filter_map(|b| galeed::entry::check(b).ok())
        .map(|e| e.id_hex().to_ascii_lowercase())
        .filter(|id| !q.has(id) && !q.anchored.iter().any(|(x, _)| x == id) && !q.passed.contains(id))
        .collect()
}

pub fn signed_after_hand_off(items: &[Vec<u8>]) -> Vec<String> {
    let signed: std::collections::BTreeMap<String, galeed::audit::Signed> = items.iter().filter_map(|b| galeed::audit::signed_of(b).map(|s| (galeed::hexform::encode(&galeed::cryptox::sha256(b)), s))).collect();
    let mut handed: std::collections::BTreeMap<&str, u64> = std::collections::BTreeMap::new();
    for s in signed.values().filter(|s| s.hands_off) {
        let at = handed.entry(s.judge.as_str()).or_insert(s.seq);
        *at = (*at).min(s.seq);
    }
    signed.iter().filter(|(_, s)| handed.get(s.judge.as_str()).is_some_and(|k| s.seq > *k)).map(|(id, _)| id.clone()).collect()
}

pub fn owed_on(eps: &[Endpoint], chain: u64, registry: &[u8; 20], from_block: u64, pile: &[Vec<u8>]) -> Option<crate::keep::Owed> {
    let (head, _) = crate::node::head_block(eps, chain).ok()?;
    let senders = crate::gate::lineage(pile, None, None);
    let basis = basis_of(chain, &galeed::hexform::encode(registry), from_block, head.max(from_block), &senders);
    let scanned = scan(eps, &basis).ok()?;
    let root = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author)?;
    let input = galeed_chain::input::assemble(&scanned.fragment, &galeed::hexform::prefixed(root.trim().trim_start_matches("0x")))?;
    let report = galeed::audit::read_input(&input).map(|i| galeed::audit::audit(&i))?;
    let label = report.get("label").and_then(Value::as_str).unwrap_or_default().to_string();
    if !crate::keep::whole(&label, crate::node::places(eps), scanned.silent.len()) {
        return None;
    }
    let ids = |k: &str, field: &str| -> Vec<String> {
        match report.get(k) {
            Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get(field).and_then(Value::as_str)).map(|h| h.trim().trim_start_matches("0x").to_ascii_lowercase()).collect(),
            _ => Vec::new(),
        }
    };
    let counted = ids("anchored", "entry_id");
    let unproven = ids("unproven", "hash");
    let not_owed = signed_after_hand_off(pile);
    let unanchored: Vec<String> = pile
        .iter()
        .filter_map(|b| galeed::entry::check(b).ok())
        .map(|e| e.id_hex().to_ascii_lowercase())
        .filter(|id| !counted.contains(id) && !unproven.contains(id) && !not_owed.contains(id))
        .collect();
    let mut entries = counted;
    entries.extend(unanchored.iter().cloned());
    Some(crate::keep::Owed { entries, unanchored, complete: label == galeed::audit::LABEL_COMPLETE })
}

pub fn table_of(eps: &[Endpoint]) -> Result<galeed_chain::nodes::Endpoints, Trouble> {
    table_from(eps, &[])
}

pub fn table_from(eps: &[Endpoint], starts: &[(u64, u64)]) -> Result<galeed_chain::nodes::Endpoints, Trouble> {
    use galeed_chain::nodes as n;
    let mut chains: Vec<u64> = eps.iter().map(|e| e.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    let mut serving: Vec<(u64, Vec<Endpoint>)> = Vec::new();
    for c in &chains {
        serving.push((*c, crate::node::serving(eps, *c)?.0));
    }
    let rows: Vec<Value> = serving
        .iter()
        .map(|(c, kept)| {
            let urls: Vec<Value> = kept.iter().map(|e| Value::Str(e.url.for_transport().to_string())).collect();
            let mut row = vec![(n::KEY_CHAIN_ID.to_string(), Value::Int(*c)), (n::KEY_ENDPOINTS.to_string(), Value::Arr(urls))];
            if let Some((_, b)) = starts.iter().find(|(x, b)| x == c && *b > 0) {
                row.push((n::KEY_START_BLOCK.to_string(), Value::Int(*b)));
            }
            Value::Obj(row)
        })
        .collect();
    let v = Value::Obj(vec![(n::KEY_CHAINS.to_string(), Value::Arr(rows)), (n::KEY_FORMAT.to_string(), Value::Int(n::FORMAT_VERSION))]);
    n::Endpoints::from_json(&galeed::json::canon_bytes(&v)).map_err(|e| Trouble::text(Code::SettingsShape, String::from_utf8_lossy(&galeed::json::canon_bytes(&e.face()))))
}

pub fn basis_of(chain: u64, registry: &str, from_block: u64, to_block: u64, senders: &[String]) -> Value {
    let window = Value::Obj(vec![
        ("chainId".to_string(), Value::Int(chain)),
        ("fromBlock".to_string(), Value::Int(from_block)),
        ("registries".to_string(), Value::Arr(vec![Value::Str(registry.to_string())])),
        ("senders".to_string(), Value::Arr(senders.iter().map(|s| Value::Str(s.clone())).collect())),
        ("toBlock".to_string(), Value::Int(to_block)),
    ]);
    Value::Obj(vec![("chains".to_string(), Value::Arr(vec![window]))])
}

pub fn scan(eps: &[Endpoint], basis: &Value) -> Result<galeed_scan::scan::Scanned, Trouble> {
    scan_from(eps, basis, &[])
}

pub fn scan_from(eps: &[Endpoint], basis: &Value, starts: &[(u64, u64)]) -> Result<galeed_scan::scan::Scanned, Trouble> {
    scan_from_kept(eps, basis, starts, None)
}

pub fn scan_kept(eps: &[Endpoint], basis: &Value, record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<galeed_scan::scan::Scanned, Trouble> {
    scan_from_kept(eps, basis, &[], record)
}

pub fn scan_from_kept(eps: &[Endpoint], basis: &Value, starts: &[(u64, u64)], record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<galeed_scan::scan::Scanned, Trouble> {
    if eps.is_empty() {
        return Err(Trouble::new(Code::NoEndpoint, Why::NoNodes));
    }
    let table = table_from(eps, starts)?;
    let nodes = galeed_chain::nodes::Nodes::live();
    let scanned = match record {
        Some(r) => galeed_scan::scan::scan_kept(&nodes, &table, basis, r),
        None => galeed_scan::scan::scan(&nodes, &table, basis),
    };
    scanned.map_err(|e| {
        use galeed_scan::scan::ScanError as E;
        let code = match &e {
            E::NoLabel => Code::AuditInput,
            E::NotBorne { who, .. } if !who.is_empty() => Code::Disagree,
            E::Unread { .. } | E::NotBorne { .. } => Code::Unreachable,
            E::ChainMismatch { .. } | E::OutsideBasis | E::ReceiptUnreadable { .. } | E::PastHead { .. } | E::Undeployed { .. } => Code::ScanRefused,
        };
        Trouble::text(code, String::from_utf8_lossy(&galeed::json::canon_bytes(&e.face())))
    })
}

pub fn to_heads(eps: &[Endpoint], basis: &Value) -> Result<Value, Trouble> {
    let Some(Value::Arr(chains)) = basis.member("chains") else { return Ok(basis.clone()) };
    let mut out = Vec::with_capacity(chains.len());
    for w in chains {
        let Value::Obj(m) = w else {
            out.push(w.clone());
            continue;
        };
        let chain = match w.member("chainId") {
            Some(Value::Int(c)) => *c,
            _ => {
                out.push(w.clone());
                continue;
            }
        };
        let head = head_now(eps, chain)?;
        let m: Vec<(String, Value)> = m
            .iter()
            .map(|(k, v)| match (k.as_str(), v) {
                ("toBlock", Value::Int(t)) => (k.clone(), Value::Int((*t).max(head))),
                _ => (k.clone(), v.clone()),
            })
            .collect();
        out.push(Value::Obj(m));
    }
    Ok(Value::Obj(vec![("chains".to_string(), Value::Arr(out))]))
}

pub fn head_now(eps: &[Endpoint], chain: u64) -> Result<u64, Trouble> {
    match galeed_chain::phase::landed_at(chain) {
        Some(b) => Ok(b),
        None => serving_head(eps, chain).map(|(h, _)| h),
    }
}

pub fn serving_head(eps: &[Endpoint], chain: u64) -> Result<(u64, usize), Trouble> {
    let (mine, _) = crate::node::serving(eps, chain)?;
    crate::node::head_block(&mine, chain)
}

pub fn serving_time(eps: &[Endpoint], chain: u64) -> Result<(u64, u64, usize), Trouble> {
    let (mine, _) = crate::node::serving(eps, chain)?;
    crate::node::head_time(&mine, chain)
}

pub fn anchors(eps: &[Endpoint], chain: u64, registry: &str, from_block: u64, to_block: u64, senders: &[String]) -> Result<Value, Trouble> {
    scan(eps, &basis_of(chain, registry, from_block, to_block, senders)).map(|s| s.fragment)
}

pub fn breaks(pile: &[Vec<u8>]) -> Vec<String> {
    let mut roots: Vec<String> = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).filter(|e| e.seq == 0).map(|e| e.author.clone()).collect();
    roots.sort();
    roots.dedup();
    let [root] = roots.as_slice() else { return Vec::new() };
    let walked = galeed::draft::walk(root, pile.iter().map(Vec::as_slice));
    let mut names: Vec<String> = walked
        .findings
        .iter()
        .filter(|f| f.get("hard") == Some(&Value::Bool(true)))
        .filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    names.sort();
    names.dedup();
    names
}


#[cfg(test)]
mod head_tests {
    use super::*;

    #[test]
    fn the_window_is_pushed_to_the_head_the_scan_reads_in_this_round() {
        let basis = galeed::json::read_open(br#"{"chains":[{"chainId":1,"fromBlock":0,"registries":[],"senders":[],"toBlock":3}]}"#).unwrap();
        assert!(head_now(&[], 1).is_err(), "轮外照问节点,无节点即拒");
        let _round = galeed_chain::phase::open();
        galeed_chain::phase::landed(1, 9);
        assert_eq!(head_now(&[], 1).ok(), Some(9), "本轮落过块,链头即那一块,不问节点");
        let pushed = to_heads(&[], &basis).expect("推到本轮链头");
        assert_eq!(pushed.member("chains").and_then(|c| match c { Value::Arr(a) => a.first().cloned(), _ => None }).and_then(|w| w.member("toBlock").cloned()), Some(Value::Int(9)));
    }
}

#[cfg(test)]
mod broken_tests {
    use super::*;

    #[test]
    fn a_broken_chain_is_refused_as_broken_and_never_counted_behind() {
        let fixture = galeed::json::read_open(include_bytes!("../../galeed-scan/testdata/registry-anchor.json")).unwrap();
        let fragment = fixture.get("expected").and_then(Value::as_str).and_then(|t| galeed::json::read_open(t.as_bytes())).expect("fixture 01's expected fragment");
        let sender = match fragment.get("anchors") {
            Some(Value::Arr(a)) => a.first().and_then(|x| x.get("sender")).and_then(Value::as_str).unwrap().to_string(),
            _ => panic!("fixture 01 carries an anchor"),
        };
        let quiet = Value::Obj(vec![("anchors".into(), Value::Arr(Vec::new())), ("basis".into(), fragment.get("basis").cloned().unwrap())]);
        let (on, missing) = behind(&[], &quiet, Some(&sender), &[]).expect("an empty window reads");
        assert_eq!((on.len(), missing.len()), (0, 0), "空窗:链上无条、无缺");
        let refused = behind(&[], &fragment, Some(&sender), &[]).expect_err("断链即拒");
        assert_eq!(refused.code, Code::Broken, "以断链之名拒,不读成别处有更新");
    }
}
