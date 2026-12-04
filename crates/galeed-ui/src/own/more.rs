use crate::button::{self, Key, Role};
use crate::palette::{c, C};
use crate::tokens::{self, Type};
use egui::Ui;

fn scope(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new("galeed-own-more-scope"))).unwrap_or(0)
}

fn id_of(ui: &Ui, id: &str) -> egui::Id {
    egui::Id::new(("galeed-own-more", id, scope(ui.ctx())))
}

pub fn leave(ctx: &egui::Context) {
    let next = scope(ctx).wrapping_add(1);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("galeed-own-more-scope"), next));
}

pub fn shown(ui: &Ui, id: &str, total: usize, first: usize) -> usize {
    let at = id_of(ui, id);
    let n = ui.ctx().data(|d| d.get_temp::<usize>(at)).unwrap_or(first).max(first);
    n.min(total)
}

pub fn left(ui: &Ui, id: &str, total: usize, first: usize) -> usize {
    total - shown(ui, id, total, first)
}

pub fn foot(ui: &mut Ui, id: &str, total: usize, first: usize, step: usize, rest: &str, more: &str) {
    let _ = foot_keys(ui, id, total, first, step, rest, more, &[]);
}

#[allow(clippy::too_many_arguments)]
pub fn foot_keys(ui: &mut Ui, id: &str, total: usize, first: usize, step: usize, rest: &str, more: &str, extra: &[&str]) -> Option<usize> {
    let phased: Vec<(&str, button::Phase)> = extra.iter().map(|k| (*k, button::Phase::Idle)).collect();
    foot_keys_with(ui, id, total, first, step, rest, more, &phased)
}

#[allow(clippy::too_many_arguments)]
pub fn foot_keys_with(ui: &mut Ui, id: &str, total: usize, first: usize, step: usize, rest: &str, more: &str, extra: &[(&str, button::Phase)]) -> Option<usize> {
    let now = shown(ui, id, total, first);
    let more_left = now < total;
    if !more_left && extra.is_empty() {
        return None;
    }
    let (mut press, mut hit) = (false, None);
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tokens::KEY_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        if more_left {
            ui.label(egui::RichText::new(rest).font(Type::Note.font()).color(c(C::Ink3)));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if more_left {
                press = button::show(ui, Key::new(more, Role::Secondary)).clicked();
                ui.add_space(tokens::S2);
            }
            let now = crate::motion::now(ui.ctx());
            for (i, (k, phase)) in extra.iter().enumerate().rev() {
                if button::show(ui, Key::new(k, Role::Secondary).phase(*phase)).clicked() && phase.now(now) == button::Phase::Idle {
                    hit = Some(i);
                }
                ui.add_space(tokens::S2);
            }
        });
    });
    if press {
        let at = id_of(ui, id);
        ui.ctx().data_mut(|d| d.insert_temp(at, now + step.max(1)));
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_shows_its_first_rows_and_five_more_a_press() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            seen.push(shown(ui, "t", 12, 3));
            let at = id_of(ui, "t");
            ui.ctx().data_mut(|d| d.insert_temp(at, 3usize + 5));
            seen.push(shown(ui, "t", 12, 3));
            seen.push(shown(ui, "u", 2, 3));
            seen.push(left(ui, "t", 12, 3));
        });
        assert_eq!(seen, vec![3, 8, 2, 4]);
    }

    #[test]
    fn leaving_the_page_puts_the_list_back() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let at = id_of(ui, "t");
            ui.ctx().data_mut(|d| d.insert_temp(at, 6usize));
            seen.push(shown(ui, "t", 12, 3));
            leave(ui.ctx());
            seen.push(shown(ui, "t", 12, 3));
        });
        assert_eq!(seen, vec![6, 3]);
    }
}
