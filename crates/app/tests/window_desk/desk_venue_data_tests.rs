use super::*;
use crate::align::answering::{node_answering, Said};
use crate::amanah::{self, Draft, Item, ViewDecl};
use crate::seat_desk::{Split, VENUE_FORMS};
use crate::standards::Kind;
use crate::venue_data::{self as vd, At, Cells, Declared, Miss, Row};
use galeed::json::Value;

const MIKNAH: &str = "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281";
const ERAVON: &str = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";
const TOKEN: &str = "0x00000000000000000000000000000000000000e1";
const AT_CASE: &str = "0x00000000000000000000000000000000000000c1";

fn other() -> String {
    format!("0x{}", "ab".repeat(32))
}

fn shipped(code: &str) -> Vec<ViewDecl> {
    amanah::kinds::by_code(code).expect("a shipped venue").views()
}

fn hand(function: &str, input: &str, returns: &str) -> ViewDecl {
    ViewDecl { function: function.into(), input: input.into(), returns: returns.into(), label: function.into(), role: "none".into(), at: 0, target: "venue".into() }
}

fn desk(n: u8, code: &str, views: Vec<ViewDecl>) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[n; 16], "judge");
    let item = Item { chain_id: 1, code_hash: code.into(), from_block: 9, standard: true, views, ..Item::default() };
    let body = Draft { version: 1, text_md: "terms".into(), items: vec![item], ..Draft::default() }.body();
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.cases_read = true;
    s.ledger = Some(crate::ledger::Read::default());
    let entry_id = "0xe1".to_string();
    s.ledger_derived.borrow_mut().versions = Some(vec![amanah::Version { entry_id: entry_id.clone(), seq: 1, version: 1, text_sha256: String::new(), track: "personal".into(), body }]);
    s.global = Some(galeed_store::global::Global { tokens: Some(vec![galeed_store::global::TokenRow { chain: 1, address: TOKEN.into(), label: "USDC".into(), decimals: Some(6), decimals_source: "manual".into(), single_source: false }]), ..Default::default() });
    s.seat_items = vec![watch::Item { chain_id: 1, standard: true, code_hash: code.into(), ..watch::Item::default() }];
    s.seats = vec![watch::Seat {
        case_id: format!("0x{}", "01".repeat(32)),
        at: AT_CASE.into(),
        accepted: 1,
        state_name: galeed_venue::seat::STATES[0].into(),
        parties: (0xb1..=0xb5u64).map(|i| format!("0x{i:040x}")).collect(),
        code: code.into(),
        token: TOKEN.into(),
        amount: crate::money::Raw::units(5_000_000),
        ..watch::Seat::default()
    }];
    use crate::resolve::{Accept, Hit, Key as Found, Quote, Resolved};
    s.resolved = vec![Resolved { case_id: s.seats[0].case_id.clone(), seat: 0, hit: Some(Hit { key: Found::Entry, entry_id, version: 1, track: "personal".into() }), guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(1), quote: Quote::Agrees, accept: Accept::Agrees }];
    crate::lang::set(crate::lang::Lang::Zh);
    (turn, s)
}

fn texts(s: &mut Shell) -> Vec<String> {
    let key = crate::verdict::Pick::of(&s.seats[0], s.seat_items.first()).key();
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| case_detail(ui, s, &key));
        got = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    got
}

fn n(x: u128) -> Value {
    Value::Str(x.to_string())
}

fn miknah(settled: u128, counted: u128, reserve: u128, held: u128) -> [Cells; 3] {
    let mut status = vec![n(0); 17];
    status[7] = n(settled);
    let mut escrow = vec![n(0); 12];
    (escrow[1], escrow[10]) = (n(reserve), n(held));
    [Ok(status), Ok(escrow), Ok(vec![n(0), n(0), n(1), n(counted), n(1)])]
}

fn land(s: &mut Shell, got: &[Cells]) {
    let (at, views) = vd::declared(s, 0).expect("the covenant of the seat");
    assert_eq!(views.len(), got.len());
    vd::keep(s, at, views, got.to_vec());
}

fn said(rows: &[Row]) -> Vec<(String, Option<Result<String, Miss>>)> {
    rows.iter().map(|r| (r.name.clone(), r.value.clone())).collect()
}

