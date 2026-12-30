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

pub fn owed_on(eps: &[Endpoint], chain: u64, registry: &[u8; 20], from_block: u64, pile: &[Vec<u8>]) -> Result<crate::keep::Owed, Trouble> {
    let unread = |unanswered: Vec<Why>| Trouble::new(Code::ScanRefused, Why::Scan { unanswered, refused: Vec::new() });
    let no_label = || unread(vec![Why::Text(galeed::audit::NO_LABEL.to_string())]);
    let (head, _) = crate::node::head_block(eps, chain)?;
    let senders = crate::gate::lineage(pile, None, None);
    let basis = basis_of(chain, &galeed::hexform::encode(registry), from_block, head.max(from_block), &senders);
    let scanned = scan_with_words(eps, &basis)?;
    let root = pile.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author).ok_or_else(no_label)?;
    let input = galeed_chain::input::assemble(&scanned.fragment, &galeed::hexform::prefixed(root.trim().trim_start_matches("0x"))).ok_or_else(no_label)?;
    let report = galeed::audit::read_input(&input).map(|i| galeed::audit::audit(&i)).ok_or_else(no_label)?;
    let label = report.get("label").and_then(Value::as_str).unwrap_or_default();
    if !crate::keep::whole(label, crate::node::places(eps), !scanned.silent.is_empty()) {
        let label = if label.is_empty() { galeed::audit::NO_LABEL } else { label };
        return Err(unread(std::iter::once(Why::Text(label.to_string())).chain(scanned.silent.iter().map(|s| Why::Text(s.clone()))).collect()));
    }
    Ok(owed_of(&report, pile))
}

pub fn owed_of(report: &Value, pile: &[Vec<u8>]) -> crate::keep::Owed {
    let bare = |h: &str| h.trim().trim_start_matches("0x").to_ascii_lowercase();
    let ids = |k: &str, field: &str| -> Vec<String> {
        match report.get(k) {
            Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get(field).and_then(Value::as_str)).map(bare).collect(),
            _ => Vec::new(),
        }
    };
    let counted = ids("anchored", "entry_id");
    let unproven = ids("unproven", "hash");
    let not_owed: Vec<String> = signed_after_hand_off(pile).iter().map(|h| bare(h)).collect();
    let (mut entries, mut unanchored) = (Vec::new(), Vec::new());
    for id in pile.iter().filter_map(|b| galeed::entry::check(b).ok()).map(|e| e.id_hex().to_ascii_lowercase()) {
        let b = bare(&id);
        if counted.contains(&b) {
            entries.push(id);
        } else if !unproven.contains(&b) && !not_owed.contains(&b) {
            unanchored.push(id.clone());
            entries.push(id);
        }
    }
    let complete = report.get("label").and_then(Value::as_str) == Some(galeed::audit::LABEL_COMPLETE);
    crate::keep::Owed { entries, unanchored, complete }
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

