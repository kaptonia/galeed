use super::*;

fn view() -> amanah::ViewDecl {
    amanah::kinds::all()[0].views[0].clone()
}

#[test]
fn a_preset_is_added_whole_and_once() {
    let p = &amanah::kinds::presets()[0];
    let (hash, first) = p.on(galeed_cli::chain::first().id).expect("ERAVON 在本构建的链上");
    let chain = galeed_cli::chain::first().id;
    let mut d = Draft::default();
    assert!(add_preset_to(&mut d, chain, p));
    assert_eq!(d.items.len(), 1);
    let it = &d.items[0];
    assert!(it.standard && it.chain_id == galeed_cli::chain::first().id && it.code_hash == hash && it.from_block == first);
    assert_eq!(it.views, amanah::kinds::all().into_iter().find(|k| k.name == p.kind).unwrap().views, "读法照范本");
    assert_eq!(d.quotes.len(), 1);
    assert_eq!(d.quotes[0].key, amanah::quote_key(galeed_cli::chain::first().id, hash, None));
    assert_eq!(d.quotes[0].type_string, p.quote_type, "收费页即有它的空报价");
    assert!(preset_in(&d, chain, hash), "进页即「已添加」");
    assert!(!add_preset_to(&mut d, chain, p), "再按不重复");
    assert_eq!((d.items.len(), d.quotes.len()), (1, 1));
}

#[test]
fn a_saved_venue_writes_back_what_its_page_shows() {
    let a1 = format!("0x{}", "11".repeat(20));
    let a2 = format!("0x{}", "22".repeat(20));
    let it = amanah::Item { chain_id: 1, contract: a1.clone(), code_hash: format!("0x{}", "aa".repeat(32)), views: vec![view()], submitters: vec![format!("0x{}", "33".repeat(20))], ..amanah::Item::default() };
    let other = amanah::Item { chain_id: 1, contract: a2.clone(), code_hash: format!("0x{}", "bb".repeat(32)), ..amanah::Item::default() };
    let mut d = Draft { items: vec![it.clone(), other.clone()], quotes: vec![amanah::Quote::blank(&amanah::quote_key(1, &a1, None), "(address token)")], ..Draft::default() };
    let key = venue_key(&it);
    let mut e = VenueEdit { key: key.clone(), item: amanah::Item { code_hash: format!("0x{}", "cc".repeat(32)), views: Vec::new(), submitters: Vec::new(), ..it.clone() }, quote_type: None };
    assert_eq!(save_edit(&mut d, 0, &key, &mut e), Ok(None));
    assert_eq!(d.items[0].code_hash, format!("0x{}", "cc".repeat(32)));
    assert_eq!((d.items[0].views.clone(), d.items[0].submitters.clone()), (it.views.clone(), it.submitters.clone()), "页上不显示的两样原样留着");
    assert_eq!(d.quotes.len(), 1, "同一场所,报价留着");
    let before = d.clone();
    let mut e = VenueEdit { key: key.clone(), item: amanah::Item { contract: a2.clone(), ..d.items[0].clone() }, quote_type: None };
    assert_eq!(save_edit(&mut d, 0, &key, &mut e), Err(amanah::R_VENUE_EXISTS));
    assert_eq!(d, before);
    let a3 = format!("0x{}", "44".repeat(20));
    let mut e = VenueEdit { key: key.clone(), item: amanah::Item { contract: a3.clone(), ..d.items[0].clone() }, quote_type: Some("(address token,uint256 feeFixed)".into()) };
    let moved = save_edit(&mut d, 0, &key, &mut e).expect("存得");
    assert_eq!(moved, Some(venue_key(&d.items[0])));
    assert_eq!(d.quotes.iter().map(|q| q.key.clone()).collect::<Vec<_>>(), vec![amanah::quote_key(1, &a3, None)]);
    assert_eq!(d.items[0].submitters, it.submitters);
}

