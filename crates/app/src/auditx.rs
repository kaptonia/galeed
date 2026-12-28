use crate::chainx::Endpoint;
use crate::fault::{Fault, Known};
use crate::home::Home;
use galeed::json::Value;
use galeed::tokens::Key;
use galeed_chain::input;

pub fn complete() -> &'static str {
    galeed::tokens::Label::Complete.as_str()
}

pub fn whole(label: &str, asked: usize, unanswered: &[String]) -> bool {
    galeed_send::keep::whole(label, asked, !unanswered.is_empty())
}

pub struct Verdict {
    pub label: String,
    pub complete: bool,
    pub report: Value,
    pub entries: usize,
    pub unanswered: Vec<String>,
    pub unproven: Vec<galeed_send::Why>,
    pub asked: usize,
    pub single_source: bool,
    pub fragment: Value,
    pub root: String,
}

impl Verdict {
    pub fn tag(&self) -> galeed::tokens::Label {
        galeed::tokens::Label::ALL
            .into_iter()
            .find(|l| l.as_str() == self.label)
            .unwrap_or(galeed::tokens::Label::NoLabel)
    }

    pub fn broken(&self) -> bool {
        self.tag() == galeed::tokens::Label::BrokenChain
    }

    pub fn lacks_anchored(&self) -> bool {
        !rows_of(&self.report, Key::Missing).is_empty()
    }
}

pub const ITEMS: [Key; 13] = [
    Key::Root,
    Key::Basis,
    Key::Entries,
    Key::Findings,
    Key::Missing,
    Key::Anchored,
    Key::Excluded,
    Key::UnknownType,
    Key::Malformed,
    Key::Unproven,
    Key::Void,
    Key::Discarded,
    Key::LabelKey,
];

pub struct Item {
    pub key: &'static str,
    pub count: Option<usize>,
    pub said: String,
}

pub fn items(report: &Value) -> Vec<Item> {
    ITEMS
        .into_iter()
        .map(|k| {
            let name = k.as_str();
            match member(report, name) {
                Some(Value::Arr(a)) => Item { key: name, count: Some(a.len()), said: String::new() },
                Some(Value::Str(s)) => Item { key: name, count: None, said: s.clone() },
                Some(Value::Int(n)) => Item { key: name, count: None, said: n.to_string() },
                Some(Value::Obj(m)) => Item { key: name, count: Some(m.len()), said: String::new() },
                Some(other) => Item { key: name, count: None, said: format!("{other:?}") },
                None => Item { key: name, count: None, said: String::new() },
            }
        })
        .collect()
}

pub fn rows_of(report: &Value, k: Key) -> Vec<Value> {
    rows_in(report, k).to_vec()
}

pub fn rows_in(report: &Value, k: Key) -> &[Value] {
    match member(report, k.as_str()) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

pub fn same_but_height(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Obj(x), Value::Obj(y)) => x.len() == y.len() && x.iter().zip(y).all(|((k, v), (l, w))| k == l && (k == "toBlock" || same_but_height(v, w))),
        (Value::Arr(x), Value::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_but_height(v, w)),
        _ => a == b,
    }
}

fn member<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, x)| x),
        _ => None,
    }
}

pub fn held_on(report: &Value, chain: u64, id: &str, by: &str) -> bool {
    if anchored_on(report, chain).contains(&id.to_ascii_lowercase()) {
        return true;
    }
    let text = |row: &Value, k: &str| member(row, k).and_then(|v| v.as_str()).map(str::to_ascii_lowercase);
    matches!(member(report, "discarded"), Some(Value::Arr(rows)) if rows.iter().any(|r| {
        (chain == 0 || matches!(member(r, "chainId"), Some(Value::Int(c)) if *c == chain))
            && text(r, "hash").as_deref() == Some(id.to_ascii_lowercase().as_str())
            && text(r, "sender").as_deref() == Some(by.to_ascii_lowercase().as_str())
    }))
}

