use crate::queue::Kept as _;
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Ok,
    Warn,
    Bad,
    Off,
}

pub const NOTES_DIR: &str = galeed_store::places::fixed::NOTES;
pub const KITS_DIR: &str = galeed_store::places::fixed::KITS;

pub fn kinds() -> [&'static str; 10] {
    let [a, b, c, d, e, f, g, h] = galeed::body::KNOWN_TYPES;
    [a, b, c, d, e, f, g, h, galeed_papers::literals::DISPATCH, galeed_payout::KIND]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub entry_id: String,
    pub kind: String,
    pub seq: u64,
    pub prev: Option<String>,
    pub lamp: Lamp,
    pub bytes: Vec<u8>,
    pub anchor_tx: Option<String>,
    pub anchor_chain: Option<u64>,
    pub included: bool,
    pub proven: bool,
    pub at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    rows: Vec<Row>,
    pub broken: Option<Broken>,
    pub refused: Option<String>,
    pub waits: Vec<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub at_seq: u64,
    pub want: String,
    pub got: String,
}

pub fn dirs(data: &Path, addr: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let led = galeed_store::places::ledger_dir(data, addr)?;
    let pap = galeed_store::places::papers_dir(data, addr)?;
    Some((led, pap.join(KITS_DIR), pap))
}

pub fn anchored_on(data: &Path, addr: &str, entry_id: &str) -> Option<u64> {
    let (_, kits, _) = dirs(data, addr)?;
    crate::onchain::kit_kept(&kits, entry_id).of(entry_id).map(|s| s.chain_id)
}

pub const REFUSED_KEY: &str = "ledger.refused";

impl Read {
    #[cfg(test)]
    pub(crate) fn of(rows: Vec<Row>) -> Read {
        Read { rows, ..Read::default() }
    }

    pub fn rows(&self) -> Result<&[Row], String> {
        match &self.refused {
            Some(why) => Err(why.clone()),
            None => Ok(&self.rows),
        }
    }


    pub fn awaits(&self, r: &Row) -> bool {
        r.waits() || self.queued(r)
    }

    fn queued(&self, r: &Row) -> bool {
        (r.lamp == Lamp::Off && r.waits()) || self.waits.iter().any(|(id, _)| id.eq_ignore_ascii_case(&r.entry_id))
    }
}

fn strict_refused(kind: &str) -> Read {
    Read { refused: Some(kind.to_string()), ..Read::default() }
}


