use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub const INDEX_FILE: &str = galeed_store::places::fixed::PRECEDENT_INDEX;
pub const FORMAT_VERSION: u64 = 1;

pub mod key {
    pub const FORMAT: &str = galeed_store::places::KEY_FORMAT_VERSION;
    pub const ROWS: &str = "rows";
    pub const ENTRY_ID: &str = "entry_id";
    pub const KIND: &str = "kind";
    pub const SEQ: &str = "seq";
    pub const TEXT: &str = "text";
    pub const SUBJECT: &str = "subject";
    pub const VENUE: &str = "venue";
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub entry_id: String,
    pub kind: String,
    pub seq: u64,
    pub text: String,
    pub subject: String,
    pub venue: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    pub rows: Vec<Entry>,
}

pub fn kinds() -> [&'static str; 2] {
    [galeed::body::JUDGMENT, galeed::body::ANNOTATION]
}

pub mod member {
    pub const VERDICT_MD: &str = "verdict_md";
    pub const NOTE_MD: &str = "note_md";
    pub const SUBJECT_REF: &str = "subjectRef";
    pub const ID: &str = "id";
    pub const CONTRACT: &str = "contract";
}

pub fn indexed(r: &crate::ledger::Row) -> bool {
    if r.kind == galeed::body::JUDGMENT {
        return true;
    }
    r.kind == galeed::body::ANNOTATION
        && json::read_open(&r.bytes).and_then(|v| v.get(galeed::envelope::KEYS[5]).cloned()).is_some_and(|b| galeed_cli::v4::referral::plain_annotation(&b))
}

pub fn build(rows: &[crate::ledger::Row]) -> Index {
    Index { rows: rows.iter().filter(|r| indexed(r)).map(entry_of).collect() }
}


fn entry_of(r: &crate::ledger::Row) -> Entry {
    let body = json::read_open(&r.bytes).and_then(|v| v.get(galeed::envelope::KEYS[5]).cloned()).unwrap_or(Value::Null);
    let text = [member::VERDICT_MD, member::NOTE_MD].iter().find_map(|k| body.get(k).and_then(Value::as_str)).unwrap_or_default().to_string();
    let subject = body.get(member::SUBJECT_REF);
    Entry {
        entry_id: r.entry_id.clone(),
        kind: r.kind.clone(),
        seq: r.seq,
        text,
        subject: subject.and_then(|s| s.get(member::ID)).and_then(Value::as_str).unwrap_or_default().to_string(),
        venue: subject.and_then(|s| s.get(member::CONTRACT)).and_then(Value::as_str).unwrap_or_default().to_string(),
    }
}

pub fn query<'a>(index: &'a Index, words: &str, kind: Option<&str>, venue: Option<&str>) -> Vec<&'a Entry> {
    let needle = words.trim().to_lowercase();
    index
        .rows
        .iter()
        .filter(|e| needle.is_empty() || e.text.to_lowercase().contains(&needle) || e.subject.to_lowercase().contains(&needle))
        .filter(|e| kind.is_none_or(|k| e.kind == k))
        .filter(|e| venue.is_none_or(|v| e.venue.eq_ignore_ascii_case(v)))
        .collect()
}


pub fn path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(INDEX_FILE))
}


pub fn read(data: &Path, addr: &str) -> Option<Index> {
    let raw = galeed_store::local::read(&path(data, addr)?).ok()?;
    let v = json::read_open(&raw)?;
    if v.get(key::FORMAT) != Some(&Value::Int(FORMAT_VERSION)) {
        return None;
    }
    let Some(Value::Arr(rows)) = v.get(key::ROWS) else { return Some(Index::default()) };
    Some(Index {
        rows: rows
            .iter()
            .map(|r| Entry {
                entry_id: r.get(key::ENTRY_ID).and_then(Value::as_str).unwrap_or_default().to_string(),
                kind: r.get(key::KIND).and_then(Value::as_str).unwrap_or_default().to_string(),
                seq: match r.get(key::SEQ) {
                    Some(Value::Int(n)) => *n,
                    _ => 0,
                },
                text: r.get(key::TEXT).and_then(Value::as_str).unwrap_or_default().to_string(),
                subject: r.get(key::SUBJECT).and_then(Value::as_str).unwrap_or_default().to_string(),
                venue: r.get(key::VENUE).and_then(Value::as_str).unwrap_or_default().to_string(),
            })
            .collect(),
    })
}

