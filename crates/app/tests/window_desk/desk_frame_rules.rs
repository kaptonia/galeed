pub type Texts = Vec<(String, egui::Rect)>;

pub fn read(out: &egui::FullOutput) -> (Vec<egui::Rect>, Texts) {
    let ring = galeed_ui::palette::c(galeed_ui::palette::C::Ring);
    let card = galeed_ui::tokens::Radius::Card.egui();
    fn walk(sh: &egui::Shape, ring: egui::Color32, card: egui::CornerRadius, g: &mut Vec<egui::Rect>, t: &mut Texts) {
        match sh {
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, ring, card, g, t)),
            egui::Shape::Rect(r) if r.stroke.width == 0.5 && r.stroke.color == ring && r.corner_radius == card => g.push(r.rect),
            egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
            _ => {}
        }
    }
    let (mut g, mut t) = (Vec::new(), Vec::new());
    for c in out.shapes.iter().filter(|c| c.clip_rect.is_positive()) {
        walk(&c.shape, ring, card, &mut g, &mut t);
    }
    (g, t)
}

pub fn no_card_in_a_card(ctx: &egui::Context, out: &egui::FullOutput) {
    if galeed_ui::sheet::up(ctx) {
        return;
    }
    let (grounds, texts) = read(out);
    for (i, a) in grounds.iter().enumerate() {
        for b in grounds.iter().enumerate().filter(|(j, b)| *j != i && *b != a && a.contains_rect(**b)).map(|(_, b)| b) {
            let on: Vec<&str> = texts.iter().filter(|(_, r)| a.contains_rect(*r)).map(|(x, _)| x.as_str()).collect();
            panic!("a card holds rows and fields, never another card: {a:?} holds {b:?}; on it: {on:?}");
        }
    }
}

pub fn over_title(grounds: &[egui::Rect], texts: &Texts, title: &str) -> f32 {
    let at = texts.iter().find(|(x, _)| x == title).map(|(_, r)| *r).unwrap_or_else(|| panic!("the title {title} is painted: {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
    let above = grounds.iter().chain(texts.iter().map(|(_, r)| r)).filter(|r| r.max.y <= at.min.y && r.min.x < at.max.x && r.max.x > at.min.x).map(|r| r.max.y).fold(f32::NEG_INFINITY, f32::max);
    at.min.y - above
}

pub fn stations() {
    galeed_casepost::table::set_stations(Some(galeed_casepost::table::Stations { directory: vec!["ws://127.0.0.1:1".into()], inbox: vec!["ws://127.0.0.1:1".into()], files: vec!["http://127.0.0.1:2".into()] }));
}

pub fn leaving_keys_stand_apart_at_the_left(ctx: &egui::Context, out: &egui::FullOutput) -> bool {
    if !galeed_ui::sheet::up(ctx) {
        return false;
    }
    let screen = ctx.content_rect();
    let Some(from) = out.shapes.iter().rposition(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.rect.contains_rect(screen) && r.stroke.width == 0.0)) else { return false };
    let (mut texts, mut grounds) = (Texts::new(), Vec::new());
    fn walk(sh: &egui::Shape, t: &mut Texts, g: &mut Vec<egui::Rect>) {
        match sh {
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, t, g)),
            egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
            egui::Shape::Rect(r) if (r.rect.height() - galeed_ui::tokens::KEY_H).abs() < 1.5 => g.push(r.rect),
            _ => {}
        }
    }
    for c in &out.shapes[from..] {
        let (t, g) = (texts.len(), grounds.len());
        walk(&c.shape, &mut texts, &mut grounds);
        let seen = |r: &egui::Rect| c.clip_rect.contains(r.center());
        let (t, g) = (texts.split_off(t), grounds.split_off(g));
        texts.extend(t.into_iter().filter(|(_, r)| seen(r)));
        grounds.extend(g.into_iter().filter(seen));
    }
    let key_of = |r: &egui::Rect| grounds.iter().filter(|g| g.contains(r.center()) && g.width() < r.width() + 80.0).copied().reduce(|a, b| if b.width() < a.width() { b } else { a });
    let keys: Vec<(&String, egui::Rect)> = texts.iter().filter(|(x, _)| !x.is_empty()).filter_map(|(x, r)| Some((x, key_of(r)?))).collect();
    let Some(low) = keys.iter().map(|(_, r)| r.center().y).reduce(f32::max) else { return false };
    let on_row = |r: &egui::Rect| (r.center().y - low).abs() < 6.0;
    let leaves = crate::window::own_parts::leaves;
    let (leaving, rest): (Vec<_>, Vec<_>) = keys.iter().filter(|(_, r)| on_row(r)).partition(|(x, _)| leaves(x).is_some());
    let Some(first) = leaving.iter().map(|(_, r)| r.min.x).reduce(f32::min) else { return false };
    let before: Vec<&(String, egui::Rect)> = texts.iter().filter(|(x, r)| !x.is_empty() && on_row(r) && r.max.x <= first).collect();
    assert!(before.is_empty(), "in a sheet the keys that leave it are the leftmost of its row: {before:?} stand left of {leaving:?}");
    let Some(right) = rest.iter().map(|(_, r)| r.min.x).reduce(f32::min) else { return true };
    let last = leaving.iter().map(|(_, r)| r.max.x).fold(f32::MIN, f32::max);
    assert!(right - last >= galeed_ui::sheet::LEAVE_APART - 1.0, "in a sheet the keys that leave it stand apart from the rest: {} between {leaving:?} and {rest:?}", right - last);
    let over: Vec<&(String, egui::Rect)> = texts.iter().filter(|(x, r)| !x.is_empty() && on_row(r) && key_of(r).is_none() && r.max.x > right - galeed_ui::tokens::S1 && r.min.x < right).collect();
    assert!(over.is_empty(), "what a sheet's row says stays clear of its keys: {over:?} by {rest:?}");
    true
}
