use galeed::audit::{Retirements, Signed};
use galeed::json::Value;
use std::collections::BTreeMap;
use std::path::Path;

fn lower(s: &str) -> String {
    let t = s.trim().to_ascii_lowercase();
    if t.starts_with("0x") { t } else { format!("0x{t}") }
}

pub const NOT_OWED: &str = "signed-after-hand-off";

pub fn hand_offs(items: &[Vec<u8>]) -> Vec<(String, Vec<u8>)> {
    items
        .iter()
        .filter_map(|b| galeed::entry::check(b).ok())
        .filter(|e| galeed_cli::ledger::HAND_OFF_KINDS.contains(&e.kind))
        .map(|e| (lower(&e.author), e.bytes))
        .collect()
}

pub fn signed_items(items: &[Vec<u8>]) -> BTreeMap<String, Signed> {
    items.iter().filter_map(|b| galeed::audit::signed_of(b).map(|s| (galeed::hexform::encode(&galeed::cryptox::sha256(b)), s))).collect()
}

pub fn kit_retirements(kits: &Path, items: &[Vec<u8>]) -> Retirements {
    let mut rows: Vec<(u64, Signed)> = Vec::new();
    for b in items {
        let Some(signed) = galeed::audit::signed_of(b).filter(|s| s.hands_off) else { continue };
        let id = galeed::hexform::encode(&galeed::cryptox::sha256(b));
        if let Some(s) = crate::onchain::kit_kept(kits, &id).of(&id).filter(|s| s.entry.as_deref() == Some(b.as_slice())) {
            rows.push((s.block_timestamp, signed));
        }
    }
    galeed::audit::retirements_of(rows.iter().map(|(t, s)| (*t, Some(s))))
}

pub fn kept_at(retire: &Retirements, sender: &str, at: u64, carried: Option<&Signed>) -> bool {
    !galeed::audit::has_retired(retire, &lower(sender), at, carried)
}

pub fn kit_counts(kits: &Path, bytes: &[u8], retire: &Retirements) -> bool {
    let carried = galeed::audit::signed_of(bytes);
    crate::onchain::kit_counted_if(kits, bytes, |s| kept_at(retire, &galeed::hexform::encode(&s.sender), s.block_timestamp, carried.as_ref()))
}

pub fn kept_counts(kept: &crate::onchain::KitKept, bytes: &[u8], retire: &Retirements) -> bool {
    let carried = galeed::audit::signed_of(bytes);
    kept.counts(bytes, |s| kept_at(retire, &galeed::hexform::encode(&s.sender), s.block_timestamp, carried.as_ref()))
}

pub fn held_of(found: &[(String, String, u64)], me: &str, retire: &Retirements, signed: &BTreeMap<String, Signed>) -> Vec<String> {
    held_at_of(found, me, retire, signed).into_iter().map(|i| found[i].1.to_ascii_lowercase()).collect()
}

