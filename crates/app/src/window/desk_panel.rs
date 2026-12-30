use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, Key, fill2};
use crate::panel;
use crate::roster;
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::Tone;

const READ_POOL: crate::desk_task::Read = crate::desk_task::Read::PanelPool;
const READ_PAPER: crate::desk_task::Read = crate::desk_task::Read::PanelPaper;
const READ_LANDED: crate::desk_task::Read = crate::desk_task::Read::PanelLanded;

pub fn pool_now(ui: &egui::Ui, s: &mut Shell, guild: &str, judges: &[roster::Judge]) -> Option<Result<Vec<(String, roster::Standing)>, String>> {
    let chain = s.wire.chain_id;
    let got = panel::pool_ready(&s.panel, &s.data, guild, chain, judges);
    if got.is_none() && !judges.is_empty() {
        start_pool_read(s, Some(ui.ctx()), false, guild, judges);
    }
    got
}

pub fn start_pool_read(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool, guild: &str, judges: &[roster::Judge]) {
    let (data, g, judges, w, acct) = (s.data.clone(), guild.to_string(), judges.to_vec(), s.line_first().with_kits(crate::guildaudit::kits(&s.data, guild)), s.account().unwrap_or_default());
    let chain = w.chain_id;
    crate::desk_action::read(s, ctx, pressed, READ_POOL, move || {
        let read = panel::read_pool(&data, &g, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &judges);
        let blocks: Vec<u64> = panel::engagements(&data, &g).unwrap_or_default().iter().filter_map(panel::row_block).collect();
        let known = (!blocks.is_empty()).then(|| crate::blocktime::settle_wire(&data, &acct, &w, &blocks));
        Box::new(move |s: &mut Shell| {
            if let Some(k) = known {
                s.moments.merge(k);
            }
            s.read_outcome = Some(read.0.is_ok());
            let logs = read.0.as_ref().ok().cloned();
            panel::keep_pool(&mut s.panel, chain, &judges, read);
            if let Some(logs) = logs {
                crate::engaged::ask(s, &logs, true);
            }
        })
    });
}

pub fn histories_now(ui: &egui::Ui, s: &mut Shell, guild: &str, judges: &[roster::Judge]) {
    if let Some(Err(why)) = pool_now(ui, s, guild, judges).filter(|got| got.as_ref().err().is_none_or(|w| !crate::desk_fault::is_state(w))) {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn short(a: &str) -> String {
    crate::window::desk::rail::short(a)
}

fn member_name(labels: &[(String, String)], a: &str) -> String {
    labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(a)).map_or_else(|| short(a), |(_, l)| l.clone())
}

fn int_str(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::Int(x)) => x.to_string(),
        Some(Value::Str(x)) => x.clone(),
        _ => "—".to_string(),
    }
}

pub fn engage_section(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft) {
    let engaged = engaged_rows(s, guild);
    if let Some(crate::desk_nav::Frame::Engaged(target)) = s.nav.top(crate::state::Page::Guild).cloned() {
        let _ = pool_now(ui, s, guild, &draft.judges);
        return engaged_page(ui, s, guild, &engaged, &target);
    }
    pool_card(ui, s, guild, draft);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    engaged_table(ui, s, &engaged);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    engage_card(ui, s, guild, draft, &engaged);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    router_card(ui, s);
    super::company::proposals_card(ui, s, &[galeed_cli::v4::company::TAG_ENGAGE]);
}

fn engaged_rows(s: &Shell, guild: &str) -> Result<Vec<Value>, String> {
    let data = s.data.clone();
    crate::kept::held("panel.engagements", guild, || panel::engagements(&data, guild))
}

fn target_row(s: &Shell, (target, r): &(panel::Target, Value)) -> Vec<Cell> {
    let expires = match r.get(panel::key::EXPIRES) {
        Some(Value::Int(x)) => s.time_text(*x),
        _ => int_str(r, panel::key::EXPIRES),
    };
    let off = crate::engaged::of_target(&s.engaged, &target.key()).into_iter().find(|x| !x.off.is_empty()).map(|x| format!("{} \u{b7} {}", crate::window::desk::cases::chain_named(s, x.chain), x.said(s).join(t(Key::RefusalDetailJoin))));
    let name = match not_on(s, target).or(off) {
        Some(owed) => Cell::Two(target_name(s, target), owed),
        None => Cell::Text(target_name(s, target)),
    };
    vec![name, Cell::Tag(crate::window::desk::member(crate::lang::Key::of_panel_kind(str_of(r, panel::key::KIND))).to_string()), Cell::Mono(int_str(r, panel::key::MEMBERS)), Cell::Mono(expires)]
}

fn not_on(s: &Shell, target: &panel::Target) -> Option<String> {
    super::owed_on(s, &crate::owed::of_venue(&super::owed_now(s), &target.key()))
}

fn target_name(s: &Shell, target: &panel::Target) -> String {
    let chain = s.seat_chain().unwrap_or(0);
    let named = |k: &str| crate::window::desk::cases::venue_named(s, chain, k);
    let standard = target.standard.as_deref().filter(|h| !h.is_empty());
    standard.and_then(named).or_else(|| named(&target.at)).unwrap_or_else(|| short(standard.unwrap_or(&target.at)))
}

