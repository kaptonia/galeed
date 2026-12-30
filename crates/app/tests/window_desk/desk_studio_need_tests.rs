use super::*;
use crate::align::{FromBlock, Given, Reads};
use crate::tokens::Reading;

const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;
const OP_SEPOLIA: u64 = 11_155_420;

#[derive(Default)]
struct Chain2 {
    codes: Vec<(String, Result<Option<String>, String>)>,
    tokens: Vec<(String, Reading)>,
}

impl Reads for Chain2 {
    fn code_hash(&self, at: &str) -> Result<Option<String>, String> {
        self.codes.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map_or(Ok(None), |(_, r)| r.clone())
    }
    fn first_code(&self, _: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
        Err(galeed_venue::deployment::NoFirst::Head)
    }
    fn quote_type(&self, _: &str) -> Option<String> {
        None
    }
    fn token(&self, at: &str) -> Reading {
        self.tokens.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map_or(Reading::NoCode, |(_, r)| *r)
    }
}

fn room(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("gd-need-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn eravon() -> (&'static amanah::kinds::Preset, String) {
    let p = amanah::kinds::presets().iter().find(|p| p.on(SEPOLIA).is_some() && p.on(OP_SEPOLIA).is_none()).expect("a shipped preset with no row for OP Sepolia");
    (p, p.on(SEPOLIA).expect("Sepolia").0.to_ascii_lowercase())
}

fn usdc_sepolia() -> String {
    crate::tokens::factory_here(SEPOLIA).find(|(l, ..)| *l == "USDC").map(|(_, a, _)| a.to_ascii_lowercase()).unwrap()
}

fn laid() -> Vec<(String, Result<Option<String>, String>)> {
    let p = eravon().0;
    let own = |b: &str| Ok(Some(format!("0x{}", b.repeat(32))));
    vec![(p.panels.first().expect("a panel").1.clone(), own("91")), (p.logic.clone(), own("e9"))]
}

fn draft_with_eravon() -> (Draft, String, String) {
    let (p, code) = eravon();
    let usdc = usdc_sepolia();
    let mut q = amanah::Quote::blank(&amanah::quote_key(SEPOLIA, &code, Some(&usdc)), &p.quote_type);
    q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
    let item = amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), from_block: 12010682, standard: true, ..Default::default() };
    (Draft { version: 1, items: vec![item], quotes: vec![q], ..Default::default() }, format!("{SEPOLIA}:{code}"), code)
}

fn venue(standard: bool, part: &str, typed: &str, fill: Fill) -> NeedVenue {
    NeedVenue { chain: SEPOLIA, part: part.into(), code: format!("0x{}", "5e".repeat(32)), standard, name: "v".into(), quotes: 1, typed: typed.into(), fill }
}

fn token(address: &str, typed: &str, fill: Fill) -> NeedToken {
    NeedToken { chain: SEPOLIA, address: address.into(), label: "USDC".into(), decimals: 6, typed: typed.into(), fill }
}

fn seeded(of: NeedFor, venues: Vec<NeedVenue>, tokens: Vec<NeedToken>) -> Need {
    let mut n = Need::new(OP_SEPOLIA, "OP Sepolia".into(), of, "ERAVON".into(), Src::Body(galeed::json::Value::Null));
    (n.seeded, n.venues, n.tokens) = (true, venues, tokens);
    n
}

#[test]
fn a_start_block_cell_takes_one_to_the_largest_json_integer_and_nothing_else() {
    for (typed, fill) in [
        ("", Fill::Empty),
        ("   ", Fill::Empty),
        ("1", Fill::Checking),
        (" 7 ", Fill::Checking),
        ("0", Fill::Bad(Said::Form)),
        ("+5", Fill::Bad(Said::Form)),
        ("-5", Fill::Bad(Said::Form)),
        ("1e3", Fill::Bad(Said::Form)),
        ("١٢", Fill::Bad(Said::Form)),
        ("99999999999999999999999", Fill::Bad(Said::Form)),
    ] {
        assert_eq!(from_fill(typed), fill, "{typed:?}");
    }
    let max = galeed::json::INT_MAX;
    assert_eq!(from_fill(&max.to_string()), Fill::Checking);
    assert_eq!(from_block(&max.to_string()).map(FromBlock::get), Some(max));
    assert_eq!(from_fill(&(max + 1).to_string()), Fill::Bad(Said::Form), "one past the largest JSON integer");
}

#[test]
fn an_address_cell_starts_its_check_only_on_a_whole_address() {
    let a = format!("0x{}", "ab".repeat(20));
    assert_eq!(check_start(""), Fill::Empty);
    assert_eq!(check_start(&format!("  {}  ", a.to_ascii_uppercase().replacen("0X", "0x", 1))), Fill::Checking, "case and spaces do not matter");
    for bad in ["0x12", "ab".repeat(20).as_str(), &format!("{a}00"), &format!("0x{}", "zz".repeat(20))] {
        assert_eq!(check_start(bad), Fill::Bad(Said::Form), "{bad}");
    }
}

