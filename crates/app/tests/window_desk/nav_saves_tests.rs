use crate::roster::{Draft, Judge};
use crate::state::{Shell, SEATS};

fn judge(addr: &str) -> Judge {
    Judge { addr: addr.to_string(), since: String::new(), carried: Vec::new() }
}

fn addrs(d: &Option<Draft>) -> Vec<String> {
    d.as_ref().map(|d| d.judges.iter().map(|j| j.addr.clone()).collect()).unwrap_or_default()
}

const A: &str = "0x00000000000000000000000000000000000000a1";
const B: &str = "0x00000000000000000000000000000000000000b2";
const C: &str = "0x00000000000000000000000000000000000000c3";

fn guild() -> (std::sync::MutexGuard<'static, ()>, Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[0x41u8; 16], galeed::literals::SEAT_GUILD);
    let mut base = Draft::default();
    base.judges.push(judge(A));
    base.write(&d, &me).expect("the draft is saved");
    let mut s = Shell::new(d);
    s.seat = SEATS[1];
    s.seat_key = Some(me.clone());
    s.roster.draft = Draft::read(&s.data, &me);
    s.roster_kept = s.roster.draft.clone();
    (turn, s, me)
}

fn elsewhere(s: &Shell, me: &str, judges: &[&str]) {
    let mut d = Draft::default();
    d.judges = judges.iter().map(|a| judge(a)).collect();
    d.write(&s.data, me).expect("the other writer saves");
}

#[test]
fn n4_neither_changed_saves_as_it_was() {
    let (_turn, mut s, me) = guild();
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string()]);
}

#[test]
fn n4_changed_in_hand_saves_the_hand() {
    let (_turn, mut s, me) = guild();
    s.roster.draft.as_mut().unwrap().judges.push(judge(B));
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), B.to_string()]);
}

#[test]
fn n4_changed_on_disk_alone_is_followed() {
    let (_turn, mut s, me) = guild();
    elsewhere(&s, &me, &[A, C]);
    s.follow_roster_disk();
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string(), C.to_string()], "the page takes the disk's");
    assert!(!s.roster.disk_moved);
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), C.to_string()], "the door's change stays");
}

#[test]
fn n4_changed_in_both_is_refused_and_kept_apart() {
    let (_turn, mut s, me) = guild();
    s.roster.draft.as_mut().unwrap().judges.push(judge(B));
    elsewhere(&s, &me, &[A, C]);
    let refused = s.save_draft_here().expect_err("refused");
    assert_eq!(refused.name(), crate::roster::R_DRAFT_MOVED);
    assert_eq!(refused.name(), "roster.draft-moved");
    assert_eq!(crate::desk_fault::Fault::of(refused.name()).human(), "名册草稿已在别处改过,未保存;手里的改动还在,可重读盘上那份");
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string(), B.to_string()], "the hand's change stays");
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), C.to_string()], "the disk is not written over");
    assert!(s.roster.disk_moved, "said on the page");
    s.reread_roster_draft();
    assert_eq!(addrs(&s.roster.draft), addrs(&Draft::read(&s.data, &me)), "reread: the hand is the disk's");
    assert!(!s.roster.disk_moved);
}

#[test]
fn the_way_seats_are_taken_changed_alone_is_unsaved_and_is_what_is_saved_either_way() {
    use crate::amanah::{field::AUTO_ACCEPT, quote_key, Item, Quote};
    let (_turn, mut s, me) = guild();
    let on = |d: &Option<Draft>| d.as_ref().unwrap().terms_draft.quotes[0].accepts();
    let mut held = s.roster.draft.clone().unwrap();
    held.terms_draft.items = vec![Item { chain_id: 1, contract: A.into(), ..Item::default() }];
    held.terms_draft.quotes = vec![Quote { key: quote_key(1, A, None), type_string: format!("(uint256 fee,bool {AUTO_ACCEPT})"), cells: vec!["7".into(), "false".into()] }];
    held.write(&s.data, &me).expect("saved with the offer first");
    s.reread_roster_draft();
    for to in [true, false] {
        assert!(!s.roster_unsaved());
        s.roster.draft.as_mut().unwrap().terms_draft.quotes[0].set_accepts(to);
        assert!(s.roster_unsaved(), "{to}: the page says it is not saved");
        s.follow_roster_disk();
        assert_eq!(on(&s.roster.draft), Some(to), "{to}: a command run through the desk leaves the hand alone");
        assert!(s.save_draft_here().is_ok());
        assert_eq!((on(&s.roster.draft), on(&Draft::read(&s.data, &me))), (Some(to), Some(to)), "{to}: victim: a guild that turns this one switch and publishes the opposite, told it was saved");
    }
}

