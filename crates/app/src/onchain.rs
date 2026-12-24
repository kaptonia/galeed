use crate::shell::{AuditRead, Shell};
use galeed::json::Value;
use std::collections::BTreeSet;

pub fn anchored(report: &Value) -> BTreeSet<String> {
    crate::ledgerx::anchored_of(report).into_iter().map(|(id, _)| id.to_ascii_lowercase()).collect()
}

pub fn kit_counted(kits: &std::path::Path, bytes: &[u8]) -> bool {
    kit_counted_if(kits, bytes, |_| true)
}

pub fn kit_counted_if(kits: &std::path::Path, bytes: &[u8], keep: impl Fn(&galeed::kit::Shown) -> bool) -> bool {
    kit_kept(kits, &galeed::hexform::encode(&galeed::cryptox::sha256(bytes))).counts(bytes, keep)
}

#[derive(Clone)]
pub struct KitKept {
    shown: Option<std::sync::Arc<galeed::kit::Shown>>,
}

type Judged = std::collections::HashMap<std::path::PathBuf, (crate::reads::Stamp, KitKept)>;

static JUDGED: std::sync::Mutex<Option<Judged>> = std::sync::Mutex::new(None);

const JUDGED_HELD: usize = 65_536;

#[cfg(test)]
thread_local! {
    static JUDGINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub fn judgings() -> usize {
    JUDGINGS.with(std::cell::Cell::get)
}

pub fn kit_kept(kits: &std::path::Path, entry_id: &str) -> KitKept {
    use galeed_store::local;
    let path = kits.join(galeed_cli::names::kit_file(entry_id));
    crate::kept::leans_on(&path);
    let stamp = local::is_file(&path).then(|| crate::reads::Stamp { len: local::len(&path).unwrap_or(0), modified: local::modified(&path).ok() }).filter(|s| s.modified.is_some());
    let held = |f: &mut dyn FnMut(&mut Judged) -> Option<KitKept>| f(JUDGED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Judged::new));
    if let Some(k) = stamp.as_ref().and_then(|s| held(&mut |j| j.get(&path).filter(|(at, _)| at == s).map(|(_, k)| k.clone()))) {
        return k;
    }
    #[cfg(test)]
    JUDGINGS.with(|n| n.set(n.get() + 1));
    let raw = local::read(&path).ok();
    let shown = raw.as_deref().and_then(galeed::json::read_open).and_then(|kit| match galeed::kit::judge(&kit) {
        galeed::kit::Judgment::Shows(s) => Some(std::sync::Arc::new(s)),
        galeed::kit::Judgment::Nothing(_) => None,
    });
    let found = raw.is_some();
    let kept = KitKept { shown };
    if let Some(s) = stamp.filter(|_| found) {
        held(&mut |j| {
            if j.len() >= JUDGED_HELD {
                j.clear();
            }
            j.insert(path.clone(), (s.clone(), kept.clone()));
            None
        });
    }
    kept
}

impl KitKept {
    pub fn of(&self, entry_id: &str) -> Option<&galeed::kit::Shown> {
        self.shown.as_deref().filter(|s| galeed::hexform::encode(&s.hash).eq_ignore_ascii_case(entry_id))
    }

    pub fn shown(&self) -> Option<&galeed::kit::Shown> {
        self.shown.as_deref()
    }

    pub fn counts(&self, bytes: &[u8], keep: impl Fn(&galeed::kit::Shown) -> bool) -> bool {
        let id = galeed::hexform::encode(&galeed::cryptox::sha256(bytes));
        self.of(&id).is_some_and(|s| s.verdict == galeed::audit::VERDICT_COUNTED && s.entry.as_deref() == Some(bytes) && keep(s))
    }

}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitOwed {
    pub chain: u64,
    pub entry_id: String,
    pub bytes: Vec<u8>,
    pub txs: Vec<String>,
    pub venue: String,
}

