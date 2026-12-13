use super::addrbook::BookWrite;
use super::own::why_said;
use super::*;
use crate::addrbook::{Form, Mode};

pub(super) const REST: table::Col = table::Col::Fr(1.0);
pub(super) const COL_WHO: f32 = 80.0;

fn joined(n: &str, d: &str) -> String {
    if d.is_empty() { n.to_string() } else { crate::lang::with_detail(n, d.to_string()) }
}

pub(super) fn refusal_line(n: &str, d: &str) -> String {
    why_said(&joined(n, d))
}

pub(super) fn raw_of(n: &str, d: &str) -> String {
    joined(n, d)
}

#[derive(Default)]
pub(super) struct Keys {
    cancel: String,
    go: Vec<(String, Role, bool)>,
    left: Vec<(String, Role, bool)>,
}

fn book_field(name: &str) -> Option<&'static str> {
    match name.split_once(crate::lang::DETAIL_JOIN).map_or(name, |(h, _)| h) {
        crate::addrbook::R_LABEL => Some("label"),
        crate::addrbook::R_ADDRESS | crate::addrbook::R_NAMED | crate::addrbook::R_NOT_IN | crate::addrbook::R_VENUE => Some("address"),
        _ => None,
    }
}

fn field_on(mode: Option<&Mode>, name: &str) -> Option<&'static str> {
    book_field(name).filter(|_| matches!(mode, Some(Mode::Add | Mode::Readdress(_))))
}

impl Win {
    pub(super) fn home_skeleton(ui: &mut egui::Ui, tiles: usize) {
        let _ = tiles;
        card::card(ui, |ui| states::skeleton_lines(ui, &[0.9, 0.9, 0.6, 0.9]));
    }

    pub(super) fn sheet_head(ui: &mut egui::Ui, title: &str, sub: &str) {
        sheet::title(ui, title, sub);
    }

    pub(super) fn sheet_keys(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>) {
        Self::sheet_keys_sides(keys, cancel, go.as_slice(), &[]);
    }

