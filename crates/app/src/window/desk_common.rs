use galeed_ui::palette::{c, C};
use galeed_ui::tokens::{self as tk, Type};
use galeed_ui::{button, paint};

pub fn section<R>(ui: &mut egui::Ui, title: &str, foot: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let spacing = ui.ctx().global_style().spacing.item_spacing;
    galeed_ui::card::section(ui, title, foot, |ui| {
        ui.spacing_mut().item_spacing = spacing;
        add(ui)
    })
}

pub fn field<R>(ui: &mut egui::Ui, label: &str, optional: Option<&str>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = tk::S2;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tk::S2;
            paint::text(ui, label, Type::Note, c(C::Ink2));
            if let Some(o) = optional {
                paint::text(ui, o, Type::Small, c(C::Ink3));
            }
        });
        add(ui)
    })
    .inner
}

pub fn field_said<R>(ui: &mut egui::Ui, label: &str, optional: Option<&str>, said: Option<(&str, bool)>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    galeed_ui::fields::stack(ui, |ui, st| st.field(ui, label, optional, said, |ui, _| add(ui)))
}

pub fn fault_line(ui: &mut egui::Ui, said: &str) {
    galeed_ui::states::hint_ex(ui, said, true);
}

pub fn keys_row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let id = ui.next_auto_id().with("keys-row-width");
    let last: Option<f32> = ui.ctx().data(|d| d.get_temp(id));
    let room = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tk::S2, tk::S2);
        if let Some(w) = last.filter(|w| *w < room) {
            ui.add_space(room - w - tk::S2);
        }
        let start = ui.cursor().min.x;
        let r = add(ui);
        let used = (ui.min_rect().right() - start).max(0.0);
        ui.ctx().data_mut(|d| d.insert_temp(id, used));
        r
    })
    .inner
}

pub fn scroll<R>(ui: &mut egui::Ui, max_height: f32, salt: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        galeed_ui::scroll::nested(ui, egui::ScrollArea::vertical().max_height(max_height).id_salt(salt), add).inner
    })
    .inner
}

pub fn pill(mark: galeed_ui::mark::Mark, word: String) -> galeed_ui::own::table::Cell {
    use galeed_ui::mark::Mark;
    use galeed_ui::palette::Tone;
    let tone = match mark {
        Mark::Ok => Tone::Ok,
        Mark::Warn | Mark::Busy => Tone::Warn,
        Mark::Bad => Tone::Bad,
        Mark::Work => Tone::Blue,
        _ => Tone::Grey,
    };
    galeed_ui::own::table::Cell::Pill(tone, word)
}

pub fn mark_of(l: crate::ledger::Lamp) -> galeed_ui::mark::Mark {
    use crate::ledger::Lamp;
    use galeed_ui::mark::Mark;
    match l {
        Lamp::Ok => Mark::Ok,
        Lamp::Warn => Mark::Warn,
        Lamp::Bad => Mark::Bad,
        Lamp::Off => Mark::Todo,
    }
}

pub fn tone_of(l: crate::ledger::Lamp) -> galeed_ui::palette::Tone {
    use crate::ledger::Lamp;
    use galeed_ui::palette::Tone;
    match l {
        Lamp::Ok => Tone::Ok,
        Lamp::Warn => Tone::Warn,
        Lamp::Bad => Tone::Bad,
        Lamp::Off => Tone::Grey,
    }
}

pub fn banner(ui: &mut egui::Ui, bad: bool, words: &str, key: Option<&str>) -> bool {
    let kind = if bad { galeed_ui::states::Banner::Bad } else { galeed_ui::states::Banner::Warn };
    let hit = galeed_ui::states::banner(ui, kind, words, |ui| key.is_some_and(|k| super::keys::key(ui, k, button::Role::Secondary, true).clicked()));
    ui.add_space(tk::S4);
    hit
}

