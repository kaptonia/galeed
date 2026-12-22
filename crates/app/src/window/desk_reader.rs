use crate::desk_nav::Frame;
use crate::governing::{self, Governing, Opened};
use crate::lang::{fill1, t, Key};
use crate::state::Shell;
use galeed_ui::own::table::{Cell, Col};

fn seat_word(seat: u64) -> String {
    fill1(Key::CasesDetailSeatN, &seat.to_string())
}

type Stamp = (String, String, Vec<(u64, String)>, Vec<(String, String, u64)>);

thread_local! {
    static SEEN: std::cell::RefCell<Option<(Stamp, Vec<Governing>, Vec<governing::Pack>)>> = const { std::cell::RefCell::new(None) };
}

fn seen_case(s: &Shell, venue: &str, case_id: &str) -> (Vec<Governing>, Vec<governing::Pack>) {
    let Some(me) = s.account() else { return (Vec::new(), Vec::new()) };
    let seats = governing::seats_of(&s.seats, venue, case_id);
    let book: Vec<(String, String, u64)> = crate::dossier::registered(&s.data, &me).into_iter().filter(|(c, _, _)| c.eq_ignore_ascii_case(case_id)).collect();
    let stamp: Stamp = (venue.to_string(), case_id.to_string(), seats.clone(), book);
    SEEN.with(|c| {
        if let Some((k, g, p)) = c.borrow().as_ref().filter(|(k, _, _)| *k == stamp) {
            let _ = k;
            return (g.clone(), p.clone());
        }
        let g = governing::of_case(&s.data, &me, venue, case_id, &seats);
        let p = governing::case_packs(&s.data, &me, venue, case_id);
        *c.borrow_mut() = Some((stamp, g.clone(), p.clone()));
        (g, p)
    })
}

pub fn governing_of(s: &Shell, venue: &str, case_id: &str) -> Vec<Governing> {
    seen_case(s, venue, case_id).0
}

pub fn governing_section(ui: &mut egui::Ui, s: &Shell, venue: &str, case_id: &str) {
    let rows = governing_of(s, venue, case_id);
    if rows.is_empty() {
        return;
    }
    crate::window::desk::common::section(ui, t(Key::GovTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for g in &rows {
                fm.key(("governing", g.seat));
                let title = seat_word(g.seat);
                let _ = fm.row_with(ui, None, &title, &g.terms_hash, galeed_ui::card::Value::None, |ui| match &g.file {
                    Some((_, name)) => {
                        let _ = galeed_ui::mark::pill(ui, t(Key::ReviewLineageMatch), galeed_ui::palette::Tone::Ok);
                        galeed_ui::paint::text(ui, name, galeed_ui::tokens::Type::Small, galeed_ui::palette::c(galeed_ui::palette::C::Ink2));
                    }
                    None => {
                        let _ = galeed_ui::mark::pill(ui, t(Key::GovNotReceived), galeed_ui::palette::Tone::Grey);
                    }
                });
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

pub fn tag_fits() -> Vec<String> {
    [fill1(Key::GovOfSeat, "00"), t(Key::VerdictKit).to_string()].into_iter().map(|x| format!("{x}  ")).collect()
}

pub fn file_cols(fits: &[String]) -> [Col<'_>; 3] {
    [Col::new(t(Key::U3File)), Col::new("SHA-256"), Col::new("").fitting(fits)]
}

pub fn file_cells(r: &crate::dossier::FileCheck, g: &[Governing], manifest: &str) -> Vec<Cell> {
    let name = if r.produced { Cell::Text(r.name.clone()) } else { Cell::Gone(r.name.clone()) };
    let sha = r.sha256.clone().map_or(Cell::Empty, Cell::Short);
    let tag = match governing::seat_for(g, manifest, &r.name) {
        Some(seat) => Cell::Tag(fill1(Key::GovOfSeat, &seat.to_string())),
        None if r.kit => Cell::Tag(t(Key::VerdictKit).to_string()),
        None => Cell::Empty,
    };
    vec![name, sha, tag]
}

fn saved_row(ui: &mut egui::Ui, s: &mut Shell, case_id: &str, manifest: &str, name: &str) {
    let saved = s.reader_saved.clone().filter(|(m, n, _)| m == manifest && n == name).map(|(_, _, got)| got);
    let who = egui::Id::new(("reader.save", manifest, name));
    let room = ui.available_width() * 0.6;
    let (save, reveal) = galeed_ui::card::form(ui, |ui, fm| match &saved {
        Some(Ok(at)) => {
            let shown = galeed_ui::width::elide_mid(ui, &at.display().to_string(), galeed_ui::tokens::Type::Note.font(), room);
            (false, fm.go(ui, t(Key::ReaderReveal), &shown, true, "").clicked())
        }
        _ => (fm.go(ui, t(Key::ReaderSaveTo), name, true, "").clicked(), false),
    });
    if reveal {
        if let Some(Ok(at)) = &saved {
            if !galeed_os::reveal(at) {
                s.fail(crate::actions::Refusal::named(governing::R_UNSAVED.to_string()));
            }
        }
    }
    if let Some(dir) = crate::window::desk::common::pick_at(ui.ctx(), who, save.then_some(crate::platform::Pick::Folder)).filter(|d| !d.is_empty()) {
        let got = match s.account() {
            Some(me) => governing::save_file(&s.data, &me, case_id, manifest, name, std::path::Path::new(&dir)).map_err(str::to_string),
            None => Err(governing::R_GONE.to_string()),
        };
        s.reader_saved = Some((manifest.to_string(), name.to_string(), got));
    }
    if let Some(Err(why)) = saved {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", &why);
    }
}

fn opened_view(ui: &mut egui::Ui, got: &Result<Opened, String>) {
    match got {
        Ok(Opened::Markdown(md)) => {
            galeed_ui::card::card(ui, |ui| galeed_ui::own::mdedit::md_view(ui, md));
        }
        Ok(Opened::Text(text)) => {
            galeed_ui::card::card(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace()).wrap());
            });
        }
        Ok(Opened::Elsewhere) => {}
        Err(why) => super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why),
    }
}

