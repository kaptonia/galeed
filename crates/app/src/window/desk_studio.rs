use galeed_ui::palette::{c, C};
use crate::amanah::{self, Draft, Form, Quote};
use crate::lang::{t, fill1, Key};
use crate::state::Shell;
use crate::work::Signing;
use galeed_ui::mark::Mark;
use galeed_ui::own::table::{Cell, Col};

pub const TABS: [Key; 5] = [Key::StudioAcceptanceTitle, Key::PrecedentVenue, Key::GuildTabFees, Key::StudioTabText, Key::StudioPublishGo];
pub(crate) const CHANGED_OF: [usize; 5] = [0, 1, 2, 4, 6];

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    if s.draft.is_none() {
        s.read_studio();
    }
    let inner = matches!(s.nav.top(crate::state::Page::Studio), Some(crate::desk_nav::Frame::Venue(_)));
    let hit = head_keys(ui, s, inner, s.studio_tab == 1 && s.venue_new.open);
    if hit == Some(1) {
        s.scroll.open = true;
    }
    if let Some(why) = s.cross_said() {
        if crate::amanah::cross_notice(why) {
            crate::window::desk::common::notice(ui, &super::said(why));
        } else {
            let owed = (s.cross.owed && !s.worker.busy()).then(|| t(Key::StudioDocRepublish));
            if crate::window::desk::common::banner(ui, true, &super::said(why), owed) {
                ask_to_sign(s, crate::state::SignAsked::Document);
            }
        }
    }
    sign_confirm(ui.ctx(), s, crate::state::SignAsked::Document);
    let Some(mut draft) = s.draft.clone() else {
        match s.draft_unread {
            Some(crate::amanah::Unread::NoHome) => {
                let role = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == s.seat).unwrap_or(crate::roles::Role::Judge);
                let step = t(crate::nav::Step::Genesis.title_for(role));
                if crate::window::desk::common::banner(ui, false, t(Key::StudioNoHome), Some(step)) {
                    s.go_wanted = Some(crate::state::Go::SetUp);
                }
            }
            Some(crate::amanah::Unread::Unreadable) => {
                super::fault(ui, super::Unread::headed(Key::StudioDraftUnread, &crate::actions::Refusal::named(crate::amanah::DRAFT_UNREAD.to_string())));
                galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::SetNotRead));
            }
            Some(crate::amanah::Unread::Format) => {
                super::fault(ui, super::Unread::headed(Key::StudioDraftUnreadable, &crate::actions::Refusal::named(crate::amanah::DRAFT_UNREADABLE.to_string())));
                galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::SetNotRead));
            }
            None => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::SetNotRead)),
        }
        return;
    };
    match s.nav.top(crate::state::Page::Studio).cloned() {
        Some(crate::desk_nav::Frame::Covenant(entry)) => return crate::window::desk::covpages::covenant(ui, s, &entry),
        Some(crate::desk_nav::Frame::QuoteOf(which)) => return crate::window::desk::covpages::quote(ui, s, &which),
        _ => {}
    }
    let venue = match s.nav.top(crate::state::Page::Studio) {
        Some(crate::desk_nav::Frame::Venue(key)) => Some(key.clone()),
        _ => None,
    };
    if venue.is_none() {
        s.venue_edit = None;
    }
    let mut venues_save = false;
    if let Some(key) = venue {
        match venue_page(ui, s, &mut draft, &key) {
            VenueAct::Save => venues_save = true,
            VenueAct::Drop(i) => drop_saved(s, &mut draft, i, |s, d| s.draft = Some(d.clone())),
            VenueAct::None => {}
        }
    } else {
        tabs(ui, s);
        match s.studio_tab {
            0 => acceptance_tab(ui, s, &mut draft),
            1 => venues_save = venues_tab(ui, s, &mut draft),
            2 => {
                let kept = s.draft_kept.clone();
                fees_tab(ui, s, &mut draft, kept.as_ref());
            }
            3 => text_tab(ui, s, &mut draft),
            _ => publish_tab(ui, s, &draft),
        }
    }
    if hit == Some(0) || venues_save {
        quotes_across(&s.data, &mut draft, &home_set(s, s.seat_chain().unwrap_or(0)));
    }
    draft = draft.by_acceptance().draft;
    s.draft = Some(draft.clone());
    if hit == Some(0) || venues_save {
        s.save_draft_then(Some(ui.ctx()), Box::new(|s, got| if let Err(r) = got { s.fail(r) }));
    }
    if s.scroll.open {
        let judge = s.key().map(str::to_string).unwrap_or_default();
        let heads = amanah::ScrollHeads {
            judge: t(Key::IdSeatAuthor),
            venues: t(Key::StudioScrollVenues),
            fees: t(Key::GuildTabFees),
            data: t(Key::StudioTabData),
            verifiers: t(Key::IdSeatVerifier),
            text: t(Key::StudioTabText),
            digest: t(Key::StudioScrollDigest),
        };
        let (text, raw): (Vec<_>, Vec<_>) = draft.scroll(&judge, &heads).into_iter().partition(|(h, _)| h == heads.text);
        let body = draft.body();
        let verifiers = if draft.bench.trim().is_empty() { draft.verifiers.clone() } else { vec![draft.bench.trim().to_string()] };
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let shown = super::covpages::Preview {
            text: text.into_iter().map(|(_, b)| b).collect(),
            venues: super::covpages::venue_lines(&labels, &body, galeed_cli::names::TRACK_PERSONAL, None, &super::covpages::chains_words(s)),
            quotes: draft.quotes.iter().map(|q| (q.key.clone(), Some(q.clone()))).collect(),
            verifiers: verifiers.iter().map(|v| (crate::window::desk::cases::party_name(&labels, v), String::new())).collect(),
            raw,
        };
        super::covpages::preview(ui.ctx(), s, "studio-scroll", t(Key::StudioScrollTitle), &shown);
    }
    need_sheet(ui.ctx(), s);
}

fn tabs(ui: &mut egui::Ui, s: &mut Shell) {
    if s.draft_disk_moved {
        ui.label(t(Key::RefusalCovenantDraftMoved));
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::RosterDraftReread), galeed_ui::button::Role::Secondary, true).clicked()) {
            s.reread_judge_draft();
        }
    }
    let changed = match (&s.draft, &s.draft_kept) {
        (Some(now), Some(kept)) => {
            let all = tabs_changed(now, kept);
            CHANGED_OF.map(|i| all[i])
        }
        _ => [false; 5],
    };
    unsaved_line(ui, s.covenant_unsaved() && !changed.iter().any(|x| *x));
    let mut at = s.studio_tab;
    tab_row_marked(ui, &TABS, &mut at, &changed);
    s.studio_tab = at;
}

pub(crate) fn tab_row(ui: &mut egui::Ui, keys: &[Key], at: &mut usize) {
    tab_row_marked(ui, keys, at, &[]);
}

pub(crate) fn tab_row_marked(ui: &mut egui::Ui, keys: &[Key], at: &mut usize, changed: &[bool]) {
    let labels: Vec<String> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| if changed.get(i).copied().unwrap_or(false) { format!("{} · {}", t(*k), t(Key::DraftUnsaved)) } else { t(*k).to_string() })
        .collect();
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    crate::window::desk::common::tabs(ui, keys.first().map_or("tabs", |k| k.name()), &shown, &[], at);
}

pub(crate) fn tabs_changed(now: &Draft, kept: &Draft) -> [bool; 7] {
    let venue = |i: &amanah::Item| amanah::Item { acceptance: Default::default(), views: Vec::new(), actions: Vec::new(), ..i.clone() };
    let acceptance = now.items.iter().map(|i| &i.acceptance).ne(kept.items.iter().map(|i| &i.acceptance));
    let venues = now.items.iter().map(venue).ne(kept.items.iter().map(venue));
    let fees = now.quotes != kept.quotes || now.one_fee_table != kept.one_fee_table;
    let data = now.items.iter().map(|i| (&i.views, &i.actions)).ne(kept.items.iter().map(|i| (&i.views, &i.actions)));
    let text = now.text_md != kept.text_md;
    let publish = (now.version, &now.name, &now.bench, &now.verifiers, now.anchor_chain_id) != (kept.version, &kept.name, &kept.bench, &kept.verifiers, kept.anchor_chain_id);
    [acceptance, venues, fees, data, text, false, publish]
}

pub(crate) fn unsaved_line(ui: &mut egui::Ui, unsaved: bool) {
    if unsaved {
        galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, t(Key::DraftUnsaved));
        ui.add_space(galeed_ui::tokens::S2);
    }
}

fn venue_name(s: &Shell, it: &amanah::Item) -> String {
    let who = it.key_part().trim();
    if who.is_empty() {
        return t(Key::StudioItemBlank).to_string();
    }
    crate::window::desk::cases::venue_titled(s, it.chain_id, who)
}

fn venue_note(it: &amanah::Item) -> String {
    t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }).to_string()
}

fn optional(key: Key) -> String {
    format!("{}（{}）", t(key), t(Key::CommonOptional))
}

fn input(ui: &mut egui::Ui, value: &mut String, width: f32, mono: bool) -> egui::Response {
    let w = if width.is_finite() { width } else { ui.available_width() };
    galeed_ui::input::field(ui, value, "", w, galeed_ui::input::Look { mono, ..Default::default() })
}

fn acceptance_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft) {
    let labels: Vec<&str> = amanah::modes().iter().map(|m| Key::of_studio_mode(m).map_or(*m, t)).collect();
    crate::window::desk::common::section(ui, "", t(Key::StudioAcceptanceFoot), |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if draft.items.is_empty() {
                fm.row_with(ui, None, t(Key::GuildFeesNone), "", galeed_ui::card::Value::None, |_| {});
            }
            for i in 0..draft.items.len() {
                let name = venue_name(s, &draft.items[i]);
                let mut at = amanah::modes().iter().position(|m| *m == draft.items[i].acceptance.mode).unwrap_or(0);
                fm.row_with(ui, None, &name, "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::segmented(ui, &format!("studio.mode.{i}"), &labels, &[], &[], &mut at);
                });
                draft.items[i].acceptance.mode = amanah::modes()[at].to_string();
                if draft.items[i].acceptance.mode == galeed_cli::names::MODE_DESK {
                    fm.note(ui, t(Key::StudioModeDeskNote));
                }
                let mut unlimited = draft.items[i].acceptance.max_open.is_none();
                let mut n = draft.items[i].acceptance.max_open.map(|n| n.to_string()).unwrap_or_default();
                let mut flipped = false;
                fm.row_with(ui, None, t(Key::StudioAcceptanceMaxOpen), "", galeed_ui::card::Value::None, |ui| {
                    flipped = crate::window::desk::common::flip(ui, &mut unlimited, true);
                    if unlimited {
                        galeed_ui::paint::text(ui, &t(Key::StudioAcceptanceUnlimited), galeed_ui::tokens::Type::Note, c(C::Ink2));
                    } else {
                        galeed_ui::paint::text(ui, &t(Key::StudioAcceptanceUnit), galeed_ui::tokens::Type::Note, c(C::Ink2));
                        input(ui, &mut n, galeed_ui::own::trail::W, true);
                    }
                });
                draft.items[i].acceptance.max_open = match (unlimited, flipped) {
                    (true, _) => None,
                    (false, true) => Some(1),
                    (false, false) => Some(n.trim().parse().unwrap_or(0)),
                };
            }
        })
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let to_publish = galeed_ui::card::form(ui, |ui, fm| fm.go(ui, t(Key::StudioToPublish), "", true, "").clicked());
    if to_publish {
        s.studio_tab = TABS.len() - 1;
        crate::window::desk::common::enter_again(ui.ctx());
    }
}


