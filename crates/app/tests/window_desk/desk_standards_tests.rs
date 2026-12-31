use super::*;
use galeed::json::Value;

const MIKNAH: &str = "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281";
const ERAVON: &str = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";

fn five() -> Vec<String> {
    (0xb1..=0xb5u64).map(|i| format!("0x{i:040x}")).collect()
}

fn seat(case: u8, at: u8, seat: u64, rungs: u64, state: u64, code: &str) -> watch::Seat {
    watch::Seat {
        case_id: format!("0x{}", format!("{case:02x}").repeat(32)),
        seat,
        at: format!("0x{}", format!("{at:02x}").repeat(20)),
        accepted: 1,
        state,
        state_name: galeed_venue::seat::STATES[state as usize].into(),
        rungs,
        parties: five(),
        code: code.into(),
        amount: crate::money::Raw::units(3_000),
        ..watch::Seat::default()
    }
}

fn judge(n: u8, seats: Vec<watch::Seat>) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[n; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.cases_read = true;
    s.seat_items = seats.iter().map(|x| watch::Item { chain_id: 1, standard: true, code_hash: x.code.clone(), ..watch::Item::default() }).collect();
    s.seats = seats;
    s.cases_filter = Shelf::ALL.iter().position(|f| *f == Shelf::InHand).expect("in progress");
    crate::lang::set(crate::lang::Lang::Zh);
    (turn, s)
}

fn drawn(s: &mut Shell, mut page: impl FnMut(&mut egui::Ui, &mut Shell)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| page(ui, s));
        got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    got
}

fn resolved(s: &Shell, quote: crate::resolve::Quote) -> Vec<crate::resolve::Resolved> {
    use crate::resolve::{Accept, Hit, Key as Found, Resolved};
    s.seats.iter().map(|x| Resolved { case_id: x.case_id.clone(), seat: x.seat, hit: Some(Hit { key: Found::Text, entry_id: "0xe1".into(), version: 1, track: "personal".into() }), guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(1), quote: quote.clone(), accept: Accept::Agrees }).collect()
}

fn contract() -> Vec<watch::Seat> {
    vec![seat(1, 0xc1, 0, 0, 0, MIKNAH), seat(1, 0xc1, 2, 3, 1, MIKNAH), seat(1, 0xc1, 3, 3, 0, MIKNAH), seat(1, 0xc1, 1, 3, 2, MIKNAH), seat(2, 0xc2, 1, 3, 0, MIKNAH), seat(3, 0xc3, 0, 3, 0, ERAVON)]
}

fn seat_line(s: &Shell, labels: &[(String, String)], i: usize) -> String {
    match CaseNames::of(s, labels).cell(i) {
        Cell::Two(_, line) => line,
        _ => String::new(),
    }
}

#[test]
fn the_rows_of_one_contract_say_which_seat_each_is() {
    let (_turn, mut s) = judge(0x31, contract());
    let lines: Vec<String> = (0..s.seats.len()).map(|i| seat_line(&s, &[], i)).collect();
    assert_eq!(lines[..3], ["MIKNAH 服务合同 · 常任席", "MIKNAH 服务合同 · 索赔 2", "MIKNAH 服务合同 · 索赔 3"], "victim: a judge with two claims of one contract who opens the wrong one");
    assert_eq!(lines[5], "ERAVON 担保交易");
    let labels = [(crate::roster::written_address(MIKNAH), "我的服务".to_string())];
    assert_eq!(seat_line(&s, &labels, 0), "我的服务 · 常任席", "the judge's own name for a venue comes first");
    let w = drawn(&mut s, |ui, s| show(ui, s));
    for line in &lines[..3] {
        assert!(w.iter().any(|x| x == line), "{line}: {w:?}");
    }
    s.seats[4].code = String::new();
    assert_eq!(seat_line(&s, &[], 4), "", "a code not in the table adds nothing");
}

