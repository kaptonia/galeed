use galeed_ui::palette::{c, C};
use crate::amanah;
use crate::lang::{t, fill1, with_detail, Key};
use crate::roster;
use crate::state::Shell;
use galeed_ui::own::table::{Cell, Col};

pub const TABS: [Key; 5] = [Key::StudioAcceptanceTitle, Key::PrecedentVenue, Key::GuildTabFees, Key::StudioTabText, Key::StudioPublishGo];

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    let inner = matches!(s.nav.top(crate::state::Page::Studio), Some(crate::desk_nav::Frame::Venue(_)));
    let hit = super::studio::head_keys(ui, s, inner, s.roster.tab == 1 && s.venue_new.open);
    let save = hit == Some(0);
    if hit == Some(1) {
        s.scroll.open = true;
    }
    let Some(guild) = s.account() else { return };
    let Some(mut draft) = s.roster.draft.clone() else {
        super::roster_draft_line(ui, s);
        return;
    };
    match s.nav.top(crate::state::Page::Studio).cloned() {
        Some(crate::desk_nav::Frame::GuildCovenant(key)) => return covenant_page(ui, s, &key),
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
    let changed = match (&s.roster.draft, &s.roster_kept) {
        (Some(now), Some(kept)) => {
            let all = super::studio::tabs_changed(&now.terms_draft, &kept.terms_draft);
            super::studio::CHANGED_OF.map(|i| all[i])
        }
        _ => [false; 5],
    };
    if let Some(key) = venue {
        match super::studio::venue_page(ui, s, &mut draft.terms_draft, &key) {
            super::studio::VenueAct::Save => venues_save = true,
            super::studio::VenueAct::Drop(i) => super::studio::drop_saved(s, &mut draft.terms_draft, i, |s, d| {
                if let Some(r) = s.roster.draft.as_mut() {
                    r.terms_draft = d.clone();
                }
            }),
            super::studio::VenueAct::None => {}
        }
    } else {
        super::studio::unsaved_line(ui, s.roster_unsaved() && !changed.iter().any(|x| *x));
        let mut at = s.roster.tab.min(TABS.len() - 1);
        super::studio::tab_row_marked(ui, &TABS, &mut at, &changed);
        s.roster.tab = at;
        match s.roster.tab {
            0 => allocation_tab(ui, s, &mut draft),
            1 => {
                super::panel::venues_card(ui, s, &guild);
                ui.add_space(galeed_ui::tokens::CARD_GAP);
                venues_save = super::studio::venues_tab(ui, s, &mut draft.terms_draft);
            }
            2 => super::studio::fees_tab(ui, s, &mut draft.terms_draft),
            3 => super::studio::text_tab(ui, s, &mut draft.terms_draft),
            _ => publish_tab(ui, s, &guild, &mut draft),
        }
    }
    if save || venues_save {
        super::studio::quotes_across(&s.data, &mut draft.terms_draft, &super::studio::home_set(s, s.seat_chain().unwrap_or(0)));
    }
    if s.roster.draft.as_ref() != Some(&draft) {
        super::roster::draft_moved(s, &guild, &draft);
    }
    s.roster.draft = Some(draft.clone());
    if save || venues_save {
        super::roster::save_draft(s, &draft);
    }
    confirm_covenant(ui.ctx(), s, &guild, &draft);
    if s.scroll.open {
        let sections = scroll_sections(s, &guild, &draft);
        let words = crate::window::desk::sheets::ScrollWords { close: t(Key::ToastClose), smaller: t(Key::StudioScrollSmaller), larger: t(Key::StudioScrollLarger) };
        let title = fill1(Key::GstudioScrollTitle, &(draft.terms_draft.version as usize).to_string());
        crate::window::desk::sheets::scroll_preview(ui.ctx(), "gstudio-scroll", &mut s.scroll, &title, &sections, &words);
    }
    super::studio::need_sheet(ui.ctx(), s);
}

pub const NO_ACCEPT_CELL: &str = "gstudio-no-accept-cell";

