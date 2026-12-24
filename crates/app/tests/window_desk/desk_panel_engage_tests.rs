use super::*;
use crate::window::desk_frames::walk::Walk;

fn guild_walk(seed: u8) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, Walk) {
    let (turn, d, _me) = crate::desk_port::bench::vault(&[seed; 16], "guild");
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    if w.p.shell().desk.roster.draft.is_none() {
        w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    }
    w.p.shell().desk.roster.section = crate::window::desk::roster::SECTION_ENGAGE;
    w.idle(4);
    (turn, d, w)
}

#[test]
fn the_engagements_tab_engages_and_keeps() {
    let (_turn, d, mut w) = guild_walk(0x38);
    crate::lang::set(crate::lang::Lang::Zh);
    let preset = &crate::amanah::kinds::presets()[0];
    let book = preset.panel_on(galeed_cli::chain::first().id).expect("预置的账簿").to_string();
    w.press_on_row(t(Key::PanelFormGo), preset.name());
    assert!(w.p.shell().desk.panel.confirming, "预置行的「承接」开确认卡");
    assert!(w.p.shell().desk.panel.form.book && w.p.shell().desk.panel.form.panel_book.eq_ignore_ascii_case(&book), "账簿地址取预置表,不必手填");
    assert!(w.shows(&short(&book)), "确认卡列着账簿地址:{:?}", w.painted());
    w.press(t(Key::CfBack), 0);
    let router = format!("0x{}", "6c".repeat(20));
    w.type_on_row(t(Key::PanelRouterAddr), &router);
    w.press_on_row(t(Key::ReadNetSave), t(Key::PanelRouterAddr));
    let me = w.p.shell().desk.account().expect("本席");
    assert_eq!(galeed_store::settings::read(&d, &me).expect("设置读得").router.as_deref(), Some(router.as_str()), "路由器地址落盘");
    drop(w);
    crate::kept::forget();
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.idle(2);
    assert_eq!(crate::actions::router_of(&d, &me).as_deref(), Some(router.as_str()), "重开之后还在");
    let file = crate::panel::papers(&d, &me).expect("文书目录").join(crate::panel::ENGAGEMENTS_FILE);
    let row = format!(r#"{{"engagements":[{{"book":"{book}","expires":1900000000,"kind":"engage","members":["0x{m}"],"router":"{router}","route":"eoa"}}]}}"#, m = "7e".repeat(20));
    galeed_store::local::write(&file, row.as_bytes()).expect("写承接档");
    crate::kept::forget();
    w.go(crate::state::Page::Guild);
    if w.p.shell().desk.roster.draft.is_none() {
        w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    }
    w.p.shell().desk.roster.section = crate::window::desk::roster::SECTION_ENGAGE;
    w.idle(4);
    let name = preset.name().to_string();
    w.press(&name, 0);
    assert!(matches!(w.p.shell().desk.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::Engaged(_))), "行点进那一场所的内页");
    assert!(w.shows(&short(&router)), "内页列着路由器");
    w.press(t(Key::PanelReengage), 0);
    let f = w.p.shell().desk.panel.form.clone();
    assert!(w.p.shell().desk.panel.confirming && f.book && f.panel_book.eq_ignore_ascii_case(&book) && f.router.eq_ignore_ascii_case(&router), "重新承接先填这一场所的现值:{f:?}");
    w.land("engage-steps.txt", &w.log.join("\n"));
}

