use super::*;

#[test]
fn each_seat_lists_the_windows_own_rail_with_the_pages_its_items_open() {
    let [judge, guild, verifier] = galeed::literals::SEATS;
    for (seat, role) in [(judge, crate::roles::Role::Judge), (guild, crate::roles::Role::Guild), (verifier, crate::roles::Role::Verifier)] {
        let window: Vec<Key> = crate::nav::rail(role).iter().flat_map(|g| g.items.iter()).map(|i| i.name).collect();
        let listed: Vec<Key> = items(seat).iter().map(|(_, k, _)| *k).collect();
        assert_eq!(listed, window, "{seat}:列的正是窗口画的那一列");
    }
    for seat in [guild, verifier] {
        assert!(items(seat).iter().any(|(_, _, p)| *p == Page::Ledger), "{seat} 有账本");
    }
    assert!(items(judge).iter().any(|(_, _, p)| *p == Page::Wallet));
}

#[test]
fn no_seat_lists_one_page_twice() {
    for seat in crate::state::SEATS {
        let mut pages: Vec<String> = items(seat).iter().map(|(_, _, p)| format!("{p:?}")).collect();
        let before = pages.len();
        pages.sort();
        pages.dedup();
        assert_eq!(pages.len(), before, "{seat} 的列里没有重复的去处");
    }
}

fn texts_painted(paint: impl Fn(&mut egui::Ui)) -> Vec<(String, egui::Rect)> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui));
        fn walk(sh: &egui::Shape, t: &mut Vec<(String, egui::Rect)>) {
            match sh {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, t)),
                egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                _ => {}
            }
        }
        let mut t = Vec::new();
        for c in &out.shapes {
            walk(&c.shape, &mut t);
        }
        got = t;
    }
    got
}

#[test]
fn the_cards_note_title_stands_eight_above_its_text_and_the_lines_keep_their_spacing() {
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::En);
    let got = Some(Ok(crate::namecard::Reading::Card { at: "0x00000000000000000000000000000000000000a1".into(), name: Some("Seat J".into()), home: Some("https://example.org".into()), note_md: Some("first line of the note\nsecond line of the note".into()), word: "0x01".into(), block: 1 }));
    let texts = texts_painted(|ui| {
        galeed_ui::card::form(ui, |ui, fm| card_rows(ui, fm, &got, "", "0x00000000000000000000000000000000000000a1", &CardWords::JUDGE));
    });
    let at = |s: &str| texts.iter().find(|(x, _)| x == s).map(|(_, r)| *r).unwrap_or_else(|| panic!("{s} painted: {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
    let (title, first, second) = (at(t(Key::StudioCardNote)), at("first line of the note"), at("second line of the note"));
    assert!((first.top() - title.bottom() - galeed_ui::tokens::S2).abs() < 0.6, "title to text 8: {title:?} {first:?}");
    assert!((second.top() - first.bottom()) < galeed_ui::tokens::S2 - 1.0, "the lines keep their own spacing: {first:?} {second:?}");
}