#[test]
fn a_seat_shows_the_figures_its_covenant_declares_each_as_what_it_is_and_no_others() {
    let (_turn, mut s) = desk(0x51, MIKNAH, shipped(MIKNAH));
    land(&mut s, &miknah(5, 100_000_000, 0, 5_000_000));
    let ok = |x: &str| Some(Ok(x.to_string()));
    let rows = vd::rows(&mut s, None, 0);
    assert_eq!(said(&rows), [("已结期数".into(), ok("5 期")), ("每期期费".into(), ok("100 USDC")), ("待命准备".into(), ok("0 USDC")), ("本期待命费".into(), ok("5 USDC"))], "victim: a standing judge who waits for a fee nobody settles, and cannot see it");
    let w = texts(&mut s);
    for x in ["场所数据", "由您的约法声明，读自合约", "已结期数", "5 期", "100 USDC"] {
        assert!(w.iter().any(|t| t == x), "{x}: {w:?}");
    }
    assert!(w.iter().position(|t| t == "场所数据") < w.iter().position(|t| t == "基本信息"), "{w:?}");
    assert_eq!(w.iter().filter(|t| *t == "已记待命费").count(), 1, "what the seat itself reports stays where it was: {w:?}");
    land(&mut s, &miknah(6, 110_000_000, 0, 0));
    assert_eq!(vd::rows(&mut s, None, 0)[0].value, ok("6 期"));
}

#[test]
fn a_covenant_that_declares_no_view_has_no_such_group() {
    for (k, code, views) in [(0x52, MIKNAH, Vec::new()), (0x53, ERAVON, shipped(ERAVON)), (0x54, ERAVON, shipped(ERAVON)[..1].to_vec())] {
        let (_turn, mut s) = desk(k, code, views);
        assert_eq!(vd::rows(&mut s, None, 0), Vec::new());
        let w = texts(&mut s);
        assert!(!w.iter().any(|t| t == "场所数据") && w.iter().any(|t| t == "基本信息"), "{w:?}");
    }
    let (_turn, mut s) = desk(0x55, MIKNAH, shipped(MIKNAH));
    s.seat_items[0].chain_id = 10;
    assert_eq!(vd::rows(&mut s, None, 0), Vec::new(), "declared for another chain's venue");
    s.seat_items[0].chain_id = 1;
    s.resolved[0].hit = None;
    assert_eq!(vd::rows(&mut s, None, 0), Vec::new(), "no version known for the seat");
}

#[test]
fn a_single_declared_view_of_a_known_standard_shows_its_own_rows_alone() {
    let (_turn, mut s) = desk(0x56, MIKNAH, shipped(MIKNAH)[2..].to_vec());
    land(&mut s, &miknah(5, 100_000_000, 0, 0)[2..]);
    assert_eq!(said(&vd::rows(&mut s, None, 0)), [("每期期费".into(), Some(Ok("100 USDC".into())))]);
}

#[test]
fn a_view_no_table_knows_is_shown_under_its_own_names_and_types_as_it_was_answered() {
    let own = || vec![hand("capOf", "caseId,seat", "(uint256 cap,bool open,address who,int8)"), hand("paidOut", "none", "(uint256)")];
    let cells = |s: &mut Shell| land(s, &[Ok(vec![n(7_000_000), Value::Bool(false), Value::Str(TOKEN.into()), Value::Str("-3".into())]), Ok(vec![n(0)])]);
    let want = [("capOf · cap · uint256", "7000000"), ("capOf · open · bool", "false"), ("capOf · who · address", TOKEN), ("capOf · int8", "-3"), ("paidOut · uint256", "0")].map(|(a, b)| (a.to_string(), Some(Ok(b.to_string()))));
    let (_turn, mut s) = desk(0x57, &other(), own());
    cells(&mut s);
    assert_eq!(said(&vd::rows(&mut s, None, 0)), want, "a contract outside the table: no kind is guessed");
    drop((_turn, s));
    let (_turn, mut s) = desk(0x58, MIKNAH, own());
    cells(&mut s);
    assert_eq!(said(&vd::rows(&mut s, None, 0)), want, "a view the table does not list, at a contract it does");
}

