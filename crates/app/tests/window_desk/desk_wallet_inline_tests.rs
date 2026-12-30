use super::*;
use crate::window::desk_frames::walk::Walk;

#[test]
fn the_wallets_two_settings_are_saved_in_their_rows() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x34u8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.go(crate::state::Page::Wallet);
    w.press(t(Key::WalletPayoutCol), 0);
    let payout = format!("0x{}", "4a".repeat(20));
    w.type_on_row(t(Key::WalletPayoutWallet), &payout);
    w.press_on_row(t(Key::ReadNetSave), t(Key::WalletPayoutWallet));
    let me = w.p.shell().desk.account().expect("本席地址");
    let kept = galeed_store::settings::read(&d, &me).expect("设置读得").payout;
    assert!(kept.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(&payout)), "收款钱包在行里存了:{kept:?}");
    w.log.push(format!("盘上收款钱包 {kept:?}"));
    w.type_before_unit(t(Key::WalletRemindDaysDash), t(Key::CliLastsDays), "2");
    w.type_before_unit(t(Key::WalletRemindDaysDash), t(Key::CliLastsHours), "3");
    w.press_on_row(t(Key::ReadNetSave), t(Key::WalletRemindDaysDash));
    let secs = crate::wallet::read(&d, &me).remind_secs;
    assert_eq!(secs, 2 * 86_400 + 3 * 3_600, "提取提醒存成秒");
    w.log.push(format!("盘上提取提醒 {secs} 秒"));
    assert!(w.p.shell().desk.modal.is_none(), "没有弹窗");
    w.land("wallet-steps.txt", &w.log.join("\n"));
}

#[test]
fn the_fee_lengths_keep_their_titles() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x35u8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.genesis();
    w.go(crate::state::Page::Studio);
    let mut draft = w.p.shell().desk.draft.clone().unwrap_or_default();
    let chain = w.p.shell().desk.seat_chain().unwrap_or(0);
    let _ = crate::window::desk::studio::add_preset_to(&mut draft, chain, &crate::amanah::kinds::presets()[0]);
    w.p.shell().desk.draft = Some(draft);
    w.idle(3);
    let tab = w.painted().into_iter().find(|x| x.starts_with(t(Key::GuildTabFees))).expect("收费页签");
    w.press(&tab, 0);
    assert!(w.shows(t(Key::StudioFieldRulingWindow)) && w.shows(t(Key::StudioFieldOfferWindow)), "两行时长的标题都在:{:?}", w.painted());
}

#[test]
fn a_withdrawals_basic_rows_name_the_case_and_seat_once_and_no_label_carries_it() {
    let _turn = crate::desk_port::bench::turn();
    let s = Shell::new(std::env::temp_dir().join(format!("gd-r2221-basic-{}", std::process::id())));
    let r = wallet::Row { case_id: format!("0x{}", "ab".repeat(32)), seat: 2, ..wallet::Row::default() };
    let rows = basic_rows(&s, &r, &wallet::Expected::default(), "0x00000000000000000000000000000000000000a1", &[]);
    let seat = format!("{} · {}", crate::window::desk::rail::short(&r.case_id), fill1(Key::CasesDetailSeatN, "2"));
    assert_eq!(rows.iter().filter(|(_, _, v, _)| *v == seat).count(), 1, "{rows:?}");
    assert!(rows.iter().all(|(label, _, _, _)| !label.contains(&seat)), "{rows:?}");
    assert!(rows.iter().any(|(label, _, v, mono)| label == t(Key::WalletPayoutCol) && v.starts_with("0x") && *mono));
}

fn covered_by(broker: &str) -> crate::publish::covered::RowCover {
    crate::publish::covered::RowCover { declaration: format!("0x{}", "d1".repeat(32)), broker: broker.into(), bps: 1_000, segment: Some(1), ..Default::default() }
}

fn two_seats_and_an_offer() -> (wallet::Row, String, String) {
    let (at, broker) = (format!("0x{}", "5a".repeat(20)), format!("0x{}", "b1".repeat(20)));
    let case = |n: &str| format!("0x{}", n.repeat(32));
    let seat = |n: &str| (case(n), 0, "ruled".to_string());
    let cover = |n: &str| crate::publish::covered::SeatCover { case: case(n), seat: 0, cover: Some(covered_by(&broker)) };
    let r = wallet::Row { chain_id: 1, contract: format!("0x{}", "c0".repeat(20)), token: format!("0x{}", "70".repeat(20)), payout: at.clone(), case_id: case("0a"), state_name: "ruled".into(), seats: vec![seat("0a"), seat("0b"), seat("0c")], taken: vec![(case("0a"), 0), (case("0b"), 0)], seat_covers: vec![cover("0a"), cover("0b")], ..wallet::Row::default() };
    (r, at, broker)
}

