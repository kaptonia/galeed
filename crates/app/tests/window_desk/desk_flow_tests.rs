use crate::actions::Refusal;
use crate::lang::{t, Key};
use crate::state::Shell;

fn judge(n: u8) -> (std::sync::MutexGuard<'static, ()>, Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[n; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    (turn, s, me)
}

fn frame(s: &mut Shell) {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let _ = ctx.run_ui(egui::RawInput { time: Some(0.0), ..Default::default() }, |ui| crate::window::desk_shell::overlays(&ui.ctx().clone(), s));
}

#[test]
fn a_network_refusal_is_said_where_it_was_started() {
    let (_t, mut s, _) = judge(31);
    crate::lang::set(crate::lang::Lang::Zh);
    let net = Refusal::named(crate::desk_fault::Name::ChainUnreadable.as_str().to_string());
    assert!(net.fault().is_network(), "网络族");
    s.fail(net.clone());
    frame(&mut s);
    assert_eq!((s.toast.text.as_str(), s.toast.bad), (t(Key::RefusalChainUnreadable), true), "人按的就在发起处说");
    assert_eq!(s.toast.next, crate::window::desk_shell::next_step(&net));
    assert!(s.net_said().is_none(), "人按的不进状态行");
    s.toast = Default::default();
    s.landing_auto = true;
    s.fail(net.clone());
    s.fail(Refusal::named(crate::roster::R_DRAFT_MOVED.to_string()));
    s.landing_auto = false;
    frame(&mut s);
    assert!(s.net_said().is_some_and(|r| r.name() == net.name()), "产品自起的读的网络失败上状态行");
    assert_eq!(s.toast.text, t(Key::RefusalRosterDraftMoved), "产品自起的读别的拒照样说,网络那一条没说成提示");
}

#[test]
fn a_rows_reason_is_said_on_its_second_line() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let row = |item, detail: &str| crate::duty::Row { item, subject: "0x01".into(), due: None, count: 0, source: "chain", detail: detail.into(), amount: None, key: String::new(), case: None, chain: None, quote_apart: false };
    let r = row(crate::duty::Item::Disagreement, crate::publish::R_POOL_NO_REGISTRY);
    assert_eq!(crate::window::desk::alerts::with_reason("某案".into(), &r), format!("某案 · {}", t(Key::RefusalPoolNoRegistry)));
    let wrapped = format!("{}:1:{}", galeed_cli::names::R_SUCCESSION_REFUSED, galeed_cli::names::R_OWED_ANCHORS);
    assert_eq!(crate::window::desk::alerts::with_reason(String::new(), &row(crate::duty::Item::ReportGate, &wrapped)), "尚有 1 条未上链,先上链再换");
    assert_eq!(crate::window::desk::alerts::with_reason("某案".into(), &row(crate::duty::Item::Offer, "seated")), "某案", "状态名不是原因");
    assert_eq!(crate::window::desk::alerts::with_reason("某案".into(), &row(crate::duty::Item::Submission, "0x0000000000000000000000000000000000000001")), "某案");
}

