use crate::fault::{Fault, Known};
use crate::home::Home;
use galeed::json::Value;
use galeed::tokens::EntryType;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lamp {
    Anchored,
    Included,
    Submitted,
    Queued,
    Reverted,
    Refused,
    Landed,
    Deleted,
    LocalDeletion,
    Remembered,
    RememberedStale,
    ChainUnread,
}

impl Lamp {
    pub const ALL: [Lamp; 12] = [
        Lamp::Anchored,
        Lamp::Included,
        Lamp::Submitted,
        Lamp::Queued,
        Lamp::Reverted,
        Lamp::Refused,
        Lamp::Landed,
        Lamp::Deleted,
        Lamp::LocalDeletion,
        Lamp::Remembered,
        Lamp::RememberedStale,
        Lamp::ChainUnread,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Lamp::Anchored => "anchored",
            Lamp::Included => "included",
            Lamp::Submitted => "submitted",
            Lamp::Queued => "queued",
            Lamp::Reverted => "reverted",
            Lamp::Refused => "refused",
            Lamp::Landed => "landed",
            Lamp::Deleted => "deleted",
            Lamp::LocalDeletion => "local-deletion",
            Lamp::Remembered => "remembered",
            Lamp::RememberedStale => "remembered-stale",
            Lamp::ChainUnread => "chain-unread",
        }
    }

    pub fn confirmed(self) -> bool {
        matches!(self, Lamp::Anchored | Lamp::Remembered | Lamp::RememberedStale)
    }

    pub fn in_queue(self) -> bool {
        matches!(self, Lamp::Queued | Lamp::Submitted | Lamp::Reverted | Lamp::Refused)
    }

    pub fn local(self) -> bool {
        matches!(self, Lamp::Deleted | Lamp::LocalDeletion)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub seq: u64,
    pub kind: EntryType,
    pub id: String,
    pub prev: Option<String>,
    pub author: String,
    pub summary: String,
    pub lamp: Lamp,
    pub tx: Option<(u64, String)>,
    pub bytes: usize,
    pub work: Option<String>,
    pub facts: Facts,
    pub anchored_at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub note: Option<String>,
    pub mark: Option<String>,
    pub grantee: Option<String>,
    pub work: Option<String>,
    pub window: Option<(u64, u64)>,
    pub subject: Option<String>,
    pub count: Option<usize>,
    pub cosigned: bool,
    pub to: Option<String>,
    pub shape_ok: bool,
    pub raw_type: String,
}

pub fn facts(kind: EntryType, body: &Value) -> Facts {
    let note = |k: &str| text(body, k).map(|s| one_line(s, 48)).filter(|s| !s.is_empty());
    let mut f = Facts::default();
    match kind {
        EntryType::Genesis | EntryType::Resignation => f.note = note("statement_md"),
        EntryType::Amanah => {
            f.note = note("text_md");
            f.mark = int(body, "version").map(|v| v.to_string());
        }
        EntryType::Judgment => {
            f.note = note("verdict_md");
            f.subject = text(body, "amanah").map(|s| s.to_string());
        }
        EntryType::Succession => f.to = text(body, "to").map(|s| s.to_string()),
        EntryType::Migration => {
            f.note = note("statement_md");
            f.mark = text(body, "spec").map(|s| s.to_string());
        }
        EntryType::Annotation => {
            f.note = note(crate::entryx::NOTE_MD);
            f.subject = text(body, "subject").map(|s| s.to_string());
        }
        EntryType::Keybinding => f.mark = text(body, "recipient").map(|s| s.to_string()),
        EntryType::Other => {}
    }
    f
}

pub fn facts_of(e: &galeed::entry::Entry) -> Facts {
    let mut f = facts(e.kind, &e.body);
    f.raw_type = e.entry_type.clone();
    f
}

