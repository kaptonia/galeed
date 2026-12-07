use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, fill2, with_detail, Key};
use crate::roster;
use crate::state::Shell;
use galeed_ui::mark::Mark;
use galeed_ui::palette::Tone;
use galeed_ui::own::table::{Cell, Col};
use crate::ledger::Lamp;

pub const ADOPT_NONE: &str = crate::roster::ADOPT_NONE;

pub const SECTIONS: [Key; 5] = [Key::GuildRoster, Key::RosterSectionHistory, Key::RosterSectionEngage, Key::RosterSectionStatus, Key::StudioPublishGo];
pub const SECTION_HISTORY: usize = 1;
pub const SECTION_ENGAGE: usize = 2;
pub const SECTION_STATUS: usize = 3;
pub const SECTION_PUBLISH: usize = 4;

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    let Some(guild) = s.account() else {
        return;
    };
    let chain = s.guild_chain().unwrap_or_else(|| guild.clone());
    if inner_page(ui, s, &guild, &chain) {
        return dialogs(ui.ctx(), s, &guild, &chain);
    }
    let members_changed = match (&s.roster.draft, &s.roster_kept) {
        (Some(now), Some(kept)) => roster::Draft { terms_draft: kept.terms_draft.clone(), carried_quotes: kept.carried_quotes.clone(), covenant_carried: kept.covenant_carried.clone(), ..now.clone() } != *kept,
        _ => false,
    };
    super::studio::unsaved_line(ui, s.roster_unsaved() && !members_changed);
    if s.roster.disk_moved {
        ui.label(t(Key::RefusalRosterDraftMoved));
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::RosterDraftReread), galeed_ui::button::Role::Secondary, true).clicked()) {
            s.reread_roster_draft();
        }
    }
    let mut at = s.roster.section;
    super::studio::tab_row_marked(ui, &SECTIONS, &mut at, &[members_changed]);
    let entered = at != s.roster.section;
    s.roster.section = at;
    if at == SECTION_HISTORY && (entered || (s.roster.logs.is_none() && s.roster.read_says.is_none())) && !s.reading_now(crate::state::READ_ROSTER) {
        s.read_roster_history(false);
    }
    let Some(mut draft) = s.roster.draft.clone() else {
        super::roster_draft_line(ui, s);
        return;
    };
    match s.roster.section {
        0 => members(ui, s, &guild, &mut draft),
        SECTION_HISTORY => history(ui, s, &chain),
        SECTION_ENGAGE => super::panel::engage_section(ui, s, &guild, &draft),
        SECTION_STATUS => status(ui, s, &guild, &mut draft),
        _ => publish(ui, s, &chain, &mut draft),
    }
    if s.roster.draft.as_ref() != Some(&draft) {
        super::roster::draft_moved(s, &chain, &draft);
    }
    s.roster.draft = Some(draft.clone());
    dialogs(ui.ctx(), s, &guild, &chain);
}

fn inner_page(ui: &mut egui::Ui, s: &mut Shell, guild: &str, chain: &str) -> bool {
    let Some(top) = s.nav.top(crate::state::Page::Guild).cloned() else { return false };
    let Some(mut draft) = s.roster.draft.clone() else { return false };
    match top {
        crate::desk_nav::Frame::CardEdit => card_page(ui, s),
        crate::desk_nav::Frame::MemberCovenant(which) => super::covpages::member_covenant(ui, s, &which),
        crate::desk_nav::Frame::RosterVersion(i) if s.roster.section == SECTION_HISTORY => {
            version_page(ui, s, chain, &mut draft, i.parse().unwrap_or(usize::MAX));
            s.roster.draft = Some(draft);
        }
        crate::desk_nav::Frame::RosterMember(a) if s.roster.section == 0 => match draft.judges.iter().position(|j| roster::written_address(&j.addr).eq_ignore_ascii_case(&a)) {
            Some(i) => member_detail(ui, s, guild, &draft, i),
            None => super::gone(ui),
        },
        crate::desk_nav::Frame::Engaged(_) if s.roster.section == SECTION_ENGAGE => super::panel::engage_section(ui, s, guild, &draft),
        _ => return false,
    }
    true
}

fn dialogs(ctx: &egui::Context, s: &mut Shell, guild: &str, chain: &str) {
    confirm_remove(ctx, s);
    confirm_publish(ctx, s, chain);
    super::company::time_dialog(ctx, s);
    confirm_status(ctx, s);
    super::panel::confirm_engage(ctx, s, guild);
    super::panel::confirm_router(ctx, s);
}

pub fn draft_moved(s: &mut Shell, guild: &str, draft: &roster::Draft) {
    if s.roster.built.is_some() {
        s.roster.built = Some(roster::build(draft, guild, s.wire.chain_id, now()));
        s.roster.estimate = None;
    }
}

pub fn receipt(ui: &mut egui::Ui, s: &Shell, kind: crate::work::SignedKind) -> bool {
    let Some(sent) = s.receipt_of(kind) else { return false };
    galeed_ui::paint::rule(ui, 0.0);
    let words = match &sent.calls {
        Some(_) => t(Key::RosterSentCalldata).to_string(),
        None => match sent.face.get(galeed_cli::names::K_TX_HASH).and_then(galeed::json::Value::as_str) {
            Some(tx) => crate::lang::with_detail(t(Key::LampAnchored), crate::window::desk::rail::short(tx)),
            None => t(Key::LampAnchored).to_string(),
        },
    };
    galeed_ui::states::okline(ui, Mark::Ok, &words);
    true
}

pub fn receipt_raw(s: &Shell, kind: crate::work::SignedKind) -> Vec<(String, String)> {
    let Some(sent) = s.receipt_of(kind) else { return Vec::new() };
    match &sent.calls {
        Some(at) => vec![(t(Key::RosterSentCalls).to_string(), at.clone())],
        None => vec![(t(Key::RosterSentTx).to_string(), sent.face.get(galeed_cli::names::K_TX_HASH).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string())],
    }
}

pub(crate) fn details(ui: &mut egui::Ui, id: &str, raw: &[(String, String)]) {
    if raw.is_empty() {
        return;
    }
    galeed_ui::fold::fold(ui, id, t(Key::ToastDetail), |ui| {
        for (k, v) in raw {
            galeed_ui::kv::kv(ui, &[(k, galeed_ui::kv::Val::mono(v))]);
        }
    });
}