fn allocation_tab(ui: &mut egui::Ui, s: &mut Shell, draft: &mut roster::Draft) {
    let quotes = &mut draft.terms_draft.quotes;
    let said: Vec<bool> = quotes.iter().filter_map(amanah::Quote::accepts).collect();
    let mut pick: Option<bool> = None;
    let has_cell = !said.is_empty();
    let current = said.first().copied().unwrap_or(true);
    let mixed = said.iter().any(|on| *on != current);
    crate::window::desk::common::section(ui, t(Key::StudioAcceptanceTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let sub = if has_cell { "" } else { t(Key::GstudioAcceptNoVenue) };
            fm.row_with(ui, None, t(Key::GstudioAcceptRow), sub, galeed_ui::card::Value::None, |ui| {
                let labels = [t(Key::GstudioAcceptAuto), t(Key::GstudioAcceptOffer)];
                if mixed {
                    let cells = labels.map(galeed_ui::seg::Cell::from);
                    pick = galeed_ui::own::segdim::seg_dim(ui, "gstudio.accept.mixed", &cells, usize::MAX, &[]).map(|at| at == 0);
                    return;
                }
                let mut at = usize::from(!current);
                ui.add_enabled_ui(has_cell, |ui| crate::window::desk::common::segmented(ui, "gstudio.accept", &labels, &[], &[], &mut at));
                if has_cell && at != usize::from(!current) {
                    pick = Some(at == 0);
                }
            });
        });
    });
    if let Some(on) = pick {
        let mut applied = 0;
        for q in quotes.iter_mut().filter(|q| q.accepts().is_some()) {
            q.set_accepts(on);
            applied += 1;
        }
        if applied == 0 {
            s.fail(crate::actions::Refusal::named(NO_ACCEPT_CELL.to_string()));
        } else {
            s.toast.say(t(if on { Key::GstudioAcceptSetAuto } else { Key::GstudioAcceptSetOffer }));
        }
        crate::desk_trace::mark(galeed::marks::Feature::G1);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let cols = [Col::new(t(Key::PrecedentVenue)), Col::new(t(Key::GstudioAcceptRow))];
    let row_of = |i: usize| {
        let q = &quotes[i];
        let venue = q.key.split(amanah::KEY_SEP).nth(1).map(crate::window::desk::rail::short).unwrap_or_default();
        let after = match q.accepts() {
            Some(true) => Cell::Text(t(Key::GstudioAcceptAuto).to_string()),
            Some(_) => Cell::Text(t(Key::GstudioAcceptOffer).to_string()),
            None => Cell::Note(t(Key::GstudioRulesNoCell).to_string()),
        };
        vec![Cell::Text(venue), after]
    };
    let generation = crate::window::desk::common::gen_of(s, (&said, quotes.len()));
    crate::window::desk::common::section(ui, t(Key::GstudioRules), "", |ui| crate::window::desk::common::rows(ui, "gstudio.rules", &cols, true, false, t(Key::StudioQuoteNone), generation, quotes.len(), row_of));
}

fn on_chain(s: &Shell) -> Option<galeed_roster::Covenant> {
    let at = s.guild_chain()?;
    s.roster.logs.as_ref().and_then(|logs| roster::covenant_in(logs, s.wire.chain_id, &at))
}

