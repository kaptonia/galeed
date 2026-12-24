use super::*;
use crate::window::desk_frames::walk::Walk;
use galeed::json::Value;
use galeed_roster as ro;

fn five(g: &str) -> ro::Logs {
    let doc = |n: usize| {
        let judges: Vec<Value> = (0..n).map(|k| Value::Str(format!("0x{:040x}", 0x7e00 + k))).collect();
        let v = Value::Obj(vec![
            ("chainId".into(), Value::Int(galeed_cli::chain::first().id)),
            ("expires".into(), Value::Int(1_900_000_000)),
            ("guild".into(), Value::Str(g.into())),
            ("issued".into(), Value::Int(1_790_000_000 + n as u64)),
            ("judges".into(), Value::Arr(judges)),
            ("kind".into(), Value::Str("galeed.roster/1".into())),
        ]);
        galeed::json::canonical(&v).unwrap()
    };
    ro::Logs { publications: (1..=5).map(|n| ro::Publication::of(g, 10 * n as u64, 0, &doc(n))).collect(), ..ro::Logs::default() }
}

#[test]
fn the_roster_history_reads_lists_and_opens() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x36u8; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    if w.p.shell().desk.roster.draft.is_none() {
        w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    }
    w.idle(3);
    w.press(t(Key::RosterSectionHistory), 0);
    let asked = w.p.shell().desk.reading_now(crate::state::READ_ROSTER) || w.p.shell().desk.roster.read_says.is_some() || w.p.shell().desk.roster.logs.is_some();
    assert!(asked, "进页签即自己读一回历史");
    let g = w.p.shell().desk.guild_chain().or_else(|| w.p.shell().desk.account()).expect("本会地址");
    let logs = five(&g);
    let lay = |w: &mut Walk| {
        let s = &mut w.p.shell().desk;
        s.roster.verify = Some(roster::verify(&logs, s.wire.chain_id, &g));
        s.roster.logs = Some(logs.clone());
        s.roster.read_says = None;
    };
    lay(&mut w);
    w.idle(3);
    let v = |n: usize| fill1(Key::GuildVersion, &n.to_string());
    assert!(w.shows(&v(5)) && w.shows(&v(3)) && !w.shows(&v(2)), "先出三条:{:?}", w.painted());
    w.press(t(Key::MoreLoad), 0);
    assert!(w.shows(&v(2)) && w.shows(&v(1)), "加载更多");
    w.press(&v(2), 0);
    assert!(matches!(w.p.shell().desk.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::RosterVersion(_))), "行点进那一版");
    assert!(w.shows(t(Key::RosterVersionDiff)), "与上一版相比");
    w.p.shell().desk.back();
    w.idle(3);
    assert!(w.shows(&v(1)), "进内页再回来,加载出的仍在");
    w.press(t(Key::GuildRoster), 0);
    w.press(t(Key::RosterSectionHistory), 0);
    lay(&mut w);
    w.idle(3);
    assert!(!w.shows(&v(2)), "换页签再回来回到三条");
    w.press(t(Key::MoreLoad), 0);
    assert!(w.shows(&v(2)));
    w.go(crate::state::Page::Home);
    w.go(crate::state::Page::Guild);
    lay(&mut w);
    w.idle(3);
    assert!(!w.shows(&v(2)), "从侧栏换到别页再回来回到三条");
    w.press(&v(5), 0);
    assert!(w.shows(t(Key::RosterVerify)), "现行那一版有「读者现在读到的」");
    w.press(t(Key::RosterAdopt), 0);
    assert!(w.p.shell().desk.roster.adopt_asked && w.shows(t(Key::RosterAdoptGo)), "确认卡开了:{:?}", w.painted());
    let n = w.all(t(Key::RosterAdoptGo)).len();
    w.press(t(Key::RosterAdoptGo), n - 1);
    let said = (w.p.shell().desk.roster.adopt_asked, w.p.shell().desk.unsaid.clone(), w.p.shell().desk.roster.draft.as_ref().map(|d| d.judges.len()));
    assert_eq!(said.0, false, "按了覆盖,卡关上:{said:?}");
    let me = w.p.shell().desk.account().expect("本席");
    crate::kept::forget();
    let disk = roster::Draft::read(&d, &me).expect("草稿读得");
    assert_eq!(disk.judges.len(), 5, "覆盖即落盘,名单是现行那一版:{said:?}");
    w.land("roster-history-steps.txt", &w.log.join("\n"));
}

