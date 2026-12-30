use crate::icons::{self, Glyph};
use crate::mark::{self, Mark};
use crate::palette::{c, Tone, C};
use crate::tokens::{self, Radius, Type};
use crate::{material, motion, paint};
use egui::{pos2, vec2, Align2, Color32, Rect, Stroke, Ui};

const ROW_TWO_H: f32 = 60.0;
const EMPTY_H: f32 = 96.0;
const PAD: f32 = 6.0;
const EDGE: f32 = tokens::ROW_INSET;
const RIGHT_GAP: f32 = 16.0;
const CHIP_GAP: f32 = 28.0;
const COL_MIN: f32 = 56.0;
const MAIN_MIN: f32 = tokens::BODY_MIN_W;
const CHEV_W: f32 = 40.0;
const HEAD_LINE: f32 = 16.0;

#[derive(Clone, Copy, Debug)]
pub struct Col<'a> {
    pub title: &'a str,
    pub sort: Option<bool>,
    pub fits: &'a [String],
    pub pill: bool,
}

impl<'a> Col<'a> {
    pub const fn new(title: &'a str) -> Col<'a> {
        Col { title, sort: None, fits: &[], pill: false }
    }

    pub const fn pill(title: &'a str) -> Col<'a> {
        Col { title, sort: None, fits: &[], pill: true }
    }

    pub const fn sortable(title: &'a str, lit: bool) -> Col<'a> {
        Col { title, sort: Some(lit), fits: &[], pill: false }
    }

    pub const fn fitting(self, fits: &'a [String]) -> Col<'a> {
        Col { fits, ..self }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Gone(String),
    Note(String),
    Small(String),
    Mono(String),
    Short(String),
    Money(String, String),
    Seq(u64),
    Two(String, String),
    Pill(Tone, String),
    Lamp(Mark, String),
    Tag(String),
    Key(String),
    Empty,
}

impl Cell {
    fn chip(&self) -> bool {
        matches!(self, Cell::Pill(..) | Cell::Tag(_) | Cell::Empty)
    }

    fn mark(&self) -> bool {
        self.chip() || matches!(self, Cell::Lamp(..))
    }

    fn fixed(&self) -> bool {
        matches!(self, Cell::Pill(..) | Cell::Tag(_) | Cell::Lamp(..) | Cell::Seq(_) | Cell::Key(_) | Cell::Mono(_) | Cell::Money(..) | Cell::Short(_))
    }
    fn words(&self) -> bool {
        matches!(self, Cell::Text(_) | Cell::Gone(_) | Cell::Two(..))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Centre,
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    x: f32,
    w: f32,
    side: Side,
    before: f32,
    after: f32,
    folded: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Need {
    main: usize,
    widths: Vec<f32>,
    keep: Vec<f32>,
    folded: Vec<bool>,
    tail: f32,
}

fn main_of(cols: usize, rows: &[Vec<Cell>]) -> usize {
    let cell = |r: &Vec<Cell>, i: usize| r.get(i).cloned().unwrap_or(Cell::Empty);
    let every = |i: usize, f: fn(&Cell) -> bool| !rows.is_empty() && rows.iter().all(|r| f(&cell(r, i))) && rows.iter().any(|r| cell(r, i) != Cell::Empty);
    (0..cols)
        .find(|i| rows.iter().any(|r| cell(r, *i).words()))
        .or_else(|| (0..cols).find(|i| !every(*i, Cell::mark)))
        .unwrap_or(0)
        .min(cols.saturating_sub(1))
}

fn sides(heads: &[Col<'_>], main: usize, rows: &[Vec<Cell>], chev: bool) -> Vec<(Side, f32, f32)> {
    let cols = heads.len();
    let chips = |i: usize| if rows.is_empty() { heads[i].pill } else { rows.iter().all(|r| r.get(i).is_none_or(Cell::chip)) && rows.iter().any(|r| r.get(i).is_some_and(|x| *x != Cell::Empty)) };
    (0..cols)
        .map(|i| {
            let first = i == 0;
            let last = i + 1 == cols && !chev;
            if i <= main {
                (Side::Left, if first { EDGE } else { PAD }, if last { EDGE } else { PAD })
            } else if chips(i) {
                (Side::Centre, CHIP_GAP, if last { EDGE } else { 0.0 })
            } else {
                (Side::Right, RIGHT_GAP, if last { EDGE } else { PAD })
            }
        })
        .collect()
}

fn ink(ui: &Ui, cell: &Cell) -> f32 {
    let w = |s: &str, t: Type| paint::galley(ui, s, t, Color32::PLACEHOLDER).size().x;
    match cell {
        Cell::Text(s) | Cell::Gone(s) | Cell::Short(s) => w(s, Type::Body),
        Cell::Note(s) => w(s, Type::Note),
        Cell::Small(s) => w(s, Type::Small),
        Cell::Mono(s) => w(s, Type::MonoSmall),
        Cell::Money(short, _) => w(short, Type::MonoSmall),
        Cell::Seq(n) => w(&format!("#{n}"), Type::MonoSmall),
        Cell::Two(a, b) => w(a, Type::Body).max(w(b, Type::Small)),
        Cell::Pill(_, s) => w(s, Type::Small) + PILL_PAD,
        Cell::Lamp(_, s) => tokens::MARK + tokens::S2 + w(s, Type::Body),
        Cell::Tag(s) => (w(s, Type::Small) + tokens::TAG_PAD).max(tokens::TAG_MIN_W),
        Cell::Key(s) => w(s, Type::Body) + KEY_PAD,
        Cell::Empty => 0.0,
    }
}

fn need_of(ui: &Ui, cols: &[Col<'_>], rows: &[Vec<Cell>], chev: bool, room: f32) -> Need {
    even(ui.ctx(), cols, rows);
    let n = cols.len();
    let main = main_of(n, rows);
    let around = sides(cols, main, rows, chev);
    let head_w = |i: usize| paint::galley(ui, cols[i].title, Type::Small, Color32::PLACEHOLDER).size().x;
    let body_w = |i: usize| rows.iter().map(|r| r.get(i).map(|x| ink(ui, x)).unwrap_or(0.0)).fold(0.0, f32::max);
    let each = |fold: bool| -> (Vec<f32>, Vec<bool>) {
        (0..n)
            .map(|i| {
                let (b, h) = (body_w(i), head_w(i));
                let words = cols[i].title.trim().contains(' ');
                let (content, folded) = if fold && words && h > b { ((h / 2.0).ceil().max(b) + 24.0, true) } else { (b.max(h), false) };
                let content = if folded { content.min(h) } else { content };
                let (_, before, after) = around[i];
                let least = if i == main { MAIN_MIN } else { COL_MIN };
                ((content + before + after).max(least).ceil(), folded)
            })
            .unzip()
    };
    let keep: Vec<f32> = (0..n)
        .map(|i| {
            let fixed = rows.iter().filter_map(|r| r.get(i)).filter(|x| x.fixed()).map(|x| ink(ui, x)).fold(0.0, f32::max);
            let head = if cols[i].title.trim().chars().count() <= SHORT_HEAD { head_w(i) } else { 0.0 };
            let (_, before, after) = around[i];
            (fixed.max(head) + before + after).ceil()
        })
        .collect();
    let tail = if chev { CHEV_W } else { 0.0 };
    let (widths, folded) = each(false);
    if widths.iter().sum::<f32>() + tail <= room {
        return Need { main, widths, keep, folded, tail };
    }
    let (widths, folded) = each(true);
    Need { main, widths, keep, folded, tail }
}

const SHORT_HEAD: usize = 4;

fn place(need: &Need, sides: &[(Side, f32, f32)], group: &[Need], room: f32) -> (Vec<Placed>, f32) {
    let n = need.widths.len();
    let left: Vec<f32> = need.widths[..need.main].to_vec();
    let right: Vec<f32> = need.widths[need.main + 1..].to_vec();
    let list: Vec<&Need> = if group.is_empty() { vec![need] } else { group.iter().collect() };
    let tail = list.iter().map(|o| o.tail).fold(need.tail, f32::max);
    let sum = |v: &[f32]| v.iter().sum::<f32>();
    let same_left = list.iter().all(|o| o.main == need.main);
    let gl: Option<Vec<f32>> = same_left.then(|| (0..need.main).map(|j| list.iter().map(|o| o.widths[j]).fold(0.0, f32::max)).collect());
    let rights = |o: &Need| o.widths[o.main + 1..].to_vec();
    let n_r = list.iter().map(|o| rights(o).len()).max().unwrap_or(0);
    let gr: Vec<f32> = (0..n_r).map(|k| list.iter().filter_map(|o| { let r = rights(o); (r.len() > k).then(|| r[r.len() - 1 - k]) }).fold(0.0, f32::max)).collect();
    let fits = |k: usize| {
        list.iter().all(|o| {
            let r = rights(o);
            let own_left = gl.clone().unwrap_or_else(|| o.widths[..o.main].to_vec());
            sum(&own_left) + o.widths[o.main] + sum(&r[..r.len().saturating_sub(k)]) + sum(&gr[..k.min(gr.len())]) + tail <= room
        })
    };
    let mut k = n_r;
    while k > 0 && !fits(k) {
        k -= 1;
    }
    let lw: Vec<f32> = gl.clone().unwrap_or(left);
    let r = right.len();
    let rw: Vec<f32> = (0..r).map(|j| { let from_end = r - 1 - j; if from_end < k { gr[from_end] } else { right[j] } }).collect();
    let filler: f32 = gr.iter().skip(r).take(k.saturating_sub(r)).sum();
    let mut main_w = room - sum(&lw) - sum(&rw) - filler - tail;
    let others = sum(&lw) + sum(&rw) + filler;
    let kept = |i: usize, w: f32| need.keep.get(i).copied().unwrap_or(0.0).min(w);
    let firm: f32 = (0..need.main).map(|i| kept(i, lw[i])).sum::<f32>() + (0..r).map(|j| kept(need.main + 1 + j, rw[j])).sum::<f32>();
    let give = others - firm;
    let squeeze = if main_w < MAIN_MIN && give > 0.0 { ((room - tail - MAIN_MIN.min(room - tail) - firm).max(0.0) / give).min(1.0) } else { 1.0 };
    let held = if firm > (room - tail).max(0.0) && firm > 0.0 { (room - tail).max(0.0) / firm } else { 1.0 };
    let narrowed = |i: usize, w: f32| if held < 1.0 { kept(i, w) * held } else { kept(i, w) + (w - kept(i, w)) * squeeze };
    if squeeze < 1.0 {
        main_w = room - tail - firm - give * squeeze;
    }
    if held < 1.0 {
        main_w = 0.0;
    }
    let mut x = 0.0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let w = if i < need.main {
            narrowed(i, lw[i])
        } else if i == need.main {
            main_w.max(0.0)
        } else {
            narrowed(i, rw[i - need.main - 1])
        };
        let (side, before, after) = sides[i];
        out.push(Placed { x, w, side, before, after, folded: need.folded.get(i).copied().unwrap_or(false) });
        x += w;
        if i == need.main {
            x += if held < 1.0 { 0.0 } else { filler * squeeze };
        }
    }
    (out, tail)
}

fn group(ui: &Ui, id: egui::Id, width: f32, need: &Need) -> Vec<Need> {
    #[derive(Clone, Default)]
    struct Book {
        frame: u64,
        now: Vec<(egui::Id, Need)>,
        last: Vec<(egui::Id, Need)>,
    }
    let key = egui::Id::new(("galeed-own-table-group", ui.layer_id(), width.round() as i64));
    let frame = ui.ctx().cumulative_frame_nr();
    let (list, settle) = ui.ctx().data_mut(|d| {
        let book = d.get_temp_mut_or_default::<Book>(key);
        if book.frame != frame {
            book.last = std::mem::take(&mut book.now);
            book.frame = frame;
        }
        book.now.retain(|(x, _)| *x != id);
        book.now.push((id, need.clone()));
        let mut list: Vec<Need> = book.last.iter().filter(|(x, _)| *x != id).map(|(_, n)| n.clone()).collect();
        list.push(need.clone());
        (list, book.last.iter().all(|(x, _)| *x != id) && !book.last.is_empty())
    });
    if settle {
        ui.ctx().request_repaint();
    }
    list
}

pub fn table(ui: &mut Ui, id: &str, cols: &[Col<'_>], rows: &[Vec<Cell>], head: bool, clickable: bool, empty: &str) -> Option<usize> {
    list(ui, id, List { cols, head, clickable, empty, wide: false, generation: generation_of(rows) }, rows.len(), |i| rows[i].clone()).row
}

pub fn stacked(ui: &mut Ui, id: &str, cols: &[Col<'_>], rows: &[Vec<Cell>], head: bool, clickable: bool, empty: &str) -> Option<usize> {
    laid(ui, id, cols, rows, head, clickable, empty, false, None).0
}

pub fn stacked_wide(ui: &mut Ui, id: &str, cols: &[Col<'_>], rows: &[Vec<Cell>], head: bool, clickable: bool, empty: &str) -> Option<usize> {
    laid(ui, id, cols, rows, head, clickable, empty, true, None).0
}

pub fn overflows(ui: &Ui, cols: &[Col<'_>], rows: &[Vec<Cell>]) -> bool {
    !rows.is_empty() && need_of(ui, cols, rows, false, f32::INFINITY).widths.iter().sum::<f32>() > ui.available_width() - 2.0 * tokens::LIST_PAD_X
}

#[allow(clippy::too_many_arguments)]
pub fn unfolding(ui: &mut Ui, id: &str, cols: &[Col<'_>], rows: &[Vec<Cell>], empty: &str, open: Option<usize>, mut inside: impl FnMut(&mut Ui, usize)) -> Option<usize> {
    laid(ui, id, cols, rows, true, true, empty, true, Some((open, &mut inside))).0
}

type Inside<'a> = (Option<usize>, &'a mut dyn FnMut(&mut Ui, usize));

const UNEVEN: &str = "galeed-own-table-uneven";

fn even(ctx: &egui::Context, cols: &[Col<'_>], rows: &[Vec<Cell>]) {
    if let Some(r) = rows.iter().find(|r| r.len() != cols.len()) {
        let said = format!("{} heads over {} cells: {}", cols.len(), r.len(), cols.iter().map(|c| c.title).collect::<Vec<_>>().join(" | "));
        ctx.data_mut(|d| {
            let all = d.get_temp_mut_or_default::<Vec<String>>(egui::Id::new(UNEVEN));
            if !all.contains(&said) {
                all.push(said);
            }
        });
    }
}

pub fn uneven(ctx: &egui::Context) -> Vec<String> {
    ctx.data(|d| d.get_temp::<Vec<String>>(egui::Id::new(UNEVEN))).unwrap_or_default()
}

const KEY_PAD: f32 = 32.0;
const KEY_H: f32 = 32.0;

#[allow(clippy::too_many_arguments)]
fn laid(ui: &mut Ui, id: &str, cols: &[Col<'_>], rows: &[Vec<Cell>], head: bool, clickable: bool, empty: &str, wide: bool, mut inside: Option<Inside<'_>>) -> (Option<usize>, Option<(usize, usize)>, Option<usize>) {
    let _folds_open = inside.is_some();
    let mut hit = None;
    let mut keyed = None;
    let mut headed = None;
    let slot = ui.painter().add(egui::Shape::Noop);
    let base = egui::Id::new(("galeed-own-table", id));
    let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(tokens::LIST_PAD_X as i8, tokens::LIST_PAD_Y as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = ui.available_width();
        let natural = if wide && !rows.is_empty() { need_of(ui, cols, rows, clickable, f32::INFINITY).widths.iter().sum::<f32>() + if clickable { CHEV_W } else { 0.0 } } else { 0.0 };
        let mut draw = |ui: &mut Ui, inner: f32| {
        let card_x = (ui.max_rect().left() - tokens::LIST_PAD_X, ui.max_rect().right() + tokens::LIST_PAD_X);
        let need = need_of(ui, cols, rows, clickable, inner);
        let around = sides(cols, need.main, rows, clickable);
        let stacked = group(ui, base, inner, &need);
        let (placed, tail) = place(&need, &around, &stacked, inner);
        let folds = placed.iter().any(|p| p.folded);
        let mut head_rule = None;
        if head && cols.iter().any(|c| !c.title.is_empty()) {
            let (rect, _) = ui.allocate_exact_size(vec2(inner, tokens::TABLE_HEAD_H), egui::Sense::hover());
            for (ci, (col, p)) in cols.iter().zip(&placed).enumerate() {
                let room = (p.w - p.before - p.after).max(1.0);
                let ink = if col.sort == Some(true) { c(C::Ink) } else { c(C::Ink2) };
                let g = if p.folded && folds { wrapped(ui, col.title, room) } else { elided(ui, col.title, Type::Small.font(), ink, room) };
                let gx = cell_x(rect.left() + p.x, p, g.size().x);
                if col.sort.is_some() {
                    let cell = Rect::from_min_size(pos2(rect.left() + p.x, rect.top()), vec2(p.w, rect.height()));
                    let resp = ui.interact(cell, base.with(("head", ci)), egui::Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        headed = Some(ci);
                    }
                }
                ui.painter().galley(pos2(gx, rect.center().y - g.size().y / 2.0), g, ink);
            }
            let y = rect.bottom() - 0.5;
            ui.painter().hline(rect.left()..=rect.right(), y, Stroke::new(1.0_f32, c(C::Line2)));
            head_rule = Some(rect.bottom());
        }
        if rows.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(inner, EMPTY_H), egui::Sense::hover());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, empty, Type::Body.font(), c(C::Ink3));
            return;
        }
        let mut rects: Vec<(Rect, bool)> = Vec::with_capacity(rows.len());
        let last_i = rows.len() - 1;
        for (i, row) in rows.iter().enumerate() {
            let h = if row.iter().any(|x| matches!(x, Cell::Two(..))) { ROW_TWO_H } else { tokens::ROW_H };
            let (rect, resp) = ui.allocate_exact_size(vec2(inner, h), if clickable { egui::Sense::click() } else { egui::Sense::hover() });
            let hovered = resp.hovered() && clickable;
            let k = motion::flag(ui.ctx(), base.with(("hover", i)), hovered, tokens::FAST);
            if k > 0.0 {
                let fill = if resp.is_pointer_button_down_on() { c(C::Press) } else { c(C::Hover) };
                let (block, corners, _) = crate::table::lit_block(card_x, rect, head_rule.filter(|_| i == 0), i == 0, i == last_i && inside.as_ref().is_none_or(|(open, _)| *open != Some(i)));
                ui.painter().rect_filled(block, corners, fill.gamma_multiply(k));
            }
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            for (ci, (p, cell)) in placed.iter().zip(row).enumerate() {
                let cr = Rect::from_min_size(pos2(rect.left() + p.x + p.before, rect.top()), vec2((p.w - p.before - p.after).max(1.0), rect.height()));
                if let Cell::Key(words) = cell {
                    let w = (ink(ui, cell)).min(cr.width());
                    let x = match p.side {
                        Side::Left => cr.left(),
                        Side::Right => cr.right() - w,
                        Side::Centre => cr.center().x - w / 2.0,
                    };
                    let kr = Rect::from_min_size(pos2(x, cr.center().y - KEY_H / 2.0), vec2(w, KEY_H));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(kr).id_salt(base.with(("key", i, ci))));
                    if crate::button::key(&mut child, words, crate::button::Role::Secondary, true).clicked() {
                        keyed = Some((i, ci));
                    }
                    continue;
                }
                paint_cell(ui, base.with(("cell", i)), cr, cell, p.side);
            }
            if let (true, Some((open, _))) = (tail > 0.0, &inside) {
                let turned = motion::flag(ui.ctx(), base.with(("open", i)), *open == Some(i), tokens::FAST);
                let a = Rect::from_center_size(pos2(rect.right() - EDGE - 6.0, rect.center().y), vec2(12.0, 12.0));
                icons::draw_glyph_turned(ui.painter(), Glyph::Chev, a, c(C::Ink3), turned * std::f32::consts::FRAC_PI_2);
            } else if clickable && k > 0.0 && tail > 0.0 {
                let a = Rect::from_center_size(pos2(rect.right() - EDGE - 6.0 + 2.0 * k, rect.center().y), vec2(12.0, 12.0));
                icons::draw_glyph(ui.painter(), Glyph::Chev, a, c(C::Ink3).gamma_multiply(k));
            }
            if resp.clicked() && clickable && keyed.map(|(r, _)| r) != Some(i) {
                hit = Some(i);
            }
            rects.push((rect, resp.hovered()));
            if let Some((_, draw)) = inside.as_mut().filter(|(open, _)| *open == Some(i)) {
                egui::Frame::new().inner_margin(egui::Margin { left: EDGE as i8, right: EDGE as i8, top: tokens::S2 as i8, bottom: tokens::S3 as i8 }).show(ui, |ui| draw(ui, i));
            }
        }
        for w in rects.windows(2) {
            if (w[0].1 || w[1].1) && clickable {
                continue;
            }
            ui.painter().hline(w[1].0.left()..=w[1].0.right(), w[1].0.top(), Stroke::new(1.0_f32, c(C::Line2)));
        }
        };
        if natural > room {
            crate::scroll::nested(ui, egui::ScrollArea::horizontal().id_salt(base.with("wide")), |ui| {
                ui.set_min_width(natural);
                draw(ui, natural);
            });
        } else {
            draw(ui, room);
        }
    });
    ui.painter().set(slot, egui::Shape::Vec(material::shapes(r.response.rect, Radius::Card, material::Level::Card, 0.0)));
    (hit, keyed, headed)
}

fn cell_x(left: f32, p: &Placed, w: f32) -> f32 {
    let room = (p.w - p.before - p.after).max(0.0);
    match p.side {
        Side::Left => left + p.before,
        Side::Right => left + p.before + (room - w).max(0.0),
        Side::Centre => left + p.before + ((room - w) / 2.0).max(0.0),
    }
}

fn elided(ui: &Ui, s: &str, font: egui::FontId, colour: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_string(), font, colour);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    ui.painter().layout_job(job)
}

fn wrapped(ui: &Ui, s: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), Type::Small.font(), c(C::Ink2), width.max(1.0));
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 2, break_anywhere: false, overflow_character: Some('\u{2026}') };
    if let Some(s) = job.sections.first_mut() {
        s.format.line_height = Some(HEAD_LINE);
    }
    ui.painter().layout_job(job)
}

fn paint_cell(ui: &mut Ui, id: egui::Id, r: Rect, cell: &Cell, side: Side) {
    let place = |w: f32| match side {
        Side::Left => r.left(),
        Side::Right => r.right() - w.min(r.width()),
        Side::Centre => r.center().x - w.min(r.width()) / 2.0,
    };
    let one = |ui: &Ui, s: &str, t: Type, colour: Color32| {
        let g = elided(ui, s, t.font(), colour, r.width());
        let pos = pos2(place(g.size().x), r.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, colour);
    };
    match cell {
        Cell::Text(s) | Cell::Short(s) => one(ui, s, Type::Body, c(C::Ink)),
        Cell::Gone(s) => {
            let g = elided(ui, s, Type::Body.font(), c(C::Ink3), r.width());
            let w = g.size().x;
            let pos = pos2(place(w), r.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, c(C::Ink3));
            ui.painter().hline(pos.x..=(pos.x + w), r.center().y, Stroke::new(1.0_f32, c(C::Ink3)));
        }
        Cell::Note(s) => one(ui, s, Type::Note, c(C::Ink2)),
        Cell::Small(s) => one(ui, s, Type::Small, c(C::Ink3)),
        Cell::Mono(s) => one(ui, s, Type::MonoSmall, c(C::Ink3)),
        Cell::Money(short, full) => {
            one(ui, short, Type::MonoSmall, c(C::Ink3));
            if short != full {
                let _ = crate::layer::tip(ui.interact(r, id.with(("money", full.as_str())), egui::Sense::hover()), egui::RichText::new(full).font(Type::MonoSmall.font()));
            }
        }
        Cell::Seq(n) => one(ui, &format!("#{n}"), Type::MonoSmall, c(C::Ink3)),
        Cell::Two(a, b) => {
            let g1 = elided(ui, a, Type::Body.font(), c(C::Ink), r.width());
            let g2 = elided(ui, b, Type::Small.font(), c(C::Ink3), r.width());
            let y = r.center().y - (g1.size().y + g2.size().y) / 2.0;
            let (p1, p2) = (pos2(place(g1.size().x), y), pos2(place(g2.size().x), y + g1.size().y));
            ui.painter().galley(p1, g1, c(C::Ink));
            ui.painter().galley(p2, g2, c(C::Ink3));
        }
        Cell::Pill(tone, s) => {
            let layout = match side {
                Side::Left => egui::Layout::left_to_right(egui::Align::Center),
                Side::Right => egui::Layout::right_to_left(egui::Align::Center),
                Side::Centre => egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            };
            let w = paint::galley(ui, s, Type::Small, Color32::PLACEHOLDER).size().x + 20.0;
            let at = Rect::from_min_size(pos2(place(w), r.top()), vec2(w.min(r.width()), r.height()));
            let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(if side == Side::Centre { at } else { r }).layout(layout));
            let _ = mark::pill(&mut cu, s, *tone);
        }
        Cell::Lamp(m, s) => {
            let words = paint::galley(ui, s, Type::Body, c(C::Ink)).size().x.min((r.width() - tokens::MARK - tokens::S2).max(1.0));
            let (mark_x, words_x) = match side {
                Side::Left => (r.left(), r.left() + tokens::MARK + tokens::S2),
                _ => {
                    let total = words + tokens::S2 + tokens::MARK;
                    let start = place(total);
                    (start + words + tokens::S2, start)
                }
            };
            mark::paint_mark(ui.ctx(), ui.painter(), pos2(mark_x + tokens::MARK / 2.0, r.center().y), *m, tokens::MARK);
            paint::at(ui.painter(), ui, pos2(words_x, r.center().y), Align2::LEFT_CENTER, s, Type::Body, c(C::Ink), words.max(1.0));
        }
        Cell::Tag(s) => {
            let g = paint::galley(ui, s, Type::Small, c(C::Ink2));
            let w = (g.size().x + tokens::TAG_PAD).max(tokens::TAG_MIN_W).min(r.width());
            let tr = Rect::from_min_size(pos2(place(w), r.center().y - tokens::TAG_H / 2.0), vec2(w, tokens::TAG_H));
            mark::paint_tag(ui.painter(), tr, g);
        }
        Cell::Key(_) | Cell::Empty => {}
    }
}








const PILL_PAD: f32 = 20.0;








const SAMPLE: usize = 16;
const AUTO_MAX: f32 = 420.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed {
    pub row: Option<usize>,
    pub key: Option<(usize, usize)>,
    pub head: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub struct List<'a> {
    pub cols: &'a [Col<'a>],
    pub head: bool,
    pub clickable: bool,
    pub empty: &'a str,
    pub wide: bool,
    pub generation: u64,
}

pub fn list(ui: &mut Ui, id: &str, l: List<'_>, n: usize, mut row: impl FnMut(usize) -> Vec<Cell>) -> Pressed {
    use crate::table as fam;
    let sample: Vec<Vec<Cell>> = (0..n.min(SAMPLE)).map(&mut row).collect();
    let main = main_of(l.cols.len(), &sample);
    let cols: Vec<fam::Column> = l
        .cols
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let fit = fit_of(ui, c.fits);
            fam::Column { head: c.title, width: if i == main { fam::Col::Fr(1.0) } else { fam::Col::Auto { min: fit, max: AUTO_MAX.max(fit) } }, right: i > main }
        })
        .collect();
    let sortable: Vec<usize> = l.cols.iter().enumerate().filter(|(_, c)| c.sort.is_some()).map(|(i, _)| i).collect();
    let sorted = l.cols.iter().position(|c| c.sort == Some(true));
    let mut spec = fam::Spec::new(&cols, l.generation).head(l.head).empty(l.empty).sort(&sortable, sorted);
    if l.wide {
        spec = spec.wide();
    }
    let hit = fam::table_with(ui, id, spec, n, |i| family_row(row(i), l.clickable, main));
    Pressed { row: hit.clicked, key: hit.key, head: hit.head }
}

fn fit_of(ui: &Ui, fits: &[String]) -> f32 {
    fits.iter().map(|s| paint::galley(ui, s, Type::Body, Color32::PLACEHOLDER).size().x).fold(COL_MIN, f32::max).ceil()
}

fn family_row(cells: Vec<Cell>, click: bool, main: usize) -> crate::table::Row {
    use crate::table::Cell as F;
    let gone = cells.iter().any(|c| matches!(c, Cell::Gone(_)));
    let cells = cells
        .into_iter()
        .enumerate()
        .map(|(i, c)| match c {
            Cell::Text(s) if i > main && !gone => F::Short(s),
            Cell::Text(s) | Cell::Gone(s) => F::Text(s),
            Cell::Note(s) => F::Note(s),
            Cell::Small(s) => F::Small(s),
            Cell::Mono(s) => F::Mono(s),
            Cell::Short(s) => F::Short(s),
            Cell::Money(shown, whole) => F::Amount(crate::layer::Amount::new(shown, whole)),
            Cell::Seq(n) => F::Seq(n),
            Cell::Two(a, b) => F::Two(a, b),
            Cell::Pill(tone, s) => F::Pill(s, tone),
            Cell::Lamp(m, s) => F::Lamp(m, s),
            Cell::Tag(s) => F::Tag(s),
            Cell::Key(s) => F::Key(s),
            Cell::Empty => F::Empty,
        })
        .collect();
    crate::table::Row { cells, click, gone, on: false }
}

pub fn generation_of(rows: &[Vec<Cell>]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rows.len().hash(&mut h);
    for r in rows {
        r.len().hash(&mut h);
        for c in r {
            match c {
                Cell::Text(s) | Cell::Gone(s) | Cell::Note(s) | Cell::Small(s) | Cell::Mono(s) | Cell::Short(s) | Cell::Tag(s) | Cell::Key(s) => s.hash(&mut h),
                Cell::Money(a, b) | Cell::Two(a, b) => (a, b).hash(&mut h),
                Cell::Seq(n) => n.hash(&mut h),
                Cell::Pill(_, s) | Cell::Lamp(_, s) => s.hash(&mut h),
                Cell::Empty => 0u8.hash(&mut h),
            }
        }
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(widths: &[f32], main: usize, tail: f32) -> Need {
        Need { main, widths: widths.to_vec(), keep: vec![0.0; widths.len()], folded: vec![false; widths.len()], tail }
    }

    fn sides_n(n: usize, main: usize) -> Vec<(Side, f32, f32)> {
        (0..n).map(|i| if i <= main { (Side::Left, PAD, PAD) } else { (Side::Right, RIGHT_GAP, PAD) }).collect()
    }

    #[test]
    fn a_moving_column_fits_its_states_and_its_words_keep_their_heads_side() {
        use crate::table::Cell as F;
        let row = family_row(vec![Cell::Text("member".into()), Cell::Text("Not audited".into())], false, 0);
        assert!(matches!(&row.cells[0], F::Text(_)) && matches!(&row.cells[1], F::Short(_)), "main flush left, after it flush right with its head");
        let gone = family_row(vec![Cell::Gone("member".into()), Cell::Text("Not audited".into())], false, 0);
        assert!(matches!(&gone.cells[1], F::Text(_)), "a gone row keeps its strike");
        let ctx = egui::Context::default();
        let mut fit = 0.0;
        let mut widest = 0.0_f32;
        let states: Vec<String> = ["Not audited", "Auditing", "Unproven", "—"].iter().map(|s| s.to_string()).collect();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                fit = fit_of(ui, &states);
                widest = states.iter().map(|s| paint::galley(ui, s, Type::Body, Color32::PLACEHOLDER).size().x).fold(0.0, f32::max);
            });
        });
        assert!(fit <= widest.max(COL_MIN).ceil() && fit >= widest, "as wide as the widest state, no wider: {fit} {widest}");
    }

    #[test]
    fn the_main_column_is_the_first_that_holds_words() {
        let rows = vec![vec![Cell::Seq(3), Cell::Tag("Amanah".into()), Cell::Text("a covenant".into()), Cell::Mono("2026-10-23".into())]];
        assert_eq!(main_of(4, &rows), 2);
        let marks = vec![vec![Cell::Pill(Tone::Ok, "ok".into()), Cell::Mono("1".into())]];
        assert_eq!(main_of(2, &marks), 1, "no words: the first that is not a column of marks");
        assert_eq!(main_of(3, &[]), 0, "no rows: the first");
    }

    #[test]
    fn columns_after_the_main_one_sit_right_and_chips_centre() {
        let rows = vec![vec![Cell::Seq(1), Cell::Text("x".into()), Cell::Pill(Tone::Ok, "ok".into()), Cell::Mono("t".into())]];
        let s = sides(&[Col::new(""); 4], 1, &rows, true);
        assert_eq!(s.iter().map(|x| x.0).collect::<Vec<_>>(), vec![Side::Left, Side::Left, Side::Centre, Side::Right]);
        assert_eq!((s[2].1, s[2].2), (CHIP_GAP, 0.0), "a chip column: 28 before, nothing after");
        assert_eq!(s[3].1, RIGHT_GAP, "flush right: 16 before");
        assert_eq!(s[0].1, EDGE, "the row's first column starts at the row's inset");
    }

    #[test]
    fn the_main_column_takes_what_is_left() {
        let n = need(&[56.0, 120.0, 90.0], 1, CHEV_W);
        let (p, tail) = place(&n, &sides_n(3, 1), &[], 600.0);
        assert_eq!(tail, CHEV_W);
        assert!((p[1].w - (600.0 - 56.0 - 90.0 - CHEV_W)).abs() < 0.01, "{p:?}");
        assert!((p[2].x + p[2].w - (600.0 - CHEV_W)).abs() < 0.01, "the last column ends where the chevron column starts");
    }

    #[test]
    fn stacked_tables_share_their_right_block_from_the_end() {
        let a = need(&[100.0, 120.0, 80.0, 70.0], 0, 0.0);
        let b = need(&[100.0, 120.0, 90.0], 0, 0.0);
        let group = vec![a.clone(), b.clone()];
        let (pa, _) = place(&a, &sides_n(4, 0), &group, 700.0);
        let (pb, _) = place(&b, &sides_n(3, 0), &group, 700.0);
        let end = |p: &Placed| p.x + p.w;
        assert!((end(&pa[3]) - end(&pb[2])).abs() < 0.01 && (pa[3].w - pb[2].w).abs() < 0.01, "the last columns share one width and end: {pa:?} {pb:?}");
        assert!((pb[2].x - pa[3].x).abs() < 0.01, "and start together");
    }

    #[test]
    fn nothing_passes_the_edge() {
        let n = need(&[200.0, 120.0, 200.0], 1, 0.0);
        let (p, _) = place(&n, &sides_n(3, 1), &[], 300.0);
        let end = p.iter().map(|x| x.x + x.w).fold(0.0_f32, f32::max);
        assert!(end <= 300.0 + 0.01, "{p:?}");
    }

    #[test]
    fn a_short_address_a_time_and_a_pill_keep_their_width() {
        let row = [Cell::Text("Report".into()), Cell::Short("0xf986…2a1b".into()), Cell::Note("a long case name".into()), Cell::Mono("2026-11-17 00:25".into()), Cell::Pill(Tone::Ok, "Checked".into())];
        assert_eq!(row.iter().map(Cell::fixed).collect::<Vec<_>>(), vec![false, true, false, true, true], "定长:短写地址、时刻、药丸");
        let mut n = need(&[150.0, 110.0, 220.0, 130.0, 90.0], 0, 0.0);
        n.keep = vec![0.0, 110.0, 0.0, 130.0, 90.0];
        let (p, _) = place(&n, &sides_n(5, 0), &[], 500.0);
        assert!((p[1].w - 110.0).abs() < 0.01 && (p[3].w - 130.0).abs() < 0.01 && (p[4].w - 90.0).abs() < 0.01, "地址、时刻、药丸保宽:{p:?}");
        assert!(p[2].w < 220.0, "案件名先让:{p:?}");
        let (p, _) = place(&n, &sides_n(5, 0), &[], 250.0);
        let end = p.iter().map(|x| x.x + x.w).fold(0.0_f32, f32::max);
        assert!(end <= 250.0 + 0.01, "定长加起来超宽也不过边:{p:?}");
        assert!(p[0].w.abs() < 0.01 && p[2].w.abs() < 0.01, "自由文字与主列让尽:{p:?}");
        assert!((p[1].w / 110.0 - p[3].w / 130.0).abs() < 0.001 && p[1].w < 110.0, "定长各格同比收:{p:?}");
    }


    #[test]
    fn short_of_room_only_what_can_narrow_does() {
        let mut n = need(&[200.0, 120.0, 90.0], 1, 0.0);
        n.keep = vec![40.0, 0.0, 90.0];
        let (p, _) = place(&n, &sides_n(3, 1), &[], 300.0);
        assert!((p[2].w - 90.0).abs() < 0.01, "the pill column keeps its width: {p:?}");
        assert!(p[0].w < 200.0 && p[0].w >= 40.0, "the long column narrows, not past what it keeps: {p:?}");
        assert!((p[1].w - MAIN_MIN).abs() < 0.01, "the main column keeps its least while words can give: {p:?}");
        let (p, _) = place(&n, &sides_n(3, 1), &[], 150.0);
        assert!((p[2].w - 90.0).abs() < 0.01 && (p[0].w - 40.0).abs() < 0.01, "past the words, what is kept stays: {p:?}");
        let end = p.iter().map(|x| x.x + x.w).fold(0.0_f32, f32::max);
        assert!(end <= 150.0 + 0.01, "{p:?}");
    }
}