pub fn read_members(s: &mut Shell, guild: &str, judges: &[roster::Judge]) {
    let (data, guild, judges, wire) = (s.data.clone(), guild.to_string(), judges.to_vec(), s.line_first());
    crate::desk_action::read(s, None, true, crate::desk_task::Read::RosterMembers, move || {
        let got = roster::read_members(&data, &guild, &wire, &judges);
        Box::new(move |s: &mut Shell| match got {
            Ok(rows) => {
                crate::panel::forget_pool(&mut s.panel);
                for (who, r) in rows {
                    match r {
                        Ok(n) => s.toast.say(fill1(Key::RosterImported, &n.to_string())),
                        Err(e) => s.fail(crate::actions::Refusal::named(crate::lang::with_detail(&e, &who))),
                    }
                }
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

pub fn save_draft(s: &mut Shell, draft: &roster::Draft) {
    s.roster.draft = Some(draft.clone());
    if let Err(r) = s.save_draft_here() {
        s.fail(r);
    }
}

fn now() -> u64 {
    super::now()
}

fn members(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    let chain = s.wire.chain_id;
    super::panel::histories_now(ui, s, guild, &draft.judges);
    let labels = roster::labels(&s.data, guild);
    let known = labels.clone().unwrap_or_default();
    let shown: Vec<usize> = (0..draft.judges.len())
        .filter(|i| {
            let a = roster::written_address(&draft.judges[*i].addr);
            let label = known.iter().find(|(x, _)| *x == a).map(|(_, l)| l.clone()).unwrap_or_default();
            roster::matches(&s.roster.query, &a, &label)
        })
        .collect();
    let cols = [Col::new(t(Key::RosterColLabel)), Col::new(t(Key::Address)), Col::new(t(Key::ColState)), Col::new(t(Key::RosterColSince)), Col::new(t(Key::RosterColGuildVersion))];
    let row_of = |k: usize| {
        let j = &draft.judges[shown[k]];
        let a = roster::written_address(&j.addr);
        let label = known.iter().find(|(x, _)| *x == a).map(|(_, l)| l.clone()).unwrap_or_default();
        let (mark, word) = standing_words(roster::standing(&s.data, guild, chain, &j.addr, crate::panel::judged_over(&s.panel, chain, &draft.judges)));
        let track = Cell::Lamp(mark, t(word).to_string());
        let since = if j.since.trim().is_empty() { "—".to_string() } else { j.since.clone() };
        let standing = s.tenure.seen.iter().find(|x| x.listed.eq_ignore_ascii_case(&a)).map(crate::window::desk::rail::status_words).unwrap_or_default();
        vec![Cell::Text(label), Cell::Mono(crate::window::desk::rail::short(&a)), Cell::Note(standing), Cell::Mono(since), track, Cell::Empty]
    };
    let mut open: Option<usize> = None;
    let mut adding = false;
    let mut query = std::mem::take(&mut s.roster.query);
    let generation = crate::window::desk::common::gen_of(s, (guild, &query, shown.len(), draft.judges.len()));
    crate::window::desk::common::section(ui, &fill1(Key::GuildJudges, &(draft.judges.len()).to_string()), "", |ui| {
        if let Err(e) = &labels {
            super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(e.clone())), "", e);
        }
        galeed_ui::width::then(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::RosterAdd), galeed_ui::button::Role::Secondary, true).clicked() {
                adding = true;
            }
        }, |ui, w| galeed_ui::input::search(ui, &mut query, t(Key::RosterSearch), w));
        ui.add_space(galeed_ui::tokens::S2);
        open = crate::window::desk::common::rows(ui, "roster.judges", &cols, true, true, t(Key::RosterJudgesNone), generation, shown.len(), row_of).row.and_then(|k| shown.get(k).copied());
    });
    s.roster.query = query;
    if adding {
        s.roster.adding_open = true;
    }
    if let Some(i) = open {
        let who = roster::written_address(&draft.judges[i].addr);
        s.push(crate::desk_nav::Frame::RosterMember(who));
        return;
    }
    add_sheet(ui.ctx(), s, draft);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    guild_card(ui, s);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::IdSeatVerifier), "", |ui| {
        let mut drop: Option<usize> = None;
        if draft.verifiers.is_empty() {
            galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Verify, t(Key::RosterVerifiersNone));
        }
        for i in 0..draft.verifiers.len() {
            let v = &mut draft.verifiers[i];
            let who = if !v.name.trim().is_empty() { v.name.trim().to_string() } else if !v.addr.trim().is_empty() { crate::window::desk::rail::short(v.addr.trim()) } else { "—".to_string() };
            galeed_ui::width::then(ui, |ui| {
                    if crate::window::desk::keys::key(ui, t(Key::KitRemove), galeed_ui::button::Role::Secondary, true).clicked() {
                        drop = Some(i);
                    }
                }, |ui, _| (|ui: &mut egui::Ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&who).font(galeed_ui::own::type_::body_medium()).color(c(C::Ink))).truncate());
                })(ui)).1;
            galeed_ui::card::form(ui, |ui, fm| {
                fm.row_with(ui, None, t(Key::ReadNetName), "", galeed_ui::card::Value::None, |ui| {
                    galeed_ui::own::trail::field(ui, &mut v.name, "", galeed_ui::fields::Look::default());
                });
                fm.row_with(ui, None, t(Key::RosterBenchProtocols), "", galeed_ui::card::Value::None, |ui| {
                    galeed_ui::own::trail::field(ui, &mut v.protocols, "", galeed_ui::fields::Look { mono: true, ..Default::default() });
                });
            });
            ui.add_space(galeed_ui::tokens::S3);
        }
        if let Some(i) = drop {
            draft.verifiers.remove(i);
            save_draft(s, draft);
        }
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::RosterBenchAllProtocols), "", galeed_ui::card::Value::None, |ui| {
                galeed_ui::own::trail::field(ui, &mut draft.protocols, "", galeed_ui::fields::Look { mono: true, ..Default::default() });
            });
        });
        let kept = s.roster_kept.as_ref();
        let dirty = kept.is_none_or(|k| k.verifiers != draft.verifiers || k.protocols != draft.protocols);
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::ReadNetSave), dirty).clicked()) {
            save_draft(s, draft);
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut to_publish = false;
    galeed_ui::card::form(ui, |ui, fm| {
        to_publish = fm.go(ui, t(Key::StudioToPublish), "", true, "").clicked();
    });
    if to_publish {
        s.roster.section = SECTION_PUBLISH;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    super::tenure::watch_card(ui, s, guild, draft);
}

pub(crate) fn guild_card(ui: &mut egui::Ui, s: &mut Shell) {
    if s.roster.card.is_none() && !s.reading_now(crate::desk_task::Read::GuildCard) {
        s.read_guild_card();
    }
    let got = s.roster.card.clone();
    let when = super::rail::card_moment(s, &got);
    let asked = s.guild_chain().unwrap_or_default();
    let mut edit = false;
    crate::window::desk::common::section(ui, t(Key::GuildCardTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| super::rail::card_rows(ui, fm, &got, &when, &asked, &super::rail::CardWords::GUILD));
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::form(ui, |ui, fm| {
        edit = fm.go(ui, t(Key::GuildCardEdit), "", true, "").clicked();
    });
    if edit {
        s.push(crate::desk_nav::Frame::CardEdit);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    card_at(ui, s);
}

fn card_at(ui: &mut egui::Ui, s: &mut Shell) {
    let mut read = false;
    let found = s.roster.card_found.clone();
    crate::window::desk::common::section(ui, t(Key::GuildCardAtTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::GuildCardAtAddress), "", galeed_ui::card::Value::None, |ui| {
                galeed_ui::own::trail::field(ui, &mut s.roster.card_at, "0x… / galeed:guild:…", galeed_ui::fields::Look { mono: true, ..Default::default() });
            });
            if let Some((asked, got)) = &found {
                let got = Some(got.clone());
                let when = super::rail::card_moment(s, &got);
                super::rail::card_rows(ui, fm, &got, &when, asked, &super::rail::CardWords::GUILD);
            }
        });
        let typed = !s.roster.card_at.trim().is_empty();
        read = crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::NameCardRead), galeed_ui::button::Role::Secondary, typed && !s.reading_now(crate::desk_task::Read::CardLookup)).clicked());
    });
    if read {
        let typed = s.roster.card_at.clone();
        s.read_card_at(&typed);
    }
}