pub fn notice(ui: &mut egui::Ui, words: &str) {
    galeed_ui::states::banner(ui, galeed_ui::states::Banner::Note, words, |_| ());
    ui.add_space(tk::S4);
}

pub fn results(ui: &mut egui::Ui, rows: &[(String, String, galeed_ui::mark::Mark)]) {
    results_of(ui, rows, None)
}

pub fn results_known(ui: &mut egui::Ui, rows: &[(String, String, galeed_ui::mark::Mark)], whose: u64) {
    results_of(ui, rows, Some(whose))
}

fn results_of(ui: &mut egui::Ui, rows: &[(String, String, galeed_ui::mark::Mark)], whose: Option<u64>) {
    egui::Frame::new().stroke(egui::Stroke::new(1.0_f32, c(C::Line))).corner_radius(tk::Radius::Menu.egui()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (k, d, m)) in rows.iter().enumerate() {
            if i > 0 {
                paint::rule(ui, 0.0);
            }
            egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let words_w = (ui.available_width() - tk::MARK - tk::S4).max(0.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(words_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        paint::text(ui, k, Type::Strong, c(C::Ink));
                        if !d.is_empty() {
                            paint::text(ui, d, Type::Tiny, c(C::Ink2));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ctx = ui.ctx().clone();
                        let _ = match whose {
                            Some(w) => galeed_ui::mark::item(&ctx, (w, i), || galeed_ui::mark::mark(ui, *m)),
                            None => galeed_ui::mark::mark(ui, *m),
                        };
                    });
                });
            });
        }
    });
}

pub fn flip(ui: &mut egui::Ui, on: &mut bool, enabled: bool) -> bool {
    let hit = galeed_ui::toggle::switch(ui, *on, enabled).clicked() && enabled;
    if hit {
        *on = !*on;
    }
    hit
}

pub fn row_at<R>(ui: &mut egui::Ui, h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), add).inner
}

pub fn row_keys(ui: &mut egui::Ui, left: impl FnOnce(&mut egui::Ui), list: &[(button::Role, &str)], hidden: &[usize]) -> Option<usize> {
    let mut hit = None;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tk::ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(tk::ROW_H);
        left(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (i, (role, words)) in list.iter().enumerate().rev() {
                if hidden.contains(&i) {
                    continue;
                }
                let key = if *role == button::Role::Guide { super::keys::write_key } else { super::keys::key };
                if key(ui, words, *role, true).clicked() {
                    hit = Some(i);
                }
            }
        });
    });
    hit
}

pub fn segmented(ui: &mut egui::Ui, id: &str, labels: &[&str], counts: &[Option<usize>], dim: &[usize], at: &mut usize) -> Option<usize> {
    let cells: Vec<galeed_ui::seg::Cell> = labels.iter().enumerate().map(|(i, l)| galeed_ui::seg::Cell { text: l, count: counts.get(i).copied().flatten() }).collect();
    let hit = galeed_ui::seg::seg(ui, id, &cells, *at).filter(|i| !dim.contains(i));
    if let Some(i) = hit {
        *at = i;
    }
    hit
}

pub fn tabs(ui: &mut egui::Ui, id: &str, labels: &[&str], counts: &[Option<usize>], at: &mut usize) -> Option<usize> {
    let words: Vec<String> = labels.iter().enumerate().map(|(i, l)| match counts.get(i).copied().flatten() {
        Some(n) => format!("{l} {n}"),
        None => (*l).to_string(),
    }).collect();
    let shown: Vec<&str> = words.iter().map(String::as_str).collect();
    let hit = galeed_ui::seg::tabs(ui, id, &shown, *at);
    if let Some(i) = hit {
        if i != *at {
            galeed_ui::own::more::leave(ui.ctx());
        }
        *at = i;
    }
    hit
}

pub const PAST_FIRST: usize = 3;
pub const PAST_STEP: usize = 3;

