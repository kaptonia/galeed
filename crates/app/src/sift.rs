use crate::clock::Zone;

pub fn words(hay: &[&str], query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || hay.iter().any(|h| h.to_lowercase().contains(&q))
}

pub fn keep(zone: Zone, hay: &[&str], at: Option<u64>, query: &str, from: &str, to: &str) -> bool {
    words(hay, query) && crate::when::within_in(zone, at, from, to)
}


pub struct Hay<'a> {
    labels: &'a [(String, String)],
    all: Vec<String>,
}

impl<'a> Hay<'a> {
    pub fn of(labels: &'a [(String, String)]) -> Hay<'a> {
        Hay { labels, all: Vec::new() }
    }

    pub fn full(mut self, value: &str) -> Self {
        let written = crate::roster::written_address(value);
        self.all.extend(self.labels.iter().filter(|(a, _)| *a == written).map(|(_, l)| l.clone()));
        self.all.push(value.to_string());
        self
    }

    pub fn case(self, case: &galeed::json::Value) -> Self {
        use galeed::json::Value;
        match case {
            Value::Str(s) => self.full(s),
            Value::Obj(m) => m.iter().fold(self, |hay, (_, v)| hay.case(v)),
            _ => self,
        }
    }

    pub fn shown<T: Into<String>>(mut self, words: impl IntoIterator<Item = T>) -> Self {
        self.all.extend(words.into_iter().map(Into::into));
        self
    }
}

pub fn held<'a>(zone: Zone, hay: impl FnOnce() -> Hay<'a>, at: Option<u64>, query: &str, from: &str, to: &str) -> bool {
    if query.trim().is_empty() {
        return keep(zone, &[], at, query, from, to);
    }
    let hay = hay().all;
    keep(zone, &hay.iter().map(String::as_str).collect::<Vec<_>>(), at, query, from, to)
}

pub fn kept<'a>(zone: Zone, rows: impl IntoIterator<Item = (Vec<&'a str>, Option<u64>)>, query: &str, from: &str, to: &str) -> Vec<usize> {
    rows.into_iter().enumerate().filter(|(_, (hay, at))| keep(zone, hay, *at, query, from, to)).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_is_found_by_its_whole_id_its_whole_place_a_noted_name_and_what_the_row_shows() {
        let (id, place, who) = (format!("0x{}", "5e".repeat(32)), format!("0x{}", "44".repeat(20)), format!("0x{}", "a1".repeat(20)));
        let case = galeed::json::read_open(format!("{{\"chainId\":1,\"contract\":\"{place}\",\"id\":\"{id}\",\"kind\":\"evm\"}}").as_bytes()).unwrap();
        let labels = vec![(who.clone(), "北岸判官".to_string()), (id.clone(), "相机退货".to_string())];
        let found = |q: &str| held(Zone::Utc, || Hay::of(&labels).case(&case).full(&who).shown(["案件:0x4444…4444 · 0x5e5e…5e5e"]), None, q, "", "");
        for q in [id.as_str(), &id.to_uppercase().replace("0X", "0x"), place.as_str(), who.as_str(), "0x5e5e…", "北岸", "相机", ""] {
            assert!(found(q), "{q}");
        }
        assert!(!found(&format!("0x{}", "77".repeat(32))), "another case's id finds nothing");
        assert!(!found("0x5e5e...5e5e"));
    }

    #[test]
    fn every_search_of_the_desk_asks_the_one_that_gives_the_whole_values() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
        let mut by_hand = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let src = std::fs::read_to_string(e.path()).unwrap();
            if src.contains("sift::keep(") || src.contains("sift::words(") {
                by_hand.push(e.file_name());
            }
        }
        assert!(by_hand.is_empty(), "a search that puts its own values together: {by_hand:?}");
    }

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
