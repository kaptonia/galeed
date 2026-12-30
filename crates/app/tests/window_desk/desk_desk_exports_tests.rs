use super::*;
use std::path::{Path, PathBuf};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("gl-t175-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建得了临时目录");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn drawn(s: &mut Shell, paint: impl Fn(&mut egui::Ui, &mut Shell)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut words = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui, s));
        words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    words
}

#[test]
fn every_export_ends_naming_its_file_and_folder_with_its_path_to_copy() {
    let at = PathBuf::from("/a/导出处/dispatch-ab.json");
    let mut toast = crate::window::desk::toasts::Toast::default();
    toast.say_landed("派遣书已导出", &[at.clone()]);
    assert!(toast.text.contains("dispatch-ab.json") && toast.text.contains("导出处"), "{}", toast.text);
    assert_eq!(toast.raw, "/a/导出处/dispatch-ab.json", "全路径在详情");
    assert_eq!(toast.landed.as_deref(), Some(at.as_path()));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut slot = galeed_ui::toast::Toasts::new();
    slot.set_labels("详情", "收起", "关闭");
    let mut seen = false;
    for i in 0..12 {
        let out = ctx.run_ui(egui::RawInput { time: Some(i as f64 * 0.1), ..Default::default() }, |ui| {
            let _ = toast.hand(&mut slot, i as f64 * 0.1);
            let _ = slot.draw(&ui.ctx().clone(), 0.0);
        });
        seen |= crate::window::faces::texts_of(&out).iter().any(|d| d.text == t(Key::LandedCopyPath));
    }
    assert!(seen, "复制路径一键");
    let mut two = crate::window::desk::toasts::Toast::default();
    two.say_landed("通行单已签发", &[PathBuf::from("/d/x-a4.pdf"), PathBuf::from("/d/x-card.pdf")]);
    assert!(two.text.contains("x-a4.pdf") && two.text.contains('1'), "{}", two.text);
    let mut none = crate::window::desk::toasts::Toast::default();
    none.say_landed("已完成", &[]);
    assert_eq!((none.text.as_str(), none.landed.is_none()), ("已完成", true));
}

#[test]
fn exports_of_what_is_not_here_are_refused_by_name() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[3u8; 16], "judge");
    let none = format!("0x{}", "ab".repeat(32));
    assert_eq!(crate::dispatching::export_note(&d, &me, &none, None).err().as_deref(), Some(crate::dispatching::R_NOTE_UNKEPT));
    assert!(crate::inbox::export_withdrawal(&d, &me, &none, None).is_err(), "无此件即拒");
    assert_eq!(crate::dispatching::note_file_name("0xAB"), "dispatch-ab.json", "名只在一处拼");
}

#[test]
fn an_inviter_that_published_nothing_is_a_state_said_on_the_page() {
    use crate::served::{R_INVITER, R_INVITER_UNPUBLISHED};
    assert!(crate::desk_fault::is_state(R_INVITER_UNPUBLISHED));
    assert!(!crate::desk_fault::is_state(R_INVITER));
    assert!(crate::desk_fault::Fault::of(R_INVITER).is_network(), "读不成仍归网络");
    assert!(!crate::desk_fault::Fault::of(R_INVITER_UNPUBLISHED).is_network());
    assert_eq!(R_INVITER_UNPUBLISHED.split(crate::lang::DETAIL_JOIN).next(), Some(R_INVITER), "命令行拒名不变");
    let r = crate::actions::Refusal::named(R_INVITER_UNPUBLISHED.to_string());
    assert_eq!(crate::window::desk::refusal_parts(&r).0, t(Key::RefusalSubscriptionInviterUnpublished));
}

#[test]
fn no_node_table_has_a_step_of_its_own() {
    let f = crate::desk_fault::Fault::of(crate::endpoints::NO_SECTION);
    assert!(f.which().is_some(), "入闭表");
    assert_eq!(f.human(), t(Key::EndpointsNone));
    assert_ne!(f.next(), t(crate::window::desk_shell::NEXT_ANY));
}

#[test]
fn a_read_still_going_is_said_in_the_wait_tone() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[6u8; 16], "verifier");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me);
    assert!(!s.locked(), "开着的库");
    s.fail(crate::actions::Refusal::Busy);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let _ = ctx.run_ui(egui::RawInput { time: Some(0.0), ..Default::default() }, |ui| crate::window::desk_shell::overlays(&ui.ctx().clone(), &mut s));
    assert_eq!(s.toast.tone, Some(galeed_ui::toast::Tone::Alert), "{}", s.toast.text);
}