fn templates_card(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft) {
    let rows = s.templates.clone();
    let cats = amanah::categories(&rows);
    let mut pick: Option<usize> = None;
    let mut save = false;
    let mut cat = s.template_cat.clone();
    let mut title = s.template_title.clone();
    let mut into = s.template_into.clone().unwrap_or_else(|| cat.clone());
    crate::window::desk::common::section(ui, t(Key::StudioTemplates), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            let names: Vec<String> = std::iter::once(t(Key::U3FilterAll).to_string()).chain(cats.iter().cloned()).collect();
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut at = cats.iter().position(|c| *c == cat).map_or(0, |i| i + 1);
            crate::window::desk::common::segmented(ui, "studio.templates.cat", &labels, &[], &[], &mut at);
            let on = at.checked_sub(1).and_then(|i| cats.get(i).cloned()).unwrap_or_default();
            if on != cat {
                (into, cat) = (on.clone(), on);
            }
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let shown = amanah::of_category(&rows, Some(cat.as_str()).filter(|x| !x.is_empty()));
        let generation = crate::window::desk::common::gen_of(s, (&cat, shown.len()));
        if let Some(k) = crate::window::desk::common::rows(ui, "studio.templates", &[Col::new(t(Key::StudioTemplatesTitle)), Col::new(t(Key::StudioTemplatesCategory))], false, true, t(Key::StudioTemplatesNone), generation, shown.len(), |i| vec![Cell::Text(shown[i].title.clone()), Cell::Tag(shown[i].category.clone())]).row {
            pick = shown.get(k).and_then(|tpl| rows.iter().position(|x| x.sha256() == tpl.sha256()));
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        galeed_ui::card::card(ui, |ui| {
            let can = !title.trim().is_empty() && !into.trim().is_empty() && !draft.text_md.trim().is_empty();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), galeed_ui::tokens::INPUT_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                save = crate::window::desk::keys::key(ui, t(Key::StudioTemplatesSave), galeed_ui::button::Role::Secondary, can).clicked();
                ui.add_space(galeed_ui::tokens::S2);
                let w = (ui.available_width() - galeed_ui::tokens::S2) / 2.0;
                galeed_ui::input::line_w(ui, &mut into, t(Key::StudioTemplatesCategory), w);
                ui.add_space(galeed_ui::tokens::S2);
                galeed_ui::input::line_w(ui, &mut title, t(Key::StudioTemplatesTitle), w);
            });
        });
    });
    s.template_cat = cat.clone();
    s.template_title = title.clone();
    s.template_into = (into != cat).then(|| into.clone());
    if let Some(i) = pick {
        if let Some(c) = rows.get(i) {
            draft.text_md.push_str(&format!("\n\n{}\n", c.text.trim()));
            s.toast.say(t(Key::StudioTemplatesInserted));
            crate::desk_trace::mark(galeed::marks::Feature::J2);
        }
    }
    if save {
        let mut next = rows;
        next.push(amanah::Clause { category: into.trim().to_string(), title: title.trim().to_string(), text: draft.text_md.trim().to_string() });
        if let Some(addr) = s.account() {
            match crate::desk_action::save_templates(s, addr, next.clone()) {
                Ok(()) => {
                    s.templates = next;
                    s.template_title.clear();
                    (s.template_cat, s.template_into) = (into.trim().to_string(), None);
                    s.toast.say(t(Key::StudioTemplatesSaved));
                    crate::desk_trace::mark(galeed::marks::Feature::J2);
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}

fn quote_keys_pick(ui: &mut egui::Ui, value: &mut String) {
    let words = galeed_cli::v3::QUOTE_KEYS;
    let labels: Vec<&str> = words.iter().map(|w| Key::of_studio_quote_key(w).map_or(*w, t)).collect();
    let mut at = words.iter().position(|w| value.trim() == *w).unwrap_or_else(|| words.iter().position(|w| *w == galeed_cli::v3::QUOTE_KEYS_ANY).unwrap_or(0));
    crate::window::desk::common::segmented(ui, "studio.quote-keys", &labels, &[], &[], &mut at);
    if let Some(w) = words.get(at) {
        if value.trim() != *w && !(value.trim().is_empty() && *w == galeed_cli::v3::QUOTE_KEYS_ANY) {
            *value = (*w).to_string();
        }
    }
}

pub use crate::deskcore::studio::VenueEdit;

pub use crate::deskcore::studio::VenueNew;

pub use crate::deskcore::studio::Adding;

pub use crate::deskcore::studio::VenueOn;

pub fn presets_on(p: &amanah::kinds::Preset, chains: &[u64]) -> (Vec<u64>, Vec<(u64, String)>) {
    let on: Vec<u64> = chains.iter().copied().filter(|c| p.on(*c).is_some()).collect();
    let lacking = chains.iter().copied().filter(|c| !on.contains(c)).map(|c| (c, crate::panel::R_NO_TARGET.to_string())).collect();
    (on, lacking)
}

struct Known(Option<String>, Option<String>);

impl crate::align::Reads for Known {
    fn code_hash(&self, _: &str) -> Result<Option<String>, String> {
        Ok(self.0.clone())
    }

    fn first_code(&self, _: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
        Err(galeed_venue::deployment::NoFirst::Head)
    }

    fn quote_type(&self, _: &str) -> Option<String> {
        self.1.clone()
    }

    fn token(&self, _: &str) -> crate::tokens::Reading {
        crate::tokens::Reading::Unreachable
    }
}

pub fn add_on(data: &std::path::Path, draft: &mut Draft, adding: &Adding, on: &[u64]) -> bool {
    let Some((first, rest)) = on.split_first() else { return false };
    let mut added = match adding {
        Adding::Preset(p) => add_preset_to(draft, *first, p),
        Adding::Custom(item, qt) => add_custom_to(draft, *first, item, qt.as_deref()),
    };
    for chain in rest {
        let (part, reads) = match adding {
            Adding::Preset(p) => match (p.on(*first), p.on(*chain)) {
                (Some((a, _)), Some((b, _))) if a.eq_ignore_ascii_case(b) => (a.to_ascii_lowercase(), Known(None, Some(p.quote_type.clone()))),
                _ => {
                    added |= add_preset_to(draft, *chain, p);
                    continue;
                }
            },
            Adding::Custom(item, qt) if !item.standard => (amanah::canon_addr(&item.contract), Known(Some(item.code_hash.trim().to_ascii_lowercase()), qt.clone())),
            Adding::Custom(item, qt) => {
                added |= add_custom_to(draft, *chain, item, qt.as_deref());
                continue;
            }
        };
        if let Ok(m) = crate::align::carry_draft(data, &reads, draft, &amanah::quote_key(*first, &part, None), *chain, &crate::align::Given::default()) {
            *draft = m.draft;
            added = true;
        }
    }
    added
}

fn on_every(draft: &Draft, item: &amanah::Item, chains: &[u64]) -> bool {
    !chains.is_empty() && chains.iter().all(|c| draft.items.iter().any(|it| venue_key(it).eq_ignore_ascii_case(&venue_key(&amanah::Item { chain_id: *c, ..item.clone() }))))
}

pub fn add_custom_to(draft: &mut Draft, chain: u64, item: &amanah::Item, quote_type: Option<&str>) -> bool {
    let mut item = item.clone();
    item.chain_id = chain;
    item.views = Vec::new();
    item.submitters = Vec::new();
    if draft.items.iter().any(|it| venue_key(it).eq_ignore_ascii_case(&venue_key(&item))) {
        return false;
    }
    if let Some(qt) = quote_type {
        draft.quotes.push(amanah::Quote::blank(&amanah::quote_key(item.chain_id, item.key_part(), None), qt));
    }
    draft.items.push(item);
    true
}

pub use crate::deskcore::studio::Across;

pub use crate::deskcore::studio::quotes_across;

pub fn home_set(s: &Shell, chain: u64) -> Vec<u64> {
    let set = s.account().and_then(|a| crate::endpoints::home_chains(&s.data, &a)).unwrap_or_default();
    if set.len() > 1 { set } else { vec![chain] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holder {
    New,
    Edit,
}

pub(crate) fn venues_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft) -> bool {
    let cols = [Col::new(t(Key::PrecedentVenue)), Col::new(t(Key::U3RawType)), Col::new(t(Key::StudioVenuesQuotes))];
    let declared = venues_joined(draft);
    let row_of = |i: usize| {
        let it = &draft.items[declared[i][0]];
        let quotes: Vec<Quote> = declared[i].iter().flat_map(|x| venue_quotes(draft, *x)).map(|q| draft.quotes[q].clone()).collect();
        let on: Vec<u64> = declared[i].iter().map(|x| draft.items[*x].chain_id).collect();
        let name = if on.len() > 1 { format!("{} \u{b7} {}", crate::window::desk::cases::venue_word(s, it.chain_id, it.key_part()), chains_named(s, &on)) } else { venue_name(s, it) };
        vec![
            Cell::Text(name),
            Cell::Tag(t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }).to_string()),
            Cell::Note(super::covpages::quotes_say(super::covpages::sets_of(s, &quotes).len())),
            Cell::Empty,
        ]
    };
    let generation = crate::window::desk::common::gen_of(s, (draft.items.len(), draft.quotes.iter().map(|q| (&q.key, &q.cells)).collect::<Vec<_>>()));
    let open = crate::window::desk::common::section(ui, t(Key::StudioVenuesTitle), "", |ui| crate::window::desk::common::rows(ui, "studio.venues", &cols, true, true, t(Key::GuildFeesNone), generation, declared.len(), row_of).row);
    if let Some(i) = open {
        let key = venue_key(&draft.items[declared[i][0]]);
        s.push(crate::desk_nav::Frame::Venue(key));
        return false;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut add_preset: Option<(&'static amanah::kinds::Preset, u64)> = None;
    let mut flip = false;
    let chain = s.seat_chain().unwrap_or(0);
    let set = home_set(s, chain);
    let rows = preset_rows(draft, &set, &in_use(s));
    let words: Vec<String> = rows.iter().map(|(p, c, _)| if set.len() > 1 { format!("{} \u{b7} {}", p.name(), chain_named(s, *c)) } else { p.name().to_string() }).collect();
    crate::window::desk::common::section(ui, t(Key::StudioVenueAdd), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for ((p, c, added), label) in rows.iter().zip(words.iter()) {
                fm.key(("studio.preset", p.name(), *c));
                fm.with(ui, label, "", |ui| {
                    if *added {
                        galeed_ui::states::okline(ui, Mark::Ok, t(Key::StudioPresetAdded));
                    } else if crate::window::desk::keys::key(ui, t(Key::ReadNetAdd), galeed_ui::button::Role::Secondary, true).clicked() {
                        add_preset = Some((p, *c));
                    }
                });
            }
            flip = fm.switch(ui, t(Key::StudioCustomAdd), "", s.venue_new.open, true);
        });
    });
    if flip {
        s.venue_new.open = !s.venue_new.open;
    }
    let mut save = false;
    if let Some((p, on)) = add_preset {
        if p.on(on).is_some() {
            if add_preset_to(draft, on, p) {
                s.toast.say(fill1(Key::SaidRestAdded, p.name()));
                save = true;
            }
        } else if let Some(from) = draft.items.iter().find(|it| it.standard && p.is_code(&it.code_hash)).cloned() {
            need_open(ui.ctx(), s, draft, venue_key(&from), on, p.name().to_string());
        }
    }
    save |= venue_on_confirm(ui.ctx(), s, draft);
    if s.venue_new.open {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let mut new = std::mem::take(&mut s.venue_new);
        if !set.contains(&new.item.chain_id) {
            new.item.chain_id = chain;
        }
        let held = new_quote_count(&new.quote_type, None);
        venue_form(ui, s, &mut new.item, Holder::New, held, true);
        let ready = filled(&new.item);
        let mut add = false;
        crate::window::desk::common::keys_row(ui, |ui| {
            if !ready {
                galeed_ui::paint::text(ui, t(if new.item.standard { Key::StudioVenueNeedStandard } else { Key::StudioVenueNeedAddress }), galeed_ui::tokens::Type::Note, c(C::Ink3));
            }
            add = crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::StudioVenueAdd), ready).clicked();
        });
        if add {
            let item = new.item.clone();
            let chosen = item.chain_id;
            if on_every(draft, &item, std::slice::from_ref(&chosen)) {
                s.fail(crate::actions::Refusal::named(amanah::R_VENUE_EXISTS.to_string()));
            } else if set.len() < 2 || item.standard {
                if add_custom_to(draft, chosen, &item, new.quote_type.as_deref()) {
                    s.toast.say(if set.len() < 2 { t(Key::StudioVenueAddedToast).to_string() } else { crate::lang_own::fill_chain(Key::VenueAddedOn, &chain_named(s, chosen)) });
                    save = true;
                }
                new = VenueNew::default();
            } else {
                let set = vec![chosen];
                let acct = s.account().unwrap_or_default();
                let (data, it, qt) = (s.data.clone(), item.clone(), new.quote_type.clone());
                crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::VenueCode, move || {
                    let lines: Vec<(u64, Option<crate::publish::Wire>)> = set.iter().map(|c| (*c, crate::endpoints::chain_line(&data, &acct, *c))).collect();
                    let at = amanah::canon_addr(&it.contract);
                    let asked = at.clone();
                    let got = crate::endpoints::together(lines, move |_, w: Option<crate::publish::Wire>| {
                        let w = w.ok_or_else(|| crate::align::R_NO_NODE.to_string())?;
                        crate::publish::venue_code_at(&w, &asked)
                    });
                    let read: Vec<(u64, Result<Option<String>, String>)> = got
                        .into_iter()
                        .map(|(c, g)| match g {
                            crate::endpoints::Got::Read(h) => (c, Ok(h)),
                            other => (c, Err(crate::endpoints::said_of(&other).unwrap_or_default())),
                        })
                        .collect();
                    Box::new(move |s: &mut Shell| custom_read(s, it, qt, at, read))
                });
            }
        }
        s.venue_new = new;
    }
    save
}

pub(crate) fn head_keys(ui: &mut egui::Ui, s: &mut Shell, inner: bool, form_open: bool) -> Option<usize> {
    let (save, open) = (t(Key::StudioSave), t(Key::StudioScrollOpen));
    let white = galeed_ui::button::Role::Secondary;
    if inner {
        None
    } else if form_open {
        super::head_as(ui, s, &[(open, white), (save, white)]).map(|k| if k == 1 { 0 } else { 1 })
    } else {
        super::head_primary(galeed_ui::page::Page::new(), ui, s, save, &[(open, white)])
    }
}

fn venue_on_confirm(ctx: &egui::Context, s: &mut Shell, draft: &mut Draft) -> bool {
    let Some(v) = s.venue_on.clone() else { return false };
    if v.lacking.is_empty() {
        s.venue_on = None;
        return venue_added(s, draft, &v);
    }
    if v.on.is_empty() {
        s.venue_on = None;
        let why = v.lacking.first().map(|(_, w)| w.clone()).unwrap_or_else(|| crate::panel::R_NO_TARGET.to_string());
        s.fail(crate::actions::Refusal::named(why));
        return false;
    }
    let acct = s.account().unwrap_or_default();
    let names = |cs: &[u64]| cs.iter().map(|c| crate::own::chain_word(&s.data, &acct, *c)).collect::<Vec<_>>().join(", ");
    let body = vec![crate::lang_own::fill_named(Key::StudioVenueOnlyOn, &[&names(&v.on), &names(&v.lacking.iter().map(|(c, _)| *c).collect::<Vec<_>>())], &[0, 1])];
    let words = crate::window::desk::sheets::Confirm { id: "venue-only-on", title: t(Key::StudioVenueAdd), body: &body, cancel: t(Key::CfBack), go: t(Key::StudioVenueAdd), enabled: !v.on.is_empty(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.venue_on = None;
            venue_added(s, draft, &v)
        }
        Some(false) => {
            s.venue_on = None;
            false
        }
        None => false,
    }
}

fn venue_line(s: &Shell, chain: u64) -> crate::publish::Wire {
    if chain == 0 || Some(chain) == s.seat_chain() {
        return s.line_first();
    }
    let acct = s.account().unwrap_or_default();
    crate::endpoints::chain_line(&s.data, &acct, chain).unwrap_or_else(|| crate::endpoints::unset(chain))
}

pub fn chains_of(draft: &Draft, it: &amanah::Item, set: &[u64]) -> Vec<(u64, bool)> {
    set.iter().map(|c| (*c, draft.items.iter().any(|x| x.chain_id == *c && x.standard == it.standard && x.code_hash.trim().eq_ignore_ascii_case(it.code_hash.trim())))).collect()
}

pub fn venues_joined(draft: &Draft) -> Vec<Vec<usize>> {
    let same = |a: &amanah::Item, b: &amanah::Item| a.chain_id != b.chain_id && a.standard == b.standard && a.key_part().trim().eq_ignore_ascii_case(b.key_part().trim()) && a.code_hash.trim().eq_ignore_ascii_case(b.code_hash.trim());
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, it) in draft.items.iter().enumerate() {
        match out.iter_mut().find(|row| row.iter().all(|x| same(&draft.items[*x], it))) {
            Some(row) => row.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

fn beside(draft: &Draft, it: &amanah::Item, chain: u64) -> Option<usize> {
    let on = |x: &amanah::Item| x.chain_id == chain && x.standard == it.standard && x.code_hash.trim().eq_ignore_ascii_case(it.code_hash.trim());
    draft.items.iter().position(|x| on(x) && x.key_part().trim().eq_ignore_ascii_case(it.key_part().trim())).or_else(|| draft.items.iter().position(on))
}

fn chains_section(ui: &mut egui::Ui, s: &mut Shell, draft: &Draft, it: &amanah::Item) {
    let mut set = home_set(s, s.seat_chain().unwrap_or(0));
    for row in venues_joined(draft).into_iter().filter(|row| row.iter().any(|x| venue_key(&draft.items[*x]) == venue_key(it))) {
        for chain in row.into_iter().map(|x| draft.items[x].chain_id) {
            if !set.contains(&chain) {
                set.push(chain);
            }
        }
    }
    if set.len() < 2 {
        return;
    }
    let rows: Vec<(u64, bool, String)> = chains_of(draft, it, &set).into_iter().map(|(c, here)| (c, here, chain_named(s, c))).collect();
    let coins = |c: u64| beside(draft, it, c).map(|i| venue_quotes(draft, i).into_iter().map(|q| draft.quotes[q].clone()).collect::<Vec<Quote>>()).map(|quotes| super::covpages::coins_only(s, &quotes)).unwrap_or_default();
    let coins: Vec<String> = rows.iter().map(|(c, ..)| coins(*c)).collect();
    let (mut press, mut open) = (None, None);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::VenueChains), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for ((c, here, word), coins) in rows.iter().zip(&coins) {
                fm.key(("studio.venue.chain-row", *c));
                if *here && *c != it.chain_id {
                    if fm.row_with(ui, Some(Mark::Ok), word, t(Key::VenueDeclared), galeed_ui::card::Value::NavWith(coins), |_| ()).clicked() {
                        open = beside(draft, it, *c).map(|i| venue_key(&draft.items[i]));
                    }
                } else if *here {
                    fm.row_with(ui, Some(Mark::Ok), word, t(Key::VenueDeclared), galeed_ui::card::Value::Text(coins), |_| ());
                } else {
                    fm.row_with(ui, Some(Mark::Todo), word, t(Key::VenueLacks), galeed_ui::card::Value::None, |ui| {
                        if crate::window::desk::keys::key(ui, &crate::lang_own::fill_chain(Key::VenueAddTo, word), galeed_ui::button::Role::Secondary, true).clicked() {
                            press = Some(*c);
                        }
                    });
                }
            }
        });
    });
    if let Some(key) = open {
        s.nav.retop(s.page, crate::desk_nav::Frame::Venue(key));
    }
    if let Some(to) = press {
        let name = crate::window::desk::cases::venue_word(s, it.chain_id, it.key_part());
        need_open(ui.ctx(), s, draft, venue_key(it), to, name);
    }
}

pub fn in_use(s: &Shell) -> Vec<(u64, String)> {
    if s.seat == crate::state::SEATS[1] {
        let guild = s.account().unwrap_or_default();
        return s.guild_covenant(s.wire.chain_id, &guild).covenant().map(|c| amanah::kinds::declared_in(&crate::align::covenant_body(c))).unwrap_or_default();
    }
    amanah::personal(&s.all_versions()).last().map(|v| amanah::kinds::declared_in(&v.body)).unwrap_or_default()
}

pub fn preset_rows(draft: &Draft, set: &[u64], in_use: &[(u64, String)]) -> Vec<(&'static amanah::kinds::Preset, u64, bool)> {
    let mut out = Vec::new();
    for p in amanah::kinds::presets() {
        let held = draft.items.iter().any(|it| it.standard && p.is_code(&it.code_hash));
        for c in set {
            let added = draft.items.iter().any(|it| it.standard && it.chain_id == *c && p.is_code(&it.code_hash));
            if !p.offered(*c, in_use) || (p.earlier && added) {
                continue;
            }
            if !added && (!p.deployed() || (p.on(*c).is_none() && !held)) {
                continue;
            }
            out.push((p, *c, added));
        }
    }
    out
}

pub fn engage_rows(chain: u64, in_use: &[(u64, String)]) -> Vec<(&'static amanah::kinds::Preset, &'static str, &'static str)> {
    amanah::kinds::presets().iter().filter(|p| p.offered(chain, in_use)).filter_map(|p| Some((p, p.on(chain)?.0, p.panel_on(chain)?))).collect()
}

fn custom_read(s: &mut Shell, it: amanah::Item, qt: Option<String>, at: String, read: Vec<(u64, Result<Option<String>, String>)>) {
    let code = it.code_hash.trim().to_string();
    let on: Vec<u64> = read.iter().filter(|(_, r)| matches!(r, Ok(Some(h)) if h.eq_ignore_ascii_case(&code))).map(|(c, _)| *c).collect();
    let lacking: Vec<(u64, String)> = read.iter().filter(|(c, _)| !on.contains(c)).map(|(c, r)| (*c, r.as_ref().err().cloned().unwrap_or_else(|| crate::panel::R_NO_TARGET.to_string()))).collect();
    if let Some((_, r)) = read.into_iter().find(|(c, _)| *c == it.chain_id) {
        s.venue_code = Some((at, r));
    }
    s.venue_on = Some(VenueOn { adding: Adding::Custom(it, qt), on, lacking });
}

fn venue_added(s: &mut Shell, draft: &mut Draft, v: &VenueOn) -> bool {
    let added = add_on(&s.data, draft, &v.adding, &v.on);
    if added && matches!(v.adding, Adding::Custom(..)) {
        s.venue_new = VenueNew::default();
    }
    if added {
        let multi = s.account().and_then(|a| crate::endpoints::home_chains(&s.data, &a)).is_some_and(|h| h.len() > 1);
        match v.on.as_slice() {
            [one] if multi => s.toast.say(crate::lang_own::fill_chain(Key::VenueAddedOn, &chain_named(s, *one))),
            _ => s.toast.say(t(Key::StudioVenueAddedToast)),
        }
    } else if let Adding::Custom(item, _) = &v.adding {
        if on_every(draft, item, &v.on) {
            s.fail(crate::actions::Refusal::named(amanah::R_VENUE_EXISTS.to_string()));
        }
    }
    added
}

fn preset_in(draft: &Draft, chain: u64, hash: &str) -> bool {
    draft.items.iter().any(|it| it.standard && it.chain_id == chain && it.code_hash.eq_ignore_ascii_case(hash))
}