fn pool_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft) {
    let chain = s.wire.chain_id;
    let pool = pool_now(ui, s, guild, &draft.judges);
    let labels = roster::labels(&s.data, guild).unwrap_or_default();
    let count = match &pool {
        Some(Ok(r)) => panel::ready_of(r).len().to_string(),
        _ => "—".to_string(),
    };
    let raw: Vec<(String, String)> = draft
        .judges
        .iter()
        .map(|j| {
            let a = roster::written_address(&j.addr);
            (member_name(&labels, &a), a)
        })
        .collect();
    let wire = s.reader_line();
    let row_of = |i: usize| {
        let a = &raw[i].1;
        let standing = match &pool {
            Some(Ok(r)) => r.iter().find(|(x, _)| x == a).map(|(_, st)| *st),
            _ => None,
        };
        let why = panel::pool_seats_of(&s.panel, chain, &draft.judges).and_then(|g| g.as_ref().ok()).and_then(|seats| panel::seat_reasons(seats).into_iter().find(|(l, _, _)| l == a).map(|(_, _, w)| w));
        let (mark, word) = match standing {
            Some(roster::Standing::Confirmed) => (galeed_ui::mark::Mark::Ok, t(Key::PanelSeatIn).to_string()),
            Some(roster::Standing::Pending) => (galeed_ui::mark::Mark::Warn, why.map_or_else(|| t(Key::RosterPending).to_string(), |w| t(exclude_words(w)).to_string())),
            Some(roster::Standing::Unread) | None => (galeed_ui::mark::Mark::Todo, t(Key::SetNotRead).to_string()),
        };
        let fin = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(a)).map(|p| p.final_addr()).unwrap_or_else(|| a.clone());
        vec![Cell::Text(raw[i].0.clone()), Cell::Lamp(mark, word), Cell::Text(crate::guildaudit::cell(&crate::guildaudit::state(&wire, &fin)))]
    };
    let states = crate::guildaudit::cell_states();
    let cols = [Col::new(t(Key::GhomeColMember)), Col::new(t(Key::ColState)), Col::new(t(Key::AuditDo)).fitting(&states)];
    let generation = crate::window::desk::common::gen_of(s, (guild, raw.len(), pool.as_ref().map(|p| p.as_ref().map(|r| r.len()).ok())));
    crate::window::desk::common::section(ui, &fill1(Key::PanelPool, &count), "", |ui| {
        if let Some(Err(why)) = &pool {
            let said = super::refusal_sentence(&crate::actions::Refusal::named(why.clone()));
            if crate::desk_fault::is_state(why) {
                galeed_ui::paint::text(ui, &said, galeed_ui::tokens::Type::Small, galeed_ui::palette::c(galeed_ui::palette::C::Ink3));
            } else {
                super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
            }
        }
        let _ = crate::window::desk::common::rows(ui, "panel.pool", &cols, true, false, t(Key::PanelPoolNone), generation, raw.len(), row_of);
    });
    if !raw.is_empty() {
        ui.add_space(galeed_ui::tokens::S2);
        let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
        crate::window::common::details_card(ui, "panel.pool.details", &rows);
    }
    let (audit, audit_on) = super::quality::audit_face(s);
    let reading = s.reading_now(READ_POOL);
    let mut audit_pressed = false;
    let again = crate::window::desk::common::keys_row(ui, |ui| {
        let r = crate::window::desk::keys::key(ui, t(Key::PanelPoolReread), galeed_ui::button::Role::Secondary, !draft.judges.is_empty() && !reading).clicked();
        audit_pressed = super::quality::audit_key(ui, audit, audit_on);
        r
    });
    if again {
        panel::forget_pool(&mut s.panel);
        start_pool_read(s, Some(ui.ctx()), true, guild, &draft.judges);
    }
    if audit_pressed {
        super::quality::ask_audits(s, ui.ctx(), guild);
    }
}

fn engaged_table(ui: &mut egui::Ui, s: &mut Shell, engaged: &Result<Vec<Value>, String>) {
    let targets = engaged.as_ref().map(|r| panel::engaged_targets(r)).unwrap_or_default();
    let cols = [Col::new(t(Key::PanelColTarget)), Col::new(t(Key::U3RawType)), Col::new(t(Key::PanelColMembers)), Col::new(t(Key::RosterColExpires))];
    let generation = crate::window::desk::common::gen_of(s, targets.len());
    let open = crate::window::desk::common::section(ui, &fill1(Key::PanelEngagements, &targets.len().to_string()), "", |ui| {
        if let Err(why) = engaged {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        }
        crate::window::desk::common::rows(ui, "panel.engaged", &cols, true, true, t(Key::TenureCostNone), generation, targets.len(), |i| target_row(s, &targets[i])).row
    });
    if let Some(i) = open {
        s.push(crate::desk_nav::Frame::Engaged(targets[i].0.key()));
    }
}

fn in_force(engaged: &Result<Vec<Value>, String>, target: &panel::Target) -> bool {
    engaged.as_ref().is_ok_and(|rows| panel::in_force(rows, target, super::now()))
}