#[test]
fn a_venue_address_passes_only_where_the_same_code_is_read() {
    let at = format!("0x{}", "b2".repeat(20));
    let code = format!("0x{}", "5e".repeat(32));
    let reads = |r: Result<Option<String>, String>| Chain2 { codes: vec![(at.clone(), r)], ..Chain2::default() };
    assert_eq!(venue_check(&reads(Ok(Some(code.to_ascii_uppercase().replacen("0X", "0x", 1)))), &at, &code), Fill::Ok);
    assert_eq!(venue_check(&reads(Ok(Some(format!("0x{}", "77".repeat(32))))), &at, &code), Fill::Bad(Said::OtherCode));
    assert_eq!(venue_check(&reads(Ok(None)), &at, &code), Fill::Bad(Said::NoCode));
    assert_eq!(venue_check(&reads(Err(crate::publish::CHAIN_UNREAD.into())), &at, &code), Fill::Bad(Said::Unread(crate::publish::CHAIN_UNREAD.into())));
    assert_eq!(venue_check(&reads(Ok(Some(code.clone()))), "0xb2", &code), Fill::Bad(Said::Form));
}

#[test]
fn a_token_address_answers_each_of_the_four_refusals_by_name() {
    let at = format!("0x{}", "c1".repeat(20));
    let reads = |r: Reading| Chain2 { tokens: vec![(at.clone(), r)], ..Chain2::default() };
    assert_eq!(token_check(&reads(Reading::Decimals(6, true)), &at, 6), Fill::Ok);
    assert_eq!(token_check(&reads(Reading::NoCode), &at, 6), Fill::Bad(Said::NoCode));
    assert_eq!(token_check(&reads(Reading::Decimals(18, false)), &at, 6), Fill::Bad(Said::Decimals(18)));
    for r in [Reading::NoDecimals, Reading::Unreachable] {
        assert_eq!(token_check(&reads(r), &at, 6), Fill::Bad(Said::Read(r)), "{r:?}");
    }
    assert_eq!(token_check(&reads(Reading::Decimals(6, true)), "0xc1", 6), Fill::Bad(Said::Form));
}

#[test]
fn the_given_holds_only_the_rows_that_passed() {
    let code = format!("0x{}", "5e".repeat(32));
    let a = format!("0x{}", "a1".repeat(20));
    let b = format!("0x{}", "b2".repeat(20));
    let usdc = usdc_sepolia();
    let venues = vec![
        venue(true, &code, " 777 ", Fill::Ok),
        venue(true, "0xother", "0", Fill::Bad(Said::Form)),
        venue(false, &a, &b.to_ascii_uppercase().replacen("0X", "0x", 1), Fill::Ok),
        venue(false, "0xtyped", &b, Fill::Typed),
        venue(false, "0xchecking", &b, Fill::Checking),
    ];
    let tokens = vec![token(&usdc, &format!(" {b} "), Fill::Ok), token("0xelse", &b, Fill::Checking), token("0xempty", "", Fill::Empty)];
    let g = given_of(&venues, &tokens);
    assert_eq!(g.from_blocks, vec![(code.clone(), FromBlock::of(777).unwrap())]);
    assert_eq!(g.venues, vec![(a.clone(), b.clone())]);
    assert_eq!(g.tokens, vec![(usdc.clone(), b.clone())]);
    assert_eq!(seeded(NeedFor::Carry, venues, tokens).given(), g, "the sheet's given is the rows' given");
}

#[test]
fn the_next_key_waits_for_every_check_and_every_filled_cell() {
    let a = format!("0x{}", "a1".repeat(20));
    let b = format!("0x{}", "b2".repeat(20));
    let code = format!("0x{}", "5e".repeat(32));
    assert!(!Need::new(OP_SEPOLIA, String::new(), NeedFor::Carry, String::new(), Src::Body(galeed::json::Value::Null)).can_go(false), "not evaluated yet");
    assert!(seeded(NeedFor::Carry, Vec::new(), Vec::new()).can_go(false), "nothing to give: straight on");
    assert!(!seeded(NeedFor::Carry, Vec::new(), Vec::new()).can_go(true), "while the evaluation runs");
    assert!(seeded(NeedFor::Carry, vec![venue(true, &code, "", Fill::Empty), venue(false, &a, "", Fill::Empty)], vec![token(&a, "", Fill::Empty)]).can_go(false), "an empty cell is allowed: that venue or quote stays behind");
    for (why, v, tk) in [
        ("checking", venue(false, &a, &b, Fill::Checking), Fill::Empty),
        ("filled not checked", venue(false, &a, &b, Fill::Typed), Fill::Empty),
        ("refused by the chain", venue(false, &a, &b, Fill::Bad(Said::OtherCode)), Fill::Empty),
        ("a start block out of form", venue(true, &code, "0", Fill::Bad(Said::Form)), Fill::Empty),
        ("a token checking", venue(true, &code, "", Fill::Empty), Fill::Checking),
        ("a token refused", venue(true, &code, "", Fill::Empty), Fill::Bad(Said::NoCode)),
        ("a token typed", venue(true, &code, "", Fill::Empty), Fill::Typed),
    ] {
        let typed = if tk == Fill::Empty { "" } else { b.as_str() };
        assert!(!seeded(NeedFor::Carry, vec![v], vec![token(&a, typed, tk)]).can_go(false), "{why}");
    }
    let mut refused = seeded(NeedFor::Carry, Vec::new(), Vec::new());
    refused.refused = Some(crate::align::R_NO_NODE.into());
    assert!(!refused.can_go(false), "a refused evaluation");
    assert!(seeded(NeedFor::Carry, vec![venue(true, &code, "9", Fill::Ok), venue(false, &a, &b, Fill::Ok)], vec![token(&a, &b, Fill::Ok)]).can_go(false), "every filled cell passed");
    let draft = NeedFor::Draft(format!("{SEPOLIA}:{code}"));
    assert!(!seeded(draft.clone(), vec![venue(true, &code, "", Fill::Empty)], Vec::new()).can_go(false), "adding one venue: its own cell is needed");
    assert!(seeded(draft, vec![venue(true, &code, "9", Fill::Ok)], vec![token(&a, "", Fill::Empty)]).can_go(false), "its token may stay empty");
}