pub fn add_preset_to(draft: &mut Draft, chain: u64, p: &amanah::kinds::Preset) -> bool {
    let Some((hash, first)) = p.on(chain) else { return false };
    if preset_in(draft, chain, hash) {
        return false;
    }
    let item = amanah::Item { chain_id: chain, code_hash: hash.to_string(), from_block: first, standard: p.standard, views: p.views(), ..amanah::Item::default() };
    draft.quotes.push(amanah::Quote::blank(&amanah::quote_key(item.chain_id, item.key_part(), None), &p.quote_type));
    draft.items.push(item);
    true
}

fn filled(it: &amanah::Item) -> bool {
    let hash = galeed::hexform::is_hex32(it.code_hash.trim());
    if it.standard {
        hash && it.from_block > 0
    } else {
        hash && galeed::hexform::is_hex20(&amanah::canon_addr(&it.contract))
    }
}

fn new_quote_count(read: &Option<String>, held: Option<&Quote>) -> Option<usize> {
    match read {
        Some(qt) => Some(galeed_venue::abi::tuple_types(qt).map_or(0, |t| t.len())),
        None => held.map(|q| q.fields().len()),
    }
}

fn venue_form(ui: &mut egui::Ui, s: &mut Shell, it: &mut amanah::Item, holder: Holder, columns: Option<usize>, with_kind: bool) {
    let mut read_code = false;
    let mut read_type = false;
    let field = |ui: &mut egui::Ui, value: &mut String, width: f32, bad: bool| {
        let w = if width.is_finite() { width } else { ui.available_width() };
        galeed_ui::input::field(ui, value, "", w, galeed_ui::input::Look { mono: true, bad, ..Default::default() })
    };
    let chains = if holder == Holder::New { home_set(s, s.seat_chain().unwrap_or(0)) } else { Vec::new() };
    let chain_words: Vec<String> = chains.iter().map(|c| chain_named(s, *c)).collect();
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if chains.len() > 1 {
                let labels: Vec<&str> = chain_words.iter().map(String::as_str).collect();
                let mut at = chains.iter().position(|c| *c == it.chain_id).unwrap_or(0);
                fm.row_with(ui, None, t(Key::DutySrcChain), "", galeed_ui::card::Value::None, |ui| {
                    if crate::window::desk::common::segmented(ui, "studio.venue.chain", &labels, &[], &[], &mut at).is_some() {
                        it.chain_id = chains[at];
                        s.venue_code = None;
                    }
                });
            }
            if with_kind {
                let labels = [t(Key::StudioItemAddress), t(Key::StudioItemStandard)];
                let mut at = usize::from(it.standard);
                fm.row_with(ui, None, t(Key::U3RawType), "", galeed_ui::card::Value::None, |ui| {
                    if crate::window::desk::common::segmented(ui, "studio.venue.kind", &labels, &[], &[], &mut at).is_some() {
                        it.standard = at == 1;
                    }
                });
            }
            let hash_bad = !it.code_hash.trim().is_empty() && !galeed::hexform::is_hex32(it.code_hash.trim());
            if it.standard {
                fm.row_with(ui, None, t(Key::StudioItemCodeHash), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::row_control(ui, |ui| {
                        field(ui, &mut it.code_hash, f32::INFINITY, hash_bad);
                    });
                });
                let mut from = if it.from_block == 0 { String::new() } else { it.from_block.to_string() };
                let from_bad = !from.trim().is_empty() && from.trim().parse::<u64>().is_err();
                fm.row_with(ui, None, t(Key::StudioItemFromBlock), "", galeed_ui::card::Value::None, |ui| {
                    field(ui, &mut from, 160.0, from_bad);
                });
                it.from_block = from.trim().parse().unwrap_or(0);
                fm.row_with(ui, None, &optional(Key::StudioItemReference), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::row_control(ui, |ui| {
                        let bad = !it.reference.trim().is_empty() && !galeed::hexform::is_hex20(&amanah::canon_addr(&it.reference));
                        field(ui, &mut it.reference, f32::INFINITY, bad);
                    });
                });
                fm.row_with(ui, None, t(Key::StudioQuoteKey), "", galeed_ui::card::Value::None, |ui| {
                    quote_keys_pick(ui, &mut it.quote_keys);
                });
            } else {
                let at = amanah::canon_addr(&it.contract);
                let addr_bad = !at.is_empty() && !galeed::hexform::is_hex20(&at);
                fm.row_with(ui, None, t(Key::StudioItemContract), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::row_control(ui, |ui| {
                        field(ui, &mut it.contract, f32::INFINITY, addr_bad);
                    });
                });
                fm.row_with(ui, None, t(Key::StudioItemCodeHash), "", galeed_ui::card::Value::None, |ui| {
                    crate::window::desk::common::row_control(ui, |ui| {
                        field(ui, &mut it.code_hash, f32::INFINITY, hash_bad);
                    });
                });
                let said = code_words(s.venue_code.as_ref().filter(|(a, _)| *a == at).map(|(_, got)| got), &it.code_hash);
                fm.row_with(ui, None, t(Key::StudioCodeCheck), "", galeed_ui::card::Value::None, |ui| {
                    read_code = crate::window::desk::keys::key(ui, t(Key::StudioCodeCheck), galeed_ui::button::Role::Secondary, galeed::hexform::is_hex20(&at)).clicked();
                    if let Some((mark, words)) = &said {
                        galeed_ui::states::okline(ui, *mark, words);
                    }
                });
            }
        });
    });
    if read_code {
        let (at, wire) = (amanah::canon_addr(&it.contract), venue_line(s, it.chain_id));
        crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::VenueCode, move || {
            let got = crate::publish::venue_code_at(&wire, &at);
            Box::new(move |s: &mut Shell| s.venue_code = Some((at, got)))
        });
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::StudioVenueType), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let line = columns.map_or_else(|| t(Key::StudioVenueTypeNone).to_string(), |n| fill1(Key::StudioVenueTypeN, &n.to_string()));
            let mark = if columns.is_some() { Mark::Ok } else { Mark::Warn };
            fm.row_with(ui, None, "", "", galeed_ui::card::Value::None, |ui| {
                read_type = crate::window::desk::keys::key(ui, t(Key::StudioItemReadType), galeed_ui::button::Role::Secondary, !it.reads_at().trim().is_empty()).clicked();
                galeed_ui::states::okline(ui, mark, &line);
            });
        });
    });
    if read_type {
        let at = it.reads_at().to_string();
        let wire = venue_line(s, it.chain_id);
        crate::desk_action::read(s, Some(ui.ctx()), true, READ_TYPE, move || {
            let got = crate::publish::read_type_strings(&wire, &at);
            Box::new(move |s: &mut Shell| match got {
                Ok((quote_type, _extra)) => {
                    match holder {
                        Holder::New => s.venue_new.quote_type = Some(quote_type),
                        Holder::Edit => {
                            if let Some(e) = s.venue_edit.as_mut() {
                                e.quote_type = Some(quote_type);
                            }
                        }
                    }
                    s.toast.say(t(Key::DoneTypeRead));
                    crate::desk_trace::mark(galeed::marks::Feature::J2);
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            })
        });
    }
}

pub(crate) fn venue_page(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft, key: &str) -> VenueAct {
    let Some(i) = draft.items.iter().position(|it| venue_key(it) == key) else {
        s.venue_edit = None;
        super::gone(ui);
        return VenueAct::None;
    };
    let it = draft.items[i].clone();
    let quotes = venue_quotes(draft, i);
    let kind = t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
    galeed_ui::card::hero(ui, &venue_name(s, &it), &format!("{kind} · {}", super::covpages::quotes_and_coins(s, &quotes.iter().map(|q| draft.quotes[*q].clone()).collect::<Vec<_>>())), false, &[]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let held = quotes.first().map(|q| &draft.quotes[*q]);
    let preset = it.standard && amanah::kinds::by_code(&it.code_hash).is_some_and(amanah::kinds::Preset::deployed);
    let (mut drop, mut save) = (false, false);
    if preset {
        s.venue_edit = None;
        crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::U3RawType), galeed_ui::card::Show::Text(kind));
                fm.row(ui, t(Key::StudioItemCodeHash), "", galeed_ui::card::Value::Mono(&it.code_hash));
                let _ = fm.info(ui, t(Key::StudioViewsDecl), galeed_ui::card::Show::Text(&reads_words(&it)));
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::StudioVenueType), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let line = held.map_or_else(|| t(Key::StudioVenueTypeNone).to_string(), |q| fill1(Key::StudioVenueTypeN, &q.fields().len().to_string()));
                fm.row(ui, &line, "", galeed_ui::card::Value::None);
            });
        });
        chains_section(ui, s, draft, &it);
        ui.add_space(galeed_ui::tokens::CARD_GAP * 2.0);
        if crate::window::desk::keys::key(ui, t(Key::StudioVenueDrop), galeed_ui::button::Role::Guide, true).clicked() {
            s.case_confirm = Some(VENUE_DROP);
        }
    } else {
        if s.venue_edit.as_ref().is_none_or(|e| e.key != key) {
            s.venue_edit = Some(VenueEdit { key: key.to_string(), item: it.clone(), quote_type: None });
        }
        let mut e = s.venue_edit.take().unwrap_or_default();
        let columns = new_quote_count(&e.quote_type, held);
        venue_form(ui, s, &mut e.item, Holder::Edit, columns, true);
        chains_section(ui, s, draft, &it);
        let changed = core_of(&e.item) != core_of(&it) || e.quote_type.is_some();
        let ready = filled(&e.item) && changed;
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let mut press_save = false;
        ui.horizontal(|ui| {
            if crate::window::desk::keys::key(ui, t(Key::StudioVenueDrop), galeed_ui::button::Role::Guide, true).clicked() {
                s.case_confirm = Some(VENUE_DROP);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                press_save = crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::StudioVenueSave), ready).clicked();
            });
        });
        if press_save {
            match save_edit(draft, i, key, &mut e) {
                Ok(moved) => {
                    if let Some(to) = moved {
                        s.nav.retop(s.page, crate::desk_nav::Frame::Venue(to));
                    }
                    s.toast.say(t(Key::StudioVenueSavedToast));
                    save = true;
                }
                Err(why) => s.fail(crate::actions::Refusal::named(why.to_string())),
            }
        }
        s.venue_edit = Some(e);
    }
    if s.case_confirm == Some(VENUE_DROP) {
        let mut rows = vec![(t(Key::PrecedentVenue).to_string(), venue_name(s, &it)), (t(Key::U3RawType).to_string(), venue_note(&it))];
        let gone: Vec<Quote> = venue_quotes(draft, i).into_iter().map(|q| draft.quotes[q].clone()).collect();
        if !gone.is_empty() {
            rows.push((t(Key::GuildTabFees).to_string(), super::covpages::quotes_and_coins(s, &gone)));
        }
        let raw = vec![(t(if it.standard { Key::StudioItemCodeHash } else { Key::StudioItemContract }).to_string(), it.key_part().to_string())];
        let title = format!("{} · {}", t(Key::StudioVenueDrop), venue_name(s, &it));
        let c = crate::window::desk::sheets::Confirm { id: "studio.venue.drop", title: &title, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::KitRemove), enabled: true, ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.case_confirm = None;
                drop = true;
            }
            Some(false) => s.case_confirm = None,
            None => {}
        }
    }
    if drop {
        return VenueAct::Drop(i);
    }
    if save { VenueAct::Save } else { VenueAct::None }
}

pub(crate) enum VenueAct {
    None,
    Save,
    Drop(usize),
}

pub(crate) fn drop_saved(s: &mut Shell, draft: &mut Draft, i: usize, put: impl Fn(&mut Shell, &Draft) + Send + 'static) {
    let kept = draft.clone();
    drop_venue(draft, i);
    put(s, draft);
    s.save_draft_then(None, Box::new(move |s, got| match got {
        Ok(()) => {
            s.venue_edit = None;
            s.toast.say(t(Key::StudioVenueDropped));
            s.back();
        }
        Err(r) => {
            put(s, &kept);
            s.fail(r);
        }
    }));
    *draft = if s.seat == crate::state::SEATS[1] { s.roster.draft.as_ref().map(|d| d.terms_draft.clone()) } else { s.draft.clone() }.unwrap_or_else(|| draft.clone());
}

pub fn save_edit(draft: &mut Draft, i: usize, key: &str, e: &mut VenueEdit) -> Result<Option<String>, &'static str> {
    let Some(was) = draft.items.get(i).cloned() else { return Err(amanah::R_VENUE_EXISTS) };
    let moved_to = venue_key(&e.item);
    if moved_to != key && draft.items.iter().any(|x| venue_key(x) == moved_to) {
        return Err(amanah::R_VENUE_EXISTS);
    }
    let mut back = e.item.clone();
    back.views = was.views.clone();
    back.submitters = was.submitters.clone();
    if moved_to != key {
        let gone = venue_quotes(draft, i);
        draft.quotes = draft.quotes.iter().enumerate().filter(|(q, _)| !gone.contains(q)).map(|(_, q)| q.clone()).collect();
    }
    if let Some(qt) = e.quote_type.take() {
        let qk = amanah::quote_key(back.chain_id, back.key_part(), None);
        let fresh = amanah::Quote::blank(&qk, &qt);
        match draft.quotes.iter_mut().find(|q| q.key == qk) {
            Some(q) => *q = fresh,
            None => draft.quotes.push(fresh),
        }
    }
    draft.items[i] = back.clone();
    *e = VenueEdit { key: moved_to.clone(), item: back, quote_type: None };
    Ok((moved_to != key).then_some(moved_to))
}

fn core_of(it: &amanah::Item) -> amanah::Item {
    amanah::Item { views: Vec::new(), submitters: Vec::new(), ..it.clone() }
}

fn reads_words(it: &amanah::Item) -> String {
    if it.views.is_empty() {
        return t(Key::StudioKindEmpty).to_string();
    }
    let kinds = amanah::kinds::all();
    let n = fill1(Key::StudioViewsN, &it.views.len().to_string());
    match amanah::kinds::which(&it.views).and_then(|k| kinds.get(k)).filter(|k| !k.name.is_empty()) {
        Some(k) => format!("{} · {n}", fill1(Key::StudioReadAs, &k.name)),
        None => n,
    }
}

fn venue_key(it: &amanah::Item) -> String {
    venue_of(&amanah::quote_key(it.chain_id, it.key_part(), None))
}

pub(crate) use crate::deskcore::studio::venue_of;

pub fn venue_quotes(draft: &Draft, i: usize) -> Vec<usize> {
    let Some(it) = draft.items.get(i) else { return Vec::new() };
    let v = venue_key(it);
    (0..draft.quotes.len()).filter(|q| venue_of(&draft.quotes[*q].key).eq_ignore_ascii_case(&v)).collect()
}

pub fn drop_venue(draft: &mut Draft, i: usize) {
    let gone = venue_quotes(draft, i);
    draft.quotes = draft.quotes.iter().enumerate().filter(|(q, _)| !gone.contains(q)).map(|(_, q)| q.clone()).collect();
    if i < draft.items.len() {
        draft.items.remove(i);
    }
}

const VENUE_DROP: &str = "venue-drop";

const READ_TYPE: crate::desk_task::Read = crate::desk_task::Read::QuoteType;

fn quote_title(s: &Shell, q: &Quote) -> String {
    let venue = crate::window::desk::cases::venue_of_quote_key(s, &q.key);
    match q.cell(&[amanah::field::TOKEN]).filter(|x| !amanah::is_zero_address(x)) {
        Some(tok) => format!("{venue} · {}", crate::tokens::label_in(&s.tokens_on(q.chain()), tok).unwrap_or_else(|| crate::window::desk::rail::short(tok))),
        None if q.has_token_cell() => format!("{venue} · {}", t(Key::StudioTokenPick)),
        None => venue,
    }
}

pub use crate::deskcore::studio::is_blank;

pub use crate::deskcore::studio::blanks_dropped;

pub fn quote_rows_for_unquoted(draft: &mut Draft) -> usize {
    let mut moved = blanks_dropped(draft);
    for it in draft.items.clone() {
        let id = it.key_part().to_ascii_lowercase();
        let of = |q: &Quote| q.key.split(amanah::KEY_SEP).nth(1).is_some_and(|x| x.eq_ignore_ascii_case(&id));
        if draft.quotes.iter().any(|q| q.chain() == it.chain_id && of(q)) {
            continue;
        }
        let Some(ty) = draft.quotes.iter().find(|q| of(q)).map(|q| q.type_string.clone()) else { continue };
        draft.quotes.push(Quote::blank(&amanah::quote_key(it.chain_id, it.key_part(), None), &ty));
        moved += 1;
    }
    moved
}

pub fn tab_faults(q: &Quote) -> Vec<(usize, &'static str)> {
    amanah::check_quote(q).into_iter().filter(|(_, why)| *why != amanah::ERR_QUOTE_CLOCK).collect()
}

pub fn clock_marks(parts: &[String; 3], secs: u64) -> Vec<bool> {
    match galeed_ui::lasts::read(parts, &CLOCK_PARTS.map(|(_, most, unit)| (most, unit))) {
        galeed_ui::lasts::Read::Over(over) => over,
        _ => vec![secs == 0; 3],
    }
}

fn group_lead(quotes: &[Quote], idx: &[usize]) -> Option<usize> {
    idx.iter().copied().find(|i| quotes.get(*i).is_some_and(|q| !is_blank(q))).or_else(|| idx.first().copied())
}