fn engage_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft, engaged: &Result<Vec<Value>, String>) {
    let chain = s.wire.chain_id;
    let now = s.guild_covenant(chain, guild);
    let covenant = now.covenant().cloned();
    let failed = s.panel.pool.iter().find(|(_, c, _)| *c == chain).and_then(|(_, _, r)| r.as_ref().err().cloned());
    let items = panel::standard_items(&s.data, guild, draft, covenant.as_ref(), chain);
    uncounted(ui, s, guild, draft);
    let in_use = super::studio::in_use(s);
    let declared = |hash: &str| items.iter().any(|(_, it)| str_of(it, n::S_CODE_HASH).eq_ignore_ascii_case(hash));
    let mut pick: Option<(String, String)> = None;
    let mut flip = false;
    crate::window::desk::common::section(ui, t(Key::PanelForm), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for p in crate::amanah::kinds::presets().iter().filter(|p| p.offered(s.seat_chain().unwrap_or(0), &in_use)) {
                let (Some((hash, _)), Some(book)) = (p.on(s.seat_chain().unwrap_or(0)), p.panel_on(s.seat_chain().unwrap_or(0))) else { continue };
                let said = match (&now, &failed) {
                    (panel::CovenantNow::Unread, Some(why)) => super::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
                    (panel::CovenantNow::Unread, None) => t(Key::PeekReading).to_string(),
                    _ => t(if declared(hash) { Key::PanelDeclared } else { Key::PanelUndeclared }).to_string(),
                };
                let sub = format!("{} · {said}", t(Key::StudioItemStandard));
                fm.with(ui, p.name(), &sub, |ui| {
                    if in_force(engaged, &panel::Target::on_book(book, hash)) {
                        galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Ok, t(Key::PanelEngaged));
                    } else if crate::window::desk::keys::write_key(ui, t(Key::PanelFormGo), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked() {
                        pick = Some((hash.to_string(), book.to_string()));
                    }
                });
            }
            flip = fm.switch(ui, t(Key::PanelEngageCustom), "", s.panel.custom_open, true);
        });
    });
    if flip {
        s.panel.custom_open = !s.panel.custom_open;
    }
    if let Some((hash, book)) = pick {
        s.panel.form = panel::EngageForm { book: true, panel_book: book, standard_code_hash: hash.clone(), router: String::new(), expires: String::new(), ..panel::EngageForm::default() };
        s.panel.item = items.iter().find(|(_, it)| str_of(it, n::S_CODE_HASH).eq_ignore_ascii_case(&hash)).cloned();
        s.panel.confirming = true;
    }
    if !s.panel.custom_open {
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut read_code = false;
    let mut read_type = false;
    let field = |ui: &mut egui::Ui, value: &mut String, bad: bool| {
        let w = ui.available_width();
        galeed_ui::input::field(ui, value, "", w, galeed_ui::input::Look { mono: true, bad, ..Default::default() })
    };
    let hex20 = |x: &str| galeed::hexform::is_hex20(&crate::amanah::canon_addr(x));
    let hex32 = |x: &str| galeed::hexform::is_hex32(x.trim());
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let labels = [t(Key::StudioItemAddress), t(Key::StudioItemStandard)];
            let mut at = usize::from(s.panel.form.book);
            fm.row_with(ui, None, t(Key::U3RawType), "", galeed_ui::card::Value::None, |ui| {
                if crate::window::desk::common::segmented(ui, "panel.custom.kind", &labels, &[], &[], &mut at).is_some() {
                    s.panel.form.book = at == 1;
                }
            });
            let f = &mut s.panel.form;
            if f.book {
                fm.row_with(ui, None, t(Key::StudioItemCodeHash), "", galeed_ui::card::Value::None, |ui| {
                    let bad = !f.standard_code_hash.trim().is_empty() && !hex32(&f.standard_code_hash);
                    crate::window::desk::common::row_control(ui, |ui| field(ui, &mut f.standard_code_hash, bad));
                });
                fm.row_with(ui, None, t(Key::PanelBook), "", galeed_ui::card::Value::None, |ui| {
                    let bad = !f.panel_book.trim().is_empty() && !hex20(&f.panel_book);
                    crate::window::desk::common::row_control(ui, |ui| field(ui, &mut f.panel_book, bad));
                });
            } else {
                fm.row_with(ui, None, t(Key::StudioItemContract), "", galeed_ui::card::Value::None, |ui| {
                    let bad = !f.venue.trim().is_empty() && !hex20(&f.venue);
                    crate::window::desk::common::row_control(ui, |ui| field(ui, &mut f.venue, bad));
                });
                fm.row_with(ui, None, t(Key::StudioItemCodeHash), "", galeed_ui::card::Value::None, |ui| {
                    let bad = !f.venue_code_hash.trim().is_empty() && !hex32(&f.venue_code_hash);
                    crate::window::desk::common::row_control(ui, |ui| field(ui, &mut f.venue_code_hash, bad));
                });
                let at = crate::amanah::canon_addr(&f.venue);
                let said = super::studio::code_words(s.venue_code.as_ref().filter(|(a, _)| *a == at).map(|(_, got)| got), &s.panel.form.venue_code_hash);
                fm.row_with(ui, None, t(Key::StudioCodeCheck), "", galeed_ui::card::Value::None, |ui| {
                    read_code = crate::window::desk::keys::key(ui, t(Key::StudioCodeCheck), galeed_ui::button::Role::Secondary, hex20(&at)).clicked();
                    if let Some((mark, words)) = &said {
                        galeed_ui::states::okline(ui, *mark, words);
                    }
                });
            }
        });
    });
    if read_code {
        let (at, wire) = (crate::amanah::canon_addr(&s.panel.form.venue), s.line_first());
        crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::VenueCode, move || {
            let got = crate::publish::venue_code_at(&wire, &at);
            Box::new(move |s: &mut Shell| s.venue_code = Some((at, got)))
        });
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let venue = crate::amanah::canon_addr(&s.panel.form.venue);
    let quoted = covenant.as_ref().is_some_and(|c| crate::state::reads::quote_bytes(c.raw.get(crate::amanah::member::QUOTES).unwrap_or(&Value::Null)).iter().any(|(k, _)| k.to_ascii_lowercase().contains(&venue)));
    crate::window::desk::common::section(ui, t(Key::StudioVenueType), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let (mark, line) = match &s.panel.custom_type {
                Some(Ok(qt)) => (galeed_ui::mark::Mark::Ok, format!("{} · {}", fill1(Key::StudioVenueTypeN, &galeed_venue::abi::tuple_types(qt).map_or(0, |t| t.len()).to_string()), t(if quoted { Key::PanelQuoteIn } else { Key::PanelQuoteOut }))),
                Some(Err(why)) => (galeed_ui::mark::Mark::Bad, super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))),
                None => (galeed_ui::mark::Mark::Warn, t(Key::StudioVenueTypeNone).to_string()),
            };
            fm.row_with(ui, None, "", "", galeed_ui::card::Value::None, |ui| {
                read_type = crate::window::desk::keys::key(ui, t(Key::StudioItemReadType), galeed_ui::button::Role::Secondary, !s.panel.form.book && hex20(&venue)).clicked();
                galeed_ui::states::okline(ui, mark, &line);
            });
        });
    });
    if read_type {
        let wire = s.line_first();
        let at = venue.clone();
        crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::QuoteType, move || {
            let got = crate::publish::read_type_strings(&wire, &at).map(|(qt, _)| qt);
            Box::new(move |s: &mut Shell| s.panel.custom_type = Some(got))
        });
    }
    let f = &s.panel.form;
    let filled = if f.book { hex32(&f.standard_code_hash) && hex20(&f.panel_book) } else { hex20(&f.venue) && hex32(&f.venue_code_hash) };
    let mut go = false;
    crate::window::desk::common::keys_row(ui, |ui| {
        if !filled {
            galeed_ui::paint::text(ui, t(if f.book { Key::PanelNeedStandard } else { Key::StudioVenueNeedAddress }), galeed_ui::tokens::Type::Note, c(C::Ink3));
        }
        go = crate::window::desk::keys::write_key(ui, t(Key::PanelFormGo), galeed_ui::button::Role::Guide, filled && panel::pool_open(draft.judges.len()) && !s.worker.busy()).clicked();
    });
    if go {
        if s.panel.form.book {
            let hash = s.panel.form.standard_code_hash.trim().to_ascii_lowercase();
            s.panel.item = items.iter().find(|(_, it)| str_of(it, n::S_CODE_HASH).eq_ignore_ascii_case(&hash)).cloned();
        }
        s.panel.confirming = true;
    }
}

pub fn address_typed(typed: &str) -> Result<(), &'static str> {
    if typed.is_empty() || galeed::hexform::is_hex20(&crate::amanah::canon_addr(typed)) {
        Ok(())
    } else {
        Err(t(Key::RefAddrShape))
    }
}