pub fn anchored_on(report: &Value, chain: u64) -> std::collections::BTreeSet<String> {
    let on = |row: &Value| matches!(member(row, "anchors"), Some(Value::Arr(rs)) if rs.iter().any(|r| matches!(member(r, "chainId"), Some(Value::Int(c)) if chain == 0 || *c == chain)));
    let mut out = std::collections::BTreeSet::new();
    let mut take = |rows: &[Value]| {
        for r in rows.iter().filter(|r| on(r)) {
            if let Some(id) = member(r, "entry_id").and_then(|v| v.as_str()) {
                out.insert(id.to_ascii_lowercase());
            }
        }
    };
    if let Some(Value::Arr(rows)) = member(report, "anchored") {
        take(rows);
    }
    if let Some(Value::Arr(rows)) = member(report, "continues").and_then(|c| member(c, "report")).and_then(|r| member(r, "anchored")) {
        take(rows);
    }
    out
}

fn empty_basis() -> Value {
    Value::Obj(vec![("chains".to_string(), Value::Arr(Vec::new()))])
}

pub fn root_of(items: &[Vec<u8>]) -> Result<String, Fault> {
    let mut found: Vec<String> = Vec::new();
    for b in items {
        if let Ok(e) = galeed::entry::check(b) {
            if e.seq == 0 {
                found.push(e.author.clone());
            }
        }
    }
    found.sort();
    found.dedup();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(Fault::known(Known::NoGenesis, crate::lang::both_of(|| crate::fault::spoken(crate::fault::translate(Known::NoGenesis))))),
        n => Err(Fault::known(Known::ForkedRoot, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail079, &[&(n).to_string()])))),
    }
}

pub fn ledger_of(items: &[Vec<u8>], want: &str, author: &str) -> Option<Vec<Vec<u8>>> {
    let entries: Vec<galeed::entry::Entry> = items.iter().filter_map(|b| galeed::entry::check(b).ok()).collect();
    let by_id: std::collections::HashMap<String, &galeed::entry::Entry> = entries.iter().map(|e| (e.id_hex(), e)).collect();
    let head_of = |e: &galeed::entry::Entry| -> String {
        let mut at = e;
        for _ in 0..=entries.len() {
            match at.prev.as_ref().and_then(|p| by_id.get(p)) {
                Some(up) => at = up,
                None => break,
            }
        }
        at.id_hex()
    };
    let mut books: Vec<(String, Vec<Vec<u8>>)> = Vec::new();
    for e in &entries {
        let h = head_of(e);
        match books.iter_mut().find(|(k, _)| *k == h) {
            Some((_, v)) => v.push(e.bytes.clone()),
            None => books.push((h, vec![e.bytes.clone()])),
        }
    }
    let holds = |v: &Vec<Vec<u8>>| v.iter().any(|b| galeed::hexform::encode(&galeed::entry::entry_id(b)).eq_ignore_ascii_case(want));
    if let Some((_, v)) = books.iter().find(|(_, v)| holds(v)) {
        return Some(v.clone());
    }
    books.into_iter().find(|(_, v)| senders_of(v).iter().any(|a| a.eq_ignore_ascii_case(author))).map(|(_, v)| v)
}

pub fn offline(home: &Home) -> Result<Verdict, Fault> {
    let ledger = home.ledger()?;
    let pile = ledger
        .pile()?;
    drafted(&pile.items)
}

pub fn offline_items(items: &[Vec<u8>]) -> Result<Verdict, Fault> {
    drafted(items)
}

fn drafted(items: &[Vec<u8>]) -> Result<Verdict, Fault> {
    let root = root_of(items)?;
    let walked = galeed::draft::walk(&root, items.iter().map(Vec::as_slice));
    Ok(Verdict {
        complete: walked.clean(),
        label: crate::audit::draft_label(&walked).to_string(),
        report: Value::Obj(vec![
            (Key::Entries.as_str().to_string(), Value::Int(walked.entries as u64)),
            (Key::Findings.as_str().to_string(), Value::Arr(walked.findings)),
        ]),
        entries: items.len(),
        root,
        unanswered: Vec::new(),
        unproven: Vec::new(),
        asked: 0,
        single_source: false,
        fragment: empty_fragment(),
    })
}

