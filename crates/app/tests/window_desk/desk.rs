use super::*;
use crate::blocktime::Moment;
use crate::clock::Zone;

fn one_color(list: &str, rows: &[(&str, OnChain)]) {
    let keep = |q: &str, from: &str, to: &str| -> Vec<usize> { (0..rows.len()).filter(|i| crate::sift::keep(Zone::Utc, &[rows[*i].0], rows[*i].1.secs(), q, from, to)).collect() };
    assert_eq!(keep("", "2026-10-01", "2026-10-01"), vec![0], "{list}:起止同日只留那一天上链的行");
    assert_eq!(keep("", "2026-09-30", "2026-10-01"), vec![0, 1], "{list}:两头都含");
    assert_eq!(keep("", "", ""), (0..rows.len()).collect::<Vec<_>>(), "{list}:不设即全列");
    assert_eq!(keep(&rows[1].0.to_uppercase(), "", ""), vec![1], "{list}:词不分大小写");
    assert!(!keep("", "2000-01-01", "").contains(&2), "{list}:设了一头即无时刻的行不列");
}

const T1: u64 = 1_790_884_800;
const T0: u64 = T1 - 86_400;

#[test]
fn the_seven_lists_each_filter_by_their_own_on_chain_moments() {
    let (_turn, _) = crate::desk_port::bench::empty();
    let d = std::env::temp_dir().join(format!("onchain-{}", std::process::id()));
    let mut s = Shell::new(d.clone());
    s.chain_id = 7;
    s.moments.put(7, 42, Moment { secs: T1, single: false });
    s.moments.put(7, 41, Moment { secs: T0, single: true });
    for b in [Some(42), Some(41), None] {
        s.seats.push(crate::watch::Seat { block: b, ..crate::watch::Seat::default() });
        s.seat_items.push(crate::watch::Item { chain_id: 7, ..crate::watch::Item::default() });
    }
    one_color("cases", &[("case-a", crate::window::desk::cases::case_at(&s, 0)), ("case-b", crate::window::desk::cases::case_at(&s, 1)), ("case-c", crate::window::desk::cases::case_at(&s, 2))]);
    assert_eq!(chain_at(Zone::Utc, crate::window::desk::cases::case_at(&s, 1)), "2026-09-30 20:00 · 单源", "单源带标,时刻不带区标");
    one_color("commits", &[("by-a", block_at(&s, 7, Some(42))), ("by-b", block_at(&s, 7, Some(41))), ("by-c", block_at(&s, 7, Some(40)))]);
    one_color("roster", &[("v1", block_at(&s, 7, Some(42))), ("v2", block_at(&s, 7, Some(41))), ("v3", block_at(&s, 7, None))]);
    let row = |at: Option<u64>, lamp| crate::ledger::Row { at, lamp, ..ledger_row() };
    let rows = [row(Some(T1), crate::ledger::Lamp::Ok), row(Some(T0), crate::ledger::Lamp::Ok), row(None, crate::ledger::Lamp::Warn)];
    one_color("ledger", &[("#1", crate::window::desk::ledger::row_at(&s, &rows[0])), ("#2", crate::window::desk::ledger::row_at(&s, &rows[1])), ("#3", crate::window::desk::ledger::row_at(&s, &rows[2]))]);
    assert_eq!(crate::window::desk::ledger::row_at(&s, &rows[2]), OnChain::Off, "未上链");
    let ided: Vec<crate::ledger::Row> = rows.iter().enumerate().map(|(i, r)| crate::ledger::Row { entry_id: format!("0xe{i}"), ..r.clone() }).collect();
    let p = |id: &str| crate::window::desk::ledger::precedent_at(&s, Some(&ided), id);
    one_color("precedents", &[("verdict-a", p("0xE0")), ("verdict-b", p("0xe1")), ("verdict-c", p("0xe2"))]);
    assert_eq!(p("0xe9"), OnChain::Off, "账本里没有那一条即未上链");
    let note = include_bytes!("../../testdata/door/d001_note.json");
    let audit = galeed::json::read_open(include_bytes!("../../testdata/door/d021_audit_dispatch_carried.json")).unwrap();
    let with = crate::inbox::Note::of(&note[..], Some(audit)).unwrap();
    let without = crate::inbox::Note::of(&note[..], None).unwrap();
    assert_eq!((crate::window::desk::desk::note_at(&with), crate::window::desk::desk::note_at(&without)), (OnChain::At(Moment { secs: 1500, single: false }), OnChain::NoAudit));
    for list in ["inbox", "passes"] {
        let keep = |n: &crate::inbox::Note, from: &str| crate::sift::keep(Zone::Utc, &[list], crate::window::desk::desk::note_at(n).secs(), "", from, from);
        assert!(keep(&with, "1970-01-01") && !keep(&with, "1970-01-02") && !keep(&without, "1970-01-01"), "{list}");
    }
    let cite = |at| crate::window::desk::desk::cite_at(&crate::served::Cited { case: galeed::json::Value::Null, date: 0, judge: String::new(), at });
    one_color("mirror", &[("cite-a", cite(Some(T1))), ("cite-b", cite(Some(T0))), ("cite-c", cite(None))]);
    let _ = std::fs::remove_dir_all(&d);
}