#[test]
fn an_offer_on_a_deployment_does_not_speak_for_the_seats_already_taken() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let s = Shell::new(std::env::temp_dir().join(format!("gd-t200-seats-{}", std::process::id())));
    let (r, ..) = two_seats_and_an_offer();
    let said: Vec<String> = seats_of(&r).iter().map(|(c, n)| seat_status(&s, &r, c, *n).1).collect();
    assert_eq!(said, ["已登记 · 按声明", "已登记 · 按声明", "待接单"], "victim: a judge told by the last seat, a mere offer, that no declaration covers the deployment");
    assert!(waiting_seat(&r, &format!("0x{}", "0c".repeat(32)), 0));
}

#[test]
fn money_in_a_split_is_listed_by_its_address_with_every_case_it_serves() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(std::env::temp_dir().join(format!("gd-t200-splits-{}", std::process::id())));
    let (r, at, broker) = two_seats_and_an_offer();
    let other = wallet::Row { contract: format!("0x{}", "c1".repeat(20)), seats: vec![(format!("0x{}", "0d".repeat(32)), 0, "ruled".into())], taken: vec![(format!("0x{}", "0d".repeat(32)), 0)], ..r.clone() };
    let own = format!("0x{}", "e1".repeat(20));
    let part = |payee: &str, bps: u64| crate::publish::settling::SplitPart { payee: payee.into(), bps, ..Default::default() };
    let treasury = format!("0x{}", "a1".repeat(20));
    let x = Split { chain: 1, at: at.clone(), token: r.token.clone(), rest: own.clone(), parts: vec![part(&broker, 1_000), part(&treasury, 500), part(&own, 8_500)], ..Split::default() };
    s.wallet_rows = vec![r, other];
    s.wallet_splits = vec![x.clone()];
    assert_eq!(served(&s, &x).len(), 3, "both taken seats of one deployment and the one of the other; the offer is not served");
    let kinds: Vec<Key> = x.parts.iter().map(|p| part_key(&s, &x, &p.payee)).collect();
    assert!(kinds == [Key::RefBrokerGets, Key::RefGuildGets, Key::RefJudgeGets], "{kinds:?}");
    assert!(split_of(&s, &s.wallet_rows[1]).is_some() && !x.settles(), "an empty split has nothing to settle");
}

#[test]
fn the_steps_of_a_first_withdrawal_are_told_apart_with_the_fee_of_each() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let one = crate::publish::settling::Steps { go: 1_000, ..Default::default() };
    assert_eq!(step_rows(1, &one, true, true).len(), 1);
    let all = crate::publish::settling::Steps { open: Some(1_000), go: 1_000, settle: Some((1_000, 9_000)), ..Default::default() };
    let rows = step_rows(1, &all, false, true);
    assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["1 开立分账合约", "2 登记并提取", "3 结算"]);
    assert!(rows[2].1.contains("未用部分不扣"), "{rows:?}");
}

#[test]
fn a_settlement_whose_amounts_were_not_read_is_shown_neither_as_paid_nothing_nor_as_kept_back() {
    let _turn = crate::desk_port::bench::turn();
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(std::env::temp_dir().join(format!("gd-t200-settled-unread-{}", std::process::id())));
    let (at, token) = (format!("0x{}", "f1".repeat(20)), format!("0x{}", "70".repeat(20)));
    let x = Split { chain: 1, at: at.clone(), token: token.clone(), ..Split::default() };
    let (broker, own) = (format!("0x{}", "b1".repeat(20)), format!("0x{}", "e1".repeat(20)));
    let mut land = |rows: [&str; 2], withdrawn: bool| {
        let rows = [&broker, &own].iter().zip(rows).map(|(p, r)| format!(r#"{{{r},"payee":"{p}"}}"#)).collect::<Vec<_>>().join(",");
        let face = format!(r#"{{"instance":"{at}","ok":true,"rows":[{rows}],"token":"{token}"}}"#);
        let said = if withdrawn { s.land_settled(format!(r#"{{"settled":{face}}}"#).as_bytes()) } else { s.keep_settled(galeed::json::read_open(face.as_bytes()).unwrap()) };
        (said, settled_rows(&s, &x).into_iter().map(|(_, what)| what).collect::<Vec<_>>())
    };
    let unread = r#""kept":null,"paid":null"#;
    for withdrawn in [false, true] {
        let (said, rows) = land([unread, unread], withdrawn);
        assert_eq!(said, Key::WalletSettledUnread, "victim: a judge told a party was not paid, or that all were, when neither was read");
        assert_eq!(rows, vec![t(Key::WalletPartUnread); 2]);
    }
    let (said, rows) = land([r#""kept":"0","paid":"10""#, unread], false);
    assert!(said == Key::WalletSettledUnread && rows[0] != rows[1] && rows[1] == t(Key::WalletPartUnread), "{rows:?}");
    assert_eq!(land([r#""kept":"0","paid":"10""#, r#""kept":"0","paid":"90""#], true).0, Key::WalletSettled);
    assert_eq!(land([r#""kept":"0","paid":"10""#, r#""kept":"90","paid":"0""#], false).0, Key::WalletSettledSome);
}