#[test]
fn a_view_that_was_not_read_says_which_way_it_failed_and_never_shows_a_zero() {
    let (_turn, mut s) = desk(0x59, MIKNAH, shipped(MIKNAH));
    let [_, _, head] = miknah(5, 100_000_000, 0, 0);
    land(&mut s, &[Err(Miss::Refused), Err(Miss::Apart), head]);
    let rows = vd::rows(&mut s, None, 0);
    assert_eq!(rows.iter().map(|r| r.value.clone()).collect::<Vec<_>>(), [Some(Err(Miss::Refused)), Some(Ok("100 USDC".into())), Some(Err(Miss::Apart)), Some(Err(Miss::Apart))]);
    let w = texts(&mut s);
    for x in ["合约未提供此数据", "合约返回的数据与约法声明不符"] {
        assert!(w.iter().any(|t| t == x), "victim: a judge who takes an unread reserve for an empty one: {x} {w:?}");
    }
    land(&mut s, &[Err(Miss::Unread), Err(Miss::Unread), Err(Miss::Unread)]);
    let w = texts(&mut s);
    assert_eq!(w.iter().filter(|t| *t == "无法读取链上数据").count(), 4, "{w:?}");
    let words: std::collections::BTreeSet<&str> = [Miss::Unread, Miss::Refused, Miss::Apart, Miss::Unfit].map(Miss::word).into();
    assert_eq!(words.len(), 4);
}

#[test]
fn what_is_still_being_read_says_so_and_a_new_reading_of_the_cases_asks_again() {
    let (_turn, mut s) = desk(0x5a, MIKNAH, shipped(MIKNAH));
    assert!(vd::rows(&mut s, None, 0).iter().all(|r| r.value.is_none()));
    assert_eq!(texts(&mut s).iter().filter(|t| *t == t_reading()).count(), 4);
    land(&mut s, &miknah(5, 100_000_000, 0, 0));
    assert!(vd::is_fresh(&s));
    let (seats, items, resolved) = (s.seats.clone(), s.seat_items.clone(), s.resolved.clone());
    clear_chain(&mut s);
    (s.seats, s.seat_items, s.resolved) = (seats, items, resolved);
    assert!(!vd::is_fresh(&s), "victim: a judge shown the figures of an earlier reading as today's");
    assert_eq!(vd::rows(&mut s, None, 0)[0].value, Some(Ok("5 期".into())), "the last reading stands while the next is on its way");
}

fn t_reading() -> &'static str {
    t(Key::PeekReading)
}

#[test]
fn each_kind_of_figure_is_shown_at_its_edges() {
    let (_turn, s) = desk(0x5b, MIKNAH, shipped(MIKNAH));
    let show = |k: Kind, v: Value| vd::shown(&s, 1, TOKEN, k, &v);
    const WORDS: &[Key] = &[Key::CommonNo, Key::CommonYes];
    let max = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
    assert_eq!(show(Kind::Amount, n(0)), "0 USDC");
    assert!(show(Kind::Amount, Value::Str(max.into())).ends_with("USDC") && show(Kind::Amount, Value::Str(max.into())).contains(".639935"), "nothing is cut off: {}", show(Kind::Amount, Value::Str(max.into())));
    assert_eq!((show(Kind::Periods, n(0)), show(Kind::Period, n(0)), show(Kind::Count, n(3)), show(Kind::Index, n(0)), show(Kind::Block, n(9))), ("0 期".into(), "0".into(), "3".into(), "0".into(), "9".into()));
    assert_eq!((show(Kind::Time, n(0)), show(Kind::Time, n(u128::from(u64::MAX)))), ("\u{2014}".into(), u64::MAX.to_string()), "zero is no moment; past the calendar, the number as answered");
    assert_eq!(show(Kind::Time, n(1_800_000_000)), s.time_text(1_800_000_000));
    assert_eq!((show(Kind::Flag, Value::Bool(true)), show(Kind::Flag, Value::Bool(false))), ("是".into(), "否".into()));
    assert_eq!([0u128, 1, 2, 255].map(|x| show(Kind::Word(WORDS), n(x))), ["否", "是", "2", "255"].map(str::to_string), "past the words there are: the number as answered");
    assert_eq!(show(Kind::Word(&[]), n(2)), "2");
    assert_eq!((show(Kind::Hash, Value::Str(other())), show(Kind::Address, Value::Str(TOKEN.into()))), (other(), TOKEN.to_string()));
}