#[test]
fn a_service_case_page_names_its_parties_and_their_five_addresses() {
    let (_turn, mut s) = judge(0x32, contract());
    let key = |s: &Shell, i: usize| crate::verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key();
    let k = key(&s, 1);
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    let has = |x: &str| w.iter().any(|t| t == x);
    let p: Vec<String> = five().iter().map(|a| crate::window::desk::rail::short(a)).collect();
    assert!(w.iter().any(|t| t.starts_with(&format!("{} × {}", p[0], p[1])) && t.ends_with(" · 索赔 2")) && has("MIKNAH 服务合同 · 席位 2"), "the title: {w:?}");
    for x in ["服务方", "付款方", "服务方钥", "付款方钥", "服务方收款", "服务方金库", "付款方金库"] {
        assert!(has(x), "victim: a judge who reads that the roles did not read, while they did: {x} {w:?}");
    }
    assert!(!w.iter().any(|x| ["买家", "卖家", "买家钥", "serving", "paying", "当事人 · 角色读不到"].contains(&x.as_str())), "{w:?}");
    let k = key(&s, 5);
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    for x in ["买家", "卖家", "买家钥", "卖家钥", "卖家押金金库", "买家收款", "卖家收款"] {
        assert!(w.iter().any(|t| t == x), "the escrow standard as before: {x} {w:?}");
    }
    s.seats[5].code = format!("0x{}", "00".repeat(32));
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert!(w.iter().any(|t| t == "当事人 · 角色读不到") && !w.iter().any(|t| t == "买家钥"), "a code not in the table: {w:?}");
}

#[test]
fn resigning_one_seat_of_a_service_contract_lists_every_seat_that_goes_with_it() {
    let (_turn, mut s) = judge(0x33, contract());
    let on = |s: &mut Shell, i: usize| {
        s.resign = crate::seat_desk::Resignation { case_id: s.seats[i].case_id.clone(), seat: s.seats[i].seat, chain_id: 1, contract: s.seats[i].at.clone(), ..Default::default() };
        crate::window::desk::seats::leaving(s)
    };
    let all = Some(["常任席", "索赔 2", "索赔 3"].map(str::to_string).to_vec());
    assert_eq!((on(&mut s, 0), on(&mut s, 2)), (all.clone(), all), "victim: a judge who lays down one claim and finds the whole contract gone");
    assert_eq!(on(&mut s, 4), Some(vec!["索赔 1".to_string()]), "another contract's seats stay");
    assert_eq!(on(&mut s, 5), None, "one case, one seat: its card is as before");
}

#[test]
fn a_message_line_is_titled_by_the_party_it_is_with() {
    let _turn = crate::desk_port::bench::turn();
    let p = five();
    let words = |code: &str, a: &str| crate::window::desk::chat::line_words(Some(&seat(1, 0xc1, 0, 3, 0, code)), a);
    crate::lang::set(crate::lang::Lang::Zh);
    assert_eq!((words(MIKNAH, &p[0]), words(MIKNAH, &p[1])), ("服务方".into(), "付款方".into()), "victim: a judge who answers the payer believing it is the provider");
    assert_eq!((words(ERAVON, &p[0]), words(ERAVON, &p[1])), ("买家".into(), "卖家".into()));
    assert_eq!(words("", &p[0]), crate::window::desk::rail::short(&p[0]), "no role known: the address, never a guess");
    assert_eq!(crate::window::desk::chat::role_word("serving"), "服务方");
    let joined = |code: &str, n: u64| crate::window::desk::chat::joined_word((Some(&seat(1, 0xc1, n, 3, 0, code)), n));
    assert_eq!((joined(MIKNAH, 0), joined(MIKNAH, 2)), (Key::MsgJudgeOn, Key::MsgJudgeOn), "victim: a judge told by its second claim that it was replaced");
    assert_eq!((joined(ERAVON, 0), joined(ERAVON, 1), joined("", 1)), (Key::MsgJudgeOn, Key::MsgJudgeSwap, Key::MsgJudgeSwap), "a later seat of the escrow standard is a judge drawn again");
    assert_eq!(crate::exhibits::role_text(crate::exhibits::CLASS_PARTY, "paying"), "付款方");
}