#[test]
fn a_standard_venue_off_the_table_is_asked_for_its_start_block_then_its_token_and_the_counts_come_from_the_solve() {
    let d = room("body");
    let (draft, _, code) = draft_with_eravon();
    let src = Src::Body(draft.body());
    let new = format!("0x{}", "c1".repeat(20));
    let reads = Chain2 { codes: laid(), tokens: vec![(new.clone(), Reading::Decimals(6, true))] };
    let first = need_eval(&d, &reads, &src, OP_SEPOLIA, &[], &[], true);
    let rows = first.seed.clone().expect("seeded");
    assert_eq!(rows.iter().map(|v| (v.chain, v.part.as_str(), v.standard, v.quotes, v.fill.clone())).collect::<Vec<_>>(), vec![(SEPOLIA, code.as_str(), true, 1, Fill::Bad(Said::Unfound(crate::own::start_said(&galeed_venue::deployment::NoFirst::Head))))], "one row: the venue whose start block was looked for and not found, the reason said and the cell left to fill, with its one quote");
    assert!(first.tokens.is_empty() && first.carried.is_empty() && first.refused.is_none(), "nothing given: no token asked, nothing carried: {first:?}");
    let mut v = rows.clone();
    v[0].typed = "9".into();
    v[0].fill = from_fill("9");
    let second = need_eval(&d, &reads, &src, OP_SEPOLIA, &v, &[], false);
    assert_eq!(second.seed, None);
    assert_eq!(second.tokens.iter().map(|t| (t.chain, t.address.clone(), t.label.as_str(), t.decimals)).collect::<Vec<_>>(), vec![(SEPOLIA, usdc_sepolia(), "USDC", 6)], "the venue goes: its quote's token, missing here, is asked");
    assert_eq!(second.carried, vec![(code.clone(), 0)], "carried, its quote not yet");
    assert_eq!(second.given, Given { from_blocks: vec![(code.clone(), FromBlock::of(9).unwrap())], ..Given::default() });
    v[0].fill = second.venues[0].2.clone();
    let mut tk = second.tokens.clone();
    tk[0].typed = new.clone();
    tk[0].fill = check_start(&new);
    let third = need_eval(&d, &reads, &src, OP_SEPOLIA, &v, &tk, false);
    assert_eq!(third.checked, vec![(SEPOLIA, usdc_sepolia(), new.clone(), Fill::Ok)]);
    assert_eq!(third.carried, vec![(code.clone(), 1)], "venue and quote both go");
    assert_eq!(third.given.tokens, vec![(usdc_sepolia(), new.clone())]);
    let plan_like = crate::align::carry_venues(&d, &reads, &draft.body(), OP_SEPOLIA, &third.given).expect("the same solve the carry runs");
    assert!(plan_like.left.is_empty() && plan_like.quotes_left.is_empty(), "the given composed here is the one the carry takes whole");
    let refused = Chain2 { codes: laid(), tokens: vec![(new.clone(), Reading::NoCode)] };
    tk[0].fill = Fill::Checking;
    let fourth = need_eval(&d, &refused, &src, OP_SEPOLIA, &v, &tk, false);
    assert_eq!((fourth.tokens[0].fill.clone(), fourth.carried.clone()), (Fill::Bad(Said::NoCode), vec![(code.clone(), 0)]), "a token refused is not given; its quote stays");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_start_block_typed_is_taken_only_where_the_contract_is_on_that_chain() {
    let d = room("there");
    let (draft, _, code) = draft_with_eravon();
    let src = Src::Body(draft.body());
    let (at, book) = (eravon().0.logic.clone(), eravon().0.panels.first().expect("a panel").1.clone());
    let own = |b: &str| Ok(Some(format!("0x{}", b.repeat(32))));
    let rows = need_eval(&d, &Chain2::default(), &src, OP_SEPOLIA, &[], &[], true).seed.expect("seeded");
    let v = vec![NeedVenue { typed: "9".into(), fill: from_fill("9"), ..rows[0].clone() }];
    for (form, codes, fill) in [
        ("there", laid(), Fill::Ok),
        ("nothing of it there", Vec::new(), Fill::Bad(Said::NoCode)),
        ("only the panel book it shares with the other contract of its name", vec![(book, own("91"))], Fill::Bad(Said::NoCode)),
        ("the nodes do not answer", vec![(at, Err("chain-unread".to_string()))], Fill::Bad(Said::Unread(crate::align::R_STANDARD_UNREAD.to_string()))),
    ] {
        let reads = Chain2 { codes, ..Chain2::default() };
        let out = need_eval(&d, &reads, &src, OP_SEPOLIA, &v, &[], false);
        assert_eq!(out.venues, vec![(code.clone(), "9".to_string(), fill.clone())], "{form}");
        assert_eq!(out.given.from_blocks.len(), usize::from(fill == Fill::Ok), "{form} · victim: a judge told the venue goes along to a chain where it does not exist");
        assert_eq!(out.carried, if fill == Fill::Ok { vec![(code.clone(), 0)] } else { Vec::new() }, "{form}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_draft_venue_off_the_table_needs_its_own_cell_before_it_goes() {
    let d = room("draft");
    let (draft, key, code) = draft_with_eravon();
    let src = Src::Draft(draft, key);
    let first = need_eval(&d, &Chain2::default(), &src, OP_SEPOLIA, &[], &[], true);
    let rows = first.seed.clone().expect("seeded");
    assert_eq!(rows.iter().map(|v| (v.part.as_str(), v.standard, v.quotes)).collect::<Vec<_>>(), vec![(code.as_str(), true, 1)], "the refusal for nothing given becomes the venue's own row: {first:?}");
    assert!(first.refused.is_none());
    let mut v = rows;
    v[0].typed = "12".into();
    v[0].fill = from_fill("12");
    let second = need_eval(&d, &Chain2 { codes: laid(), ..Chain2::default() }, &src, OP_SEPOLIA, &v, &[], false);
    assert_eq!((second.carried.clone(), second.tokens.len()), (vec![(code.clone(), 0)], 1), "{second:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_result_lands_only_on_the_row_it_was_checked_for_and_the_sheet_then_rests() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5a; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let a = format!("0x{}", "a1".repeat(20));
    let b = format!("0x{}", "b2".repeat(20));
    let c = format!("0x{}", "c3".repeat(20));
    let mut need = seeded(NeedFor::Carry, vec![venue(false, &a, &b, Fill::Checking)], Vec::new());
    need.evaluated = need.given();
    s.need = Some(need);
    let out = |typed: &str| Eval { venues: vec![(a.clone(), typed.to_string(), Fill::Ok)], given: Given { venues: vec![(a.clone(), typed.to_string())], ..Given::default() }, ..Eval::default() };
    need_landed(&mut s, OP_SEPOLIA + 1, &NeedFor::Carry, out(&b));
    assert_eq!(s.need.as_ref().unwrap().venues[0].fill, Fill::Checking, "a result for another chain is not taken");
    need_landed(&mut s, OP_SEPOLIA, &NeedFor::Draft("x".into()), out(&b));
    assert_eq!(s.need.as_ref().unwrap().venues[0].fill, Fill::Checking, "nor one for another sheet");
    s.need.as_mut().unwrap().venues[0].typed = c.clone();
    s.need.as_mut().unwrap().venues[0].fill = Fill::Typed;
    need_landed(&mut s, OP_SEPOLIA, &NeedFor::Carry, out(&b));
    assert_eq!(s.need.as_ref().unwrap().venues[0].fill, Fill::Typed, "the cell changed while it was read: the old answer is dropped");
    s.need.as_mut().unwrap().venues[0].fill = Fill::Checking;
    need_landed(&mut s, OP_SEPOLIA, &NeedFor::Carry, out(&c));
    let n = s.need.as_ref().unwrap();
    assert_eq!(n.venues[0].fill, Fill::Ok);
    assert_eq!(n.given(), n.evaluated, "landed: nothing left to evaluate again");
}

#[test]
fn the_preset_rows_are_one_per_home_chain_where_the_preset_is_found_or_already_held() {
    let rows = |d: &Draft, set: &[u64], used: &[(u64, String)]| preset_rows(d, set, used).into_iter().map(|(p, c, added)| (p.name_en.as_str(), c, added)).collect::<Vec<_>>();
    let rows = |d: &Draft, set: &[u64], used: &[(u64, String)]| rows(d, set, used).into_iter().filter(|(p, ..)| p.starts_with("ERAVON")).collect::<Vec<_>>();
    let (new, earlier) = ("ERAVON - Escrow", "ERAVON - Escrow (earlier contract)");
    let (_, code) = eravon();
    let all = [1, SEPOLIA, OP_SEPOLIA, 8453];
    assert_eq!(rows(&Draft::default(), &all, &[]), all.map(|c| (new, c, false)), "victim: a new judge who takes the earlier contract for one to add");
    let mut d = Draft::default();
    assert!(add_preset_to(&mut d, 1, &amanah::kinds::presets()[0]));
    assert_eq!(rows(&d, &all, &[]), all.map(|c| (new, c, c == 1)), "held once: a row on every home chain, added where it is");
    let used = [(SEPOLIA, code.clone())];
    assert_eq!(rows(&d, &all, &used), [(new, 1, true), (new, SEPOLIA, false), (new, OP_SEPOLIA, false), (new, 8453, false), (earlier, SEPOLIA, false)], "victim: a judge who removed the earlier contract by mistake: on the chain his published version declares it on, and no other");
    let (e, _) = eravon();
    assert!(add_preset_to(&mut d, SEPOLIA, e), "one covenant holds both");
    let back = d.items.last().unwrap();
    assert_eq!((back.from_block, back.views.len(), d.quotes.last().unwrap().type_string.as_str()), (12010682, 2, e.quote_type.as_str()), "it comes back with its first block, its declarations and its quote's form");
    assert_eq!(rows(&d, &all, &used), [(new, 1, true), (new, SEPOLIA, false), (new, OP_SEPOLIA, false), (new, 8453, false)], "in the draft again: the table above names it, the list does not");
    assert_eq!(d.quotes.len(), 2, "each has its own price");
}

#[test]
fn a_standard_on_the_test_networks_alone_is_offered_there_and_on_no_other() {
    let _turn = crate::desk_port::bench::turn();
    let set = [1, SEPOLIA, OP_SEPOLIA, 10, 84532, 8453];
    let p = amanah::kinds::presets().iter().find(|p| p.deployed() && p.on(1).is_none()).expect("a standard on the test networks alone");
    let rows = |d: &Draft| preset_rows(d, &set, &[]).into_iter().filter(|(x, _, _)| *x == p).map(|(_, c, added)| (c, added)).collect::<Vec<_>>();
    assert_eq!(rows(&Draft::default()), [(SEPOLIA, false), (OP_SEPOLIA, false), (84532, false)], "victim: a judge who presses Add for a venue on a chain it is not listed for");
    let mut d = Draft::default();
    assert!(add_preset_to(&mut d, OP_SEPOLIA, p));
    assert_eq!((d.items[0].from_block, d.items[0].views.len()), (53364225, 3), "victim: a judge whose cases are looked for from the wrong block");
    let q = amanah::Quote::blank(&amanah::quote_key(SEPOLIA, &p.code_hash, None), &p.quote_type);
    crate::lang::set(crate::lang::Lang::Zh);
    assert_eq!((q.words("amountCap").map(t), q.words("premiumBps").map(t)), (Some("期费上限"), Some("待命费（基点，按每期期费）")), "victim: a judge who writes the cap of a whole deal and takes on a contract of that much every month");
    let (e, code) = eravon();
    let q = amanah::Quote::blank(&amanah::quote_key(SEPOLIA, &code, None), &e.quote_type);
    assert_eq!((q.words("amountCap").map(t), q.words("premiumBps").map(t)), (Some("标的上限"), Some("待命费（基点）")));
}

#[test]
fn a_short_offer_window_is_measured_in_the_chains_own_blocks_on_base_too() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x5e; 16], "guild");
    let s = Shell::new(d);
    assert_eq!([1, 10, 8_453].map(|c| s.offer_floor(c)), [Some(3_072), Some(512), Some(52)], "256 blocks on each");
    let (p, code) = eravon();
    let said = |window: &str| {
        let mut q = amanah::Quote::blank(&amanah::quote_key(8_453, &code, Some(&usdc_sepolia())), &p.quote_type);
        q.set(&[amanah::field::OFFER_WINDOW], window);
        offer_lines(&s, &[q]).len()
    };
    assert_eq!((said("40"), said("60")), (1, 0), "victim: a guild on Base never told its offer window is too short to be drawn, or told so of one that is not");
}

#[test]
fn a_venue_page_lists_each_home_chain_with_the_same_code_held_or_not() {
    let (_, code) = eravon();
    let it = amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), standard: true, ..Default::default() };
    let by_address = amanah::Item { chain_id: OP_SEPOLIA, code_hash: code.to_ascii_uppercase().replacen("0X", "0x", 1), contract: format!("0x{}", "a1".repeat(20)), standard: false, ..Default::default() };
    let mut d = Draft { items: vec![it.clone(), by_address], ..Default::default() };
    assert_eq!(chains_of(&d, &it, &[SEPOLIA, OP_SEPOLIA]), vec![(SEPOLIA, true), (OP_SEPOLIA, false)], "an address venue with the same code is another venue");
    d.items.push(amanah::Item { chain_id: OP_SEPOLIA, code_hash: code.to_ascii_uppercase().replacen("0X", "0x", 1), ..it.clone() });
    assert_eq!(chains_of(&d, &it, &[SEPOLIA, OP_SEPOLIA]), vec![(SEPOLIA, true), (OP_SEPOLIA, true)]);
}

