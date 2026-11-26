use super::*;
use crate::window::desk_frames::walk::Walk;

#[test]
fn the_wallets_two_settings_are_saved_in_their_rows() {
    crate::lang::set(crate::lang::Lang::Zh);
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x34u8; 16], "judge");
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
    crate::lang::set(crate::lang::Lang::Zh);
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0x35u8; 16], "judge");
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
    let s = Shell::new(std::env::temp_dir().join(format!("gd-r2221-basic-{}", std::process::id())));
    let r = wallet::Row { case_id: format!("0x{}", "ab".repeat(32)), seat: 2, ..wallet::Row::default() };
    let rows = basic_rows(&s, &r, &wallet::Expected::default(), "0x00000000000000000000000000000000000000a1", None);
    let seat = format!("{} · {}", crate::window::desk::rail::short(&r.case_id), fill1(Key::CasesDetailSeatN, "2"));
    assert_eq!(rows.iter().filter(|(_, _, v, _)| *v == seat).count(), 1, "{rows:?}");
    assert!(rows.iter().all(|(label, _, _, _)| !label.contains(&seat)), "{rows:?}");
    assert!(rows.iter().any(|(label, _, v, mono)| label == t(Key::WalletPayoutCol) && v.starts_with("0x") && *mono));
}
