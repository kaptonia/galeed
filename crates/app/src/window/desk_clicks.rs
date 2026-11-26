use galeed_ui::egui;

#[derive(Clone, Copy, Default)]
struct LastPress(Option<egui::Pos2>);

pub fn one_place(ctx: &egui::Context, raw: &egui::RawInput) {
    let id = egui::Id::new("desk-clicks-last-press");
    let mut last = ctx.data(|d| d.get_temp::<LastPress>(id)).unwrap_or_default().0;
    let mut far = None;
    let near = ctx.options(|o| o.input_options.max_click_dist);
    for e in &raw.events {
        if let egui::Event::PointerButton { pos, pressed: true, .. } = e {
            far = Some(last.is_none_or(|l| l.distance(*pos) > near));
            last = Some(*pos);
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, LastPress(last)));
    if let Some(far) = far {
        let delay = if far { 0.0 } else { egui::InputOptions::default().max_double_click_delay };
        ctx.options_mut(|o| o.input_options.max_double_click_delay = delay);
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_clicks.rs"]
mod tests;