#[test]
fn a_hand_left_empty_takes_the_disk_whatever_copy_was_kept() {
    let (mut hand, mut kept) = (None::<u8>, Some(1));
    assert!(!super::follow_disk(&mut hand, &mut kept, Some(1), |a, b| a == b));
    assert_eq!((hand, kept), (Some(1), Some(1)));
    let (mut hand, mut kept) = (Some(2), Some(1));
    assert!(!super::follow_disk(&mut hand, &mut kept, Some(1), |a, b| a == b), "changes in hand, the disk unmoved: kept");
    assert_eq!(hand, Some(2));
    assert!(super::follow_disk(&mut hand, &mut kept, Some(3), |a, b| a == b), "changes in hand, the disk moved: said");
    assert_eq!(hand, Some(2));
    let (_turn, mut s, _me) = guild();
    s.roster.draft = None;
    s.follow_roster_disk();
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string()], "a draft dropped from the hand alone is read back from the disk");
    assert!(!s.roster.disk_moved);
}

fn judge_shell(seed: u8) -> (std::sync::MutexGuard<'static, ()>, Shell) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[seed; 16], galeed::literals::SEAT_JUDGE);
    let mut s = Shell::new(d);
    s.seat = SEATS[0];
    s.seat_key = Some(me);
    (turn, s)
}

#[test]
fn the_wallet_page_shows_its_gas_card_on_entry_on_each_branch() {
    for (cases_read, landed) in [(false, false), (true, false), (true, true)] {
        let (_turn, mut s) = judge_shell(0x47 + cases_read as u8 * 2 + landed as u8);
        s.cases_read = cases_read;
        s.wallet_landed = landed;
        s.wallet_chain_at = s.read_at();
        s.wallet_gas = vec![(1, "chain".to_string(), Ok(7))];
        s.page_entered(crate::state::Page::Wallet);
        s.enter_reads(crate::state::Page::Wallet);
        assert!(s.reading_now(crate::desk_task::Read::WalletGas), "案件读过 {cases_read} · 酬金落定 {landed}:进页即起 gas 那一读");
        assert!(!s.wallet_gas.is_empty(), "卡有行");
        assert_eq!(s.reading_now(crate::desk_task::Read::Wallet), cases_read && !landed, "酬金那一读照旧");
    }
}

#[test]
fn entering_the_wallet_from_the_rail_draws_the_gas_card_at_once() {
    let (_turn, mut s) = judge_shell(0x4b);
    crate::lang::set(crate::lang::Lang::Zh);
    s.page = crate::state::Page::Home;
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut texts = Vec::new();
    for i in 0..2 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| crate::window::desk_shell::body(ui, &mut s, crate::state::Page::Wallet));
        fn walk(sh: &egui::Shape, t: &mut Vec<String>) {
            match sh {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, t)),
                egui::Shape::Text(x) => t.push(x.galley.text().to_string()),
                _ => {}
            }
        }
        texts.clear();
        for c in &out.shapes {
            walk(&c.shape, &mut texts);
        }
    }
    assert!(s.reading_now(crate::desk_task::Read::WalletGas) || s.wallet_gas.iter().any(|(_, _, g)| g.is_ok() || g.as_ref().err().is_some_and(|e| !e.is_empty())), "从侧栏进页也起 gas 那一读");
    assert!(texts.iter().any(|x| x == crate::lang::t(crate::lang::Key::IdGas)), "进页即有卡:{texts:?}");
}