pub fn kits_owed(report: &Value, kits: &std::path::Path, rows: &[crate::ledger::Row]) -> Vec<KitOwed> {
    use galeed::tokens::Key;
    let anchored = match report.get(Key::Anchored.as_str()) {
        Some(Value::Arr(a)) => a.as_slice(),
        _ => &[],
    };
    let txs_of = |id: &str| -> Vec<String> {
        anchored
            .iter()
            .filter(|r| r.get(Key::EntryId.as_str()).and_then(Value::as_str).is_some_and(|x| x.eq_ignore_ascii_case(id)))
            .filter_map(|r| match r.get(Key::Anchors.as_str()) {
                Some(Value::Arr(a)) => Some(a.iter().filter_map(|x| x.get(Key::Tx.as_str()).and_then(Value::as_str).map(str::to_string)).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect()
    };
    let items: Vec<Vec<u8>> = rows.iter().map(|r| r.bytes.clone()).collect();
    let retire = crate::retire::kit_retirements(kits, &items);
    rows.iter()
        .filter(|r| r.kind == galeed::body::JUDGMENT && !crate::retire::kit_counts(kits, &r.bytes, &retire))
        .filter_map(|r| {
            let body = galeed::json::read_open(&r.bytes)?.get(galeed::envelope::KEYS[5])?.clone();
            let subject = body.get(galeed_cli::names::B_SUBJECT_REF)?;
            let venue = subject.get(galeed_cli::names::B_CONTRACT)?.as_str()?.to_ascii_lowercase();
            let chain = subject.get(crate::verdict::body::CHAIN_ID).and_then(Value::as_int).unwrap_or(0);
            let txs = txs_of(&r.entry_id);
            (!txs.is_empty()).then(|| KitOwed { chain, entry_id: r.entry_id.clone(), bytes: r.bytes.clone(), txs, venue })
        })
        .collect()
}

pub fn owed_of(data: &std::path::Path, addr: &str, rows: &[crate::ledger::Row]) -> Vec<KitOwed> {
    match (crate::audit::last(data, addr), crate::ledger::dirs(data, addr)) {
        (Some(report), Some((_, kits, _))) => kits_owed(&report, &kits, rows),
        _ => Vec::new(),
    }
}

fn hashes_of(report: &Value, key: galeed::tokens::Key) -> BTreeSet<String> {
    crate::auditx::rows_of(report, key).iter().filter_map(|r| r.get("hash").and_then(Value::as_str)).map(str::to_ascii_lowercase).collect()
}

pub fn whole_reading(shell: &Shell) -> Option<&AuditRead> {
    shell.audit.as_ref().filter(|a| a.mark == shell.book_mark && crate::auditx::whole(&a.label, a.asked, &a.unanswered))
}

pub fn owed(report: &Value, local: &[String], items: &[Vec<u8>]) -> Vec<String> {
    let counted = anchored(report);
    let unproven = hashes_of(report, galeed::tokens::Key::Unproven);
    let not_owed = crate::retire::signed_after_hand_off(items);
    local.iter().map(|id| (id, id.to_ascii_lowercase())).filter(|(_, low)| !counted.contains(low) && !unproven.contains(low) && !not_owed.contains(low)).map(|(id, _)| id.clone()).collect()
}


pub fn owed_at(home: &crate::home::Home, report: &Value, local: &[String]) -> Vec<String> {
    if local.is_empty() {
        return Vec::new();
    }
    match home.ledger().and_then(|l| l.pile()) {
        Ok(pile) => {
            let mut out = owed(report, local, &pile.items);
            let seq = |id: &String| pile.items.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| galeed::hexform::encode(&e.id).eq_ignore_ascii_case(id)).map(|e| e.seq);
            out.sort_by_key(|id| (seq(id), id.to_ascii_lowercase()));
            out
        }
        Err(_) => Vec::new(),
    }
}

pub fn sending(shell: &crate::shell::Shell) -> bool {
    shell.desk.worker.kinds().into_iter().any(|k| k.lane() == crate::desk_task::Lane::Signing)
}

pub fn held(shell: &crate::shell::Shell, id: &str) -> bool {
    shell.desk.held.iter().any(|(_, h)| h.eq_ignore_ascii_case(id))
}

pub fn cleared(shell: &Shell) -> Vec<String> {
    let Some(a) = whole_reading(shell) else { return Vec::new() };
    let counted = anchored(&a.report);
    let mut out: BTreeSet<String> = hashes_of(&a.report, galeed::tokens::Key::Void);
    out.extend(hashes_of(&a.report, galeed::tokens::Key::Discarded));
    out.into_iter().filter(|h| !counted.contains(h)).collect()
}

pub fn requeue(home: &crate::home::Home, on_chain: &[(String, u64)], owed: &[String], read: &[u64], at: u64) -> Result<crate::queue::Queue, crate::fault::Fault> {
    let s = crate::settings::Settings::read(home)?;
    let (set, alone) = (crate::placing::set_of(&s), crate::placing::alone_of(&s));
    let several = set.len() > 1;
    let pile = if owed.is_empty() || !several { Vec::new() } else { home.ledger()?.pile()?.items };
    crate::queue::amend(home, |q| {
        for (id, c) in on_chain {
            q.seen_out_on(std::slice::from_ref(id), *c);
        }
        let home_chain = q.chain;
        let taken = |x: &str, c: u64| owed.iter().any(|o| o.eq_ignore_ascii_case(x)) && (!several || read.contains(&if c == 0 { home_chain } else { c }));
        q.anchored.retain(|(x, c)| !taken(x, *c));
        q.blocks.retain(|b| !taken(&b.id, b.chain));
        let on: Vec<u64> = if several { set.iter().copied().filter(|c| read.contains(c)).collect() } else { set.clone() };
        for id in owed.iter().filter(|_| !several || !on.is_empty()) {
            let _ = crate::placing::push(q, id, &pile, &on, &alone, at);
        }
    })
    .map(|(_, q)| q)
}

pub fn batch_count(shell: &Shell) -> usize {
    count_of(shell, &shell.next_batch(usize::MAX))
}

pub fn batch_count_here(shell: &Shell) -> usize {
    let ids = shell.next_batch_here(usize::MAX);
    let rows = shell.rows.as_ref().map(|(r, _)| r.as_slice()).unwrap_or(&[]);
    let on_disk = std::cell::OnceCell::new();
    let disk = || {
        on_disk.get_or_init(|| {
            let pile = shell.home.as_ref().and_then(|h| h.ledger().ok()).and_then(|l| l.pile().ok()).map(|p| p.items).unwrap_or_default();
            pile.iter().filter_map(|b| galeed::entry::check(b).ok().map(|e| (galeed::hexform::encode(&e.id).to_ascii_lowercase(), b.len()))).collect::<std::collections::BTreeMap<String, usize>>()
        })
    };
    let sizes: Vec<usize> = ids.iter().map_while(|id| bytes_in(rows, id).or_else(|| disk().get(&id.to_ascii_lowercase()).copied())).collect();
    galeed_chain::send::batch_len(&sizes)
}

fn count_of(shell: &Shell, ids: &[String]) -> usize {
    let Some((rows, _)) = shell.rows.as_ref() else { return ids.len() };
    let sizes: Vec<usize> = ids.iter().map_while(|id| bytes_in(rows, id)).collect();
    galeed_chain::send::batch_len(&sizes)
}

fn bytes_in(rows: &[crate::ledgerx::Row], id: &str) -> Option<usize> {
    rows.iter().find(|r| r.id.eq_ignore_ascii_case(id)).map(|r| r.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(k: &str, v: &str) -> Value {
        Value::Obj(vec![(k.to_string(), Value::Str(v.to_string()))])
    }

    #[test]
    fn what_the_reading_does_not_count_is_owed_and_unproven_waits() {
        let anchored_row = Value::Obj(vec![("entry_id".into(), Value::Str("0xaa".into())), ("anchors".into(), Value::Arr(vec![Value::Obj(vec![("chainId".into(), Value::Int(1)), ("tx".into(), Value::Str("0x1".into()))])]))]);
        let report = Value::Obj(vec![
            ("anchored".into(), Value::Arr(vec![anchored_row])),
            ("unproven".into(), Value::Arr(vec![row("hash", "0xcc")])),
            ("void".into(), Value::Arr(vec![row("hash", "0xbb")])),
        ]);
        let local = vec!["0xaa".to_string(), "0xbb".to_string(), "0xcc".to_string(), "0xdd".to_string()];
        assert_eq!(owed(&report, &local, &[]), vec!["0xbb".to_string(), "0xdd".to_string()]);
    }

    #[test]
    fn what_a_ceding_key_signed_past_its_hand_off_never_joins_the_queue() {
        let (_, hand) = crate::retire::signed_entry(0x41, 2, "succession", r#"{"to":"0x2222222222222222222222222222222222222222","kind":"keyrotation","effective":0,"statement_md":""}"#);
        let (_, before) = crate::retire::signed_entry(0x41, 1, "annotation", r#"{"note_md":"before"}"#);
        let (_, past) = crate::retire::signed_entry(0x41, 3, "annotation", r#"{"note_md":"past"}"#);
        let items = vec![before, hand, past];
        let ids: Vec<String> = items.iter().map(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b))).collect();
        assert_eq!(owed(&Value::Obj(vec![]), &ids, &items), ids[..2].to_vec());
    }

    #[test]
    fn a_kit_counts_only_the_bytes_its_counted_record_carries() {
        let fixture = |name: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)).expect("the kit fixture");
        let kits = std::env::temp_dir().join(format!("gl-kits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kits);
        std::fs::create_dir_all(&kits).unwrap();
        let keep = |raw: &[u8]| -> Vec<u8> {
            let kit = galeed::json::read_open(raw).expect("a kit reads");
            let galeed::kit::Judgment::Shows(s) = galeed::kit::judge(&kit) else { panic!("the fixture shows a record") };
            let entry = s.entry.clone().expect("the record carries its entry");
            let id = galeed::hexform::encode(&galeed::cryptox::sha256(&entry));
            std::fs::write(kits.join(galeed_cli::names::kit_file(&id)), raw).unwrap();
            entry
        };
        let entry = keep(&fixture("kit-carried-counted.json"));
        assert!(kit_counted(&kits, &entry), "a counted record carrying these bytes");
        let mut other = entry.clone();
        let last = other.len() - 2;
        other[last] ^= 1;
        assert!(!kit_counted(&kits, &other), "other bytes: no kit under their name");
        assert!(!kit_counted(&std::env::temp_dir().join("gl-no-kits-here"), &entry), "no kit kept: nothing proven");
        let raw = fixture("kit-void.json");
        if let galeed::kit::Judgment::Shows(s) = galeed::kit::judge(&galeed::json::read_open(&raw).unwrap()) {
            if let Some(void_entry) = s.entry.clone() {
                let id = galeed::hexform::encode(&galeed::cryptox::sha256(&void_entry));
                std::fs::write(kits.join(galeed_cli::names::kit_file(&id)), &raw).unwrap();
                assert!(!kit_counted(&kits, &void_entry), "a VOID record proves nothing");
            }
        }
        let _ = std::fs::remove_dir_all(&kits);
    }
}

pub fn broken_gate(shell: &crate::shell::Shell) -> Result<(), crate::fault::Fault> {
    let desk_locked = shell.desk.account().is_some_and(|a| crate::audit::write_blocked_at(&shell.desk.data, &a).is_some());
    if !shell.broken() && !desk_locked {
        return Ok(());
    }
    Err(crate::fault::Fault::known(
        crate::fault::Known::Broken,
        crate::lang::both_of(|| match shell.audit.as_ref().filter(|_| shell.broken()) {
            Some(a) => crate::lang::filln(crate::lang::Key::Tail213, &[&(a.label).to_string()]),
            None => crate::lang::filln(crate::lang::Key::Tail213, &[galeed::audit::LABEL_BROKEN_CHAIN]),
        }),
    ))
}

pub fn queue_own(data: &std::path::Path, addr: &str, entry_id: &str) {
    let Some(Some(dir)) = galeed_store::local::seat_dir(data, addr) else { return };
    let Ok(home) = crate::home::Home::open(dir) else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = crate::placing::queue_on(&home, entry_id, at);
}