pub fn one_fee(draft: &mut Draft, on: bool, who: &str, before: &mut Option<(String, Vec<Quote>)>) {
    draft.one_fee_table = on;
    if on {
        *before = Some((who.to_string(), draft.quotes.clone()));
        return;
    }
    let Some((_, was)) = before.take().filter(|(w, _)| w == who) else { return };
    let here = |q: &Quote| draft.item_of_quote(&q.key).is_some();
    let back: Vec<Quote> = was.into_iter().filter(here).collect();
    let more: Vec<Quote> = draft.quotes.iter().filter(|q| !back.iter().any(|b| venue_of(&b.key).eq_ignore_ascii_case(&venue_of(&q.key)))).cloned().collect();
    draft.quotes = back.into_iter().chain(more).collect();
}

fn table_title(s: &Shell, table: &crate::deskcore::studio::Table, alone: bool) -> String {
    let name = crate::window::desk::cases::venue_word(s, table.chain, &table.part);
    if alone && !table.on.is_empty() {
        return name;
    }
    let on: Vec<u64> = std::iter::once(table.chain).chain(table.on.iter().map(|(c, _)| *c)).collect();
    crate::venues::on_chain(name, &s.chains_now(), || chains_named(s, &on))
}

fn chains_named(s: &Shell, on: &[u64]) -> String {
    on.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect::<Vec<_>>().join(t(Key::ListJoin))
}

fn left_lines(s: &Shell, table: &crate::deskcore::studio::Table) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in &table.left {
        let coin = crate::tokens::label_in(&s.tokens_on(crate::venues::key_parts(&l.key).map_or(0, |(c, _)| c)), &l.token).unwrap_or_else(|| crate::window::desk::rail::short(&l.token));
        let line = crate::lang::fill2(Key::StudioCoinLeft, &coin, &chains_named(s, &[l.chain]));
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

pub(crate) fn fees_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft, kept: Option<&Draft>) {
    quote_rows_for_unquoted(draft);
    let set = home_set(s, s.seat_chain().unwrap_or(0));
    let one_type = draft.quotes.windows(2).all(|w| w[0].type_string == w[1].type_string);
    let mut one = draft.one_fee_table && one_type;
    if !draft.one_fee_table {
        s.fees_before = None;
    }
    galeed_ui::card::form(ui, |ui, fm| {
        fm.row_with(ui, None, t(Key::StudioFeesOneTable), "", galeed_ui::card::Value::None, |ui| {
            if crate::window::desk::common::flip(ui, &mut one, one_type) {
                let who = format!("{}{}{}", s.account().unwrap_or_default(), amanah::KEY_SEP, s.seat);
                one_fee(draft, one, &who, &mut s.fees_before);
            }
        });
        if !one_type {
            galeed_ui::paint::text(ui, t(Key::StudioFeesOneTableDim), galeed_ui::tokens::Type::Small, c(C::Ink3));
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if draft.quotes.is_empty() {
        galeed_ui::card::card(ui, |ui| galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::StudioQuoteNone)));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let tables = if one { crate::deskcore::studio::one_table(&s.data, draft, &set) } else { crate::deskcore::studio::tables(&s.data, draft, kept, &set) };
    let before: Vec<Vec<Quote>> = tables.iter().map(|x| crate::deskcore::studio::quotes_of(draft, x)).collect();
    let mut change: Option<Currency> = None;
    for (at, table) in tables.iter().enumerate() {
        let idx = &table.idx;
        let title = if one && at == 0 { t(Key::StudioFeesAll).to_string() } else { table_title(s, table, tables.iter().filter(|x| x.part == table.part).count() == 1) };
        let Some(lead) = group_lead(&draft.quotes, idx) else { continue };
        let foot = match draft.quotes[lead].form() {
            Form::Converted => t(Key::StudioQuoteConverted),
            Form::Direct => "",
            Form::None => "",
        };
        crate::window::desk::common::section(ui, &title, foot, |ui| {
            if draft.quotes[lead].direct_warns(!draft.quotes[lead].has_token_cell()) {
                crate::window::desk::common::banner(ui, false, t(Key::StudioQuoteDirectWarn), None);
            }
            for &qi in idx {
                for (cell, why) in tab_faults(&draft.quotes[qi]) {
                    let at = cell_words(&draft.quotes[qi], cell, why);
                    crate::window::desk::common::fault_line(ui, &at);
                }
            }
            if let Some(c) = venue_card(ui, s, draft, idx) {
                change = Some(c);
            }
            for line in left_lines(s, table) {
                galeed_ui::states::hint(ui, &line);
            }
        });
        amanah::share_prices(&mut draft.quotes, lead, idx);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    match change {
        Some(Currency::Add { from, token }) => add_token(draft, from, &token),
        Some(Currency::Remove { token, venue }) => remove_token(draft, &token, &venue),
        Some(Currency::Pick { at, token }) => {
            if let Some(q) = draft.quotes.get_mut(at) {
                q.set(&[amanah::field::TOKEN], &token);
                let chain = q.chain();
                let part = venue_of(&q.key).split(amanah::KEY_SEP).nth(1).unwrap_or_default().to_string();
                q.key = amanah::quote_key(chain, &part, Some(&token));
            }
        }
        None => {}
    }
    for (table, was) in tables.iter().zip(&before) {
        crate::deskcore::studio::mirrored(&s.data, draft, was, table);
    }
    guild_offer_hint(ui, s, draft);
}

enum Currency {
    Add { from: usize, token: String },
    Remove { token: String, venue: String },
    Pick { at: usize, token: String },
}

fn add_token(draft: &mut Draft, from: usize, token: &str) {
    let Some(first) = draft.quotes.get(from).cloned() else { return };
    let v = venue_of(&first.key);
    if draft.quotes.iter().any(|q| venue_of(&q.key) == v && q.cell(&[amanah::field::TOKEN]).is_some_and(|x| x.eq_ignore_ascii_case(token))) {
        return;
    }
    let feed = first.cell(&amanah::field::FEED_TOKEN).unwrap_or_default().to_string();
    let Some((chain, part)) = crate::venues::key_parts(&v) else { return };
    draft.quotes.push(first.copy_for(token, &feed, &amanah::quote_key(chain, part, Some(token))));
}

fn remove_token(draft: &mut Draft, token: &str, venue: &str) {
    if draft.quotes.iter().filter(|q| venue_of(&q.key) == venue).count() <= 1 {
        return;
    }
    if let Some(i) = draft.quotes.iter().position(|q| venue_of(&q.key) == venue && q.cell(&[amanah::field::TOKEN]).is_some_and(|x| x.eq_ignore_ascii_case(token))) {
        draft.quotes.remove(i);
    }
}

const CARD_ORDER: [&[&str]; 14] = [
    &amanah::field::PREMIUM,
    &amanah::field::FEE_FIXED,
    &amanah::field::FEE_BPS,
    &amanah::field::FEE_MIN,
    &amanah::field::FEE_MAX,
    &amanah::field::AMOUNT_CAP,
    &amanah::field::FEE_UNIT,
    &amanah::field::FEED_TOKEN,
    &amanah::field::FEED_UNIT,
    &amanah::field::MAX_STALE,
    &[amanah::field::AUTO_ACCEPT],
    &[amanah::field::RULING_WINDOW],
    &[amanah::field::OFFER_WINDOW],
    &[amanah::field::LAPSE_DEFAULT],
];

fn venue_card(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft, idx: &[usize]) -> Option<Currency> {
    let lead = group_lead(&draft.quotes, idx)?;
    let fields = draft.quotes[lead].fields();
    if fields.is_empty() {
        super::fault(ui, super::Unread::headed(Key::StudioQuoteNoType, &crate::actions::Refusal::named("studio.quote.no-type".to_string())));
        return None;
    }
    let form = draft.quotes[lead].form();
    let listed = s.tokens_on(draft.quotes[lead].chain());
    let mut change = None;
    let mut others: Vec<usize> = Vec::new();
    let venue = venue_of(&draft.quotes[lead].key);
    let mine: Vec<usize> = idx.to_vec();
    let tokens: Vec<(usize, String)> = mine.iter().filter_map(|i| draft.quotes[*i].cell(&[amanah::field::TOKEN]).filter(|x| !amanah::is_zero_address(x)).map(|x| (*i, x.to_ascii_lowercase()))).fold(Vec::new(), |mut acc, (i, t)| {
        if !acc.iter().any(|(_, x)| *x == t) {
            acc.push((i, t));
        }
        acc
    });
    let rows = listed.clone();
    let token_name = |tok: &str| if tok.is_empty() { t(Key::StudioTokenPick).to_string() } else { crate::tokens::label_in(&rows, tok).unwrap_or_else(|| crate::window::desk::rail::short(tok)) };
    galeed_ui::card::form(ui, |ui, fm| {
        if draft.quotes[lead].has_token_cell() {
            let multi = tokens.len() > 1 || s.studio_multi.contains(&venue);
            let labels = [t(Key::StudioCurrencyOne), t(Key::StudioCurrencyMany)];
            let mut at = usize::from(multi);
            let dim: Vec<usize> = if tokens.len() > 1 { vec![0] } else { Vec::new() };
            fm.row_with(ui, None, t(Key::StudioCurrencyAccept), "", galeed_ui::card::Value::None, |ui| {
                crate::window::desk::common::segmented(ui, &format!("studio.currency.{venue}"), &labels, &[], &dim, &mut at);
            });
            if at == 1 {
                s.studio_multi.insert(venue.clone());
            } else if tokens.len() <= 1 {
                s.studio_multi.remove(&venue);
            }
            let used: Vec<String> = tokens.iter().map(|(_, x)| x.clone()).collect();
            let free: Vec<&galeed_store::global::TokenRow> = listed.iter().filter(|x| !used.contains(&x.address.to_ascii_lowercase())).collect();
            fm.row_with(ui, None, t(Key::StudioCurrencyThese), t(Key::StudioTokenWhole), galeed_ui::card::Value::None, |ui| {
                if at == 0 {
                    let now = tokens.first().map_or_else(|| token_name(""), |(_, x)| token_name(x));
                    let items: Vec<(String, String)> = listed.iter().map(|x| (x.label.clone(), crate::window::desk::rail::short(&x.address))).collect();
                    if listed.is_empty() {
                        galeed_ui::paint::text(ui, &t(Key::StudioTokenNoneOnChain), galeed_ui::tokens::Type::Body, c(C::Ink2));
                    } else if let Some(k) = super::dropdown(ui, &format!("studio.token.{venue}"), &now, &items) {
                        change = Some(Currency::Pick { at: lead, token: listed[k].address.to_ascii_lowercase() });
                    }
                    return;
                }
                for (_, tok) in tokens.iter().rev() {
                    if galeed_ui::own::chip::currency_chip(ui, &token_name(tok), tokens.len() > 1) {
                        change = Some(Currency::Remove { token: tok.clone(), venue: venue.clone() });
                    }
                }
                if listed.is_empty() {
                    galeed_ui::paint::text(ui, &t(Key::StudioTokenNoneOnChain), galeed_ui::tokens::Type::Body, c(C::Ink2));
                } else if !free.is_empty() {
                    let items: Vec<(String, String)> = free.iter().map(|x| (x.label.clone(), crate::window::desk::rail::short(&x.address))).collect();
                    if let Some(k) = super::dropdown(ui, &format!("studio.currency.add.{venue}"), t(Key::ReadNetAdd), &items) {
                        change = Some(Currency::Add { from: lead, token: free[k].address.to_ascii_lowercase() });
                    }
                }
            });
        }
        let mut shown: Vec<usize> = Vec::new();
        for family in CARD_ORDER {
            let Some(i) = fields.iter().position(|(_, n)| amanah::field::is(n, family)) else { continue };
            shown.push(i);
            let name = fields[i].1.clone();
            let Some(label) = draft.quotes[lead].words(&name) else { continue };
            if amanah::per_token(form, &name) && tokens.len() > 1 {
                for (qi, tok) in &tokens {
                    let words = format!("{} · {}", t(label), token_name(tok));
                    cell_row(ui, fm, s, &mut draft.quotes[*qi], i, &name, &words);
                }
            } else {
                cell_row(ui, fm, s, &mut draft.quotes[lead], i, &name, t(label));
            }
        }
        for (i, (_, name)) in fields.iter().enumerate() {
            if name != amanah::field::TOKEN && !shown.contains(&i) {
                others.push(i);
            }
        }
        let _ = fm.fold(ui, &format!("studio.quote.more.{venue}"), t(Key::SetEvidence), "", |ui, f| {
            for i in &others {
                let name = fields[*i].1.clone();
                cell_row(ui, f, s, &mut draft.quotes[lead], *i, &name, &name);
            }
            for qi in &mine {
                let _ = f.info(ui, t(Key::StudioQuoteKeysWritten), galeed_ui::card::Show::Copy(&draft.quotes[*qi].key));
            }
            let _ = f.info(ui, t(Key::StudioQuoteType), galeed_ui::card::Show::Copy(&draft.quotes[lead].type_string));
        });
    });
    change
}

fn cell_row(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, s: &Shell, q: &mut Quote, i: usize, name: &str, label: &str) {
    if name == amanah::field::AUTO_ACCEPT {
        let on = q.accepts() == Some(true);
        let words = t(if on { Key::GstudioAcceptAuto } else { Key::GstudioAcceptOffer });
        fm.row(ui, label, t(Key::GstudioAcceptSetThere), galeed_ui::card::Value::Text(words));
        return;
    }
    if name == amanah::field::RULING_WINDOW || name == amanah::field::OFFER_WINDOW {
        let ruling = name == amanah::field::RULING_WINDOW;
        let sub = t(if ruling { Key::StudioFieldRulingWindowSub } else { Key::StudioFieldOfferWindowSub });
        fm.row_with(ui, None, label, sub, galeed_ui::card::Value::None, |ui| crate::window::desk::common::row_control(ui, |ui| clock_cell(ui, &format!("studio.clock.{}.{name}", q.key), &mut q.cells[i])));
        return;
    }
    if name == amanah::field::LAPSE_DEFAULT {
        fm.row_with(ui, None, label, "", galeed_ui::card::Value::None, |ui| {
            let words = [t(Key::LapseFirstShort), t(Key::LapseHalfShort), t(Key::LapseLastShort)];
            let cells = words.map(galeed_ui::seg::Cell::from);
            let values = amanah::field::LAPSE_VALUES;
            let cur = values.iter().position(|v| *v == q.cells[i].trim()).unwrap_or(usize::MAX);
            if cur == usize::MAX {
                galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, &amanah::lapse_words(&q.cells[i]));
            }
            if let Some(k) = galeed_ui::own::segdim::seg_dim(ui, &format!("studio.lapse.{}", q.key), &cells, cur, &[]) {
                if let Some(v) = values.get(k) {
                    q.cells[i] = (*v).to_string();
                }
            }
        });
        return;
    }
    if amanah::field::ABSOLUTE.iter().any(|f| amanah::field::is(name, f)) {
        let token = q.amount_token().unwrap_or_default().to_string();
        let rows = s.tokens_on(q.chain());
        let decimals = crate::money::decimals(&rows, &token);
        let shown = if token.is_empty() { String::new() } else { crate::money::name(&rows, &token) };
        fm.row_with(ui, None, label, "", galeed_ui::card::Value::None, |ui| {
            super::amount_trail(ui, &format!("quote.{}.{name}", q.key), &mut q.cells[i], decimals, &shown);
        });
        return;
    }
    fm.row_with(ui, None, label, "", galeed_ui::card::Value::None, |ui| {
        galeed_ui::own::trail::field(ui, &mut q.cells[i], "", galeed_ui::fields::Look { mono: true, ..Default::default() });
    });
}

pub const CLOCK_PARTS: [(Key, u64, u64); 3] = [(Key::CliLastsDays, 999, 86_400), (Key::CliLastsHours, 23, 3_600), (Key::CliLastsMinutes, 59, 60)];

pub fn clock_parts(secs: u64) -> [String; 3] {
    if secs == 0 {
        return [String::new(), String::new(), String::new()];
    }
    [(secs / 86_400).to_string(), (secs % 86_400 / 3_600).to_string(), (secs % 3_600 / 60).to_string()]
}

pub fn clock_secs(parts: &[String; 3]) -> Option<u64> {
    let most = CLOCK_PARTS.map(|(_, most, unit)| (most, unit));
    match galeed_ui::lasts::read(parts, &most) {
        galeed_ui::lasts::Read::Empty => Some(0),
        galeed_ui::lasts::Read::Over(_) => None,
        galeed_ui::lasts::Read::Total(n) => Some(n),
    }
}

fn clock_cell(ui: &mut egui::Ui, id: &str, cell: &mut String) {
    let secs: u64 = cell.trim().parse().unwrap_or(0);
    let key = egui::Id::new(("clock-cell", id));
    let mut parts = ui.ctx().data(|d| d.get_temp::<(u64, [String; 3])>(key)).filter(|(at, _)| *at == secs).map_or_else(|| clock_parts(secs), |(_, p)| p);
    let units = CLOCK_PARTS.map(|(k, _, _)| t(k));
    let bad = clock_marks(&parts, secs);
    let _ = galeed_ui::lasts::boxed(ui, id, &mut parts, &units, "0", &bad, true);
    for p in parts.iter_mut() {
        *p = galeed_ui::lasts::digits(p);
    }
    if secs % 60 != 0 {
        ui.label(egui::RichText::new(crate::lang::fill2(Key::StudioClockSecs, &secs.to_string(), &t(Key::CliLastsMinutes).to_lowercase())).font(galeed_ui::tokens::Type::Small.font()).color(c(C::Warn)));
    }
    let mut now = secs;
    if parts != clock_parts(secs) {
        if let Some(n) = clock_secs(&parts) {
            now = n;
            *cell = now.to_string();
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (now, parts)));
}

fn guild_offer_hint(ui: &mut egui::Ui, s: &Shell, draft: &Draft) {
    if s.seat != crate::state::SEATS[1] {
        return;
    }
    for line in offer_lines(s, &draft.quotes) {
        galeed_ui::states::hint(ui, &line);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
}

pub fn offer_lines(s: &Shell, quotes: &[Quote]) -> Vec<String> {
    let mut short: Vec<(u64, Vec<u64>)> = Vec::new();
    for q in quotes {
        let chain = q.chain();
        let Some(floor) = s.offer_floor(chain) else { continue };
        if !q.cell(&[amanah::field::OFFER_WINDOW]).and_then(|v| v.trim().parse::<u64>().ok()).is_some_and(|w| w > 0 && w < floor) || short.iter().any(|(_, on)| on.contains(&chain)) {
            continue;
        }
        match short.iter_mut().find(|(f, _)| *f == floor) {
            Some((_, on)) => on.push(chain),
            None => short.push((floor, vec![chain])),
        }
    }
    let many = s.chains_now().len() > 1;
    let line = |(floor, on): &(u64, Vec<u64>)| {
        let says = fill1(Key::GuildOfferWindowShort, &s.duration_text(*floor));
        if many { format!("{} \u{b7} {says}", chains_named(s, on)) } else { says }
    };
    short.iter().map(line).collect()
}

pub(crate) fn text_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &mut Draft) {
    let mut import = false;
    note_editor_with(ui, "amanah.text", &mut draft.text_md, 400.0, Key::StudioTextChars, None, "", |ui| {
        import = crate::window::desk::keys::key(ui, t(Key::StudioTextImport), galeed_ui::button::Role::Plain, true).clicked();
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::common::details_card(ui, "studio.text.raw", &[(t(Key::StudioScrollDigest), galeed_ui::kv::Val::mono(amanah::text_sha256(&draft.text_md)))]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    templates_card(ui, s, draft);
    if let Some(path) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new("studio.text.pick"), import.then_some(crate::platform::Pick::File)) {
        {
            match amanah::import_text(std::path::Path::new(&path), &draft.text_md) {
                Ok(got) => {
                    draft.text_md = got;
                    s.toast.say(t(Key::DoneImported));
                    crate::desk_trace::mark(galeed::marks::Feature::J2);
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}

pub(crate) fn note_editor(ui: &mut egui::Ui, id: &str, md: &mut String, height: f32, count: Key, max: Option<usize>) {
    note_editor_with(ui, id, md, height, count, max, "", |_| {});
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn note_editor_with(ui: &mut egui::Ui, id: &str, md: &mut String, height: f32, count: Key, max: Option<usize>, hint: &str, extra: impl FnOnce(&mut egui::Ui)) {
    galeed_ui::card::card_pad(ui, egui::vec2(0.0, 0.0), |ui| {
        let tools = TOOL_KEYS.map(|k| t(k));
        galeed_ui::own::mdedit::md_editor_hinted(ui, id, md, tools, height, hint, extra);
        galeed_ui::paint::rule(ui, 0.0);
        let n = amanah::char_count(md);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(fill1(count, &n.to_string())).font(galeed_ui::tokens::Type::Tiny.font()).color(c(if max.is_some_and(|m| n > m) { C::Bad } else { C::Ink3 })));
        });
    });
}

pub const TOOL_KEYS: [Key; 7] =
    [Key::StudioToolHeading, Key::StudioToolBold, Key::StudioToolItalic, Key::StudioToolList, Key::StudioToolOrdered, Key::StudioToolQuote, Key::StudioToolCode];


const PUBLISH_ASK: &str = "studio-publish";

fn go_key(next: usize) -> Key {
    match next {
        1 => Key::StudioGoAnchor,
        2 => Key::StudioGoDoc,
        _ => Key::StudioGoRegister,
    }
}


#[cfg(test)]
mod go_key_tests {
    #[test]
    fn each_step_says_what_it_does() {
        use crate::lang::{t, Key};
        assert_eq!([super::go_key(1), super::go_key(2), super::go_key(3)], [Key::StudioGoAnchor, Key::StudioGoDoc, Key::StudioGoRegister]);
        assert!(t(Key::StudioGoAnchor) != t(Key::StudioGoDoc) && t(Key::StudioGoDoc) != t(Key::StudioGoRegister));
    }
}

fn publish_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &Draft) {
    let Some(versions) = super::versions_or_say(ui, s) else { return };
    let blockers = amanah::publish_blockers(draft, s.rooted());
    let mut go = false;
    let mut preview = false;

    let latest = amanah::personal(&versions).last().cloned();
    let templates = s.account().and_then(|a| amanah::templates_read(&s.data, &a));
    let unchanged = |v: &amanah::Version| templates.as_deref().is_some_and(|tp| amanah::unchanged(v, draft, tp));
    let same = s.cross.have_doc && s.cross.entry_matches && latest.as_ref().is_some_and(|l| unchanged(l));
    let subject = amanah::subject(&versions, &s.pipeline, same, unchanged);
    let next_version = match subject {
        amanah::Subject::Publish(n) | amanah::Subject::InFlight(n) | amanah::Subject::Published(n) => n,
    };
    let title = match subject {
        amanah::Subject::Published(n) => fill1(Key::StudioPublishedSame, &(n as usize).to_string()),
        amanah::Subject::Publish(n) | amanah::Subject::InFlight(n) => fill1(Key::StudioPublishTitle, &(n as usize).to_string()),
    };
    let (marks, card_key) = amanah::publish_card(subject, &s.pipeline);
    let first = card_key == amanah::CardKey::Publish;
    let mut to_fees = false;
    if first && !blockers.is_empty() {
        galeed_ui::card::form(ui, |ui, fm| {
            for b in &blockers {
                let (what, at) = match draft.quotes.get(b.item).filter(|_| b.block == amanah::BLOCK_QUOTES) {
                    Some(q) => {
                        (cell_words(q, b.row, b.why), quote_title(s, q))
                    }
                    None => (super::said(b.why).to_string(), format!("{} · {} · {}", b.item + 1, super::said(b.block), b.row + 1)),
                };
                if fm.row_with(ui, Some(Mark::Bad), &what, "", galeed_ui::card::Value::NavWith(&at), |_| {}).clicked() {
                    to_fees = b.block == amanah::BLOCK_QUOTES;
                }
            }
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if to_fees {
        s.studio_tab = 2;
    }
    let busy = s.worker.busy();
    let whose = s.account();
    let owed = super::owed_now(s);
    let current = latest.as_ref().map(|l| l.entry_id.clone()).unwrap_or_default();
    let missing: Vec<Option<String>> = (0..amanah::STEPS.len()).map(|i| (marks[i] == amanah::StepState::Done).then(|| super::owed_on(s, &amanah::step_owed(i, &current, &owed))).flatten()).collect();
    let doc_missing = missing[3].is_some();
    let version_missing = missing[1].as_ref().map(|_| crate::owed::whys_of_guild(&owed, &current)).unwrap_or_default();
    let mut again = false;
    crate::window::desk::common::section(ui, &title, "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for (i, key) in amanah::STEPS.iter().enumerate() {
                let mark = match marks[i] {
                    amanah::StepState::Done if missing[i].is_some() => Mark::Warn,
                    amanah::StepState::Done => Mark::Ok,
                    amanah::StepState::Failed => Mark::Bad,
                    amanah::StepState::Running => Mark::Busy,
                    amanah::StepState::Waiting => Mark::Todo,
                };
                fm.key(("publish-step", &whose, next_version, i));
                fm.row_with(ui, Some(mark), &super::said_in(Key::of_studio_step(key), key), missing[i].as_deref().unwrap_or_default(), galeed_ui::card::Value::None, |_| {});
            }
            if matches!(subject, amanah::Subject::InFlight(_)) && s.pipeline.minted.as_deref().is_some_and(|m| !m.same_said(draft, &s.templates)) {
                fm.note(ui, t(Key::StudioPublishingMinted));
            }
            fm.keys(ui, |ui| {
                match card_key {
                    amanah::CardKey::Publish => {
                        if crate::window::desk::keys::write_key(ui, t(Key::SettingsArchivePublish), galeed_ui::button::Role::Guide, !busy && blockers.is_empty()).clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(PUBLISH_ASK), true));
                        }
                    }
                    amanah::CardKey::Step(next) => {
                        go = crate::window::desk::keys::key(ui, t(go_key(next)), galeed_ui::button::Role::Secondary, !busy).clicked();
                    }
                    amanah::CardKey::None if doc_missing => {
                        again = crate::window::desk::keys::write_key(ui, t(Key::StudioDocRepublish), galeed_ui::button::Role::Guide, !busy).clicked();
                    }
                    amanah::CardKey::None => {}
                }
                preview = crate::window::desk::keys::key(ui, t(Key::StudioScrollOpen), galeed_ui::button::Role::Secondary, true).clicked();
            });
            let produced: Vec<(String, String)> = amanah::STEPS
                .iter()
                .enumerate()
                .filter(|(i, _)| marks[*i] == amanah::StepState::Done && !s.pipeline.note[*i].is_empty())
                .map(|(i, key)| (super::said_in(Key::of_studio_step(key), key), s.pipeline.note[i].clone()))
                .collect();
            if !produced.is_empty() {
                let raw: Vec<(&str, galeed_ui::kv::Val)> = produced.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
                crate::window::common::details_row(ui, fm, "studio.publish.raw", &raw);
            }
        });
    });
    if again {
        ask_to_sign(s, crate::state::SignAsked::Document);
    }
    if !version_missing.is_empty() && !current.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        missing_card(ui, s, &current, &version_missing);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    card_section(ui, s);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    versions_section(ui, s, &versions);
    if ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(PUBLISH_ASK))).unwrap_or(false) {
        let body = vec![t(Key::StudioPublishSays).to_string(), t(Key::StudioPublishFourSteps).to_string()];
        let rows = vec![
            (t(Key::PrecedentVenue).to_string(), fill1(Key::StudioPublishVenues, &venues_joined(draft).len().to_string())),
            (t(Key::GuildTabFees).to_string(), super::covpages::quotes_say(super::covpages::sets_of(s, &draft.quotes).len())),
            (t(Key::StudioTabText).to_string(), fill1(Key::StudioTextChars, &(amanah::char_count(&draft.text_md)).to_string())),
        ];
        let raw = vec![(t(Key::StudioScrollDigest).to_string(), amanah::text_sha256(&draft.text_md))];
        let title = fill1(Key::StudioPublishConfirm, &(next_version as usize).to_string());
        let c = crate::window::desk::sheets::Confirm { id: PUBLISH_ASK, title: &title, body: &body, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::StudioPublishGo), enabled: !s.worker.busy(), ..Default::default() };
        if let Some(yes) = crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            ui.ctx().data_mut(|d| d.remove::<bool>(egui::Id::new(PUBLISH_ASK)));
            if yes && s.pipeline.minted_here() && s.pipeline.done() {
                s.publish_again();
            }
            go = go || yes;
        }
    }
    if preview {
        s.scroll.open = true;
    }
    if let Some(i) = publish_turn(s, go) {
        crate::desk_trace::mark(galeed::marks::Feature::J3);
        let started = next_step(ui.ctx(), s, draft, i);
        publish_started(s, started);
    }
}

