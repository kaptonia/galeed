use super::*;
use galeed::json::Value;

fn doc(seq: u64, kind: &str, body: &str) -> crate::ledger::Row {
    let (_, bytes) = crate::retire::signed_entry(0x31, seq, kind, body);
    let id = galeed::hexform::encode(&galeed::cryptox::sha256(&bytes));
    crate::ledger::Row { entry_id: id, kind: kind.into(), seq, prev: None, lamp: Lamp::Ok, bytes, anchor_tx: None, anchor_chain: None, included: true, proven: true, at: None }
}

fn four() -> [(crate::ledger::Row, String, &'static str); 4] {
    let who = |b: &str| format!("0x{}", b.repeat(20));
    let id = format!("0x{}", "e4".repeat(32));
    [
        (doc(1, galeed_payout::KIND, &format!(r#"{{"act":"referral","broker":"{}","chainId":1,"from":1,"payout":"{}","schedule":[{{"bps":1000,"days":90}}],"until":9}}"#, who("b1"), who("f0"))), who("b1"), "分成声明"),
        (doc(2, galeed_payout::KIND, &format!(r#"{{"act":"client","client":"{}","declaration":"{id}"}}"#, who("c2"))), who("c2"), "添加客户"),
        (doc(3, galeed_payout::KIND, &format!(r#"{{"act":"dues","bps":300,"chainId":1,"from":1,"split":{{"payee":"{}"}},"until":9}}"#, who("d3"))), who("d3"), "会费声明"),
        (doc(4, galeed_payout::KIND, &format!(r#"{{"act":"consent","by":"{id}","replaces":"0x{}"}}"#, "aa".repeat(32))), id, "同意更换"),
    ]
}

fn unknown(rows: &[&crate::ledger::Row]) -> Value {
    let row = |r: &&crate::ledger::Row| Value::Obj(vec![("seq".into(), Value::Int(r.seq)), ("entryType".into(), Value::Str(r.kind.clone())), ("entry_id".into(), Value::Str(r.entry_id.clone()))]);
    let none = || Value::Arr(Vec::new());
    Value::Obj(vec![("findings".into(), none()), ("missing".into(), none()), ("malformed".into(), none()), ("void".into(), none()), ("unproven".into(), none()), ("anchored".into(), none()), ("unknown_type".into(), Value::Arr(rows.iter().map(row).collect()))])
}

fn verdict_over(rows: &[&crate::ledger::Row]) -> Option<crate::shell::Verdict> {
    let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    sh.audit = Some(crate::shell::AuditRead { label: galeed::tokens::Label::Complete.as_str().to_string(), complete: true, broken: false, entries: rows.len(), report: unknown(rows), unanswered: Vec::new(), unproven: Vec::new(), asked: 2, single_source: false, fragment: Value::Null, at: 0.0, mark: sh.book_mark, seen: None, rows_gen: sh.rows_gen, nodes: sh.endpoints.clone() });
    sh.ledger_verdict()
}

#[test]
fn a_ledger_that_carries_payout_documents_is_normal_and_a_foreign_type_still_is_not() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x31; 16], "judge");
    let docs = four();
    let own: Vec<&crate::ledger::Row> = docs.iter().map(|(r, _, _)| r).collect();
    assert_eq!(verdict_over(&own), Some(crate::shell::Verdict::Normal), "victim: a judge who declared a broker's share, whose ledger says abnormal from then on");
    let foreign = doc(5, "someone.else/1", "{}");
    let later = doc(6, "galeed.payout/2", r#"{"act":"referral"}"#);
    for other in [&foreign, &later] {
        let mut mixed = own.clone();
        mixed.push(other);
        assert_eq!(verdict_over(&mixed), Some(crate::shell::Verdict::Abnormal), "{} is still nobody's here", other.kind);
    }
}

#[test]
fn every_place_that_lists_entries_says_which_payout_document_it_is_and_for_whom() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x31; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let docs = four();
    let own: Vec<&crate::ledger::Row> = docs.iter().map(|(r, _, _)| r).collect();
    for (r, who, what) in &docs {
        let who = crate::window::desk::rail::short(who);
        for (place, said) in [("the ledger, its search and recent entries", format!("{} {}", kind_line(&r.kind), summary_line(r))), ("a notice", named_line(r))] {
            assert!(said.contains(what) && said.contains(&who) && !said.contains(galeed_payout::KIND), "{place}: {said}");
        }
        assert_eq!(kind_line(&r.kind), "分成文书");
    }
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.ledger = Some(crate::ledger::Read::of(docs.iter().map(|(r, _, _)| r.clone()).collect()));
    let words: Vec<String> = crate::window::desk::alerts::types_said(&s, &unknown(&own)).into_iter().map(|(_, note, _)| note).collect();
    for (_, who, what) in &docs {
        assert!(words.iter().any(|w| w.contains(what) && w.contains(&crate::window::desk::rail::short(who))), "the self-audit: {what} in {words:?}");
    }
}