pub fn checked_name(s: &Shell, case_id: &str) -> String {
    s.terms_checked.as_ref().filter(|_| s.terms_path == case_id).and_then(|(p, _)| std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default()
}

pub fn terms_section(ui: &mut egui::Ui, s: &mut Shell, venue: &str, case_id: &str, ask: bool) {
    let who = egui::Id::new(("reader.terms-check", case_id.to_string()));
    if let Some(picked) = crate::window::desk::common::pick_at(ui.ctx(), who, ask.then_some(crate::platform::Pick::File)).filter(|p| !p.is_empty()) {
        let seats = governing::seats_of(&s.seats, venue, case_id);
        let got = governing::check_path(&picked, &seats);
        s.terms_path = case_id.to_string();
        s.terms_checked = Some((picked, got));
    }
    let Some((_, got)) = s.terms_checked.clone().filter(|_| s.terms_path == case_id) else { return };
    match got {
        Ok((seat, shown)) => {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::ReviewLineageMatch), galeed_ui::card::Show::Pill(&fill1(Key::GovOfSeat, &seat.to_string()), galeed_ui::palette::Tone::Ok));
            });
            if matches!(shown, Ok(Opened::Markdown(_) | Opened::Text(_))) {
                ui.add_space(galeed_ui::tokens::CARD_GAP);
                opened_view(ui, &shown);
            }
        }
        Err(why) => super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", &why),
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

pub fn reader(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    let Some(i) = (0..s.seats.len()).find(|i| crate::verdict::Pick::of(&s.seats[*i], s.seat_items.get(*i)).key() == key) else {
        return crate::window::desk::gone(ui);
    };
    let x = s.seats[i].clone();
    let venue = crate::verdict::Pick::of(&x, s.seat_items.get(i)).at.to_ascii_lowercase();
    let Some(me) = s.account() else { return crate::window::desk::gone(ui) };
    galeed_ui::card::hero(ui, t(Key::ReaderOpen), &seat_word(x.seat), false, &[]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let (g, packs) = seen_case(s, &venue, &x.case_id);
    if packs.is_empty() {
        galeed_ui::card::form(ui, |ui, fm| fm.note(ui, t(Key::ReaderNoPacks)));
        return;
    }
    let fits = tag_fits();
    let cols = file_cols(&fits);
    let mut open: Option<(String, String)> = None;
    let here = crate::window::desk::chat::Here { key: key.to_string(), chain: s.seat_items.get(i).map_or(0, |it| it.chain_id), venue: venue.clone(), case: x.case_id.clone(), seat: x.seat };
    if let Some(owner) = crate::window::desk::chat::owner(s) {
        crate::window::desk::store::load(s, &here, &owner);
    }
    let named = crate::window::desk::store::shown(s, key).unwrap_or_default();
    for p in &packs {
        let generation = crate::window::desk::common::gen_of(s, (&p.manifest, p.files.len()));
        let title = named.iter().find(|r| r.manifest.eq_ignore_ascii_case(&p.manifest)).map_or_else(|| p.manifest.clone(), |r| format!("{}{}{}", crate::exhibits::code_of(r), crate::verdict::LABEL_SEP, crate::window::desk::chat::short(&p.manifest)));
        crate::window::desk::common::section(ui, &title, "", |ui| {
            let pressed = crate::window::desk::common::rows(ui, &format!("reader.{}", p.manifest), &cols, true, true, t(Key::U3AuditChipNever), generation, p.files.len(), |r| file_cells(&p.files[r], &g, &p.manifest));
            if let Some(r) = pressed.row {
                open = p.files.get(r).map(|f| (p.manifest.clone(), f.name.clone()));
            }
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if let Some((manifest, name)) = open {
        let got = governing::open_file(&s.data, &me, &x.case_id, &manifest, &name).map_err(str::to_string);
        s.reader_open = Some((manifest, name, got));
    }
    if let Some((manifest, name, got)) = s.reader_open.clone() {
        crate::window::desk::common::section(ui, &name, "", |ui| {
            if matches!(got, Ok(Opened::Elsewhere)) {
                saved_row(ui, s, &x.case_id, &manifest, &name);
            } else {
                opened_view(ui, &got);
            }
        });
    }
}

pub fn open_reader(s: &mut Shell, key: &str) {
    s.reader_open = None;
    s.reader_saved = None;
    s.push(Frame::CaseReader(key.to_string()));
}