pub fn read(data: &Path, addr: &str) -> Read {
    let Some((led, kits, papers)) = dirs(data, addr) else {
        return Read { refused: Some("no-key".into()), ..Read::default() };
    };
    let pile = match galeed_store::local::pile(&led) {
        Ok(p) => p,
        Err(e) => return strict_refused(e.code.as_str()),
    };
    let mut pending = pending_ids(&papers);
    let mut sent: Vec<Sent> = Vec::new();
    let mut waits: Vec<(String, u64)> = Vec::new();
    if let Some(q) = family_queue(data, addr) {
        waits.extend(q.items.iter().map(|i| (i.id.to_ascii_lowercase(), i.chain)));
        pending.extend(q.items.iter().map(|i| i.id.to_ascii_lowercase()));
        sent.extend(q.anchored.iter().map(|(id, _)| (id.to_ascii_lowercase(), None, None)));
        sent.extend(q.blocks.iter().map(|b| (b.id.to_ascii_lowercase(), Some(b.tx.clone()), Some(b.chain))));
    }
    let last = crate::audit::last(data, addr);
    let mut counted = last.as_ref().map(crate::onchain::anchored).unwrap_or_default();
    let retire = crate::retire::kit_retirements(&kits, &pile.items);
    let ids: Vec<String> = pile.items.iter().map(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b))).collect();
    let kept: Vec<crate::onchain::KitKept> = ids.iter().map(|id| crate::onchain::kit_kept(&kits, id)).collect();
    counted.extend(pile.items.iter().zip(&kept).zip(&ids).filter(|((b, k), _)| crate::retire::kept_counts(k, b, &retire)).map(|(_, id)| id.clone()));
    waits.retain(|(id, chain)| !held_on(ids.iter().position(|x| x == id).and_then(|i| kept[i].of(id)), last.as_ref(), id, *chain));
    let mut rows = Vec::new();
    for ((bytes, entry_id), kit) in pile.items.iter().zip(ids).zip(&kept) {
        let proven = counted.contains(&entry_id.to_ascii_lowercase());
        let at = kit.of(&entry_id).map(|s| s.block_timestamp);
        let Some(v) = json::read_open(bytes) else {
            rows.push(Row {
                entry_id: entry_id.clone(),
                kind: String::new(),
                seq: u64::MAX,
                prev: None,
                lamp: lamp_of(&entry_id, &counted, &pending, &sent),
                bytes: bytes.clone(),
                anchor_tx: None,
                anchor_chain: None,
                included: sent.iter().any(|(h, _, _)| *h == entry_id),
                proven,
                at,
            });
            continue;
        };
        let [_spec, k_type, _judge, k_seq, k_prev, k_body, _sig] = galeed::envelope::KEYS;
        let kind = v.get(k_type).and_then(Value::as_str).unwrap_or_default().to_string();
        let seq = match v.get(k_seq) {
            Some(Value::Int(n)) => *n,
            _ => u64::MAX,
        };
        let prev = v.get(k_prev).and_then(Value::as_str).map(str::to_string);
        let _body = v.get(k_body).cloned().unwrap_or(Value::Null);
        rows.push(Row {
            entry_id: entry_id.clone(),
            kind,
            seq,
            prev,
            lamp: lamp_of(&entry_id, &counted, &pending, &sent),
            bytes: bytes.clone(),
            anchor_tx: sent.iter().find(|(h, _, _)| *h == entry_id).and_then(|(_, tx, _)| tx.clone()),
            anchor_chain: sent.iter().find(|(h, _, _)| *h == entry_id).and_then(|(_, _, c)| *c),
            included: sent.iter().any(|(h, _, _)| *h == entry_id),
            proven,
            at,
        });
    }
    let broken = break_of(&rows);
    Read { rows: ordered(rows), broken, refused: None, waits }
}

fn held_on(kit: Option<&galeed::kit::Shown>, last: Option<&Value>, id: &str, chain: u64) -> bool {
    kit.is_some_and(|s| chain == 0 || s.chain_id == chain) || last.is_some_and(|r| crate::auditx::anchored_on(r, chain).contains(id))
}

pub fn ordered(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by(|a, b| b.seq.cmp(&a.seq));
    rows
}