fn held_at_of(found: &[(String, String, u64)], me: &str, retire: &Retirements, signed: &BTreeMap<String, Signed>) -> Vec<usize> {
    let me = lower(me);
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<usize> = Vec::new();
    for (i, (sender, hash, at)) in found.iter().enumerate() {
        let hash = hash.to_ascii_lowercase();
        if (lower(sender) == me || kept_at(retire, sender, *at, signed.get(&hash))) && !seen.contains(&hash) {
            seen.push(hash);
            out.push(i);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn held_on_chain(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], me: &[u8; 20], senders: &[[u8; 20]], items: &[Vec<u8>], hashes: &[[u8; 32]], seat: Option<(&std::path::Path, &str)>) -> Result<Vec<(String, [u8; 32])>, String> {
    let mut times: BTreeMap<u64, u64> = BTreeMap::new();
    let mut all: Vec<[u8; 20]> = vec![*me];
    for s in senders {
        if !all.contains(s) {
            all.push(*s);
        }
    }
    let signed = signed_items(items);
    let mut asked: Vec<[u8; 32]> = hashes.to_vec();
    for id in signed.iter().filter(|(_, s)| s.hands_off).map(|(id, _)| id) {
        if let Some(h) = galeed::hexform::decode(id).and_then(|b| <[u8; 32]>::try_from(b).ok()) {
            if !asked.contains(&h) {
                asked.push(h);
            }
        }
    }
    galeed_cli::v1::anchors_ahead(net, eps, chain, registry, &all);
    let found: Vec<_> = all.iter().map(|s| (s, galeed_cli::v1::anchors_found(net, eps, chain, registry, s, &asked))).collect();
    let blocks: Vec<u64> = found.iter().map_while(|(_, f)| f.as_ref().ok()).flatten().map(|f| f.block).collect();
    match seat {
        Some((data, addr)) => {
            let book = crate::blocktime::settle(data, addr, &net.wire, eps, chain, &blocks);
            for b in &blocks {
                if let Some(m) = book.of(chain, *b).filter(|m| !m.single) {
                    times.insert(*b, m.secs);
                }
            }
        }
        None => galeed_chain::chaintime::times_ahead(&net.wire, eps, chain, &blocks),
    }
    let mut time_of = |block: u64| -> Result<u64, String> {
        if let Some(t) = times.get(&block) {
            return Ok(*t);
        }
        let t = galeed_chain::chaintime::block_time(&net.wire, eps, chain, block).seconds.ok_or_else(|| galeed_cli::names::R_READ.to_string())?;
        times.insert(block, t);
        Ok(t)
    };
    let mut rows: Vec<(String, String, u64)> = Vec::new();
    let mut txs: Vec<[u8; 32]> = Vec::new();
    for (s, f) in found {
        for f in f.map_err(|face| crate::publish::says_of(&face))? {
            rows.push((galeed::hexform::encode(s), galeed::hexform::encode(&f.hash), time_of(f.block)?));
            txs.push(f.tx);
        }
    }
    let retire = galeed::audit::retirements_of(rows.iter().filter_map(|(_, h, t)| signed.get(h).filter(|s| s.hands_off).map(|s| (*t, Some(s)))));
    let wanted: Vec<String> = hashes.iter().map(|h| galeed::hexform::encode(h)).collect();
    let (rows, txs): (Vec<(String, String, u64)>, Vec<[u8; 32]>) = rows.into_iter().zip(txs).filter(|((_, h, _), _)| wanted.contains(h)).unzip();
    Ok(held_at_of(&rows, &galeed::hexform::encode(me), &retire, &signed).into_iter().map(|i| (rows[i].1.to_ascii_lowercase(), txs[i])).collect())
}

pub fn signed_after_hand_off(items: &[Vec<u8>]) -> Vec<String> {
    crate::scanx::signed_after_hand_off(items)
}


pub fn card_in_ledger(r: crate::namecard::Reading, pile: Option<&[Vec<u8>]>) -> crate::namecard::Reading {
    match (&r, pile) {
        (crate::namecard::Reading::Card { at: judge, .. }, Some(items)) if hand_offs(items).iter().any(|(k, _)| *k == lower(judge)) => crate::namecard::Reading::Unread(crate::namecard::R_STRANGER.to_string()),
        _ => r,
    }
}

pub fn ledger_for_card(data: &Path, account: &str, judge: &str) -> Option<Vec<Vec<u8>>> {
    if crate::moves::of_record(data, account, judge) {
        return crate::ledger::read(data, account).rows().ok().map(|rows| rows.iter().map(|r| r.bytes.clone()).collect());
    }
    crate::roster::member_copies(data, account, judge)
}

pub fn card_on_desk(w: &crate::publish::Wire, data: &Path, account: &str, judge: &str) -> Result<crate::namecard::Reading, String> {
    crate::namecard::read(w, judge).map(|r| card_in_ledger(r, ledger_for_card(data, account, judge).as_deref()))
}

pub fn face(held: &[String]) -> Value {
    Value::Arr(held.iter().map(|h| Value::Str(h.clone())).collect())
}

#[cfg(test)]
pub(crate) fn signed_succession(seed: u8, to: &str) -> (String, Vec<u8>) {
    signed_entry(seed, 1, "succession", &format!(r#"{{"to":"{to}","kind":"keyrotation","effective":0,"statement_md":""}}"#))
}

#[cfg(test)]
pub(crate) fn signed_entry(seed: u8, seq: u64, entry_type: &str, body: &str) -> (String, Vec<u8>) {
    let k = galeed::cryptox::Privkey::from_bytes(&[seed; 32]).unwrap();
    let judge = galeed::hexform::encode(&k.address());
    let mut six = vec![
        ("body".to_string(), galeed::json::read(body.as_bytes()).unwrap()),
        ("entryType".to_string(), Value::Str(entry_type.into())),
        ("judge".to_string(), Value::Str(judge.clone())),
        ("prev".to_string(), Value::Str(galeed::hexform::encode(&[0xab; 32]))),
        ("seq".to_string(), Value::Int(seq)),
        ("spec".to_string(), Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(&k, &galeed::json::canonical(&Value::Obj(six.clone())).unwrap(), galeed::literals::SEAT_JUDGE, galeed::LAW).unwrap();
    six.push(("sig".to_string(), Value::Str(galeed::hexform::encode(&signed.sig))));
    (judge, galeed::json::canonical(&Value::Obj(six)).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anchor_counts_as_held_only_from_the_current_key_or_where_its_sender_had_not_retired() {
        let (old, new) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let retire: Retirements = [(old.to_string(), galeed::audit::Retirement { at: 100, seq: 2 })].into_iter().collect();
        let sig = |judge: &str, seq: u64| Signed { judge: judge.to_string(), seq, hands_off: false };
        let signed: BTreeMap<String, Signed> = [("0xbb".to_string(), sig(old, 1)), ("0xbe".to_string(), sig(old, 3)), ("0xbf".to_string(), sig(new, 3))].into_iter().collect();
        let row = |sender: &str, hash: &str, at: u64| (sender.to_string(), hash.to_string(), at);
        let found = vec![row(old, "0xaa", 99), row(old, "0xbb", 100), row(old, "0xbe", 100), row(old, "0xbf", 100), row(old, "0xb0", 100), row(old, "0xcc", 101), row(new, "0xdd", 500)];
        assert_eq!(held_of(&found, new, &retire, &signed), vec!["0xaa", "0xbb", "0xbf", "0xb0", "0xdd"], "before the retirement; in its second at or before the retiring seq, another key's, no entry read; the current key's");
        assert_eq!(held_of(&found, new, &BTreeMap::new(), &signed), vec!["0xaa", "0xbb", "0xbe", "0xbf", "0xb0", "0xcc", "0xdd"], "no retirement: every lineage anchor holds");
    }

    #[test]
    fn a_kept_kit_is_judged_once_and_again_when_its_file_moves() {
        let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/kit-carried-counted.json")).expect("the kit fixture");
        let kits = std::env::temp_dir().join(format!("gl-judged-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kits);
        std::fs::create_dir_all(&kits).unwrap();
        let galeed::kit::Judgment::Shows(s) = galeed::kit::judge(&galeed::json::read_open(&raw).unwrap()) else { panic!("the fixture shows a record") };
        let id = galeed::hexform::encode(&s.hash);
        let at = kits.join(galeed_cli::names::kit_file(&id));
        let shown = || crate::onchain::kit_kept(&kits, &id).of(&id).is_some();
        let judged = crate::onchain::judgings;
        assert!(!shown(), "no file: nothing");
        std::fs::write(&at, &raw).unwrap();
        let from = judged();
        assert!(shown() && shown() && shown());
        assert_eq!(judged() - from, 1, "victim: a judge with a thousand kits whose window proves each of them again at every reading");
        std::fs::write(&at, b"{}").unwrap();
        assert!(!shown(), "the file moved: judged again");
        std::fs::remove_file(&at).unwrap();
        assert!(!shown(), "the file went: nothing");
        std::fs::write(&at, &raw).unwrap();
        assert!(shown());
        let _ = std::fs::remove_dir_all(&kits);
    }

    #[test]
    fn a_kit_of_a_record_sent_after_its_senders_retirement_counts_nothing() {
        let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/kit-carried-counted.json")).expect("the kit fixture");
        let kits = std::env::temp_dir().join(format!("gl-retire-kits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kits);
        std::fs::create_dir_all(&kits).unwrap();
        let galeed::kit::Judgment::Shows(s) = galeed::kit::judge(&galeed::json::read_open(&raw).unwrap()) else { panic!("the fixture shows a record") };
        let entry = s.entry.clone().unwrap();
        std::fs::write(kits.join(galeed_cli::names::kit_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&entry)))), &raw).unwrap();
        let sender = galeed::hexform::encode(&s.sender);
        let at = |t: u64| -> Retirements { [(sender.clone(), galeed::audit::Retirement { at: t, seq: 0 })].into_iter().collect() };
        assert!(kit_counts(&kits, &entry, &BTreeMap::new()), "no retirement");
        assert!(kit_counts(&kits, &entry, &at(s.block_timestamp)), "sent at the retirement's own second, its bytes no entry: kept");
        assert!(!kit_counts(&kits, &entry, &at(s.block_timestamp - 1)), "sent after the retirement: proves nothing");
        assert!(kit_retirements(&kits, std::slice::from_ref(&entry)).is_empty(), "an entry that is no hand-off retires no one");
        let _ = std::fs::remove_dir_all(&kits);
    }

    #[test]
    fn the_desk_asks_the_cores_retirement_with_what_the_record_carries() {
        let (a, hand) = signed_entry(0x41, 2, "succession", r#"{"to":"0x2222222222222222222222222222222222222222","kind":"keyrotation","effective":0,"statement_md":""}"#);
        let (_, before) = signed_entry(0x41, 1, "annotation", r#"{"note_md":"before"}"#);
        let (_, past) = signed_entry(0x41, 3, "annotation", r#"{"note_md":"past"}"#);
        let retire = galeed::audit::retirements_of([(100, galeed::audit::signed_of(&hand).as_ref())]);
        assert_eq!(retire.get(&a), Some(&galeed::audit::Retirement { at: 100, seq: 2 }));
        let read = |b: &[u8]| galeed::audit::signed_of(b);
        assert!(kept_at(&retire, &a.to_ascii_uppercase().replacen("0X", "0x", 1), 100, read(&before).as_ref()), "at or before the retiring seq: kept (any letter case)");
        assert!(kept_at(&retire, &a, 100, read(&hand).as_ref()), "the hand-off itself: kept");
        assert!(!kept_at(&retire, &a, 100, read(&past).as_ref()), "past the retiring seq, in that second: not kept");
        assert!(kept_at(&retire, &a, 100, None), "a record with no entry read: kept");
        assert!(!kept_at(&retire, &a, 101, None), "a later second: not kept");
        assert!(kept_at(&retire, "0x2222222222222222222222222222222222222222", 100, read(&past).as_ref()), "the successor's record: its own retirement (none)");
    }

    #[test]
    fn what_a_ceding_key_signed_past_its_hand_off_is_owed_by_nobody() {
        let (_, hand) = signed_entry(0x41, 2, "succession", r#"{"to":"0x2222222222222222222222222222222222222222","kind":"keyrotation","effective":0,"statement_md":""}"#);
        let (_, before) = signed_entry(0x41, 1, "annotation", r#"{"note_md":"before"}"#);
        let (_, past) = signed_entry(0x41, 3, "annotation", r#"{"note_md":"past"}"#);
        let (_, other) = signed_entry(0x42, 3, "annotation", r#"{"note_md":"successor"}"#);
        let id = |b: &[u8]| galeed::hexform::encode(&galeed::cryptox::sha256(b));
        assert_eq!(signed_after_hand_off(&[before.clone(), hand.clone(), past.clone(), other.clone(), b"not an entry".to_vec()]), vec![id(&past)]);
        assert!(signed_after_hand_off(&[before, past, other]).is_empty(), "no hand-off in the ledger: everything is owed");
    }

    #[test]
    fn a_card_whose_judge_handed_off_in_its_ledger_is_a_strangers() {
        let card = |judge: &str| crate::namecard::Reading::Card { at: judge.to_string(), name: Some("n".into()), home: None, note_md: None, word: "0x00".into(), block: 1 };
        let junk: Vec<Vec<u8>> = vec![b"not an entry".to_vec()];
        assert_eq!(card_in_ledger(card("0x1111111111111111111111111111111111111111"), None), card("0x1111111111111111111111111111111111111111"), "no ledger: the book's half alone");
        assert_eq!(card_in_ledger(card("0x1111111111111111111111111111111111111111"), Some(&junk)), card("0x1111111111111111111111111111111111111111"), "no hand-off in the ledger");
        let (judge, hand) = signed_succession(0x31, "0x2222222222222222222222222222222222222222");
        assert_eq!(hand_offs(std::slice::from_ref(&hand)).len(), 1, "the fixture is a hand-off the core reads");
        assert_eq!(card_in_ledger(card(&judge), Some(std::slice::from_ref(&hand))), crate::namecard::Reading::Unread(crate::namecard::R_STRANGER.to_string()), "the judge handed off: a stranger's card");
        assert_eq!(card_in_ledger(card("0x1111111111111111111111111111111111111111"), Some(std::slice::from_ref(&hand))), card("0x1111111111111111111111111111111111111111"), "another key's hand-off leaves this card");
    }
}