fn publish_tab(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    let mut preview = false;
    let mut publish = false;
    let current = on_chain(s);
    let word = draft.covenant_word();
    crate::window::desk::common::section(ui, &fill1(Key::GstudioVersion, &(draft.terms_draft.version as usize).to_string()), "", |ui| galeed_ui::card::card(ui, |ui| {
        let quotes = match draft.covenant_quotes() {
            Some(galeed::json::Value::Obj(m)) => m.len(),
            _ => 0,
        };
        galeed_ui::kv::kv(ui, &[(t(Key::GstudioVersionQuotes), galeed_ui::kv::Val::text(&quotes.to_string()))]);
        let standards = draft.terms_draft.items.iter().filter(|i| i.standard).count();
        let addresses = draft.terms_draft.items.len() - standards;
        galeed_ui::kv::kv(ui, &[(t(Key::GstudioCovenantVenues), galeed_ui::kv::Val::text(&crate::lang::fill2(Key::GstudioVenueKinds, &addresses.to_string(), &standards.to_string())))]);
        let buf = ui.id().with("gstudio.version.typed");
        let held = draft.terms_draft.version.to_string();
        let mut typed = ui.data(|d| d.get_temp::<String>(buf)).filter(|x| x.trim().parse::<u64>().map_or(true, |n| n == draft.terms_draft.version)).unwrap_or(held);
        let bad = typed.trim().parse::<u64>().is_err();
        let label = t(Key::GstudioVersionNumber);
        let key_w = galeed_ui::kv::key_width(ui.painter().layout_no_wrap(label.to_string(), galeed_ui::tokens::Type::Body.font(), egui::Color32::BLACK).size().x);
        ui.add_space(galeed_ui::tokens::KV_ROW_GAP);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = galeed_ui::tokens::KV_COL_GAP;
            ui.allocate_ui_with_layout(egui::vec2(key_w, galeed_ui::tokens::KEY_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(key_w);
                ui.set_max_width(key_w);
                galeed_ui::paint::text(ui, label, galeed_ui::tokens::Type::Body, galeed_ui::palette::c(galeed_ui::palette::C::Ink2));
            });
            let _ = galeed_ui::fields::small(ui, &mut typed, "", VERSION_W, bad);
        });
        if let Ok(n) = typed.trim().parse() {
            draft.terms_draft.version = n;
        }
        ui.data_mut(|d| d.insert_temp(buf, typed));
        super::roster::details(ui, "gstudio.version.details", &[(t(Key::StudioScrollDigest).to_string(), word.clone())]);
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::GstudioCovenantNow), "", |ui| galeed_ui::card::card(ui, |ui| {
        match &current {
            Some(c) => {
                galeed_ui::kv::kv(ui, &[(t(Key::GstudioVersionNumber), galeed_ui::kv::Val::text(&c.version.to_string()))]);
                galeed_ui::kv::kv(ui, &[(t(Key::StudioScrollDigest), galeed_ui::kv::Val::mono(&c.sha256))]);
                let same = draft.is_covenant(c, s.wire.chain_id);
                galeed_ui::paint::text(ui, &t(if same { Key::GstudioCovenantSame } else { Key::GstudioCovenantDiffers }), galeed_ui::tokens::Type::Note, c_of(same));
            }
            None if s.roster.logs.is_none() => match &s.roster.read_says {
                Some(why) => super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why),
                None => {
                    super::note_row(ui, t(Key::PeekReading));
                }
            },
            None => {
                super::note_row(ui, t(Key::GstudioCovenantNone));
            }
        }
        super::roster::receipt(ui, s, crate::work::SignedKind::CovenantPublish);
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::write_key(ui, t(Key::GstudioCovenantPublish), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked() {
                publish = true;
            }
            if crate::window::desk::keys::key(ui, t(Key::StudioScrollOpen), galeed_ui::button::Role::Secondary, true).clicked() {
                preview = true;
            }
        });
        super::roster::details(ui, "gstudio.covenant.details", &super::roster::receipt_raw(s, crate::work::SignedKind::CovenantPublish));
    }));
    super::company::proposals_card(ui, s, &[galeed_cli::v4::company::TAG_COVENANT]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    versions_section(ui, s);
    if preview {
        s.scroll.open = true;
        crate::desk_trace::mark(galeed::marks::Feature::G1);
    }
    if publish {
        s.roster.covenant_confirming = true;
    }
    let _ = guild;
}

fn c_of(ok: bool) -> egui::Color32 {
    c(if ok { C::OkInk } else { C::Warn })
}