pub const fn lamp_name(l: Lamp) -> &'static str {
    match l {
        Lamp::Ok => "anchored",
        Lamp::Off => "queued",
        Lamp::Warn => "unanchored",
        Lamp::Bad => "bad",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnChain {
    All,
    Unchecked,
    Waiting(usize),
    Confirming(usize),
}

impl Row {
    pub fn waits(&self) -> bool {
        self.lamp != Lamp::Ok && !self.included
    }

    pub fn confirming(&self) -> bool {
        self.lamp != Lamp::Ok && self.included
    }
}

pub fn on_chain(read: &Read, audited: bool) -> OnChain {
    let rows = &read.rows;
    let queued = rows.iter().filter(|r| read.queued(r)).count();
    let waiting = rows.iter().filter(|r| read.awaits(r)).count();
    let confirming = rows.iter().filter(|r| r.confirming()).count();
    match (waiting, queued, confirming) {
        (0, _, 0) if audited || !rows.is_empty() => OnChain::All,
        (0, _, n) if n > 0 => OnChain::Confirming(n),
        (n, _, _) if audited => OnChain::Waiting(n),
        (_, 0, _) => OnChain::Unchecked,
        (_, n, _) => OnChain::Waiting(n),
    }
}


fn lamp_of(entry_id: &str, counted: &std::collections::BTreeSet<String>, pending: &[String], sent: &[Sent]) -> Lamp {
    if counted.contains(&entry_id.to_ascii_lowercase()) {
        return Lamp::Ok;
    }
    if pending.iter().any(|h| h == entry_id) || sent.iter().any(|(h, _, _)| h == entry_id) {
        return Lamp::Off;
    }
    Lamp::Warn
}


pub fn break_of(rows: &[Row]) -> Option<Broken> {
    let mut by_seq: Vec<&Row> = rows.iter().collect();
    by_seq.sort_by_key(|r| r.seq);
    let mut want: Option<String> = None;
    for (i, r) in by_seq.iter().enumerate() {
        if r.seq != i as u64 {
            return Some(Broken { at_seq: r.seq, want: i.to_string(), got: r.seq.to_string() });
        }
        let got = r.prev.clone().unwrap_or_default();
        let expect = want.clone().unwrap_or_default();
        if got != expect {
            return Some(Broken { at_seq: r.seq, want: expect, got });
        }
        want = Some(r.entry_id.clone());
    }
    None
}


pub fn lineage_keys(rows: &[Row], root: &str, key: &str) -> Vec<String> {
    let values: Vec<Value> = rows.iter().filter_map(|r| json::read_open(&r.bytes)).collect();
    let mut keys: Vec<String> = galeed::audit::lineage_local(&root.to_ascii_lowercase(), &values).into_iter().map(|k| k.to_ascii_lowercase()).collect();
    if !keys.iter().any(|k| k.eq_ignore_ascii_case(key)) {
        keys.push(key.to_ascii_lowercase());
    }
    keys
}

pub const LINEAGE_UNREAD: &str = "cases.lineage-unread";

pub fn seat_lineage(data: &Path, addr: &str, key: &str) -> Result<Vec<String>, String> {
    read(data, addr).rows().map(|rows| lineage_keys(rows, addr, key)).map_err(|why| crate::lang::with_detail(LINEAGE_UNREAD, why))
}


pub fn landed(data: &Path, addr: &str) -> Option<std::collections::BTreeSet<String>> {
    let read = read(data, addr);
    let mut ids: std::collections::BTreeSet<String> = read.rows().ok()?.iter().filter(|r| r.proven || r.anchor_tx.is_some()).map(|r| r.entry_id.to_ascii_lowercase()).collect();
    if let Some(q) = family_queue(data, addr) {
        ids.extend(q.anchored.iter().map(|(id, _)| id.to_ascii_lowercase()));
        ids.extend(q.blocks.iter().map(|b| b.id.to_ascii_lowercase()));
    }
    Some(ids)
}

pub(crate) fn family_queue(data: &Path, addr: &str) -> Option<crate::queue::Queue> {
    let dir = galeed_store::local::seat_dir(data, addr)??;
    crate::queue::Queue::read(&crate::home::Home::open(dir).ok()?).ok()
}

fn pending_ids(papers: &Path) -> Vec<String> {
    galeed_cli::v3::read_queue(&galeed_cli::names::pending_path(papers)).unwrap_or_default()
}

type Sent = (String, Option<String>, Option<u64>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_ledger_has_no_rows_to_hand_out() {
        let refused = Read { refused: Some("dir".into()), ..Read::default() };
        assert_eq!(refused.rows(), Err("dir".to_string()));
        let empty = Read::default();
        assert_eq!(empty.rows().map(<[Row]>::len), Ok(0), "读得成的空账是零行,与读不成两件事");
    }

    #[test]
    fn the_command_lines_kits_are_where_the_desk_reads_them() {
        let data = std::path::Path::new("/d");
        let addr = "0x00000000000000000000000000000000000000a1";
        let (led, kits, _) = dirs(data, addr).unwrap();
        assert_eq!(galeed_cli::ledger::kits_dir(&led).unwrap(), kits);
    }

    #[test]
    fn an_entry_reads_proven_only_by_a_judged_kit_or_the_audit() {
        let fixture = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/kit-carried-counted.json")).unwrap();
        let galeed::kit::Judgment::Shows(shown) = galeed::kit::judge(&json::read_open(&fixture).unwrap()) else { panic!("the fixture shows a record") };
        let entry = shown.entry.clone().unwrap();
        let id = galeed::hexform::encode(&galeed::cryptox::sha256(&entry));
        let addr = "0x00000000000000000000000000000000000000a1";
        let data = std::env::temp_dir().join(format!("gl-proven-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let (led, kits, papers) = dirs(&data, addr).unwrap();
        galeed_store::local::append(&led, &galeed_store::layout::EntryName::parse(id.trim_start_matches("0x")).unwrap(), &entry).unwrap();
        std::fs::create_dir_all(&kits).unwrap();
        std::fs::create_dir_all(&papers).unwrap();
        let proven = || read(&data, addr).rows().unwrap().iter().find(|r| r.entry_id == id).map(|r| (r.proven, r.at)).unwrap();
        assert_eq!(proven(), (false, None), "no kit, no audit");
        let kit = kits.join(galeed_cli::names::kit_file(&id));
        std::fs::write(&kit, b"{}").unwrap();
        assert_eq!(proven(), (false, None), "a file under the entry's name that does not judge proves nothing");
        std::fs::write(&kit, &fixture).unwrap();
        assert_eq!(proven(), (true, Some(shown.block_timestamp)), "a judged kit carrying these bytes");
        std::fs::remove_file(&kit).unwrap();
        use galeed::tokens::Key;
        let anchor = Value::Obj(vec![(Key::ChainId.as_str().into(), Value::Int(1)), (Key::Tx.as_str().into(), Value::Str(format!("0x{}", "ab".repeat(32))))]);
        let counted = Value::Obj(vec![(Key::EntryId.as_str().into(), Value::Str(id.clone())), (Key::Anchors.as_str().into(), Value::Arr(vec![anchor]))]);
        crate::audit::keep(&data, addr, &Value::Obj(vec![(Key::Anchored.as_str().into(), Value::Arr(vec![counted]))])).unwrap();
        assert_eq!(proven(), (true, None), "the last self-audit counting it, no kit kept");
        let _ = std::fs::remove_dir_all(&data);
    }

    fn row(seq: u64, id: &str, prev: Option<&str>) -> Row {
        Row {
            entry_id: id.to_string(),
            kind: galeed::body::AMANAH.to_string(),
            seq,
            prev: prev.map(str::to_string),
            lamp: Lamp::Warn,
            bytes: Vec::new(),
            anchor_tx: None,
            anchor_chain: None,
            included: false,
            proven: false,
            at: None,
        }
    }

    #[test]
    fn the_list_runs_newest_first() {
        let rows = ordered(vec![row(0, "a", None), row(2, "c", Some("b")), row(1, "b", Some("a"))]);
        assert_eq!(rows.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![2, 1, 0]);
    }

    #[test]
    fn an_unbroken_chain_says_nothing_and_a_broken_one_names_the_seq() {
        let good = vec![row(0, "a", None), row(1, "b", Some("a")), row(2, "c", Some("b"))];
        assert_eq!(break_of(&good), None);
        let bad = vec![row(0, "a", None), row(1, "b", Some("x"))];
        let b = break_of(&bad).expect("断得出来");
        assert_eq!(b.at_seq, 1);
        assert_eq!((b.want.as_str(), b.got.as_str()), ("a", "x"));
        let gap = vec![row(0, "a", None), row(2, "c", Some("a"))];
        assert!(break_of(&gap).is_some());
    }

    #[test]
    fn the_kinds_come_from_the_registries_not_from_here() {
        let all = kinds();
        assert_eq!(all.len(), 10);
        assert_eq!(&all[..8], &galeed::body::KNOWN_TYPES);
        assert_eq!(all[8..], [galeed_papers::literals::DISPATCH, galeed_payout::KIND]);
    }
}

#[cfg(test)]
mod lineage_tests {
    #[test]
    fn a_ledger_that_does_not_read_names_its_lineage_unread() {
        let d = std::env::temp_dir().join(format!("gl-lineage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = "0x1111111111111111111111111111111111111111";
        galeed_store::identity::bed(&d, a).unwrap();
        let got = super::seat_lineage(&d, a, a);
        if let Some((led, _, _)) = super::dirs(&d, a) {
            let _ = std::fs::remove_dir_all(&led);
            std::fs::write(&led, b"a file where the ledger folder stands").unwrap();
            let why = super::seat_lineage(&d, a, a).expect_err("a ledger that does not read");
            assert!(why.starts_with(super::LINEAGE_UNREAD), "{why}");
        }
        assert!(got.is_ok_and(|k| k.contains(&a.to_string())), "a ledger that reads: the current key among the lineage");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod on_chain_tests {
    use super::*;

    fn row(lamp: Lamp) -> Row {
        Row { entry_id: "0x01".into(), kind: String::new(), seq: 0, prev: None, lamp, bytes: Vec::new(), anchor_tx: None, anchor_chain: None, included: false, proven: false, at: None }
    }

    #[test]
    fn all_on_chain_only_when_the_chain_counted_every_entry() {
        let on_chain = |rows: &[Row], audited: bool| super::on_chain(&Read::of(rows.to_vec()), audited);
        assert_eq!(on_chain(&[row(Lamp::Warn)], false), OnChain::Unchecked, "nothing queued is not all on chain before any check");
        assert_eq!(on_chain(&[row(Lamp::Warn), row(Lamp::Off)], false), OnChain::Waiting(1), "what the queue on disk holds is said before any check");
        assert_eq!(on_chain(&[], false), OnChain::Unchecked);
        assert_eq!(on_chain(&[row(Lamp::Ok), row(Lamp::Warn)], true), OnChain::Waiting(1));
        assert_eq!(on_chain(&[row(Lamp::Ok)], false), OnChain::All, "proven by its kit");
        assert_eq!(on_chain(&[], true), OnChain::All);
        let landed = Row { included: true, ..row(Lamp::Off) };
        assert_eq!((on_chain(&[landed.clone(), row(Lamp::Ok)], true), on_chain(&[landed.clone()], false)), (OnChain::Confirming(1), OnChain::Confirming(1)), "victim: one told to send again what is in a block already");
        assert_eq!(on_chain(&[landed, row(Lamp::Off)], true), OnChain::Waiting(1), "only the one not yet in a block waits");
    }

    #[test]
    fn an_entry_on_one_chain_and_queued_for_another_still_waits() {
        let at = |id: &str| Row { entry_id: id.into(), ..row(Lamp::Ok) };
        let read = Read { rows: vec![at("0x01"), at("0x02"), at("0x03")], waits: vec![("0x01".into(), 10), ("0x01".into(), 8453), ("0x02".into(), 10)], ..Read::default() };
        for audited in [false, true] {
            assert_eq!(on_chain(&read, audited), OnChain::Waiting(2), "audited {audited}; victim: a judge told every entry is on chain while the queue holds some");
        }
        assert_eq!(read.rows.iter().filter(|r| read.awaits(r)).count(), 2, "the notifications count the same entries");
    }

    #[test]
    fn a_queued_row_whose_own_chain_already_holds_the_entry_is_not_waiting() {
        let last = json::read_open(br#"{"anchored":[{"anchors":[{"chainId":10,"tx":"0x05"}],"entry_id":"0x01"}]}"#).unwrap();
        assert!(held_on(None, Some(&last), "0x01", 10) && held_on(None, Some(&last), "0x01", 0), "victim: one told to send again what that chain holds");
        assert!(!held_on(None, Some(&last), "0x01", 8453) && !held_on(None, Some(&last), "0x02", 10) && !held_on(None, None, "0x01", 10));
    }
}
