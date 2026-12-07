use super::*;

fn grounds(s: &mut Shell, paint: impl Fn(&mut egui::Ui, &mut Shell)) -> (Vec<egui::Rect>, Vec<(String, egui::Rect)>) {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut got = (Vec::new(), Vec::new());
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(i as f64 * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 2400.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui, s));
        let ring = galeed_ui::palette::c(galeed_ui::palette::C::Ring);
        let card = galeed_ui::tokens::Radius::Card.egui();
        fn walk(sh: &egui::Shape, ring: egui::Color32, card: egui::CornerRadius, g: &mut Vec<egui::Rect>, t: &mut Vec<(String, egui::Rect)>) {
            match sh {
                egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, ring, card, g, t)),
                egui::Shape::Rect(r) if r.stroke.width == 0.5 && r.stroke.color == ring && r.corner_radius == card => g.push(r.rect),
                egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                _ => {}
            }
        }
        let (mut g, mut t) = (Vec::new(), Vec::new());
        for c in &out.shapes {
            walk(&c.shape, ring, card, &mut g, &mut t);
        }
        got = (g, t);
    }
    got
}

fn one_card_each(name: &str, (grounds, texts): &(Vec<egui::Rect>, Vec<(String, egui::Rect)>), text: &str) {
    for (i, a) in grounds.iter().enumerate() {
        for (j, b) in grounds.iter().enumerate() {
            assert!(i == j || a == b || !a.contains_rect(*b), "{name}:卡里不套卡:{a:?} 含 {b:?}");
        }
    }
    let at = texts.iter().find(|(x, _)| x.contains(text)).map(|(_, r)| *r).unwrap_or_else(|| panic!("{name}:正文画出:{:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
    assert_eq!(grounds.iter().filter(|g| g.contains_rect(at)).count(), 1, "{name}:正文在恰一张卡上:{at:?} {grounds:?}");
}

#[test]
fn the_procedure_editor_lays_each_block_on_one_card() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x54; 16], "verifier");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d.clone());
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    let pr = crate::protocols::Protocol { name: "查验".into(), scene: "现场".into(), text_md: "规程正文一段".into(), items: vec!["照片".into()] };
    let hash = crate::protocols::save(&d, &me, &pr).expect("存一版").hash;
    s.read_verifier(&[crate::verifier_books::Book::Protocols]);
    s.desk.proto_text = "新规程正文".into();
    let new = grounds(&mut s, |ui, s| procedures(ui, s, &me.clone()));
    one_card_each("新建规程", &new, "新规程正文");
    s.desk.proto_text = pr.text_md.clone();
    let version = grounds(&mut s, |ui, s| procedure_detail(ui, s, &me.clone(), &hash));
    one_card_each("规程一版", &version, "规程正文一段");
}