#[test]
fn every_list_that_names_a_contracts_seats_says_which_each_is() {
    let (_turn, mut s) = judge(0x35, contract());
    s.resolved = resolved(&s, crate::resolve::Quote::Agrees);
    s.chain_now = crate::chaintime::ChainNow::at(1_800_000_000);
    s.seats[1].window_end = 1_800_600_000;
    let has = |w: &[String], x: &str| w.iter().any(|t| t == x);
    let home = drawn(&mut s, |ui, s| crate::window::desk::home::show(ui, s));
    for x in ["MIKNAH 服务合同 · 常任席", "MIKNAH 服务合同 · 索赔 2", "MIKNAH 服务合同 · 索赔 3", "押金与保证金", "所诉", "标的", "金额"] {
        assert!(has(&home, x), "victim: a judge with three rows of one name on the first page: {x} {home:?}");
    }
    let rule = drawn(&mut s, |ui, s| crate::window::desk::verdicts::show(ui, s));
    assert!(has(&rule, "MIKNAH 服务合同 · 索赔 2") && !has(&rule, "MIKNAH 服务合同 · 常任席"), "the one to rule, by its claim: {rule:?}");
    s.duty = crate::duty::rows(&s, None, 0);
    let alerts = drawn(&mut s, |ui, s| crate::window::desk::alerts::show(ui, s));
    assert!(alerts.iter().any(|x| x.ends_with(" · 索赔 2")) && !alerts.iter().any(|x| x.contains("席位 2")), "{alerts:?}");
}

#[test]
fn the_amount_of_a_seat_is_called_what_it_is() {
    let (_turn, mut s) = judge(0x36, contract());
    let key = |s: &Shell, i: usize| crate::verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key();
    for (i, word) in [(0, "押金与保证金"), (1, "所诉"), (5, "标的")] {
        let k = key(&s, i);
        let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
        assert_eq!(["押金与保证金", "所诉", "标的"].map(|x| w.iter().any(|t| t == x)), [0, 1, 5].map(|n| n == i), "victim: a judge who weighs a ruling fee by the deposit: {word} {w:?}");
    }
    s.seats.truncate(6);
    s.seats.drain(..5);
    s.seat_items.drain(..5);
    let w = drawn(&mut s, |ui, s| show(ui, s));
    assert!(w.iter().any(|t| t == "标的") && !w.iter().any(|t| t == "金额"), "escrow cases alone: the table as before: {w:?}");
}

#[test]
fn a_standing_seat_says_how_many_of_its_claims_wait_for_a_ruling() {
    let (_turn, mut s) = judge(0x37, contract());
    let k = crate::verdict::Pick::of(&s.seats[0], s.seat_items.first()).key();
    let has = |w: &[String], x: &str| w.iter().any(|t| t == x);
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert!(has(&w, "1 件索赔待裁决"), "{w:?}");
    s.seats[1].state_name = galeed_venue::seat::STATES[2].into();
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert!(has(&w, "暂无待裁决的索赔"), "{w:?}");
    let k = crate::verdict::Pick::of(&s.seats[5], s.seat_items.get(5)).key();
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert!(!w.iter().any(|x| x.contains("索赔")), "an escrow case has no claims: {w:?}");
}

#[test]
fn writing_a_ruling_from_what_a_party_committed_opens_the_seat_that_can_be_ruled() {
    let (_turn, mut s) = judge(0x38, contract());
    s.resolved = resolved(&s, crate::resolve::Quote::Agrees);
    let at = s.seats[0].at.clone();
    let case = s.seats[0].case_id.clone();
    let seat = |s: &Shell| crate::case_seats::to_rule(s, &at.to_ascii_uppercase().replacen("0X", "0x", 1), &case).map(|i| s.seats[i].seat);
    assert_eq!(seat(&s), Some(2), "victim: a judge brought to a ruling on the standing seat, which has no rung to rule");
    s.seats[1].state_name = galeed_venue::seat::STATES[2].into();
    assert_eq!(seat(&s), Some(1), "none in dispute: a claim, never the standing seat");
    s.seats.truncate(1);
    assert_eq!(seat(&s), Some(0), "a standing seat alone");
    assert_eq!(crate::case_seats::to_rule(&s, &at, &format!("0x{}", "99".repeat(32))), None);
}