#[test]
fn leaving_a_venue_page_unsaved_leaves_the_draft() {
    let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
    let ctx = egui::Context::default();
    let mut p = crate::window::desk_frames::Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let mut t = 0.0;
    let _ = p.seat(crate::roles::Role::Judge, t);
    let frame = |p: &mut crate::window::desk_frames::Painter, t: &mut f64| {
        *t += 0.02;
        let raw = egui::RawInput { time: Some(*t), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::window::desk::dims::WINDOW_SIZE)), ..Default::default() };
        let _ = p.frame(&ctx, raw);
    };
    p.shell().desk.go(crate::state::Page::Studio);
    p.stand();
    for _ in 0..3 {
        frame(&mut p, &mut t);
    }
    let it = amanah::Item { chain_id: galeed_cli::chain::first().id, contract: format!("0x{}", "11".repeat(20)), code_hash: format!("0x{}", "aa".repeat(32)), ..amanah::Item::default() };
    let mut draft = p.shell().desk.draft.clone().unwrap_or_default();
    draft.items = vec![it.clone()];
    p.shell().desk.draft = Some(draft);
    p.shell().desk.push(crate::desk_nav::Frame::Venue(venue_key(&it)));
    for _ in 0..3 {
        frame(&mut p, &mut t);
    }
    let held = p.shell().desk.venue_edit.clone().expect("内页手里有一份");
    assert_eq!(held.item, it);
    p.shell().desk.venue_edit.as_mut().unwrap().item.code_hash = format!("0x{}", "cc".repeat(32));
    p.shell().desk.back();
    for _ in 0..3 {
        frame(&mut p, &mut t);
    }
    assert!(p.shell().desk.venue_edit.is_none(), "离开内页,手里那一份弃了");
    assert_eq!(p.shell().desk.draft.as_ref().map(|d| d.items.clone()), Some(vec![it]), "没按保存,草稿不变");
}

use crate::window::desk_frames::walk;

fn walked_custom() -> (String, String) {
    (format!("0x{}", "5a".repeat(20)), format!("0x{}", "c3".repeat(32)))
}