pub fn publish_turn(s: &mut Shell, pressed: bool) -> Option<usize> {
    if pressed {
        s.publishing = true;
        let running = s.pipeline.state.iter().any(|x| *x == amanah::StepState::Running);
        return if s.worker.busy() || running { None } else { s.pipeline.next() };
    }
    if publish_continues(s) { s.pipeline.next() } else { None }
}

pub fn publish_started(s: &mut Shell, started: bool) {
    if !started {
        s.publishing = false;
    }
}

fn versions_section(ui: &mut egui::Ui, s: &mut Shell, versions: &[amanah::Version]) {
    let cols = [Col::new(t(Key::Version)), Col::new(t(Key::ColSeq)), Col::new(t(Key::StudioVersionsChange))];
    let n = versions.len();
    let shown = galeed_ui::own::more::shown(ui, "studio.versions", n, crate::window::desk::common::PAST_FIRST);
    let row_of = |k: usize| {
        let i = n - 1 - k;
        let v = &versions[i];
        let change = match i.checked_sub(1).and_then(|j| versions.get(j)) {
            Some(older) => fill1(Key::StudioVersionsChanged, &(amanah::diff(&older.body, &v.body).len()).to_string()),
            None => t(Key::StudioVersionsFirst).to_string(),
        };
        vec![Cell::Text(fill1(Key::GuildVersion, &(v.version as usize).to_string())), Cell::Seq(v.seq), Cell::Note(change)]
    };
    let generation = crate::window::desk::common::gen_of(s, (n, shown));
    crate::window::desk::common::section(ui, t(Key::StudioVersions), "", |ui| {
        if let Some(k) = crate::window::desk::common::rows(ui, "studio.versions", &cols, true, true, t(Key::StudioBoundNone), generation, shown, row_of).row {
            if let Some(v) = versions.get(n - 1 - k) {
                s.push(crate::desk_nav::Frame::Covenant(v.entry_id.clone()));
            }
        }
        let left = galeed_ui::own::more::left(ui, "studio.versions", n, crate::window::desk::common::PAST_FIRST);
        galeed_ui::own::more::foot(ui, "studio.versions", n, crate::window::desk::common::PAST_FIRST, crate::window::desk::common::PAST_STEP, &fill1(Key::MoreLeft, &left.to_string()), t(Key::MoreLoad));
    });
}

pub fn publish_on(ctx: &egui::Context, s: &mut Shell) {
    if s.locked() || !publish_continues(s) {
        return;
    }
    let (Some(i), Some(draft)) = (s.pipeline.next(), s.pipeline.minted.clone()) else { return };
    let started = next_step(ctx, s, &draft, i);
    publish_started(s, started);
}

pub fn publish_continues(s: &mut Shell) -> bool {
    let failed = s.pipeline.state.iter().any(|x| *x == amanah::StepState::Failed);
    if failed || s.pipeline.next().is_none() {
        s.publishing = false;
    }
    let running = s.pipeline.state.iter().any(|x| *x == amanah::StepState::Running);
    s.publishing && !running && !s.worker.busy() && matches!(s.pipeline.next(), Some(1..=3))
}

fn next_step(ctx: &egui::Context, s: &mut Shell, draft: &Draft, i: usize) -> bool {
    let what = s.publish_step(i, draft);
    let started = crate::desk_action::signing(ctx, s, what);
    if started {
        s.pipeline.state[i] = amanah::StepState::Running;
    }
    crate::desk_trace::mark(galeed::marks::Feature::J3);
    started
}

pub fn sign_job(ctx: &egui::Context, s: &mut Shell, what: Signing) -> bool {
    crate::desk_action::signing(ctx, s, what)
}

pub fn batch_job(ctx: &egui::Context, s: &mut Shell, what: Signing) -> bool {
    crate::desk_action::signing_in_run(ctx, s, what)
}

pub fn batch_tick(s: &mut Shell) {
    crate::desk_action::apply(s, None, crate::desk_action::Action::CheckRuns);
}

pub fn row_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    row_field_hinted(ui, label, value, "");
}

pub fn row_field_hinted(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    crate::window::desk::common::field(ui, label, None, |ui| {
        galeed_ui::input::line(ui, value, hint);
    });
    ui.add_space(galeed_ui::tokens::S3);
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_venues_tests.rs"]
mod venues_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_accept_tests.rs"]
mod accept_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_unsaved_tests.rs"]
mod unsaved_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_sign_tests.rs"]
mod sign_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_spacing_tests.rs"]
mod spacing_tests;

pub(crate) fn code_words(got: Option<&Result<Option<String>, String>>, typed: &str) -> Option<(Mark, String)> {
    match got? {
        Ok(Some(_)) if typed.trim().is_empty() => Some((Mark::Todo, t(Key::StudioCodeEmpty).to_string())),
        Ok(Some(h)) if h.eq_ignore_ascii_case(typed.trim()) => Some((Mark::Ok, t(Key::StudioCodeSame).to_string())),
        Ok(Some(_)) => Some((Mark::Warn, t(Key::StudioCodeDiffers).to_string())),
        Ok(None) => Some((Mark::Warn, t(Key::StudioCodeNone).to_string())),
        Err(why) => Some((Mark::Bad, super::refusal_sentence(&crate::actions::Refusal::named(why.clone())))),
    }
}

fn cell_words(q: &Quote, cell: usize, why: &str) -> String {
    let field = q.fields().get(cell).map(|(_, n)| q.words(n).map_or_else(|| n.clone(), |k| t(k).to_string())).unwrap_or_default();
    if field.is_empty() {
        super::said(why).to_string()
    } else {
        format!("{field} · {}", super::said(why))
    }
}

pub fn missing_card(ui: &mut egui::Ui, s: &mut Shell, entry_id: &str, whys: &[(u64, String)]) {
    let Some(role) = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == s.seat) else { return };
    let mut go = false;
    galeed_ui::card::form(ui, |ui, fm| {
        for (chain, why) in whys {
            let said = if why.is_empty() { String::new() } else { super::refusal_sentence(&crate::actions::Refusal::named(why.clone())) };
            fm.row_with(ui, Some(Mark::Warn), &super::owed_on(s, &[*chain]).unwrap_or_default(), &said, galeed_ui::card::Value::None, |_| ());
        }
        fm.keys(ui, |ui| go = crate::window::desk::keys::write_key(ui, t(Key::AlignFix), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked());
    });
    if go {
        let what = crate::work::DeskJob::AlignFix { role, only: None, entry: Some(entry_id.to_string()), at: super::now() };
        let _ = crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Desk { what });
    }
}