#[test]
fn a_view_read_from_two_nodes_is_its_words_or_the_name_of_what_went_wrong() {
    let word = |x: u64| format!("{x:064x}");
    let sel = |f: &str| galeed::hexform::encode(&galeed_venue::abi::call_words(&format!("{f}()"), &[]));
    let on = |words: usize, input: &str, returns: &str| {
        let calls = [("ok", sel("ok")), ("short", sel("short")), ("gone", sel("gone")), ("odd", sel("odd"))];
        let answers = move |to: &str, data: &str| {
            let two = data.len() >= 10 && to == AT_CASE;
            match calls.iter().find(|(_, d)| two && data.starts_with(d.as_str())).map(|(f, _)| *f) {
                Some("ok") => Said::Words(format!("0x{}{}", word(5), word(1))),
                Some("short") => Said::Words(format!("0x{}", word(5).repeat(words))),
                Some("odd") => Said::Words(format!("0x{}{}", word(5), word(2))),
                Some(_) => Said::Reverted,
                None => Said::Nothing,
            }
        };
        let nodes: Vec<std::ffi::OsString> = (0..2).flat_map(|_| ["--rpc".to_string(), node_answering(1, &[], answers.clone())]).map(Into::into).collect();
        let at = At { chain: 1, contract: AT_CASE.into(), case_id: format!("0x{}", "01".repeat(32)), seat: 0 };
        let views: Vec<Declared> = ["ok", "short", "gone", "odd", "silent"].map(|f| Declared { function: f.into(), decl: galeed_venue::read::view_decl(&view(f, input, returns)) }).into();
        vd::read_on(&crate::publish::Line::Flags(&nodes), &at, &views)
    };
    let got = on(1, "none", "(uint256 a,bool b)");
    assert_eq!(got, [Ok(vec![n(5), Value::Bool(true)]), Err(Miss::Apart), Err(Miss::Refused), Err(Miss::Apart), Err(Miss::Unread)]);
    assert_eq!(on(0, "none", "(uint256 a,bool b)")[1], Err(Miss::Apart), "an empty answer");
    assert_eq!(on(3, "none", "(uint256 a,bool b)")[1], Err(Miss::Apart), "a longer answer");
    for (input, returns) in [("guild", "(uint256 a,bool b)"), ("bytes", "(uint256 a,bool b)"), ("none", "(uint256[] a)"), ("none", "()")] {
        assert_eq!(on(1, input, returns), vec![Err::<Vec<Value>, _>(Miss::Unfit); 5], "{input} {returns}");
    }
    let nobody: Vec<std::ffi::OsString> = Vec::new();
    let at = At { chain: 1, contract: AT_CASE.into(), case_id: "0x01".into(), seat: 0 };
    assert_eq!(vd::read_on(&crate::publish::Line::Flags(&nobody), &at, &[Declared { function: "ok".into(), decl: None }]), [Err(Miss::Unfit)]);
}

fn view(function: &str, input: &str, returns: &str) -> Value {
    let s = |x: &str| Value::Str(x.into());
    Value::Obj(vec![("function".into(), s(function)), ("input".into(), s(input)), ("label".into(), s(function)), ("returns".into(), s(returns))])
}