#[test]
fn a_draft_with_unsaved_changes_stays_in_hand() {
    use crate::state::nav::follow_disk;
    let (mut hand, mut kept) = (Some(1), Some(1));
    assert!(!follow_disk(&mut hand, &mut kept, Some(1), |a, b| a == b), "都没变");
    assert!(!follow_disk(&mut hand, &mut kept, Some(2), |a, b| a == b) && hand == Some(2) && kept == Some(2), "手里没改,盘变即收进");
    hand = Some(3);
    assert!(!follow_disk(&mut hand, &mut kept, Some(2), |a, b| a == b) && hand == Some(3), "手里改了,盘没变,留着待存");
    assert!(follow_disk(&mut hand, &mut kept, Some(4), |a, b| a == b) && hand == Some(3) && kept == Some(2), "两边都变:手里的留着,盘上那份不收进");

    let (_t, mut s, _) = judge(32);
    let addr = s.account().expect("账户");
    let on_disk = crate::amanah::Draft { text_md: "盘上第一版".into(), ..Default::default() };
    on_disk.write(&s.data, &addr).expect("写盘");
    s.read_studio();
    assert_eq!(s.draft.as_ref().map(|d| d.text_md.as_str()), Some("盘上第一版"), "手里空着即取盘上那份");
    s.draft.as_mut().unwrap().text_md = "手里改了没存".into();
    let elsewhere = crate::amanah::Draft { text_md: "别处改的".into(), ..Default::default() };
    elsewhere.write(&s.data, &addr).expect("别处写盘");
    for (way, run) in [("值守、存名片、重发判官文件之后", Shell::read_studio as fn(&mut Shell)), ("家里一处写入后整家重读", Shell::reread)] {
        run(&mut s);
        assert_eq!(s.draft.as_ref().map(|d| d.text_md.as_str()), Some("手里改了没存"), "{way}:手里的改动不被换掉");
        assert!(s.covenant_unsaved(), "{way}:页上仍说有未存改动");
    }
    assert!(s.draft_disk_moved, "盘在手里有改时变了,记下");
    s.lock();
    assert_eq!(s.draft.as_ref().map(|d| d.text_md.as_str()), Some("手里改了没存"), "上锁不丢未存的草稿");
}

#[test]
fn a_confirmed_publication_runs_on_until_a_step_fails() {
    use crate::amanah::StepState;
    use crate::window::desk::studio::publish_continues;
    let (_t, mut s, _) = judge(33);
    s.auto_anchor = false;
    s.pipeline.state[0] = StepState::Done;
    assert!(!publish_continues(&mut s), "没确认过的不自己往下走");
    s.publishing = true;
    assert!(publish_continues(&mut s), "确认过的,第一步落定即接第二步,不看自动上链开关");
    s.pipeline.state[1] = StepState::Done;
    s.pipeline.state[2] = StepState::Failed;
    assert!(!publish_continues(&mut s), "哪一步不成即停在那一步");
    assert!(!s.publishing, "停了这一趟即结束,不自己重试");
    s.pipeline.state = [StepState::Done; 4];
    s.publishing = true;
    assert!(!publish_continues(&mut s) && !s.publishing, "四步都成,这一趟结束");
}

#[test]
fn a_publication_pressed_again_runs_on_to_its_end() {
    use crate::amanah::StepState::{Done, Failed, Running};
    use crate::window::desk::studio::{publish_started, publish_turn};
    let (_t, mut s, _) = judge(39);
    s.pipeline.state = [Done, Failed, crate::amanah::StepState::default(), crate::amanah::StepState::default()];
    assert_eq!(publish_turn(&mut s, false), None, "失败之后不按即不动");
    assert_eq!(publish_turn(&mut s, true), Some(1), "再按从失败那一步起");
    publish_started(&mut s, true);
    s.pipeline.state[1] = Running;
    assert_eq!(publish_turn(&mut s, false), None, "那一步在跑,不另起");
    s.pipeline.state[1] = Done;
    assert_eq!(publish_turn(&mut s, false), Some(2), "那一步成了即自己接下一步");
    s.pipeline.state[2] = Done;
    assert_eq!(publish_turn(&mut s, false), Some(3));
    s.pipeline.state[3] = Done;
    assert_eq!(publish_turn(&mut s, false), None);
    assert!(!s.publishing, "四步都成,这一趟结束");
    s.pipeline.state = [Done, Failed, crate::amanah::StepState::default(), crate::amanah::StepState::default()];
    assert_eq!(publish_turn(&mut s, true), Some(1));
    publish_started(&mut s, true);
    s.pipeline.state[1] = Failed;
    assert_eq!(publish_turn(&mut s, false), None, "又失败即停");
    assert!(!s.publishing);
    assert_eq!(publish_turn(&mut s, true), Some(1));
    publish_started(&mut s, false);
    assert!(!s.publishing, "签发没起来,不留一趟空转");
    assert_eq!(publish_turn(&mut s, false), None);
}

