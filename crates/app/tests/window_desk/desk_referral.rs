use super::*;

#[test]
fn a_share_typed_reads_by_its_digits() {
    for (typed, want) in [("0.29", Some(29)), ("12.5", Some(1250)), ("100", Some(10_000)), ("0.01", Some(1)), ("15", Some(1500))] {
        assert_eq!(bps_typed(typed), want, "{typed}");
    }
    for typed in ["", "0", "0.001", "100.01", "1e2", "12.", ".5", "-1", "1000", "１"] {
        assert_eq!(bps_typed(typed), None, "{typed:?}");
    }
    assert_eq!(pct(1250), "12.5%");
    assert_eq!(pct(1500), "15%");
    assert_eq!(pct(29), "0.29%");
}

#[test]
fn days_typed_read_whole_and_bounded() {
    assert_eq!(days_typed("90"), Some(90));
    assert_eq!(days_typed("36500"), Some(36_500));
    for typed in ["", "0", "36501", "1.5", "x"] {
        assert_eq!(days_typed(typed), None, "{typed:?}");
    }
}

#[test]
fn an_address_is_said_by_the_one_reading() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let good = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
    assert_eq!(address_says(good), Ok(good.to_ascii_lowercase()));
    assert_eq!(address_says(&good.to_ascii_lowercase()), Err("请粘贴带大小写校验的地址"));
    assert_eq!(address_says("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD"), Err("地址校验未通过,请核对"));
    assert_eq!(address_says("0x12"), Err("地址格式不正确"));
    assert_eq!(address_says("0x0000000000000000000000000000000000000000"), Err("不能使用零地址"));
    assert_eq!(address_says(""), Err(""), "空着不出字");
    assert_eq!(shown(&good.to_ascii_lowercase()), good, "页上照校验和写法显示");
}

fn judge(n: u8) -> (std::sync::MutexGuard<'static, ()>, Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[n; 16], "judge");
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[0];
    s.seat_key = Some(me.clone());
    (turn, s, me)
}

fn painted(s: &mut Shell) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let full = ctx.run_ui(egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 4000.0))), ..Default::default() }, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| show(ui, s));
    });
    let mut out = Vec::new();
    for c in &full.shapes {
        walk(&c.shape, &mut out);
    }
    out
}

#[test]
fn a_tab_says_not_read_until_its_reading_lands() {
    let (_t, mut s, _) = judge(41);
    crate::lang::set(crate::lang::Lang::Zh);
    let first = painted(&mut s);
    assert!(first.iter().any(|x| x == t(Key::SetNotRead)), "读落地之前写未读取:{first:?}");
    assert!(!first.iter().any(|x| x == t(Key::RefNoDecls)), "读落地之前不写暂无");
    s.desk.referral.mine = Some(Ok(Listing::default()));
    s.desk.referral.cases = Some(Ok(Vec::new()));
    let landed = painted(&mut s);
    assert!(landed.iter().any(|x| x == t(Key::RefNoDecls)), "读回来没有才写暂无");
    s.desk.referral.mine = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    let failed = painted(&mut s);
    assert!(!failed.iter().any(|x| x == t(Key::RefNoDecls)), "读败不画成暂无:{failed:?}");
}

#[test]
fn a_form_typed_stays_through_a_lock_the_duty_and_another_page() {
    let (_t, mut s, me) = judge(42);
    let _ = painted(&mut s);
    let typed = Form { broker: "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed".into(), pct: "12.5".into(), payout: "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359".into(), from: "2026-11-14".into(), until: "2027-11-14".into(), days: "90".into(), md: "细则。".into(), tx: String::new() };
    s.desk.referral.form = typed.clone();
    s.desk.referral.dues.pct = "5".into();
    s.lock();
    s.seat_key = Some(me.clone());
    let _ = painted(&mut s);
    assert_eq!(s.desk.referral.form, typed, "上锁再解锁不丢");
    s.duty_landed();
    let _ = painted(&mut s);
    assert_eq!(s.desk.referral.form, typed, "等过一趟值守不丢");
    s.go(crate::state::Page::Home);
    s.go(crate::state::Page::Tools);
    let _ = painted(&mut s);
    assert_eq!(s.desk.referral.form, typed, "换页再回不丢");
    assert_eq!(s.desk.referral.dues.pct, "5", "会费那一张同样");
    s.seat_key = Some("0x00000000000000000000000000000000000000e7".into());
    enter_reads(&mut s);
    assert_eq!(s.desk.referral.form, Form::default(), "换了账户即重来,不把别人的表单带过去");
}

#[test]
fn the_client_card_counts_the_seats_the_reading_landed() {
    let (_t, mut s, _) = judge(43);
    let _ = painted(&mut s);
    let c = "0x00000000000000000000000000000000000000c1";
    assert_eq!(cases_here(&s, c), None, "没读落地即未读");
    s.desk.referral.parties = Some(vec![vec!["0x00000000000000000000000000000000000000aa".into(), c.into()], vec![c.to_ascii_uppercase().replace("0X", "0x")], vec!["0x00000000000000000000000000000000000000bb".into()]]);
    assert_eq!(cases_here(&s, c), Some(2), "任一当事人命中即算");
    assert_eq!(cases_here(&s, "0x00000000000000000000000000000000000000dd"), Some(0));
}

fn framed(s: &mut Shell, w: f32) -> (Vec<String>, Vec<egui::Color32>, bool) {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>, fills: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Rect(r) => fills.push(r.fill),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out, fills)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let full = ctx.run_ui(egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 4000.0))), ..Default::default() }, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| show(ui, s));
    });
    let faults = ctx.data_mut(|d| d.get_temp::<Vec<(String, String, String)>>(egui::Id::new(crate::window::desk::FAULTS))).is_some_and(|v| !v.is_empty());
    let (mut out, mut fills) = (Vec::new(), Vec::new());
    for c in &full.shapes {
        walk(&c.shape, &mut out, &mut fills);
    }
    (out, fills, faults)
}