fn member<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, x)| x),
        _ => None,
    }
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    match member(v, k) {
        Some(Value::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn int(v: &Value, k: &str) -> Option<u64> {
    match member(v, k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

pub fn short(h: &str) -> String {
    if h.chars().count() <= 12 {
        return h.to_string();
    }
    format!("{}…", h.chars().take(12).collect::<String>())
}

pub fn work_of(kind: EntryType, body: &Value) -> Option<String> {
    let _ = (kind, body);
    None
}

pub fn summarize(kind: EntryType, body: &Value) -> String {
    let missing = "—".to_string();
    match kind {
        EntryType::Genesis => text(body, "statement_md").map(|s| one_line(s, 60)).unwrap_or(missing),
        EntryType::Amanah => {
            let v = int(body, "version").map(|v| v.to_string()).unwrap_or_else(|| "—".into());
            let l = text(body, "text_md").map(|s| one_line(s, 48)).unwrap_or_else(|| "—".into());
            format!("{v} · {l}")
        }
        EntryType::Judgment => {
            let a = text(body, "amanah").map(short).unwrap_or_else(|| "—".into());
            let l = text(body, "verdict_md").map(|s| one_line(s, 48)).unwrap_or_else(|| "—".into());
            format!("{a} · {l}")
        }
        EntryType::Resignation => {
            let c = text(body, "category").unwrap_or("—");
            let a = text(body, "amanah").map(short).unwrap_or_else(|| "—".into());
            format!("{c} · {a}")
        }
        EntryType::Succession => {
            let k = text(body, "kind").unwrap_or("—");
            let to = text(body, "to").map(short).unwrap_or_else(|| "—".into());
            format!("{k} · {to}")
        }
        EntryType::Migration => {
            let spec = text(body, "spec").unwrap_or("—");
            let l = text(body, "statement_md").map(|s| one_line(s, 48)).unwrap_or_else(|| "—".into());
            format!("{spec} · {l}")
        }
        EntryType::Annotation => match text(body, "subject") {
            Some(s) => short(s),
            None => text(body, crate::entryx::NOTE_MD).map(|s| one_line(s, 48)).unwrap_or(missing),
        },
        EntryType::Keybinding => text(body, "recipient").map(short).unwrap_or(missing),
        EntryType::Other => missing,
    }
}

fn one_line(s: &str, cap: usize) -> String {
    let one: String = s.lines().next().unwrap_or("").trim().to_string();
    if one.chars().count() <= cap {
        return one;
    }
    let cut: String = one.chars().take(cap).collect();
    format!("{cut}…")
}

pub fn anchored_of(report: &Value) -> Vec<(String, (u64, String))> {
    let mut out = Vec::new();
    let Some(Value::Arr(rows)) = member(report, galeed::tokens::Key::Anchored.as_str()) else {
        return out;
    };
    for r in rows {
        let Some(id) = text(r, galeed::tokens::Key::EntryId.as_str()) else { continue };
        let Some(Value::Arr(anchors)) = member(r, galeed::tokens::Key::Anchors.as_str()) else {
            continue;
        };
        let Some(first) = anchors.first() else { continue };
        let chain = int(first, galeed::tokens::Key::ChainId.as_str()).unwrap_or(0);
        let tx = text(first, galeed::tokens::Key::Tx.as_str()).unwrap_or("").to_string();
        out.push((id.to_string(), (chain, tx)));
    }
    out
}

pub fn stamp(rows: &mut [Row], items: &[Vec<u8>], fragment: &Value) {
    let Some(input) = crate::auditx::input_of(items, fragment).ok().and_then(|v| galeed::audit::read_input(&v)) else { return };
    let report = galeed::audit::audit(&input);
    let at: Vec<(String, u64)> = match report.get("anchored") {
        Some(Value::Arr(a)) => a
            .iter()
            .filter_map(|row| {
                let id = row.get("entry_id").and_then(Value::as_str)?.to_string();
                let t = match row.get("anchors") {
                    Some(Value::Arr(xs)) => xs.iter().filter_map(|x| x.get("blockTimestamp").and_then(Value::as_int)).min(),
                    _ => None,
                }?;
                Some((id, t))
            })
            .collect(),
        _ => return,
    };
    for r in rows.iter_mut() {
        r.anchored_at = at.iter().find(|(h, _)| h.eq_ignore_ascii_case(&r.id)).map(|(_, t)| *t);
    }
}

pub struct Table {
    pub rows: Vec<Row>,
    pub strays: usize,
}

pub fn table(home: &Home, report: Option<&Value>, queued: &[String]) -> Result<Table, Fault> {
    let q = crate::queue::Queue {
        items: queued
            .iter()
            .map(|id| crate::queue::Queued { id: id.clone(), chain: 0, at: 0, step: crate::queue::Step::Queued })
            .collect(),
        ..crate::queue::Queue::default()
    };
    table_with(home, report, &q)
}

pub fn table_with(home: &Home, report: Option<&Value>, queue: &crate::queue::Queue) -> Result<Table, Fault> {
    table_remembering(home, report, queue, None, 0)
}

pub fn table_remembering(
    home: &Home,
    report: Option<&Value>,
    queue: &crate::queue::Queue,
    remembered: Option<&crate::lastread::Anchored>,
    now: u64,
) -> Result<Table, Fault> {
    let stale = remembered.map(|r| crate::lastread::stale(r.at, now)).unwrap_or(false);
    let ledger = home.ledger()?;
    let survey = ledger
        .survey()?;
    let anchored = report.map(anchored_of).unwrap_or_default();
    let mut rows: Vec<Row> = Vec::new();
    for b in &survey.items {
        let Ok(e) = galeed::entry::check(b) else { continue };
        let id = galeed::hexform::encode(&e.id);
        let tx = anchored.iter().find(|(h, _)| *h == id).map(|(_, t)| t.clone());
        let recalled = if tx.is_none() { remembered.and_then(|r| r.rows.iter().find(|(h, _)| h.eq_ignore_ascii_case(&id)).map(|(_, t)| t.clone())) } else { None };
        let lamp = match (tx.is_some(), recalled.is_some()) {
            (false, true) if stale => Lamp::RememberedStale,
            (false, true) => Lamp::Remembered,
            _ => lamp_of(&id, tx.is_some(), queue),
        };
        let tx = tx.or(recalled);
        let tx = tx.or_else(|| queue.block_of(&id).map(|b| (b.chain, b.tx.clone()))).or_else(|| match queue.step_of(&id) {
            Some(crate::queue::Step::Submitted { tx, chain, .. }) | Some(crate::queue::Step::Reverted { tx, chain }) => Some((*chain, tx.clone())),
            Some(crate::queue::Step::Resent { txs, chain, .. }) => txs.last().map(|t| (*chain, t.clone())),
            _ => None,
        });
        rows.push(Row {
            seq: e.seq,
            kind: e.kind,
            summary: summarize(e.kind, &e.body),
            work: work_of(e.kind, &e.body),
            facts: facts_of(&e),
            id,
            prev: e.prev.clone(),
            author: e.author.clone(),
            lamp,
            tx,
            bytes: b.len(),
            anchored_at: None,
        });
    }
    rows.sort_by(|a, b| (b.seq, &a.id).cmp(&(a.seq, &b.id)));
    Ok(Table { rows, strays: survey.skipped.len() })
}

pub fn may_annotate(shell: &crate::shell::Shell) -> bool {
    shell.writable() && shell.may_hold_entries().is_ok() && shell.unfetched.is_none()
}

pub fn lamp_of(id: &str, in_report: bool, queue: &crate::queue::Queue) -> Lamp {
    if in_report {
        return Lamp::Anchored;
    }
    if queue.block_of(id).is_some() || queue.anchored_here(id) {
        return Lamp::Included;
    }
    match queue.step_of(id) {
        Some(crate::queue::Step::Queued) => Lamp::Queued,
        Some(crate::queue::Step::Submitted { .. }) | Some(crate::queue::Step::Resent { .. }) => Lamp::Submitted,
        Some(crate::queue::Step::Reverted { .. }) => Lamp::Reverted,
        Some(crate::queue::Step::Refused { .. }) => Lamp::Refused,
        None => Lamp::Landed,
    }
}

#[derive(Clone, Debug)]
pub struct Detail {
    pub id: String,
    pub bytes: Vec<u8>,
    pub prev: Option<String>,
    pub seq: u64,
    pub author: String,
    pub kind: EntryType,
    pub body: Value,
}

pub fn detail(home: &Home, id: &str) -> Result<Detail, Fault> {
    let ledger = home.ledger()?;
    let bare = id.trim().trim_start_matches("0x");
    let name = galeed_store::EntryName::parse(bare)
        .ok_or_else(|| Fault::known(Known::ContentShape, id.to_string()))?;
    let file = galeed_store::layout::entry_file_name(&name);
    let bytes = ledger
        .read_named(&file)?;
    let e = galeed::entry::check(&bytes)
        .map_err(Fault::entry_refused)?;
    Ok(Detail {
        id: galeed::hexform::encode(&e.id),
        prev: e.prev.clone(),
        seq: e.seq,
        author: e.author.clone(),
        kind: e.kind,
        body: e.body.clone(),
        bytes,
    })
}

pub fn head(home: &Home) -> Result<Option<(u64, String)>, Fault> {
    let ledger = home.ledger()?;
    let survey = ledger
        .survey()?;
    let empty = crate::local::empty_in(&survey.skipped);
    if !empty.is_empty() {
        return Err(crate::local::empty_fault(&empty));
    }
    if !survey.skipped.is_empty() {
        return Err(Fault::known(
            Known::Ledger,
            crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail182, &[&(survey.skipped.len()).to_string()])),
        ));
    }
    let mut best: Option<(u64, String)> = None;
    for b in &survey.items {
        let Ok(e) = galeed::entry::check(b) else {
            return Err(Fault::known(Known::Ledger, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail183).to_string())));
        };
        let id = galeed::hexform::encode(&e.id);
        best = match best {
            None => Some((e.seq, id)),
            Some((s, ref h)) if (e.seq, &id) > (s, h) => Some((e.seq, id)),
            other => other,
        };
    }
    Ok(best)
}