    pub(super) fn sheet_keys_sides(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)], left: &[(&str, Role, bool)]) {
        *keys = Keys { cancel: cancel.to_string(), go: go.iter().map(|(l, r, on)| (l.to_string(), *r, *on)).collect(), left: left.iter().map(|(l, r, on)| (l.to_string(), *r, *on)).collect() };
    }

    pub(super) fn sheet_pick<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        let mut keys = Keys::default();
        let out = sheet::show(ctx, sheet::Spec::new(id, width), &mut keys, body, |ui, k| {
            let mut hit = None;
            for (i, (label, role, on)) in k.go.iter().enumerate() {
                if key::key(ui, label, *role, *on).clicked() {
                    hit = Some(i);
                }
            }
            let back = !k.cancel.is_empty() && key::key(ui, &k.cancel, Role::Secondary, true).clicked();
            if !k.left.is_empty() {
                let n = k.go.len();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    for (i, (label, role, on)) in k.left.iter().enumerate() {
                        if key::key(ui, label, *role, *on).clicked() {
                            hit = Some(n + i);
                        }
                    }
                });
            }
            (hit, back)
        });
        (out.body, out.foot.0, out.foot.1 || out.esc)
    }

    pub(super) fn sheet_with<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, bool, bool) {
        let (b, hit, back) = Self::sheet_pick(ctx, id, width, body);
        (b, hit == Some(0), back)
    }

    pub(super) fn own_book(&self) -> Option<crate::addrbook::Book> {
        let s = &self.shell.desk;
        let me = s.account()?;
        s.ledger.as_ref()?;
        Some(crate::addrbook::book(s, &me))
    }

    pub(super) fn own_book_none_yet(&self, ui: &mut egui::Ui, n: usize) -> bool {
        let _ = (ui, n);
        false
    }

    pub(super) fn own_book_party(&self) -> Option<String> {
        match &self.shell.desk.book_form {
            Some(Form { mode: Mode::Party(address), .. }) => Some(address.clone()),
            _ => None,
        }
    }

    pub(super) fn own_book_write(&mut self, w: BookWrite) {
        let s = &mut self.shell.desk;
        let Some(me) = s.account() else { return s.fail(crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string())) };
        let got = match w {
            BookWrite::Add { to, label } => crate::desk_action::book_add(s, me, to, label),
            BookWrite::Readdress { was, to } => crate::desk_action::book_readdress(s, me, was, to),
            BookWrite::Rename { to, label } => crate::desk_action::book_rename(s, me, to, label),
            BookWrite::Remove { to } => crate::desk_action::book_remove(s, me, to),
            BookWrite::Party { instance, label } => crate::desk_action::label_party(s, me, instance, label),
        };
        match got {
            Ok(w) => {
                if let Some((_, l)) = w.last() {
                    s.toast.say(t(if l.trim().is_empty() { Key::BookRemoved } else { Key::BookSaved }));
                }
                s.book_form = None;
                s.book_bad = None;
            }
            Err(e) => match field_on(s.book_form.as_ref().map(|f| &f.mode), &e) {
                Some(f) => s.book_bad = Some((f.to_string(), e.clone(), why_said(&e))),
                None => {
                    s.book_form = None;
                    s.book_bad = None;
                    s.fail(crate::actions::Refusal::named(e));
                }
            },
        }
    }

    pub(super) fn book_here(&self, v: crate::nav::View) -> bool {
        let s = &self.shell.desk;
        match v {
            crate::nav::View::Book => true,
            crate::nav::View::Tools => crate::window::desk::tools::book_at(s),
            _ => false,
        }
    }

    pub(super) fn book_view(&mut self, ui: &mut egui::Ui, v: crate::nav::View) {
        let page = crate::window::desk_window::page_at(crate::nav::Place::View(v, 0)).unwrap_or(crate::state::Page::Tools);
        crate::window::desk_shell::part(ui, &mut self.shell.desk, page, |ui, s| {
            if page == crate::state::Page::Tools {
                crate::window::desk::tools::show(ui, s);
            }
            if s.ledger.is_none() {
                s.read_ledger();
            }
        });
        self.addrbook_page(ui);
    }

    pub(super) fn book_turn(&mut self, ctx: &egui::Context) {
        if let Some((address, label)) = self.shell.desk.book_party.take() {
            self.party_open(&address, &label);
        }
        self.book_sheet(ctx);
    }
}

pub(super) fn book_label(s: &crate::state::Shell, address: &str) -> String {
    let a = crate::roster::written_address(address);
    s.account().and_then(|me| crate::roster::labels_now(&s.data, &me).ok()?.iter().find(|(k, _)| *k == a).map(|(_, l)| l.clone())).unwrap_or_default()
}

pub(super) fn book_name(s: &crate::state::Shell, address: &str) -> String {
    let l = book_label(s, address);
    if l.is_empty() { crate::window::desk::rail::short(address) } else { l }
}

pub(super) fn party_line(ui: &mut egui::Ui, f: &mut card::Form, s: &mut crate::state::Shell, title: &str, address: &str) {
    let label = book_label(s, address);
    if Win::party_row(ui, f, title, address, &label) {
        s.book_party = Some((address.to_string(), label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_lands_on_a_field_only_where_the_open_sheet_shows_that_field() {
        let a = "0x1111111111111111111111111111111111111111".to_string();
        let gone = crate::lang::with_detail(crate::addrbook::R_NOT_IN, &a);
        assert_eq!(field_on(Some(&Mode::Edit(a.clone())), &gone), None, "victim: one renaming an entry another route took away presses save and nothing happens");
        assert_eq!(field_on(Some(&Mode::Delete(a.clone())), &gone), None);
        assert_eq!(field_on(Some(&Mode::Party(a.clone())), crate::addrbook::R_ADDRESS), None);
        assert_eq!(field_on(Some(&Mode::Add), &crate::lang::with_detail(crate::addrbook::R_VENUE, &a)), Some("address"));
        assert_eq!(field_on(Some(&Mode::Readdress(a.clone())), crate::addrbook::R_NAMED), Some("address"));
        assert_eq!(field_on(Some(&Mode::Add), crate::addrbook::R_LABEL), Some("label"));
    }
}