#[test]
fn a_guild_on_a_new_key_opens_its_predecessors_version_and_takes_it_into_the_draft() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x3bu8; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    if w.p.shell().desk.roster.draft.is_none() {
        w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    }
    w.idle(3);
    w.press(t(Key::RosterSectionHistory), 0);
    let g = w.p.shell().desk.guild_chain().or_else(|| w.p.shell().desk.account()).expect("本会地址");
    let chain = w.p.shell().desk.wire.chain_id;
    let mut logs = roster::tests::moved_record(chain);
    logs.declarations[0].to = g.clone();
    logs.accessions[0].emitter = g.clone();
    w.p.shell().desk.roster.logs = Some(logs);
    w.p.shell().desk.roster.read_says = None;
    w.idle(3);
    let v = |n: usize| fill1(Key::GuildVersion, &n.to_string());
    assert!(w.shows(&fill1(Key::RosterHistoryVersions, "2")) && w.shows(&v(1)) && w.shows(&v(2)), "victim: a guild that moved to a new machine and reads no version: {:?}", w.painted());
    w.press(&v(2), 0);
    assert!(w.shows(t(Key::RosterVersionDiff)), "两版相比:{:?}", w.painted());
    w.press(t(Key::RosterAdopt), 0);
    assert!(w.shows(t(Key::RosterAdoptCovenant)), "确认卡说约法也取:{:?}", w.painted());
    let n = w.all(t(Key::RosterAdoptGo)).len();
    w.press(t(Key::RosterAdoptGo), n - 1);
    let me = w.p.shell().desk.account().expect("本席");
    crate::kept::forget();
    let disk = roster::Draft::read(&d, &me).expect("草稿读得");
    assert_eq!((disk.judges.len(), disk.terms_draft.version), (3, 2), "前任钥的现行名单与约法进了草稿");
}

#[test]
fn the_guild_page_saves_where_it_is_typed() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x37u8; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    assert_eq!(SECTIONS, [Key::GuildRoster, Key::RosterSectionHistory, Key::RosterSectionEngage, Key::RosterSectionStatus, Key::StudioPublishGo]);
    let mut w = Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Guild);
    if w.p.shell().desk.roster.draft.is_none() {
        w.p.shell().desk.roster.draft = Some(roster::Draft::default());
    }
    w.idle(3);
    assert!(!w.shows(t(Key::StudioSave)), "顶栏没有「保存草稿」");
    let me = w.p.shell().desk.account().expect("本席");
    let disk = |w: &mut Walk| {
        let _ = w;
        crate::kept::forget();
        roster::Draft::read(&d, &me).expect("草稿读得")
    };
    w.press(t(Key::RosterAdd), 0);
    w.p.shell().desk.roster.adding = format!("0x{}", "5b".repeat(20));
    w.idle(2);
    let n = w.all(t(Key::ReadNetAdd)).len();
    w.press(t(Key::ReadNetAdd), n - 1);
    assert_eq!(disk(&mut w).judges.len(), 1, "加一位判官即落盘");
    w.type_on_row(t(Key::RosterBenchAllProtocols), "sha256:abc");
    w.press_on_row(t(Key::ReadNetSave), t(Key::RosterBenchAllProtocols));
    assert_eq!(disk(&mut w).protocols, "sha256:abc", "卡下「保存」存下打的字");
    let tab = w.painted().into_iter().find(|x| x.starts_with(t(Key::StudioPublishGo))).expect("发布页签");
    w.press(&tab, 0);
    assert!(w.p.shell().desk.roster.built.is_some() && w.shows(t(Key::RosterBuild)), "发布前检查进页即有");
    w.land("guild-page-steps.txt", &w.log.join("\n"));
}

#[test]
fn a_version_whose_transaction_is_not_known_still_says_when_it_was_issued() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x37u8; 16], "guild");
    let s = Shell::new(d);
    let at = 1_790_000_000u64;
    let face = |tx: Value| Value::Obj(vec![(ro::key::ISSUED.into(), Value::Int(at)), (galeed_cli::names::K_TOKEN.into(), Value::Null), (galeed_cli::names::K_TX_HASH.into(), tx)]);
    assert_eq!(issued_of(&s, &face(Value::Null)), s.time_text(at), "victim: a guild whose roster in force reads issued —");
    assert_eq!(issued_of(&s, &Value::Obj(Vec::new())), "—");
}