fn card_edit(ui: &mut egui::Ui, s: &mut Shell) {
    if s.roster.card_draft.is_none() {
        let Some(guild) = s.account() else { return };
        match crate::roster::card_kept(&s.data, &guild) {
            Ok(Some(c)) => {
                s.roster.card_saved = Some(c.clone());
                s.roster.card_draft = Some(c);
            }
            Ok(None) => match s.roster.card.clone() {
                Some(Ok(r)) => s.roster.card_draft = Some(crate::roster::card_cells(&r).unwrap_or_default()),
                Some(Err(why)) => {
                    galeed_ui::card::hero(ui, t(Key::GuildCardEdit), t(Key::GuildCardAlone), false, &[]);
                    super::fault(ui, &super::said(&why), "", &why);
                    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::NameCardRead), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked()) {
                        s.read_guild_card();
                    }
                    return;
                }
                None => {
                    if !s.reading_now(crate::desk_task::Read::GuildCard) {
                        s.read_guild_card();
                    }
                    galeed_ui::card::hero(ui, t(Key::GuildCardEdit), t(Key::GuildCardAlone), false, &[]);
                    galeed_ui::paint::text(ui, t(Key::Resolving), galeed_ui::tokens::Type::Note, c(C::Ink2));
                    return;
                }
            },
            Err(why) => {
                s.fail(crate::actions::Refusal::named(why));
                return;
            }
        }
    }
    let Some(mut card) = s.roster.card_draft.clone() else { return };
    galeed_ui::card::hero(ui, t(Key::GuildCardEdit), t(Key::GuildCardAlone), false, &[]);
    galeed_ui::card::form(ui, |ui, fm| {
        fm.row_with(ui, None, t(Key::ReadNetName), "", galeed_ui::card::Value::None, |ui| {
            galeed_ui::own::trail::field(ui, &mut card.name, "", galeed_ui::fields::Look::default());
        });
        fm.row_with(ui, None, t(Key::StudioCardHome), "", galeed_ui::card::Value::None, |ui| {
            galeed_ui::own::trail::field(ui, &mut card.home, "", galeed_ui::fields::Look { mono: true, ..Default::default() });
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::StudioCardNote), "", |ui| {
        super::studio::note_editor(ui, "guild.card.note", &mut card.note_md, 200.0, Key::StudioTextChars, None);
    });
    super::roster::receipt(ui, s, crate::work::SignedKind::CardPublish);
    let mut publish = false;
    crate::window::desk::common::keys_row(ui, |ui| {
        publish = crate::window::desk::keys::write_key(ui, t(Key::GuildCardPublish), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked();
    });
    if s.roster.card_draft.as_ref() != Some(&card) {
        s.roster.card_draft = Some(card);
    }
    if publish {
        s.roster.card_confirming = true;
    }
}

pub(crate) fn card_page(ui: &mut egui::Ui, s: &mut Shell) {
    card_edit(ui, s);
    if let Some(card) = s.roster.card_draft.clone() {
        let dirty = s.roster.card_saved.as_ref() != Some(&card);
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::ReadNetSave), dirty).clicked()) {
            save_card(s);
        }
    }
    confirm_card(ui.ctx(), s);
    super::company::time_dialog(ui.ctx(), s);
}

fn save_card(s: &mut Shell) {
    let (Some(guild), Some(card)) = (s.account(), s.roster.card_draft.clone()) else { return };
    match crate::desk_action::save_guild_card(s, guild.clone(), card.clone()) {
        Ok(_) => {
            s.roster.card_saved = Some(card);
            s.toast.say(t(Key::SettingSaved));
        }
        Err(why) => s.fail(crate::actions::Refusal::named(why)),
    }
}

fn confirm_card(ctx: &egui::Context, s: &mut Shell) {
    if !s.roster.card_confirming {
        return;
    }
    let Some(card) = s.roster.card_draft.clone() else {
        s.roster.card_confirming = false;
        return;
    };
    let cell = |v: &str| if v.trim().is_empty() { "—".to_string() } else { v.to_string() };
    let body = super::company::confirm_lines(s, false);
    let rows = vec![(t(Key::ReadNetName).to_string(), cell(&card.name)), (t(Key::StudioCardHome).to_string(), cell(&card.home))];
    let raw = vec![(t(Key::RosterPublishFrom).to_string(), s.guild_chain().unwrap_or_default())];
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "card-publish",
        title: t(Key::GuildCardPublish),
        body: &body,
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        cancel: t(Key::CfBack),
        go: super::company::go_word(s, Key::GuildCardPublish),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.roster.card_confirming = false;
            save_card(s);
            let (wire, at) = (s.line_first(), now());
            let card = Box::new(card);
            super::company::job(ctx, s, move |ask| crate::work::Signing::CardPublish { wire: wire.clone(), card: card.clone(), now: at, ask });
            crate::desk_trace::mark(galeed::marks::Feature::G2);
        }
        Some(false) => s.roster.card_confirming = false,
        None => {}
    }
}

fn add_sheet(ctx: &egui::Context, s: &mut Shell, draft: &mut roster::Draft) {
    if !s.roster.adding_open {
        return;
    }
    let mut hit = None;
    crate::window::desk::sheets::sheet_area(ctx, "roster.add", 520.0, |ui| {
        galeed_ui::sheet::title(ui, t(Key::RosterAdd), "");
        let said = s.roster.adding_said.clone();
        crate::window::desk::common::field_said(ui, t(Key::Address), None, said.as_deref().map(|w| (w, true)), |ui| {
            if galeed_ui::input::mono(ui, &mut s.roster.adding, "0x…").changed() {
                s.roster.adding_said = None;
            }
        });
        hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::ReadNetAdd), !s.roster.adding.trim().is_empty())]);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "roster.add") {
        hit = Some(0);
    }
    match hit {
        Some(1) => {
            if s.roster.add_from_sheet(draft) {
                save_draft(s, draft);
                s.toast.say(t(Key::RosterAdded));
                crate::desk_trace::mark(galeed::marks::Feature::G1);
            }
        }
        Some(_) => {
            s.roster.adding.clear();
            s.roster.adding_said = None;
            s.roster.adding_open = false;
        }
        None => {}
    }
}