pub fn ask_from(
    items: &[Vec<u8>],
    fragment: &Value,
    unanswered: Vec<String>,
    asked: usize,
    single_source: bool,
) -> Result<Verdict, Fault> {
    let root = root_of(items)?;
    let assembled = input_of(items, fragment)?;
    let report = galeed::audit::read_input(&assembled).map(|i| galeed::audit::audit(&i)).unwrap_or_else(galeed::audit::no_label);
    let label = match member(&report, Key::LabelKey.as_str()) {
        Some(Value::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let entries = match member(&report, Key::Entries.as_str()) {
        Some(Value::Int(n)) => *n as usize,
        _ => 0,
    };
    Ok(Verdict {
        complete: label == complete(),
        label,
        report,
        entries,
        root,
        unanswered,
        unproven: Vec::new(),
        asked,
        single_source,
        fragment: fragment.clone(),
    })
}

pub fn basis_said(fragment: &Value) -> String {
    let chains = match member(fragment, "basis").and_then(|b| member(b, "chains")) {
        Some(Value::Arr(c)) => c.clone(),
        _ => Vec::new(),
    };
    let int = |v: &Value, k: &str| match member(v, k) {
        Some(Value::Int(n)) => n.to_string(),
        _ => "?".to_string(),
    };
    let windows: Vec<String> = chains.iter().map(|c| crate::lang::fill3(crate::lang::Key::BasisChainWindow, &int(c, "chainId"), &int(c, "fromBlock"), &int(c, "toBlock"))).collect();
    crate::lang::fill1(crate::lang::Key::BasisSaid, &if windows.is_empty() { "—".to_string() } else { windows.join(" · ") })
}

pub fn input_of(items: &[Vec<u8>], fragment: &Value) -> Result<Value, Fault> {
    let root = root_of(items)?;
    let input = input::assemble(fragment, &root)
        .ok_or_else(|| Fault::known(Known::AuditInput, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail080).to_string())))?;
    if let Err(t) = galeed::json::parse(&galeed::json::canon_bytes(&input)) {
        return Err(Fault::known(Known::AuditInput, crate::lang::both_of(|| format!("{} · {t:?}", crate::lang::t(crate::lang::Key::Tail081)))));
    }
    Ok(input)
}

pub fn empty_fragment() -> Value {
    Value::Obj(vec![("anchors".to_string(), Value::Arr(Vec::new())), ("basis".to_string(), empty_basis())])
}