pub(crate) fn ask_to_sign(s: &mut Shell, what: crate::state::SignAsked) {
    (s.sign_asked, s.sign_figures) = (Some(what), None);
}

pub(crate) fn sign_confirm(ctx: &egui::Context, s: &mut Shell, what: crate::state::SignAsked) {
    use crate::state::SignAsked;
    if s.sign_asked != Some(what) {
        return;
    }
    if s.sign_figures.is_none() && !s.reading_now(crate::desk_task::Read::SignFigures) {
        let (data, w) = (s.data.clone(), s.line_first());
        let Some(who) = s.signer() else { return s.sign_asked = None };
        crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::SignFigures, move || {
            let got = if what == SignAsked::Document { crate::publish::doc_figures(&data, &who, &w) } else { crate::publish::bind_figures(&data, &who, &w) };
            Box::new(move |s: &mut Shell| {
                if s.sign_asked == Some(what) {
                    s.sign_figures = Some(got);
                }
            })
        });
    }
    let title = t(if what == SignAsked::Document { Key::StudioDocRepublish } else { Key::BindGo });
    let chain = s.wire.chain_id;
    let rows: Vec<(String, String)> = match &s.sign_figures {
        Some(Ok(f)) => vec![
            (t(Key::SetChain).to_string(), f.chains.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect::<Vec<_>>().join(t(Key::ListJoin))),
            (t(Key::CarryColCount).to_string(), f.sends.to_string()),
            (t(Key::StampGas).to_string(), crate::own::gas_said(Some(chain), &crate::window::common::eth_cap(f.wei))),
        ],
        got => vec![(t(Key::StampGas).to_string(), super::roster::fee_not_figured(got.as_ref().and_then(|r| r.as_ref().err()).map(String::as_str), got.is_none()))],
    };
    let fell = matches!(&s.sign_figures, Some(Ok(f)) if f.fell_back);
    let body: Vec<String> = fell.then(|| t(Key::RosterFeeFallback).to_string()).into_iter().collect();
    let raw: Vec<(String, String)> = super::roster::fee_why(s.sign_figures.as_ref().and_then(|r| r.as_ref().err()).map(String::as_str)).into_iter().collect();
    let c = crate::window::desk::sheets::Confirm { id: "sign.again", title, body: &body, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: title, enabled: s.sign_figures.is_some() && !s.worker.busy(), ..Default::default() };
    if let Some(yes) = crate::window::desk::sheets::confirm(ctx, &c) {
        s.sign_asked = None;
        if yes {
            let what = if what == SignAsked::Document { crate::work::Signing::DocRepublish { wire: s.line_first() } } else { crate::work::Signing::BindKey { wire: s.line_first(), now: super::now() } };
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
    }
}

pub(crate) fn card_section(ui: &mut egui::Ui, s: &mut Shell) {
    let before = s.card.clone();
    crate::window::desk::common::section(ui, t(Key::AlignDoc), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::ReadNetName), "", galeed_ui::card::Value::None, |ui| {
                galeed_ui::own::trail::field(ui, &mut s.card.name, "", galeed_ui::fields::Look::default());
            });
            fm.row_with(ui, None, t(Key::StudioCardHome), "", galeed_ui::card::Value::None, |ui| {
                galeed_ui::own::trail::field(ui, &mut s.card.home, "", galeed_ui::fields::Look { mono: true, ..Default::default() });
            });
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::StudioCardNote), "", |ui| {
        note_editor(ui, "studio.card.note", &mut s.card.note_md, 160.0, Key::StudioTextChars, None);
    });
    if s.card != before {
        if let Some(addr) = s.account() {
            if let Err(e) = crate::desk_action::save_judge_card(s, addr.clone(), s.card.clone(), before.clone()) {
                s.fail(crate::actions::Refusal::named(e));
            }
        }
        s.read_studio();
    }
    for why in s.doc_stale.clone() {
        galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, &super::said(why));
    }
    let (_, again) = galeed_ui::width::then_at(
        ui,
        galeed_ui::tokens::KEY_H,
        |ui| crate::window::desk::keys::write_key(ui, t(Key::StudioDocRepublish), galeed_ui::button::Role::Guide, (s.cross.have_doc || s.cross.owed) && !s.worker.busy()).clicked(),
        |ui, _| {
            let words = egui::RichText::new(t(Key::StudioCardSay)).font(galeed_ui::tokens::Type::Small.font()).color(galeed_ui::palette::c(galeed_ui::palette::C::Ink3));
            ui.add(egui::Label::new(words).wrap());
        },
    );
    if again {
        ask_to_sign(s, crate::state::SignAsked::Document);
    }
    if let Some(me) = s.account() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::rail::name_card(ui, s, &me);
    }
}

const READ_NEED: crate::desk_task::Read = crate::desk_task::Read::CarryNeed;

pub use crate::deskcore::studio::Said;

pub use crate::deskcore::studio::Fill;

pub use crate::deskcore::studio::NeedVenue;

pub use crate::deskcore::studio::NeedToken;

pub use crate::deskcore::studio::NeedFor;

pub use crate::deskcore::studio::Src;

pub use crate::deskcore::studio::Need;

impl Need {
    pub fn new(to: u64, to_name: String, of: NeedFor, title: String, src: Src) -> Need {
        Need { to, to_name, of, title, src, seeded: false, shown: false, venues: Vec::new(), tokens: Vec::new(), carried: Vec::new(), refused: None, evaluated: crate::align::Given::default() }
    }

    pub fn given(&self) -> crate::align::Given {
        given_of(&self.venues, &self.tokens)
    }

    pub fn rows(&self) -> bool {
        !self.venues.is_empty() || !self.tokens.is_empty()
    }

    pub fn busy(&self) -> bool {
        self.venues.iter().any(|v| v.fill == Fill::Checking) || self.tokens.iter().any(|t| t.fill == Fill::Checking)
    }

    pub fn bad(&self) -> bool {
        let held = |typed: &str, fill: &Fill| !typed.trim().is_empty() && *fill != Fill::Ok;
        self.refused.is_some() || self.venues.iter().any(|v| held(&v.typed, &v.fill)) || self.tokens.iter().any(|t| held(&t.typed, &t.fill))
    }

    pub fn can_go(&self, reading: bool) -> bool {
        self.seeded && !reading && !self.busy() && !self.bad() && (self.of == NeedFor::Carry || self.venues.iter().all(|v| v.fill == Fill::Ok))
    }

    pub fn name_of(&self, part: &str) -> Option<&str> {
        self.venues.iter().find(|v| v.part.eq_ignore_ascii_case(part)).map(|v| v.name.as_str())
    }
}

pub fn from_block(typed: &str) -> Option<crate::align::FromBlock> {
    let t = typed.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u64>().ok().and_then(crate::align::FromBlock::of)
}

pub fn from_fill(typed: &str) -> Fill {
    if typed.trim().is_empty() {
        Fill::Empty
    } else if from_block(typed).is_some() {
        Fill::Checking
    } else {
        Fill::Bad(Said::Form)
    }
}

pub fn check_start(typed: &str) -> Fill {
    let at = typed.trim().to_ascii_lowercase();
    if at.is_empty() {
        Fill::Empty
    } else if galeed::hexform::is_hex20(&at) {
        Fill::Checking
    } else {
        Fill::Bad(Said::Form)
    }
}

pub fn given_of(venues: &[NeedVenue], tokens: &[NeedToken]) -> crate::align::Given {
    let mut g = crate::align::Given::default();
    for v in venues.iter().filter(|v| v.fill == Fill::Ok) {
        if v.standard {
            if let Some(b) = from_block(&v.typed) {
                g.from_blocks.push((v.code.clone(), b));
            }
        } else {
            g.venues.push((v.part.clone(), v.typed.trim().to_ascii_lowercase()));
        }
    }
    for t in tokens.iter().filter(|t| t.fill == Fill::Ok) {
        g.tokens.push((t.address.clone(), t.typed.trim().to_ascii_lowercase()));
    }
    g
}

pub fn venue_check(reads: &dyn crate::align::Reads, typed: &str, code: &str) -> Fill {
    let at = typed.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex20(&at) {
        return Fill::Bad(Said::Form);
    }
    match reads.code_hash(&at) {
        Ok(Some(h)) if h.eq_ignore_ascii_case(code) => Fill::Ok,
        Ok(Some(_)) => Fill::Bad(Said::OtherCode),
        Ok(None) => Fill::Bad(Said::NoCode),
        Err(why) => Fill::Bad(Said::Unread(why)),
    }
}

pub fn standard_check(reads: &dyn crate::align::Reads, typed: &str, code: &str, to: u64) -> Fill {
    use galeed_venue::deployment::NoFirst;
    if from_block(typed).is_none() {
        return from_fill(typed);
    }
    match crate::align::standard_there(reads, code, to) {
        Ok(()) => Fill::Ok,
        Err(NoFirst::NoCode) => Fill::Bad(Said::NoCode),
        Err(_) => Fill::Bad(Said::Unread(crate::align::R_STANDARD_UNREAD.to_string())),
    }
}