fn need_frame(ctx: &egui::Context, s: &mut Shell) -> egui::FullOutput {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| need_sheet(&ui.ctx().clone(), s))
}

#[test]
fn the_need_sheet_keeps_its_rows_inside_its_card_in_both_languages() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5c; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let (_, code) = eravon();
    let a = format!("0x{}", "a1".repeat(20));
    let b = format!("0x{}", "b2".repeat(20));
    let mut need = seeded(
        NeedFor::Draft(format!("{SEPOLIA}:{code}")),
        vec![NeedVenue { name: "ERAVON".into(), ..venue(true, &code, "0", Fill::Bad(Said::Form)) }, NeedVenue { name: "Escrow".into(), ..venue(false, &a, &b, Fill::Bad(Said::OtherCode)) }],
        vec![token(&usdc_sepolia(), &b, Fill::Bad(Said::Decimals(18)))],
    );
    need.evaluated = need.given();
    for lang in [crate::lang::Lang::En, crate::lang::Lang::Zh] {
        s.need = Some(need.clone());
        crate::lang::set(lang);
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut out = need_frame(&ctx, &mut s);
        for _ in 0..12 {
            out = need_frame(&ctx, &mut s);
        }
        let card = galeed_ui::probe::sheets(&ctx).into_iter().last().map(|x| x.card).expect("the sheet is drawn");
        let texts = crate::window::faces::texts_of(&out);
        let over: Vec<(String, f32)> = texts.iter().filter(|x| x.rect.right() > card.right() + 0.5).map(|x| (x.text.clone(), x.rect.right())).collect();
        assert!(over.is_empty(), "{lang:?}: nothing runs past the card's right edge {}: {over:?}", card.right());
        let said: Vec<String> = texts.iter().map(|x| x.text.replace('\n', " ")).collect();
        for w in [t(Key::NeedFromBad).to_string(), t(Key::NeedOtherCode).to_string()] {
            assert!(said.contains(&w), "{lang:?}: '{w}' is drawn: {said:?}");
        }
        assert!(!said.iter().any(|x| x.ends_with('…')), "{lang:?}: no word is cut short: {said:?}");
        assert!(s.need.is_some(), "drawing alone keeps the sheet open");
    }
    crate::lang::set(crate::lang::Lang::Zh);
}