fn router_card(ui: &mut egui::Ui, s: &mut Shell) {
    let me = s.account().unwrap_or_default();
    let stored = crate::actions::router_of(&s.data, &me).unwrap_or_default();
    let mut typed = None;
    let mut pick = false;
    crate::window::desk::common::section(ui, t(Key::PanelRouterCard), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            typed = crate::window::desk::common::setting(ui, fm, t(Key::PanelRouterAddr), &mut s.router_edit, &stored, address_typed);
            let shown = if s.panel.router_rules.trim().is_empty() { t(Key::RouterRulesAny).to_string() } else { galeed_ui::width::file_name(&s.panel.router_rules) };
            pick = fm.field(ui, t(Key::RouterRules), Some(t(Key::CommonOptional)), None, |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = crate::window::desk::keys::key(ui, t(Key::SettingsWhereChange), galeed_ui::button::Role::Secondary, true).clicked();
                    let room = ui.available_width();
                    let _ = galeed_ui::paint::line(ui, &shown, galeed_ui::tokens::Type::Body, galeed_ui::palette::c(galeed_ui::palette::C::Ink), room);
                    r
                })
                .inner
            });
        });
    });
    if let Some(r) = typed {
        match crate::desk_action::set_router_here(s, me.to_string(), r.clone()) {
            Ok(()) => {
                s.router_edit.land();
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    if let Some(path) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new("panel.router.rules"), pick.then_some(crate::platform::Pick::File)) {
        s.panel.router_rules = path;
    }
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::write_key(ui, t(Key::RouterDeploy), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked()) {
        s.panel.router_confirming = true;
    }
}

fn engaged_page(ui: &mut egui::Ui, s: &mut Shell, guild: &str, engaged: &Result<Vec<Value>, String>, key: &str) {
    let rows = engaged.as_ref().map(|r| r.as_slice()).unwrap_or_default();
    let Some(target) = &panel::Target::named(rows, key) else { return super::gone(ui) };
    let (Some((_, face)), Some(row)) = (panel::engaged_targets(rows).into_iter().find(|(t, _)| t == target), panel::latest_row(rows, target).cloned()) else {
        return super::gone(ui);
    };
    let book = str_of(&face, panel::key::KIND) == n::K_BOOK;
    let kind = t(if book { Key::StudioItemStandard } else { Key::StudioItemAddress });
    let expires = match face.get(panel::key::EXPIRES) {
        Some(Value::Int(x)) => s.time_text(*x),
        _ => int_str(&face, panel::key::EXPIRES),
    };
    let seen: Vec<crate::engaged::Seen> = crate::engaged::of_target(&s.engaged, &target.key()).into_iter().cloned().collect();
    let mut again = false;
    let owed = crate::owed::whys_of(&super::owed_now(s), &target.key());
    let stale = !owed.is_empty() || seen.iter().any(|x| !x.off.is_empty());
    let router = face.get(panel::key::ROUTER).and_then(Value::as_str).map_or_else(|| t(Key::PanelRouterOwn).to_string(), |x| if crate::amanah::is_zero_address(x) { t(Key::PanelRouterOwn).to_string() } else { short(x) });
    let pills = if panel::row_handed_out(&row) { vec![galeed_ui::card::HeroPill { words: t(Key::PanelPendingSign).to_string(), tone: Tone::Warn, live: false }] } else { Vec::new() };
    galeed_ui::card::hero(ui, &target_name(s, target), kind, false, &pills);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut raw = vec![(t(Key::PanelColTarget).to_string(), target.at.clone()), (t(Key::RosterSentTx).to_string(), int_str(&face, panel::key::TX))];
    raw.extend(target.standard.iter().filter(|h| !h.is_empty()).map(|h| (t(Key::StudioItemCodeHash).to_string(), h.clone())));
    let landed_at = panel::row_block(&row).map(|b| super::chain_at(s.zone(), super::block_at(s, s.wire.chain_id, Some(b))));
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::U3RawType), galeed_ui::card::Show::Text(kind));
            fm.row(ui, t(if book { Key::PanelBook } else { Key::StudioItemContract }), "", galeed_ui::card::Value::Mono(&short(&target.at)));
            let _ = fm.info(ui, t(Key::PanelFormRouter), galeed_ui::card::Show::Text(&router));
            let _ = fm.info(ui, t(Key::RosterColExpires), galeed_ui::card::Show::Text(&expires));
            for (c, why) in &owed {
                let said = if why.is_empty() { String::new() } else { super::refusal_sentence(&crate::actions::Refusal::named(why.clone())) };
                fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &super::owed_on(s, &[*c]).unwrap_or_default(), &said, galeed_ui::card::Value::None, |_| ());
            }
            for x in crate::engaged::of_target(&s.engaged, &target.key()) {
                let at = crate::window::desk::cases::chain_named(s, x.chain);
                match &x.unread {
                    Some(why) => {
                        fm.row_with(ui, Some(galeed_ui::mark::Mark::Todo), &format!("{at} \u{b7} {}", t(Key::SetNotRead)), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), galeed_ui::card::Value::None, |_| ());
                    }
                    None => {
                        for line in x.said(s) {
                            fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &format!("{at} \u{b7} {line}"), "", galeed_ui::card::Value::None, |_| ());
                        }
                    }
                }
            }
            if stale {
                fm.keys(ui, |ui| again = crate::window::desk::keys::write_key(ui, t(Key::PanelReengage), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked());
            }
            if let Some(at) = &landed_at {
                let _ = fm.info(ui, t(Key::PanelEngagedAt), galeed_ui::card::Show::Text(at));
            }
            let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
            crate::window::common::details_row(ui, fm, "panel.engaged.details", &rows);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let labels = roster::labels(&s.data, guild).unwrap_or_default();
    let members = panel::row_members(&row);
    let generation = crate::window::desk::common::gen_of(s, (target.key(), members.len()));
    crate::window::desk::common::section(ui, &fill1(Key::PanelColMembers, ""), "", |ui| {
        let _ = crate::window::desk::common::rows(ui, "panel.engaged.members", &[Col::new(t(Key::GhomeColMember))], false, false, t(Key::PanelPoolNone), generation, members.len(), |i| vec![Cell::Two(member_name(&labels, &members[i]), short(&members[i]))]);
    });
    if panel::row_handed_out(&row) {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        landed_card(ui, s, guild);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    draws_card(ui, s, guild);
    ui.add_space(galeed_ui::tokens::CARD_GAP * 2.0);
    if !stale {
        again = crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::write_key(ui, t(Key::PanelReengage), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked());
    }
    if again {
        s.panel.form = if book {
            panel::EngageForm { book: true, panel_book: target.at.clone(), standard_code_hash: target.standard.clone().unwrap_or_default(), ..panel::EngageForm::default() }
        } else {
            panel::EngageForm { book: false, venue: target.at.clone(), venue_code_hash: row.get(n::K_CODE_HASH).and_then(Value::as_str).unwrap_or_default().to_string(), ..panel::EngageForm::default() }
        };
        s.panel.form.expires = match face.get(panel::key::EXPIRES) {
            Some(Value::Int(x)) if stale && !seen.iter().any(crate::engaged::Seen::dated) => Some(seen.iter().map(|s| s.expires).fold(*x, u64::max)).filter(|x| *x > super::now()).map(|x| x.to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        s.panel.form.router = face.get(panel::key::ROUTER).and_then(Value::as_str).filter(|x| !crate::amanah::is_zero_address(x)).unwrap_or_default().to_string();
        if book || !s.panel.form.venue_code_hash.is_empty() {
            s.panel.confirming = true;
        } else {
            code_then_confirm(s, ui.ctx(), &target.at);
        }
    }
}

fn code_then_confirm(s: &mut Shell, ctx: &egui::Context, target: &str) {
    let (at, wire) = (target.to_ascii_lowercase(), s.line_first());
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::VenueCode, move || {
        let got = crate::publish::venue_code_at(&wire, &at);
        Box::new(move |s: &mut Shell| code_landed(s, &at, got))
    });
}

pub fn code_landed(s: &mut Shell, at: &str, got: Result<Option<String>, String>) {
    match got {
        Ok(Some(code)) if s.panel.form.venue.eq_ignore_ascii_case(at) => (s.panel.form.venue_code_hash, s.panel.confirming) = (code.to_ascii_lowercase(), true),
        Ok(Some(_)) => {}
        Ok(None) => s.toast.say_bad(t(Key::StudioCodeNone), "", at.to_string()),
        Err(why) => s.fail(crate::actions::Refusal::named(why)),
    }
}

fn draws_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let d = match s.draws_shown(guild) {
        Ok(d) => d,
        Err(why) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
            return;
        }
    };
    let count = d.cases.len().to_string();
    let mut line = match &d.last {
        Some((_, Some(block), _)) => fill2(Key::PanelDrawLine, &count, &block.to_string()),
        _ => fill1(Key::PanelDrawNever, &count),
    };
    if !d.unread.is_empty() {
        line = format!("{line} · {}", fill1(Key::PanelDrawUnread, &d.unread.len().to_string()));
    }
    if let Some(why) = &d.said {
        line = format!("{line} · {}", super::refusal_parts(&crate::actions::Refusal::named(why.clone())).0);
    }
    let raw: Vec<(String, String)> = d.said.iter().filter_map(|why| super::refusal_parts(&crate::actions::Refusal::named(why.clone())).1).map(|x| (t(Key::PanelDraw).to_string(), x)).collect();
    let mut typed = None;
    crate::window::desk::common::section(ui, t(Key::PanelDraw), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::PanelDraw), galeed_ui::card::Show::Text(&line));
            typed = crate::window::desk::common::setting(ui, fm, t(Key::PanelDrawer), &mut s.drawer_edit, &d.drawer, |x| if x.is_empty() || galeed::hexform::is_hex20(&x.to_ascii_lowercase()) { Ok(()) } else { Err(t(Key::RefAddrShape)) });
        });
        super::roster::details(ui, "panel.draw.details", &raw);
    });
    if let Some(x) = typed {
        match s.keep_drawer(guild, &x.to_ascii_lowercase()) {
            Ok(()) => {
                s.drawer_edit.land();
            }
            Err(why) => s.fail(crate::actions::Refusal::named(why)),
        }
    }
    if !s.panel.draw_rows.is_empty() {
        let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::ColState))];
        let row_of = |i: usize| {
            let r = &s.panel.draw_rows[i];
            let said = match (&r.sent, &r.why) {
                (Some(x), _) => fill1(Key::PanelDrawRowSent, &short(&x.tx)),
                (None, Some(why)) => super::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
                (None, None) => t(Key::PanelDrawRowNone).to_string(),
            };
            vec![Cell::Mono(short(&r.case)), Cell::Text(said)]
        };
        ui.add_space(galeed_ui::tokens::S2);
        let generation = crate::window::desk::common::gen_of(s, s.panel.draw_rows.len());
        let _ = crate::window::desk::common::rows(ui, "panel.draw.rows", &cols, true, false, "", generation, s.panel.draw_rows.len(), row_of);
    }
}