#[allow(clippy::too_many_arguments)]
pub fn rows(ui: &mut egui::Ui, id: &str, cols: &[galeed_ui::own::table::Col<'_>], head: bool, clickable: bool, empty: &str, generation: u64, n: usize, row: impl FnMut(usize) -> Vec<galeed_ui::own::table::Cell>) -> galeed_ui::own::table::Pressed {
    galeed_ui::own::table::list(ui, id, galeed_ui::own::table::List { cols, head, clickable, empty, wide: false, generation }, n, row)
}

pub fn gen_of(s: &crate::state::Shell, inputs: impl std::hash::Hash) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.rows_gen().hash(&mut h);
    inputs.hash(&mut h);
    h.finish()
}

#[allow(clippy::too_many_arguments)]
pub fn past_table(ui: &mut egui::Ui, id: &str, cols: &[galeed_ui::own::table::Col<'_>], generation: u64, total: usize, row: impl FnMut(usize) -> Vec<galeed_ui::own::table::Cell>, clickable: bool, empty: &str, extra: &[&str]) -> (Option<usize>, Option<usize>) {
    let phased: Vec<(&str, galeed_ui::button::Phase)> = extra.iter().map(|k| (*k, galeed_ui::button::Phase::Idle)).collect();
    past_table_with(ui, id, cols, generation, total, row, clickable, empty, &phased)
}

#[allow(clippy::too_many_arguments)]
pub fn past_table_with(ui: &mut egui::Ui, id: &str, cols: &[galeed_ui::own::table::Col<'_>], generation: u64, total: usize, row: impl FnMut(usize) -> Vec<galeed_ui::own::table::Cell>, clickable: bool, empty: &str, extra: &[(&str, galeed_ui::button::Phase)]) -> (Option<usize>, Option<usize>) {
    use galeed_ui::own::more;
    let n = more::shown(ui, id, total, PAST_FIRST);
    let row = rows(ui, id, cols, true, clickable, empty, generation ^ n as u64, n, row).row;
    let left = more::left(ui, id, total, PAST_FIRST);
    if total > 0 || !extra.is_empty() {
        ui.add_space(tk::S2);
    }
    let key = more::foot_keys_with(ui, id, total, PAST_FIRST, PAST_STEP, &crate::lang::fill1(crate::lang::Key::MoreLeft, &left.to_string()), crate::lang::t(crate::lang::Key::MoreLoad), extra);
    (row, key)
}

pub fn drop_zone(ui: &mut egui::Ui, id: &str, hint: &str, chosen: Option<(&str, &str)>, height: f32) -> bool {
    let shape = if height >= tk::ROW_H * 2.0 { galeed_ui::drop::Shape::Column } else { galeed_ui::drop::Shape::Line };
    galeed_ui::drop::zone(ui, id, None, &[hint], chosen.map(|(name, change)| (name, "", change)), height, shape, false).clicked
}

pub fn choice(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, title: &str, sub: &str, chosen: bool, open: bool) -> bool {
    let ink = if open { C::Ink } else { C::Ink3 };
    let (resp, _) = fm.choice(ui, open, chosen, |ui| {
        let head = egui::Label::new(egui::RichText::new(title).font(Type::Body.font()).color(c(ink))).selectable(false).truncate();
        if sub.is_empty() {
            ui.add(head);
            return;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(head);
            ui.add(egui::Label::new(egui::RichText::new(sub).font(Type::Small.font()).color(c(C::Ink3))).selectable(false).truncate());
        });
    }, |_| ());
    open && resp.clicked()
}

pub fn one_of(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, salt: &str, title: &str, on: bool) -> bool {
    let (resp, _) = fm.line(ui, None, title, "", false, false, c(C::Ink), |ui| galeed_ui::sheetparts::radio(ui, salt, on));
    let hit = ui.interact(resp.rect, egui::Id::new(("one-of", salt)), egui::Sense::click());
    let pressed = hit.clicked();
    let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
    pressed
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuRow {
    Item { label: String, kbd: String, enabled: bool },
    Identity { name: String, kind: String, tags: Vec<String>, current: bool },
    Head(String),
    Sep,
}

pub fn menu(ui: &egui::Ui, id: &str, anchor: &egui::Response, open: &mut bool, rows: &[MenuRow], min_w: f32) -> Option<usize> {
    use galeed_ui::menu;
    let ctx = ui.ctx();
    let mid = egui::Id::new(("galeed-menu", id));
    if *open != menu::is_open(ctx, mid) {
        menu::set(ctx, mid, *open);
    }
    if !*open {
        return None;
    }
    if !ui.clip_rect().intersects(anchor.rect) {
        menu::set(ctx, mid, false);
        *open = false;
        return None;
    }
    let tags: Vec<Vec<&str>> = rows.iter().map(|r| if let MenuRow::Identity { tags, .. } = r { tags.iter().map(String::as_str).collect() } else { Vec::new() }).collect();
    let items: Vec<menu::Item> = rows
        .iter()
        .zip(&tags)
        .map(|(r, tags)| match r {
            MenuRow::Item { label, kbd, enabled } => menu::Item::Row(menu::Row { label, trail: kbd, disabled: !*enabled, ..Default::default() }),
            MenuRow::Identity { name, kind, current, .. } => menu::Item::Who(menu::Who { name, kind, tags, current: *current }),
            MenuRow::Head(s) => menu::Item::Head(s),
            MenuRow::Sep => menu::Item::Sep,
        })
        .collect();
    let parent = Some(ui.layer_id()).filter(|l| ctx.memory(|m| m.areas().visible_last_frame(l)));
    let picked = menu::show_from(ctx, parent, mid, anchor.rect, ui.clip_rect(), true, min_w, &items);
    stay(ui, mid, anchor.rect);
    *open = menu::is_open(ctx, mid);
    picked
}

pub fn stay(ui: &egui::Ui, id: egui::Id, anchor: egui::Rect) {
    if galeed_ui::menu::is_open(ui.ctx(), id) && galeed_ui::layer::follow(ui, id, anchor) {
        galeed_ui::menu::set(ui.ctx(), id, false);
    }
}

pub fn menu_key(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    super::keys::keyed(ui, galeed_ui::button::Key::new(label, button::Role::Secondary).enabled(enabled).trail(galeed_ui::icons::Glyph::Down))
}

pub fn opens_left(ctx: &egui::Context, anchor: egui::Rect) -> bool {
    anchor.center().x <= ctx.content_rect().center().x
}

fn entrance_id() -> egui::Id {
    egui::Id::new("galeed-page-entrance-bump")
}

pub fn enter_again(ctx: &egui::Context) {
    ctx.data_mut(|d| *d.get_temp_mut_or_default::<u64>(entrance_id()) += 1);
}

pub fn entrance(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp(entrance_id())).unwrap_or(0)
}

pub fn pick_at(ctx: &egui::Context, who: egui::Id, ask: Option<crate::platform::Pick>) -> Option<String> {
    let at: u64 = ctx.data(|d| d.get_temp(path_gen_id())).unwrap_or(0);
    crate::window::common::path_answer(ctx, who.with(at), ask.is_some(), ask.unwrap_or(crate::platform::Pick::File))
}

fn path_gen_id() -> egui::Id {
    egui::Id::new("galeed-desk-path-gen")
}

pub fn set_path_gen(ctx: &egui::Context, at: u64) {
    ctx.data_mut(|d| d.insert_temp(path_gen_id(), at));
}

const MOMENT_PART_W: f32 = 48.0;

pub fn moment(ui: &mut egui::Ui, zone: crate::clock::Zone, id: &str, secs: &mut String) -> bool {
    use crate::clock::{self, Moment};
    let key = egui::Id::new(("faces.moment", id));
    let held: Option<(String, String, String, String)> = ui.ctx().data(|d| d.get_temp(key));
    let (mut day, mut hour, mut minute) = match held.filter(|h| h.3 == *secs) {
        Some((day, hour, minute, _)) => (day, hour, minute),
        None => match secs.trim().parse::<u64>().ok().map(|x| clock::moment_of(zone, x)) {
            Some(m) => (m.day, format!("{:02}", m.hour), format!("{:02}", m.minute)),
            None => (String::new(), "00".to_string(), "00".to_string()),
        },
    };
    let shown = (day.clone(), hour.clone(), minute.clone());
    let (h, mi) = (clock::clock_part(&hour, 23), clock::clock_part(&minute, 59));
    super::with_dates(zone, |d| {
        galeed_ui::width::then(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S1;
                let look = |bad: bool| galeed_ui::input::Look { mono: true, search: false, bad, ..Default::default() };
                galeed_ui::paint::text(ui, crate::lang::t(crate::lang::Key::MomentMinute), galeed_ui::tokens::Type::Body, galeed_ui::palette::c(galeed_ui::palette::C::Ink2));
                galeed_ui::input::field(ui, &mut minute, "00", MOMENT_PART_W, look(mi.is_none()));
                galeed_ui::paint::text(ui, crate::lang::t(crate::lang::Key::MomentHour), galeed_ui::tokens::Type::Body, galeed_ui::palette::c(galeed_ui::palette::C::Ink2));
                galeed_ui::input::field(ui, &mut hour, "00", MOMENT_PART_W, look(h.is_none()));
            },
            |ui, room| {
                ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S1;
                let unread = !day.trim().is_empty() && galeed_ui::datepick::parse(&day).is_none();
                let look = galeed_ui::input::Look { mono: true, search: false, bad: unread, ..Default::default() };
                galeed_ui::input::field(ui, &mut day, crate::lang::t(crate::lang::Key::MomentDayHint), room - galeed_ui::tokens::INPUT_H - galeed_ui::tokens::S1, look);
                let pick = galeed_ui::button::icon_key(ui, galeed_ui::icons::Glyph::Calendar, galeed_ui::tokens::INPUT_H, true, crate::lang::t(crate::lang::Key::MomentDayHint));
                galeed_ui::datepick::hang(ui, &format!("{id}-day"), &pick, &mut day, None, d.today, d.words);
            },
        );
    });
    let now = match (day.trim().is_empty(), clock::clock_part(&hour, 23), clock::clock_part(&minute, 59)) {
        (true, _, _) => String::new(),
        (false, Some(hour), Some(minute)) => clock::secs_of(zone, &Moment { day: day.clone(), hour, minute }).map_or_else(|| clock::MOMENT_UNREAD.to_string(), |x| x.to_string()),
        _ => clock::MOMENT_UNREAD.to_string(),
    };
    let touched = (day.clone(), hour.clone(), minute.clone()) != shown;
    let changed = touched && now != *secs;
    if changed {
        *secs = now;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (day, hour, minute, secs.clone())));
    changed
}