fn member_detail(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &roster::Draft, i: usize) {
    let j = draft.judges[i].clone();
    let addr = roster::written_address(&j.addr);
    super::panel::histories_now(ui, s, guild, &draft.judges);
    let label = roster::labels(&s.data, guild).ok().and_then(|l| l.into_iter().find(|(a, _)| *a == addr).map(|(_, l)| l)).unwrap_or_default();
    let (mark, word) = standing_words(roster::standing(&s.data, guild, s.wire.chain_id, &j.addr, crate::panel::judged_over(&s.panel, s.wire.chain_id, &draft.judges)));
    let title = if label.is_empty() { crate::window::desk::rail::short(&addr) } else { label.clone() };
    let busy = s.worker.busy();
    let mut read = false;
    galeed_ui::card::hero(ui, &title, t(Key::IdSeatAuthor), false, &[galeed_ui::card::HeroPill { words: t(word).to_string(), tone: if mark == Mark::Ok { Tone::Ok } else { Tone::Warn }, live: false }]);
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::RosterReadLedger), galeed_ui::button::Role::Secondary, !busy).clicked()) {
        read = true;
    }
    if read {
        read_members(s, guild, std::slice::from_ref(&j));
    }
    let acct = s.account().unwrap_or_default();
    let figures = s.figures.of(&acct).map(|f| crate::gstats::tally(f.iter().filter(|x| x.member.eq_ignore_ascii_case(&addr))));
    let cases: Vec<crate::gcases::Row> = crate::gcases::rows(&s.quality.profiles).into_iter().filter(|r| r.member == addr).collect();
    let read_any = s.quality.profiles.iter().any(|p| p.listed.eq_ignore_ascii_case(&addr));
    let figures_line = figures.as_ref().map_or_else(|| t(Key::SetNotRead).to_string(), |tl| fill1(Key::MemberRuledN, &tl.ruled.to_string()));
    let cases_line = if read_any { fill2(Key::MemberCasesN, &cases.len().to_string(), &cases.iter().filter(|r| crate::gcases::tab_of(&r.seat.state_name) == crate::gcases::Tab::Disputed).count().to_string()) } else { t(Key::SetNotRead).to_string() };
    let seen = s.tenure.seen.iter().find(|x| x.listed.eq_ignore_ascii_case(&addr)).cloned();
    let (mut to_label, mut to_figures, mut to_cases, mut update) = (false, false, false, false);
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            to_label = fm.go(ui, t(Key::RosterColLabel), if label.is_empty() { "—" } else { &label }, true, "").clicked();
            fm.row(ui, t(Key::RosterColSince), "", galeed_ui::card::Value::Mono(if j.since.trim().is_empty() { "—" } else { &j.since }));
            let _ = fm.info(ui, t(Key::RosterColGuildVersion), galeed_ui::card::Show::Mark(mark, t(word)));
            to_figures = fm.go(ui, t(Key::QualityNumbers), &figures_line, true, "").clicked();
            to_cases = fm.go(ui, t(Key::ColCase), &cases_line, true, "").clicked();
            if let Some(seen) = &seen {
                if let Some(fin) = Some(&seen.final_addr).filter(|f| !f.eq_ignore_ascii_case(&addr)) {
                    let moved = s.roster_kept.as_ref().is_some_and(|k| k.judges.iter().any(|x| roster::written_address(&x.addr) == roster::written_address(fin)));
                    let sub = if moved { t(Key::MemberMovedSaved).to_string() } else { fill1(Key::MemberStillOld, &crate::window::desk::rail::short(&addr)) };
                    fm.row_with(ui, Some(Mark::Warn), &fill1(Key::SeenMoved, &crate::window::desk::rail::short(fin)), &sub, galeed_ui::card::Value::None, |ui| {
                        update = crate::window::desk::keys::key(ui, t(Key::TenureKeep), galeed_ui::button::Role::Secondary, !moved).clicked();
                    });
                }
            }
        });
        if let Some(seen) = &seen {
            crate::window::desk::rail::status_lines(ui, seen);
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let versions = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&addr)).and_then(|p| p.case.ledger.as_ref().map(|(b, _)| crate::gcases::versions_of_ledger(b))).unwrap_or_default();
    let latest = versions.iter().rev().find(|v| v.track == galeed_cli::names::TRACK_PERSONAL).cloned();
    let mut to_covenant = false;
    galeed_ui::card::form(ui, |ui, fm| match &latest {
        Some(v) => to_covenant = fm.go(ui, t(Key::GuildTabTerms), &fill1(Key::GuildVersion, &(v.version as usize).to_string()), true, "").clicked(),
        None => {
            let _ = fm.info(ui, t(Key::GuildTabTerms), galeed_ui::card::Show::Empty(t(if read_any { Key::StudioBoundNone } else { Key::SetNotRead })));
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::rail::name_card(ui, s, &addr);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::common::details_card(ui, "roster.member.more", &[(t(Key::Address), galeed_ui::kv::Val::mono(addr.clone()))]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut remove = false;
    let waiting = removal_waiting(s, &addr);
    galeed_ui::card::form(ui, |ui, fm| remove = fm.danger(ui, t(if waiting { Key::PeekReading } else { Key::RosterRemove })).clicked() && !waiting);
    if remove {
        s.roster.removing = Some(i);
    }
    if to_label {
        s.roster.labeling = Some((i, label.clone()));
    }
    label_sheet(ui.ctx(), s, guild, &addr, &title);
    if to_figures {
        s.go(crate::state::Page::Stats);
        s.push(crate::desk_nav::Frame::Figures(addr.clone()));
        return;
    }
    if to_cases {
        s.gcases.member = Some(addr.clone());
        s.go(crate::state::Page::Cases);
        return;
    }
    if to_covenant {
        if let Some(v) = latest {
            s.push(crate::desk_nav::Frame::MemberCovenant(format!("{addr}~{}", v.entry_id)));
        }
        return;
    }
    if update {
        if let (Some(seen), Some(mut d)) = (seen, s.roster.draft.clone()) {
            let fin = seen.final_addr.clone();
            let mark = s.tenure.logs.as_ref().map(|l| crate::tenure::mark_of(l, &addr)).unwrap_or_default();
            match crate::desk_action::keep_listed(s, guild.to_string(), d.clone(), addr.clone(), fin.clone(), mark) {
                Ok((nd, true)) => {
                    d = nd;
                    s.roster_kept = Some(d.clone());
                    s.roster.draft = Some(d.clone());
                    s.toast.say(t(Key::TenureUpdated));
                    s.drop_top(crate::state::Page::Guild);
                    s.push(crate::desk_nav::Frame::RosterMember(roster::written_address(&fin)));
                    super::tenure::read_watch(s, guild, &d, false);
                }
                Ok((_, false)) => s.fail(crate::actions::Refusal::named(crate::tenure::NOT_LISTED.to_string())),
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}

fn label_sheet(ctx: &egui::Context, s: &mut Shell, guild: &str, addr: &str, title: &str) {
    let Some((i, mut text)) = s.roster.labeling.clone() else { return };
    let mut hit = None;
    crate::window::desk::sheets::sheet_area(ctx, "roster.label", 480.0, |ui| {
        galeed_ui::sheet::title(ui, t(Key::RosterColLabel), title);
        crate::window::desk::common::field(ui, t(Key::RosterColLabel), None, |ui| {
            galeed_ui::input::line(ui, &mut text, "");
        });
        hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::ReadNetSave), true)]);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "roster.label") {
        hit = Some(0);
    }
    match hit {
        Some(1) => {
            match crate::desk_action::label_member(s, guild.to_string(), addr.to_string(), text.clone()) {
                Ok(()) => s.toast.say(t(Key::SettingSaved)),
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
            s.roster.labeling = None;
        }
        Some(_) => s.roster.labeling = None,
        None => s.roster.labeling = Some((i, text)),
    }
}

fn standing_words(st: roster::Standing) -> (Mark, Key) {
    match st {
        roster::Standing::Confirmed => (Mark::Ok, Key::U3Anchored),
        roster::Standing::Pending => (Mark::Warn, Key::RosterPending),
        roster::Standing::Unread => (Mark::Todo, Key::RosterLedgerUnread),
    }
}

fn roster_remove_now(s: &mut Shell, g: &str, listed: &str) {
    if let Some(d) = s.roster.draft.clone() {
        match crate::desk_action::remove_listed(s, g.to_string(), d, listed.to_string()) {
            Ok((d, _)) => {
                draft_moved(s, g, &d);
                s.roster_kept = Some(d.clone());
                s.roster.draft = Some(d);
            }
            Err(e) => {
                s.fail(crate::actions::Refusal::named(e));
                return;
            }
        }
    }
    if matches!(s.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::RosterMember(_))) {
        s.back();
    }
    s.toast.say(t(Key::RosterRemoved));
    crate::desk_trace::mark(galeed::marks::Feature::G1);
}

pub fn removal_waits(s: &mut Shell, due: roster::RemoveDue) -> bool {
    let (roster::RemoveDue::Roster { guild, listed } | roster::RemoveDue::Watch { guild, listed }) = &due;
    if s.roster.logs.is_some() || !crate::complaints::removal_stands(&s.data, guild, listed, &crate::complaints::keys_here(s, listed)) {
        return false;
    }
    let reading = s.roster.remove_due.is_some();
    s.roster.remove_due = Some(due);
    if !reading {
        s.read_roster_history(true);
    }
    true
}

pub fn removal_waiting(s: &Shell, listed: &str) -> bool {
    match &s.roster.remove_due {
        Some(roster::RemoveDue::Roster { listed: l, .. } | roster::RemoveDue::Watch { listed: l, .. }) => roster::written_address(l) == roster::written_address(listed),
        None => false,
    }
}

pub fn removal_landed(s: &mut Shell) {
    match s.roster.remove_due.take() {
        Some(roster::RemoveDue::Roster { guild, listed }) => roster_remove_now(s, &guild, &listed),
        Some(roster::RemoveDue::Watch { guild, listed }) => {
            if let Some(mut d) = s.roster.draft.clone() {
                super::tenure::watch_remove_now(s, &guild, &mut d, listed);
                s.roster.draft = Some(d);
            }
        }
        None => {}
    }
}

fn confirm_remove(ctx: &egui::Context, s: &mut Shell) {
    let Some(i) = s.roster.removing else { return };
    let Some(j) = s.roster.draft.as_ref().and_then(|d| d.judges.get(i)).cloned() else {
        s.roster.removing = None;
        return;
    };
    let body: Vec<String> = Vec::new();
    let rows = vec![(t(Key::IdSeatAuthor).to_string(), crate::window::desk::rail::short(&j.addr))];
    let raw = vec![(t(Key::IdSeatAuthor).to_string(), roster::written_address(&j.addr))];
    let words = crate::window::desk::sheets::Confirm {
        id: "roster-remove",
        title: t(Key::RosterRemoveTitle),
        body: &body,
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: None,
        cancel: t(Key::CfBack),
        go: t(Key::RosterRemove),
        enabled: true,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.roster.removing = None;
            let Some(g) = s.account() else { return };
            if removal_waits(s, roster::RemoveDue::Roster { guild: g.clone(), listed: j.addr.clone() }) {
                return;
            }
            roster_remove_now(s, &g, &j.addr);
        }
        Some(false) => s.roster.removing = None,
        None => {}
    }
}

pub fn build_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    if s.roster.built.is_none() {
        let built = roster::build(draft, guild, s.wire.chain_id, now());
        s.roster.built = Some(built.clone());
        estimate_now(s, guild, &built, false);
    }
    let Some(b) = s.roster.built.clone() else { return };
    let fee = match s.roster.estimate {
        Some(Ok((_, total, _))) => crate::window::own::gas_said(Some(s.wire.chain_id), &crate::window::common::eth_cap(total)),
        _ => fee_unsaid(s),
    };
    let mut raw = vec![(t(Key::RosterKeccak).to_string(), b.hash.clone())];
    if let Some(Ok((gas, _, fallback))) = s.roster.estimate {
        raw.push((t(Key::RosterGasUnits).to_string(), gas.to_string()));
        if fallback {
            raw.push((t(Key::U3GasEstimate).to_string(), t(Key::RosterFeeFallback).to_string()));
        }
    }
    if let Some(tok) = b.face.get(galeed_cli::names::K_TOKEN).and_then(galeed::json::Value::as_str) {
        raw.push((t(Key::RosterToken).to_string(), tok.to_string()));
    }
    crate::window::desk::common::section(ui, t(Key::RosterBuild), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let failed = roster::failed_checks(&b);
            if let Some(galeed::json::Value::Obj(checks)) = b.face.get(galeed_cli::names::K_CHECKS) {
                for (k, _) in checks {
                    let bad = failed.contains(k);
                    fm.row_with(ui, Some(crate::window::desk::common::mark_of(if bad { Lamp::Bad } else { Lamp::Ok })), &super::said_in(Key::of_roster_check(k), k), "", galeed_ui::card::Value::None, |_| {});
                }
            }
            fm.row(ui, t(Key::StudioQuoteBytes), "", galeed_ui::card::Value::Mono(&b.bytes.to_string()));
            fm.row(ui, t(Key::U3GasEstimate), "", galeed_ui::card::Value::Text(&fee));
            let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
            crate::window::common::details_row(ui, fm, "roster.build.details", &rows);
        });
    });
}