#[test]
fn a_resignation_before_a_dispute_names_the_split_only_where_the_covenant_declares_the_status() {
    let split = |s: &mut Shell| crate::window::desk::seats::split_line(&egui::Context::default(), s);
    let status = |phase: u128| -> Vec<Cells> {
        let mut c = vec![n(0); 16];
        c[0] = n(phase);
        vec![Ok(c)]
    };
    let ask = |s: &mut Shell| {
        s.resign = crate::seat_desk::Resignation { case_id: s.seats[0].case_id.clone(), chain_id: 1, contract: AT_CASE.into(), venue_form: VENUE_FORMS[2].into(), ..Default::default() };
        s.resolved[0].quote_type = Some("(address token,uint8 lapseDefault)".into());
    };
    let (_turn, mut s) = desk_priced(0x5c, shipped(ERAVON));
    ask(&mut s);
    assert_eq!(split(&mut s), t(Key::ResignSplitReading));
    let (at, all) = vd::declared(&s, 0).unwrap();
    let only = vec![all[1].clone()];
    let words = |s: &Shell, x: Split| crate::window::desk::seats::split_words(&s.tokens_on(1), TOKEN, x);
    for (phase, want) in [(1, Split::Refund { buyer: 5_000_000 }), (2, Split::RunsOn { buyer_if_disputed: 2_500_000 }), (0, Split::Venue), (9, Split::Venue)] {
        vd::keep(&mut s, at.clone(), only.clone(), status(phase));
        assert_eq!(split(&mut s), words(&s, want), "phase {phase}");
    }
    vd::keep(&mut s, at.clone(), only.clone(), vec![Err(Miss::Unread)]);
    assert_eq!(split(&mut s), t(Key::ResignSplitVenue));
    vd::keep(&mut s, at, only, status(1));
    vd::stale(&mut s);
    assert_eq!(split(&mut s), t(Key::ResignSplitReading), "victim: a judge told the buyer is refunded by a phase the case has left");
    drop((_turn, s));
    let (_turn, mut s) = desk_priced(0x5d, shipped(ERAVON)[..1].to_vec());
    ask(&mut s);
    assert_eq!(split(&mut s), t(Key::ResignSplitVenue), "an earlier version of the covenant: the general sentence, with no question put to the contract");
}

fn drawn(k: u8, code: &str, quote: amanah::Quote, body: fn(&str, u64, String, Vec<Value>, Option<Value>, u64, u64) -> Value) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, mut s) = desk(k, code, Vec::new());
    let guild = "galeed:guild:1:0x00000000000000000000000000000000000000aa";
    let quotes = Value::Obj(amanah::quote_rows(&[quote]));
    let copy = body(guild, 1, "行会约法。".into(), Vec::new(), Some(quotes.clone()), 1, 9);
    s.ledger_derived.borrow_mut().versions = Some(vec![amanah::Version { entry_id: "0xe1".into(), seq: 1, version: 1, text_sha256: String::new(), track: guild.into(), body: copy }]);
    s.resolved[0].covenant = Some(quotes);
    if let Some(h) = s.resolved[0].hit.as_mut() {
        h.track = guild.into();
    }
    (turn, s)
}

fn lapse_quote(code: &str) -> amanah::Quote {
    let mut q = amanah::Quote::blank(&amanah::quote_key(1, code, Some(TOKEN)), "(address token,uint8 lapseDefault)");
    q.cells = vec![TOKEN.into(), "1".into()];
    q
}

#[test]
fn a_judge_a_guild_drew_reads_the_venue_by_the_copy_of_the_covenant_he_joined_on() {
    let split = |s: &mut Shell| crate::window::desk::seats::split_line(&egui::Context::default(), s);
    let ask = |s: &mut Shell| {
        s.resign = crate::seat_desk::Resignation { case_id: s.seats[0].case_id.clone(), chain_id: 1, contract: AT_CASE.into(), venue_form: VENUE_FORMS[2].into(), ..Default::default() };
        s.resolved[0].quote_type = Some("(address token,uint8 lapseDefault)".into());
    };
    let (_turn, mut s) = drawn(0x5f, ERAVON, lapse_quote(ERAVON), crate::guild::copy_body);
    ask(&mut s);
    assert_eq!(split(&mut s), t(Key::ResignSplitReading));
    let (at, all) = vd::declared(&s, 0).unwrap();
    let mut open = vec![n(0); 16];
    open[0] = n(1);
    vd::keep(&mut s, at, vec![all[1].clone()], vec![Ok(open)]);
    let refund = crate::window::desk::seats::split_words(&s.tokens_on(1), TOKEN, Split::Refund { buyer: 5_000_000 });
    assert_eq!(split(&mut s), refund, "victim: a judge a guild drew, who leaves before a dispute without being told how the money goes");
    drop((_turn, s));
    let (_turn, mut s) = drawn(0x60, MIKNAH, lapse_quote(MIKNAH), crate::guild::copy_body);
    land(&mut s, &miknah(5, 100_000_000, 0, 5_000_000));
    assert_eq!(vd::rows(&mut s, None, 0).len(), 4);
    assert!(texts(&mut s).iter().any(|x| x == "场所数据"), "victim: a standing judge a guild drew, with none of the venue's figures");
    drop((_turn, s));
    let (_turn, mut s) = drawn(0x61, ERAVON, lapse_quote(ERAVON), galeed_cli::v3::guild_track_body);
    ask(&mut s);
    assert_eq!(split(&mut s), t(Key::ResignSplitVenue), "a copy made before: the general sentence, as it was");
    drop((_turn, s));
    let (_turn, mut s) = drawn(0x62, MIKNAH, lapse_quote(MIKNAH), galeed_cli::v3::guild_track_body);
    assert_eq!(vd::rows(&mut s, None, 0), Vec::new());
}