pub fn token_check(reads: &dyn crate::align::Reads, typed: &str, decimals: u8) -> Fill {
    let at = typed.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex20(&at) {
        return Fill::Bad(Said::Form);
    }
    let read = reads.token(&at);
    match crate::tokens::checked_as(read, decimals) {
        Ok(_) => Fill::Ok,
        Err(why) => match why.split_once(crate::lang::DETAIL_JOIN) {
            Some((head, got)) if head == crate::tokens::R_DECIMALS_MISMATCH => got.parse().map_or(Fill::Bad(Said::Unread(why.clone())), |d| Fill::Bad(Said::Decimals(d))),
            _ if why == crate::tokens::R_NO_CODE => Fill::Bad(Said::NoCode),
            _ if matches!(read, crate::tokens::Reading::NoDecimals | crate::tokens::Reading::Unreachable | crate::tokens::Reading::OneNode) => Fill::Bad(Said::Read(read)),
            _ => Fill::Bad(Said::Unread(why)),
        },
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eval {
    pub seed: Option<Vec<NeedVenue>>,
    pub venues: Vec<(String, String, Fill)>,
    pub checked: Vec<(u64, String, String, Fill)>,
    pub tokens: Vec<NeedToken>,
    pub carried: Vec<(String, usize)>,
    pub given: crate::align::Given,
    pub refused: Option<String>,
}

type Solved = (Vec<String>, Vec<amanah::LeftQuote>);

fn solve(data: &std::path::Path, reads: &dyn crate::align::Reads, src: &Src, to: u64, given: &crate::align::Given) -> Result<Solved, String> {
    match src {
        Src::Body(body) => crate::align::carry_venues(data, reads, body, to, given).map(|m| (m.left, m.quotes_left)),
        Src::Draft(draft, venue) => match crate::align::carry_draft(data, reads, draft, venue, to, given) {
            Ok(m) => Ok((m.moved.left, m.moved.quotes_left)),
            Err(why) if why.split(crate::lang::DETAIL_JOIN).next() == Some(crate::panel::R_NO_TARGET) => Ok((venue.split(amanah::KEY_SEP).nth(1).map(str::to_ascii_lowercase).into_iter().collect(), Vec::new())),
            Err(why) => Err(why),
        },
    }
}

fn src_items(src: &Src) -> Vec<(u64, String, String, bool)> {
    let lower = |v: &galeed::json::Value, k: &str| v.get(k).and_then(galeed::json::Value::as_str).unwrap_or_default().trim().to_ascii_lowercase();
    match src {
        Src::Body(body) => {
            let mut out = Vec::new();
            for (list, standard) in [(amanah::member::VENUES, false), (amanah::member::STANDARDS, true)] {
                let Some(galeed::json::Value::Arr(items)) = body.get(list) else { continue };
                for i in items {
                    let Some(galeed::json::Value::Int(chain)) = i.get(amanah::member::CHAIN_ID) else { continue };
                    let code = lower(i, "codeHash");
                    let part = if standard { code.clone() } else { lower(i, amanah::member::CONTRACT) };
                    out.push((*chain, part, code, standard));
                }
            }
            out
        }
        Src::Draft(draft, venue) => draft.items.iter().filter(|it| venue_key(it).eq_ignore_ascii_case(venue)).map(|it| (it.chain_id, it.key_part().trim().to_ascii_lowercase(), it.code_hash.trim().to_ascii_lowercase(), it.standard)).collect(),
    }
}

fn src_quotes(src: &Src) -> Vec<String> {
    match src {
        Src::Body(body) => match body.get(amanah::member::QUOTES) {
            Some(galeed::json::Value::Obj(q)) => q.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        },
        Src::Draft(draft, _) => draft.quotes.iter().map(|q| q.key.clone()).collect(),
    }
}

fn of_venue(key: &str, chain: u64, part: &str) -> bool {
    let mut p = key.split(amanah::KEY_SEP);
    p.next().and_then(|c| c.parse::<u64>().ok()) == Some(chain) && p.next().is_some_and(|v| v.eq_ignore_ascii_case(part))
}

fn seed_rows(src: &Src, to: u64, left: &[String]) -> Vec<NeedVenue> {
    let items = src_items(src);
    let quotes = src_quotes(src);
    let mut out: Vec<NeedVenue> = Vec::new();
    for id in left {
        let Some((chain, part, code, standard)) = items.iter().find(|(c, p, ..)| *c != to && p.eq_ignore_ascii_case(id)) else { continue };
        if out.iter().any(|v| v.part == *part) {
            continue;
        }
        let n = quotes.iter().filter(|k| of_venue(k, *chain, part)).count();
        out.push(NeedVenue { chain: *chain, part: part.clone(), code: code.clone(), standard: *standard, name: String::new(), quotes: n, typed: String::new(), fill: Fill::Empty });
    }
    out
}

fn wanted_tokens(data: &std::path::Path, left: &[amanah::LeftQuote]) -> Vec<NeedToken> {
    let mut tables: Vec<(u64, crate::tokens::Coins)> = Vec::new();
    let mut out: Vec<NeedToken> = Vec::new();
    for q in left {
        let Some(chain) = q.key.split(amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) else { continue };
        let address = q.token.trim().to_ascii_lowercase();
        if out.iter().any(|t| t.chain == chain && t.address == address) {
            continue;
        }
        if !tables.iter().any(|(c, _)| *c == chain) {
            tables.push((chain, crate::tokens::list(data, chain)));
        }
        let Some(row) = tables.iter().find(|(c, _)| *c == chain).and_then(|(_, rows)| rows.iter().find(|r| r.address.eq_ignore_ascii_case(&address))) else { continue };
        let Some(decimals) = row.decimals else { continue };
        out.push(NeedToken { chain, address, label: row.label.clone(), decimals, typed: String::new(), fill: Fill::Empty });
    }
    out
}

pub fn need_eval(data: &std::path::Path, reads: &dyn crate::align::Reads, src: &Src, to: u64, venues: &[NeedVenue], tokens: &[NeedToken], seed: bool) -> Eval {
    let mut out = Eval::default();
    let mut venues = venues.to_vec();
    if seed {
        match solve(data, reads, src, to, &crate::align::Given::default()) {
            Ok((left, _)) => {
                venues = seed_rows(src, to, &left);
                for v in venues.iter_mut().filter(|v| v.standard) {
                    match crate::align::standard_found(reads, &v.code, to) {
                        Some(Ok(b)) => {
                            v.typed = b.get().to_string();
                            v.fill = Fill::Ok;
                        }
                        Some(Err(e)) => v.fill = Fill::Bad(Said::Unfound(crate::own::start_said(&e))),
                        None => {}
                    }
                }
            }
            Err(why) => {
                out.seed = Some(Vec::new());
                out.refused = Some(why);
                return out;
            }
        }
        out.seed = Some(venues.clone());
    }
    for v in venues.iter_mut().filter(|v| v.fill == Fill::Checking) {
        v.fill = if v.standard { standard_check(reads, &v.typed, &v.code, to) } else { venue_check(reads, &v.typed, &v.code) };
        out.venues.push((v.part.clone(), v.typed.clone(), v.fill.clone()));
    }
    let mut tokens = tokens.to_vec();
    for t in tokens.iter_mut().filter(|t| t.fill == Fill::Checking) {
        t.fill = token_check(reads, &t.typed, t.decimals);
        out.checked.push((t.chain, t.address.clone(), t.typed.clone(), t.fill.clone()));
    }
    let wanted = match solve(data, reads, src, to, &given_of(&venues, &[])) {
        Ok((_, left)) => wanted_tokens(data, &left),
        Err(why) => {
            out.refused = Some(why);
            out.given = given_of(&venues, &[]);
            return out;
        }
    };
    out.tokens = wanted.into_iter().map(|w| tokens.iter().find(|t| t.chain == w.chain && t.address == w.address).cloned().unwrap_or(w)).collect();
    let given = given_of(&venues, &out.tokens);
    match solve(data, reads, src, to, &given) {
        Ok((left, quotes_left)) => {
            out.carried = venues
                .iter()
                .filter(|v| !left.iter().any(|l| l.eq_ignore_ascii_case(&v.part)))
                .map(|v| (v.part.clone(), v.quotes.saturating_sub(quotes_left.iter().filter(|q| of_venue(&q.key, v.chain, &v.part)).count())))
                .collect();
        }
        Err(why) => out.refused = Some(why),
    }
    out.given = given;
    out
}

pub fn need_seeded(data: &std::path::Path, reads: &dyn crate::align::Reads, src: &Src, to: u64, kept: &crate::align::Given) -> Eval {
    let first = need_eval(data, reads, src, to, &[], &[], true);
    let Some(mut rows) = first.seed.clone().filter(|_| !kept.is_empty() && first.refused.is_none()) else { return first };
    for v in rows.iter_mut() {
        let typed = if v.standard {
            kept.from_blocks.iter().find(|(c, _)| c.eq_ignore_ascii_case(&v.code)).map(|(_, b)| b.get().to_string())
        } else {
            kept.venues.iter().find(|(p, _)| p.eq_ignore_ascii_case(&v.part)).map(|(_, a)| a.clone())
        };
        if let Some(typed) = typed {
            v.fill = if v.standard { from_fill(&typed) } else { check_start(&typed) };
            v.typed = typed;
        }
    }
    let second = need_eval(data, reads, src, to, &rows, &[], false);
    for (part, typed, fill) in &second.venues {
        if let Some(v) = rows.iter_mut().find(|v| v.part == *part && v.typed == *typed) {
            v.fill = fill.clone();
        }
    }
    let mut tokens = second.tokens.clone();
    for t in tokens.iter_mut() {
        if let Some((_, new)) = kept.tokens.iter().find(|(old, _)| old.eq_ignore_ascii_case(&t.address)) {
            t.fill = check_start(new);
            t.typed = new.clone();
        }
    }
    let third = need_eval(data, reads, src, to, &rows, &tokens, false);
    Eval { seed: Some(rows), venues: Vec::new(), checked: Vec::new(), ..third }
}

pub fn need_landed(s: &mut Shell, to: u64, of: &NeedFor, out: Eval) {
    let Some(mut need) = s.need.take() else { return };
    if need.to != to || need.of != *of {
        s.need = Some(need);
        return;
    }
    let Eval { seed, venues, checked, tokens, carried, given, refused } = out;
    if let Some(mut rows) = seed.filter(|_| !need.seeded) {
        for v in rows.iter_mut() {
            v.name = crate::window::desk::cases::venue_word(s, v.chain, &v.part);
        }
        need.venues = rows;
        need.seeded = true;
    }
    for (part, typed, fill) in venues {
        if let Some(v) = need.venues.iter_mut().find(|v| v.part == part && v.typed == typed && v.fill == Fill::Checking) {
            v.fill = fill;
        }
    }
    let now = std::mem::take(&mut need.tokens);
    need.tokens = tokens
        .into_iter()
        .map(|w| match now.iter().find(|c| c.chain == w.chain && c.address == w.address) {
            Some(c) => {
                let mut c = c.clone();
                if let Some((.., fill)) = checked.iter().find(|(ch, a, ty, _)| *ch == c.chain && *a == c.address && *ty == c.typed && c.fill == Fill::Checking) {
                    c.fill = fill.clone();
                }
                c
            }
            None => w,
        })
        .collect();
    need.carried = carried;
    need.refused = refused;
    need.evaluated = given;
    s.need = Some(need);
}

fn need_wire(s: &Shell) -> Option<crate::publish::Wire> {
    let need = s.need.as_ref()?;
    match need.of {
        NeedFor::Carry => s.carry.as_ref().and_then(|c| crate::endpoints::record_line(&c.record)),
        NeedFor::Draft(_) => crate::endpoints::chain_line(&s.data, &s.account()?, need.to),
    }
}

pub fn need_run(ctx: &egui::Context, s: &mut Shell) {
    let wire = need_wire(s);
    let data = s.data.clone();
    let Some(need) = s.need.as_mut() else { return };
    need.evaluated = need.given();
    let Some(w) = wire else {
        need.seeded = true;
        need.refused = Some(crate::align::R_NO_NODE.to_string());
        for v in need.venues.iter_mut().filter(|v| v.fill == Fill::Checking) {
            v.fill = Fill::Bad(Said::Unread(crate::align::R_NO_NODE.to_string()));
        }
        for t in need.tokens.iter_mut().filter(|t| t.fill == Fill::Checking) {
            t.fill = Fill::Bad(Said::Unread(crate::align::R_NO_NODE.to_string()));
        }
        return;
    };
    let (src, to, of, venues, tokens, seed) = (need.src.clone(), need.to, need.of.clone(), need.venues.clone(), need.tokens.clone(), !need.seeded);
    crate::desk_action::read_again(s, Some(ctx), READ_NEED, move || {
        let out = need_eval(&data, &crate::align::OnWire(&w), &src, to, &venues, &tokens, seed);
        Box::new(move |s: &mut Shell| need_landed(s, to, &of, out))
    });
}

pub fn need_tick(ctx: &egui::Context, s: &mut Shell, launch: bool) {
    if launch || s.need.as_ref().is_some_and(|n| n.seeded && n.given() != n.evaluated) {
        need_run(ctx, s);
    }
}

fn venue_bad(w: &Said) -> String {
    match w {
        Said::Form => t(Key::RefusalTokenBadAddress).to_string(),
        Said::NoCode => t(Key::CheckNoContract).to_string(),
        Said::OtherCode | Said::Decimals(_) => t(Key::NeedOtherCode).to_string(),
        Said::Unread(why) => crate::window::own::why_said(why),
        Said::Read(read) => super::settings::reading_words(read),
        Said::Unfound(why) => why.clone(),
    }
}

fn address_field(ui: &mut egui::Ui, st: &mut galeed_ui::fields::Stack, label: &str, opt: &str, line: Option<(&str, bool)>, typed: &mut String, fill: &mut Fill, hint: &str) -> bool {
    let can = !typed.trim().is_empty() && !matches!(fill, Fill::Checking | Fill::Ok);
    let look = galeed_ui::fields::Look { mono: true, bad: matches!(fill, Fill::Bad(_)), ..Default::default() };
    let (resp, hit) = st.field(ui, label, Some(opt), line, |ui, w| galeed_ui::fields::joined(ui, typed, hint, w, look, Some(|ui: &mut egui::Ui| galeed_ui::fields::off(ui, !can, |ui| galeed_ui::fields::inner_key(ui, t(Key::NeedCheck), None).clicked()))));
    if resp.changed() {
        *fill = if typed.trim().is_empty() { Fill::Empty } else { Fill::Typed };
        return false;
    }
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if can && (hit == Some(true) || enter) {
        *fill = check_start(typed);
        return *fill == Fill::Checking;
    }
    false
}

fn venue_field(ui: &mut egui::Ui, v: &mut NeedVenue, to: &str, carried: &[(String, usize)], reading: bool) -> bool {
    let n = carried.iter().find(|(p, _)| p.eq_ignore_ascii_case(&v.part)).map(|(_, n)| *n);
    let counted = |k: Key| n.map(|n| (crate::lang::fill2(k, &n.to_string(), &v.quotes.to_string()), false)).or_else(|| reading.then(|| (t(Key::NeedChecking).to_string(), false)));
    let said: Option<(String, bool)> = match (&v.fill, v.standard) {
        (Fill::Ok, true) => counted(Key::NeedCarried),
        (Fill::Ok, false) => counted(Key::NeedSameCode),
        (Fill::Bad(Said::Unfound(why)), true) => Some((why.clone(), false)),
        (Fill::Bad(Said::NoCode | Said::OtherCode), true) => Some((t(Key::RefusalAlignStandardAbsent).to_string(), true)),
        (Fill::Bad(Said::Unread(_)), true) => Some((t(Key::RefusalAlignStandardUnread).to_string(), true)),
        (Fill::Bad(_), true) => Some((t(Key::NeedFromBad).to_string(), true)),
        (Fill::Empty | Fill::Typed, false) => Some((crate::lang_own::fill_chain(Key::NeedNotSame, to), false)),
        (Fill::Checking, _) => Some((t(Key::NeedChecking).to_string(), false)),
        (Fill::Bad(w), false) => Some((venue_bad(w), true)),
        _ => None,
    };
    let kind = t(if v.standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
    let opt = format!("{kind} \u{b7} {}", galeed_ui::card::short(&v.part));
    let mut go = false;
    galeed_ui::fields::stack(ui, |ui, st| {
        let line = said.as_ref().map(|(w, b)| (w.as_str(), *b));
        if v.standard {
            let hint = crate::lang_own::fill_chain(Key::NeedFromHint, to);
            let look = galeed_ui::fields::Look { mono: true, bad: matches!(v.fill, Fill::Bad(ref w) if !matches!(w, Said::Unfound(_))), ..Default::default() };
            let resp = st.field(ui, &v.name, Some(&opt), line, |ui, w| galeed_ui::fields::line(ui, &mut v.typed, &hint, w, look));
            if resp.changed() {
                v.fill = from_fill(&v.typed);
                go = v.fill == Fill::Checking;
            }
        } else {
            go = address_field(ui, st, &v.name, &opt, line, &mut v.typed, &mut v.fill, &crate::lang_own::fill_chain(Key::NeedAddrHint, to));
        }
    });
    go
}

fn token_field(ui: &mut egui::Ui, row: &mut NeedToken, to: &str, from: &str) -> bool {
    let said: Option<(String, bool)> = match &row.fill {
        Fill::Checking => Some((t(Key::NeedChecking).to_string(), false)),
        Fill::Ok => Some((fill1(Key::NeedTokenOk, &row.decimals.to_string()), false)),
        Fill::Bad(Said::NoCode) => Some((t(Key::NeedTokenNoCode).to_string(), true)),
        Fill::Bad(Said::Decimals(got)) => Some((crate::lang_own::fill_named(Key::NeedTokenDecimals, &[&got.to_string(), from, &row.decimals.to_string()], &[1]), true)),
        Fill::Bad(w) => Some((venue_bad(w), true)),
        Fill::Empty | Fill::Typed => None,
    };
    let opt = format!("{from} {}", galeed_ui::card::short(&row.address));
    let mut go = false;
    galeed_ui::fields::stack(ui, |ui, st| {
        let line = said.as_ref().map(|(w, b)| (w.as_str(), *b));
        go = address_field(ui, st, &row.label, &opt, line, &mut row.typed, &mut row.fill, &crate::lang_own::fill_chain(Key::NeedAddrHint, to));
    });
    go
}

use crate::window::desk::cases::chain_named;

pub fn need_cards(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    let reading = s.reading_now(READ_NEED);
    let Some(mut need) = s.need.take() else { return false };
    let froms: Vec<String> = need.tokens.iter().map(|r| chain_named(s, r.chain)).collect();
    let to = need.to_name.clone();
    let carried = need.carried.clone();
    let mut launch = false;
    if !need.seeded {
        galeed_ui::card::form(ui, |ui, f| {
            f.row_with(ui, Some(Mark::Busy), t(Key::NeedChecking), "", galeed_ui::card::Value::None, |_| ());
        });
    }
    if let Some(why) = &need.refused {
        galeed_ui::states::banner(ui, galeed_ui::states::Banner::Bad, &crate::window::own::why_said(why), |_| ());
    } else if need.seeded && !need.rows() {
        galeed_ui::paint::text(ui, t(Key::NeedNone), galeed_ui::tokens::Type::Note, c(C::Ink2));
    }
    if !need.venues.is_empty() {
        need_section(ui, &crate::lang_own::fill_chain(Key::NeedVenues, &to), |ui| {
            galeed_ui::card::form(ui, |ui, f| {
                for v in need.venues.iter_mut() {
                    f.key(("need-venue", v.chain, v.part.clone()));
                    f.panel(ui, |ui| launch |= venue_field(ui, v, &to, &carried, reading));
                }
            });
        });
    }
    if !need.tokens.is_empty() {
        if !need.venues.is_empty() {
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        need_section(ui, &crate::lang_own::fill_chain(Key::NeedTokens, &to), |ui| {
            galeed_ui::card::form(ui, |ui, f| {
                for (row, from) in need.tokens.iter_mut().zip(froms.iter()) {
                    f.key(("need-token", row.chain, row.address.clone()));
                    f.panel(ui, |ui| launch |= token_field(ui, row, &to, from));
                }
            });
        });
    }
    s.need = Some(need);
    launch
}

fn need_section<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let spacing = ui.ctx().global_style().spacing.item_spacing;
    ui.add_space(galeed_ui::tokens::S4);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let font = egui::FontId { family: galeed_ui::fonts::strong(), ..galeed_ui::tokens::Type::Small.font() };
        let words = galeed_ui::paint::wrapped(ui, title, font, c(C::Ink2), galeed_ui::tokens::Type::Small.line(), ui.available_width());
        ui.add(egui::Label::new(words));
        ui.add_space(galeed_ui::tokens::S1 - galeed_ui::tokens::S4);
        ui.spacing_mut().item_spacing = spacing;
        add(ui)
    })
    .inner
}

pub fn need_open(ctx: &egui::Context, s: &mut Shell, draft: &Draft, venue: String, to: u64, title: String) {
    let to_name = chain_named(s, to);
    s.need = Some(Need::new(to, to_name, NeedFor::Draft(venue.clone()), title, Src::Draft(draft.clone(), venue)));
    need_run(ctx, s);
}

pub fn need_sheet(ctx: &egui::Context, s: &mut Shell) {
    let Some(need) = s.need.as_ref().filter(|n| matches!(n.of, NeedFor::Draft(_))) else { return };
    let title = crate::lang_own::fill_named(Key::NeedTitleOne, &[&need.title, &need.to_name], &[1]);
    let sub = crate::lang_own::fill_chain(Key::NeedSubOne, &need.to_name);
    let can = need.can_go(s.reading_now(READ_NEED)) && !s.reading_now(crate::desk_task::Read::DraftCarry);
    let (mut add, mut cancel) = (false, false);
    let out = galeed_ui::sheet::show(
        ctx,
        galeed_ui::sheet::Spec::new("venue-carry", galeed_ui::tokens::SHEET_WIDE),
        s,
        |ui, s| {
            galeed_ui::sheet::title(ui, &title, &sub);
            need_cards(ui, s)
        },
        |ui, _| {
            add = galeed_ui::button::show(ui, galeed_ui::button::Key::new(t(Key::NeedToDraft), galeed_ui::button::Role::Primary).enabled(can)).clicked();
            cancel = crate::window::common::foot_cancel(ui, true);
        },
    );
    if cancel || out.esc {
        s.need = None;
        return;
    }
    need_tick(ctx, s, out.body);
    if add {
        draft_carry(ctx, s);
    }
}

fn draft_carry(ctx: &egui::Context, s: &mut Shell) {
    let wire = need_wire(s);
    let Some(need) = s.need.clone() else { return };
    let (Src::Draft(draft, venue), Some(w)) = (need.src.clone(), wire) else { return };
    let (data, given, to, name, to_name) = (s.data.clone(), need.given(), need.to, need.title.clone(), need.to_name.clone());
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::DraftCarry, move || {
        let got = crate::align::carry_draft(&data, &crate::align::OnWire(&w), &draft, &venue, to, &given);
        Box::new(move |s: &mut Shell| draft_carried(s, got, &name, &to_name))
    });
}

