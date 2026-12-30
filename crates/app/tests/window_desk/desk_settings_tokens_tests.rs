use super::*;

#[test]
fn a_tokens_use_and_its_reading_are_said_in_words() {
    let _turn = crate::desk_port::bench::turn();
    let mut s = Shell::new(std::path::PathBuf::from("/nonexistent/galeed-token-use"));
    assert_eq!(used_words(&s, &[]), t(Key::StudioRoleNone));
    assert_eq!(used_words(&s, &["1:0xa".into()]), t(Key::StudioVenueQuoteOne));
    assert_eq!(used_words(&s, &["1:0xa".into(), "1:0xb".into(), "1:0xc".into()]), crate::lang::fill1(Key::StudioVenueQuotes, "3"));
    let quote = |chain: u64, fixed: &str| crate::amanah::Quote { key: format!("{chain}:0xa:0x01"), type_string: "(address token,uint256 feeFixed)".into(), cells: vec!["0x0000000000000000000000000000000000000001".into(), fixed.into()] };
    s.draft = Some(crate::amanah::Draft { quotes: vec![quote(1, "5"), quote(10, "5")], ..Default::default() });
    assert_eq!(used_words(&s, &["1:0xa:0x01".into(), "10:0xa:0x01".into()]), t(Key::StudioVenueQuoteOne), "one venue on two networks: one quote");
    assert_eq!(reading_words(&crate::tokens::Reading::Decimals(6, false)), crate::lang::fill1(Key::NeedTokenOk, "6"));
    assert!(reading_words(&crate::tokens::Reading::Decimals(6, true)).ends_with(t(Key::ChainAtSingle)));
    assert_eq!(reading_words(&crate::tokens::Reading::NoCode), t(Key::CheckNoContract));
    let unread = reading_words(&crate::tokens::Reading::Unreachable);
    assert!(!unread.is_empty() && unread != reading_words(&crate::tokens::Reading::NoDecimals), "{unread}");
}

fn sheet_frame(ctx: &egui::Context, s: &mut Shell) -> egui::FullOutput {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| {
        egui::CentralPanel::default().show_inside(ui, |ui| token_sheet(ui, s));
    })
}

#[test]
fn the_token_sheet_keeps_its_rows_inside_its_card_and_offers_the_decimals_key_only_for_typed_decimals() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5e; 16], "judge");
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me);
    let chain = s.tokens_page_chain();
    let factory = crate::tokens::coins_in(None, chain).into_iter().find(|r| r.decimals.is_some()).expect("a built-in token");
    let typed = galeed_store::global::TokenRow { address: format!("0x{}", "d4".repeat(20)), label: "Mine".into(), decimals: Some(8), decimals_source: galeed_store::global::DECIMALS_MANUAL.into(), single_source: false, ..factory.clone() };
    crate::tokens::add_manual(&d, chain, &typed.address, &typed.label, "8").expect("a token typed by hand");
    s.reread_tokens();
    assert!(s.tokens_on(chain).iter().any(|r| r.address == typed.address) && s.tokens_on(chain).iter().any(|r| r.address == factory.address), "both rows are on the page's chain");
    for (row, keyed) in [(factory, false), (typed, true)] {
        for lang in [crate::lang::Lang::En, crate::lang::Lang::Zh] {
            crate::lang::set(lang);
            s.settings_token = Some(row.address.clone());
            s.token_seen = Some(crate::window::desk::settings::TokenSeen { chain, address: row.address.clone(), quotes: vec!["q".into()], read: crate::tokens::Reading::Decimals(row.decimals.unwrap_or(0), true) });
            let ctx = egui::Context::default();
            let _ = galeed_ui::skin::dress(&ctx);
            let mut out = sheet_frame(&ctx, &mut s);
            for _ in 0..12 {
                out = sheet_frame(&ctx, &mut s);
            }
            let texts = crate::window::faces::texts_of(&out);
            let card = galeed_ui::probe::sheets(&ctx).into_iter().last().map(|x| x.card).unwrap_or_else(|| panic!("the sheet is drawn: chain {chain}, open {:?}, rows {:?}, drawn {:?}", s.settings_token, s.tokens_on(chain).iter().map(|r| r.address.clone()).collect::<Vec<_>>(), texts.iter().map(|x| x.text.clone()).collect::<Vec<_>>()));
            let over: Vec<(String, f32)> = texts.iter().filter(|x| x.rect.right() > card.right() + 0.5).map(|x| (x.text.clone(), x.rect.right())).collect();
            assert!(over.is_empty(), "{lang:?} {}: nothing past the card's right edge {}: {over:?}", row.label, card.right());
            let said: Vec<String> = texts.iter().map(|x| x.text.clone()).collect();
            for w in [t(Key::TokenRemoveAsk), t(Key::ToastClose), t(Key::TokenOnChain)] {
                assert!(said.iter().any(|x| x == w), "{lang:?} {}: '{w}' drawn: {said:?}", row.label);
            }
            assert_eq!(said.iter().any(|x| x == t(Key::TokenDecimalsEdit)), keyed, "{lang:?} {}: the decimals key only for decimals typed by hand", row.label);
        }
    }
    crate::lang::set(crate::lang::Lang::Zh);
}

#[test]
fn a_contract_that_does_not_answer_decimals_is_not_said_as_a_chain_out_of_reach() {
    use crate::tokens::Reading;
    let quiet = crate::lang::both_of(|| reading_words(&Reading::NoDecimals));
    let away = crate::lang::both_of(|| reading_words(&Reading::Unreachable));
    assert_ne!(quiet.zh, away.zh, "zh: each reading says its own");
    assert_ne!(quiet.en, away.en, "en: each reading says its own");
    assert_eq!(quiet, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::SettingsTokensNoDecimals).to_string()));
    assert_eq!(away, crate::lang::both_of(|| super::super::said(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD)), "out of reach keeps the refusal's own words");
    let asked = crate::lang::both_of(|| crate::lang::fill1(crate::lang::Key::SettingsTokensDecimalsTypedAsk, &reading_words(&Reading::NoDecimals)));
    assert!(asked.zh.starts_with(&quiet.zh) && asked.en.starts_with(&quiet.en), "the add sheet asks with the detail sheet's words: {asked:?}");
}