pub fn run_build(s: &mut Shell, guild: &str, draft: &roster::Draft) {
    let built = roster::build(draft, guild, s.wire.chain_id, now());
    s.roster.built = Some(built.clone());
    estimate_now(s, guild, &built, true);
}

fn estimate_now(s: &mut Shell, guild: &str, built: &roster::Built, pressed: bool) {
    let (wire, guild, doc) = (s.line_first(), guild.to_string(), built.clone());
    s.roster.estimate = None;
    let ctx = s.reader.ctx.clone();
    crate::desk_action::read(s, crate::work::of(&ctx), pressed, READ_ESTIMATE, move || {
        let got = roster::estimate(&wire, &guild, &doc);
        Box::new(move |s: &mut Shell| {
            if s.roster.built.as_ref().is_some_and(|b| b.hash == doc.hash) && s.line_first() == wire {
                s.roster.estimate = Some(got);
            }
        })
    });
}

pub fn open_confirm(s: &mut Shell, guild: &str) {
    s.roster.confirming = true;
    if let Some(built) = s.roster.built.clone() {
        estimate_now(s, guild, &built, false);
    }
}

pub const READ_ESTIMATE: crate::desk_task::Read = crate::desk_task::Read::RosterEstimate;

pub fn fee_unsaid(s: &Shell) -> String {
    fee_not_figured(s.roster.estimate.and_then(Result::err), s.reading_now(READ_ESTIMATE))
}

pub fn fee_not_figured(refused: Option<&str>, reading: bool) -> String {
    match refused {
        Some(why) if why != crate::publish::CHAIN_UNREAD => super::refusal_parts(&crate::actions::Refusal::named(why.to_string())).0,
        _ if reading => t(Key::U3Estimating).to_string(),
        _ => t(Key::RosterGasUnread).to_string(),
    }
}

