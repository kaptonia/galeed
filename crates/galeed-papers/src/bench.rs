use galeed::body;
use galeed::json::Value;
use galeed_roster::{BenchThree, Logs};

use crate::door::Bench;
use crate::view::{Anchor, Entry, View};

pub const K_BENCH: &str = "bench";
const K_TEXT_MD: &str = "text_md";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Named,
    Pool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seating {
    pub chain_id: u64,
    pub block_number: u64,
    pub block_timestamp: u64,
}

fn answers(e: &Entry, word: &str, track: Track) -> bool {
    e.entry_type == body::AMANAH
        && match track {
            Track::Named => e.id == word,
            Track::Pool => e.body.get(K_TEXT_MD).and_then(Value::as_str).is_some_and(|t| galeed_roster::text_word(t) == word),
        }
}

fn precedes(a: &Anchor, s: &Seating) -> bool {
    if a.chain_id == s.chain_id {
        a.block_number < s.block_number
    } else {
        a.block_timestamp < s.block_timestamp
    }
}

fn existence(view: &View, e: &Entry) -> Vec<Anchor> {
    view.bound(&e.id)
}


pub fn covenant_for<'v>(view: &'v View, word: &str, track: Track, seating: &Seating) -> Option<&'v Entry> {
    let answering = view.entries().iter().filter(|e| answers(e, word, track));
    match track {
        Track::Named => answering.max_by(|a, b| (a.seq, a.id.as_bytes()).cmp(&(b.seq, b.id.as_bytes()))),
        Track::Pool => answering.filter(|e| existence(view, e).iter().any(|a| precedes(a, seating))).max_by(|a, b| (a.seq, a.id.as_bytes()).cmp(&(b.seq, b.id.as_bytes()))),
    }
}

pub fn bench_input(b: Option<&Value>, logs: &Logs, chain: u64) -> Bench {
    let Some(b) = b.filter(|v| !matches!(v, Value::Null)) else { return Bench::Absent };
    match galeed_roster::bench_value(logs, chain, b) {
        BenchThree::Null => Bench::Absent,
        BenchThree::Unresolved => Bench::Unresolved,
        BenchThree::Sorted(list) => Bench::Resolved(list),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{addr, entry, id, input, key, record};

    #[test]
    fn the_covenant_is_the_latest_version_that_existed_before_the_seating_by_its_line() {
        let k = key(1);
        let j = addr(&k);
        let g = entry(&k, 0, None, "genesis", r#"{"statement_md":""}"#);
        let v1 = entry(&k, 1, Some(&id(&g)), "amanah", r#"{"bench":["0x1111111111111111111111111111111111111111"],"text_md":"一版","version":1}"#);
        let v2 = entry(&k, 2, Some(&id(&v1)), "amanah", r#"{"text_md":"二版","version":2}"#);
        let note = entry(&k, 3, Some(&id(&v2)), "annotation", r#"{"note_md":"后续"}"#);
        let recs = vec![
            record(1, &j, "counted", &id(&g), Some(&g)),
            record(2, &j, "counted", &id(&v1), Some(&v1)),
            record(9, &j, "counted", &id(&v2), Some(&v2)),
            record(5, &j, "counted", &id(&note), Some(&note)),
        ];
        let view = View::of(&galeed::audit::read_input(&input(&j, &recs, &[j.clone()])).unwrap());
        let seat = |block| Seating { chain_id: 1, block_number: block, block_timestamp: block };
        let w1 = galeed_roster::text_word("一版");
        let w2 = galeed_roster::text_word("二版");
        assert_eq!(covenant_for(&view, &w1, Track::Pool, &seat(3)).map(|e| e.seq), Some(1));
        assert!(covenant_for(&view, &w2, Track::Pool, &seat(5)).is_none(), "界不早于落座:同块不算在先");
        assert_eq!(covenant_for(&view, &w2, Track::Pool, &seat(6)).map(|e| e.seq), Some(2), "取同线后续条目的最早计入锚为界");
        assert_eq!(covenant_for(&view, &id(&v1), Track::Named, &seat(6)).map(|e| e.seq), Some(1));
        assert_eq!(covenant_for(&view, &id(&v2), Track::Named, &seat(1)).map(|e| e.seq), Some(2), "点名席:锚晚于落座照取");
        let other = Seating { chain_id: 7, block_number: 0, block_timestamp: 6 };
        assert_eq!(covenant_for(&view, &w2, Track::Pool, &other).map(|e| e.seq), Some(2));
    }

    #[test]
    fn a_covenant_without_a_bench_asks_no_bench_question_and_no_row_reads_a_clock() {
        let logs = Logs::default();
        let a = "0x1111111111111111111111111111111111111111";
        assert!(matches!(bench_input(None, &logs, 1), Bench::Absent), "缺省递 null");
        assert!(matches!(bench_input(Some(&Value::Null), &logs, 1), Bench::Absent), "null 递 null");
        let arr = Value::Arr(vec![Value::Str(a.into())]);
        assert!(matches!(bench_input(Some(&arr), &logs, 1), Bench::Resolved(l) if l == vec![a.to_string()]), "数组一行");
        let ptr = Value::Str(galeed_roster::pointer_string(1, a));
        assert!(matches!(bench_input(Some(&ptr), &logs, 1), Bench::Unresolved), "指针指的行会解不出即 unresolved");
        assert!(matches!(bench_input(Some(&Value::Bool(true)), &logs, 1), Bench::Unresolved));
    }
}