#[test]
fn every_form_row_says_its_title_at_any_width() {
    let (_t, mut s, _) = judge(44);
    crate::lang::set(crate::lang::Lang::Zh);
    for w in [1200.0, galeed_ui::tokens::MAIN_MIN_W] {
        let (texts, _, _) = framed(&mut s, w);
        for k in [Key::RefBroker, Key::RefShare, Key::RefPayout, Key::RefTerm, Key::RefClientDays, Key::RefIssuer, Key::RefCaseAddr] {
            assert!(texts.iter().any(|x| x == t(k)), "{w} 宽:「{}」不在帧里:{texts:?}", t(k));
        }
    }
}

#[test]
fn the_dues_form_rows_say_their_titles() {
    let (_t, d, me) = crate::desk_port::bench::vault(&[45; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let full = ctx.run_ui(egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(galeed_ui::tokens::MAIN_MIN_W, 4000.0))), ..Default::default() }, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| crate::window::desk::dues::show(ui, &mut s));
    });
    let texts: Vec<String> = full.shapes.iter().filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some(t.galley.text().to_string()) } else { None }).collect();
    for k in [Key::RefPayout, Key::DuesRate, Key::DuesTerm] {
        assert!(texts.iter().any(|x| x == t(k)), "「{}」不在帧里:{texts:?}", t(k));
    }
}

#[test]
fn a_reading_the_tab_started_that_failed_is_not_a_toast() {
    let (_t, mut s, _) = judge(46);
    crate::lang::set(crate::lang::Lang::Zh);
    let got: Result<(), String> = Err(crate::publish::CHAIN_UNREAD.to_string());
    s.landing_auto = true;
    said_if_failed(&mut s, &got);
    s.landing_auto = false;
    assert_eq!((s.unsaid_auto.len(), s.unsaid.len()), (1, 0), "进页自起的读落空进 unsaid_auto");
    said_if_failed(&mut s, &got);
    assert_eq!(s.unsaid.len(), 1, "人按的那一趟照人按的说");
    let _ = framed(&mut s, 1200.0);
    s.desk.referral.mine = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    s.desk.referral.cases = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    s.desk.referral.guilds = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    let (_, _, faults) = framed(&mut s, 1200.0);
    assert!(!faults, "页上不另起红提示");
}

#[test]
fn an_empty_table_says_its_reading_in_three_states() {
    let (_t, mut s, _) = judge(47);
    crate::lang::set(crate::lang::Lang::Zh);
    let failed = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(crate::publish::CHAIN_UNREAD.to_string()));
    assert_eq!(empty_words::<()>(None, Key::RefNoDecls), t(Key::SetNotRead));
    assert_eq!(empty_words::<()>(Some(&Err(crate::publish::CHAIN_UNREAD.to_string())), Key::RefNoDecls), failed);
    assert_eq!(empty_words(Some(&Ok(())), Key::RefNoDecls), t(Key::RefNoDecls));
    let _ = framed(&mut s, 1200.0);
    s.desk.referral.mine = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    s.desk.referral.guilds = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    s.desk.referral.cases = Some(Err(crate::publish::CHAIN_UNREAD.to_string()));
    let (texts, _, _) = framed(&mut s, 1200.0);
    assert!(!texts.iter().any(|x| x == t(Key::RefNoDecls)), "读败不写暂无:{texts:?}");
    assert!(texts.iter().filter(|x| **x == failed).count() >= 2, "两张表都写出读败的拒句:{texts:?}");
    s.desk.referral.mine = Some(Ok(Listing::default()));
    s.desk.referral.guilds = Some(Ok(Vec::new()));
    let (texts, _, _) = framed(&mut s, 1200.0);
    assert!(texts.iter().any(|x| x == t(Key::RefNoDecls)), "读成而空才写暂无:{texts:?}");
}

#[test]
fn the_verification_card_says_the_seat_its_verdict_is() {
    let (_t, s, _) = judge(48);
    crate::lang::set(crate::lang::Lang::Zh);
    let (good, bad) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
    let seat = |verdict: &str, registered: &str| galeed::json::read_open(format!("{{\"case\":\"0x01\",\"seat\":0,\"verdict\":\"{verdict}\",\"payout\":\"{good}\",\"registered\":\"{registered}\",\"declaration\":\"0x{}\",\"client\":\"0x00000000000000000000000000000000000000c1\"}}", "dd".repeat(32)).as_bytes()).unwrap();
    let v = galeed::json::Value::Obj(vec![("seats".to_string(), galeed::json::Value::Arr(vec![seat("registered-as-declared", good), seat("broken", bad)])), ("verdict".to_string(), galeed::json::Value::Str("broken".into()))]);
    let rows = verify_rows(&s, &Ok(v));
    let actual = rows.iter().find(|(k, _)| k == t(Key::RefActualPayout)).map(|(_, v)| v.clone()).unwrap_or_default();
    assert_eq!(actual, short(bad), "实际收款地址取违约那一席:{rows:?}");
    assert!(rows.iter().any(|(_, v)| v.contains("共 2 席") && v.contains("违约 1") && v.contains("已照声明登记 1")), "多席写共几席与各结论几席:{rows:?}");
    assert!(rows.iter().any(|(_, v)| v == t(Key::RefFinal)), "末句随违约那一席");
}