fn landed_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let typed = galeed::hexform::is_hex32(&s.panel.landed_tx.trim().to_ascii_lowercase());
    let mut read = false;
    crate::window::desk::common::section(ui, t(Key::PanelPendingSign), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::PanelLandedTx), "", galeed_ui::card::Value::None, |ui| {
                crate::window::desk::common::row_control(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        read = crate::window::desk::keys::key(ui, t(Key::PanelLandedRead), galeed_ui::button::Role::Secondary, typed).clicked();
                        ui.add_space(galeed_ui::tokens::S2);
                        let w = ui.available_width();
                        let _ = galeed_ui::input::field(ui, &mut s.panel.landed_tx, "", w, galeed_ui::input::Look { mono: true, ..Default::default() });
                    });
                });
            });
            match &s.panel.landed {
                Some(Ok(k)) => {
                    let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Ok), &fill1(Key::PanelLandedDone, &k.to_string()), "", galeed_ui::card::Value::None, |_| {});
                }
                Some(Err(why)) => {
                    let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Bad), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", galeed_ui::card::Value::None, |_| {});
                }
                None => {}
            }
        });
    });
    if read {
        let (data, g, w, tx) = (s.data.clone(), guild.to_string(), s.line_first(), s.panel.landed_tx.clone());
        crate::desk_action::read(s, Some(ui.ctx()), true, READ_LANDED, move || {
            let got = panel::landed_by_tx(&data, &g, &crate::publish::Line::Wire(&w), w.chain_id, &tx);
            Box::new(move |s: &mut Shell| {
                if got.is_ok() {
                    s.panel.landed_tx.clear();
                }
                s.panel.landed = Some(got);
            })
        });
    }
}

pub fn exclude_words(why: &str) -> Key {
    match why {
        w if w == n::EXCLUDE_SAME_FINAL => Key::PanelExcludeSameFinal,
        w if w == n::EXCLUDE_UNANCHORED => Key::PanelExcludeUnanchored,
        w if w == n::EXCLUDE_UNDECIDED => Key::RefusalLedgerUndecided,
        _ => Key::RosterPending,
    }
}

pub fn engage_rows(s: &Shell) -> Vec<(String, String)> {
    let Some(draft) = s.roster.draft.as_ref() else { return Vec::new() };
    let guild = s.account().unwrap_or_default();
    let labels = roster::labels(&s.data, &guild).unwrap_or_default();
    match panel::pool_seats_of(&s.panel, s.wire.chain_id, &draft.judges) {
        Some(Ok(seats)) => {
            let mut rows: Vec<(String, String)> = seats.members.iter().map(|m| (t(Key::PanelSeatIn).to_string(), member_name(&labels, &galeed::hexform::encode(m)))).collect();
            rows.extend(panel::seat_reasons(seats).into_iter().map(|(l, _, w)| (t(exclude_words(w)).to_string(), member_name(&labels, &l))));
            rows
        }
        Some(Err(why)) => vec![(t(Key::PanelPoolSeats).to_string(), super::refusal_sentence(&crate::actions::Refusal::named(why.clone())))],
        None => vec![(t(Key::PanelPoolSeats).to_string(), t(Key::SetNotRead).to_string())],
    }
}