fn ledger_row() -> crate::ledger::Row {
    crate::ledger::Row { entry_id: String::new(), kind: String::new(), seq: 0, prev: None, lamp: crate::ledger::Lamp::Off, bytes: Vec::new(), anchor_tx: None, anchor_chain: None, included: false, proven: false, at: None }
}

#[test]
fn the_delete_gates_refusal_keeps_this_desks_words() {
    use crate::actions::Refusal;
    assert_eq!(Refusal::KeyBound.as_family().class(), crate::fault::Class::Unknown, "shown as given, not as a family member");
    assert_eq!(Refusal::KeyBound.as_family().said(), crate::lang::t(Refusal::KeyBound.key()));
}

#[test]
fn a_toast_says_the_sentence_and_keeps_the_details_under_details() {
    use crate::actions::Refusal;
    let h = format!("0x{}", "ab".repeat(32));
    let r = Refusal::named(format!("receipt:{h}"));
    let (head, details) = refusal_parts(&r);
    assert_eq!(head, t(Key::RefusalReceipt), "the sentence alone");
    assert_eq!(details.as_deref(), Some(h.as_str()));
    assert!(refusal_details(&r).contains(&h) && refusal_details(&r).ends_with(&r.name()), "the details, then the original text");
    assert_eq!(refusal_sentence(&r), crate::lang::with_detail(&head, &h), "a line on a page keeps both");
    let plain = Refusal::named(crate::desk_fault::Name::PoolEmpty.as_str().to_string());
    assert_eq!(refusal_parts(&plain), (t(Key::RefusalPoolEmpty).to_string(), None), "a sentence with its own colon is not split");
}