#[test]
fn the_forms_publish_keys_are_guide_keys_never_the_solid_commit() {
    let (_t, mut s, _) = judge(49);
    crate::lang::set(crate::lang::Lang::Zh);
    let solid = galeed_ui::button::face(galeed_ui::button::Role::Commit).fill;
    let (texts, fills, _) = framed(&mut s, 1200.0);
    assert!(texts.iter().any(|x| x == t(Key::RefPublish)), "「发布声明」在帧里");
    assert!(!fills.contains(&solid), "中间人页签(卡未开)没有实心朱砂键");
    drop(_t);
    let (_t, d, me) = crate::desk_port::bench::vault(&[51; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut g = Shell::new(d);
    g.seat = crate::state::SEATS[1];
    g.seat_key = Some(me);
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let full = ctx.run_ui(egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 4000.0))), ..Default::default() }, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| crate::window::desk::dues::show(ui, &mut g));
    });
    fn walk(shape: &egui::Shape, out: &mut Vec<String>, fills: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Rect(r) => fills.push(r.fill),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out, fills)),
            _ => {}
        }
    }
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for c in &full.shapes {
        walk(&c.shape, &mut texts, &mut fills);
    }
    assert!(texts.iter().any(|x| x == t(Key::RefPublish)), "会费分账页签「发布声明」在帧里");
    assert!(!fills.contains(&solid), "会费分账页签(卡未开)没有实心朱砂键");
}

#[test]
fn the_payout_tab_is_one_card_of_three_rows() {
    let (_t, mut s, _) = judge(50);
    crate::lang::set(crate::lang::Lang::Zh);
    s.wallet_tab = 1;
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let full = ctx.run_ui(egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 2000.0))), ..Default::default() }, |ui| crate::window::desk::wallet::show(ui, &mut s));
    let texts: Vec<(String, f32)> = full.shapes.iter().filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some((t.galley.text().to_string(), t.pos.y)) } else { None }).collect();
    let at = |k: Key| texts.iter().find(|(x, _)| x == t(k)).map(|(_, y)| *y).unwrap_or_else(|| panic!("「{}」不在帧里:{texts:?}", t(k)));
    let (a, b, c) = (at(Key::WalletPayoutWallet), at(Key::WalletRemindDaysDash), at(Key::WalletAutoRegister));
    assert!(a < b && b < c, "三行依次:收款钱包、提取提醒、自动登记({a} {b} {c})");
    assert!(c - a < 3.0 * galeed_ui::tokens::ROW_H + galeed_ui::tokens::CARD_GAP, "同一张卡里三行相连");
}

fn placed(full: &egui::FullOutput) -> (Vec<(String, egui::Rect, usize)>, Vec<(egui::Color32, egui::Rect)>) {
    fn walk(shape: &egui::Shape, texts: &mut Vec<(String, egui::Rect, usize)>, fills: &mut Vec<(egui::Color32, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => texts.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.galley.rows.len())),
            egui::Shape::Rect(r) => fills.push((r.fill, r.rect)),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, texts, fills)),
            _ => {}
        }
    }
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for c in &full.shapes {
        walk(&c.shape, &mut texts, &mut fills);
    }
    (texts, fills)
}

fn frame_of(s: &mut Shell, w: f32, dues: bool) -> (Vec<(String, egui::Rect, usize)>, Vec<(egui::Color32, egui::Rect)>) {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut last = None;
    for i in 0..3 {
        last = Some(ctx.run_ui(egui::RawInput { time: Some(10.0 * f64::from(i)), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 4000.0))), ..Default::default() }, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| if dues { crate::window::desk::dues::show(ui, s) } else { show(ui, s) });
        }));
    }
    placed(&last.expect("three frames"))
}

