use crate::shell::Page;
use galeed::json::Value;

pub const SOON_SECS: u64 = 7 * 86_400;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Author,
    Grantee,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Unanchored,
    QueueBacklog,
    AuditLabel,
    Backup,
}

impl Item {
    pub const AUTHOR: [Item; 4] = [Item::Unanchored, Item::QueueBacklog, Item::Backup, Item::AuditLabel];
    pub const GRANTEE: [Item; 1] = [Item::Backup];

    pub fn as_str(self) -> &'static str {
        match self {
            Item::Unanchored => "unanchored",
            Item::QueueBacklog => "queue_backlog",
            Item::Backup => "backup",
            Item::AuditLabel => "audit_label",
        }
    }

    pub fn seat(self) -> Seat {
        if self != Item::Backup && Item::AUTHOR.contains(&self) {
            Seat::Author
        } else {
            Seat::Grantee
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Ok,
    Warn,
    Bad,
    Unknown,
}

impl Light {
    pub fn as_str(self) -> &'static str {
        match self {
            Light::Ok => "ok",
            Light::Warn => "warn",
            Light::Bad => "bad",
            Light::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Say {
    UnanchoredRead,
    Unanchored,
    Queue,
    NoChainTime,
    BackupRead,
    BackupNever,
    BackupBehind,
    BackupFailed,
    AuditRun,
    AuditGaps,
    AuditUnavailable,
    AuditBroken,
}

impl Say {
    pub fn as_str(self) -> &'static str {
        match self {
            Say::UnanchoredRead => "unanchored_read",
            Say::Unanchored => "unanchored",
            Say::Queue => "queue",
            Say::NoChainTime => "no_chain_time",
            Say::BackupRead => "backup_read",
            Say::BackupNever => "backup_never",
            Say::BackupBehind => "backup_behind",
            Say::BackupFailed => "backup_failed",
            Say::AuditRun => "audit_run",
            Say::AuditGaps => "audit_gaps",
            Say::AuditUnavailable => "audit_unavailable",
            Say::AuditBroken => "audit_broken",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gap {
    pub say: Say,
    pub n: u64,
    pub secs: Option<u64>,
    pub go: Page,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Episode {
    Until(u64),
    At(String),
    Head(String),
}

impl Episode {
    pub fn kind(&self) -> &'static str {
        match self {
            Episode::Until(_) => "until",
            Episode::At(_) => "at",
            Episode::Head(_) => "head",
        }
    }

    pub fn value(&self) -> String {
        match self {
            Episode::Until(n) => n.to_string(),
            Episode::At(id) | Episode::Head(id) => id.to_ascii_lowercase(),
        }
    }

    pub fn as_key(&self) -> String {
        format!("{}-{}", self.kind(), self.value())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ring {
    pub subject: String,
    pub episode: Episode,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub item: Item,
    pub light: Light,
    pub n: u64,
    pub detail: String,
    pub gap: Option<Gap>,
    pub rings: Vec<Ring>,
}

pub fn needing_attention(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter().filter(|r| r.item != Item::Backup && matches!(r.light, Light::Warn | Light::Bad)).collect()
}

fn row(item: Item, light: Light, n: u64, detail: String, gap: Option<Gap>) -> Row {
    Row { item, light, n, detail, gap, rings: Vec::new() }
}

fn broken_at(report: &Value) -> String {
    let mut ids: Vec<String> = crate::auditx::rows_of(report, galeed::tokens::Key::Findings)
        .iter()
        .filter(|r| matches!(member(r, galeed::tokens::Key::Hard.as_str()), Some(Value::Bool(true))))
        .filter_map(|r| match member(r, galeed::tokens::Key::EntryId.as_str()) {
            Some(Value::Str(x)) => Some(x.to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids.join("+")
}

fn member<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, x)| x),
        _ => None,
    }
}

fn table_len(report: &Value, k: galeed::tokens::Key) -> u64 {
    crate::auditx::rows_of(report, k).len() as u64
}

fn backup_row(backup: Option<&crate::machine::Backed>, items_now: Option<u64>, failed: Option<u64>) -> Row {
    let gap = |say: Say, n: u64| Some(Gap { say, n, secs: None, go: Page::Archive });
    if let Some(at) = failed {
        let mut r = row(Item::Backup, Light::Bad, 1, at.to_string(), gap(Say::BackupFailed, 1));
        r.rings = vec![Ring { subject: "backup".to_string(), episode: Episode::At(format!("failed {at}")) }];
        return r;
    }
    match (backup, items_now) {
        (None, _) => {
            let mut r = row(Item::Backup, Light::Unknown, 0, String::new(), gap(Say::BackupNever, 1));
            r.rings = vec![Ring { subject: "backup".to_string(), episode: Episode::At("never".to_string()) }];
            r
        }
        (Some(_), None) => row(Item::Backup, Light::Unknown, 0, String::new(), gap(Say::BackupRead, 1)),
        (Some(b), Some(_)) => {
            let behind = crate::machine::backup_behind(backup, items_now).unwrap_or(0);
            let mut r = row(Item::Backup, if behind == 0 { Light::Ok } else { Light::Warn }, behind, b.at.to_string(), if behind > 0 { gap(Say::BackupBehind, behind) } else { None });
            if behind > 0 {
                r.rings = vec![Ring { subject: "backup".to_string(), episode: Episode::At(b.at.to_string()) }];
            }
            r
        }
    }
}

pub fn author(
    rows: Option<&[crate::ledgerx::Row]>,
    queued: usize,
    backup: (Option<&crate::machine::Backed>, Option<u64>, Option<u64>),
    audit: Option<(&str, &Value, &[String])>,
    verdict: Option<crate::shell::Verdict>,
    _now: Option<u64>,
) -> Vec<Row> {
    crate::trace::mark(crate::feature::Feature::P2);
    let gap = |say: Say, n: u64, secs: Option<u64>, go: Page| Some(Gap { say, n, secs, go });
    let mut out: Vec<Row> = Vec::new();
    out.push(match rows {
        None => row(Item::Unanchored, Light::Unknown, 0, String::new(), gap(Say::UnanchoredRead, 1, None, Page::Ledger)),
        Some(r) => {
            use crate::ledgerx::Lamp;
            let behind = r.iter().filter(|x| x.lamp != Lamp::Included && !x.lamp.confirmed() && !x.lamp.local()).count() as u64;
            let counted = r.iter().filter(|x| x.lamp.confirmed()).count();
            let landed = r.iter().filter(|x| x.lamp == Lamp::Landed).count() as u64;
            row(
                Item::Unanchored,
                if behind == 0 { Light::Ok } else { Light::Warn },
                behind,
                format!("{counted} / {}", r.len()),
                if behind == 0 {
                    None
                } else if landed > 0 {
                    gap(Say::Unanchored, landed, None, Page::Ledger)
                } else {
                    gap(Say::Queue, behind, None, Page::Queue)
                },
            )
        }
    });
    out.push(row(
        Item::QueueBacklog,
        if queued == 0 { Light::Ok } else { Light::Warn },
        queued as u64,
        String::new(),
        if queued > 0 { gap(Say::Queue, queued as u64, None, Page::Queue) } else { None },
    ));
    out.push(backup_row(backup.0, backup.1, backup.2));
    out.push(match (audit, verdict) {
        (None, _) => row(Item::AuditLabel, Light::Unknown, 0, String::new(), gap(Say::AuditRun, 1, None, Page::Audit)),
        (Some((label, _, _)), Some(crate::shell::Verdict::HandedOn(_))) => row(Item::AuditLabel, Light::Ok, 0, label.to_string(), None),
        (Some((label, report, unanswered)), Some(crate::shell::Verdict::Normal | crate::shell::Verdict::Abnormal) | None) => {
            use galeed::tokens::Label;
            if label == Label::Complete.as_str() && unanswered.is_empty() {
                row(Item::AuditLabel, Light::Ok, 0, label.to_string(), None)
            } else if label == Label::Gaps.as_str() {
                let n = table_len(report, galeed::tokens::Key::Missing);
                row(Item::AuditLabel, Light::Bad, n, label.to_string(), gap(Say::AuditGaps, n.max(1), None, Page::Audit))
            } else if label == Label::Unproven.as_str() || label == Label::Complete.as_str() {
                let n = unanswered.len() as u64;
                row(Item::AuditLabel, Light::Warn, n, label.to_string(), gap(Say::AuditUnavailable, n.max(1), None, Page::Identity))
            } else {
                let mut r = row(Item::AuditLabel, Light::Bad, 1, label.to_string(), gap(Say::AuditBroken, 1, None, Page::Mirror));
                r.rings = vec![Ring { subject: label.to_string(), episode: Episode::At(broken_at(report)) }];
                r
            }
        }
    });
    out
}

pub fn grantee(backup: (Option<&crate::machine::Backed>, Option<u64>, Option<u64>)) -> Vec<Row> {
    crate::trace::mark(crate::feature::Feature::P2);
    vec![backup_row(backup.0, backup.1, backup.2)]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub key: String,
    pub item: Item,
    pub subject: String,
    pub episode: Episode,
}

pub fn notices(rows: &[Row]) -> Vec<Notice> {
    let mut out: Vec<Notice> = Vec::new();
    for r in rows {
        for ring in &r.rings {
            out.push(Notice {
                key: format!("p2:{}:{}:{}", r.item.as_str(), ring.subject.to_ascii_lowercase(), ring.episode.as_key()),
                item: r.item,
                subject: ring.subject.clone(),
                episode: ring.episode.clone(),
            });
        }
    }
    out
}

pub fn to_ring(rows: Vec<Row>) -> Vec<Notice> {
    notices(&needing_attention(rows))
}

pub fn fresh(all: Vec<Notice>, already: &[String]) -> (Vec<Notice>, Vec<String>) {
    let mut out: Vec<Notice> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for n in all {
        if already.iter().any(|k| *k == n.key) || keys.iter().any(|k| *k == n.key) {
            continue;
        }
        keys.push(n.key.clone());
        out.push(n);
    }
    (out, keys)
}

pub fn is_network(f: &crate::fault::Fault) -> bool {
    use crate::fault::Known;
    let head = f.said().split(':').next().unwrap_or("");
    Known::NETWORK.iter().any(|k| k.as_str() == head)
}
