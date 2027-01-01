use crate::window::desk_frames::Painter;

const SCREEN: egui::Vec2 = egui::vec2(1180.0, 2400.0);

pub struct Walk {
    pub p: Painter,
    pub ctx: egui::Context,
    pub screen: egui::Vec2,
    t: f64,
    texts: Vec<(String, egui::Rect)>,
    pub log: Vec<String>,
}

fn texts(out: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut got = Vec::new();
    for c in &out.shapes {
        if c.clip_rect.is_positive() {
            walk(&c.shape, &mut got);
        }
    }
    got
}

impl Walk {
    pub fn new(seat: crate::roles::Role) -> Walk {
        let ctx = egui::Context::default();
        let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
        let _ = p.seat(seat, 0.0);
        let mut w = Walk { p, ctx, screen: SCREEN, t: 0.0, texts: Vec::new(), log: Vec::new() };
        w.idle(5);
        w
    }

    pub fn frame(&mut self, events: Vec<egui::Event>) {
        self.t += 0.05;
        let raw = egui::RawInput { time: Some(self.t), predicted_dt: 0.05, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)), events, ..Default::default() };
        let out = self.p.frame(&self.ctx, raw);
        self.texts = texts(&out);
    }

    pub fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(Vec::new());
            if !self.p.shell().tasks.flying().is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }

    pub fn go(&mut self, page: crate::state::Page) {
        self.p.shell().desk.go(page);
        self.p.stand();
        self.idle(5);
    }

    pub fn all(&self, words: &str) -> Vec<egui::Rect> {
        let mut v: Vec<egui::Rect> = self.texts.iter().filter(|(t, _)| t == words).map(|(_, r)| *r).collect();
        v.sort_by(|a, b| a.min.y.total_cmp(&b.min.y).then(a.min.x.total_cmp(&b.min.x)));
        v
    }

    pub fn shows(&self, words: &str) -> bool {
        !self.all(words).is_empty()
    }

    pub fn painted(&self) -> Vec<String> {
        self.texts.iter().map(|(t, _)| t.clone()).collect()
    }

    pub fn painted_rects(&self) -> Vec<(String, egui::Rect)> {
        self.texts.clone()
    }

    pub fn click_at(&mut self, at: egui::Pos2, what: &str) {
        let b = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![b(true)]);
        self.frame(vec![b(false)]);
        self.log.push(format!("按 {what} @ ({:.0},{:.0})", at.x, at.y));
        self.idle(6);
    }

    pub fn press(&mut self, words: &str, nth: usize) {
        let all = self.all(words);
        let r = *all.get(nth).unwrap_or_else(|| panic!("帧上没有第 {nth} 处「{words}」:{:?}", self.painted()));
        self.click_at(r.center(), words);
    }

    pub fn press_on_row(&mut self, words: &str, row: &str) {
        let y = self.all(row).first().unwrap_or_else(|| panic!("帧上没有「{row}」:{:?}", self.painted())).center().y;
        let r = self.all(words).into_iter().min_by(|a, b| (a.center().y - y).abs().total_cmp(&(b.center().y - y).abs())).unwrap_or_else(|| panic!("帧上没有「{words}」"));
        self.click_at(r.center(), &format!("{row} 行的 {words}"));
    }

    pub fn type_on_row(&mut self, row: &str, text: &str) {
        let r = *self.all(row).first().unwrap_or_else(|| panic!("帧上没有「{row}」:{:?}", self.painted()));
        let x = self.texts.iter().filter(|(_, x)| (x.center().y - r.center().y).abs() < 12.0 && x.min.x > r.max.x + 4.0).map(|(_, x)| x.min.x).fold(f32::INFINITY, f32::min);
        let at = egui::pos2(if x.is_finite() { x + 40.0 } else { r.max.x + 420.0 }, r.center().y);
        self.click_at(at, &format!("{row} 的框"));
        if self.ctx.memory(|m| m.focused()).is_none() {
            let near: Vec<_> = self.texts.iter().filter(|(_, x)| (x.center().y - r.center().y).abs() < 30.0).collect();
            panic!("点 {at:?} 没把焦点给框;同一行画着:{near:?}");
        }
        let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        self.frame(vec![all]);
        self.frame(vec![egui::Event::Text(text.to_string())]);
        self.log.push(format!("在 {row} 里写 {text}"));
        self.idle(3);
    }

    pub fn type_before_unit(&mut self, row: &str, unit: &str, text: &str) {
        let r = *self.all(row).first().unwrap_or_else(|| panic!("帧上没有「{row}」:{:?}", self.painted()));
        let u = self.all(unit).into_iter().find(|x| (x.center().y - r.center().y).abs() < 14.0).unwrap_or_else(|| panic!("「{row}」一行没有「{unit}」"));
        self.click_at(egui::pos2(u.min.x - 18.0, u.center().y), &format!("{row} 的{unit}框"));
        let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        self.frame(vec![all]);
        self.frame(vec![egui::Event::Text(text.to_string())]);
        self.log.push(format!("在 {row} 的{unit}框里写 {text}"));
        self.idle(3);
    }

    pub fn genesis(&mut self) {
        let _ = crate::action::apply(self.p.shell(), crate::action::Action::Genesis { statement: "A seat.".to_string() });
        self.p.shell().desk.read_ledger();
        self.idle(3);
    }

    pub fn land(&self, name: &str, text: &str) {
        if let Ok(d) = std::env::var("T177_OUT").or_else(|_| std::env::var("T185_OUT")) {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(std::path::Path::new(&d).join(name), text);
        }
    }
}