#[test]
fn the_forms_rows_line_up_as_the_preview_draws_them() {
    let (_t, mut s, _) = judge(52);
    crate::lang::set(crate::lang::Lang::Zh);
    let tone = c(C::Tone);
    let face = c(C::KeyFace);
    let check = |texts: &[(String, egui::Rect, usize)], fills: &[(egui::Color32, egui::Rect)], what: &str| {
        let boxes: Vec<egui::Rect> = fills.iter().filter(|(f, r)| *f == tone && (r.height() - galeed_ui::tokens::INPUT_H).abs() < 0.5).map(|(_, r)| *r).collect();
        assert!(boxes.len() >= 2, "{what}:框不足两只 {boxes:?}");
        let right = boxes.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
        for r in &boxes {
            assert!((r.right() - right).abs() < 0.5 || (r.width() - NUM_W).abs() < 0.5, "{what}:框右缘不在一线:{r:?} 对 {right}");
        }
        for u in ["%", "天"] {
            for (_, r, _) in texts.iter().filter(|(x, _, _)| x == u) {
                assert!((r.right() - right).abs() < 1.0, "{what}:单位「{u}」右缘 {} 不在框右缘 {right}", r.right());
            }
        }
        let blocks: Vec<egui::Rect> = fills.iter().filter(|(f, r)| *f == face && (r.size() - BLK).length() < 0.5).map(|(_, r)| *r).collect();
        assert!(blocks.len() == 2, "{what}:两块 {blocks:?}");
        assert!((blocks[0].top() - blocks[1].top()).abs() < 0.5 && (blocks[1].right() - right).abs() < 0.5, "{what}:两块同高同位、止日块靠右缘:{blocks:?}");
        assert!(texts.iter().any(|(x, r, _)| x == t(Key::KitPickOpen) && blocks[1].contains(r.center())), "{what}:未选的止日块只写「选择」,居中在块里");
        for gone in ["期内可添加客户", "自添加客户之日起算", "期内入席的案件适用"] {
            assert!(!texts.iter().any(|(x, _, _)| x == gone), "{what}:「{gone}」不在帧里");
        }
    };
    for w in [1200.0, galeed_ui::tokens::MAIN_MIN_W] {
        let (texts, fills) = frame_of(&mut s, w, false);
        check(&texts, &fills, &format!("判官中间人 {w}"));
    }
    drop(_t);
    let (_t, d, me) = crate::desk_port::bench::vault(&[53; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut g = Shell::new(d);
    g.seat = crate::state::SEATS[1];
    g.seat_key = Some(me);
    for w in [1200.0, galeed_ui::tokens::MAIN_MIN_W] {
        let (texts, fills) = frame_of(&mut g, w, true);
        check(&texts, &fills, &format!("行会会费分账 {w}"));
    }
}

#[test]
fn a_cards_address_stands_on_one_line() {
    let (_t, mut s, _) = judge(54);
    crate::lang::set(crate::lang::Lang::Zh);
    let (broker, payout) = ("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359");
    let _ = frame_of(&mut s, 1200.0, false);
    s.desk.referral.ask = Some(Draft::Declaration(DeclarationAsk { broker: broker.into(), share_bps: Some(1250), payout: payout.into(), from: Some(1_790_000_000), until: Some(1_800_000_000), client_days: Some(90), strict: true, ..DeclarationAsk::default() }));
    let (texts, _) = frame_of(&mut s, 1200.0, false);
    for a in [broker, payout] {
        let hit: Vec<_> = texts.iter().filter(|(x, _, _)| x == a).collect();
        assert!(!hit.is_empty(), "「{a}」在卡上:{:?}", texts.iter().filter(|(x, _, _)| x.contains("0x") || x.contains(t(Key::RefCardPublish))).collect::<Vec<_>>());
        assert!(hit.iter().all(|(_, _, rows)| *rows == 1), "地址一行写全:{hit:?}");
    }
}

#[derive(Default)]
struct Marks {
    texts: Vec<(String, egui::Rect, usize, bool, egui::Color32, f32)>,
    rects: Vec<(egui::Color32, egui::Color32, egui::Rect)>,
    lines: Vec<(f32, f32, f32)>,
}

fn marks(full: &egui::FullOutput) -> Marks {
    fn walk(shape: &egui::Shape, m: &mut Marks) {
        match shape {
            egui::Shape::Text(t) => {
                let sec = t.galley.job.sections.first();
                let ink = sec.map(|s| s.format.color).filter(|c| *c != egui::Color32::PLACEHOLDER).unwrap_or(t.fallback_color);
                let size = sec.map(|s| s.format.font_id.size).unwrap_or_default();
                m.texts.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.galley.rows.len(), t.galley.elided, ink, size));
            }
            egui::Shape::Rect(r) => m.rects.push((r.fill, r.stroke.color, r.rect)),
            egui::Shape::LineSegment { points, .. } if (points[0].y - points[1].y).abs() < 0.01 => m.lines.push((points[0].y, points[0].x.min(points[1].x), points[0].x.max(points[1].x))),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, m)),
            _ => {}
        }
    }
    let mut m = Marks::default();
    for c in &full.shapes {
        walk(&c.shape, &mut m);
    }
    m
}

fn marks_of(s: &mut Shell, w: f32, dues: bool, at: Option<egui::Pos2>) -> Marks {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let run = |time: f64, events: Vec<egui::Event>, s: &mut Shell| {
        ctx.run_ui(egui::RawInput { time: Some(time), events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 4000.0))), ..Default::default() }, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| if dues { crate::window::desk::dues::show(ui, s) } else { show(ui, s) });
        })
    };
    let mut last = run(0.0, vec![], s);
    for i in 1..3 {
        last = run(10.0 * f64::from(i), vec![], s);
    }
    if let Some(p) = at {
        last = run(20.1, vec![egui::Event::PointerMoved(p)], s);
        for k in 0..12 {
            last = run(20.2 + 0.1 * f64::from(k), vec![], s);
        }
    }
    marks(&last)
}

fn boxes_in(m: &Marks) -> Vec<egui::Rect> {
    let mut v: Vec<egui::Rect> = m.rects.iter().filter(|(f, _, r)| (*f == c(C::Tone) || *f == c(C::ToneHover)) && (r.height() - galeed_ui::tokens::INPUT_H).abs() < 0.5).map(|(_, _, r)| *r).collect();
    v.sort_by(|a, b| a.top().total_cmp(&b.top()));
    v
}

fn framed_red(m: &Marks, r: egui::Rect) -> bool {
    m.rects.iter().any(|(_, s, x)| *s == c(C::Bad) && (x.center() - r.center()).length() < 1.0)
}

fn box_of(m: &Marks, title: &str) -> egui::Rect {
    let (_, tr, ..) = m.texts.iter().find(|(x, ..)| x == title).unwrap_or_else(|| panic!("「{title}」在帧里"));
    *boxes_in(m).iter().filter(|r| (r.center().y - tr.center().y).abs() < 20.0).min_by(|a, b| (a.center().y - tr.center().y).abs().total_cmp(&(b.center().y - tr.center().y).abs())).unwrap_or_else(|| panic!("「{title}」那一行的框"))
}

fn reason_by(m: &Marks, r: egui::Rect) -> Option<&(String, egui::Rect, usize, bool, egui::Color32, f32)> {
    m.texts.iter().find(|(x, tr, _, _, ink, _)| !x.is_empty() && *ink == c(C::Bad) && (tr.right() - (r.left() - galeed_ui::own::formrow::REASON_GAP)).abs() < 1.0 && (tr.center().y - r.center().y).abs() < 1.0)
}

