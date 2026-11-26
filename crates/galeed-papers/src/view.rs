use std::collections::{BTreeMap, BTreeSet};

use galeed::audit::{self, Input};
use galeed::envelope;
use galeed::json::Value;

use crate::literals;

pub struct Entry {
    pub id: String,
    pub seq: u64,
    pub judge: String,
    pub prev: Option<String>,
    pub entry_type: String,
    pub body: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub chain_id: u64,
    pub block_number: u64,
    pub block_timestamp: u64,
}

pub struct View {
    pub label: String,
    pub root: String,
    pub basis: Value,
    ledger: Vec<Entry>,
    lineage: BTreeSet<String>,
    disputed: BTreeSet<String>,
    anchors: BTreeMap<String, Vec<Anchor>>,
}

const K_SEQ: &str = "seq";
const K_JUDGE: &str = "judge";
const K_PREV: &str = "prev";
const K_ENTRY_TYPE: &str = "entryType";
const K_BODY: &str = "body";
const K_ENTRY_ID: &str = "entry_id";
const K_NAME: &str = "name";
const K_ANCHORS: &str = "anchors";
const K_CHAIN_ID: &str = "chainId";
const K_BLOCK_NUMBER: &str = "blockNumber";
const K_BLOCK_TIMESTAMP: &str = "blockTimestamp";

fn int(v: &Value, k: &str) -> u64 {
    match v.get(k) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    }
}

fn anchored_rows(report: &Value) -> BTreeMap<String, Vec<Anchor>> {
    let Some(Value::Arr(rows)) = report.get("anchored") else { return BTreeMap::new() };
    rows.iter()
        .filter_map(|r| {
            let id = r.get(K_ENTRY_ID)?.as_str()?.to_string();
            let anchors = match r.get(K_ANCHORS) {
                Some(Value::Arr(a)) => a.iter().map(|x| Anchor { chain_id: int(x, K_CHAIN_ID), block_number: int(x, K_BLOCK_NUMBER), block_timestamp: int(x, K_BLOCK_TIMESTAMP) }).collect(),
                _ => Vec::new(),
            };
            Some((id, anchors))
        })
        .collect()
}

fn in_ledger(anchors: &BTreeMap<String, Vec<Anchor>>, lineage: &BTreeSet<String>, id: &str, judge: &str) -> bool {
    let _ = (lineage, judge);
    anchors.contains_key(id)
}


impl View {
    pub fn of(input: &Input) -> View {
        let report = audit::audit(input);
        let mut accepted: Vec<(String, Value)> = Vec::new();
        for b in audit::carried(input) {
            if let Ok(e) = envelope::accept(b) {
                accepted.push((galeed::hexform::encode(&e.entry_id), e.value));
            }
        }
        let lineage = audit::lineage_of(input);
        let anchors = anchored_rows(&report);
        let ledger: Vec<Entry> = accepted
            .into_iter()
            .filter(|(id, v)| in_ledger(&anchors, &lineage, id, v.get(K_JUDGE).and_then(Value::as_str).unwrap_or_default()))
            .map(|(id, v)| Entry {
                id,
                seq: int(&v, K_SEQ),
                judge: v.get(K_JUDGE).and_then(Value::as_str).unwrap_or_default().to_string(),
                prev: v.get(K_PREV).and_then(Value::as_str).map(str::to_string),
                entry_type: v.get(K_ENTRY_TYPE).and_then(Value::as_str).unwrap_or_default().to_string(),
                body: v.get(K_BODY).cloned().unwrap_or(Value::Null),
            })
            .collect();
        let disputed = match report.get("findings") {
            Some(Value::Arr(a)) => a
                .iter()
                .filter(|f| f.get(K_NAME).and_then(Value::as_str) == Some(audit::AUTHORITY_MISMATCH))
                .filter_map(|f| f.get(K_ENTRY_ID).and_then(Value::as_str))
                .map(str::to_string)
                .collect(),
            _ => BTreeSet::new(),
        };
        View {
            label: report.get("label").and_then(Value::as_str).unwrap_or_default().to_string(),
            root: input.root.clone(),
            basis: input.basis.clone(),
            disputed,
            ledger,
            lineage,
            anchors,
        }
    }

    pub fn in_lineage(&self, addr: &str) -> bool {
        self.lineage.contains(addr)
    }

    pub fn ledger_empty(&self) -> bool {
        self.ledger.is_empty()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.ledger
    }

    pub fn dispatches_of(&self, note_id: &[u8; 32]) -> Vec<&Entry> {
        self.ledger
            .iter()
            .filter(|e| e.entry_type == literals::DISPATCH)
            .filter(|e| crate::doc::names(e.body.get(crate::doc::K_NOTE_HASH).and_then(Value::as_str).unwrap_or_default(), note_id))
            .collect()
    }

    pub fn disputed(&self, e: &Entry) -> bool {
        self.disputed.contains(&e.id)
    }

    pub fn anchors_of(&self, id: &str) -> &[Anchor] {
        self.anchors.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn bound(&self, id: &str) -> Vec<Anchor> {
        let ids: BTreeSet<&str> = self.ledger.iter().map(|e| e.id.as_str()).collect();
        let mut later: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for e in &self.ledger {
            if let Some(p) = e.prev.as_deref().filter(|p| ids.contains(p)) {
                later.entry(p).or_default().push(e.id.as_str());
            }
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut todo: Vec<&str> = ids.get(id).into_iter().copied().collect();
        let mut out = Vec::new();
        while let Some(at) = todo.pop() {
            if !seen.insert(at) {
                continue;
            }
            out.extend(self.anchors.get(at).into_iter().flatten().copied());
            todo.extend(later.get(at).into_iter().flatten().copied());
        }
        out
    }

    pub fn covering(&self) -> bool {
        let Some(Value::Arr(chains)) = self.basis.get(galeed::audit::BASIS_CHAINS) else { return false };
        if chains.is_empty() {
            return false;
        }
        let int = |v: &Value, k: &str| match v.get(k) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        fn list<'a>(v: &'a Value, k: &str) -> Option<Vec<&'a str>> {
            match v.get(k) {
                Some(Value::Arr(a)) => Some(a.iter().filter_map(Value::as_str).collect()),
                _ => None,
            }
        }
        fn registries(c: &Value) -> Option<usize> {
            match c.get("registries") {
                Some(Value::Arr(a)) => Some(a.iter().filter(|e| e.as_str().is_some() || (e.as_obj().is_some_and(|m| m.len() == 1) && e.get("codeHash").is_some())).count()),
                _ => None,
            }
        }
        let mut want: BTreeMap<u64, u64> = BTreeMap::new();
        for c in chains {
            let (Some(regs), Some(senders)) = (registries(c), list(c, "senders")) else { return false };
            if regs == 0 {
                return false;
            }
            let seat: BTreeSet<&str> = senders.into_iter().collect();
            if !self.lineage.iter().all(|a| seat.contains(a.as_str())) {
                return false;
            }
            let (Some(id), Some(from), Some(to)) = (int(c, "chainId"), int(c, "fromBlock"), int(c, "toBlock")) else { return false };
            if from != *want.get(&id).unwrap_or(&0) {
                return false;
            }
            match to.checked_add(1) {
                Some(x) => want.insert(id, x),
                None => return false,
            };
        }
        true
    }

}