fn lacking_line(s: &Shell) -> Option<String> {
    let (set, all) = s.panel.on.as_ref()?;
    let lacking: Vec<&(u64, String)> = all.iter().filter(|(_, why)| why == panel::R_NO_TARGET).collect();
    if lacking.is_empty() {
        return None;
    }
    let acct = s.account().unwrap_or_default();
    let names = |cs: Vec<u64>| cs.iter().map(|c| crate::own::chain_word(&s.data, &acct, *c)).collect::<Vec<_>>().join(", ");
    let only: Vec<u64> = set.iter().copied().filter(|c| !lacking.iter().any(|(x, _)| x == c)).collect();
    Some(crate::lang_own::fill_named(Key::PanelOnlyOn, &[&names(only), &names(lacking.iter().map(|(c, _)| *c).collect())], &[0, 1]))
}

fn engaging_on(s: &Shell) -> Vec<u64> {
    let absent = |c: &u64, all: &[(u64, String)]| all.iter().any(|(x, why)| x == c && why == panel::R_NO_TARGET);
    s.panel.on.as_ref().map(|(set, all)| set.iter().copied().filter(|c| !absent(c, all)).collect()).unwrap_or_default()
}

pub fn each_chain_said(s: &Shell, chains: &[u64]) -> Option<String> {
    if chains.len() < 2 {
        return None;
    }
    let names: Vec<String> = chains.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect();
    Some(crate::lang_own::fill_named(Key::SendsOnEach, &[&names.join(t(Key::ListJoin)), &chains.len().to_string()], &[0]))
}

pub fn publishes_on(s: &Shell) -> Vec<String> {
    let set = s.account().and_then(|a| crate::endpoints::home_chains(&s.data, &a)).unwrap_or_default();
    each_chain_said(s, &set).into_iter().collect()
}

pub fn confirm_engage(ctx: &egui::Context, s: &mut Shell, guild: &str) {
    if !s.panel.confirming {
        return;
    }
    if s.roster.draft.is_none() {
        s.panel.confirming = false;
        s.panel.fee_asked = false;
        return;
    }
    let of = (s.panel.form.expires.trim().to_string(), s.panel.form.router.trim().to_string());
    let moved = s.panel.fee_asked && s.panel.fee_of != of && panel::form_whole(&s.panel.form) && of.0.parse::<u64>().is_ok() && !s.reading_now(READ_ENGAGE_ESTIMATE);
    if !s.panel.fee_asked || moved {
        s.panel.fee_asked = true;
        s.panel.fee = None;
        s.panel.on = None;
        s.panel.there.clear();
        if s.panel.form.expires.trim().is_empty() {
            s.panel.form.expires = panel::default_expires(super::now()).to_string();
        }
        s.panel.fee_of = (s.panel.form.expires.trim().to_string(), s.panel.form.router.trim().to_string());
        let (data, g, wire, form, at) = (s.data.clone(), guild.to_string(), s.line_first(), s.panel.form.clone(), super::now());
        crate::desk_action::read(s, None, false, READ_ENGAGE_ESTIMATE, move || {
            let set = crate::endpoints::home_chains(&data, &g).unwrap_or_default();
            let others: Vec<u64> = set.iter().copied().filter(|c| *c != wire.chain_id).collect();
            let lacking = if others.is_empty() { Vec::new() } else { panel::lacking_on(&data, &g, &form, &others) };
            let on: Vec<u64> = std::iter::once(wire.chain_id).chain(others.into_iter().filter(|c| !lacking.iter().any(|(x, why)| x == c && why == panel::R_NO_TARGET))).collect();
            let got = panel::engage_estimate_each(&data, &g, &wire, &form, at, &on);
            let (got, there) = got.map_or_else(|e| (Err(e), Vec::new()), |(sum, there)| (Ok(sum), there));
            Box::new(move |s: &mut Shell| {
                if s.panel.fee_asked {
                    s.panel.fee = Some(got);
                    s.panel.there = there;
                    s.panel.on = Some((set, lacking));
                }
            })
        });
    }
    let fee = match &s.panel.fee {
        Some(Ok((_, total, _))) => crate::window::own::gas_said(Some(s.wire.chain_id), &crate::window::common::eth_cap(*total)),
        got => super::roster::fee_not_figured(got.as_ref().and_then(|r| r.as_ref().err()).map(String::as_str), s.reading_now(READ_ENGAGE_ESTIMATE)),
    };
    let fallback = matches!(s.panel.fee, Some(Ok((_, _, true))));
    let book = s.panel.form.book;
    let target = roster::written_address(if book { &s.panel.form.panel_book } else { &s.panel.form.venue });
    let me = s.account().unwrap_or_default();
    let ours = crate::actions::router_of(&s.data, &me).filter(|r| galeed::hexform::is_hex20(r));
    let word = s.guild_covenant(s.wire.chain_id, guild).covenant().map(|c| c.sha256.clone());
    let mut rows = vec![
        (t(Key::PanelColTarget).to_string(), target_name(s, &panel::Target::of_form(&s.panel.form))),
        (t(Key::U3RawType).to_string(), t(if book { Key::StudioItemStandard } else { Key::StudioItemAddress }).to_string()),
        (t(if book { Key::PanelBook } else { Key::StudioItemContract }).to_string(), short(&target)),
        (t(Key::GuildTabTerms).to_string(), word.as_ref().map_or_else(|| t(Key::PanelNoCovenant).to_string(), |w| short(w))),
    ];
    rows.extend(engage_rows(s));
    let mut raw = vec![(t(Key::PanelColTarget).to_string(), target.clone()), (t(Key::TenureSucceedFrom).to_string(), s.guild_chain().unwrap_or_else(|| roster::written_address(guild)))];
    if let Some(w) = &word {
        raw.push((t(Key::PanelFormTerms).to_string(), w.clone()));
    }
    raw.extend(super::roster::fee_why(s.panel.fee.as_ref().and_then(|r| r.as_ref().err()).map(String::as_str)));
    let code = s.panel.form.standard_code_hash.trim().to_ascii_lowercase();
    if book && !code.is_empty() {
        raw.push((t(Key::StudioItemCodeHash).to_string(), code));
    }
    let body = super::company::confirm_lines(s, true);
    let zone = s.zone();
    let busy = s.worker.busy();
    let mut hit = None;
    crate::window::desk::sheet(ctx, "panel-engage", crate::window::desk::dims::SHEET_WIDTHS[1], |ui| {
        crate::window::desk::sheet_title(ui, t(Key::PanelForm));
        for line in &body {
            galeed_ui::paint::text(ui, line, galeed_ui::tokens::Type::Note, c(C::Ink2));
        }
        galeed_ui::card::form(ui, |ui, fm| {
            for (k, v) in &rows {
                let _ = fm.info(ui, k, galeed_ui::card::Show::Text(v));
            }
            let (there, sends): (Vec<u64>, Vec<u64>) = engaging_on(s).into_iter().partition(|c| s.panel.there.contains(c));
            if let Some(line) = each_chain_said(s, &sends) {
                fm.row(ui, &line, "", galeed_ui::card::Value::None);
            }
            if !there.is_empty() {
                let names: Vec<String> = there.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect();
                fm.row(ui, &fill1(Key::PanelAlreadyOn, &names.join(t(Key::ListJoin))), "", galeed_ui::card::Value::None);
            }
            if let Some(line) = lacking_line(s) {
                fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &line, "", galeed_ui::card::Value::None, |_| ());
            }
            let words: Vec<String> = std::iter::once(t(Key::PanelRouterOwn).to_string()).chain(ours.iter().map(|r| fill1(Key::PanelRouterGuild, &short(r)))).collect();
            let labels: Vec<&str> = words.iter().map(String::as_str).collect();
            let mut at = usize::from(ours.is_some() && !s.panel.form.router.trim().is_empty());
            fm.row_with(ui, None, t(Key::PanelFormRouter), "", galeed_ui::card::Value::None, |ui| {
                if crate::window::desk::common::segmented(ui, "panel.engage.router", &labels, &[], &[], &mut at).is_some() {
                    s.panel.form.router = if at == 1 { ours.clone().unwrap_or_default() } else { String::new() };
                }
            });
            fm.row_with(ui, None, t(Key::RosterExpires), "", galeed_ui::card::Value::None, |ui| {
                crate::window::desk::common::moment_control(ui, |ui| crate::window::desk::common::moment(ui, zone, "panel.form.expires", &mut s.panel.form.expires));
            });
            let _ = fm.info(ui, t(Key::U3GasEstimate), galeed_ui::card::Show::Text(&fee));
            if let Some(why) = s.panel.fee.as_ref().and_then(|r| r.as_ref().err()).filter(|w| crate::deskcore::ends_later(w).is_some()) {
                fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", galeed_ui::card::Value::None, |_| ());
            }
            if fallback {
                fm.note(ui, t(Key::RosterFeeFallback));
            }
            let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
            crate::window::common::details_row(ui, fm, "panel.engage.details", &rows);
        });
        let go = super::company::go_word(s, Key::PanelFormGo);
        hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Commit, go, !busy && !s.panel.form.expires.trim().is_empty() && panel::form_whole(&s.panel.form))]).map(|i| i == 1);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "panel-engage") {
        hit = Some(false);
    }
    match hit {
        Some(true) => {
            s.panel.confirming = false;
            s.panel.fee_asked = false;
            let wire = s.line_first();
            let (mut form, at) = (s.panel.form.clone(), super::now());
            form.chains = if s.panel.on.is_some() { engaging_on(s) } else { crate::endpoints::home_chains(&s.data, guild).unwrap_or_default() };
            super::company::job(ctx, s, move |ask| crate::work::Signing::Engage { wire: wire.clone(), form: form.clone(), now: at, ask });
            crate::desk_trace::mark(galeed::marks::Feature::G11);
        }
        Some(false) => {
            s.panel.confirming = false;
            s.panel.fee_asked = false;
        }
        None => {}
    }
}