#[test]
fn a_seat_on_a_quote_not_the_judges_own_asks_for_nothing_until_it_is_taken_and_then_says_so_first() {
    let mut all = contract();
    all[4].accepted = 0;
    all[4].window_end = 1_800_600_000;
    all[1].window_end = 1_800_700_000;
    let (_turn, mut s) = judge(0x39, all);
    s.chain_now = crate::chaintime::ChainNow::at(1_800_000_000);
    let rows = |s: &Shell, item: crate::duty::Item| crate::duty::rows(s, None, 0).into_iter().filter(|r| r.item == item).collect::<Vec<_>>();
    s.resolved = resolved(&s, crate::resolve::Quote::Agrees);
    assert_eq!((rows(&s, crate::duty::Item::Offer).len(), rows(&s, crate::duty::Item::Window).iter().any(|r| r.quote_apart)), (1, false), "his own quote: an offer to take");
    s.resolved = resolved(&s, crate::resolve::Quote::Differs { want: "0x1".into(), got: "0x2".into() });
    let window = rows(&s, crate::duty::Item::Window);
    assert!(rows(&s, crate::duty::Item::Offer).is_empty() && window.len() == 1 && window[0].quote_apart, "victim: a judge named by anyone who writes his roster into a contract of their own, called to take it: {window:?}");
    assert_eq!(window[0].detail, "resign", "victim: a judge hurried to a ruling no road lets him sign");
    let notes = crate::duty::notes(&window, Some(1_800_700_000), &[], &|_| Default::default());
    assert!(notes[0].body.starts_with("锁定的报价与约法不符，无法裁决，只能退出本案 · "), "{notes:?}");
    s.duty = window;
    let alerts = drawn(&mut s, |ui, s| crate::window::desk::alerts::show(ui, s));
    assert!(alerts.iter().any(|x| x.starts_with("锁定的报价与约法不符，无法裁决，只能退出本案 · ") && x.ends_with("索赔 2")), "{alerts:?}");
    let k = crate::verdict::Pick::of(&s.seats[1], s.seat_items.get(1)).key();
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert_eq!((w.iter().any(|x| x == "锁定的报价与约法不符，无法裁决，只能退出本案"), w.iter().filter(|x| x.as_str() == t(Key::OffersResign)).count()), (true, 2), "said, with the way out beside it: {w:?}");
    let end = s.seats[1].window_end;
    s.chain_now = crate::chaintime::ChainNow::at(end + 1);
    let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
    assert!(!w.iter().any(|x| x == "锁定的报价与约法不符，无法裁决，只能退出本案"), "victim: a judge sent to leave a seat whose time is past, which a venue no longer lets him leave: {w:?}");
    s.chain_now = crate::chaintime::ChainNow::at(1_800_000_000);
    for quote in [crate::resolve::Quote::Agrees, crate::resolve::Quote::Unproven] {
        s.resolved = resolved(&s, quote.clone());
        let (asked, window) = (rows(&s, crate::duty::Item::Offer), rows(&s, crate::duty::Item::Window));
        assert_eq!((asked.len(), window[0].quote_apart, window[0].detail.as_str()), (1, false, "ruling"), "{quote:?}: not found to differ, called to as before");
        let w = drawn(&mut s, |ui, s| case_detail(ui, s, &k));
        assert!(!w.iter().any(|x| x == "锁定的报价与约法不符，无法裁决，只能退出本案"), "{quote:?}: {w:?}");
    }
}

#[test]
fn a_guild_counts_a_contract_once_where_it_stands_and_names_its_two_sides() {
    let (_turn, mut s) = judge(0x3a, contract());
    let fact = |x: &watch::Seat| crate::gstats::Fact { chain: 1, member: "0xm".into(), case_id: x.case_id.clone(), venue: x.at.clone(), seat: x.seat, state_name: x.state_name.clone(), accepted: x.accepted, amount: x.amount.clone(), token: "0xt".into(), parties: x.parties.clone(), code: x.code.clone(), rungs: x.rungs, ..crate::gstats::Fact::default() };
    let facts: Vec<crate::gstats::Fact> = s.seats.iter().map(fact).collect();
    let c = crate::gstats::tally(&facts).cases;
    assert_eq!((c.all, c.disputed, c.in_flight, c.ruled), (3, 1, 2, 0), "the contract is in dispute while a claim is");
    let mut later = facts.clone();
    later.retain(|f| f.case_id == facts[0].case_id && f.seat != 2);
    later.iter_mut().filter(|f| f.seat > 0).for_each(|f| f.state_name = galeed_venue::seat::STATES[2].into());
    let c = crate::gstats::tally(&later).cases;
    assert_eq!((c.all, c.in_flight, c.ruled), (1, 1, 0), "victim: a guild told a contract still going on is settled, once its last claim is ruled: {c:?}");
    let short = |i: usize| crate::window::desk::rail::short(&five()[i]);
    let cell = |s: &Shell, f: &crate::gstats::Fact| crate::window::desk::gcases::case_cell(s, f);
    assert_eq!(cell(&s, &facts[1]), Cell::Two(format!("{} × {}", short(0), short(1)), "索赔 2".into()), "victim: a guild shown five addresses in a row with nothing to say whose they are");
    assert_eq!(cell(&s, &facts[5]), Cell::Text(format!("{} × {}", short(0), short(1))), "an escrow case: its buyer and its seller");
    let p = crate::quality::Profile { seats: s.seat_items.iter().cloned().zip(s.seats.iter().cloned()).collect(), ..Default::default() };
    let sums: Vec<(&str, u128)> = crate::quality::amounts_on(&p).iter().map(|a| (t(a.of), a.units)).collect();
    assert_eq!(sums, [("押金与保证金", 3_000), ("所诉", 12_000), ("标的", 3_000)], "victim: a guild that weighs a member by deposits added to claims");
    s.seats.clear();
}