pub fn senders_of(items: &[Vec<u8>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in items {
        let Ok(e) = galeed::entry::check(b) else { continue };
        out.push(e.author.clone());
        if e.kind == galeed::tokens::EntryType::Succession {
            if let Value::Obj(m) = &e.body {
                if let Some((_, Value::Str(to))) = m.iter().find(|(k, _)| k == "to") {
                    out.push(to.clone());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facts {
    Bare,
}

pub struct Agreed {
    pub fragment: Value,
    pub unanswered: Vec<String>,
    pub unproven: Vec<galeed_send::Why>,
    pub asked: usize,
    pub single_source: bool,
}

pub enum Scan {
    Basis(Agreed),
    NoLabel { report: Value, unanswered: Vec<String>, asked: usize },
}

pub fn scan_agreed_bytes_picked(eps: &[Endpoint], basis_bytes: &[u8], facts: Facts, pick: &galeed_chain::scan::Pick) -> Result<Scan, Fault> {
    crate::chainx::speak();
    let got = match facts {
        Facts::Bare => galeed_send::agree::scan_picked(eps, basis_bytes, &galeed_send::Bare, pick),
    }?;
    let said = |w: &[galeed_send::Why]| w.iter().map(crate::chainx::said_of).collect::<Vec<String>>();
    Ok(match got {
        galeed_send::agree::Scan::Basis(a) => Scan::Basis(Agreed { fragment: galeed_chain::form::own(a.fragment), unanswered: if a.partial { said(&a.unanswered) } else { Vec::new() }, unproven: a.unproven, asked: a.asked, single_source: a.single_source }),
        galeed_send::agree::Scan::NoLabel { report, unanswered, asked } => Scan::NoLabel { report: galeed_chain::form::own(report), unanswered: said(&unanswered), asked },
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pen {
    Granted,
    Held(PenWhy),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PenWhy {
    Unread,
    Offline,
    Partial,
    Unproven,
    Gaps,
    Broken,
    NoLabel,
    Failed(&'static str),
}

impl PenWhy {
    pub fn sentence(self) -> String {
        use crate::lang::{fill1, t, Key};
        match self {
            PenWhy::Unread => t(Key::PenWhyUnread).to_string(),
            PenWhy::Offline => t(Key::PenWhyOffline).to_string(),
            PenWhy::Partial => t(Key::PenWhyPartial).to_string(),
            PenWhy::Unproven => t(Key::PenWhyUnproven).to_string(),
            PenWhy::Gaps => t(Key::PenWhyGaps).to_string(),
            PenWhy::Broken => t(Key::PenWhyBroken).to_string(),
            PenWhy::NoLabel => t(Key::PenWhyNoLabel).to_string(),
            PenWhy::Failed(code) => fill1(Key::PenWhyFailed, code),
        }
    }
}

impl Pen {
    pub fn as_str(self) -> &'static str {
        match self {
            Pen::Granted => "granted",
            Pen::Held(_) => "held",
        }
    }

    pub fn writable(self) -> bool {
        matches!(self, Pen::Granted)
    }
}

pub fn pen_after(label: &str, asked: usize, unanswered: &[String]) -> Pen {
    use galeed::tokens::Label;
    if asked == 0 {
        return Pen::Held(PenWhy::Offline);
    }
    if !unanswered.is_empty() {
        return Pen::Held(PenWhy::Partial);
    }
    match label {
        l if l == Label::Complete.as_str() => Pen::Granted,
        l if l == Label::Unproven.as_str() => Pen::Held(PenWhy::Unproven),
        l if l == Label::Gaps.as_str() => Pen::Held(PenWhy::Gaps),
        l if l == Label::BrokenChain.as_str() => Pen::Held(PenWhy::Broken),
        _ => Pen::Held(PenWhy::NoLabel),
    }
}


#[cfg(test)]
mod pen_tests {
    use super::*;

    #[test]
    fn only_a_whole_online_complete_releases_the_pen() {
        use galeed::tokens::Label;
        let c = Label::Complete.as_str();
        assert_eq!(pen_after(c, 2, &[]), Pen::Granted);
        assert_eq!(pen_after("", 0, &[]), Pen::Held(PenWhy::Offline), "the offline reconciliation asks no node");
        assert_eq!(pen_after(c, 0, &[]), Pen::Held(PenWhy::Offline));
        assert_eq!(pen_after(c, 2, &["n".into()]), Pen::Held(PenWhy::Partial));
        assert_eq!(pen_after(Label::Unproven.as_str(), 2, &[]), Pen::Held(PenWhy::Unproven));
        assert_eq!(pen_after(Label::Gaps.as_str(), 2, &[]), Pen::Held(PenWhy::Gaps));
        assert_eq!(pen_after(Label::BrokenChain.as_str(), 2, &[]), Pen::Held(PenWhy::Broken));
        assert_eq!(pen_after("", 2, &[]), Pen::Held(PenWhy::NoLabel));
    }
}


#[cfg(test)]
mod no_root_words {
    #[test]
    fn a_ledger_with_no_creation_entry_is_said_in_both_languages_by_the_one_table() {
        let f = super::root_of(&[]).expect_err("no root");
        let (zh, en) = crate::fault::translate(crate::fault::Known::NoGenesis);
        assert_eq!((f.tail_in(crate::lang::Lang::Zh), f.tail_in(crate::lang::Lang::En)), (zh, en), "the words of the one table, in each language");
        assert!(!f.tail_in(crate::lang::Lang::Zh).contains("创世"), "the word the first page never shows is not said");
    }
}