fn confirm_covenant(ctx: &egui::Context, s: &mut Shell, guild: &str, draft: &roster::Draft) {
    if !s.roster.covenant_confirming {
        return;
    }
    let mut body = vec![t(Key::GstudioCovenantPublic).to_string()];
    body.extend(super::company::confirm_lines(s, false));
    let raw = vec![(t(Key::RosterPublishFrom).to_string(), s.guild_chain().unwrap_or_else(|| guild.to_string())), (t(Key::StudioScrollDigest).to_string(), draft.covenant_word())];
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "covenant-publish",
        title: t(Key::GstudioCovenantPublish),
        body: &body,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: Some((t(Key::RosterPublishNote), false)),
        cancel: t(Key::CfBack),
        go: super::company::go_word(s, Key::GstudioCovenantPublish),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.roster.covenant_confirming = false;
            let (wire, at) = (s.line_first(), super::now());
            let d = Box::new(draft.clone());
            let disk = s.account().and_then(|g| roster::Draft::read(&s.data, &g));
            s.roster.covenant_sent = Some(crate::kept::Sent { draft: d.clone(), disk });
            super::company::job(ctx, s, move |ask| crate::work::Signing::CovenantPublish { wire: wire.clone(), draft: d.clone(), now: at, ask });
            crate::desk_trace::mark(galeed::marks::Feature::G2);
        }
        Some(false) => s.roster.covenant_confirming = false,
        None => {}
    }
}

fn scroll_sections(s: &Shell, guild: &str, draft: &roster::Draft) -> Vec<(String, String)> {
    let at = |v: Option<&galeed::json::Value>| v.map(amanah::preview_text).unwrap_or_default();
    let chain_at = s.guild_chain().unwrap_or_else(|| roster::written_address(guild));
    let covenant = draft.covenant_bytes(&chain_at, s.wire.chain_id, 0).ok().and_then(|b| galeed::json::read_open(&b)).unwrap_or(galeed::json::Value::Null);
    vec![
        (t(Key::GstudioScrollGuild).to_string(), chain_at.clone()),
        (t(Key::GuildPointerShort).to_string(), galeed_roster::pointer_string(s.wire.chain_id, &chain_at)),
        (t(Key::GuildRoster).to_string(), fill1(Key::GuildJudges, &(draft.judges.len()).to_string())),
        (t(Key::StudioScrollVenues).to_string(), at(covenant.get(galeed_roster::key::VENUES))),
        (t(Key::GuildTabFees).to_string(), draft.terms_draft.quotes.iter().filter_map(|q| q.lapse().map(|c| format!("{} · {}", q.key, amanah::lapse_words(c)))).fold(at(covenant.get(galeed_roster::key::QUOTES)), |acc, l| crate::lang::two_lines(acc, l))),
        (t(Key::StudioTabText).to_string(), draft.terms_draft.text_md.clone()),
        (t(Key::StudioScrollDigest).to_string(), draft.covenant_word()),
    ]
}

fn past(s: &Shell) -> Vec<roster::PastCovenant> {
    let Some(at) = s.guild_chain() else { return Vec::new() };
    s.roster.logs.as_ref().map(|l| roster::covenant_history(l, s.wire.chain_id, &at)).unwrap_or_default()
}