#[test]
fn the_evidence_tab_of_a_ruling_says_whether_the_store_was_read_and_why_not() {
    let (_turn, mut s) = judge(0x3b, contract());
    s.resolved = resolved(&s, crate::resolve::Quote::Agrees);
    let (x, it) = (s.seats[1].clone(), s.seat_items[1].clone());
    let pick = crate::verdict::Pick::of(&x, Some(&it));
    (s.verdict_tab, s.verdict_pick) = (0, pick.clone());
    s.go(crate::state::Page::Verdicts);
    s.push(crate::desk_nav::Frame::Verdict(pick.key()));
    let here = crate::window::desk::verdicts::store_here(&s);
    let page = |s: &mut Shell, got: Option<Result<Vec<crate::exhibits::Row>, String>>| {
        let at = crate::window::desk::store::stamp(s);
        s.post.store_loading = Some((here.key.clone(), at));
        s.post.store = got.map(|g| (here.key.clone(), at, g));
        drawn(s, |ui, s| crate::window::desk::verdicts::show(ui, s))
    };
    let has = |w: &[String], x: &str| w.iter().any(|t| t == x);
    let empty = t(Key::StoreNone);
    let w = page(&mut s, None);
    assert!(has(&w, t(Key::PeekReading)) && !has(&w, empty), "still reading: {w:?}");
    let w = page(&mut s, Some(Err("chain-read".into())));
    let why = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named("chain-read".into()));
    assert!(!has(&w, empty) && !has(&w, t(Key::PeekReading)) && has(&w, &why), "victim: a judge told there is no evidence when it could not be read: {why} {w:?}");
    let w = page(&mut s, Some(Ok(Vec::new())));
    assert!(has(&w, empty), "read, and there is none: {w:?}");
    s.verdict_md = format!("[〔证据 买家-1〕](evidence:sha256:0x{})", "5a".repeat(32));
    assert_eq!(crate::verdict::cites_in(&s.verdict_md).len(), 1, "one item is cited");
    let bad = t(Key::VerdictUnresolved);
    for tab in [2, 4] {
        s.verdict_tab = tab;
        let w = page(&mut s, None);
        assert!(has(&w, t(Key::PeekReading)) && !has(&w, bad), "tab {tab}, still reading: {w:?}");
        let w = page(&mut s, Some(Err("chain-read".into())));
        assert!(w.iter().any(|x| x.contains(&why)) && !has(&w, bad), "tab {tab} · victim: a judge told his citations are broken because the chain did not answer: {w:?}");
    }
    s.verdict_tab = 2;
    let w = page(&mut s, Some(Ok(Vec::new())));
    assert!(has(&w, bad), "read, and the item is not there: {w:?}");
}