pub fn merged(fragments: &[Value]) -> Value {
    if let [one] = fragments {
        return one.clone();
    }
    let (mut anchors, mut chains) = (Vec::new(), Vec::new());
    for f in fragments {
        if let Some(Value::Arr(a)) = f.get("anchors") {
            anchors.extend(a.iter().cloned());
        }
        if let Some(Value::Arr(c)) = f.get("basis").and_then(|b| b.get("chains")) {
            chains.extend(c.iter().cloned());
        }
    }
    let at = |w: &Value, k: &str| match w.get(k) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    chains.sort_by_key(|w| (at(w, "chainId"), at(w, "fromBlock")));
    let mut basis = match fragments.first().and_then(|f| f.get("basis")) {
        Some(Value::Obj(m)) => m.clone(),
        _ => Vec::new(),
    };
    basis.retain(|(k, _)| k != "chains");
    basis.push(("chains".to_string(), Value::Arr(chains)));
    basis.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = match fragments.first() {
        Some(Value::Obj(m)) => m.clone(),
        _ => Vec::new(),
    };
    out.retain(|(k, _)| k != "anchors" && k != "basis");
    out.push(("anchors".to_string(), Value::Arr(anchors)));
    out.push(("basis".to_string(), Value::Obj(basis)));
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(out)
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

pub fn basis_on(basis: &Value, keep: &[u64]) -> Value {
    let Value::Obj(m) = basis else { return basis.clone() };
    let at = |w: &Value| match w.get("chainId") {
        Some(Value::Int(c)) => Some(*c),
        _ => None,
    };
    Value::Obj(m.iter().map(|(k, v)| match (k.as_str(), v) {
        ("chains", Value::Arr(ws)) => (k.clone(), Value::Arr(ws.iter().filter(|w| at(w).is_none_or(|c| keep.contains(&c))).cloned().collect())),
        _ => (k.clone(), v.clone()),
    }).collect())
}

pub fn chains_in(basis: &Value) -> Vec<u64> {
    let Some(Value::Arr(ws)) = basis.get("chains") else { return Vec::new() };
    let mut out: Vec<u64> = ws.iter().filter_map(|w| w.get("chainId").and_then(Value::as_int)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

pub fn widened(own: &Value, also: &Value) -> Value {
    let list = |v: &Value, k: &str| match v.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let same = |a: &Value, b: &Value| match (a.as_str(), b.as_str()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => a == b,
    };
    let windows = list(own, "chains").into_iter().map(|w| {
        let theirs = w.get("chainId").and_then(Value::as_int).map(|c| list(&basis_on(also, &[c]), "chains")).unwrap_or_default();
        let Value::Obj(m) = &w else { return w };
        Value::Obj(m.iter().map(|(k, v)| {
            if !matches!(k.as_str(), "registries" | "senders") {
                return (k.clone(), v.clone());
            }
            let mut all = list(&w, k);
            for x in theirs.iter().flat_map(|t| list(t, k)) {
                if !all.iter().any(|y| same(y, &x)) {
                    all.push(x);
                }
            }
            all.sort_by_key(|x| (x.as_str().is_none(), galeed::json::canon_bytes(x)));
            (k.clone(), Value::Arr(all))
        }).collect())
    });
    Value::Obj(vec![("chains".to_string(), Value::Arr(windows.collect()))])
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
    scanned(eps, basis, starts, record)?.map_err(|e| scan_trouble(&e))
}

fn scanned(eps: &[Endpoint], basis: &Value, starts: &[(u64, u64)], record: Option<&dyn galeed_chain::endpoints::Record>) -> Result<Result<galeed_scan::scan::Scanned, galeed_scan::scan::ScanError>, Trouble> {
    if eps.is_empty() {
        return Err(Trouble::new(Code::NoEndpoint, Why::NoNodes));
    }
    let table = table_from(eps, starts)?;
    let nodes = galeed_chain::nodes::Nodes::live();
    Ok(match record {
        Some(r) => galeed_scan::scan::scan_kept(&nodes, &table, basis, r),
        None => galeed_scan::scan::scan(&nodes, &table, basis),
    })
}

fn scan_trouble(e: &galeed_scan::scan::ScanError) -> Trouble {
    use galeed_scan::scan::ScanError as E;
    let code = match e {
        E::NoLabel => Code::AuditInput,
        E::NotBorne { who, .. } if !who.is_empty() => Code::Disagree,
        E::Unread { .. } | E::NotBorne { .. } | E::ReceiptUnreadable { .. } => Code::Unreachable,
        E::ChainMismatch { .. } | E::OutsideBasis | E::PastHead { .. } | E::Undeployed { .. } => Code::ScanRefused,
    };
    Trouble::text(code, String::from_utf8_lossy(&galeed::json::canon_bytes(&e.face())))
}

pub fn scan_with_words(eps: &[Endpoint], basis: &Value) -> Result<galeed_scan::scan::Scanned, Trouble> {
    scanned(eps, basis, &[], None)?.map_err(|e| {
        let t = scan_trouble(&e);
        let galeed_scan::scan::ScanError::NotBorne { unread, .. } = &e else { return t };
        if unread.is_empty() {
            return t;
        }
        let words = unread.iter().map(|(node, said)| Why::Text(format!("{node}: {said}")));
        Trouble::new(t.code, Why::Each(std::iter::once(t.why).chain(words).collect()))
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
mod merged_tests {
    use super::*;

    const ROOT: &str = "0x7fe75e5a18999ebc3e9a6fc22ed5e90f76d51592";
    const REGISTRY: &str = "0x2279b7a0a67db372996a5fab50d91eaa73d2ebe6";

    fn window(chain: u64, head: u64) -> Value {
        match basis_of(chain, REGISTRY, 0, head, &[ROOT.to_string()]).get("chains") {
            Some(Value::Arr(a)) => a[0].clone(),
            _ => Value::Null,
        }
    }

    fn fragment(windows: Vec<Value>) -> Value {
        Value::Obj(vec![("anchors".into(), Value::Arr(Vec::new())), ("basis".into(), Value::Obj(vec![("chains".into(), Value::Arr(windows))]))])
    }

    fn windows(v: &Value) -> Vec<u64> {
        match v.get("basis").and_then(|b| b.get("chains")) {
            Some(Value::Arr(a)) => a.iter().filter_map(|w| w.get("chainId").and_then(Value::as_int)).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_home_whose_root_chain_id_is_above_its_added_chain_reads_one_basis_the_core_takes() {
        let (root_lane, added) = (fragment(vec![window(424_243, 11)]), fragment(vec![window(31_337, 10)]));
        let as_read = fragment(vec![window(424_243, 11), window(31_337, 10)]);
        assert!(galeed_chain::input::assemble(&as_read, ROOT).is_none(), "写入链在先、链号降序的窗口,冻结核不收");
        for lanes in [vec![root_lane.clone(), added.clone()], vec![added, root_lane]] {
            let one = merged(&lanes);
            assert_eq!(windows(&one), vec![31_337, 424_243], "窗口按链号升序,与各链读回的先后无关");
            assert!(galeed_chain::input::assemble(&one, ROOT).is_some(), "拼成的审计输入冻结核收");
            let (on, missing) = behind(&[], &one, Some(ROOT), &[]).expect("两链的家读得成,不报 NO_LABEL");
            assert_eq!((on.len(), missing.len()), (0, 0), "添的链上一条锚也没有");
        }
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

#[cfg(test)]
mod owed_tests {
    use super::*;
    use crate::keep::caught_up;
    use crate::batch::tests::Told;
    use crate::{Code, End, Trouble};
    use galeed_seal::queue::Queue;

    const KEY: [u8; 32] = [0x3c; 32];

    struct Pile(std::cell::RefCell<Queue>, Vec<Vec<u8>>);

    impl End for Pile {
        type Fail = Told;
        fn code_of(f: &Told) -> Option<String> {
            Some(f.0.code.as_str().to_string())
        }
        fn put_out(f: Told, _tx: &str) -> Told {
            f
        }
        fn read_queue(&self) -> Result<Queue, Told> {
            Ok(self.0.borrow().clone())
        }
        fn write_queue(&self, q: &Queue) -> Result<(), Told> {
            *self.0.borrow_mut() = q.clone();
            Ok(())
        }
        fn pile(&self) -> Result<Vec<Vec<u8>>, Told> {
            Ok(self.1.clone())
        }
        fn behind(&self, lacks: &[String]) -> Told {
            Told(Trouble::text(Code::NewerElsewhere, lacks.len().to_string()))
        }
        fn unread(&self, f: Told) -> Told {
            f
        }
        fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Told> {
            Ok(None)
        }
        fn lift(&self) -> Result<(), Told> {
            Ok(())
        }
        fn machine(&self) -> Result<std::path::PathBuf, Told> {
            Ok(std::path::PathBuf::new())
        }
    }

    fn entry(typ: &str, seq: u64, prev: Option<&[u8]>, body: Value) -> Vec<u8> {
        let key = galeed::cryptox::Privkey::from_bytes(&KEY).expect("a key");
        let author = galeed::hexform::encode(&key.address());
        let prev = prev.map(|p| galeed::hexform::encode(&galeed::cryptox::sha256(p)));
        galeed::envelope::assemble(&author, typ, seq, prev.as_deref(), body, |unsigned| galeed::sign::sign_as(&key, unsigned, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| galeed::hexform::encode(&s.sig)))
            .expect("signed")
            .expect("canonical")
    }

    fn id(b: &[u8]) -> String {
        galeed::hexform::encode(&galeed::cryptox::sha256(b))
    }

    fn rows(k: &str, ids: &[String]) -> (String, Value) {
        (k.to_string(), Value::Arr(ids.iter().map(|i| Value::Obj(vec![(k.replace("anchored", "entry_id").replace("unproven", "hash"), Value::Str(i.clone()))])).collect()))
    }

    #[test]
    fn an_entry_put_on_chain_outside_the_queue_is_recorded_on_chain_and_never_queued_whichever_way_the_reading_spells_its_id() {
        let g = entry(galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("works".into()))]));
        let a = entry(galeed::body::ANNOTATION, 1, Some(&g), Value::Obj(vec![("note_md".into(), Value::Str("direct".into()))]));
        let u = entry(galeed::body::ANNOTATION, 2, Some(&a), Value::Obj(vec![("note_md".into(), Value::Str("unproven".into()))]));
        let fresh = entry(galeed::body::ANNOTATION, 3, Some(&u), Value::Obj(vec![("note_md".into(), Value::Str("owed".into()))]));
        let pile = vec![g.clone(), a.clone(), u.clone(), fresh.clone()];
        let spellings: [fn(&str) -> String; 2] = [|s| s.to_string(), |s| s.trim_start_matches("0x").to_ascii_uppercase()];
        for spell in spellings {
            let report = Value::Obj(vec![rows("anchored", &[spell(&id(&g)), spell(&id(&a))]), rows("unproven", &[spell(&id(&u))]), ("label".into(), Value::Str(galeed::audit::LABEL_COMPLETE.into()))]);
            let owed = owed_of(&report, &pile);
            assert_eq!(owed.unanchored, vec![id(&fresh)], "只有链上没有的那一条欠着,号照条目号原形");
            assert_eq!(owed.entries, vec![id(&g), id(&a), id(&fresh)], "链上有的与欠着的,同一写法");
            assert!(owed.complete);
            let end = Pile(std::cell::RefCell::new(Queue { chain: 7, ..Queue::default() }), pile.clone());
            let (q, _) = caught_up(&end, 7, &[], 1, &[], |_| Ok(owed.clone())).expect("queue");
            assert_eq!(q.items.iter().map(|x| x.id.clone()).collect::<Vec<_>>(), vec![id(&fresh)], "队里只进欠着的那一条");
            assert!(q.anchored.iter().any(|(x, c)| *x == id(&g) && *c == 7) && q.anchored.iter().any(|(x, c)| *x == id(&a) && *c == 7), "队外上过链的记已上链");
            assert!(!q.has(&id(&u)), "链上见了而未证的不入队");
        }
    }

    #[test]
    fn a_scan_up_to_the_head_just_read_is_not_past_the_head_when_the_next_answer_is_one_block_lower() {
        use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
        static ASKED: AtomicU64 = AtomicU64::new(0);
        fn answer(m: &str) -> Option<&'static str> {
            match m {
                "eth_chainId" => Some("\"0x7a69\""),
                "eth_blockNumber" => Some(if ASKED.fetch_add(1, SeqCst) == 0 { "\"0x40\"" } else { "\"0x3f\"" }),
                "eth_getLogs" => Some("[]"),
                _ => None,
            }
        }
        let eps = vec![Endpoint { chain: 31_337, url: crate::batch::tests::rpc_node(answer) }];
        let (head, _) = crate::node::head_block(&eps, 31_337).expect("the head");
        assert_eq!(head, 0x40);
        let registry = format!("0x{}", "11".repeat(20));
        let up_to = |to: u64| scan(&eps, &basis_of(31_337, &registry, 0, to, &[format!("0x{}", "22".repeat(20))])).map(|_| ()).map_err(|t| t.code);
        assert_eq!(up_to(head), Ok(()), "victim: a judge refused SCAN_REFUSED while anchoring because two nodes stood one block apart");
        assert_eq!(up_to(head + 1), Err(Code::ScanRefused), "a range no node has reached is still refused");
    }
}