fn versions_section(ui: &mut egui::Ui, s: &mut Shell) {
    if s.roster.logs.is_none() && s.roster.read_says.is_none() && !s.reading_now(crate::desk_task::Read::RosterHistory) {
        s.read_roster_history(false);
    }
    let versions = past(s);
    let n = versions.len();
    let shown = galeed_ui::own::more::shown(ui, "gstudio.versions", n, crate::window::desk::common::PAST_FIRST);
    let cols = [Col::new(t(Key::Version)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::StudioVersionsChange))];
    let zone = s.zone();
    let row_of = |k: usize| {
        let i = n - 1 - k;
        let v = &versions[i];
        let change = match i.checked_sub(1).and_then(|j| versions.get(j)) {
            Some(older) => fill1(Key::StudioVersionsChanged, &amanah::diff(&older.covenant.raw, &v.covenant.raw).len().to_string()),
            None => t(Key::StudioVersionsFirst).to_string(),
        };
        let name = fill1(Key::GuildVersion, &(v.covenant.version as usize).to_string());
        let first = if k == 0 { Cell::Two(name, t(Key::StudioBoundCurrent).to_string()) } else { Cell::Text(name) };
        vec![first, Cell::Mono(super::chain_at(zone, super::block_at(s, s.wire.chain_id, Some(v.block)))), Cell::Note(change)]
    };
    let empty = t(if s.roster.logs.is_none() { Key::SetNotRead } else { Key::StudioBoundNone });
    let generation = crate::window::desk::common::gen_of(s, (n, shown));
    let picked = crate::window::desk::common::section(ui, t(Key::StudioVersions), "", |ui| {
        let picked = crate::window::desk::common::rows(ui, "gstudio.versions", &cols, true, true, empty, generation, shown, row_of).row;
        let left = galeed_ui::own::more::left(ui, "gstudio.versions", n, crate::window::desk::common::PAST_FIRST);
        galeed_ui::own::more::foot(ui, "gstudio.versions", n, crate::window::desk::common::PAST_FIRST, crate::window::desk::common::PAST_STEP, &fill1(Key::MoreLeft, &left.to_string()), t(Key::MoreLoad));
        picked
    });
    if let Some(v) = picked.and_then(|k| versions.get(n - 1 - k)) {
        s.push(crate::desk_nav::Frame::GuildCovenant(v.key.clone()));
    }
}

const COV_TABS: [Key; 5] = [Key::StudioTabText, Key::StudioScrollVenues, Key::StudioVenuesQuotes, Key::IdSeatVerifier, Key::StudioScrollDigest];

pub const QUOTE_OF: &str = "guild";