fn publish(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    let (mut look, mut confirming) = (false, false);
    let open = roster::publish_open(s.roster.built.as_ref(), s.roster.shown.as_ref(), s.roster.draft.as_ref());
    let same = match (&s.roster.built, &s.roster.logs) {
        (Some(b), Some(logs)) => roster::same_as_current(b, logs, guild),
        _ => false,
    };
    crate::window::desk::common::section(ui, t(Key::StudioVersionsChange), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            match &s.roster.shown {
                None => fm.note(ui, t(Key::RosterDiffUnseen)),
                Some(shown) => {
                    let n = |k: &str| match shown.diff.get(k) {
                        Some(galeed::json::Value::Arr(a)) => a.len(),
                        _ => 0,
                    };
                    let after = s.roster.built.as_ref().and_then(|b| b.doc.get(galeed_roster::key::JUDGES)).map_or(0, |j| if let galeed::json::Value::Arr(a) = j { a.len() } else { 0 });
                    fm.row(ui, t(Key::RosterDiffAdded), "", galeed_ui::card::Value::Mono(&n(galeed_cli::names::K_ADDED).to_string()));
                    fm.row(ui, t(Key::RosterDiffRemoved), "", galeed_ui::card::Value::Mono(&n(galeed_cli::names::K_REMOVED).to_string()));
                    let removed: Vec<String> = match shown.diff.get(galeed_cli::names::K_REMOVED) {
                        Some(galeed::json::Value::Arr(a)) => a.iter().filter_map(galeed::json::Value::as_str).map(str::to_string).collect(),
                        _ => Vec::new(),
                    };
                    let labels = roster::labels(&s.data, guild).unwrap_or_default();
                    let doc = s.roster.built.as_ref().map(|b| b.doc.clone());
                    for (name, why) in removed_rows(&labels, &removed, doc.as_ref()) {
                        fm.row(ui, &with_detail(t(Key::RosterDiffRemoved), &name), &why, galeed_ui::card::Value::None);
                    }
                    fm.row(ui, t(Key::RosterDiffChangedDot), "", galeed_ui::card::Value::Mono(&n(galeed_cli::names::K_CHANGED).to_string()));
                    fm.row(ui, t(Key::RosterDiffCount), "", galeed_ui::card::Value::Mono(&after.to_string()));
                }
            }
            let mut raw: Vec<(&str, galeed_ui::kv::Val)> = Vec::new();
            if let Some(shown) = &s.roster.shown {
                for (k, key) in [(galeed_cli::names::K_ADDED, Key::RosterDiffAdded), (galeed_cli::names::K_REMOVED, Key::RosterDiffRemoved), (galeed_cli::names::K_CHANGED, Key::RosterDiffChangedDot)] {
                    if let Some(galeed::json::Value::Arr(a)) = shown.diff.get(k) {
                        if !a.is_empty() {
                            let names: Vec<String> = a.iter().filter_map(galeed::json::Value::as_str).map(|x| if k == galeed_cli::names::K_CHANGED { changed_word(x) } else { x.to_string() }).collect();
                            raw.push((t(key), galeed_ui::kv::Val::mono(names.join("\n"))));
                        }
                    }
                }
            }
            let sent = receipt_raw(s, crate::work::SignedKind::RosterPublish);
            for (k, v) in &sent {
                raw.push((k.as_str(), galeed_ui::kv::Val::mono(v.clone())));
            }
            if !raw.is_empty() {
                crate::window::common::details_row(ui, fm, "roster.diff.details", &raw);
            }
        });
        receipt(ui, s, crate::work::SignedKind::RosterPublish);
    });
    if !open || same {
        ui.add_space(galeed_ui::tokens::S1);
        galeed_ui::paint::text(ui, &t(if same { Key::RosterSameAsCurrent } else { Key::RosterPublishHeld }), galeed_ui::tokens::Type::Small, c(C::Ink3));
    }
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::RosterDiffGo), galeed_ui::button::Role::Secondary, true).clicked() {
            look = true;
        }
        if crate::window::desk::keys::write_key(ui, t(Key::RosterPublish), galeed_ui::button::Role::Guide, open && !same && !s.worker.busy()).clicked() {
            confirming = true;
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    build_card(ui, s, guild, draft);
    if confirming {
        open_confirm(s, guild);
    }
    if look {
        look_at_diff(s, guild, draft);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    super::company::proposals_card(ui, s, &[galeed_cli::v4::company::TAG_ROSTER]);
}

pub fn look_at_diff(s: &mut Shell, guild: &str, draft: &roster::Draft) {
    run_build(s, guild, draft);
    s.roster.diff_due = Some(guild.to_string());
    s.read_roster_history(true);
}

fn removed_rows(labels: &[(String, String)], removed: &[String], doc: Option<&galeed::json::Value>) -> Vec<(String, String)> {
    let why = doc.map(crate::complaints::removals_of).unwrap_or_default();
    removed
        .iter()
        .map(|a| {
            let name = labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(a)).map_or_else(|| super::rail::short(a), |(_, l)| l.clone());
            match why.iter().find(|(x, _, _)| x.eq_ignore_ascii_case(a)) {
                Some((_, id, reason)) => (name, fill2(Key::RosterRemovedWhy, &super::rail::short(id), reason)),
                None => (name, String::new()),
            }
        })
        .collect()
}

fn confirm_publish(ctx: &egui::Context, s: &mut Shell, guild: &str) {
    if !s.roster.confirming {
        return;
    }
    let Some(built) = s.roster.built.clone() else {
        s.roster.confirming = false;
        return;
    };
    let shown = s.roster.shown.clone();
    if !roster::publish_open(Some(&built), shown.as_ref(), s.roster.draft.as_ref()) {
        s.roster.confirming = false;
        return;
    }
    let fee = match s.roster.estimate {
        Some(Ok((_, total, _))) => with_detail(t(Key::StampGas), crate::window::own::gas_said(Some(s.wire.chain_id), &crate::window::common::eth_cap(total))),
        _ => with_detail(t(Key::StampGas), &fee_unsaid(s)),
    };
    let mut body = vec![fee];
    if matches!(s.roster.estimate, Some(Ok((_, _, true)))) {
        body.push(t(Key::RosterFeeFallback).to_string());
    }
    if !roster::diff_seen(Some(&built), shown.as_ref()) {
        body.push(t(Key::RosterDiffNotSeen).to_string());
    }
    body.extend(super::company::confirm_lines(s, false));
    let raw = vec![(t(Key::RosterPublishFrom).to_string(), guild.to_string()), (t(Key::RosterKeccak).to_string(), built.hash.clone())];
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "roster-publish",
        title: t(Key::StudioPublishGo),
        body: &body,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: Some((t(Key::RosterPublishNote), false)),
        cancel: t(Key::CfBack),
        go: super::company::go_word(s, Key::StudioPublishGo),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.roster.confirming = false;
            let (wire, at) = (s.line_first(), now());
            let (doc, receipt) = (built.doc.clone(), shown.as_ref().map_or(galeed::json::Value::Null, |x| x.receipt.clone()));
            super::company::job(ctx, s, move |ask| crate::work::Signing::RosterPublish { wire: wire.clone(), doc: doc.clone(), receipt: receipt.clone(), now: at, ask });
            crate::desk_trace::mark(galeed::marks::Feature::G2);
        }
        Some(false) => s.roster.confirming = false,
        None => {}
    }
}