pub fn draft_carried(s: &mut Shell, got: Result<crate::align::DraftMoved, String>, name: &str, to_name: &str) {
    let m = match got {
        Ok(m) => m,
        Err(why) => return s.fail(crate::actions::Refusal::named(why)),
    };
    let guild = s.seat == crate::state::SEATS[1];
    let (kept, kept_roster) = (s.draft.clone(), s.roster.draft.clone());
    if guild {
        let Some(r) = s.roster.draft.as_mut() else { return s.fail(crate::actions::Refusal::named(crate::panel::R_NO_TARGET.to_string())) };
        r.terms_draft = m.draft.clone();
    } else {
        s.draft = Some(m.draft.clone());
    }
    let (name, to_name) = (name.to_string(), to_name.to_string());
    s.save_draft_then(None, Box::new(move |s, got| {
        if let Err(r) = got {
            (s.draft, s.roster.draft) = (kept, kept_roster);
            return s.fail(r);
        }
        if let Err(why) = crate::tokens::register(&s.data, &m.moved.fresh) {
            s.fail(crate::actions::Refusal::named(why));
        }
        s.need = None;
        s.refresh();
        let added: Vec<Quote> = m.draft.quotes.iter().filter(|q| venue_of(&q.key).eq_ignore_ascii_case(&m.venue)).cloned().collect();
        let said = super::covpages::quotes_and_coins(s, &added);
        s.toast.say(crate::lang::fill3(Key::NeedToDraftSaid, &name, &to_name, &said));
    }));
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_studio_need_tests.rs"]
mod need_tests;

#[cfg(test)]
mod across_tests {
    use super::*;

    fn no_table() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("gd-across-no-table-{}", std::process::id()))
    }

    #[test]
    fn a_quote_written_on_the_first_chain_is_written_for_the_same_venue_where_an_added_chain_has_none() {
        let item = |c: u64| amanah::Item { chain_id: c, contract: "0x00000000000000000000000000000000000000aa".into(), code_hash: format!("0x{}", "11".repeat(32)), ..amanah::Item::default() };
        let mut draft = Draft { items: vec![item(1), item(10)], ..Draft::default() };
        let part = item(1).key_part().to_string();
        draft.quotes.push(amanah::Quote { key: amanah::quote_key(1, &part, None), type_string: "(uint256 fee)".into(), cells: vec!["7".into()] });
        assert_eq!(quotes_across(&no_table(), &mut draft, &[1, 10]).wrote, 1);
        let on10 = draft.quotes.iter().find(|q| q.key == amanah::quote_key(10, &part, None)).expect("written for chain 10");
        assert_eq!(on10.cells, vec!["7".to_string()]);
        assert_eq!(quotes_across(&no_table(), &mut draft, &[1, 10]).wrote, 0, "already the same: nothing written");
        let mut own = draft.clone();
        own.quotes.iter_mut().find(|q| q.chain() == 10).expect("written for chain 10").cells = vec!["9".into()];
        let kept = own.clone();
        assert_eq!((quotes_across(&no_table(), &mut own, &[1, 10]).wrote, &own), (0, &kept), "victim: a guild whose own fee on chain 10 is written over by the first chain's, told the draft is saved");
        assert_eq!(quotes_across(&no_table(), &mut draft, &[1]).wrote, 0, "a home on one chain writes nothing");
        let mut lone = Draft { items: vec![item(1)], quotes: draft.quotes[..1].to_vec(), ..Draft::default() };
        assert_eq!(quotes_across(&no_table(), &mut lone, &[1, 10]).wrote, 0, "no such venue on 10: nothing");
        let stray = "0x00000000000000000000000000000000000000ee";
        let mut odd = Draft { items: vec![item(1), item(424_271)], quotes: vec![amanah::Quote { key: amanah::quote_key(1, &part, Some(stray)), type_string: "(uint256 fee)".into(), cells: vec!["7".into()] }], ..Draft::default() };
        let across = quotes_across(&no_table(), &mut odd, &[1, 424_271]);
        assert_eq!(across.wrote, 0);
        assert_eq!(across.left, vec![amanah::LeftQuote { chain: 424_271, key: amanah::quote_key(1, &part, Some(stray)), token: stray.into() }], "t22: the quote with no matching token is named as left behind, not dropped quietly");
    }

    fn preset_usdc(chain: u64) -> (String, String) {
        let p = crate::amanah::kinds::presets().first().expect("the shipped preset");
        let usdc = crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == chain && *l == "USDC").unwrap().2.to_ascii_lowercase();
        (p.quote_type.clone(), usdc)
    }

    const VENUE: &str = "0x00000000000000000000000000000000000000d1";

    fn priced(chain: u64, venue: &str, coin: &str, fee: &str) -> Quote {
        let ty = crate::amanah::kinds::presets().first().expect("the shipped preset").quote_type.clone();
        let token = crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == chain && *l == coin).expect("a factory coin").2.to_ascii_lowercase();
        let mut q = Quote::blank(&amanah::quote_key(chain, venue, Some(&token)), &ty);
        for (f, v) in [(&[amanah::field::TOKEN][..], token.as_str()), (&[amanah::field::RULING_WINDOW][..], "604800"), (&[amanah::field::OFFER_WINDOW][..], "3600"), (&amanah::field::FEE_FIXED[..], fee)] {
            q.set(f, v);
        }
        q
    }

    fn drafted(quotes: Vec<Quote>) -> Draft {
        let mut items: Vec<amanah::Item> = Vec::new();
        for q in &quotes {
            let it = amanah::Item { chain_id: q.chain(), contract: q.key.split(amanah::KEY_SEP).nth(1).unwrap_or_default().to_string(), ..amanah::Item::default() };
            if !items.contains(&it) {
                items.push(it);
            }
        }
        Draft { items, quotes, ..Draft::default() }
    }

    fn fees(d: &Draft) -> Vec<(u64, String, String)> {
        d.quotes.iter().map(|q| (q.chain(), crate::tokens::FACTORY.iter().find(|(c, _, a, ..)| *c == q.chain() && q.cell(&[amanah::field::TOKEN]).is_some_and(|x| x.eq_ignore_ascii_case(a))).map(|x| x.1.to_string()).unwrap_or_default(), q.cell(&amanah::field::FEE_FIXED).unwrap_or_default().to_string())).collect()
    }

    use crate::deskcore::studio::{mirrored, one_table, quotes_of, tables};

    #[test]
    fn the_same_fees_on_every_chain_are_one_table_and_what_is_changed_there_is_changed_on_each() {
        let set = [1, 10, 11_155_111];
        let mut d = drafted(set.map(|c| priced(c, VENUE, "USDC", "2500000")).to_vec());
        let all = tables(&no_table(), &d, Some(&d.clone()), &set);
        assert_eq!((all.len(), all[0].chain, all[0].on.iter().map(|x| x.0).collect::<Vec<_>>()), (1, 1, vec![10, 11_155_111]), "one table: {all:?}");
        let was = quotes_of(&d, &all[0]);
        d.quotes[all[0].idx[0]].set(&[amanah::field::OFFER_WINDOW], "600");
        mirrored(&no_table(), &mut d, &was, &all[0]);
        assert!(d.quotes.iter().all(|q| q.cell(&[amanah::field::OFFER_WINDOW]) == Some("600")), "victim: a guild that sees a change it made undone on two chains: {:?}", d.quotes);
        let was = quotes_of(&d, &all[0]);
        let usdt = crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == 1 && *l == "USDT").expect("USDT").2.to_ascii_lowercase();
        let at = all[0].idx[0];
        add_token(&mut d, at, &usdt);
        mirrored(&no_table(), &mut d, &was, &all[0]);
        let now = tables(&no_table(), &d, None, &set);
        let usdt_on: Vec<u64> = fees(&d).into_iter().filter(|x| x.1 == "USDT").map(|x| x.0).collect();
        let named: Vec<u64> = now[0].left.iter().map(|l| l.chain).collect();
        assert_eq!(now.len(), 1, "still one table: {now:?}");
        assert!(set[1..].iter().all(|c| usdt_on.contains(c) != named.contains(c)), "each chain has the coin or is named as lacking it: {usdt_on:?} {named:?}");
        let was = quotes_of(&d, &now[0]);
        remove_token(&mut d, &usdt, &amanah::quote_key(1, VENUE, None));
        mirrored(&no_table(), &mut d, &was, &now[0]);
        assert!(fees(&d).iter().all(|x| x.1 == "USDC") && d.quotes.len() == 3, "removed on each: {:?}", fees(&d));
    }

    #[test]
    fn fees_that_differ_stand_in_a_table_each_and_saving_leaves_every_one_as_it_was_set() {
        let set = [1, 10, 11_155_111];
        let mut d = drafted(vec![priced(10, VENUE, "USDC", "5"), priced(1, VENUE, "USDC", "1"), priced(11_155_111, VENUE, "USDC", "1")]);
        let kept = d.clone();
        let all = tables(&no_table(), &d, Some(&kept), &set);
        assert_eq!(all.iter().map(|x| (x.chain, x.on.len())).collect::<Vec<_>>(), [(1, 1), (10, 0)], "{all:?}");
        d.quotes[all[1].idx[0]].set(&amanah::field::FEE_FIXED, "1");
        assert_eq!(tables(&no_table(), &d, Some(&kept), &set).len(), 2, "victim: one typing 15 whose box is gone after the 1, the 5 landing on every chain");
        let was = quotes_of(&d, &all[1]);
        d.quotes[all[1].idx[0]].set(&amanah::field::FEE_FIXED, "15");
        mirrored(&no_table(), &mut d, &was, &all[1]);
        quotes_across(&no_table(), &mut d, &set);
        assert_eq!(fees(&d).iter().map(|x| (x.0, x.2.as_str())).collect::<Vec<_>>(), [(10, "15"), (1, "1"), (11_155_111, "1")], "saved as set");
    }

    #[test]
    fn one_set_of_fees_for_every_venue_goes_by_each_chains_own_coins_and_off_again_gives_the_draft_back() {
        const SECOND: &str = "0x00000000000000000000000000000000000000d2";
        let set = [1, 10];
        let odd = "0x00000000000000000000000000000000000000ee";
        let mut only = priced(10, SECOND, "USDC", "7");
        only.key = amanah::quote_key(10, SECOND, Some(odd));
        only.set(&[amanah::field::TOKEN], odd);
        let mut d = drafted(vec![priced(1, VENUE, "USDC", "1"), priced(10, VENUE, "USDC", "1"), priced(1, SECOND, "USDT", "3"), only.clone()]);
        let was = d.quotes.clone();
        let mut before = None;
        one_fee(&mut d, true, "me", &mut before);
        let all = one_table(&no_table(), &mut d, &set);
        let again = d.clone();
        assert_eq!((one_table(&no_table(), &mut d, &set), &d), (all.clone(), &again), "drawn again, nothing moves");
        for q in &d.quotes {
            assert!(q.encode().is_ok(), "victim: a guild whose draft no longer encodes: {q:?}");
            let known = q.cell(&[amanah::field::TOKEN]) == Some(odd) || crate::tokens::FACTORY.iter().any(|(c, _, a, ..)| *c == q.chain() && q.cell(&[amanah::field::TOKEN]).is_some_and(|x| x.eq_ignore_ascii_case(a)));
            assert!(known, "a coin of another chain: {q:?}");
        }
        assert_eq!(d.quotes.iter().find(|q| q.key == only.key), Some(&only), "what cannot be merged stays as it is");
        assert_eq!(all.len(), 2, "one table, and one for the coin on its own: {all:?}");
        let usdt: Vec<String> = fees(&d).into_iter().filter(|x| x.1 == "USDT").map(|x| x.2).collect();
        assert!(usdt.len() >= 2 && usdt.iter().all(|x| x == "3"), "its price comes with it: {usdt:?}");
        one_fee(&mut d, false, "me", &mut before);
        assert_eq!((d.quotes, d.one_fee_table), (was, false), "off again: as before it was turned on");
    }

    #[test]
    fn a_clock_not_set_is_no_bar_in_the_fees_tab_but_its_box_is_marked_and_publishing_is_still_stopped() {
        let (ty, usdc) = preset_usdc(1);
        let mut q = Quote::blank(&amanah::quote_key(1, "0x00000000000000000000000000000000000000d1", Some(&usdc)), &ty);
        q.set(&[amanah::field::TOKEN], &usdc);
        assert!(amanah::check_quote(&q).iter().any(|(_, w)| *w == amanah::ERR_QUOTE_CLOCK), "both clocks are zero");
        assert!(tab_faults(&q).is_empty(), "the fees tab shows no bar for a clock not set");
        let broken = Quote { cells: vec!["x".into()], ..q.clone() };
        assert!(tab_faults(&broken).iter().any(|(_, w)| *w == amanah::ERR_QUOTE_BYTES), "a quote that does not encode still shows its bar");
        let empty = [String::new(), String::new(), String::new()];
        assert_eq!(clock_marks(&empty, 0), vec![true; 3], "a zero clock marks its boxes");
        assert_eq!(clock_marks(&clock_parts(604_800), 604_800), vec![false; 3], "filled, the marks go");
        let draft = Draft { quotes: vec![q], ..Draft::default() };
        assert!(amanah::publish_blockers(&draft, true).iter().any(|b| b.why == amanah::ERR_QUOTE_CLOCK), "publishing is still stopped");
    }

    #[test]
    fn a_blank_row_goes_once_the_venue_has_a_quote_on_that_chain_and_never_leads_the_group() {
        let (ty, usdc_1) = preset_usdc(1);
        let (_, usdc_10) = preset_usdc(10);
        let venue = "0x00000000000000000000000000000000000000d1";
        let item = |c: u64| amanah::Item { chain_id: c, contract: venue.into(), ..amanah::Item::default() };
        let mut first = Quote::blank(&amanah::quote_key(1, venue, Some(&usdc_1)), &ty);
        first.set(&[amanah::field::TOKEN], &usdc_1);
        first.set(&[amanah::field::RULING_WINDOW], "604800");
        first.set(&[amanah::field::OFFER_WINDOW], "259200");
        first.set(&amanah::field::FEE_FIXED, "2500000");
        let mut draft = Draft { items: vec![item(1), item(10)], quotes: vec![first.clone()], ..Draft::default() };
        assert_eq!(quote_rows_for_unquoted(&mut draft), 1, "opening the fees tab adds a blank row for the venue with no quote on the new chain");
        assert!(draft.quotes.iter().any(|q| q.chain() == 10 && is_blank(q)));
        assert_eq!(quotes_across(&no_table(), &mut draft, &[1, 10]).wrote, 1, "saving the draft carries over one quote with its token");
        let on10: Vec<Quote> = draft.quotes.iter().filter(|q| q.chain() == 10).cloned().collect();
        assert_eq!(on10.len(), 1, "that group keeps only the carried quote: {on10:?}");
        assert_eq!(on10[0].key, amanah::quote_key(10, venue, Some(&usdc_10)));
        for f in [amanah::field::RULING_WINDOW, amanah::field::OFFER_WINDOW] {
            assert_eq!(on10[0].cell(&[f]), first.cell(&[f]), "the clock matches the first chain's quote: {f}");
        }
        assert_eq!(quote_rows_for_unquoted(&mut draft), 0, "no blank row once a real quote is there");
        let blank = Quote::blank(&amanah::quote_key(10, venue, None), &ty);
        let mut mixed = vec![blank, on10[0].clone()];
        assert_eq!(group_lead(&mixed, &[0, 1]), Some(1), "a blank row never leads the group");
        amanah::share_prices(&mut mixed, 1, &[0, 1]);
        assert_eq!(mixed[1].cell(&[amanah::field::RULING_WINDOW]), first.cell(&[amanah::field::RULING_WINDOW]), "a blank row's zeros do not overwrite the shared cells of a real quote");
    }

    #[test]
    fn a_venue_on_an_added_chain_with_no_quote_gets_a_row_of_its_own_type_to_price() {
        let item = |c: u64| amanah::Item { chain_id: c, contract: "0x00000000000000000000000000000000000000d1".into(), ..amanah::Item::default() };
        let part = item(1).key_part().to_string();
        let mut draft = Draft { items: vec![item(1), item(424_271)], quotes: vec![amanah::Quote { key: amanah::quote_key(1, &part, Some("0x00000000000000000000000000000000000000ee")), type_string: "(address token,uint256 fee)".into(), cells: vec!["0x00000000000000000000000000000000000000ee".into(), "7".into()] }], ..Draft::default() };
        assert_eq!(quote_rows_for_unquoted(&mut draft), 1);
        let row = draft.quotes.iter().find(|q| q.chain() == 424_271).expect("a row on the added chain");
        assert_eq!((row.key.as_str(), row.type_string.as_str()), (amanah::quote_key(424_271, &part, None).as_str(), "(address token,uint256 fee)"), "the type of the same venue's quote on the other chain; token and price left for the judge");
        assert_eq!(quote_rows_for_unquoted(&mut draft), 0, "once there, none is added");
    }

    #[test]
    fn a_preset_lacking_on_a_chain_names_that_chain_and_the_rest_are_added() {
        let p = amanah::kinds::presets().into_iter().find(|p| p.on(1).is_some() && p.on(10).is_some()).expect("a preset on mainnet and OP");
        let (on, lacking) = presets_on(p, &[1, 10, 424242]);
        assert_eq!(on, vec![1, 10]);
        assert_eq!(lacking.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![424242]);
        let mut draft = Draft::default();
        let data = std::env::temp_dir().join(format!("gd-studio-add-on-{}", std::process::id()));
        assert!(add_on(&data, &mut draft, &Adding::Preset(p), &on));
        assert_eq!(draft.items.iter().map(|it| it.chain_id).collect::<Vec<_>>(), vec![1, 10]);
        assert!(!add_on(&data, &mut draft, &Adding::Preset(p), &on), "added once");
        let custom = amanah::Item { contract: "0x00000000000000000000000000000000000000bb".into(), code_hash: format!("0x{}", "22".repeat(32)), ..amanah::Item::default() };
        assert!(add_custom_to(&mut draft, 1, &custom, None));
        assert!(!add_custom_to(&mut draft, 1, &custom, None), "the same venue on the same chain is refused once its chain is set");
        assert!(add_custom_to(&mut draft, 10, &custom, None), "the same address on another chain is its own");
    }

    #[test]
    fn a_custom_venue_goes_on_each_chosen_chain_through_the_carry_and_is_judged_there_alone() {
        let data = std::env::temp_dir().join(format!("gd-studio-custom-on-{}", std::process::id()));
        let custom = amanah::Item { contract: "0x00000000000000000000000000000000000000Bb".into(), code_hash: format!("0x{}", "22".repeat(32)), ..amanah::Item::default() };
        let qt = "(address token,uint256 fee)".to_string();
        let mut draft = Draft::default();
        assert!(add_on(&data, &mut draft, &Adding::Custom(custom.clone(), Some(qt.clone())), &[1, 10]));
        let on: Vec<(u64, String)> = draft.items.iter().map(|it| (it.chain_id, it.contract.to_ascii_lowercase())).collect();
        assert_eq!(on, vec![(1, "0x00000000000000000000000000000000000000bb".to_string()), (10, "0x00000000000000000000000000000000000000bb".to_string())], "the same address on each chosen chain");
        assert!(draft.quotes.iter().any(|q| q.chain() == 10 && q.type_string == qt), "a row of its type to price on the other chain: {:?}", draft.quotes);
        assert!(on_every(&draft, &custom, &[1, 10]));
        assert!(!on_every(&draft, &custom, &[1, 10, 11_155_111]), "a chosen chain without it");
        assert!(!on_every(&draft, &custom, &[]), "no chain chosen");
        assert!(!add_on(&data, &mut draft, &Adding::Custom(custom.clone(), Some(qt.clone())), &[1, 10]), "added once");
        let lower = amanah::Item { contract: custom.contract.to_ascii_lowercase(), ..custom.clone() };
        assert!(on_every(&draft, &lower, &[1, 10]) && !add_custom_to(&mut draft, 1, &lower, None), "the address in another case is the same venue");
        assert!(add_on(&data, &mut draft, &Adding::Custom(custom.clone(), Some(qt)), &[11_155_111]), "on a chain it is not yet on: judged on that chain");
    }
}
