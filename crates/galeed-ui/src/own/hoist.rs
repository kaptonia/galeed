use crate::button::{self, Key};
use crate::card::Form;
use crate::tokens;
use egui::Ui;

const LIFT: f32 = 8.0;
const AFTER: f32 = tokens::BLOCK_GAP;

type Row<'a> = Box<dyn FnOnce(&mut Ui, &mut Form) + 'a>;
type Keys<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

#[derive(Default)]
pub struct Rows<'a> {
    rows: Vec<Row<'a>>,
    keys: Vec<Keys<'a>>,
}

impl<'a> Rows<'a> {
    pub fn row(&mut self, add: impl FnOnce(&mut Ui, &mut Form) + 'a) {
        self.rows.push(Box::new(add));
    }

    pub fn act(&mut self, title: &'a str, sub: &'a str, key: Key<'a>, hit: &'a mut bool) {
        if only_keys(title, sub, key.text) {
            self.keys.push(Box::new(move |ui| *hit = button::show(ui, key).clicked()));
        } else {
            self.rows.push(Box::new(move |ui, f| *hit = f.act(ui, title, sub, key).clicked()));
        }
    }

    pub fn keys(&mut self, add: impl FnOnce(&mut Ui) + 'a) {
        self.keys.push(Box::new(add));
    }
}

pub fn only_keys(title: &str, sub: &str, key_words: &str) -> bool {
    let title = title.trim();
    sub.trim().is_empty() && (title.is_empty() || title == key_words.trim())
}

pub fn form<'a>(ui: &mut Ui, build: impl FnOnce(&mut Rows<'a>)) {
    let mut rows = Rows::default();
    build(&mut rows);
    let Rows { rows, keys } = rows;
    let carded = !rows.is_empty();
    if carded {
        crate::card::form(ui, |ui, f| {
            for r in rows {
                r(ui, f);
            }
        });
    }
    if keys.is_empty() {
        return;
    }
    if carded {
        ui.add_space(tokens::CARD_GAP - LIFT);
    }
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tokens::KEY_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tokens::S2;
        for k in keys.into_iter().rev() {
            k(ui);
        }
    });
    ui.add_space(AFTER - tokens::CARD_GAP);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_that_only_says_its_key_is_only_keys() {
        assert!(only_keys("", "", "Publish"));
        assert!(only_keys("Publish", "", "Publish"));
        assert!(!only_keys("Roster", "", "Publish"));
        assert!(!only_keys("", "two left", "Publish"));
    }
}