#[test]
fn the_confirm_sheet_counts_what_stays_behind_from_the_plan_and_says_nothing_when_all_goes() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x5d; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let record = galeed_seal::ground::Chain::new(OP_SEPOLIA, galeed_seal::ground::Standing::Watch, [0x5d; 20], 0);
    let left = vec![format!("0x{}", "a1".repeat(20)), format!("0x{}", "a2".repeat(20))];
    let token = format!("0x{}", "c1".repeat(20));
    let quotes_left = vec![amanah::LeftQuote { chain: OP_SEPOLIA, key: format!("{SEPOLIA}:{}:{token}", left[0]), token: token.clone() }];
    let plan = |left: Vec<String>, quotes_left: Vec<amanah::LeftQuote>| crate::align::Plan { pre: Vec::new(), nodes: 1, gas: None, fees: Vec::new(), left, quotes_left, earlier: Vec::new(), given: Given::default(), fresh: Vec::new(), refused: None };
    let mut c = crate::align::Carry::new(record, crate::roles::Role::Judge);
    c.asked = true;
    c.plan = Some(plan(left.clone(), quotes_left.clone()));
    w.p.shell().desk.carry = Some(c.clone());
    w.idle(3);
    assert!(w.shows(&crate::lang::fill1(Key::CarryLeft, "2")), "two venues stay behind, as the plan names them: {:?}", w.painted());
    assert!(w.shows(&crate::lang::fill1(Key::CarryQuotesLeft, "1")), "one quote: {:?}", w.painted());
    c.plan = Some(plan(Vec::new(), Vec::new()));
    w.p.shell().desk.carry = Some(c);
    w.idle(3);
    let said = w.painted();
    let heads = [Key::CarryLeft, Key::CarryQuotesLeft].map(|k| t(k).split("{0}").next().unwrap_or_default().to_string());
    assert!(!said.iter().any(|x| heads.iter().any(|h| x.starts_with(h.as_str()))), "everything goes: neither line: {said:?}");
    assert!(w.shows(t(Key::CarryGo)), "the confirm sheet is drawn: {said:?}");
}

