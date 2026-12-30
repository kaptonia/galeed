use crate::lang::{t, Key};
use crate::window::desk_frames::walk::Walk;

#[test]
fn every_place_a_page_puts_keys_at_its_head_draws_them_and_a_press_reaches_the_page() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x37u8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Judge);
    assert!(w.shows(t(Key::GuildRefresh)), "起始位置的首页:登记的键画在顶栏:{:?}", w.painted());
    w.go(crate::state::Page::Wallet);
    assert!(w.shows(t(Key::GuildRefresh)), "根页:登记的键画在顶栏:{:?}", w.painted());
    w.go(crate::state::Page::Verdicts);
    let seat = crate::watch::Seat { case_id: format!("0x{}", "ab".repeat(32)), at: format!("0x{}", "cd".repeat(20)), accepted: 1, ..crate::watch::Seat::default() };
    let item = crate::watch::Item::default();
    let key = crate::verdict::Pick::of(&seat, Some(&item)).key();
    {
        let s = &mut w.p.shell().desk;
        s.seats = vec![seat];
        s.seat_items = vec![item];
        s.push(crate::desk_nav::Frame::Verdict(key));
    }
    w.idle(5);
    assert!(crate::window::desk::keys_in_page(&w.p.shell().desk), "判词页是推进去的一页");
    for k in [Key::StudioSave, Key::VerdictSignOutAsk] {
        assert_eq!(w.all(t(k)).len(), 1, "推进去的判词页:登记的「{}」画了一处:{:?}", t(k), w.painted());
    }
    w.press(t(Key::VerdictSignOutAsk), 0);
    assert_eq!(w.p.shell().desk.verdict_tab, crate::window::desk::verdicts::TABS.len() - 1, "按「签出判词」即进判词页的签出处理:尚不可签出时翻到签出签");
    w.press(t(Key::StudioSave), 0);
    assert!(w.p.shell().desk.refusal.is_none() && w.shows(t(Key::DoneDraftSaved)), "按「保存草稿」即存下草稿:{:?}", w.painted());
}

#[test]
fn the_widest_rung_heading_fits_the_least_width_in_both_languages() {
    let widest = |pick: fn((&'static str, &'static str)) -> &'static str| {
        let w = |k: Key| pick(crate::lang::both(k));
        let gets = |role: Key, pct: &str| format!("{} {pct}", w(Key::OutcomeRoleGets).replace("{0}", w(role)));
        format!("{}{}{}{}{}", w(Key::VerdictRungN).replace("{0}", "63"), crate::verdict::LABEL_SEP, gets(Key::RoleBuyer, "33.3%"), crate::verdict::LABEL_SEP, gets(Key::RoleSeller, "66.6%"))
    };
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    for title in [widest(|p| p.0), widest(|p| p.1)] {
        let mut w = 0.0;
        let _ = ctx.run_ui(Default::default(), |root| {
            egui::CentralPanel::default().show_inside(root, |ui| w = ui.painter().layout_no_wrap(title.clone(), galeed_ui::tokens::Type::Body.font(), egui::Color32::BLACK).size().x);
        });
        assert!(w > 0.0 && w <= galeed_ui::tokens::MAIN_MIN_W - 120.0, "最长的行题「{title}」宽 {w},最窄宽度下的行里放得下");
    }
}

#[test]
fn eth_is_sent_from_the_wallet_page_after_the_address_twice_and_a_price() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x5bu8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.go(crate::state::Page::Wallet);
    let gas = vec![(1, "Ethereum".to_string(), Ok(1_000_000_000_000_000_000)), (10, "OP Mainnet".to_string(), Ok(0))];
    w.p.shell().desk.wallet_gas = gas.clone();
    w.idle(2);
    w.p.shell().desk.wallet_gas = gas.clone();
    w.idle(1);
    let send = crate::lang::t(Key::SweepSend);
    assert_eq!(w.all(send).len(), 2, "one on each network's row: {:?}", w.painted());
    w.press(send, 1);
    assert!(w.p.shell().desk.eth_sheet.is_none(), "nothing there: the key is grey");
    w.p.shell().desk.wallet_gas = gas;
    w.idle(1);
    w.press(send, 0);
    let sheet = w.p.shell().desk.eth_sheet.clone().expect("the sheet");
    assert_eq!(sheet.chain, 1);
    let to = "0x7a500000000000000000000000000000000085c3";
    let me = w.p.shell().desk.key().expect("a key").to_string();
    let typed = crate::ethsend::Sheet { to: to.into(), typed: "0.5".into(), ..sheet };
    let (at, amount) = typed.asked(&me).expect("an address and an amount");
    let good = crate::ethsend::Trial { chain: 1, to: at.clone(), amount: 500_000_000_000_000_000, fee_cap: 63_000_000_000_000, held: 1_000_000_000_000_000_000 };
    let mut shown = |sh: crate::ethsend::Sheet| {
        w.p.shell().desk.eth_sheet = Some(sh);
        w.idle(3);
        w.painted()
    };
    let priced = crate::ethsend::Sheet { trial: Some((at.clone(), amount, Ok(good))), ..typed.clone() };
    let has = |words: &[String], want: &str| words.iter().any(|x| x.contains(want));
    let once = shown(priced.clone());
    assert!(has(&once, crate::lang::t(Key::EthSendTwice)) && !priced.ready(&me), "victim: one who mistyped the address and is not asked again: {once:?}");
    let two_ways = shown(crate::ethsend::Sheet { again: "0x7a500000000000000000000000000000000085c4".into(), ..priced.clone() });
    assert!(has(&two_ways, crate::lang::t(Key::RefusalEthSendAgain)), "{two_ways:?}");
    let short = shown(crate::ethsend::Sheet { again: to.into(), trial: Some((at, amount, Err(crate::bridge::R_SHORT.into()))), ..typed });
    assert!(has(&short, crate::lang::t(Key::RefusalBridgeShort)), "{short:?}");
    let own = shown(crate::ethsend::Sheet { to: me, ..priced.clone() });
    assert!(has(&own, crate::lang::t(Key::RefusalEthSendSelf)), "{own:?}");
    let known = shown(crate::ethsend::Sheet { known: true, ..priced });
    assert!(!has(&known, crate::lang::t(Key::EthSendTwice)), "an address in the book is typed once: {known:?}");
}
