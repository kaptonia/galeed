use crate::key::Address;
use galeed::json::Value;
use galeed::tokens::EntryType;

pub fn handed_over(items: &[Vec<u8>], mine: Option<Address>) -> Option<String> {
    let me = mine?.hex();
    let entries: Vec<galeed::entry::Entry> = items.iter().filter_map(|b| galeed::entry::check(b).ok()).collect();
    let mut roots: Vec<&str> = entries.iter().filter(|e| e.seq == 0).map(|e| e.author.as_str()).collect();
    roots.sort_unstable();
    roots.dedup();
    let [root] = roots.as_slice() else { return None };
    let values: Vec<Value> = entries.iter().map(|e| e.value.clone()).collect();
    let lineage = galeed::audit::lineage_local(root, &values);
    let mut best: Option<(u64, String, String)> = None;
    let mut wrote = false;
    for e in entries.iter().filter(|e| e.kind == EntryType::Succession && lineage.iter().any(|k| k.eq_ignore_ascii_case(&e.author))) {
        let Some(to) = e.body.get("to").and_then(Value::as_str) else { continue };
        if e.author.eq_ignore_ascii_case(&me) {
            wrote = true;
        }
        let id = galeed::hexform::encode(&e.id);
        if best.as_ref().map(|(s, bid, _)| (e.seq, &id) > (*s, bid)).unwrap_or(true) {
            best = Some((e.seq, id, to.to_string()));
        }
    }
    if !wrote {
        return None;
    }
    best.filter(|(_, _, to)| !to.eq_ignore_ascii_case(&me)).map(|(_, _, to)| to)
}