pub const ROW_CONTROL_SHARE: f32 = 0.5;

pub fn row_control<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let w = (ui.available_width() * ROW_CONTROL_SHARE).floor();
    ui.allocate_ui_with_layout(egui::vec2(w, tk::INPUT_H), egui::Layout::left_to_right(egui::Align::Center), add).inner
}

pub fn moment_control<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let word = |k: crate::lang::Key| ui.painter().layout_no_wrap(crate::lang::t(k).to_string(), galeed_ui::tokens::Type::Body.font(), egui::Color32::PLACEHOLDER).size().x;
    let parts = [super::DATE_W, tk::INPUT_H, MOMENT_PART_W, word(crate::lang::Key::MomentHour), MOMENT_PART_W, word(crate::lang::Key::MomentMinute)];
    let least = parts.iter().sum::<f32>() + galeed_ui::tokens::S1 * parts.len() as f32;
    let w = (ui.available_width() * ROW_CONTROL_SHARE).max(least).min(ui.available_width()).ceil();
    ui.allocate_ui_with_layout(egui::vec2(w, tk::INPUT_H), egui::Layout::left_to_right(egui::Align::Center), add).inner
}

pub fn days_typed(typed: &str, old: u64) -> Result<u64, crate::fault::Fault> {
    if typed.trim().is_empty() {
        return Ok(old);
    }
    crate::fault::whole_within_ceiling(typed, crate::lang::Key::DaysNotWhole)
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_common_days_tests.rs"]
mod days_tests;

#[cfg(test)]
mod moment_tests {
    #[test]
    fn drawing_a_moment_never_writes_it() {
        let ctx = galeed_ui::egui::Context::default();
        let _ = galeed_ui::fonts::install(&ctx, &galeed_ui::fonts::Found::none());
        let mut secs = "1790884845".to_string();
        for _ in 0..3 {
            let raw = galeed_ui::egui::RawInput { screen_rect: Some(galeed_ui::egui::Rect::from_min_size(galeed_ui::egui::Pos2::ZERO, galeed_ui::egui::vec2(800.0, 600.0))), ..Default::default() };
            let _ = ctx.run_ui(raw, |ui| {
                galeed_ui::egui::CentralPanel::default().show_inside(ui, |ui| {
                    assert!(!super::moment(ui, crate::clock::Zone::Utc, "w8", &mut secs), "no part touched: nothing changed");
                });
            });
        }
        assert_eq!(secs, "1790884845", "the seconds kept");
    }
}

pub fn setting<'w>(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, title: &str, edit: &mut galeed_ui::fields::SavedEdit, stored: &str, check: impl Fn(&str) -> Result<(), &'w str>) -> Option<String> {
    let words = setting_words("");
    let w = setting_w(ui.available_width(), ui, title, &words);
    fm.setting(ui, title, edit, stored, w, words, check)
}