#[test]
fn values_kept_from_a_stopped_add_are_back_in_their_cells_and_checked_again() {
    let d = room("kept");
    let (draft, _, code) = draft_with_eravon();
    let src = Src::Body(draft.body());
    let new = format!("0x{}", "c1".repeat(20));
    let reads = Chain2 { codes: laid(), tokens: vec![(new.clone(), Reading::Decimals(6, true))] };
    let kept = Given { from_blocks: vec![(code.to_ascii_uppercase().replacen("0X", "0x", 1), FromBlock::of(9).unwrap())], venues: Vec::new(), tokens: vec![(usdc_sepolia(), new.clone())] };
    let out = need_seeded(&d, &reads, &src, OP_SEPOLIA, &kept);
    let rows = out.seed.clone().expect("seeded");
    assert_eq!(rows.iter().map(|v| (v.typed.as_str(), v.fill.clone())).collect::<Vec<_>>(), vec![("9", Fill::Ok)]);
    assert_eq!(out.tokens.iter().map(|t| (t.typed.clone(), t.fill.clone())).collect::<Vec<_>>(), vec![(new.clone(), Fill::Ok)], "the kept token address is checked again on the new chain");
    assert_eq!((out.carried.clone(), out.given.tokens.clone()), (vec![(code.clone(), 1)], vec![(usdc_sepolia(), new.clone())]));
    let gone = Chain2 { codes: laid(), ..Chain2::default() };
    let again = need_seeded(&d, &gone, &src, OP_SEPOLIA, &kept);
    assert_eq!(again.tokens.iter().map(|t| t.fill.clone()).collect::<Vec<_>>(), vec![Fill::Bad(Said::NoCode)], "a kept value that no longer checks is shown refused, not given");
    let none = need_seeded(&d, &reads, &src, OP_SEPOLIA, &Given::default());
    assert_eq!(none, need_eval(&d, &reads, &src, OP_SEPOLIA, &[], &[], true), "nothing kept: the plain first evaluation");
    let (_turn, home, me) = crate::desk_port::bench::vault(&[0x5f; 16], "judge");
    let mut s = Shell::new(home);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    s.need = Some(Need::new(OP_SEPOLIA, "OP Sepolia".into(), NeedFor::Carry, String::new(), src));
    need_landed(&mut s, OP_SEPOLIA, &NeedFor::Carry, out);
    let n = s.need.as_ref().unwrap();
    assert_eq!((n.tokens[0].typed.as_str(), n.tokens[0].fill.clone(), n.given() == n.evaluated), (new.as_str(), Fill::Ok, true), "landed with the kept values in place and at rest");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn values_kept_then_all_cleared_go_out_as_none_in_the_confirm_sheet_the_press_and_the_job() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x61; 16], "judge");
    let root = crate::account::root_of(&d, &me);
    let signer = crate::account::Signer::of(&d, &me);
    let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
    let held = galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string(), "http://127.0.0.1:7/".to_string()], ..galeed_seal::ground::Chain::new(OP_SEPOLIA, galeed_seal::ground::Standing::Watch, registry.0, 0) };
    let home = crate::endpoints::family_home(&d, &root).expect("the seat's home");
    crate::settings::Settings::amend(&home, |s| {
        s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()]);
        s.put_chain(held.clone());
    })
    .expect("a half-added chain");
    let (draft, _, code) = draft_with_eravon();
    let (ledger, dir) = crate::publish::ledger_at(&d, &root).expect("its ledger");
    let genesis = galeed::json::Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), galeed::json::Value::Str("seat".into()))]);
    for (entry_type, body) in [(galeed::body::GENESIS, genesis), (galeed::body::AMANAH, Draft { text_md: "terms".into(), ..draft.clone() }.body())] {
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: crate::publish::signing_key(&d, &signer).expect("the seat's key"), root: ledger.clone(), dir: dir.clone(), entry_type, body });
        assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&galeed::json::Value::Bool(true)), "{minted:?}");
    }
    let seat = crate::align::Seat::here(&d, &me);
    let kept = Given { from_blocks: vec![(code.clone(), FromBlock::of(9).unwrap())], ..Given::default() };
    crate::align::keep_given(&seat, OP_SEPOLIA, &kept).expect("kept when the first step stopped");
    assert_eq!(crate::align::given_kept(&seat, OP_SEPOLIA), kept, "kept with the half-added chain");
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    let c = crate::align::Carry::new(held.clone(), crate::roles::Role::Judge);
    assert!(!c.started(), "reopened with no step done");
    s.carry = Some(c);
    let body = crate::amanah::versions(&crate::ledger::read(&d, &root).rows().map(|r| r.to_vec()).unwrap_or_default()).into_iter().max_by_key(|v| v.seq).map(|v| v.body).expect("the version");
    let src = Src::Body(body);
    let out = need_seeded(&d, &Chain2 { codes: laid(), ..Chain2::default() }, &src, OP_SEPOLIA, &kept);
    s.need = Some(Need::new(OP_SEPOLIA, "OP Sepolia".into(), NeedFor::Carry, String::new(), src));
    need_landed(&mut s, OP_SEPOLIA, &NeedFor::Carry, out);
    assert_eq!(crate::window::own::carry_asked(&s), Some(kept.clone()), "the kept values back in their cells go as given");
    let n = s.need.as_mut().expect("the need");
    for v in n.venues.iter_mut() {
        v.typed.clear();
        v.fill = from_fill(&v.typed);
    }
    for t in n.tokens.iter_mut() {
        t.typed.clear();
        t.fill = check_start(&t.typed);
    }
    let asked = crate::window::own::carry_asked(&s);
    assert_eq!(asked, Some(Given::default()), "every cell cleared: given as none");
    let plan = crate::align::plan(&seat, &held, None, &crate::window::own::carry_given(&s));
    assert_eq!((plan.given.clone(), plan.left.clone()), (Given::default(), vec![code.clone()]), "the confirm sheet counts the venue left behind");
    let (_, _, face) = crate::align::carry_job(&seat, &signer, &held, 0, asked.as_ref(), false, &|_| {});
    assert_eq!(face.get(crate::align::GIVEN), None, "the job carries what the sheet confirmed: {face:?}");
    assert_eq!(crate::align::given_kept(&seat, OP_SEPOLIA), Given::default(), "the kept values give way to the cleared cells");
    if let Some(c) = s.carry.as_mut() {
        c.legs[0].1 = crate::align::LegState::Done;
    }
    assert_eq!(crate::window::own::carry_asked(&s), None, "going on from a step done: the job takes what is kept");
}

