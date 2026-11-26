use galeed_ui::{covers, full};

fn key_of(id: &str) -> egui::Id {
    egui::Id::new(("galeed-cover", id))
}

fn drawn(ctx: &egui::Context, id: &str) {
    let key = key_of(id);
    let pass = galeed_ui::motion::pass(ctx);
    ctx.data_mut(|d| d.insert_temp(key.with("drawn"), pass));
    let _ = galeed_ui::layer::esc(ctx, key);
}

pub fn esc(ctx: &egui::Context, id: &str) -> bool {
    let key = key_of(id);
    let pass = galeed_ui::motion::pass(ctx);
    let at: Option<u64> = ctx.data(|d| d.get_temp(key.with("drawn")));
    at.is_some_and(|at| at + 1 >= pass) && galeed_ui::layer::esc(ctx, key)
}

pub fn full_window<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    drawn(ctx, id);
    covers::cover(ctx, id, covers::Ground::Lit, |ui| {
        let screen = ui.max_rect();
        full::centered(ui, id, screen, width, 0.0, add)
    })
    .0
}


#[cfg(test)]
#[path = "../../tests/window_desk/desk_covers.rs"]
mod tests;