fn history(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    if let Some(why) = &s.roster.read_says {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why);
    }
    super::company::past_line(ui, s);
    let rows = s.roster.logs.as_ref().map(|l| roster::history(l, guild)).unwrap_or_default();
    let blocks = s.roster.logs.as_ref().map(|l| roster::version_blocks(l, guild)).unwrap_or_default();
    let zone = s.zone();
    let at: Vec<super::OnChain> = (0..rows.len()).map(|i| super::block_at(s, s.wire.chain_id, blocks.get(i).copied().flatten())).collect();
    let reading = s.reading_now(crate::state::READ_ROSTER);
    let (mut picked, mut refresh) = (None, false);
    crate::window::desk::common::section(ui, &fill1(Key::RosterHistoryVersions, &(rows.len()).to_string()), "", |ui| {
        let (from, to) = super::search_row(ui, zone, "roster.history.search", &mut s.roster.history_q, t(Key::RosterHistorySearch));
        ui.add_space(galeed_ui::tokens::S2);
        let mut kept: Vec<usize> = Vec::new();
        for (i, (_, roster)) in rows.iter().enumerate().rev() {
            let name = fill1(Key::GuildVersion, &(i + 1).to_string());
            let judges: Vec<&str> = roster.as_ref().map(|r| r.judges.iter().map(String::as_str).collect()).unwrap_or_default();
            let hay: Vec<&str> = std::iter::once(name.as_str()).chain(judges).collect();
            if !crate::sift::keep(zone, &hay, at[i].secs(), &s.roster.history_q, &from, &to) {
                continue;
            }
            kept.push(i);
        }
        let row_of = |k: usize| {
            let i = kept[k];
            let face = &rows[i].0;
            let name = fill1(Key::GuildVersion, &(i + 1).to_string());
            let first = if i + 1 == rows.len() { Cell::Two(name, t(Key::StudioBoundCurrent).to_string()) } else { Cell::Text(name) };
            vec![first, Cell::Mono(super::chain_at(zone, at[i])), Cell::Mono(issued_of(s, face)), Cell::Mono(face_cell(face, galeed_cli::names::K_JUDGES))]
        };
        let generation = crate::window::desk::common::gen_of(s, (guild, &s.roster.history_q, &from, &to, kept.len()));
        let cols = [Col::new(t(Key::Version)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::RosterColIssued)), Col::new(t(Key::RosterColJudges))];
        let empty = t(if reading { Key::PeekReading } else if s.roster.logs.is_none() { Key::SetNotRead } else { Key::RosterHistoryNone });
        let state = if reading { crate::window::desk::keys::Long::Busy(None) } else if s.roster.read_says.is_some() { crate::window::desk::keys::Long::Failed } else if s.roster.logs.is_some() { crate::window::desk::keys::Long::Done } else { crate::window::desk::keys::Long::Idle };
        let phase = crate::window::desk::keys::long_phase(ui.ctx(), egui::Id::new("roster.history.refresh"), state);
        let (row, key) = crate::window::desk::common::past_table_with(ui, "roster.history", &cols, generation, kept.len(), row_of, true, empty, &[(t(Key::GuildRefresh), phase)]);
        picked = row.and_then(|k| kept.get(k).copied());
        refresh = key == Some(0) && !reading;
    });
    if refresh {
        s.read_roster_history(true);
    }
    if let Some(i) = picked {
        s.push(crate::desk_nav::Frame::RosterVersion(i.to_string()));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    book_table(ui, s);
}

fn face_cell(face: &galeed::json::Value, k: &str) -> String {
    match face.get(k) {
        Some(galeed::json::Value::Int(x)) => x.to_string(),
        Some(galeed::json::Value::Str(x)) => x.clone(),
        _ => "—".to_string(),
    }
}

fn issued_of(s: &Shell, face: &galeed::json::Value) -> String {
    if face.get(galeed_cli::names::K_TOKEN).is_some() {
        return "—".to_string();
    }
    face.get(galeed_roster::key::ISSUED).and_then(|x| issued_words(s, x)).unwrap_or_else(|| "—".to_string())
}

fn issued_words(s: &Shell, x: &galeed::json::Value) -> Option<String> {
    match x {
        galeed::json::Value::Int(n) => Some(s.time_text(*n)),
        galeed::json::Value::Str(x) => Some(x.parse().map_or_else(|_| x.clone(), |n| s.time_text(n))),
        _ => None,
    }
}

fn version_page(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft, i: usize) {
    let rows = s.roster.logs.as_ref().map(|l| roster::history(l, guild)).unwrap_or_default();
    let Some((face, version)) = rows.get(i).cloned() else { return super::gone(ui) };
    let current = i + 1 == rows.len();
    let blocks = s.roster.logs.as_ref().map(|l| roster::version_blocks(l, guild)).unwrap_or_default();
    let on = super::block_at(s, s.wire.chain_id, blocks.get(i).copied().flatten());
    let pills = if current { vec![galeed_ui::card::HeroPill { words: t(Key::StudioBoundCurrent).to_string(), tone: Tone::Ok, live: false }] } else { Vec::new() };
    galeed_ui::card::hero(ui, &fill1(Key::GuildVersion, &(i + 1).to_string()), &fill1(Key::GuildJudges, &face_cell(&face, galeed_cli::names::K_JUDGES)), false, &pills);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let raw = [(t(Key::RosterSentTx).to_string(), face_cell(&face, galeed_cli::names::K_TX_HASH)), (t(Key::VerdictBlock).to_string(), face_cell(&face, galeed_cli::names::L_BLOCK_NUMBER))];
    let zone = s.zone();
    let issued = issued_of(s, &face);
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row(ui, t(Key::ColOnChain), "", galeed_ui::card::Value::Text(&super::chain_at(zone, on)));
            fm.row(ui, t(Key::RosterColIssued), "", galeed_ui::card::Value::Text(&issued));
            fm.row(ui, t(Key::RosterColJudges), "", galeed_ui::card::Value::Text(&face_cell(&face, galeed_cli::names::K_JUDGES)));
            let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
            crate::window::common::details_row(ui, fm, "roster.version.details", &rows);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let labels = roster::labels(&s.data, guild).unwrap_or_default();
    let named = |a: &str| labels.iter().find(|(x, _)| x.eq_ignore_ascii_case(a)).map(|(_, l)| l.clone()).filter(|l| !l.trim().is_empty());
    let members: &[String] = version.as_ref().map_or(&[], |r| r.judges.as_slice());
    let generation = crate::window::desk::common::gen_of(s, (guild, i, members.len()));
    crate::window::desk::common::section(ui, t(Key::GhomeColMember), "", |ui| crate::window::desk::common::rows(ui, "roster.version.members", &[Col::new(t(Key::GhomeColMember))], false, false, t(Key::RosterJudgesNone), generation, members.len(), |k| vec![Cell::Two(named(&members[k]).unwrap_or_else(|| super::rail::short(&members[k])), super::rail::short(&members[k]))]));
    if i > 0 {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let d = roster::diff_two(&rows, i - 1, i);
        crate::window::desk::common::section(ui, t(Key::RosterVersionDiff), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                for k in [galeed_cli::names::K_ADDED, galeed_cli::names::K_CHANGED, galeed_cli::names::K_REMOVED] {
                    let label = super::said_in(Key::of_roster_diff(k), k);
                    let mut x = d.get(k).cloned().unwrap_or(galeed::json::Value::Null);
                    if let (true, galeed::json::Value::Arr(a)) = (k == galeed_cli::names::K_CHANGED, &x) {
                        x = galeed::json::Value::Arr(a.iter().map(|m| galeed::json::Value::Str(m.as_str().map_or_else(String::new, changed_word))).collect());
                    }
                    fm.row(ui, &label, "", galeed_ui::card::Value::Text(&super::quality::brief(&x).unwrap_or_else(|| t(Key::SetNone).to_string())));
                }
                let removed: Vec<String> = match d.get(galeed_cli::names::K_REMOVED) {
                    Some(galeed::json::Value::Arr(a)) => a.iter().filter_map(galeed::json::Value::as_str).map(str::to_string).collect(),
                    _ => Vec::new(),
                };
                let carried = version.as_ref().map(|r| r.raw.clone());
                for (name, why) in removed_rows(&labels, &removed, carried.as_ref()) {
                    fm.row(ui, &with_detail(t(Key::RosterDiffRemoved), &name), &why, galeed_ui::card::Value::None);
                }
            });
        });
    }
    if !current {
        return;
    }
    if let Some(v) = s.roster.verify.clone() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::RosterVerify), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                let mut vraw: Vec<(String, String)> = Vec::new();
                for (k, x) in v.as_obj().unwrap_or_default() {
                    let label = crate::window::desk::member(crate::lang::Key::of_roster_verify(&(k)));
                    if let Some(b) = verify_value(s, &k, x) {
                        fm.row(ui, label, "", galeed_ui::card::Value::Text(&b));
                    }
                    vraw.push((label.to_string(), galeed::json::canonical_text(x)));
                }
                let rows: Vec<(&str, galeed_ui::kv::Val)> = vraw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
                crate::window::common::details_row(ui, fm, "roster.verify.details", &rows);
            });
        });
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP * 2.0);
    let open = crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::RosterAdopt), galeed_ui::button::Role::Guide, s.roster.logs.is_some() && !s.worker.busy()).clicked());
    if open {
        s.roster.adopt_asked = true;
    }
    adopt_card(ui.ctx(), s, guild, draft, version.as_ref().map_or(0, |r| r.judges.len()));
}