#[test]
fn adding_a_venue_to_another_chain_writes_the_draft_of_the_seat_that_asked() {
    for (seat, at) in [("judge", 0usize), ("guild", 1)] {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x60 + at as u8; 16], seat);
        let mut s = Shell::new(d.clone());
        s.seat = crate::state::SEATS[at];
        s.seat_key = Some(me);
        let (draft, key, code) = draft_with_eravon();
        if at == 1 { s.reread_roster_draft() } else { s.reread_judge_draft() }
        if at == 1 {
            s.roster.draft = Some(crate::roster::Draft { terms_draft: draft.clone(), ..Default::default() });
        } else {
            s.draft = Some(draft.clone());
        }
        let given = Given { from_blocks: vec![(code.clone(), FromBlock::of(9).unwrap())], ..Given::default() };
        let got = crate::align::carry_draft(&d, &Chain2::default(), &draft, &key, OP_SEPOLIA, &given);
        assert!(got.is_ok(), "{seat}: {:?}", got.as_ref().err());
        draft_carried(&mut s, got, "ERAVON", "OP Sepolia");
        let held = if at == 1 { s.roster.draft.as_ref().map(|r| r.terms_draft.clone()) } else { s.draft.clone() };
        assert!(held.is_some_and(|x| x.items.iter().any(|it| it.chain_id == OP_SEPOLIA && it.code_hash == code)), "{seat}: the venue is in its own draft: {:?}", s.unsaid);
        let other = if at == 1 { s.draft.clone() } else { s.roster.draft.as_ref().map(|r| r.terms_draft.clone()) };
        assert!(other.is_none_or(|x| !x.items.iter().any(|it| it.chain_id == OP_SEPOLIA)), "{seat}: the other seat's draft is not touched");
    }
}

