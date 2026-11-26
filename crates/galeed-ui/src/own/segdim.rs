use crate::palette::{c, C};
use crate::seg::{slide, Cell};
use crate::tokens::{self, Radius, Type};
use egui::{pos2, vec2, Rect};

fn width_of(ui: &egui::Ui, cell: &Cell) -> f32 {
    let font = egui::FontId::new(Type::Key.size(), crate::fonts::strong());
    (ui.painter().layout_no_wrap(cell.text.to_string(), font, egui::Color32::BLACK).size().x + 28.0).max(56.0)
}

fn choosable(i: usize, current: usize, dim: &[(usize, &str)]) -> bool {
    i != current && !dim.iter().any(|(k, _)| *k == i)
}

pub fn seg_dim(ui: &mut egui::Ui, id_salt: &str, cells: &[Cell], current: usize, dim: &[(usize, &str)]) -> Option<usize> {
    let widths: Vec<f32> = cells.iter().map(|x| width_of(ui, x)).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, tokens::SEG_H), egui::Sense::hover());
    let id = ui.id().with(("galeed-segdim", id_salt));
    let p = ui.painter().clone();
    p.rect_filled(rect, Radius::Track.egui(), c(C::Tone));
    let inner = rect.shrink(2.0);
    let mut lefts = Vec::with_capacity(cells.len());
    let mut x = inner.left();
    for w in &widths {
        lefts.push(x);
        x += w;
    }
    let cur = current.min(cells.len().saturating_sub(1));
    if current < cells.len() {
        let (tl, tw) = slide(ui.ctx(), id, lefts[cur] - rect.left(), widths[cur]);
        let r = Rect::from_min_size(pos2(rect.left() + tl, inner.top()), vec2(tw, inner.height())).intersect(inner);
        p.add(crate::material::drop(r, Radius::Thumb.egui(), 1.0, 2.0, crate::material::ink(15.0)));
        p.rect_filled(r, Radius::Thumb.egui(), c(C::Surface));
        p.add(crate::material::rim(r, Radius::Thumb.egui(), c(C::Ring)));
    }
    let mut hit = None;
    for (i, cell) in cells.iter().enumerate() {
        let r = Rect::from_min_size(pos2(lefts[i], inner.top()), vec2(widths[i], inner.height()));
        let why = dim.iter().find(|(k, _)| *k == i).map(|(_, w)| *w);
        let resp = ui.interact(r, id.with(i), if why.is_some() { egui::Sense::hover() } else { egui::Sense::click() });
        if resp.clicked() && choosable(i, current, dim) {
            hit = Some(i);
        }
        let on = i == current;
        let colour = if why.is_some() { c(C::Ink3) } else if on || resp.hovered() { c(C::Ink) } else { c(C::Ink2) };
        let font = if on { egui::FontId::new(Type::Key.size(), crate::fonts::strong()) } else { Type::Key.font() };
        let g = p.layout_no_wrap(cell.text.to_string(), font, colour);
        p.galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, colour);
        if let Some(w) = why {
            let _ = crate::layer::tip(resp, w);
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_greyed_cell_cannot_be_chosen() {
        let dim = [(1, "why")];
        assert!(!choosable(1, 0, &dim), "灰格点不中");
        assert!(!choosable(0, 0, &dim), "已选的那格不再报");
        assert!(choosable(2, 0, &dim), "别的格照常可选");
    }
}