#[test]
fn stopping_a_venue_takes_its_quotes_with_it() {
    use crate::amanah::{quote_key, Draft, Item, Quote};
    use crate::window::desk::studio::{drop_venue, venue_quotes};
    let a = Item { chain_id: 1, contract: "0x00000000000000000000000000000000000000aa".into(), code_hash: "0xdd".into(), ..Item::default() };
    let b = Item { chain_id: 1, contract: "0x00000000000000000000000000000000000000bb".into(), code_hash: "0xee".into(), ..Item::default() };
    let tok = "0x00000000000000000000000000000000000000cc";
    let q = |it: &Item, token: Option<&str>| Quote { key: quote_key(it.chain_id, it.key_part(), token), type_string: String::new(), cells: Vec::new() };
    let mut d = Draft { items: vec![a.clone(), b.clone()], quotes: vec![q(&a, Some(tok)), q(&b, None), q(&a, None)], ..Draft::default() };
    assert_eq!(venue_quotes(&d, 0), vec![0, 2], "确认框列出它名下的两份报价");
    drop_venue(&mut d, 0);
    assert_eq!(d.items, vec![b.clone()]);
    assert_eq!(d.quotes, vec![q(&b, None)], "名下报价一并去掉,别处的留着");
}

#[test]
fn the_guild_covenant_is_compared_on_what_would_be_sent() {
    let guild = "0x00000000000000000000000000000000000000a1";
    let mut d = crate::roster::Draft::default();
    d.terms_draft.version = 3;
    d.terms_draft.text_md = "公约正文".into();
    let bytes = d.covenant_bytes(guild, 1, 100).expect("造得出");
    let raw = galeed::json::read_open(&bytes).expect("读得回");
    let current = galeed_roster::Covenant { guild: guild.into(), chain_id: 1, issued: 100, version: 3, text_md: "公约正文".into(), sha256: d.covenant_word(), venues: None, quotes: None, unknown_fields: Vec::new(), raw };
    assert!(d.is_covenant(&current, 1), "要发出的就是链上那份");
    d.terms_draft.items.push(crate::amanah::Item { chain_id: 1, contract: "0x00000000000000000000000000000000000000b2".into(), code_hash: format!("0x{}", "11".repeat(32)), ..Default::default() });
    assert_eq!((d.terms_draft.version, d.covenant_word()), (3, current.sha256.clone()), "版本与正文没动");
    assert!(!d.is_covenant(&current, 1), "场所变了即不是现行那份");
}

#[test]
fn a_clock_cell_takes_days_hours_and_minutes() {
    use crate::window::desk::studio::{clock_parts, clock_secs};
    let p = |a: &str, b: &str, c: &str| [a.to_string(), b.to_string(), c.to_string()];
    assert_eq!(clock_secs(&p("1", "2", "3")), Some(86_400 + 7_200 + 180));
    assert_eq!(clock_secs(&p("", "", "10")), Some(600), "十分钟");
    assert_eq!(clock_secs(&p("", "", "")), Some(0), "空即零(发布闸拒)");
    assert_eq!(clock_secs(&p("0", "0", "0")), Some(0), "三段皆零即零");
    assert_eq!(clock_secs(&p("0", "24", "0")), None, "小时过了 23 不写");
    assert_eq!(clock_secs(&p("0", "0", "60")), None, "分钟过了 59 不写");
    assert_eq!(clock_secs(&p("999", "23", "59")), Some(999 * 86_400 + 23 * 3_600 + 59 * 60), "合成的最大值");
    assert_eq!(clock_secs(&p("1000", "0", "0")), None, "天过了 999 不写");
    assert_eq!(clock_parts(90_061), p("1", "1", "1"));
    assert_eq!(clock_parts(0), p("", "", ""));
}