#[test]
fn a_form_row_stands_alike_and_says_why_beside_the_box() {
    let (_t, mut s, _) = judge(55);
    crate::lang::set(crate::lang::Lang::Zh);
    let small = galeed_ui::tokens::Type::Small.font().size;
    let rows_of = |m: &Marks, what: &str| {
        let boxes = boxes_in(m);
        let mut even = 0;
        for r in &boxes {
            let band = egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() + 1.0), egui::pos2(r.right(), r.bottom() + 17.0));
            assert!(!m.texts.iter().any(|(x, tr, ..)| !x.is_empty() && band.intersects(*tr)), "{what}:框下不写字 {r:?}");
            let above = m.lines.iter().filter(|(y, a, b)| *y <= r.top() && r.top() - *y < 20.0 && *a < r.left() && *b > r.right() - 1.0).map(|(y, ..)| r.top() - *y).fold(f32::MAX, f32::min);
            let below = m.lines.iter().filter(|(y, a, b)| *y >= r.bottom() && *y - r.bottom() < 20.0 && *a < r.left() && *b > r.right() - 1.0).map(|(y, ..)| *y - r.bottom()).fold(f32::MAX, f32::min);
            if above < f32::MAX && below < f32::MAX {
                assert!((above - below).abs() < 0.5, "{what}:框上下到分割线等距 上 {above} 下 {below} {r:?}");
                even += 1;
            }
        }
        assert!(even >= 3, "{what}:上下都有线的框至少三只({even})");
        for k in [Key::RefBroker, Key::RefShare, Key::RefPayout, Key::RefClientDays] {
            let (_, tr, ..) = m.texts.iter().find(|(x, ..)| x == t(k)).expect("标题在帧里");
            assert!((box_of(m, t(k)).center().y - tr.center().y).abs() < 1.0, "{what}:「{}」与框同一中线", t(k));
        }
        let mut tops: Vec<i32> = boxes.iter().map(|r| r.top().round() as i32).collect();
        tops.sort();
        tops
    };
    let _ = marks_of(&mut s, 1280.0, false, None);
    let plain = marks_of(&mut s, 1280.0, false, None);
    let tops = rows_of(&plain, "平常");
    s.desk.referral.touched = true;
    let empty = marks_of(&mut s, 1280.0, false, None);
    assert_eq!(rows_of(&empty, "空着按键"), tops, "空着按键与平常各框同高同位");
    for gone in ["请填写", "请选择结束日期"] {
        assert!(!empty.texts.iter().any(|(x, ..)| x == gone), "帧里没有「{gone}」");
    }
    for k in [Key::RefBroker, Key::RefShare, Key::RefPayout, Key::RefClientDays] {
        let r = box_of(&empty, t(k));
        assert!(framed_red(&empty, r), "空着按键:「{}」的框画红", t(k));
        assert!(reason_by(&empty, r).is_none(), "空着按键:「{}」只红框不出字", t(k));
    }
    assert!(empty.rects.iter().any(|(_, st, r)| *st == c(C::Bad) && (r.size() - BLK).length() < 0.5), "空着按键:止日块画红");
    assert!(empty.texts.iter().any(|(x, ..)| x == t(Key::RefPaused)), "键左写暂停发布的缘由");
    assert!(s.unsaid.is_empty(), "按键判出的不合格不进吐司");
    s.desk.referral.form.broker = "0x12".into();
    s.desk.referral.form.pct = "abc".into();
    s.desk.referral.form.days = "0".into();
    s.desk.referral.form.payout = "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359".into();
    let wrong = marks_of(&mut s, 1280.0, false, None);
    assert_eq!(rows_of(&wrong, "填错"), tops, "填错与平常各框同高同位");
    for (k, why) in [(Key::RefBroker, Key::RefAddrShape), (Key::RefShare, Key::RefPctBad), (Key::RefClientDays, Key::RefDaysBad)] {
        let r = box_of(&wrong, t(k));
        assert!(framed_red(&wrong, r), "填错:「{}」的框画红", t(k));
        let (x, tr, rows, _, _, size) = reason_by(&wrong, r).unwrap_or_else(|| panic!("填错:「{}」的缘由在框左、右端贴框、同一中线", t(k)));
        assert_eq!((x.as_str(), *rows, *size), (t(why), 1, small), "填错:「{}」的缘由一行红色小字", t(k));
        let (_, title, ..) = wrong.texts.iter().find(|(x, ..)| x == t(k)).expect("标题");
        assert!(tr.left() >= title.right(), "缘由在标签与输入框之间");
    }
    assert!(!framed_red(&wrong, box_of(&wrong, t(Key::RefPayout))), "填对的收款地址不画红");
    assert!(reason_by(&wrong, box_of(&wrong, t(Key::RefPayout))).is_none(), "收款地址的代码事实不在表单行上");
    assert!(wrong.texts.iter().any(|(x, ..)| x == t(Key::RefPaused)), "键左写暂停发布的缘由");
    assert_eq!(wrong.texts.iter().filter(|(x, ..)| x == t(Key::RefAddrShape)).count(), 1, "缘由只在格上说一次,键左不说");
    s.desk.referral.issuer = "0x12".into();
    verify_now(&mut s);
    let verify = marks_of(&mut s, 1280.0, false, None);
    let (ri, rd) = (box_of(&verify, t(Key::RefIssuer)), box_of(&verify, t(Key::RefCaseAddr)));
    assert!(framed_red(&verify, ri) && framed_red(&verify, rd), "核验两格都画红");
    assert_eq!(reason_by(&verify, ri).map(|x| x.0.as_str()), Some(t(Key::RefAddrShape)), "发布方的缘由在格旁");
    assert!(reason_by(&verify, rd).is_none(), "空着的案件地址只红框");
    assert!(s.unsaid.is_empty(), "核验判出的不合格不进吐司");
}