#[test]
fn the_venues_of_a_guilds_copy_say_no_acceptance_that_is_the_judges_own() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let guild = "galeed:guild:1:0x00000000000000000000000000000000000000aa";
    let copy = crate::guild::copy_body(guild, 1, "t".into(), Vec::new(), Some(Value::Obj(amanah::quote_rows(&[lapse_quote(ERAVON)]))), 1, 9);
    let line = |body: &Value, track: &str| crate::window::desk::covpages::venue_lines(&[], body, track, None, &|_| None).into_iter().map(|(_, l)| l).collect::<Vec<_>>();
    assert_eq!(line(&copy, guild), [t(Key::StudioItemStandard)], "victim: a member told his guild's seats are taken by hand while the guild's quote takes them at once");
    let own = Draft { version: 1, text_md: "t".into(), items: vec![Item { chain_id: 1, code_hash: ERAVON.into(), standard: true, ..Item::default() }], ..Draft::default() }.body();
    assert!(line(&own, "personal")[0].contains(t(Key::StudioAcceptanceMaxOpen)), "his own covenant says it as before: {:?}", line(&own, "personal"));
}

fn desk_priced(k: u8, views: Vec<ViewDecl>) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, mut s) = desk(k, ERAVON, views);
    let ty = "(address token,uint8 lapseDefault)";
    let mut q = amanah::Quote::blank(&amanah::quote_key(1, ERAVON, Some(TOKEN)), ty);
    q.cells = vec![TOKEN.into(), "1".into()];
    s.resolved[0].covenant = Some(Value::Obj(amanah::quote_rows(&[q])));
    if let Some(h) = s.resolved[0].hit.as_mut() {
        h.track = "galeed:guild:1:0x00000000000000000000000000000000000000aa".into();
    }
    (turn, s)
}

#[test]
fn saving_a_covenant_declares_what_the_app_ships_for_each_of_its_venues_and_keeps_the_rest() {
    let item = |code: &str, views: Vec<ViewDecl>, standard: bool| Item { chain_id: 1, code_hash: code.into(), standard, views, ..Item::default() };
    let own = hand("paidOut", "none", "(uint256 a)");
    let cap = ViewDecl { role: "amountCap".into(), ..hand("capHere", "none", "(uint256 cap)") };
    let d = Draft { items: vec![item(ERAVON, shipped(ERAVON)[..1].to_vec(), true), item(MIKNAH, vec![own.clone()], true), item(&other(), vec![own.clone()], true), item(ERAVON, vec![cap.clone()], true), item(MIKNAH, Vec::new(), false)], ..Draft::default() };
    let got = d.with_shipped_views();
    let names = |i: usize| got.items[i].views.iter().map(|v| v.function.as_str()).collect::<Vec<_>>();
    assert_eq!(got.items[0].views, shipped(ERAVON), "victim: a judge who published again and still reads the general sentence");
    assert_eq!((names(1), names(2), names(3), names(4)), (vec!["paidOut", "status", "escrow", "head"], vec!["paidOut"], vec!["capHere", "status"], vec![]), "the judge's own views stay, and no role is given twice");
    assert!(got.items.iter().all(|it| amanah::check_views(&it.views).is_empty()));
    assert_eq!(got.clone().with_shipped_views(), got);
}