#[test]
fn a_receipts_reread_waits_for_the_run_it_overtook() {
    use crate::state::outcome::Reread;
    let (_t, mut s, _) = judge(34);
    let key = Reread::Seats.first_read();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    assert!(s.reader.spawn(None, key, false, false, move || {
        let _ = wait.recv();
        Box::new(|_: &mut Shell| {})
    }), "一趟在途的同名读");
    let first = s.reader.in_flight_serial(key).expect("在途");
    s.reread_after_receipt(Reread::Seats);
    assert_eq!(s.rereads_due, vec![(Reread::Seats, first)], "回执之后的重读记下它等的那一趟");
    go.send(()).unwrap();
    let landed = std::time::Instant::now();
    while s.reader.running(key) && landed.elapsed() < std::time::Duration::from_secs(10) {
        s.settle_reads();
    }
    assert!(s.rereads_due.is_empty(), "那一趟落地即再起一趟");
}

#[test]
fn a_seat_not_opened_is_pointed_to_the_home_banner() {
    let (_t, mut s, _) = judge(35);
    crate::lang::set(crate::lang::Lang::Zh);
    s.home_rooted = true;
    assert_eq!(crate::window::wizard_own::finished_words(&s, false), Key::WizFinished, "判官席本就开着");
    s.seat = crate::roles::Role::Guild.as_str();
    let unopened = !s.seat_ready(s.seat);
    if unopened {
        assert_eq!(crate::window::wizard_own::finished_words(&s, false), Key::WizFinishedSeatOnHome);
        assert_eq!(crate::window::wizard_own::finished_words(&s, true), Key::WizOpenSeatSkippedOnHome);
        assert!(t(Key::WizFinishedSeatOnHome).contains("首页横幅"), "指向首页横幅");
    }
}

#[test]
fn an_archive_bundle_is_named_in_one_place() {
    let a = "0xAbC0000000000000000000000000000000000001";
    assert_eq!(crate::archive::bundle_name(a, 1_794_240_000), "archive-0xabc0000000000000000000000000000000000001-1794240000");
    assert_ne!(crate::archive::bundle_name(a, 1), crate::archive::bundle_name(a, 2));
}

#[test]
fn a_resignations_split_says_where_its_figures_come_from() {
    use crate::seat_desk::Split;
    let (_t, s, _) = judge(36);
    crate::lang::set(crate::lang::Lang::Zh);
    let said = crate::window::desk::seats::split_words(&s.tokens_on(0), "0x0000000000000000000000000000000000000000", Split::Lapse { buyer: 500, seller: 501 });
    assert!(said.contains("照 ERAVON 标准从冻结报价算出,实际以合约为准"), "{said}");
    assert!(said.contains("500") && said.contains("501"), "两边的钱数:{said}");
    assert_eq!(crate::window::desk::seats::split_words(&s.tokens_on(0), "0x00", Split::Venue), t(Key::ResignSplitVenue), "别的场所照它自己的规则,不写钱数");
}

#[test]
fn a_cases_parties_are_named_by_role_or_not_at_all() {
    use crate::standards::parties_named;
    let eravon = &crate::amanah::kinds::presets()[0].chains[0].1;
    let p: Vec<String> = (1..=5).map(|i| format!("0x{i:040x}")).collect();
    let roles = parties_named(eravon, &p).expect("标准的案读得出角色");
    assert_eq!(roles.iter().map(|(r, _)| *r).collect::<Vec<_>>(), vec![Key::PartyBuyerKey, Key::PartySellerKey, Key::PartySellerFund, Key::PartyBuyerPayout, Key::PartySellerPayout]);
    assert_eq!(roles[3].1, p[3], "第四位是买家收款址");
    assert_eq!(parties_named(eravon, &p[..2]), None, "两位当事人不猜");
    assert_eq!(parties_named(&format!("0x{}", "ab".repeat(32)), &p), None, "别的码不猜");
}

fn guild_read(judges: &[&str], version: u64, sha: &str) -> galeed_cli::v4::GuildRead {
    galeed_cli::v4::GuildRead { judges: judges.iter().map(|j| j.to_string()).collect(), version, sha256: sha.to_string(), ..Default::default() }
}