#[test]
fn each_failure_after_a_send_has_its_sentence_and_its_details() {
    let (_turn, _) = crate::desk_port::bench::empty();
    use crate::actions::Refusal;
    let say = |w: &str| refusal_sentence(&Refusal::named(w.to_string()));
    let h = format!("0x{}", "ab".repeat(32));
    let other = t(Key::RefusalOther);
    let funds = crate::desk_chainx::Known::of(&galeed_chain::rpc::Trouble::Node("{\"code\":-32000,\"message\":\"insufficient funds\"}".into()));
    let sent = format!("send:{}", funds.key());
    for (w, head) in [
        (sent.clone(), Key::RefusalSend),
        (format!("receipt:{h}"), Key::RefusalReceipt),
        (format!("transaction-refused:{h}"), Key::RefusalTransactionRefused),
        ("store".to_string(), Key::RefusalStore),
        (format!("anchor-uncaptured:{h}"), Key::RefusalAnchorUncaptured),
    ] {
        let said = say(&w);
        assert!(said.starts_with(t(head)) && !said.contains(other), "{w} → {said}");
    }
    assert!(say(&sent).contains(t(funds.sentence())));
    assert!(say(&format!("receipt:{h}")).ends_with(&h), "交易哈希随句交给人");
    let who = crate::lang::who_detail(&[("rpc-1".into(), "0xaa".into()), ("rpc-2".into(), "null".into())]);
    let said = say(&format!("verdict.committed.disagreed:{who}"));
    assert!(said.contains("端点 1 答 0xaa") && said.contains("端点 2 答 null"), "{said}");
    let words = crate::lang::who_detail(&[("rpc-1".into(), r#"logs-unfinished: narrowed too often (8): {"code":"-32005","message":"x, y"}"#.into())]);
    let said = say(&format!("{}:{words}", crate::publish::CHAIN_UNREAD));
    assert!(said.contains(&format!("端点 1 答 {}", t(Key::NetSaidLimited))) && !said.contains("logs-unfinished") && !said.contains(t(Key::RefusalOther)), "victim: one shown the node's own words: {said}");
}

#[test]
fn a_read_failure_and_a_face_that_came_up_as_text_are_said_by_their_names() {
    let (_turn, _) = crate::desk_port::bench::empty();
    use crate::actions::Refusal;
    let say = |w: &str| refusal_sentence(&Refusal::named(w.to_string()));
    let other = t(Key::RefusalOther);
    let e = galeed_venue::read::ReadError::Unread { what: "logs", reading: "disagreed".into(), who: vec![("rpc-1".into(), "[2]".into()), ("rpc-2".into(), "[0]".into())] };
    let said = say(&crate::publish::read_failure(&e));
    assert!(said.starts_with(t(Key::CasesChainUnread)) && said.contains("端点 1 答 [2]") && !said.contains(other), "{said}");
    let face = galeed::json::canonical_text(&galeed::json::read_open(br#"{"ok":false,"refused":"send","send":[]}"#).unwrap());
    let said = say(&face);
    assert!(said.starts_with(t(Key::RefusalSend)) && !said.contains(other), "{said}");
    let why = crate::publish::CommittedRefused { name: crate::publish::COMMITTED_DISAGREED, who: vec![("rpc-1".into(), "[1]".into()), ("rpc-2".into(), "[0]".into())], said: None };
    let said = say(&why.says());
    assert!(said.starts_with(t(Key::VerdictCommittedDisagreed)) && said.contains("端点 1 答 [1]") && said.contains("端点 2 答 [0]"), "{said}");
    let face = galeed_scan::scan::ScanError::NotBorne { chain_id: 11_155_111, what: "logs", reading: "disagreed".into(), who: vec![("rpc-1".into(), "[1]".into()), ("rpc-2".into(), "[0]".into())], unread: Vec::new() }.face();
    let said = say(&crate::publish::says_of(&face));
    assert!(said.starts_with(t(Key::RefusalNoAuditThisRound)) && said.contains("端点 2 答 [0]") && !said.contains(other), "{said}");
    let named = |host: &str| crate::lang::who_named(&format!("OP Sepolia \u{b7} {host}"));
    let face = galeed_scan::scan::ScanError::NotBorne { chain_id: 11_155_111, what: "receipt", reading: "disagreed".into(), who: vec![(named("sepolia.optimism.io"), "ab12".into()), (named("127.0.0.1:8545"), "cd34".into())], unread: Vec::new() }.face();
    let said = say(&crate::publish::says_of(&face));
    assert!(said.contains("OP Sepolia \u{b7} sepolia.optimism.io 答 ab12") && said.contains("OP Sepolia \u{b7} 127.0.0.1:8545 答 cd34") && !said.contains(other), "victim: one told that node 4 differs, with no way to tell which node that is: {said}");
}

#[test]
fn a_stuck_offer_is_said_in_its_own_sentence() {
    let (_turn, _) = crate::desk_port::bench::empty();
    let face = galeed::json::read_open(br#"{"ok":false,"reason":"E_TX_VOID","resend":{"offer":"void"}}"#).unwrap();
    let why = stuck_why(&face);
    assert_eq!(Some(why.as_str()), Key::of_stuck_offer("void").map(crate::lang::t), "{why}");
    assert!(!why.contains("void"), "{why}");
}

#[test]
fn every_rule_name_the_desk_refuses_with_is_said_in_a_sentence() {
    let (_turn, _) = crate::desk_port::bench::empty();
    use crate::cli_app as c;
    let names = [
        crate::archive::R_BAD_ADDR,
        galeed_cli::names::R_READ,
        c::R_NO_COMPLAINT,
        crate::publish::R_DERIVE,
        c::R_NO_NODES,
        c::R_NOT_ENGAGED,
        crate::archive::R_FOREIGN,
        c::R_BROKE,
        c::R_NOT_A_STEP,
        crate::dispatching::HELD_NOT_SERVING,
        c::R_BOOK_UNREAD,
        crate::panel::R_PAPER,
        crate::passes::WHY_PAYLOAD,
        galeed_cli::names::I_PILE,
        crate::work::READ_BROKE,
        c::R_CLASHES,
        crate::exit::R_NOT_IN_BACKUP,
        c::R_NO_DRAFT,
        crate::publish::SHAPE,
        galeed_cli::names::R_SUCCEED_REASON,
        crate::passscan::WHY_UNKNOWN_FILE,
        crate::archive::PENDING_UNMARKED,
        crate::verdict::R_DRAFT_UNREADABLE,
        crate::window::desk::desk::KIT_GONE,
        crate::window::desk_window::ENTER_REFUSED,
        crate::window::desk_window::QUIT_WAITS,
    ];
    for name in names {
        let (head, _) = refusal_parts(&Refusal::named(name.to_string()));
        assert_ne!(head, crate::lang::t(Key::RefusalOther), "{name} 有自己的句子");
        assert!(!head.contains(name), "{name}:{head}");
        let (_, detail) = refusal_parts(&Refusal::named(format!("{}:{name}", galeed_cli::names::R_DESK_RULE)));
        assert!(detail.as_deref().is_some_and(|d| !d.contains(name)), "{name} 作细节时说成句:{detail:?}");
    }
}

#[test]
fn a_family_fault_is_named_by_its_code_and_said_by_the_familys_sentence() {
    for k in crate::fault::Known::ALL.iter().take(12) {
        let f = crate::fault::Fault::known(*k, "evidence");
        let r = Refusal::of(&f);
        assert_eq!(r.name(), k.as_str(), "名是家族的码");
        assert_eq!(refusal_parts(&r).0, crate::lang::t(k.what()), "句子是家族表里那一句");
        assert!(r.fault().raw().contains("evidence"), "证据另放");
    }
}

#[test]
fn a_family_faults_own_sentence_is_said_under_details() {
    let f = crate::window::desk::common::days_typed("abc", 7).expect_err("非整数即拒");
    let r = Refusal::of(&f);
    let (head, details) = refusal_parts(&r);
    assert_eq!(head, f.human(), "头一句是家族那一类");
    let own = crate::lang::filln(Key::DaysNotWhole, &["\"abc\""]);
    assert_eq!(details.as_deref(), Some(own.as_str()), "具体那一句交给详情");
    assert!(refusal_details(&r).contains(&own) && refusal_details(&r).ends_with(&r.name()), "详情先那一句,后代号");
}