#[test]
fn a_reason_too_long_is_elided_whole_on_hover_and_a_pressed_one_is_no_toast() {
    let (_t, mut s, _) = judge(58);
    crate::lang::set(crate::lang::Lang::Zh);
    let small = galeed_ui::tokens::Type::Small.font().size;
    let _ = marks_of(&mut s, 1280.0, false, None);
    let payout = "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359";
    s.desk.referral.form.payout = payout.into();
    let widths = [1280.0, 1100.0, 960.0, 800.0, galeed_ui::tokens::MAIN_MIN_W];
    let plain: Vec<f32> = widths.iter().map(|w| box_of(&marks_of(&mut s, *w, false, None), t(Key::RefPayout)).width()).collect();
    s.desk.referral.pressed = Some(Draft::Declaration(DeclarationAsk { payout: payout.into(), strict: true, ..DeclarationAsk::default() }));
    let r = crate::actions::Refusal::named(n::R_PAYOUT_SIGNING_KEY.to_string());
    let whole = crate::window::desk::refusal_sentence(&r);
    refused(&mut s, r);
    assert!(s.unsaid.is_empty(), "按键判出的签名钥不进吐司");
    assert_eq!(s.refusal.as_ref().map(|r| r.name()), Some(n::R_PAYOUT_SIGNING_KEY.to_string()), "门读的最近一拒照在");
    let mut cut: Option<(f32, egui::Rect, egui::Rect)> = None;
    for (w, plain_w) in widths.iter().zip(&plain) {
        let m = marks_of(&mut s, *w, false, None);
        let at = box_of(&m, t(Key::RefPayout));
        assert!(framed_red(&m, at), "{w} 宽:收款地址的框画红");
        assert!((at.width() - plain_w).abs() < 0.5, "{w} 宽:不为缘由缩窄输入框 {} 对 {plain_w}", at.width());
        let (x, tr, rows, elided, _, size) = reason_by(&m, at).cloned().unwrap_or_else(|| panic!("{w} 宽:缘由在收款地址框左"));
        assert_eq!((x.as_str(), rows, size), (whole.as_str(), 1, small), "{w} 宽:一行红色小字,字号不变");
        let (_, title, ..) = m.texts.iter().find(|(x, ..)| x == t(Key::RefPayout)).expect("标题");
        assert!(tr.left() >= title.right(), "{w} 宽:缘由不压标签");
        if *w == 1280.0 {
            assert!(!elided, "1280 宽放得下即整句");
        } else if elided && cut.is_none() {
            cut = Some((*w, tr, at));
        }
    }
    let (w, tr, at) = cut.expect("窄处放不下即截断加省略号");
    for (on, what) in [(tr.center(), "红字"), (at.center(), "红框的框")] {
        let hovered = marks_of(&mut s, w, false, Some(on));
        assert!(hovered.texts.iter().any(|(x, _, _, elided, ..)| *x == whole && !elided), "{w} 宽:悬停{what}上见全句");
    }
    s.desk.referral.form.payout = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed".into();
    let m = marks_of(&mut s, 1280.0, false, None);
    let at = box_of(&m, t(Key::RefPayout));
    assert!(!framed_red(&m, at) && reason_by(&m, at).is_none(), "改字即去红框与缘由");
    assert!(s.desk.referral.payout_said.is_none(), "改字后那一句不留");
}

#[test]
fn a_cards_titles_weigh_alike() {
    let (_t, mut s, _) = judge(56);
    crate::lang::set(crate::lang::Lang::Zh);
    let _ = marks_of(&mut s, 1280.0, false, None);
    let v = galeed::json::read_open(b"{\"seats\":[{\"case\":\"0x01\",\"seat\":0,\"verdict\":\"registered-as-declared\",\"payout\":\"0x00000000000000000000000000000000000000a1\",\"registered\":\"0x00000000000000000000000000000000000000a1\"}],\"verdict\":\"registered-as-declared\"}").unwrap();
    s.desk.referral.verified = Some(Ok(v));
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut fonts: Vec<(String, egui::FontId)> = Vec::new();
    for i in 0..3 {
        let full = ctx.run_ui(egui::RawInput { time: Some(10.0 * f64::from(i)), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 4000.0))), ..Default::default() }, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| show(ui, &mut s));
        });
        if i == 2 {
            fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::FontId)>) {
                match shape {
                    egui::Shape::Text(t) => {
                        if let Some(sec) = t.galley.job.sections.first() {
                            out.push((t.galley.text().to_string(), sec.format.font_id.clone()));
                        }
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
                    _ => {}
                }
            }
            for c in &full.shapes {
                walk(&c.shape, &mut fonts);
            }
        }
    }
    let form: Vec<&egui::FontId> = [Key::RefBroker, Key::RefShare, Key::RefPayout, Key::RefTerm, Key::RefClientDays, Key::RefCovenant].iter().filter_map(|k| fonts.iter().find(|(x, _)| x == t(*k)).map(|(_, f)| f)).collect();
    assert!(form.len() >= 5, "新声明各行标题都在帧里");
    assert!(form.iter().all(|f| **f == *form[0]), "新声明一卡之内各行标题同一字重:{form:?}");
    let rows = verify_rows(&s, s.desk.referral.verified.as_ref().unwrap());
    let titles: Vec<String> = [t(Key::RefIssuer).to_string(), t(Key::RefCaseAddr).to_string()].into_iter().chain(rows.iter().map(|(k, _)| k.clone())).filter(|k| !k.is_empty()).collect();
    let faces: Vec<&egui::FontId> = titles.iter().filter_map(|k| fonts.iter().rev().find(|(x, _)| x == k).map(|(_, f)| f)).collect();
    assert!(faces.len() >= 3, "核验各行标题都在帧里:{titles:?}");
    assert!(faces.iter().all(|f| **f == *faces[0]) && *faces[0] == *form[0], "核验一卡之内各行标题同一字重,与新声明同:{faces:?}");
}