fn walk_the_venues(w: &mut walk::Walk, seat: &str, read_draft: &dyn Fn(&mut walk::Walk) -> Draft, unsaved: &dyn Fn(&mut walk::Walk) -> bool) {
    let read = |w: &mut walk::Walk| read_draft(w).items;
    crate::lang::set(crate::lang::Lang::Zh);
    let preset = &amanah::kinds::presets()[0];
    let (hash, _) = preset.on(galeed_cli::chain::first().id).expect("预置在本构建的链上");
    w.press(t(Key::PrecedentVenue), 0);
    assert!(w.shows(t(Key::StudioVenuesTitle)) && w.shows(preset.name()), "{seat}:场所页签三节:{:?}", w.painted());
    w.press_on_row(t(Key::ReadNetAdd), preset.name());
    let got = read(w);
    if got.is_empty() {
        let words: Vec<String> = w.painted().into_iter().filter(|x| x.contains("草稿") || x.contains("添加")).collect();
        let d = &w.p.shell().desk;
        panic!("{seat}:预置没落盘;草稿在手 {} 份,行会草稿 {},提示 {:?},落空 {:?}", d.draft.as_ref().map_or(0, |x| x.items.len()), d.roster.draft.as_ref().map_or(0, |x| x.terms_draft.items.len()), words, d.unsaid);
    }
    assert!(got.iter().any(|it| it.standard && it.code_hash.eq_ignore_ascii_case(hash)), "{seat}:预置进了盘上草稿:{got:?}");
    assert!(w.shows(t(Key::StudioPresetAdded)), "{seat}:预置行改写「已添加」");
    w.log.push(format!("盘上草稿 {} 处场所(预置已添)", got.len()));
    let right = w.all(t(Key::StudioPresetAdded)).first().map(|r| r.max.x).expect("已添加一行");
    let y = w.all(t(Key::StudioCustomAdd)).first().expect("自定义开关行").center().y;
    w.click_at(egui::pos2(right - 14.0, y), "添加自定义场所 开关");
    assert!(w.p.shell().desk.venue_new.open, "{seat}:开关打开了表");
    let (addr, code) = walked_custom();
    w.type_on_row(t(Key::StudioItemContract), &addr);
    w.type_on_row(t(Key::StudioItemCodeHash), &code);
    assert_eq!((w.p.shell().desk.venue_new.item.contract.clone(), w.p.shell().desk.venue_new.item.code_hash.clone()), (addr.clone(), code.clone()), "{seat}:两格写进了表");
    let n = w.all(t(Key::StudioVenueAdd)).len();
    w.press(t(Key::StudioVenueAdd), n - 1);
    let got = read(w);
    assert!(got.iter().any(|it| !it.standard && it.contract.eq_ignore_ascii_case(&addr) && it.code_hash == code), "{seat}:自定义进了盘上草稿:{got:?}");
    w.log.push(format!("盘上草稿 {} 处场所(自定义已添)", got.len()));
    let custom = got.iter().find(|it| !it.standard).cloned().expect("自定义一条");
    let name = venue_name(&w.p.shell().desk, &custom);
    w.press(&name, 0);
    assert!(matches!(w.p.shell().desk.nav.top(crate::state::Page::Studio), Some(crate::desk_nav::Frame::Venue(_))), "{seat}:进了内页");
    assert!(w.shows(t(Key::StudioVenueSave)) && !w.shows(t(Key::StudioVenuesTitle)), "{seat}:内页整页替页签");
    assert!(!w.shows(t(Key::StudioSave)), "{seat}:内页的蓝键只有「保存场所信息」,顶栏不出「保存草稿」");
    let moved = format!("0x{}", "d4".repeat(32));
    w.type_on_row(t(Key::StudioItemCodeHash), &moved);
    w.press(t(Key::StudioVenueSave), 0);
    let got = read(w);
    assert!(got.iter().any(|it| !it.standard && it.code_hash == moved), "{seat}:改的那一格存进了盘上草稿:{got:?}");
    w.log.push("内页改代码哈希、按保存场所信息:盘上草稿已改".into());
    w.press(t(Key::StudioVenueDrop), 0);
    let go = w.all(t(Key::KitRemove)).len();
    w.press(t(Key::KitRemove), go - 1);
    assert!(!matches!(w.p.shell().desk.nav.top(crate::state::Page::Studio), Some(crate::desk_nav::Frame::Venue(_))), "{seat}:移除后回到页签");
    let got = read(w);
    assert!(!got.iter().any(|it| !it.standard), "{seat}:移除即落盘,盘上没有那一处:{got:?}");
    assert!(got.iter().any(|it| it.standard), "{seat}:预置留着");
    assert!(!unsaved(w), "{seat}:移除之后草稿与盘上同,离页不问「未保存」");
    w.log.push(format!("移除自定义场所:盘上草稿 {} 处场所,不标未保存", got.len()));
    w.press(preset.name(), 0);
    assert!(matches!(w.p.shell().desk.nav.top(crate::state::Page::Studio), Some(crate::desk_nav::Frame::Venue(_))), "{seat}:进了预置内页");
    w.press(t(Key::StudioVenueDrop), 0);
    let go = w.all(t(Key::KitRemove)).len();
    w.press(t(Key::KitRemove), go - 1);
    let d = read_draft(w);
    assert!(d.items.is_empty() && d.quotes.is_empty(), "{seat}:预置与它的报价都不在盘上:{d:?}");
    assert!(!unsaved(w), "{seat}:不标未保存");
    w.log.push("移除预置场所:盘上草稿 0 处场所、0 份报价,不标未保存".into());
}

#[test]
fn the_judges_venues_walked_by_presses() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x32u8; 16], "judge");
    let mut w = walk::Walk::new(crate::roles::Role::Judge);
    w.go(crate::state::Page::Studio);
    let read = |w: &mut walk::Walk| {
        let me = w.p.shell().desk.account().expect("本席地址");
        Draft::read(&d, &me).expect("草稿读得")
    };
    walk_the_venues(&mut w, "判官", &read, &|w| w.p.shell().desk.covenant_unsaved());
    let me = w.p.shell().desk.account().unwrap();
    w.land("judge-steps.txt", &w.log.join("\n"));
    w.land("judge-draft.json", &galeed_store::local::read(&Draft::path(&d, &me).unwrap()).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default());
}