#[test]
fn a_protocol_table_reads_back_or_is_refused_by_name() {
    let p = crate::protocols::Protocol { name: "封样取证".into(), scene: "仓库现场".into(), text_md: "照单逐项做。".into(), items: vec!["拍封签".into()] };
    let row = crate::protocols::Row { hash: format!("0x{}", "cd".repeat(32)), protocol: p };
    let bytes = crate::protocols::table_bytes(&[(row.clone(), false)]);
    let got = crate::protocols::read_table(&bytes).expect("读回");
    assert_eq!(got, vec![crate::protocols::TableRow { hash: row.hash.clone(), name: "封样取证".into(), scene: "仓库现场".into() }]);
    let foreign = format!("{{\"rows\":[{{\"hash\":\"{}\",\"name\":\"x\",\"note\":\"别家加的\",\"scene\":\"\"}}],\"writer\":\"other\"}}", row.hash);
    assert_eq!(crate::protocols::read_table(foreign.as_bytes()).map(|r| r.len()), Ok(1), "别家多带的成员照读");
    assert_eq!(crate::protocols::read_table(b"{\"rows\":[{\"hash\":\"0x12\"}]}").err().as_deref(), Some(crate::protocols::R_TABLE_SHAPE));
    assert_eq!(crate::protocols::read_table(b"not json").err().as_deref(), Some(crate::protocols::R_TABLE_SHAPE));
}

#[test]
fn a_dispatch_entry_is_named_not_other() {
    let word = crate::window::desk::ledger::kind_word(galeed_papers::literals::DISPATCH).expect("派遣认得");
    assert_ne!(word, t(Key::KindOther));
    assert_eq!(crate::window::desk::ledger::kind_word("someone.else/1"), None);
}

#[test]
fn a_report_is_on_chain_by_the_chain_reading() {
    let mut x = crate::duty::Extra::default();
    assert_eq!(crate::duty::committed_block(&x, "0xaa"), None);
    x.committed_at = vec![("0xAA".to_string(), 42)];
    assert_eq!(crate::duty::committed_block(&x, "0xaa"), Some(42));
}

#[test]
fn a_refusal_moment_is_the_one_picked_or_now() {
    assert_eq!(refusal_moment("", 1000), Some(1000));
    assert_eq!(refusal_moment(" 900 ", 1000), Some(900));
    assert_eq!(refusal_moment(crate::clock::MOMENT_UNREAD, 1000), None);
}

#[test]
fn sealed_contents_are_found_by_what_the_pack_holds() {
    let party = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/party-pack");
    assert_eq!(crate::verdict::sealed_place(&party), Some(party.join(crate::verdict::SEALED_DIR)));
    let s = Scratch::new("packs");
    std::fs::write(s.0.join("photo.jpg.age"), b"x").unwrap();
    assert_eq!(crate::verdict::sealed_place(&s.0), Some(s.0.clone()));
    let plain = s.0.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("manifest.json"), b"{}").unwrap();
    assert_eq!(crate::verdict::sealed_place(&plain), None);
}

#[test]
fn one_way_in_and_no_cards_the_judge_struck() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[5u8; 16], "verifier");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    let home = drawn(&mut s, |ui, s| home(ui, s));
    assert!(!home.iter().any(|w| w == t(Key::DeskHomeProcedures)), "首页无「我的流程」");
    s.slot.clear();
    let _ = drawn(&mut s, |ui, s| tasks(ui, s));
    assert!(!s.slot.iter().any(|a| matches!(a, crate::window::desk::Act::Key { label, .. } if label == t(Key::DeskImport))), "工具行无导入键");
    s.slot.clear();
    let subs_words = drawn(&mut s, |ui, s| subs(ui, s));
    assert!(!s.slot.iter().any(|a| matches!(a, crate::window::desk::Act::Key { label, .. } if label == t(Key::DeskSubsReceive))), "工具行无接收键");
    assert!(subs_words.iter().filter(|w| *w == t(Key::DeskSubsReceive)).count() >= 1, "表单里留一枚");
}

#[test]
fn an_accept_before_the_roster_is_out_leaves_its_line_on_the_page() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[8u8; 16], "verifier");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me);
    s.fail(crate::actions::Refusal::named(crate::served::R_INVITER_UNPUBLISHED.to_string()));
    let words = drawn(&mut s, |ui, s| {
        crate::window::desk_shell::body(ui, s, crate::state::Page::Subs);
        crate::window::desk_shell::overlays(&ui.ctx().clone(), s);
    });
    assert!(words.iter().any(|w| w == t(Key::RefusalSubscriptionInviterUnpublished)), "页头有这一句");
    assert!(!s.toast.bad, "不报红");
    assert!(s.net_said().is_none(), "不上状态行");
}