#[test]
fn a_guild_amount_typed_before_its_decimals_were_known_is_settled_on_save_as_the_judges_is() {
    let (_turn, mut s, me) = guild();
    let (read, typed) = ("0x00000000000000000000000000000000000000e5", "0x00000000000000000000000000000000000000e6");
    let row = galeed_store::global::TokenRow { chain: 424_242, address: read.to_string(), label: "T".into(), decimals: Some(6), decimals_source: galeed_store::global::DECIMALS_CHAIN.to_string(), single_source: true };
    crate::tokens::register(&s.data, &[row]).expect("a token whose decimals the chain answered");
    crate::tokens::add_manual(&s.data, 424_242, typed, "U", "6").expect("a token with its decimals typed");
    s.reread_tokens();
    let quote = |tok: &str| {
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(424_242, &format!("0x{}", "9f".repeat(32)), Some(tok)), "(address token,uint256 amountCap)");
        q.set(&[galeed_venue::quote::field::TOKEN], tok);
        q.set_amount(&galeed_venue::quote::field::AMOUNT_CAP, "1.5", None).expect("typed while the decimals were not known");
        assert!(q.encode().is_err(), "held as typed");
        q
    };
    s.roster.draft.as_mut().unwrap().terms_draft.quotes = vec![quote(typed)];
    assert_eq!(s.save_draft_here().err().map(|r| r.name()), Some(crate::lang::with_detail(galeed_cli::units::TOKEN_DECIMALS_UNREAD, crate::lang::Key::StudioFieldAmountCap.name())), "typed decimals and no chain to ask: refused by name as the judge's save is");
    assert!(Draft::read(&s.data, &me).expect("read").terms_draft.quotes.is_empty(), "nothing written");
    s.roster.draft.as_mut().unwrap().terms_draft.quotes = vec![quote(read)];
    if let Err(r) = s.save_draft_here() {
        panic!("{}", r.name());
    }
    let kept = Draft::read(&s.data, &me).expect("read").terms_draft.quotes;
    assert_eq!(kept.first().and_then(|q| q.cell(&galeed_venue::quote::field::AMOUNT_CAP)), Some("1500000"), "written in the token's smallest unit");
}

#[test]
fn a_draft_whose_tokens_decimals_were_never_read_asks_the_chain_behind_the_window_and_is_saved_when_the_answer_lands() {
    use std::sync::{Arc, Mutex};
    let (_turn, mut s, me) = guild();
    let typed = "0x00000000000000000000000000000000000000e7";
    crate::tokens::add_manual(&s.data, 424_242, typed, "U", "6").expect("a token with its decimals typed");
    s.reread_tokens();
    let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(424_242, &format!("0x{}", "9f".repeat(32)), Some(typed)), "(address token,uint256 amountCap)");
    q.set(&[galeed_venue::quote::field::TOKEN], typed);
    q.set_amount(&galeed_venue::quote::field::AMOUNT_CAP, "1.5", None).expect("typed while the decimals were not known");
    s.roster.draft.as_mut().unwrap().terms_draft.quotes = vec![q];
    let said: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
    let tell = |said: &Arc<Mutex<Option<Result<(), String>>>>| -> Box<dyn FnOnce(&mut Shell, Result<(), crate::actions::Refusal>) + Send> {
        let said = said.clone();
        Box::new(move |_, got| *said.lock().unwrap() = Some(got.map_err(|r| r.name())))
    };
    s.save_draft_then(None, tell(&said));
    assert!(said.lock().unwrap().is_none() && s.reading_now(crate::desk_task::Read::TokenFill), "victim: a person whose window stops while a token is asked about: the question runs behind it");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while said.lock().unwrap().is_none() {
        assert!(std::time::Instant::now() < until, "the answer lands");
        s.settle_reads();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(said.lock().unwrap().take(), Some(Err(crate::lang::with_detail(galeed_cli::units::TOKEN_DECIMALS_UNREAD, crate::lang::Key::StudioFieldAmountCap.name()))), "no chain to ask: refused by name, as before");
    assert!(Draft::read(&s.data, &me).expect("read").terms_draft.quotes.is_empty(), "nothing written");
    assert!(s.decimals_asked.is_empty(), "the next press asks anew");
    s.decimals_asked = vec![((424_242, typed.to_string()), galeed_cli::units::Asked::Decimals(6))];
    s.save_draft_then(None, tell(&said));
    assert_eq!(said.lock().unwrap().take(), Some(Ok(())), "answered: saved without another question");
    let kept = Draft::read(&s.data, &me).expect("read").terms_draft.quotes;
    assert_eq!(kept.first().and_then(|q| q.cell(&galeed_venue::quote::field::AMOUNT_CAP)), Some("1500000"));
}