#[test]
fn the_guilds_venues_walked_by_presses() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x33u8; 16], "guild");
    let mut w = walk::Walk::new(crate::roles::Role::Guild);
    w.go(crate::state::Page::Studio);
    if w.p.shell().desk.roster.draft.is_none() {
        w.log.push(format!("行会席进约法页时没有草稿,页上:{:?}", w.painted()));
    }
    let read = |w: &mut walk::Walk| {
        crate::kept::forget();
        let me = w.p.shell().desk.account().expect("本席地址");
        crate::roster::Draft::read(&d, &me).expect("草稿读得").terms_draft
    };
    walk_the_venues(&mut w, "行会", &read, &|w| w.p.shell().desk.roster_unsaved());
    let me = w.p.shell().desk.account().unwrap();
    w.land("guild-steps.txt", &w.log.join("\n"));
    w.land("guild-draft.json", &galeed_store::local::read(&crate::roster::Draft::path(&d, &me).unwrap()).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default());
}

#[test]
fn a_custom_venue_not_on_the_chosen_chain_keeps_the_form_and_says_why_on_the_check_row() {
    let _turn = crate::desk_port::bench::turn();
    let d = std::env::temp_dir().join(format!("galeed-t40-{}", std::process::id()));
    let mut s = Shell::new(d.clone());
    let at = format!("0x{}", "84".repeat(20));
    let code = format!("0x{}", "9f".repeat(32));
    let it = amanah::Item { chain_id: 31337, contract: at.clone(), code_hash: code.clone(), ..amanah::Item::default() };
    let filled = VenueNew { open: true, item: it.clone(), quote_type: None };
    let ctx = egui::Context::default();
    let mut draft = Draft::default();
    let row = |s: &Shell| code_words(s.venue_code.as_ref().filter(|(a, _)| *a == amanah::canon_addr(&at)).map(|(_, g)| g), &code).map(|(_, w)| w);
    let cases: [(Result<Option<String>, String>, String, &str); 3] = [
        (Ok(None), t(Key::StudioCodeNone).to_string(), crate::panel::R_NO_TARGET),
        (Ok(Some(format!("0x{}", "ee".repeat(32)))), t(Key::StudioCodeDiffers).to_string(), crate::panel::R_NO_TARGET),
        (Err(crate::align::R_NO_NODE.to_string()), super::super::refusal_sentence(&crate::actions::Refusal::named(crate::align::R_NO_NODE.to_string())), crate::align::R_NO_NODE),
    ];
    for (read, says, why) in cases {
        s.venue_new = filled.clone();
        custom_read(&mut s, it.clone(), None, amanah::canon_addr(&at), vec![(31337, read)]);
        assert!(!venue_on_confirm(&ctx, &mut s, &mut draft), "{why}: nothing added");
        assert_eq!(s.venue_new, filled, "{why}: the form keeps what was typed");
        assert!(draft.items.is_empty());
        assert_eq!(row(&s), Some(says), "{why}: the check row says what the code read found, as its own key would");
        assert_eq!(s.unsaid.last().map(|r| r.name()), Some(why.to_string()), "{why}: and the refusal is named");
    }
    let said = crate::lang::both_of(|| super::super::refusal_sentence(&crate::actions::Refusal::named(crate::panel::R_NO_TARGET.to_string())));
    let own = crate::lang::both_of(|| t(Key::RefusalPanelTargetAbsent).to_string());
    assert!(said.zh.contains(&own.zh) && said.en.contains(&own.en), "the toast for that name says its own words: {said:?}");
    s.venue_new = filled.clone();
    custom_read(&mut s, it.clone(), None, amanah::canon_addr(&at), vec![(31337, Ok(Some(code.to_ascii_uppercase().replace("0X", "0x"))))]);
    assert!(venue_on_confirm(&ctx, &mut s, &mut draft), "the code is there: added");
    assert_eq!(draft.items.len(), 1);
    assert_eq!(s.venue_new, VenueNew::default(), "and only then the form is cleared");
    let _ = std::fs::remove_dir_all(&d);
}