#[test]
fn a_guilds_follow_state_is_one_judgment() {
    use crate::guild::{follow_state, FollowState, Membership};
    let me = "0x00000000000000000000000000000000000000a1";
    let mine = Membership { pointer: "galeed:guild:1:0x00000000000000000000000000000000000000b1".into(), my_version: 2, my_sha256: "0x02".into(), entry_id: String::new() };
    let proven = |_: &str| true;
    assert_eq!(follow_state(None, Some(&mine), me, proven), FollowState::Unread(None));
    assert_eq!(follow_state(Some(&Err("roster-unresolved".into())), Some(&mine), me, proven), FollowState::Unread(Some("roster-unresolved".into())));
    assert_eq!(follow_state(Some(&Ok(guild_read(&["0x00000000000000000000000000000000000000c1"], 3, "0x03"))), Some(&mine), me, proven), FollowState::NotListed, "名录已无本席");
    assert_eq!(follow_state(Some(&Ok(guild_read(&[me], 3, "0x03"))), Some(&mine), me, proven), FollowState::Behind);
    assert_eq!(follow_state(Some(&Ok(guild_read(&[me], 2, "0x02"))), Some(&mine), me, proven), FollowState::Current);
    assert_eq!(follow_state(Some(&Ok(guild_read(&[me], 2, "0x02"))), Some(&mine), me, |_| false), FollowState::Minted, "铸了而没证上链不算最新");
    assert_eq!(follow_state(Some(&Ok(guild_read(&[me], 2, "0x02"))), None, me, proven), FollowState::Behind, "还没入会即要跟");
}