#[test]
fn the_counterpart_step_says_a_token_without_decimals_apart_from_a_chain_out_of_reach_with_the_sheets_words() {
    let at = format!("0x{}", "c1".repeat(20));
    let reads = |r: Reading| Chain2 { tokens: vec![(at.clone(), r)], ..Chain2::default() };
    let said = |r: Reading| match token_check(&reads(r), &at, 6) {
        Fill::Bad(w) => crate::lang::both_of(|| venue_bad(&w)),
        other => panic!("{r:?}: {other:?}"),
    };
    let (quiet, away) = (said(Reading::NoDecimals), said(Reading::Unreachable));
    assert_ne!(quiet.zh, away.zh, "zh: each reading says its own");
    assert_ne!(quiet.en, away.en, "en: each reading says its own");
    for r in [Reading::NoDecimals, Reading::Unreachable] {
        assert_eq!(said(r), crate::lang::both_of(|| super::super::settings::reading_words(&r)), "{r:?}: the add and detail sheets' words");
    }
}

#[test]
fn an_earlier_contract_removed_by_mistake_is_put_back_from_the_list_and_a_new_judge_never_sees_it() {
    let (e, code) = eravon();
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5f; 16], "judge");
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    w.genesis();
    crate::lang::set(crate::lang::Lang::Zh);
    let chain = w.p.shell().desk.seat_chain().expect("the home's chain");
    let venues = |w: &mut crate::window::desk_frames::walk::Walk| {
        w.go(crate::state::Page::Studio);
        w.p.shell().desk.studio_tab = 1;
        w.idle(4);
    };
    venues(&mut w);
    assert!(w.shows(amanah::kinds::presets()[0].name()) && !w.shows(e.name()), "victim: a new judge who takes the earlier contract for one to add: {:?}", w.painted());
    let mut both = Draft { version: 1, text_md: "terms".into(), anchor_chain_id: chain, ..Default::default() };
    assert!(add_preset_to(&mut both, chain, e));
    both.items[0].views.truncate(1);
    both.quotes.clear();
    let key = crate::publish::signing_key(&d, &crate::account::Signer::of(&d, &me)).expect("the seat's key");
    let step = crate::publish::mint_amanah(&d, &me, key, &both, None);
    assert!(step.ok, "{}", step.says);
    let without = Draft { items: Vec::new(), quotes: Vec::new(), ..both.clone() };
    for (held, listed) in [(&both, 1), (&without, 1)] {
        held.write(&d, &me).expect("the draft");
        let s = &mut w.p.shell().desk;
        s.reread_judge_draft();
        s.read_ledger();
        venues(&mut w);
        assert_eq!(w.all(e.name()).len(), listed, "declared: the table names it; removed: the list offers it: {:?}", w.painted());
    }
    w.press_on_row(t(Key::ReadNetAdd), e.name());
    let kept = Draft::read(&d, &me).expect("a draft");
    let it = kept.items.iter().find(|i| i.code_hash == code).unwrap_or_else(|| panic!("victim: a judge who cannot put back what he removed: {:?}", kept.items));
    assert_eq!((it.from_block, it.views.len()), (e.on(chain).unwrap().1, 2));
    assert!(kept.quotes.iter().any(|q| q.type_string == e.quote_type), "and a quote can be written for it: {:?}", kept.quotes);
}