#[test]
fn a_table_keeps_inside_its_card_and_fills_it() {
    let (_t, mut s, _) = judge(57);
    crate::lang::set(crate::lang::Lang::Zh);
    let surface = c(C::Surface);
    let pad = galeed_ui::tokens::LIST_PAD_X;
    let _ = marks_of(&mut s, 1280.0, false, None);
    let decl = |id: &str, clients: Vec<ClientRow>| Decl { id: id.into(), broker: "0x8888888888888888888888888888888888888888".into(), bps: 1500, payout: "0x8080808080808080808080808080808080808080".into(), from: 1_790_000_000, until: 1_820_000_000, days: 90, status: "live".into(), live: 1, block: 9, line: vec![id.into()], clients, ..Decl::default() };
    let card_of = |m: &Marks, head: Key| -> (egui::Rect, f32, f32, f32, f32) {
        let (_, h, ..) = m.texts.iter().find(|(x, ..)| x == t(head)).unwrap_or_else(|| panic!("表头「{}」", t(head)));
        let card = m.rects.iter().filter(|(f, _, r)| *f == surface && r.contains(h.center())).map(|(_, _, r)| *r).min_by(|a, b| a.area().total_cmp(&b.area())).expect("那张表的卡");
        let lines: Vec<&(f32, f32, f32)> = m.lines.iter().filter(|(y, a, b)| card.y_range().contains(*y) && *a >= card.left() - 50.0 && *b <= card.right() + 50.0 && *b - *a > card.width() / 2.0).collect();
        assert!(!lines.is_empty(), "表有分隔线");
        let (l, r) = (lines.iter().map(|x| x.1).fold(f32::MAX, f32::min), lines.iter().map(|x| x.2).fold(f32::MIN, f32::max));
        let inside: Vec<egui::Rect> = m.texts.iter().filter(|(x, tr, ..)| !x.is_empty() && card.contains(tr.center()) && tr.top() > h.top() - 1.0).map(|(_, tr, ..)| *tr).collect();
        let (tl, tr) = (inside.iter().map(|x| x.left()).fold(f32::MAX, f32::min), inside.iter().map(|x| x.right()).fold(f32::MIN, f32::max));
        (card, l, r, tl, tr)
    };
    s.desk.referral.guilds = Some(Ok(vec![("galeed:guild:1:0x61c1a30d47433e58033cc812e520c0ffd9007198".into(), Listing { decls: vec![decl("0x01", vec![]), decl("0x02", vec![])], dues: vec![], now: 1_795_000_000 })]));
    let m = marks_of(&mut s, 1280.0, false, None);
    let (card, l, r, _, tr) = card_of(&m, Key::IdSeatGrantee);
    assert!(r <= card.right() - pad + 0.5 && tr <= card.right() - pad, "表不出卡右缘:线到 {r}、字到 {tr},卡 {card:?}");
    assert!(((l - card.left()) - (card.right() - r)).abs() < 1.0, "表左右边距相等:左 {} 右 {}", l - card.left(), card.right() - r);
    let client = ClientRow { id: "0x0c".into(), addr: "0x70997970c51812dc3a010c7d01b50e0d17dc79c8".into(), until: 1_800_000_000, status: "live".into(), ..ClientRow::default() };
    s.desk.referral.mine = Some(Ok(Listing { decls: vec![decl("0x03", vec![client])], dues: vec![], now: 1_795_000_000 }));
    s.go(crate::state::Page::Tools);
    s.push(crate::desk_nav::Frame::Referral("0x03".into()));
    let m = marks_of(&mut s, 1280.0, false, None);
    let (card, l, r, tl, tr) = card_of(&m, Key::RefColAdded);
    assert!((l - card.left() - pad).abs() < 1.0 && (card.right() - r - pad).abs() < 1.0, "客户表宽等于卡的内宽:左 {} 右 {}", l - card.left(), card.right() - r);
    assert!(((tl - l) - (r - tr)).abs() < 2.0, "客户表的字左右同进:左 {} 右 {}", tl - l, r - tr);
}

#[test]
fn a_status_day_is_written_in_the_zone_the_page_is_given() {
    let secs = 1_700_000_000u64;
    for zone in [crate::clock::Zone::Utc, crate::clock::Zone::System] {
        let (_, word) = status_words(&format!("from:{secs}"), secs, zone);
        assert!(word.contains(&crate::clock::day_text(zone, secs)), "{word}");
    }
    for src in [include_str!("../../src/window/desk_referral.rs"), include_str!("../../src/window/desk_dues.rs")] {
        assert!(!src.contains(concat!("Zone::", "Utc")), "页档里写死了时区");
    }
}