pub const READ_ENGAGE_ESTIMATE: crate::desk_task::Read = crate::desk_task::Read::EngageEstimate;

pub fn router_table(rules: &str) -> Result<Vec<u8>, String> {
    let given = if rules.trim().is_empty() {
        None
    } else {
        let b = crate::desk_action::read_picked(rules).map_err(|r| r.name())?;
        Some(galeed::json::read_open(&b).ok_or_else(|| galeed_anchor::router::R_RULES_SHAPE.to_string())?)
    };
    galeed_cli::v4::router::table_given(given.as_ref()).map_err(|face| crate::publish::token_says(&face))
}

pub fn confirm_router(ctx: &egui::Context, s: &mut Shell) {
    if !s.panel.router_confirming {
        return;
    }
    let rules = s.panel.router_rules.trim().to_string();
    let table = if rules.is_empty() { t(Key::RouterRulesAny).to_string() } else { galeed_ui::width::file_name(&rules) };
    let from = s.seat_key.clone().unwrap_or_default();
    let rows = vec![(t(Key::RouterRules).to_string(), table), (t(Key::TenureSucceedFrom).to_string(), short(&from))];
    let raw = vec![(t(Key::RouterRules).to_string(), rules.clone()), (t(Key::TenureSucceedFrom).to_string(), from)];
    let words = crate::window::desk::sheets::Confirm {
        id: "router-deploy",
        title: t(Key::RouterDeploy),
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: Some((t(Key::RouterDeployNote), false)),
        cancel: t(Key::CfBack),
        go: t(Key::RouterDeploy),
        enabled: !s.worker.busy(),
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.panel.router_confirming = false;
            match router_table(&rules) {
                Ok(table) => {
                    let what = crate::work::Signing::RouterDeploy { wire: s.line_first(), table };
                    crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::Sign { what, key: None, batched: false });
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
        Some(false) => s.panel.router_confirming = false,
        None => {}
    }
}

pub fn pointer_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft) {
    let got = engaged_rows(s, guild);
    let tracks = match pool_now(ui, s, guild, &draft.judges) {
        Some(Ok(r)) => r.len(),
        _ => 0,
    };
    let at = s.guild_chain().unwrap_or_else(|| roster::written_address(guild));
    let pointer = galeed_roster::pointer_string(s.wire.chain_id, &at);
    let unread = got.as_ref().err().cloned();
    let said = match got.ok().map(|rows| panel::pointer_counts(&rows, tracks)) {
        Some((venues, members)) => fill2(Key::PanelPointerVenues, &venues.to_string(), &members.to_string()),
        None => t(Key::SetNotRead).to_string(),
    };
    crate::window::desk::common::section(ui, t(Key::IdSeatGrantee), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::GstudioScrollGuild), galeed_ui::card::Show::Short(&at));
            let _ = fm.info(ui, t(Key::GuildPointerShort), galeed_ui::card::Show::Copy(&pointer));
            let _ = fm.info(ui, t(Key::PanelPointerCounts), galeed_ui::card::Show::Text(&said));
        });
        if let Some(e) = unread {
            super::or_say::<()>(ui, Err(e));
        }
    });
}