#[test]
fn an_import_that_does_not_read_is_toasted_by_its_name() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[4u8; 16], "verifier");
    let s0 = Scratch::new("import");
    let bad = s0.0.join("bad-note.json");
    std::fs::write(&bad, b"{\"kind\":\"galeed.note/1\"}").unwrap();
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    let (bytes, audit) = picked_import(&bad.display().to_string(), "").expect("档读得了");
    let e = crate::desk_action::import_dispatch(&mut s, me, bytes, audit, galeed_papers::current::Current::Unresolved).expect_err("不是派遣书");
    assert_eq!(e, crate::inbox::R_NOT_A_NOTE);
    s.fail(crate::actions::Refusal::named(e));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let _ = ctx.run_ui(egui::RawInput { time: Some(0.0), ..Default::default() }, |ui| crate::window::desk_shell::overlays(&ui.ctx().clone(), &mut s));
    assert!(s.toast.bad && s.toast.text == t(Key::RefusalInboxNotADispatch), "{}", s.toast.text);
    assert!(s.net_said().is_none());
}

#[test]
fn only_a_task_given_up_hands_out_a_withdrawal() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x0f, 0x0e, 0x0d, 0x0c, 0x0b, 0x0a, 0x09, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00], "verifier");
    let pkg = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let note = std::fs::read(pkg.join("note-a.json")).unwrap();
    let row = crate::inbox::import(&d, &me, &note, None, 1_790_100_000).expect("收得进");
    assert_eq!(crate::inbox::export_withdrawal(&d, &me, &row.note.hash, None).err().as_deref(), Some(crate::inbox::R_NOT_ABANDONED));
    let key = crate::publish::signing_key(&d, &crate::account::Signer::of(&d, &me)).expect("本席的钥");
    crate::inbox::abandon(&d, &me, &key, &row.note.hash, "回避。", 1_790_200_000).expect("放弃");
    let bundle = galeed::json::read_open(&crate::inbox::withdrawal_bundle(&d, &me, &row.note.hash).unwrap()).unwrap();
    let hex = |k: &str| galeed::hexform::decode(bundle.get(k).and_then(Value::as_str).unwrap()).unwrap();
    assert_eq!(hex(crate::inbox::withdrawal_key::NOTE), note, "束里即收进的那一张");
    let (report, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Report, &hex(crate::inbox::withdrawal_key::REPORT)).expect("辞派报告过 K2");
    assert_eq!(report.get("noteHash").and_then(Value::as_str).map(str::to_ascii_lowercase), Some(row.note.hash.to_ascii_lowercase()));
}

#[test]
fn the_task_pages_scan_is_the_products_own_read() {
    let _turn = crate::desk_port::bench::turn();
    let d = std::env::temp_dir().join(format!("gl-b7-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut s = Shell::new(d.clone());
    let note = crate::inbox::Note { hash: "0x22".into(), bytes: Vec::new(), judge: String::new(), verifier: String::new(), protocol: String::new(), case: Value::Null, issued: 0, deadline: 0, scope_md: String::new(), audit: None, abandoned: false, current: None };
    assert!(scan_due(&s, &note), "六查缺读数即起");
    assert!(!scan_due(&s, &crate::inbox::Note { abandoned: true, ..note.clone() }), "放弃的任务不起");
    assert!(!scan_due(&s, &crate::inbox::Note { audit: Some(Value::Null), ..note.clone() }), "读数在即不起");
    s.desk.scanned.insert(note.hash.clone());
    assert!(!scan_due(&s, &note), "本会话起过的不再起");
    s.desk.scanned.clear();
    assert!(scan_due(&s, &note), "没起成的不记成扫过:记号只在起了之后落");
    s.landing_auto = true;
    scan_landing(Err(crate::roster::refused(crate::publish::CHAIN_UNREAD)))(&mut s);
    assert_eq!(s.unsaid_auto.len(), 1, "照产品自起的读说");
    assert!(s.unsaid.is_empty(), "不进人按键的那一路");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_unread_scan_starts_again_when_the_task_page_comes_back() {
    let _turn = crate::desk_port::bench::turn();
    let d = std::env::temp_dir().join(format!("gl-b8-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut s = Shell::new(d.clone());
    let note = crate::inbox::Note { hash: "0x23".into(), bytes: Vec::new(), judge: String::new(), verifier: String::new(), protocol: String::new(), case: Value::Null, issued: 0, deadline: 0, scope_md: String::new(), audit: None, abandoned: false, current: None };
    s.desk.scanned.insert(note.hash.clone());
    s.landing_auto = true;
    scan_landing_of(note.hash.clone(), Err(crate::roster::refused(crate::publish::CHAIN_UNREAD)))(&mut s);
    leave_failed_scans(&mut s, Some(&note.hash));
    assert!(!scan_due(&s, &note), "页还停在这一任务上:不逐帧重起");
    leave_failed_scans(&mut s, None);
    assert!(scan_due(&s, &note), "离开之后再进即重起");
    assert!(s.desk.scan_failed.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