#[test]
fn the_engagement_card_says_its_fee_as_the_roster_publication_does() {
    let (_turn, _d, mut w) = guild_walk(0x3a);
    crate::lang::set(crate::lang::Lang::Zh);
    let preset = &crate::amanah::kinds::presets()[0];
    let book = preset.panel_on(galeed_cli::chain::first().id).expect("预置的账簿").to_string();
    let open = |w: &mut Walk, fee: Option<Result<(u64, u128, bool), String>>| {
        let p = &mut w.p.shell().desk.panel;
        p.form = panel::EngageForm { book: true, panel_book: book.clone(), ..panel::EngageForm::default() };
        p.confirming = true;
        p.fee_asked = true;
        p.fee = fee;
        w.idle(3);
    };
    open(&mut w, Some(Ok((90_000, 94_500_000_000_000, false))));
    let figure = "0.0000945 ETH".to_string();
    assert!(w.shows(t(Key::U3GasEstimate)) && w.shows(&figure), "读到的费用写成 ETH 上限:{:?}", w.painted());
    open(&mut w, Some(Ok((90_000, 94_500_000_000_000, true))));
    assert!(w.shows(t(Key::RosterFeeFallback)), "后备费率照实说");
    open(&mut w, Some(Err(crate::roster::ESTIMATE_REVERT.to_string())));
    w.idle(8);
    let card = galeed_ui::probe::sheets(&w.ctx).into_iter().last().expect("the sheet").card.width();
    assert!(card < 700.0, "victim: a guild whose sheet lies across the whole window for two time fields a few points too narrow: {card}");
    let revert = crate::window::desk::refusal_parts(&crate::actions::Refusal::named(crate::roster::ESTIMATE_REVERT.into())).0;
    assert!(w.shows(&revert) && !w.shows(&figure), "链说会失败,具名说,不写数:{:?}", w.painted());
    open(&mut w, None);
    assert!(w.shows(t(Key::RosterGasUnread)), "没估出,照名单发布那一处说");
    w.p.shell().desk.panel.fee_asked = false;
    w.idle(3);
    for _ in 0..40 {
        if w.p.shell().desk.panel.fee.is_some() {
            break;
        }
        w.idle(1);
    }
    let got = w.p.shell().desk.panel.fee.clone();
    let Some(Err(why)) = &got else { panic!("进卡读一回,这里读不成:{got:?}") };
    assert!(!why.is_empty(), "读不成有名字");
    let at: u64 = w.p.shell().desk.panel.form.expires.parse().expect("the sheet opens with an expiry");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert!(at > now + 86_000 && at <= now + 86_400, "victim: a guild whose engagement ended the next day without the sheet saying so");
    w.idle(2);
    let said = crate::window::desk::roster::fee_not_figured(Some(why), false);
    assert!(!said.is_empty() && w.shows(&said), "卡上具名,不留空:{said} {:?}", w.painted());
}

#[test]
fn the_engaged_page_says_when_it_landed_and_nothing_without_a_block() {
    let (_turn, d, mut w) = guild_walk(0x3b);
    crate::lang::set(crate::lang::Lang::Zh);
    let preset = &crate::amanah::kinds::presets()[0];
    let book = preset.panel_on(galeed_cli::chain::first().id).expect("预置的账簿").to_string();
    let me = w.p.shell().desk.account().expect("本席");
    let file = crate::panel::papers(&d, &me).expect("文书目录").join(crate::panel::ENGAGEMENTS_FILE);
    let chain = w.p.shell().desk.wire.chain_id;
    let secs = 1_800_000_000u64;
    w.p.shell().desk.moments.put(chain, 4321, crate::blocktime::Moment { secs, single: false });
    for (block, shown) in [(Some(4321u64), true), (None, false)] {
        let receipt = block.map(|b| galeed::json::read_open(format!(r#"{{"blockNumber":"0x{b:x}","status":"0x1"}}"#).as_bytes()).expect("a receipt as a node gives it"));
        let at = format!(r#""block":{},"#, galeed::json::canonical_text(&galeed_cli::v4::landed_block(receipt.as_ref())));
        let row = format!(r#"{{"engagements":[{{{at}"book":"{book}","expires":1900000000,"kind":"engage","members":["0x{m}"],"route":"eoa"}}]}}"#, m = "7e".repeat(20));
        galeed_store::local::write(&file, row.as_bytes()).expect("写承接档");
        crate::kept::forget();
        w.p.shell().desk.push(crate::desk_nav::Frame::Engaged(book.clone()));
        w.idle(4);
        assert!(matches!(w.p.shell().desk.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::Engaged(_))), "在内页");
        let when = crate::clock::time_text(secs, w.p.shell().desk.zone());
        assert_eq!(w.shows(t(Key::PanelEngagedAt)), shown, "有区块才有承接时间一行:{:?}", w.painted());
        assert_eq!(w.shows(&when), shown, "写成那一块的时刻:{:?}", w.painted());
        w.p.shell().desk.nav = Default::default();
        w.idle(2);
    }
}