fn covenant_page(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    let versions = past(s);
    let Some(i) = versions.iter().position(|v| v.key == key) else { return crate::window::desk::gone(ui) };
    let v = versions[i].clone();
    let current = versions.last().cloned();
    let in_force = current.as_ref().is_some_and(|c| c.key == v.key);
    let name = s.roster.card.as_ref().and_then(|r| r.as_ref().ok()).and_then(crate::roster::card_cells).map(|c| c.name.trim().to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| super::rail::short(&s.guild_chain().unwrap_or_default()));
    galeed_ui::card::hero(ui, &format!("{name} · {}", t(Key::GuildTabTerms)), &fill1(Key::GuildVersion, &(v.covenant.version as usize).to_string()), false, &[galeed_ui::card::HeroPill { words: t(if in_force { Key::StudioBoundCurrent } else { Key::StudioBoundOld }).to_string(), tone: if in_force { galeed_ui::palette::Tone::Ok } else { galeed_ui::palette::Tone::Grey }, live: false }]);
    let preview = crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::StudioScrollOpen), galeed_ui::button::Role::Secondary, true).clicked());
    let mut at = s.cov_tab.min(COV_TABS.len() - 1);
    super::studio::tab_row(ui, &COV_TABS, &mut at);
    s.cov_tab = at;
    let quotes: Vec<(String, Option<Vec<u8>>)> = match &v.covenant.quotes {
        Some(galeed::json::Value::Obj(rows)) => rows.iter().map(|(k, x)| (k.clone(), x.as_str().and_then(galeed::hexform::decode))).collect(),
        _ => Vec::new(),
    };
    let mut open = None;
    match at {
        0 => {
            galeed_ui::card::card(ui, |ui| {
                ui.set_width(ui.available_width());
                for line in v.covenant.text_md.lines() {
                    ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::tokens::Type::Body.font()).color(c(C::Ink))).wrap());
                }
            });
            ui.add_space(galeed_ui::tokens::S1);
            galeed_ui::paint::text(ui, &fill1(Key::StudioTextChars, &amanah::char_count(&v.covenant.text_md).to_string()), galeed_ui::tokens::Type::Small, c(C::Ink3));
        }
        1 => {
            let venues = v.covenant.venues.clone().unwrap_or_default();
            galeed_ui::card::form(ui, |ui, fm| {
                if venues.is_empty() {
                    fm.note(ui, t(Key::GuildFeesNone));
                }
                for x in &venues {
                    let standard = x.contract.is_empty() || amanah::is_zero_address(&x.contract);
                    let who = if standard { &x.code_hash } else { &x.contract };
                    let kind = t(if standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
                    fm.row(ui, &super::rail::short(who), "", galeed_ui::card::Value::Text(kind));
                }
            });
        }
        2 => {
            let cols = [Col::new(t(Key::PrecedentVenue)), Col::new(t(Key::StudioQuoteBytes))];
            let generation = crate::window::desk::common::gen_of(s, quotes.len());
            open = crate::window::desk::common::rows(ui, "gcovenant.quotes", &cols, true, true, t(Key::StudioQuoteNone), generation, quotes.len(), |i| { let (k, b) = &quotes[i]; vec![Cell::Text(quote_words(s, k)), Cell::Mono(b.as_ref().map_or_else(|| "—".to_string(), |b| fill1(Key::SizeBytes, &b.len().to_string())))] }).row;
        }
        3 => {
            let names: Vec<String> = s.roster.draft.as_ref().map(|d| d.verifiers.iter().map(|x| if x.name.trim().is_empty() { super::rail::short(&x.addr) } else { x.name.trim().to_string() }).collect()).unwrap_or_default();
            galeed_ui::card::form(ui, |ui, fm| {
                if names.is_empty() {
                    fm.note(ui, t(Key::RosterVerifiersNone));
                }
                for n in &names {
                    fm.row(ui, n, "", galeed_ui::card::Value::None);
                }
            });
        }
        _ => {
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::StudioScrollDigest), galeed_ui::card::Show::Copy(&v.covenant.sha256));
            });
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if let Some(cur) = current.filter(|c| c.key != v.key) {
        let head = format!("{} → {}", fill1(Key::GuildVersion, &(v.covenant.version as usize).to_string()), fill1(Key::GuildVersion, &(cur.covenant.version as usize).to_string()));
        let changed = amanah::diff(&v.covenant.raw, &cur.covenant.raw);
        let count = fill1(Key::StudioVersionsChanged, &changed.len().to_string());
        let words: Vec<(String, String)> = changed.iter().map(|(k, l, r)| (k.clone(), format!("{l} → {r}"))).collect();
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.fold(ui, "gcovenant.diff", &with_detail(t(Key::StudioDiff), &head), &count, |ui, f| {
                for (k, d) in &words {
                    let _ = f.info(ui, k, galeed_ui::card::Show::Copy(d));
                }
            });
        });
    }
    if preview {
        s.scroll.open = true;
    }
    if let Some(k) = open {
        if let Some((q, _)) = quotes.get(k) {
            s.push(crate::desk_nav::Frame::QuoteOf(format!("{QUOTE_OF}~{key}~{q}")));
        }
    }
}

const VERSION_W: f32 = 96.0;

fn quote_words(s: &Shell, key: &str) -> String {
    let venue = crate::window::desk::cases::venue_of_quote_key(s, key);
    let mut parts = key.split(amanah::KEY_SEP).skip(2);
    match parts.next() {
        Some(tok) => format!("{venue} · {}", crate::tokens::label_in(&s.token_rows, tok).unwrap_or_else(|| super::rail::short(tok))),
        None => venue,
    }
}

pub fn quote_source(s: &Shell, which: &str) -> Option<(Option<Vec<u8>>, Option<String>, String)> {
    let (version, key) = which.split_once('~')?;
    let v = past(s).into_iter().find(|v| v.key == version)?;
    let bytes = match &v.covenant.quotes {
        Some(galeed::json::Value::Obj(rows)) => rows.iter().find(|(k, _)| k == key).and_then(|(_, x)| x.as_str().and_then(galeed::hexform::decode)),
        _ => None,
    };
    let ty = s.roster.draft.as_ref().and_then(|d| d.terms_draft.quotes.iter().find(|q| q.key == key).map(|q| q.type_string.clone()));
    Some((bytes, ty, key.to_string()))
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_gstudio.rs"]
mod tests;