pub fn write(data: &Path, addr: &str, index: &Index) -> Result<(), String> {
    let at = path(data, addr).ok_or_else(|| addr.to_string())?;
    if let Some(parent) = at.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let rows: Vec<Value> = index
        .rows
        .iter()
        .map(|e| {
            let mut m = vec![
                (key::ENTRY_ID.to_string(), Value::Str(e.entry_id.clone())),
                (key::KIND.to_string(), Value::Str(e.kind.clone())),
                (key::SEQ.to_string(), Value::Int(e.seq)),
                (key::SUBJECT.to_string(), Value::Str(e.subject.clone())),
                (key::TEXT.to_string(), Value::Str(e.text.clone())),
                (key::VENUE.to_string(), Value::Str(e.venue.clone())),
            ];
            m.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Obj(m)
        })
        .collect();
    let mut m = vec![(key::FORMAT.to_string(), Value::Int(FORMAT_VERSION)), (key::ROWS.to_string(), Value::Arr(rows))];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(m)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub fn stale(index: Option<&Index>, rows: &[crate::ledger::Row]) -> usize {
    let want = rows.iter().filter(|r| indexed(r)).count();
    want.saturating_sub(index.map_or(0, |i| i.rows.len()))
}


#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, seq: u64, body: &str) -> crate::ledger::Row {
        let bytes = format!(r#"{{"body":{body},"entryType":"{kind}","judge":"0x1","prev":null,"seq":{seq},"sig":"0x","spec":"galeed/1"}}"#).into_bytes();
        crate::ledger::Row {
            entry_id: format!("0x{seq}"),
            kind: kind.to_string(),
            seq,
            prev: None,
            summary: String::new(),
            lamp: crate::ledger::Lamp::Off,
            bytes,
            anchor_tx: None,
            anchor_chain: None,
            proven: false,
            at: None,
        }
    }

    fn judgment(seq: u64, text: &str, case: &str, venue: &str) -> crate::ledger::Row {
        row(galeed::body::JUDGMENT, seq, &format!(r#"{{"subjectRef":{{"contract":"{venue}","id":"{case}"}},"verdict_md":"{text}"}}"#))
    }

    #[test]
    fn the_index_is_exactly_this_ledgers_judgments_and_annotations() {
        let rows = vec![
            judgment(1, "买方胜诉", "0xcase1", "0xvenueA"),
            row(galeed::body::ANNOTATION, 2, r#"{"note_md":"更正一句"}"#),
            row(galeed::body::AMANAH, 3, r#"{"text_md":"约法正文","version":1}"#),
            row(galeed_papers::literals::DISPATCH, 4, r#"{"noteHash":"0xaa"}"#),
        ];
        let index = build(&rows);
        assert_eq!(index.rows.len(), 2, "**只收判词与注记两类**");
        assert_eq!(index.rows[0].text, "买方胜诉");
        assert_eq!(index.rows[0].subject, "0xcase1");
        assert_eq!(index.rows[0].venue, "0xvenueA");
        assert_eq!(index.rows[1].text, "更正一句");
    }

    #[test]
    fn an_annotation_with_a_member_outside_the_table_is_never_precedent() {
        let rows = vec![
            judgment(1, "买方胜诉", "0xcase1", "0xvenueA"),
            row(galeed::body::ANNOTATION, 2, r#"{"note_md":"更正一句","subject":"0x1111111111111111111111111111111111111111111111111111111111111111"}"#),
            row(galeed::body::ANNOTATION, 3, r#"{"leftGuild":"galeed:guild:1:0x2222222222222222222222222222222222222222","note_md":"离会"}"#),
            row(galeed::body::ANNOTATION, 4, r#"{"note_md":"分成","referral":{"bps":3000}}"#),
            row(galeed::body::ANNOTATION, 5, r#"{"note_md":"客户","referralClient":{"client":"0x3"}}"#),
            row(galeed::body::ANNOTATION, 6, r#"{"note_md":"别家工具","x-other":1}"#),
        ];
        let index = build(&rows);
        assert_eq!(index.rows.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![1, 2], "只收判词与正文全在表内的注记");
        assert_eq!(stale(Some(&index), &rows), 0, "四条带表外成员的注记不算索引欠下的");
        assert_eq!(stale(None, &rows), 2);
    }

    #[test]
    fn the_filters_narrow_by_type_and_by_venue() {
        let rows = vec![
            judgment(1, "买方胜诉", "0xcase1", "0xvenueA"),
            judgment(2, "卖方胜诉", "0xcase2", "0xvenueB"),
            row(galeed::body::ANNOTATION, 3, r#"{"note_md":"买方那一案的更正"}"#),
        ];
        let index = build(&rows);
        assert_eq!(query(&index, "买方", None, None).len(), 2, "全文两条命中");
        assert_eq!(query(&index, "买方", Some(galeed::body::JUDGMENT), None).len(), 1, "类型过滤");
        assert_eq!(query(&index, "", None, Some("0xvenueb")).len(), 1, "场所过滤,大小写不计");
        assert_eq!(query(&index, "", None, None).len(), 3, "词空着即列全部");
        assert!(query(&index, "没有这几个字", None, None).is_empty());
    }

    #[test]
    fn the_index_file_lives_in_the_identity_directory_so_the_archive_carries_it() {
        let data = std::env::temp_dir().join(format!("galeed-precedent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let key = galeed::cryptox::Privkey::from_bytes(&[5u8; 32]).unwrap();
        let addr = galeed::hexform::encode(&key.address());
        galeed_store::identity::bed(&data, &addr).unwrap();
        let at = path(&data, &addr).expect("索引档落得出一条路");
        let idd = galeed_store::places::identity_dir(&data, &addr).expect("身份目录在");
        assert!(at.starts_with(&idd), "**索引住身份目录**,归档束才带得走:{at:?}");
        let index = build(&[judgment(1, "买方胜诉", "0xcase1", "0xvenueA")]);
        write(&data, &addr, &index).expect("写得出去");
        assert_eq!(read(&data, &addr), Some(index));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_ledger_that_grew_says_how_far_behind_the_index_is() {
        let rows = vec![judgment(1, "一", "0xc1", "0xv"), judgment(2, "二", "0xc2", "0xv")];
        let index = build(&rows[..1]);
        assert_eq!(stale(Some(&index), &rows), 1, "差一条即说差一条");
        assert_eq!(stale(Some(&build(&rows)), &rows), 0);
        assert_eq!(stale(None, &rows), 2, "还没建过即差全部");
    }
}