pub fn verifiers_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    super::subscriptions::card(ui, s, Some(draft));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    ledger_card(ui, s, guild, draft);
}

fn uncounted(ui: &mut egui::Ui, s: &Shell, guild: &str, draft: &roster::Draft) {
    let n = panel::unaudited(&s.data, guild, &draft.judges);
    if n > 0 {
        galeed_ui::paint::text(ui, &crate::lang::fill1(Key::AuditMembersUncounted, &n.to_string()), galeed_ui::tokens::Type::Body, c(C::Ink2));
    }
}

fn ledger_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft) {
    let chain = s.chain_now.known().then(|| s.chain_now.secs());
    let rows = match crate::quality::ledger_at(&s.data, guild, &draft.judges, chain) {
        Ok(Some(r)) => r,
        Ok(None) => {
            galeed_ui::card::card(ui, |ui| {
                galeed_ui::paint::text(ui, t(Key::SetNotRead), galeed_ui::tokens::Type::Body, c(C::Ink2));
            });
            return;
        }
        Err(e) => {
            galeed_ui::card::card(ui, |ui| {
                super::or_say::<()>(ui, Err(e));
            });
            return;
        }
    };
    let mut import: Option<bool> = None;
    let mut open_claim = false;
    let mut close_claim = false;
    let raw: Vec<(String, String)> = rows.iter().map(|r| (t(Key::IdSeatVerifier).to_string(), str_of(r, panel::key::VERIFIER).to_string())).collect();
    let cols = [Col::new(t(Key::IdSeatVerifier)), Col::new(t(Key::GuildColInFlight)), Col::new(t(Key::PanelColOntime)), Col::new(t(Key::PanelColClaims))];
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |i: usize| {
        let r = &rows[i];
        let (on_time, due) = (int_str(r, panel::key::ON_TIME), int_str(r, panel::key::DUE));
        vec![crate::window::desk::cases::party_cell(&labels, str_of(r, panel::key::VERIFIER)), Cell::Mono(int_str(r, panel::key::IN_FLIGHT)), Cell::Mono(format!("{on_time}/{due}")), Cell::Mono(int_str(r, panel::key::CLAIMS))]
    };
    let generation = crate::window::desk::common::gen_of(s, rows.len());
    crate::window::desk::common::section(ui, t(Key::PanelLedger), "", |ui| crate::window::desk::common::rows(ui, "panel.ledger", &cols, true, false, t(Key::PanelLedgerNone), generation, rows.len(), row_of));
    uncounted(ui, s, guild, draft);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        super::pick_field(ui, t(Key::PanelPaperPath), &mut s.panel.paper_path, crate::platform::Pick::File);
        galeed_ui::card::grid2(ui, "panel.claim.cells", 2, |ui, i| match i {
            0 => super::studio::row_field(ui, t(Key::IdSeatVerifier), &mut s.panel.claim_verifier),
            _ => super::studio::row_field(ui, t(Key::DeskTaskHash), &mut s.panel.claim_note),
        });
        super::studio::row_field(ui, t(Key::StudioCardNote), &mut s.panel.claim_memo);
        super::roster::details(ui, "panel.ledger.details", &raw);
    });
    let paper = !s.panel.paper_path.trim().is_empty();
    let ok = !s.panel.claim_verifier.trim().is_empty() && !s.panel.claim_note.trim().is_empty();
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::DeskImport), galeed_ui::button::Role::Secondary, paper).clicked() {
            import = Some(false);
        }
        if crate::window::desk::keys::key(ui, t(Key::PanelPaperReport), galeed_ui::button::Role::Secondary, paper).clicked() {
            import = Some(true);
        }
        if crate::window::desk::keys::key(ui, t(Key::PanelClaimOpen), galeed_ui::button::Role::Secondary, ok).clicked() {
            open_claim = true;
        }
        if crate::window::desk::keys::key(ui, t(Key::PanelClaimClose), galeed_ui::button::Role::Secondary, ok).clicked() {
            close_claim = true;
        }
    });
    if let Some(report) = import {
        let from = std::path::PathBuf::from(s.panel.paper_path.trim());
        let (data, g) = (s.data.clone(), guild.to_string());
        crate::desk_action::read(s, Some(ui.ctx()), true, READ_PAPER, move || {
            let read = if report { panel::arrival(&data, &g, &crate::endpoints::Named::default(), &crate::actions::read_handed(&from).unwrap_or_default()) } else { Ok(None) };
            Box::new(move |s: &mut Shell| match read.and_then(|read| crate::desk_action::import_panel_paper(s, g, report, from, read)) {
                Ok(_) => {
                    s.toast.say(t(Key::DeskImported));
                    s.panel.paper_path.clear();
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            })
        });
    }
    if open_claim || close_claim {
        let (verifier, note, memo) = (s.panel.claim_verifier.clone(), s.panel.claim_note.trim().to_string(), s.panel.claim_memo.clone());
        if let Err(e) = crate::desk_action::claim_engagement(s, guild.to_string(), verifier, note, memo, close_claim) {
            s.fail(crate::actions::Refusal::named(e));
        }
    }
}

pub fn venues_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let engaged = engaged_rows(s, guild);
    let targets = engaged.as_ref().map(|r| panel::engaged_targets(r)).unwrap_or_default();
    let cols = [Col::new(t(Key::PanelColTarget)), Col::new(t(Key::U3RawType)), Col::new(t(Key::PanelColMembers)), Col::new(t(Key::RosterColExpires))];
    let generation = crate::window::desk::common::gen_of(s, (guild, targets.len()));
    crate::window::desk::common::section(ui, t(Key::PanelDispatched), "", |ui| {
        if let Err(why) = &engaged {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
        }
        let _ = crate::window::desk::common::rows(ui, "panel.venues", &cols, true, false, t(Key::TenureCostNone), generation, targets.len(), |i| target_row(s, &targets[i]));
    });
}


#[cfg(test)]
#[path = "../../tests/window_desk/desk_panel_reads_tests.rs"]
mod desk_panel_reads_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_panel_router_tests.rs"]
mod desk_panel_router_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_panel_engage_tests.rs"]
mod engage_tests;