#[test]
fn a_rosters_removals_are_read_with_their_reason() {
    let doc = galeed::json::read_open(r#"{"judges":[],"removals":{"0x00000000000000000000000000000000000000d1":{"complaint":"0xabc","reason":"长期不回话"}}}"#.as_bytes()).unwrap();
    assert_eq!(crate::complaints::removals_of(&doc), vec![("0x00000000000000000000000000000000000000d1".to_string(), "0xabc".to_string(), "长期不回话".to_string())]);
    assert!(crate::complaints::removals_of(&galeed::json::read_open(br#"{"judges":[]}"#).unwrap()).is_empty());
}

#[test]
fn a_guild_card_is_looked_up_by_address_or_pointer() {
    let (_t, mut s, _) = judge(37);
    s.reader.inline = true;
    s.read_card_at("不是地址");
    s.settle_reads();
    assert_eq!(s.roster.card_found.as_ref().map(|(a, g)| (a.as_str(), g.clone().err())), Some(("不是地址", Some(crate::publish::SHAPE.to_string()))));
    let pointer = "galeed:guild:1:0x00000000000000000000000000000000000000b1";
    s.read_card_at(pointer);
    s.settle_reads();
    let (asked, got) = s.roster.card_found.clone().expect("读过");
    assert_eq!(asked, pointer, "问的原样留着");
    assert_ne!(got.err(), Some(crate::publish::SHAPE.to_string()), "指针按其地址读,不是形不对");
}

#[test]
fn a_panels_exclusions_are_said_by_reason() {
    use galeed_cli::names as n;
    assert_eq!(crate::window::desk::panel::exclude_words(n::EXCLUDE_SAME_FINAL), Key::PanelExcludeSameFinal);
    assert_eq!(crate::window::desk::panel::exclude_words(n::EXCLUDE_UNANCHORED), Key::PanelExcludeUnanchored);
    let row = |listed: &str, why| galeed_cli::v4::SeatRow { listed: listed.to_string(), final_addr: listed.to_string(), why };
    let seats = galeed_cli::v4::Seats { members: Vec::new(), rows: vec![row("0x00000000000000000000000000000000000000a1", None), row("0x00000000000000000000000000000000000000a2", Some(n::EXCLUDE_UNANCHORED))], excluded: Vec::new(), roots: Vec::new(), missed: false };
    assert_eq!(crate::panel::seat_standings(&seats), vec![("0x00000000000000000000000000000000000000a1".to_string(), crate::roster::Standing::Confirmed), ("0x00000000000000000000000000000000000000a2".to_string(), crate::roster::Standing::Pending)]);
    assert_eq!(crate::panel::seat_reasons(&seats), vec![("0x00000000000000000000000000000000000000a2".to_string(), "0x00000000000000000000000000000000000000a2".to_string(), n::EXCLUDE_UNANCHORED)]);
}

#[test]
fn a_reading_and_a_press_go_over_one_line() {
    let (_t, s, me) = judge(38);
    let read = crate::endpoints::read_line(&s.data, &me, galeed_cli::chain::first().id);
    let press = crate::endpoints::press_line(&s.data, &me, galeed_cli::chain::first().id, "");
    if let Ok(p) = press {
        assert_eq!((read.endpoint.clone(), read.chain_id, read.registry.clone()), (p.endpoint, p.chain_id, p.registry), "读与按同一条线");
    }
    assert_eq!(read.chain_id, galeed_cli::chain::first().id);
}

#[test]
fn a_complaint_file_is_previewed_before_it_is_received() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let f = crate::complaints::file::Filed {
        chain_id: 1,
        instance: "0x00000000000000000000000000000000000000c1".into(),
        case_id: format!("0x{}", "ab".repeat(32)),
        logic: "0x00000000000000000000000000000000000000e1".into(),
        judge: "0x00000000000000000000000000000000000000d1".into(),
        guild: "galeed:guild:1:0x00000000000000000000000000000000000000a1".into(),
        complainant: "0x00000000000000000000000000000000000000f1".into(),
        role: "buyer".into(),
        text: "判官不回话".into(),
        created_at: 0,
        attachments: vec![crate::complaints::file::Attachment { kind: "pass".into(), name: "通行单.pdf".into(), bytes: Vec::new() }],
    };
    let rows = crate::window::desk::complaints::preview_rows(&f);
    assert!(rows.iter().any(|(k, v)| k == t(Key::ComplaintsComplainant) && v.contains(t(Key::RoleBuyer))), "{rows:?}");
    assert!(rows.iter().any(|(k, v)| k == t(Key::ComplaintsAttachPass) && v == "通行单.pdf"), "{rows:?}");
    assert!(rows.iter().any(|(_, v)| v == "判官不回话"));
}

#[test]
fn a_judge_who_skipped_the_ledger_is_told_the_seat_is_not_open_as_the_banner_says() {
    let (_t, mut s, _) = judge(36);
    crate::lang::set(crate::lang::Lang::Zh);
    s.home_rooted = false;
    s.unfetched = false;
    s.pen_elsewhere = None;
    assert!(s.seat_unopened(true), "the banner's judgment: the judge's seat has no ledger");
    assert_eq!(crate::window::wizard_own::finished_words(&s, false), Key::WizFinishedSeatOnHome, "the wizard's last words and the home banner take the one judgment; victim: a judge who skipped making the ledger and read two opposite lines on one screen");
    s.home_rooted = true;
    assert!(!s.seat_unopened(true));
    assert_eq!(crate::window::wizard_own::finished_words(&s, false), Key::WizFinished);
}

#[test]
fn a_record_confirmed_before_is_not_counted_as_waiting_when_a_later_sync_failed() {
    use crate::ledgerx::{Lamp, Row};
    let row = |lamp| Row { seq: 1, kind: galeed::tokens::EntryType::Annotation, summary: String::new(), work: None, facts: Default::default(), id: "0x01".into(), prev: None, author: String::new(), lamp, tx: None, bytes: 0, anchored_at: None };
    let said = |lamps: &[Lamp]| {
        let rows: Vec<Row> = lamps.iter().map(|l| row(*l)).collect();
        let all = crate::watchx::author(Some(&rows), 0, (None, None, None), None, None, None);
        let r = all.into_iter().find(|r| r.item == crate::watchx::Item::Unanchored).expect("the row");
        (r.gap.map(|g| (g.say, g.n)), r.detail)
    };
    assert_eq!(said(&[Lamp::Remembered, Lamp::RememberedStale, Lamp::Anchored, Lamp::Included]).0, None, "victim: a judge whose sync failed once, told that every record waits to be sent while the home page says all are on chain");
    assert_eq!(said(&[Lamp::Remembered, Lamp::Queued]), (Some((crate::watchx::Say::Queue, 1)), "1 / 2".to_string()));
    assert_eq!(said(&[Lamp::Remembered, Lamp::Landed]).0, Some((crate::watchx::Say::Unanchored, 1)));
}

#[test]
fn an_unanchored_record_is_said_with_the_networks_it_waits_on() {
    let (_t, mut s, _) = judge(33);
    s.home_chain = Some(11_155_111);
    let name = |c: u64| crate::own::chain_named(c).expect("a known chain");
    let (one, two) = (format!("0x{}", "01".repeat(32)), format!("0x{}", "02".repeat(32)));
    let mut book = crate::ledger::Read::default();
    book.waits = vec![(one.clone(), 1), (one.clone(), 10)];
    s.ledger = Some(book);
    let on = |id: &str| crate::window::desk::alerts::waits_on(&s, id);
    assert_eq!(on(&one), format!("{}{}{}", name(1), t(Key::ListJoin), name(10)), "victim: a judge on several networks, unable to tell which one a record waits on");
    assert_eq!(on(&two), name(11_155_111), "one not queued waits on the network of the ledger");
    assert_eq!(on(&format!("{one}:more")), on(&one));
}

#[test]
fn a_kit_not_kept_says_what_no_node_serves_and_what_node_to_add() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let short = galeed_anchor::kitcap::CaptureError::Unread { what: "raw-tx", reading: galeed_chain::consensus::SOURCING_UNAVAILABLE.into(), who: vec![("rpc-1".into(), "method is not available".into())] };
    let said = crate::window::desk::refusal_sentence(&Refusal::named(crate::publish::kit_unkept(&short)));
    assert!(said.contains(&crate::lang::fill1(Key::RefusalDetailNeedsMethod, "eth_getRawTransactionByHash")) && said.contains(t(Key::NetSaidRefused)) && !said.contains("method is not available"), "victim: a judge whose kit is not kept, told neither what is missing nor what node to add: {said}");
    let apart = galeed_anchor::kitcap::CaptureError::Unread { what: "receipt", reading: galeed_chain::consensus::SOURCING_DISAGREED.into(), who: Vec::new() };
    assert!(!crate::publish::kit_unkept(&apart).contains(crate::publish::K_NEEDS), "nodes that differ do serve it");
}

#[test]
fn a_verifiers_notices_come_from_one_reading_of_the_inbox_and_check_no_note_again() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[34; 16], "verifier");
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    for i in 1..=6u64 {
        let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{i:064x}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20)).as_bytes()).unwrap();
        let text = |x: String| galeed::json::Value::Str(x);
        let members = vec![
            (galeed_cli::names::D_CASE, case),
            (galeed_cli::names::D_DEADLINE, galeed::json::Value::Int(1_900_000_000 - i)),
            (galeed_cli::names::D_ISSUED, galeed::json::Value::Int(1_700_000_000)),
            (galeed_cli::names::D_JUDGE, text(galeed::hexform::encode(&judge.address()))),
            (galeed_cli::names::D_PROTOCOL, text(format!("0x{}", "22".repeat(32)))),
            (galeed_cli::names::D_SCOPE_MD, text("look".into())),
            (galeed_cli::names::D_VERIFIER, text(me.clone())),
        ];
        let note = galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, &judge, galeed::literals::SEAT_JUDGE, members, true).unwrap();
        crate::inbox::import(&d, &me, &note, None, 1_700_000_100).unwrap();
    }
    let by_queue: Vec<String> = crate::inbox::queue(&d, &me, 1_800_000_000).unwrap().into_iter().map(|r| r.note.hash).collect();
    let from = crate::inbox::WORK.with(std::cell::Cell::get);
    let rows = crate::duty::rows(&s, None, 1_800_000_000);
    let said: Vec<String> = rows.iter().filter(|r| r.item == crate::duty::Item::NoteDeadline).map(|r| r.subject.clone()).collect();
    assert_eq!(said, by_queue, "the same notes in the same order");
    let done = crate::inbox::WORK.with(std::cell::Cell::get) - from;
    assert_eq!(done, 0, "victim: a verifier with three hundred notes whose window stops for seconds at every reminder, checking each of them for a list that shows only deadlines");
}
