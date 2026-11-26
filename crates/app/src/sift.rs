use crate::clock::Zone;

pub fn words(hay: &[&str], query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || hay.iter().any(|h| h.to_lowercase().contains(&q))
}

pub fn keep(zone: Zone, hay: &[&str], at: Option<u64>, query: &str, from: &str, to: &str) -> bool {
    words(hay, query) && crate::when::within_in(zone, at, from, to)
}


pub fn kept<'a>(zone: Zone, rows: impl IntoIterator<Item = (Vec<&'a str>, Option<u64>)>, query: &str, from: &str, to: &str) -> Vec<usize> {
    rows.into_iter().enumerate().filter(|(_, (hay, at))| keep(zone, hay, *at, query, from, to)).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_a_folded_substring_and_days_hold_both_ends() {
        let t = 1_790_884_800u64;
        let rows = vec![(vec!["#3", "买卖纠纷 ERAVON"], Some(t)), (vec!["#4", "另一件"], None)];
        assert_eq!(kept(Zone::Utc, rows.clone(), "eravon", "", ""), vec![0], "不分大小写");
        assert_eq!(kept(Zone::Utc, rows.clone(), "#4", "", ""), vec![1], "序号也是可搜的");
        assert_eq!(kept(Zone::Utc, rows.clone(), "", "2026-10-01", "2026-10-01"), vec![0], "起止两日都含");
        assert_eq!(kept(Zone::Utc, rows.clone(), "", "", "2026-09-30"), Vec::<usize>::new());
        assert_eq!(kept(Zone::Utc, rows.clone(), "", "", ""), vec![0, 1], "不设即全列,无时刻的行也列");
        assert_eq!(kept(Zone::Utc, rows, "", "2020-01-01", ""), vec![0], "设了一头即无时刻的行不列");
    }
}
