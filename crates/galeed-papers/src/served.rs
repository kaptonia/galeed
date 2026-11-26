use std::collections::BTreeSet;

use galeed_roster::{BenchThree, Logs};

use crate::view::View;

pub fn judge_seat(note_judge: &str, view: Option<&View>) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::from([note_judge.to_string()]);
    if let Some(v) = view {
        out.extend(v.entries().iter().map(|e| e.judge.clone()));
    }
    out
}

pub fn guild_seat(guild_final: &str) -> BTreeSet<String> {
    BTreeSet::from([guild_final.to_string()])
}

pub fn served_addresses(serves: &[String], logs: &Logs) -> Vec<String> {
    let list = galeed::json::Value::Arr(serves.iter().map(|a| galeed::json::Value::Str(a.clone())).collect());
    match galeed_roster::bench_array(logs, &list) {
        BenchThree::Sorted(all) => all,
        _ => Vec::new(),
    }
}


pub fn served(serves: &[String], logs: &Logs, seat: &BTreeSet<String>) -> bool {
    served_addresses(serves, logs).iter().any(|a| seat.contains(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed_roster::{Accession, Declaration};

    fn a(n: u8) -> String {
        format!("0x{}", format!("{:02x}", n).repeat(20))
    }

    #[test]
    fn a_seat_that_moved_its_key_is_served_under_the_old_and_the_new_address() {
        let logs = Logs {
            declarations: vec![Declaration { emitter: a(1), block_number: 1, log_index: 0, to: a(2) }],
            accessions: vec![Accession { emitter: a(2), block_number: 1, log_index: 1, holder: a(1), root: a(1) }],
            ..Logs::default()
        };
        assert!(served(&[a(1)], &logs, &judge_seat(&a(2), None)), "旧址的继任即新址");
        assert!(served(&[a(2)], &logs, &judge_seat(&a(1), None)), "记录的每一把钥:列新址也服务旧钥所签");
        assert!(!served(&[a(3)], &logs, &judge_seat(&a(2), None)));
        assert!(served(&[a(1)], &logs, &guild_seat(&a(2))), "行会以终址比");
        assert!(!served(&[], &logs, &guild_seat(&a(2))), "空单不服务谁");
    }
}