pub fn refusal_of<'a>(id: &str, queue: &'a crate::queue::Queue) -> Option<&'a str> {
    match queue.step_of(id) {
        Some(crate::queue::Step::Refused { said }) if !said.is_empty() => Some(said.as_str()),
        _ => None,
    }
}

pub fn rooted(home: &Home) -> bool {
    head(home).map(|h| h.is_some()).unwrap_or(false)
}

pub fn root_anchored(rows: &[Row]) -> Option<bool> {
    rows.iter().find(|r| r.seq == 0 && r.kind == EntryType::Genesis).map(|r| r.lamp.confirmed())
}

pub fn root_of(home: &Home) -> Result<String, Fault> {
    let pile = home.ledger()?.pile()?;
    pile.items
        .iter()
        .filter_map(|b| galeed::entry::check(b).ok())
        .find(|e| e.seq == 0)
        .map(|e| e.id_hex())
        .ok_or_else(|| Fault::known(Known::Ledger, home.root().display().to_string()))
}

pub fn unanchored(picked: &[&Row]) -> (Vec<(String, Lamp)>, Vec<(String, bool)>) {
    let red: Vec<(String, Lamp)> = picked
        .iter()
        .filter(|r| !r.lamp.confirmed() && !matches!(r.lamp, Lamp::Deleted | Lamp::LocalDeletion))
        .map(|r| (r.id.clone(), r.lamp))
        .collect();
    let send: Vec<(String, bool)> = red
        .iter()
        .filter(|(_, l)| matches!(l, Lamp::Landed | Lamp::Queued | Lamp::Refused | Lamp::Reverted))
        .map(|(id, l)| (id.clone(), *l == Lamp::Landed))
        .collect();
    (red, send)
}