#[test]
fn a_registry_not_deployed_is_said_in_each_table_with_no_node_asked() {
    let undeployed = galeed_chain::logs::UNDEPLOYED.to_string();
    let node = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    node.set_nonblocking(true).unwrap();
    let port = node.local_addr().unwrap().port();
    let (chain, registry) = (9_900_048, "0x00000000000000000000000000000000000a0a48");
    galeed_chain::nodes::build_lacks(chain, registry);
    for seat in [crate::state::SEATS[0], crate::state::SEATS[1]] {
        let (_t, mut s, _) = judge(59);
        crate::lang::set(crate::lang::Lang::Zh);
        let said = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(undeployed.clone()));
        s.seat = seat;
        s.line_over = Some(crate::endpoints::Wire::of_nodes(chain, &[&format!("http://127.0.0.1:{port}/")]).with_registry(registry));
        enter_reads(&mut s);
        read_verify(&mut s, "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed".into(), "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359".into());
        for _ in 0..2000 {
            s.settle_reads();
            if s.desk.referral.mine.is_some() && s.desk.referral.cases.is_some() && s.desk.referral.verified.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let err = |r: Option<Result<(), String>>| r.and_then(Result::err);
        assert_eq!(err(s.desk.referral.mine.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(String::clone))), Some(undeployed.clone()), "{seat} 声明与会费表");
        assert_eq!(err(s.desk.referral.cases.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(String::clone))), Some(undeployed.clone()), "{seat} 案件表");
        assert_eq!(err(s.desk.referral.verified.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(String::clone))), Some(undeployed.clone()), "{seat} 核验卡");
        let heard = |v: &[crate::actions::Refusal]| v.iter().filter(|r| r.name() == undeployed).count();
        assert_eq!((heard(&s.unsaid), heard(&s.unsaid_auto)), (0, 0), "{seat} 自起的读不另起提示");
        let (texts, _, _) = framed(&mut s, 1200.0);
        assert!(texts.iter().filter(|x| **x == said).count() >= 2, "{seat} 表里写未部署那一句:{texts:?}");
        assert!(!texts.iter().any(|x| x.contains(crate::lang::t(Key::RefusalChainUnreadable))), "{seat} 不说读不到链");
    }
    assert!(matches!(node.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock), "对节点一问不问");
}

#[test]
fn a_verifications_fees_go_through_the_token_table_and_an_unlisted_token_says_its_unit() {
    let mut s = Shell::new(std::env::temp_dir().join(format!("gd-r2221-verify-{}", std::process::id())));
    let token = "0x00000000000000000000000000000000000000c7";
    let seat = |tok: &str| Value::Obj(vec![
        (n::K_VERDICT.into(), Value::Str("registered-as-declared".into())),
        (n::K_KIND.into(), Value::Str("referral".into())),
        (rf::m::DECLARATION.into(), Value::Str("0xd1".into())),
        (rf::m::CLIENT.into(), Value::Str("0x00000000000000000000000000000000000000e1".into())),
        (rf::m::PAYOUT.into(), Value::Str("0x00000000000000000000000000000000000000f1".into())),
        (n::K_TOKEN.into(), Value::Str(tok.into())),
        (n::K_CREDITED.into(), Value::Str("2500000".into())),
        (n::K_BROKER_DUE.into(), Value::Str("250000".into())),
    ]);
    let answer = |tok: &str| Ok(Value::Obj(vec![(n::K_VERDICT.into(), Value::Str("registered-as-declared".into())), (n::K_SEATS.into(), Value::Arr(vec![seat(tok)]))]));
    let fees = |s: &Shell, tok: &str| verify_rows(s, &answer(tok)).into_iter().find(|(k, _)| k == t(Key::RefColFees)).map(|(_, v)| v).unwrap_or_default();
    let unlisted = fees(&s, token);
    assert!(unlisted.contains(t(Key::MoneyRawUnit)), "{unlisted}");
    s.global = Some(galeed_store::global::Global { tokens: Some(vec![galeed_store::global::TokenRow { chain: s.first_chain(), address: token.into(), label: "USDT".into(), decimals: Some(6), decimals_source: "manual".into(), single_source: false }]), ..Default::default() });
    s.forget_tokens();
    let listed = fees(&s, token);
    assert!(listed.contains("2.5") && listed.contains("USDT") && !listed.contains(t(Key::MoneyRawUnit)), "{listed}");
}

#[test]
fn the_coverage_table_goes_with_the_seats_and_declarations_it_was_read_over() {
    let mut s = Shell::new(std::env::temp_dir().join(format!("gd-r2221-cover-{}", std::process::id())));
    s.desk.referral.cases = Some(Ok(Vec::new()));
    crate::window::desk::cases::clear_chain(&mut s);
    assert!(s.desk.referral.cases.is_none(), "the seats read again: the coverage is read again with them");
}

#[test]
fn the_old_payout_goes_out_from_no_page_while_its_keys_say_why() {
    let (_t, mut s, me) = judge(52);
    crate::lang::set(crate::lang::Lang::Zh);
    let words = painted(&mut s);
    assert!(words.iter().any(|w| w == t(Key::RefPaused)) && words.iter().any(|w| w == t(Key::RefPublish)), "the key stays, greyed, with its reason: {words:?}");
    let wire = s.line_first();
    let asks = || [
        crate::work::Signing::ReferralDeclare { wire: wire.clone(), ask: Box::default() },
        crate::work::Signing::ReferralPublish { wire: wire.clone(), ask: Box::default() },
        crate::work::Signing::ReferralClient { wire: wire.clone(), ask: Default::default() },
        crate::work::Signing::ReferralClientPublish { wire: wire.clone(), ask: Default::default() },
        crate::work::Signing::DuesPublish { wire: wire.clone(), ask: Box::default() },
    ];
    for what in asks() {
        let name = what.name();
        let got = crate::desk_action::apply(&mut s, None, crate::desk_action::Action::Sign { what, key: None, batched: false });
        assert!(matches!(&got, crate::desk_action::Applied::Refused(r) if r.name() == rr::R_PAUSED), "victim: a broker whose share rests on a declaration the next version does not read and nobody can withdraw ({name})");
    }
    assert!(!s.worker.busy());
    let _ = me;
}