#[test]
fn outside_the_covenant_only_a_guilds_draw_reads_a_venues_status() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("the sources").flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = Vec::new();
    files(&root, &mut all);
    let asks = ["draw_status(", "statuses_together(", "abi::STATUS", "abi::PANEL,", "\"status()\""];
    let mut by: Vec<String> = all.iter().filter(|p| std::fs::read_to_string(p).is_ok_and(|t| asks.iter().any(|a| t.contains(a)))).map(|p| p.strip_prefix(&root).unwrap().display().to_string()).collect();
    by.sort();
    assert!(all.len() > 200);
    assert_eq!(by, ["panel.rs"], "victim: a judge whose desk needs new code for every venue; what a judge reads of a venue comes from his covenant's own views");
}

#[test]
fn a_venue_added_from_the_list_is_published_and_read_back_with_its_declarations_word_for_word() {
    for p in amanah::kinds::presets() {
        let code = p.codes().next().unwrap().to_string();
        let here = amanah::kinds::Preset { chains: vec![(1, code.clone(), 7)], ..p.clone() };
        let mut d = Draft { version: 1, text_md: "terms".into(), ..Draft::default() };
        assert!(crate::window::desk::studio::add_preset_to(&mut d, 1, &here));
        let body = galeed::json::read_open(&galeed::json::canonical(&d.body()).unwrap()).unwrap();
        let back = crate::resolve::views_of(&body, 1, "", &code, true);
        let decls: Vec<(String, String)> = back.iter().map(|v| (v.function.clone(), v.decl.as_ref().expect("readable").returns.clone())).collect();
        assert_eq!(decls, p.views().into_iter().map(|v| (v.function, v.returns)).collect::<Vec<_>>(), "{}", p.name_en);
        assert_eq!(d.clone().with_shipped_views(), d, "nothing to add to what the list gave");
        let mut before = d.clone();
        before.items[0].views.retain(|v| v.role != "none");
        let old = crate::resolve::views_of(&before.body(), 1, "", &code, true);
        assert!(old.iter().all(|v| v.function == "feeQuoted" && v.decl.is_some()), "a version published before reads as it did: {old:?}");
    }
}

#[test]
fn a_covenant_saved_in_the_window_declares_the_status_from_then_on() {
    let (_turn, mut s) = desk(0x5e, ERAVON, shipped(ERAVON)[..1].to_vec());
    let item = Item { chain_id: 1, code_hash: ERAVON.into(), from_block: 9, standard: true, views: shipped(ERAVON)[..1].to_vec(), ..Item::default() };
    let me = s.account().expect("the judge");
    Draft { version: 1, text_md: "terms".into(), items: vec![item], ..Draft::default() }.write(&s.data, &me).expect("written");
    s.reread_judge_draft();
    assert_eq!(s.draft.as_ref().unwrap().items[0].views.len(), 1, "opening it changes nothing");
    s.save_draft_here().expect("saved");
    let kept = Draft::read(&s.data, &me).expect("a draft");
    assert_eq!(kept.items[0].views, shipped(ERAVON), "victim: a judge who published a new version and still reads the general sentence");
    assert_eq!(s.draft.as_ref().map(|d| d.items.clone()), Some(kept.items), "what is in hand is what was kept");
}

#[test]
fn a_view_declared_at_the_panel_book_is_not_asked_of_the_case() {
    let book = ViewDecl { target: "book".into(), ..hand("count", "none", "(uint256 a)") };
    let (_turn, mut s) = desk(0x60, &other(), vec![book.clone()]);
    assert_eq!(vd::rows(&mut s, None, 0), Vec::new());
    drop((_turn, s));
    let (_turn, s) = desk(0x61, &other(), vec![book, hand("paidOut", "none", "(uint256 a)")]);
    assert_eq!(vd::declared(&s, 0).unwrap().1.iter().map(|v| v.function.as_str()).collect::<Vec<_>>(), ["paidOut"], "victim: a judge shown the case's answer to a question meant for another contract");
}