pub fn setting_lasts(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, id: &str, title: &str, edit: &mut galeed_ui::fields::SavedEdit, stored_secs: u64) -> Option<u64> {
    use crate::window::desk::studio::CLOCK_PARTS;
    let parts = CLOCK_PARTS.map(|(_, most, unit)| (most, unit));
    let units = CLOCK_PARTS.map(|(k, _, _)| crate::lang::t(k));
    let words = setting_words("0");
    let w = setting_w(ui.available_width(), ui, title, &words);
    fm.setting_lasts(ui, id, title, edit, stored_secs, w, &parts, &units, words)
}

fn setting_words(hint: &str) -> galeed_ui::card::SettingWords<'_> {
    galeed_ui::card::SettingWords { save: crate::lang::t(crate::lang::Key::ReadNetSave), saved: crate::lang::t(crate::lang::Key::SettingSaved), unit: "", hint, key_w: SETTING_KEY_W }
}

const SETTING_KEY_W: f32 = 92.0;

pub fn setting_w(row: f32, ui: &egui::Ui, title: &str, words: &galeed_ui::card::SettingWords<'_>) -> f32 {
    const GAP: f32 = 8.0;
    let title_w = (galeed_ui::width::width_in(ui, title, galeed_ui::card::title_font()) + 16.0).max(tk::LABEL_W);
    let key = galeed_ui::button::size_of(ui, &galeed_ui::button::Key::new(words.save, button::Role::Secondary)).x.max(words.key_w);
    let unit = if words.unit.is_empty() { 0.0 } else { galeed_ui::width::width_in(ui, words.unit, Type::Note.font()) + GAP };
    let said = galeed_ui::width::width_in(ui, words.saved, Type::Small.font()) + GAP + tk::LABEL_W + 1.0;
    (row - 2.0 * tk::FORM_PAD_X - title_w - key - GAP - unit - said).floor().max(SETTING_KEY_W)
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_common_rows_tests.rs"]
mod desk_common_rows_tests;
