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
fn the_running_line_puts_the_count_where_a_long_network_name_does_not_push_it_off() {
    let of = |step, of, lang| {
        crate::lang::set(lang);
        crate::window::own::engage_said(&crate::panel::Engaging { chain: 1, at: 1, of, step }, if lang == crate::lang::Lang::Zh { "以太坊主网" } else { "Ethereum Mainnet" })
    };
    use crate::{lang::Lang, panel::Step};
    let said = [(Step::Roster, 3, Lang::En), (Step::Check, 1, Lang::En), (Step::Send, 3, Lang::En), (Step::Roster, 3, Lang::Zh), (Step::Send, 1, Lang::Zh)].map(|(s, n, l)| of(s, n, l));
    crate::lang::set(Lang::Zh);
    assert_eq!(said, ["Reading 1/3 \u{b7} Ethereum Mainnet", "Reading \u{b7} Ethereum Mainnet", "Sending 1/3 \u{b7} Ethereum Mainnet", "承接读链 1/3 \u{b7} 以太坊主网", "承接广播 \u{b7} 以太坊主网"], "victim: a guild who cannot see how many of its networks are done");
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
    let row = format!(r#"{{"engagements":[{{"book":"{book}","expires":1900000000,"kind":"engage","members":["0x{m}"],"router":"{router}","route":"eoa","termsHash":"{h}"}}]}}"#, m = "7e".repeat(20), h = preset.chains[0].1);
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
    assert!(at > now + 364 * 86_400 && at <= now + 365 * 86_400, "victim: a guild whose engagement ends the next day and is drawn from no more");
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
        let row = format!(r#"{{"engagements":[{{{at}"book":"{book}","expires":1900000000,"kind":"engage","members":["0x{m}"],"route":"eoa","termsHash":"{h}"}}]}}"#, m = "7e".repeat(20), h = preset.chains[0].1);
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

#[test]
fn the_engagement_sheet_shows_the_whole_date_it_ends_on_in_both_languages() {
    let book = crate::amanah::kinds::presets()[0].panel_on(galeed_cli::chain::first().id).expect("预置的账簿").to_string();
    for (seed, lang) in [(0x3c, crate::lang::Lang::Zh), (0x3d, crate::lang::Lang::En)] {
        let (_turn, _d, mut w) = guild_walk(seed);
        crate::lang::set(lang);
        let p = &mut w.p.shell().desk.panel;
        p.form = panel::EngageForm { book: true, panel_book: book.clone(), expires: "1798329600".into(), ..panel::EngageForm::default() };
        p.confirming = true;
        w.idle(4);
        let day = crate::clock::moment_of(w.p.shell().desk.zone(), 1_798_329_600).day;
        assert!(w.shows(&day), "victim: a guild that cannot see its engagement ends the next day: {day} {:?}", w.painted());
        let card = galeed_ui::probe::sheets(&w.ctx).into_iter().last().expect("the sheet").card.width();
        assert!(card < 700.0, "the sheet keeps its width: {card}");
    }
    crate::lang::set(crate::lang::Lang::Zh);
}

pub(super) fn engaged_row(book: &str, standard: &str, expires: u64) -> String {
    format!(r#"{{"amanahHashes":["0x{w}"],"book":"{book}","chain":1,"codeHash":"{standard}","expires":{expires},"kind":"engage","members":["0x{m}"],"route":"eoa","termsHash":"{standard}"}}"#, w = "5a".repeat(32), m = "7e".repeat(20))
}

fn covenant_quoting(w: &mut Walk, codes: &[&str]) {
    let s = &mut w.p.shell().desk;
    let (chain, me) = (s.wire.chain_id, s.account().expect("the guild"));
    let mut draft = roster::Draft::default();
    draft.terms_draft.text_md = "本会约法".into();
    draft.terms_draft.version = 1;
    draft.terms_draft.quotes = codes.iter().map(|c| crate::amanah::Quote { key: crate::amanah::quote_key(chain, c, None), type_string: "(uint256 fee,bool autoAccept)".into(), cells: vec!["7".into(), "false".into()] }).collect();
    let bytes = draft.covenant_bytes(&me, chain, 1_790_000_000).expect("a covenant");
    s.roster.logs = Some(galeed_roster::Logs { publications: vec![galeed_roster::Publication::of(&me, 7, 0, &bytes)], ..Default::default() });
    w.idle(4);
}

#[test]
fn the_earlier_contract_is_offered_to_a_guild_whose_covenant_quotes_it_and_to_no_other() {
    let first = galeed_cli::chain::first().id;
    let [new, earlier] = [0, 1].map(|i| &crate::amanah::kinds::presets()[i]);
    let codes = [new, earlier].map(|p| p.on(first).expect("on it").0.to_string());
    let (_turn, _d, mut w) = guild_walk(0x3f);
    crate::lang::set(crate::lang::Lang::Zh);
    let seen = |w: &mut Walk| (w.shows(new.name()), w.shows(earlier.name()));
    assert_eq!(w.p.shell().desk.seat_chain(), Some(first));
    assert_eq!(seen(&mut w), (true, false), "nothing published or not read: {:?}", w.painted());
    covenant_quoting(&mut w, &[&codes[0]]);
    assert_eq!(seen(&mut w), (true, false), "victim: a new guild that takes the earlier contract for one to engage on");
    covenant_quoting(&mut w, &[&codes[0], &codes[1]]);
    assert_eq!(seen(&mut w), (true, true), "victim: a guild on another machine whose covenant quotes the earlier contract, with no way to engage: {:?}", w.painted());
    w.press_on_row(t(Key::PanelFormGo), earlier.name());
    let f = w.p.shell().desk.panel.form.clone();
    assert!(w.p.shell().desk.panel.confirming && f.standard_code_hash == codes[1] && Some(f.panel_book.as_str()) == earlier.panel_on(first), "{f:?}");
}

#[test]
fn a_guild_engaged_on_the_earlier_contract_still_has_the_new_one_to_engage() {
    let first = galeed_cli::chain::first().id;
    let on: Vec<(&crate::amanah::kinds::Preset, String)> = crate::amanah::kinds::presets().iter().filter_map(|p| Some((p, p.on(first)?.0.to_string()))).collect();
    let [(new, _), (earlier, code)] = on.as_slice() else { panic!("both generations are listed: {on:?}") };
    let book = new.panel_on(first).expect("the book").to_string();
    assert_eq!(Some(book.as_str()), earlier.panel_on(first), "one book serves both");
    let (_turn, d, mut w) = guild_walk(0x3e);
    covenant_quoting(&mut w, &[new.on(first).expect("on it").0, code]);
    for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
        crate::lang::set(lang);
        let me = w.p.shell().desk.account().expect("the seat");
        let file = crate::panel::papers(&d, &me).expect("papers").join(crate::panel::ENGAGEMENTS_FILE);
        galeed_store::local::write(&file, format!(r#"{{"engagements":[{}]}}"#, engaged_row(&book, code, 1_900_000_000)).as_bytes()).expect("written");
        crate::kept::forget();
        w.idle(4);
        let keys = w.painted().iter().filter(|x| x.as_str() == t(Key::PanelFormGo)).count();
        assert_eq!(keys, 1, "victim: a guild no buyer on the new contract can choose, told it is engaged there: {:?}", w.painted());
        w.press_on_row(t(Key::PanelFormGo), new.name());
        let f = w.p.shell().desk.panel.form.clone();
        assert!(f.book && f.standard_code_hash.eq_ignore_ascii_case(new.on(first).expect("on it").0), "it engages the new one: {f:?}");
        w.press(t(Key::CfBack), 0);
    }
    crate::lang::set(crate::lang::Lang::Zh);
    let me = w.p.shell().desk.account().expect("the seat");
    let file = crate::panel::papers(&d, &me).expect("papers").join(crate::panel::ENGAGEMENTS_FILE);
    let both = [engaged_row(&book, code, 1_900_000_000), engaged_row(&book, new.on(first).expect("on it").0, 1_910_000_000)].join(",");
    galeed_store::local::write(&file, format!(r#"{{"engagements":[{both}]}}"#).as_bytes()).expect("written");
    crate::kept::forget();
    w.idle(4);
    assert!(!w.shows(t(Key::PanelFormGo)), "both are engaged now: {:?}", w.painted());
    for p in [new, earlier] {
        let hash = p.on(first).expect("on it").0.to_string();
        w.p.shell().desk.push(crate::desk_nav::Frame::Engaged(panel::Target::on_book(&book, &hash).key()));
        w.idle(4);
        assert!(w.shows(p.name()), "each opens its own page: {:?}", w.painted());
        w.press(t(Key::PanelReengage), 0);
        let f = w.p.shell().desk.panel.form.clone();
        assert!(w.p.shell().desk.panel.confirming && f.standard_code_hash.eq_ignore_ascii_case(&hash), "victim: a guild that renews one and sends the other: {f:?}");
        w.press(t(Key::CfBack), 0);
        w.p.shell().desk.nav = Default::default();
        w.idle(2);
    }
}

#[test]
fn the_service_contract_is_there_to_engage_on_a_test_network_and_not_on_mainnet() {
    let (_turn, _d, mut w) = guild_walk(0x3b);
    crate::lang::set(crate::lang::Lang::Zh);
    let p = crate::amanah::kinds::presets().iter().find(|p| p.kind == "MIKNAH").expect("shipped");
    for (chain, listed) in [(11_155_111, true), (11_155_420, true), (84_532, true), (1, false), (10, false), (8_453, false)] {
        w.p.shell().desk.home_chain = Some(chain);
        w.idle(3);
        assert_eq!(w.shows(p.name()), listed, "{chain}: victim: a guild on a test network that cannot engage on it, or one offered it where it is not listed: {:?}", w.painted());
    }
    w.p.shell().desk.home_chain = Some(11_155_111);
    w.idle(3);
    w.press_on_row(t(Key::PanelFormGo), p.name());
    let f = w.p.shell().desk.panel.form.clone();
    assert!(f.book && f.panel_book == p.panel && f.standard_code_hash == p.code_hash, "the book and the standard come from the table: {f:?}");
}

#[test]
fn what_another_program_wrote_shows_by_itself_and_on_sync() {
    let (_turn, d, mut w) = guild_walk(0x3b);
    crate::lang::set(crate::lang::Lang::Zh);
    let me = w.p.shell().desk.account().expect("本席");
    let preset = &crate::amanah::kinds::presets()[0];
    let (hash, _) = preset.on(galeed_cli::chain::first().id).expect("a standard");
    let book = preset.panel_on(galeed_cli::chain::first().id).expect("a book");
    let papers = crate::panel::papers(&d, &me).expect("papers");
    let row = format!(r#"{{"engagements":[{{"book":"{book}","expires":1900000000,"kind":"engage","members":["0x{}"],"route":"eoa","termsHash":"{hash}"}}]}}"#, "7e".repeat(20));
    galeed_store::local::write(&papers.join(crate::panel::ENGAGEMENTS_FILE), row.as_bytes()).expect("kept");
    let of = crate::panel::Target::on_book(book, hash).key();
    let owed = papers.join(crate::owed::FILE);
    let aside = d.join("aside");
    let saved = |judge: &str| {
        let mut hand = crate::roster::Draft::default();
        hand.judges.push(crate::roster::Judge { addr: judge.into(), ..Default::default() });
        hand
    };
    let (was, new) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000c3");
    crate::owed::settle(&d, &me, crate::owed::ENGAGE, &of, &[(10, None)]).expect("nothing owed");
    crate::owed::settle(&d, &me, crate::owed::ENGAGE, &of, &[(10, Some("x".into())), (8453, None)]).expect("owed");
    crate::owed::settle(&d, &me, crate::owed::ENGAGE, &of, &[(10, None)]).expect("made up");
    saved(new).write(&d, &me).expect("the draft another program saves");
    let draft = papers.join(crate::roster::DRAFT_FILE);
    let elsewhere: Vec<(std::path::PathBuf, std::path::PathBuf)> = [&owed, &draft].into_iter().enumerate().map(|(i, p)| (p.clone(), aside.with_extension(i.to_string()))).collect();
    for (p, a) in &elsewhere {
        std::fs::copy(p, a).expect("set aside");
    }
    let named = crate::window::desk::cases::chain_named(&w.p.shell().desk, 10);
    for sync in [false, true] {
        crate::owed::settle(&d, &me, crate::owed::ENGAGE, &of, &[(10, Some("x".into()))]).expect("owed");
        saved(was).write(&d, &me).expect("this window's own draft");
        w.p.shell().desk.reread_roster_draft();
        w.p.shell().desk.follow_papers();
        w.idle(4);
        let shown = |w: &mut Walk| w.painted().iter().any(|x| x.contains(&named) && x.contains("还没发到"));
        assert!(shown(&mut w), "owed is said: {:?}", w.painted());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while w.p.shell().desk.reader.busy() && std::time::Instant::now() < until {
            w.idle(1);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if sync {
            let far = std::time::Instant::now() + std::time::Duration::from_secs(3_600);
            let root = w.p.shell().home.as_ref().map(|h| h.root().to_path_buf());
            w.p.shell().desk.lock_probed = Some((far, root));
            w.p.shell().desk.register_looked = Some(far);
        }
        for (p, a) in &elsewhere {
            std::fs::copy(a, p).expect("another program writes");
        }
        if sync {
            w.p.shell().desk.sync_pages(None, crate::window::desk::now());
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            w.idle(1);
            if !shown(&mut w) || (sync || std::time::Instant::now() > until) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(!shown(&mut w), "sync {sync}: victim: a guild told a network is owed after another program made it up, who pays for it again: {:?}", w.painted());
        let hand = w.p.shell().desk.roster.draft.as_ref().map(|d| d.judges.iter().map(|j| j.addr.clone()).collect::<Vec<_>>());
        assert_eq!(hand, Some(vec![new.to_string()]), "sync {sync}: victim: a guild whose window keeps the draft from before the one just saved for it");
    }
}

#[test]
fn the_engagement_sheet_says_how_many_transactions_go_out_however_long_the_names_are() {
    for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
        crate::lang::set(lang);
        let (_turn, _d, mut w) = guild_walk(0xac);
        crate::lang::set(lang);
        let preset = &crate::amanah::kinds::presets()[0];
        w.p.shell().desk.panel.form = crate::panel::EngageForm { book: true, panel_book: preset.panel_on(galeed_cli::chain::first().id).expect("a book").to_string(), expires: "1900000000".into(), ..Default::default() };
        w.p.shell().desk.panel.confirming = true;
        w.p.shell().desk.panel.fee_asked = true;
        let form = w.p.shell().desk.panel.form.clone();
        w.p.shell().desk.panel.fee_of = (form.expires.clone(), form.router.clone());
        for there in [Vec::new(), vec![1, 10, 84532]] {
            let absent = vec![(11_155_111u64, panel::R_NO_TARGET.to_string())];
            w.p.shell().desk.panel.on = Some((vec![1, 10, 84532, 11_155_111], absent));
            w.p.shell().desk.panel.there = there.clone();
            w.idle(3);
            let desk = &w.p.shell().desk;
            let chains = [1u64, 10, 84532];
            let said = if there.is_empty() { each_chain_said(desk, &chains).expect("said") } else { fill1(Key::PanelAlreadyOn, &chains.map(|c| crate::window::desk::cases::chain_named(desk, c)).join(t(Key::ListJoin))) };
            let lacking = lacking_line(desk).expect("one has no such venue");
            let painted = w.painted();
            assert!(painted.contains(&said), "{lang:?}: victim: a guild that presses Engage without seeing how many it pays for: {painted:?}");
            assert!(painted.contains(&lacking), "{lang:?}: nor cut short where one network has no such venue: {painted:?}");
        }
    }
    crate::lang::set(crate::lang::Lang::Zh);
}