#[test]
fn one_case_number_on_two_chains_calls_for_both() {
    let mut all = contract();
    all[4].window_end = 1_800_600_000;
    all[4].state = 1;
    all[4].state_name = galeed_venue::seat::STATES[1].into();
    all[5] = watch::Seat { case_id: all[4].case_id.clone(), seat: all[4].seat, ..all[4].clone() };
    let (_turn, mut s) = judge(0x3d, all);
    s.seat_items[5].chain_id = 10;
    s.chain_now = crate::chaintime::ChainNow::at(1_800_000_000);
    s.resolved = resolved(&s, crate::resolve::Quote::Agrees);
    let rows: Vec<Option<u64>> = crate::duty::rows(&s, None, 0).into_iter().filter(|r| r.item == crate::duty::Item::Window).map(|r| r.chain).collect();
    assert_eq!(rows, [Some(1), Some(10)], "victim: a judge never told of the second one's deadline");
    assert_eq!([4, 5].map(|i| seat_line(&s, &[], i).split(crate::verdict::LABEL_SEP).next().unwrap_or_default().to_string()), [1, 10].map(|c| crate::window::desk::cases::chain_named(&s, c)), "victim: one who cannot tell the two apart where the column is narrow and the network is the end of a long line");
    let mut p = crate::quality::Profile { seats: s.seat_items.iter().cloned().zip(s.seats.iter().cloned()).collect(), ..Default::default() };
    let cases = |p: &crate::quality::Profile| crate::quality::numbers(p).get(crate::quality::key::CASES).cloned();
    assert_eq!(cases(&p), Some(Value::Int(3)), "victim: a guild told of six cases of a member who has three");
    p.seats.clear();
    assert_eq!(cases(&p), Some(Value::Int(0)));
}

#[test]
fn each_seat_of_a_contract_keeps_its_own_draft() {
    let (_turn, mut s) = judge(0x3e, contract());
    s.go(crate::state::Page::Verdicts);
    let me = s.account().expect("an account");
    let at = |s: &Shell, i: usize| crate::verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key();
    let (two, three) = (at(&s, 1), at(&s, 2));
    let case = s.seats[1].case_id.clone();
    crate::verdict::save_draft(&s.data, &me, &case, Some(2), "claim two").expect("kept");
    s.push(crate::desk_nav::Frame::Verdict(three.clone()));
    assert_eq!(s.verdict_md, "", "victim: a judge of two claims who opens the second and finds the first one's ruling in it, ready to sign");
    crate::verdict::save_draft(&s.data, &me, &case, Some(3), "claim three").expect("kept");
    s.verdict_drafts.clear();
    s.verdict_for.clear();
    s.push(crate::desk_nav::Frame::Verdict(two));
    assert_eq!(s.verdict_md, "claim two");
    let other = s.seats[4].case_id.clone();
    crate::verdict::save_draft(&s.data, &me, &other, None, "from before").expect("kept");
    assert_eq!(crate::verdict::read_draft(&s.data, &me, &other, Some(1)).as_deref(), Ok("from before"), "a draft kept per case by an earlier version is still found");
}

#[test]
fn a_figure_that_says_cases_counts_a_contract_once() {
    let (_turn, mut s) = judge(0x3c, contract());
    let after = |w: &[String], x: &str| w.iter().position(|t| t == x).and_then(|i| w.get(i + 1)).cloned();
    let home = drawn(&mut s, |ui, s| crate::window::desk::home::show(ui, s));
    assert_eq!((after(&home, "进行中案件").as_deref(), home.iter().any(|x| x == "在办案件 3")), (Some("3"), true), "victim: a judge with one service contract told of three cases by its standing seat and two claims: {home:?}");
    assert_eq!(home.iter().filter(|x| x.starts_with("MIKNAH 服务合同 · ")).count(), 4, "each seat still has its row");

    let mut p = crate::quality::Profile { seats: s.seat_items.iter().cloned().zip(s.seats.iter().cloned()).collect(), ..Default::default() };
    let by_venue = |p: &crate::quality::Profile| match crate::quality::watch_region(p, 0).get(crate::quality::key::IN_FLIGHT) {
        Some(Value::Obj(m)) => m.iter().map(|(at, n)| (at.clone(), n.clone())).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    let at = |b: &str| format!("0x{}", b.repeat(20));
    assert_eq!(by_venue(&p), [("c1", 1), ("c2", 1), ("c3", 1)].map(|(b, n)| (at(b), Value::Int(n))), "victim: a guild that weighs a member's load by it");
    p.seats[4].1.at = at("C1");
    assert_eq!(by_venue(&p), [("c1", 2), ("c3", 1)].map(|(b, n)| (at(b), Value::Int(n))), "two contracts of one venue, however its address is cased");
    p.seats[4].0.chain_id = 10;
    p.seats[4].1.case_id = p.seats[0].1.case_id.clone();
    assert_eq!(by_venue(&p)[0].1, Value::Int(2), "one number on two chains is two cases");
}