fn adopt_card(ctx: &egui::Context, s: &mut Shell, guild: &str, draft: &mut roster::Draft, judges: usize) {
    if !s.roster.adopt_asked {
        return;
    }
    let at = s.guild_chain().unwrap_or_else(|| guild.to_string());
    let covenant = s.roster.logs.as_ref().and_then(|l| roster::covenant_in(l, s.wire.chain_id, &at)).is_some();
    let rows = vec![
        (t(Key::GuildRoster).to_string(), fill1(Key::GuildJudges, &judges.to_string())),
        (t(Key::GuildTabTerms).to_string(), t(if covenant { Key::RosterAdoptCovenant } else { Key::SetNone }).to_string()),
    ];
    let body = [t(Key::RosterAdoptSays).to_string()];
    let c = crate::window::desk::sheets::Confirm { id: "roster.adopt", title: t(Key::RosterAdopt), rows: &rows, body: &body, cancel: t(Key::CfBack), go: t(Key::RosterAdoptGo), enabled: !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &c) {
        Some(true) => {
            s.roster.adopt_asked = false;
            let before = draft.clone();
            match s.roster.logs.as_ref().map_or(Err(ADOPT_NONE), |l| roster::adopt_into(draft, l, s.wire.chain_id, &at)) {
                Ok(()) => {
                    s.roster.draft = Some(draft.clone());
                    match s.save_draft_here() {
                        Ok(()) => s.toast.say(t(Key::RosterAdopted)),
                        Err(r) => {
                            *draft = before;
                            s.roster.draft = Some(draft.clone());
                            s.fail(r);
                        }
                    }
                }
                Err(why) => s.fail(crate::actions::Refusal::named(why.to_string())),
            }
        }
        Some(false) => s.roster.adopt_asked = false,
        None => {}
    }
}

fn book_table(ui: &mut egui::Ui, s: &Shell) {
    let cols = [Col::new(t(Key::RosterColJudges)), Col::new(t(Key::RosterColRoute)), Col::new(t(Key::ColState))];
    let book = &s.roster.book.rows;
    let row_of = |k: usize| {
        let r = &book[book.len() - 1 - k];
        let (mark, state) = if r.block.is_some() { (Mark::Ok, Key::U3Anchored) } else { (Mark::Warn, Key::RosterWaiting) };
        vec![Cell::Text(fill1(Key::GuildJudges, &(r.judges as usize).to_string())), Cell::Text(crate::window::desk::member(crate::lang::Key::of_roster_route(&r.route)).to_string()), Cell::Lamp(mark, t(state).to_string())]
    };
    let generation = crate::window::desk::common::gen_of(s, book.len());
    let raw: Vec<(String, String)> = s.roster.book.rows.iter().map(|r| (t(Key::RosterSentTx).to_string(), r.block.map_or_else(|| r.hash.clone(), |b| format!("{} · {b}", r.hash)))).collect();
    crate::window::desk::common::section(ui, t(Key::RosterBook), "", |ui| {
        let _ = crate::window::desk::common::past_table(ui, "roster.book", &cols, generation, book.len(), row_of, false, t(Key::RosterBookNone), &[]);
    });
    details(ui, "roster.book.details", &raw);
}

fn status(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    super::panel::pointer_card(ui, s, guild, draft);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut read = false;
    let on_chain = s.guild_chain().unwrap_or_else(|| guild.to_string());
    let active = s.roster.logs.as_ref().map(|l| roster::active(l, &on_chain));
    crate::window::desk::common::section(ui, t(Key::RosterStatus), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let now_says = match active {
                Some(true) => t(Key::RosterStatusOpen),
                Some(false) => t(Key::RosterStatusClosed),
                None => t(Key::SetNotRead),
            };
            fm.row(ui, t(Key::RosterStatusNow), "", galeed_ui::card::Value::Text(now_says));
            let raw: Vec<(String, String)> = receipt_raw(s, crate::work::SignedKind::RosterStatus);
            if !raw.is_empty() {
                let rows: Vec<(&str, galeed_ui::kv::Val)> = raw.iter().map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
                crate::window::common::details_row(ui, fm, "roster.status.details", &rows);
            }
        });
        receipt(ui, s, crate::work::SignedKind::RosterStatus);
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::RosterHistoryRead), galeed_ui::button::Role::Secondary, true).clicked() {
                read = true;
            }
            match active {
                Some(true) => {
                    if crate::window::desk::keys::write_key(ui, t(Key::RosterRetire), galeed_ui::button::Role::Guide, !s.worker.busy()).clicked() {
                        s.roster.switch.press(false, false);
                        crate::desk_trace::mark(galeed::marks::Feature::G4);
                    }
                }
                Some(false) => {
                    if crate::window::desk::keys::key(ui, t(Key::RosterResume), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked() {
                        s.roster.switch.press(true, false);
                        crate::desk_trace::mark(galeed::marks::Feature::G4);
                    }
                }
                None => {}
            }
        });
    });
    if read {
        s.read_roster_history(true);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    super::company::proposals_card(ui, s, &[galeed_cli::v4::company::TAG_STATUS, galeed_cli::v4::company::TAG_SUCCESSION]);
}

fn confirm_status(ctx: &egui::Context, s: &mut Shell) {
    let Some(want) = s.roster.switch.asked else { return };
    let mut body = vec![t(if want { Key::RosterResumeEffect } else { Key::RosterRetireEffect }).to_string()];
    body.extend(super::company::confirm_lines(s, false));
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "roster-status",
        title: t(if want { Key::RosterResume } else { Key::RosterRetire }),
        body: &body,
        note: None,
        cancel: t(Key::CfBack),
        go: super::company::go_word(s, if want { Key::RosterResume } else { Key::RosterRetire }),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            if let Some(active) = s.roster.switch.press(want, true) {
                let (wire, at) = (s.line_first(), now());
                super::company::job(ctx, s, move |ask| crate::work::Signing::RosterStatus { wire: wire.clone(), active, now: at, ask });
                crate::desk_trace::mark(galeed::marks::Feature::G4);
            }
        }
        Some(false) => s.roster.switch.cancel(),
        None => {}
    }
}

fn changed_word(member: &str) -> String {
    match member {
        m if m == galeed_cli::names::K_BENCH => t(Key::RosterVerifyBench).to_string(),
        m => m.to_string(),
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_roster_history_tests.rs"]
mod history_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_roster_inner_tests.rs"]
mod inner_tests;

pub fn verify_value(s: &Shell, key: &str, x: &galeed::json::Value) -> Option<String> {
    match x {
        _ if key == galeed_roster::key::ISSUED => issued_words(s, x),
        _ => super::quality::brief(x),
    }
}

