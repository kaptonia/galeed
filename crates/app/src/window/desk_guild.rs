use galeed_ui::palette::{c, C};
use crate::guild::{self, Membership};
use crate::lang::{t, fill1, Key};
use crate::state::Shell;
use galeed_ui::mark::Mark;
use galeed_ui::palette::Tone;
use galeed_ui::own::table::{Cell, Col};

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    if s.ledger.is_none() {
        s.read_ledger();
    }
    if let Some(crate::desk_nav::Frame::QuoteOf(which)) = s.nav.top(crate::state::Page::Guild).cloned() {
        return crate::window::desk::covpages::quote(ui, s, &which);
    }
    let Some(versions) = super::versions_or_say(ui, s) else { return };
    let rows = guild::memberships(&versions);
    let unread = rows.iter().any(|m| !s.guilds_now.iter().any(|(p, _)| *p == m.pointer));
    if !rows.is_empty() && (unread || s.guilds_at.stale(&s.read_at())) {
        read_followed(s, &rows, false);
    }
    match s.guild_at.clone() {
        Some(pointer) => detail(ui, s, &rows, &versions, &pointer),
        None => list(ui, s, &rows),
    }
    confirm_leave(ui.ctx(), s);
    confirm_follow(ui.ctx(), s, &rows);
}

fn confirm_follow(ctx: &egui::Context, s: &mut Shell, rows: &[Membership]) {
    let Some(pointer) = s.guild_follow_ask.clone() else { return };
    let mine = rows.iter().find(|m| m.pointer == pointer);
    let theirs = s.guilds_now.iter().find(|(p, _)| *p == pointer).and_then(|(_, r)| r.as_ref().ok()).map(|(g, _)| g.version);
    let rows_shown = vec![
        (t(Key::IdSeatGrantee).to_string(), guild_name(&pointer)),
        (t(Key::GuildColTrack).to_string(), fill1(Key::GuildVersion, &(mine.map_or(0, |m| m.my_version) as usize).to_string())),
        (t(Key::GuildFollowTo).to_string(), theirs.map_or_else(|| "\u{2014}".to_string(), |v| fill1(Key::GuildVersion, &(v as usize).to_string()))),
    ];
    let body = vec![t(Key::GuildFollowSays).to_string()];
    let raw = vec![(t(Key::GuildPointerShort).to_string(), pointer.clone())];
    let c = crate::window::desk::sheets::Confirm { id: "guild.follow", title: t(Key::GuildFollowNew), body: &body, rows: &rows_shown, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::GuildFollowNew), enabled: !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &c) {
        Some(true) => {
            s.guild_follow_ask = None;
            let wire = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id, &s.wire.registry.clone());
            super::studio::sign_job(ctx, s, crate::work::Signing::JoinGuild { wire, pointer, again: true });
        }
        Some(false) => s.guild_follow_ask = None,
        None => {}
    }
}

pub fn copy_behind(ctx: &egui::Context, s: &mut Shell) {
    let Some(pointer) = s.copy_behind.clone() else { return };
    let body = vec![t(Key::GuildCopyBehindSays).to_string(), t(Key::GuildFollowSays).to_string()];
    let rows = vec![(t(Key::IdSeatGrantee).to_string(), guild_name(&pointer))];
    let raw = vec![(t(Key::GuildPointerShort).to_string(), pointer.clone())];
    let c = crate::window::desk::sheets::Confirm { id: "guild.copy-behind", title: t(Key::GuildCopyBehindTitle), body: &body, rows: &rows, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::GuildCopyUpdate), enabled: !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &c) {
        Some(true) => {
            s.copy_behind = None;
            let wire = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id, &s.wire.registry.clone());
            super::studio::sign_job(ctx, s, crate::work::Signing::JoinGuild { wire, pointer, again: true });
        }
        Some(false) => s.copy_behind = None,
        None => {}
    }
}

pub fn guild_name(pointer: &str) -> String {
    crate::window::desk::rail::short(pointer.rsplit(':').next().unwrap_or_default())
}

pub fn standing(s: &Shell, m: &Membership) -> guild::FollowState {
    let read = s.guilds_now.iter().find(|(p, _)| *p == m.pointer).map(|(_, r)| r.as_ref().map(|(g, _)| g.clone()).map_err(Clone::clone));
    let rows = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or(&[]);
    guild::follow_state(read.as_ref(), Some(m), s.key().unwrap_or_default(), |id| rows.iter().any(|r| r.entry_id.eq_ignore_ascii_case(id) && r.proven))
}

fn behind(s: &Shell, m: &Membership) -> bool {
    matches!(standing(s, m), guild::FollowState::Behind | guild::FollowState::Minted)
}

fn standing_said(s: &Shell, m: &Membership) -> (Mark, String, Tone) {
    let st = standing(s, m);
    if st == guild::FollowState::Current {
        if let Some(owed) = super::owed_on(s, &crate::owed::of_guild(&super::owed_now(s), &m.entry_id)) {
            return (Mark::Warn, owed, Tone::Warn);
        }
    }
    let tone = match st {
        guild::FollowState::Current => Tone::Ok,
        guild::FollowState::Behind => Tone::Warn,
        guild::FollowState::Minted => Tone::Blue,
        guild::FollowState::NotListed | guild::FollowState::Unread(Some(_)) => Tone::Bad,
        guild::FollowState::Unread(None) => Tone::Grey,
    };
    let (mark, words) = standing_words(&st);
    (mark, words, tone)
}

fn standing_words(st: &guild::FollowState) -> (Mark, String) {
    match st {
        guild::FollowState::Current => (Mark::Ok, t(Key::GuildCurrent).to_string()),
        guild::FollowState::Minted => (Mark::Todo, t(Key::ItemUnanchored).to_string()),
        guild::FollowState::Behind => (Mark::Warn, t(Key::GuildBehind).to_string()),
        guild::FollowState::NotListed => (Mark::Bad, t(Key::GuildNotListed).to_string()),
        guild::FollowState::Unread(None) => (Mark::Todo, t(Key::PeekReading).to_string()),
        guild::FollowState::Unread(Some(why)) => (Mark::Bad, crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone()))),
    }
}

pub fn pointer_chain(pointer: &str, set: &[u64], home: u64) -> u64 {
    match galeed_roster::pointer(pointer) {
        Some((c, _)) if set.contains(&c) => c,
        _ => home,
    }
}

pub fn read_followed(s: &mut Shell, rows: &[Membership], pressed: bool) {
    let Some(addr) = s.account() else { return };
    if s.reading_now(READ_FOLLOW) {
        return;
    }
    let home = if s.chain_id == 0 { crate::endpoints::listed(&s.data, &addr).first().map_or(0, |(c, _)| *c) } else { s.first_chain() };
    let set = crate::endpoints::home_chains(&s.data, &addr).unwrap_or_default();
    let data = s.data.clone();
    let at = s.read_at();
    let pointers: Vec<String> = rows.iter().map(|m| m.pointer.clone()).collect();
    crate::desk_action::read(s, None, pressed, READ_FOLLOW, move || {
        let got: Vec<(String, Result<(galeed_cli::v4::GuildRead, galeed_roster::Logs), String>)> = pointers.iter().map(|p| (p.clone(), crate::publish::read_guild_logs(&crate::endpoints::read_line(&data, &addr, pointer_chain(p, &set, home)), p))).collect();
        Box::new(move |s: &mut Shell| {
            for (p, r) in got {
                s.guilds_now.retain(|(x, _)| *x != p);
                s.guilds_now.push((p, r));
            }
            s.guilds_at = at;
        })
    });
}

const READ_FOLLOW: crate::desk_task::Read = crate::desk_task::Read::GuildFollow;

fn income_rows(s: &Shell) -> Vec<guild::Income> {
    let Some(acct) = s.account() else { return Vec::new() };
    let Some(facts) = s.figures.of(&acct) else { return Vec::new() };
    let kept: Vec<crate::gstats::Fact> = crate::gstats::of_period(s, facts, s.figures.period).into_iter().cloned().collect();
    guild::income(&kept)
}

fn ensure_income(s: &mut Shell, ctx: &egui::Context) {
    let Some(acct) = s.account() else { return };
    if s.figures.of(&acct).is_none() && s.figures.says.is_none() && !s.reading_now(crate::desk_task::Read::GuildFigures) && !s.seats.is_empty() {
        crate::gstats::read_judge(s, Some(ctx), false);
    }
}

fn period_row(ui: &mut egui::Ui, s: &mut Shell) {
    let mut period = s.figures.period.min(crate::gstats::Period::ALL.len() - 1);
    crate::window::desk::common::segmented(ui, "guild.income.period", &super::gstats::period_labels(), &[], &[], &mut period);
    s.figures.period = period;
    ui.add_space(galeed_ui::tokens::S2);
    if let Some(why) = s.figures.says.clone() {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    if !s.figures.unread.is_empty() || crate::deskcore::cases::not_all_read(s) {
        galeed_ui::paint::text(ui, t(Key::ReadShort), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
}

fn list(ui: &mut egui::Ui, s: &mut Shell, rows: &[Membership]) {
    match super::head_as(ui, s, &[(t(Key::GuildJoin), galeed_ui::button::Role::Guide), (t(Key::GuildRefresh), galeed_ui::button::Role::Secondary)]) {
        Some(0) => {
            (s.guild_pointer, s.guild_read, s.guild_join_doc, s.guild_says, s.guild_miss) = (String::new(), None, None, None, None);
            s.guild_join = Some(0);
        }
        Some(1) => {
            read_followed(s, rows, true);
            crate::window::desk::cases::read_chain_then(s, Some(ui.ctx()), true, None);
        }
        _ => {}
    }
    let labels: Vec<&str> = ROOT_TABS.iter().map(|k| t(*k)).collect();
    let mut at = s.guild_root_tab.min(ROOT_TABS.len() - 1);
    crate::window::desk::common::tabs(ui, "guild.root", &labels, &[], &mut at);
    s.guild_root_tab = at;
    let mut open: Option<(String, usize)> = None;
    match at {
        0 => {
            let cols = [Col::new(t(Key::IdSeatGrantee)), Col::new(t(Key::GuildColTrack)), Col::new("")];
            let table: Vec<Vec<Cell>> = rows
                .iter()
                .map(|m| {
                    let name = guild_name(&m.pointer);
                    let (mark, word, _) = standing_said(s, m);
                    let lamp = Cell::Lamp(mark, word);
                    vec![Cell::Text(name), Cell::Note(fill1(Key::GuildVersion, &(m.my_version as usize).to_string())), lamp, Cell::Empty]
                })
                .collect();
            let head = fill1(Key::GuildMine, &(rows.len()).to_string());
            if let Some(i) = crate::window::desk::common::section(ui, &head, "", |ui| galeed_ui::own::table::stacked(ui, "guild.mine", &cols, &table, true, true, t(Key::GuildMineNone))) {
                open = Some((rows[i].pointer.clone(), 0));
            }
        }
        _ => {
            ensure_income(s, ui.ctx());
            period_row(ui, s);
            let income = income_rows(s);
            let cols = [Col::new(t(Key::IdSeatGrantee)), Col::new(t(Key::ColCase)), Col::new(t(Key::GuildColSettled)), Col::new(t(Key::GuildColInFlight)), Col::new(t(Key::WalletExpectedStandby)), Col::new(t(Key::WalletExpectedLitigation))];
            let table: Vec<Vec<Cell>> = rows
                .iter()
                .map(|m| {
                    let name = guild_name(&m.pointer);
                    match income.iter().find(|r| r.pointer == m.pointer) {
                        Some(r) => vec![Cell::Text(name), Cell::Mono(r.cases().to_string()), Cell::Mono(r.settled().to_string()), Cell::Mono(r.in_flight().to_string()), super::gstats::money_cell(s, &r.tally.standby()), super::gstats::money_cell(s, &r.tally.litigation())],
                        None => vec![Cell::Text(name), Cell::Mono("0".into()), Cell::Mono("0".into()), Cell::Mono("0".into()), Cell::Note("—".into()), Cell::Note("—".into())],
                    }
                })
                .collect();
            let empty = t(if s.seats.is_empty() { Key::U4ChainUnread } else { Key::GuildMineNone });
            if let Some(i) = crate::window::desk::common::section(ui, t(Key::GuildIncomeTitle), "", |ui| galeed_ui::own::table::stacked(ui, "guild.income", &cols, &table, true, true, empty)) {
                open = Some((rows[i].pointer.clone(), 2));
            }
        }
    }
    join_sheet(ui.ctx(), s, rows);
    if let Some((pointer, tab)) = open {
        s.push(crate::desk_nav::Frame::Guild(pointer));
        s.guild_tab = tab;
    }
}

const ROOT_TABS: [Key; 2] = [Key::IdSeatGrantee, Key::GuildTabIncome];

fn join_sheet(ctx: &egui::Context, s: &mut Shell, rows: &[Membership]) {
    let Some(step) = s.guild_join else { return };
    let mut read = false;
    let mut join = false;
    let mut close = false;
    let mut next = step;
    let mut pointer = s.guild_pointer.clone();
    let me = s.key().unwrap_or_default().to_string();
    let read_guild = s.guild_read.clone().filter(|(at, _)| *at == pointer.trim()).map(|(_, g)| g);
    let says = s.guild_says.clone();
    crate::window::desk::sheets::sheet_area(ctx, "guild.join.sheet", 520.0, |ui| {
        galeed_ui::sheet::title(ui, t(if step == 0 { Key::GuildJoin } else { Key::GuildConfirm }), &fill1(Key::GuildJoinStep, &(step + 1).to_string()));
        crate::window::desk::sheets::sheet_steps(ui, "guild.join.steps", step, |ui| {
            if step == 0 {
                galeed_ui::paint::text(ui, &t(Key::GuildJoinSays), galeed_ui::tokens::Type::Note, c(C::Ink2));
                let reading = s.reading_now(READ_GUILD);
                let state = read_state(reading, read_guild.is_some(), s.guild_miss.as_ref().is_some_and(|(at, _)| at == pointer.trim()));
                let word = t(if state == crate::window::desk::keys::Long::Done { Key::GuildReadDone } else { Key::GuildRead });
                crate::window::desk::common::field(ui, t(Key::GuildPointerShort), None, |ui| {
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), galeed_ui::tokens::INPUT_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        read = crate::window::desk::keys::long_white_key(ui, word, state);
                        ui.add_space(galeed_ui::tokens::S2);
                        galeed_ui::input::mono(ui, &mut pointer, t(Key::GuildPointer));
                    });
                });
                if let (Some(why), Some((at, miss))) = (says.as_ref(), s.guild_miss.as_ref()) {
                    if at == pointer.trim() {
                        super::fault(ui, miss_unread(*miss, why));
                    }
                }
                let got = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::WizardNext), read_guild.is_some())]);
                match got {
                    Some(0) => close = true,
                    Some(1) => next = 1,
                    _ => {}
                }
            } else {
                let listed = read_guild.as_ref().is_some_and(|g| guild::listed(&g.judges, &me));
                if let Some(g) = read_guild.as_ref() {
                    let roster = format!("{} · {}", t(if listed { Key::GuildListed } else { Key::GuildNotListed }), fill1(Key::GuildJudges, &(g.judges.len()).to_string()));
                    crate::window::desk::kv(ui, &[(t(Key::GuildRoster), galeed_ui::kv::Val::Mark(if listed { Mark::Ok } else { Mark::Bad }, roster.to_string()))]);
                    crate::window::desk::kv(ui, &[(t(Key::GuildTabTerms), galeed_ui::kv::Val::text(&fill1(Key::GuildVersion, &(g.version as usize).to_string())))]);
                    crate::window::desk::kv(ui, &[(t(Key::StampDoes), galeed_ui::kv::Val::text(t(Key::GuildJoinWhatSays)))]);
                    if let Some(chains) = s.guild_join_doc.as_ref() {
                        crate::window::desk::kv(ui, &[(t(Key::AlignDoc), galeed_ui::kv::Val::text(&fill1(Key::GuildJoinDocSays, &chains.len().to_string())))]);
                    }
                }
                if let Some(g) = read_guild.as_ref() {
                    galeed_ui::fold::fold(ui, "guild.join.text", t(Key::GuildCovenantText), |ui| {
                        galeed_ui::paint::text(ui, &g.text_md, galeed_ui::tokens::Type::Body, c(C::Ink));
                    });
                }
                galeed_ui::states::note_box(ui, t(Key::GuildJoinFinal));
                if let Some(g) = read_guild.as_ref() {
                    galeed_ui::fold::fold(ui, "guild.join.raw", t(Key::ToastDetail), |ui| {
                        crate::window::desk::kv(ui, &[(t(Key::GuildPointerShort), galeed_ui::kv::Val::mono(pointer.trim()))]);
                        crate::window::desk::kv(ui, &[(t(Key::GuildCovenantVersion), galeed_ui::kv::Val::mono(&format!("{} · {}", g.version, g.sha256)))]);
                    });
                }
                let fresh = read_guild.as_ref().is_some_and(|g| !rows.iter().any(|m| m.pointer == pointer.trim()) || guild::follow_due(rows.iter().find(|m| m.pointer == pointer.trim()), g.version, &g.sha256));
                let got = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::OldDataBack), true), (galeed_ui::button::Role::Primary, t(Key::GuildConfirm), listed && fresh && !s.worker.busy())]);
                match got {
                    Some(0) => next = 0,
                    Some(1) => join = true,
                    _ => {}
                }
            }
        });
    });
    s.guild_pointer = pointer;
    if read {
        read_guild_now(s, true);
    }
    if join {
        join_now(ctx, s);
        close = true;
    }
    s.guild_join = if close || crate::window::desk::sheets::sheet_esc(ctx, "guild.join.sheet") { None } else { Some(next) };
}

pub fn read_state(reading: bool, read: bool, failed: bool) -> crate::window::desk::keys::Long {
    use crate::window::desk::keys::Long;
    if reading {
        Long::Busy(None)
    } else if read {
        Long::Done
    } else if failed {
        Long::Failed
    } else {
        Long::Idle
    }
}

pub fn miss_unread(miss: crate::publish::GuildMiss, why: &str) -> super::Unread {
    use crate::publish::GuildMiss;
    let named = crate::actions::Refusal::named(why.to_string());
    match miss {
        GuildMiss::Pointer => super::Unread::headed(Key::GuildUnread, &named).next(Some(Key::GuildUnreadNext)),
        GuildMiss::NoRoster => super::Unread::headed(Key::GuildNoRoster, &named).next(Some(Key::GuildReadAfterPublish)),
        GuildMiss::NoCovenant => super::Unread::headed(Key::GuildNoCovenant, &named).next(Some(Key::GuildReadAfterPublish)),
        GuildMiss::Other => super::Unread::of(&named),
    }
}

pub fn read_guild_now(s: &mut Shell, pressed: bool) {
    let Some(addr) = s.account() else {
        s.guild_read = None;
        s.guild_says = Some(crate::audit::NO_KEY.to_string());
        s.guild_miss = Some((s.guild_pointer.trim().to_string(), crate::publish::GuildMiss::Other));
        return;
    };
    let home = if s.chain_id == 0 { crate::endpoints::listed(&s.data, &addr).first().map_or(0, |(c, _)| *c) } else { s.first_chain() };
    let pointer = s.guild_pointer.trim().to_string();
    let set = crate::endpoints::home_chains(&s.data, &addr).unwrap_or_default();
    let on = pointer_chain(&pointer, &set, home);
    if let Some((c, _)) = galeed_roster::pointer(&pointer).filter(|(c, _)| set.len() > 1 && !set.contains(c)) {
        s.guild_read = None;
        s.guild_says = Some(crate::lang::with_detail(crate::align::R_NOT_ADDED, c));
        s.guild_miss = Some((pointer, crate::publish::GuildMiss::Other));
        return;
    }
    let wire = if on == home { crate::endpoints::line(&s.data, &addr, home, &s.wire.registry.clone()) } else { crate::endpoints::read_line(&s.data, &addr, on) };
    let (data, signing_chain) = (s.data.clone(), s.wire.chain_id);
    crate::desk_action::read(s, None, pressed, READ_GUILD, move || {
        let got = crate::publish::read_guild_seen(&wire, &pointer).map(|(g, _)| g);
        let doc_on = crate::publish::doc_join_chains(&data, &addr, signing_chain);
        Box::new(move |s: &mut Shell| match got {
            Ok(g) => {
                s.guild_read = Some((pointer.clone(), g));
                s.guild_join_doc = doc_on;
                s.guild_says = None;
                s.guild_miss = None;
                crate::desk_trace::mark(galeed::marks::Feature::J16);
            }
            Err(m) => {
                s.guild_read = None;
                s.guild_says = Some(m.says);
                s.guild_miss = Some((pointer, m.miss));
            }
        })
    });
}

const READ_GUILD: crate::desk_task::Read = crate::desk_task::Read::Guild;

fn join_now(ctx: &egui::Context, s: &mut Shell) {
    let Some((pointer, _)) = s.guild_read.clone() else { return };
    let wire = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id, &s.wire.registry.clone());
    super::studio::sign_job(ctx, s, crate::work::Signing::JoinGuild { wire, pointer, again: false });
}

fn detail(ui: &mut egui::Ui, s: &mut Shell, rows: &[Membership], versions: &[crate::amanah::Version], pointer: &str) {
    let mine = rows.iter().find(|m| m.pointer == pointer).cloned();
    let name = guild_name(pointer);
    let (sub, pill) = match mine.as_ref() {
        Some(m) => {
            let (_, words, tone) = standing_said(s, m);
            (fill1(Key::GuildMyVersion, &(m.my_version as usize).to_string()), Some((tone, words)))
        }
        None => (String::new(), Some((Tone::Grey, t(Key::GuildMineNone).to_string()))),
    };
    galeed_ui::card::hero(ui, &name, &sub, false, &pill.map(|(tone, word)| galeed_ui::card::HeroPill { words: word, tone, live: false }).into_iter().collect::<Vec<_>>());
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut tab = s.guild_tab;
    super::studio::tab_row(ui, &guild::TABS, &mut tab);
    s.guild_tab = tab;
    match tab {
        0 => terms_tab(ui, s, mine.as_ref(), pointer, versions),
        1 => {
            fees_tab(ui, &crate::window::desk::cases::party_labels(s).unwrap_or_default(), mine.as_ref(), versions);
            quotes_section(ui, s, mine.as_ref(), versions);
        }
        2 => income_tab(ui, s, pointer),
        _ => verifiers_tab(ui),
    }
}

pub fn card_read(s: &Shell, pointer: &str) -> Option<Result<crate::namecard::Reading, String>> {
    match s.guilds_now.iter().find(|(p, _)| p == pointer).map(|(_, r)| r) {
        Some(Ok((g, logs))) => Some(Ok(crate::namecard::guild_of(logs, &g.guild))),
        Some(Err(why)) => Some(Err(why.clone())),
        None => None,
    }
}

pub fn text_kept(mine: Option<&Membership>, versions: &[crate::amanah::Version]) -> Option<String> {
    let m = mine?;
    versions.iter().find(|v| v.entry_id == m.entry_id)?.body.get(crate::amanah::member::TEXT_MD).and_then(galeed::json::Value::as_str).map(str::to_string)
}

fn card_and_text(ui: &mut egui::Ui, s: &Shell, mine: Option<&Membership>, pointer: &str, versions: &[crate::amanah::Version]) {
    let got = card_read(s, pointer);
    let reading = s.reading_now(READ_FOLLOW);
    let when = super::rail::card_moment(s, &got);
    let guild = s.guilds_now.iter().find(|(p, _)| p == pointer).and_then(|(_, r)| r.as_ref().ok()).map(|(g, _)| g.guild.clone()).unwrap_or_else(|| pointer.rsplit(':').next().unwrap_or_default().to_string());
    let text = text_kept(mine, versions);
    galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.fold(ui, "guild.card", t(Key::GuildCardTitle), "", |ui, f| match &got {
            None => f.note(ui, t(if reading { Key::PeekReading } else { Key::SetNotRead })),
            Some(_) => super::rail::card_rows(ui, f, &got, &when, &guild, &super::rail::CardWords::GUILD),
        });
        let _ = fm.fold(ui, "guild.text", t(Key::GuildCovenantText), "", |ui, f| match text.as_deref().filter(|x| !x.trim().is_empty()) {
            Some(x) => f.panel(ui, |ui| {
                for line in x.lines() {
                    ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::tokens::Type::Body.font()).color(c(C::Ink))).wrap());
                }
            }),
            None => f.note(ui, t(Key::GuildMineNone)),
        });
    });
}

fn quotes_section(ui: &mut egui::Ui, s: &mut Shell, mine: Option<&Membership>, versions: &[crate::amanah::Version]) {
    let Some(v) = mine.and_then(|m| versions.iter().find(|v| v.entry_id == m.entry_id)).cloned() else { return };
    let rows = crate::state::reads::quote_bytes(v.body.get(crate::amanah::member::QUOTES).unwrap_or(&galeed::json::Value::Null));
    let wanted: Vec<(u64, String)> = rows.iter().filter_map(|(k, _)| crate::window::desk::covpages::quote_venue(k)).filter(|at| !s.quote_types.iter().any(|(x, _)| x == at)).collect();
    if !wanted.is_empty() && !s.reading_now(crate::desk_task::Read::QuoteType) {
        let addr = s.account().unwrap_or_default();
        let data = s.data.clone();
        crate::desk_action::read(s, Some(ui.ctx()), false, crate::desk_task::Read::QuoteType, move || {
            let got: Vec<((u64, String), Result<String, String>)> = wanted.into_iter().map(|(c, at)| ((c, at.clone()), crate::publish::read_type_strings(&crate::endpoints::read_line(&data, &addr, c), &at).map(|(qt, _)| qt))).collect();
            Box::new(move |s: &mut Shell| {
                for (k, r) in got {
                    s.quote_types.retain(|(x, _)| *x != k);
                    s.quote_types.push((k, r));
                }
            })
        });
    }
    let open = crate::window::desk::covpages::quote_list(ui, s, &rows, &v.entry_id);
    if let Some(key) = open {
        s.push(crate::desk_nav::Frame::QuoteOf(crate::window::desk::covpages::version_quote(&v.entry_id, &key)));
    }
}

fn terms_tab(ui: &mut egui::Ui, s: &mut Shell, mine: Option<&Membership>, pointer: &str, versions: &[crate::amanah::Version]) {
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::card(ui, |ui| match mine {
            Some(m) => {
                crate::window::desk::kv(ui, &[(t(Key::GuildColTrack), galeed_ui::kv::Val::text(&fill1(Key::GuildVersion, &(m.my_version as usize).to_string())))]);
                let state = standing_said(s, m).1;
                crate::window::desk::kv(ui, &[(t(Key::GuildFollow), galeed_ui::kv::Val::text(&state))]);
            }
            None => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::GuildMineNone)),
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    card_and_text(ui, s, mine, pointer, versions);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "guild.detail.raw", t(Key::ToastDetail), |ui| {
            crate::window::desk::kv(ui, &[(t(Key::GuildPointerShort), galeed_ui::kv::Val::mono(pointer))]);
            if let Some(m) = mine {
                crate::window::desk::kv(ui, &[(t(Key::StudioScrollDigest), galeed_ui::kv::Val::mono(&m.my_sha256))]);
                crate::window::desk::kv(ui, &[(t(Key::DetailPick), galeed_ui::kv::Val::mono(&m.entry_id))]);
            }
        });
    });
    let missing = mine.filter(|m| standing(s, m) == guild::FollowState::Current).map(|m| (m.entry_id.clone(), crate::owed::whys_of_guild(&super::owed_now(s), &m.entry_id))).filter(|(_, whys)| !whys.is_empty());
    if let Some((id, whys)) = &missing {
        super::studio::missing_card(ui, s, id, whys);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let (follow, again) = crate::window::desk::common::keys_row(ui, |ui| {
        let f = mine.is_some_and(|m| behind(s, m)) && crate::window::desk::keys::write_key(ui, t(Key::GuildFollowNew), galeed_ui::button::Role::Primary, !s.worker.busy()).clicked();
        let a = crate::window::desk::keys::key(ui, t(Key::GuildReadAgain), galeed_ui::button::Role::Secondary, !s.reading_now(READ_FOLLOW)).clicked();
        (f, a)
    });
    if follow {
        s.guild_follow_ask = Some(pointer.to_string());
    }
    if again {
        let rows: Vec<Membership> = mine.into_iter().cloned().collect();
        s.guilds_now.retain(|(p, _)| p != pointer);
        read_followed(s, &rows, true);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP * 2.0);
    if crate::window::desk::keys::write_key(ui, t(Key::GuildLeaveAsk), galeed_ui::button::Role::Guide, mine.is_some()).clicked() {
        s.guild_leaving = Some(pointer.to_string());
    }
}

fn fees_tab(ui: &mut egui::Ui, labels: &[(String, String)], mine: Option<&Membership>, versions: &[crate::amanah::Version]) {
    let items = guild_fees(mine, versions);
    let cols = [Col::new(t(Key::PrecedentVenue))];
    let table: Vec<Vec<Cell>> = items.iter().map(|item| vec![Cell::Text(crate::venues::name_of(labels, item.chain_id, if item.standard { &item.code_hash } else { &item.contract }))]).collect();
    crate::window::desk::common::section(ui, t(Key::GuildFeesTitle), "", |ui| galeed_ui::own::table::stacked(ui, "guild.fees", &cols, &table, true, false, t(Key::GuildFeesNone)));
}



fn income_tab(ui: &mut egui::Ui, s: &mut Shell, pointer: &str) {
    ensure_income(s, ui.ctx());
    period_row(ui, s);
    let Some(acct) = s.account() else { return };
    let facts: Vec<crate::gstats::Fact> = s.figures.of(&acct).map(|f| crate::gstats::of_period(s, f, s.figures.period).into_iter().filter(|x| x.pointer == pointer).cloned().collect()).unwrap_or_default();
    let tally = crate::gstats::tally(facts.iter());
    let n = |x: usize| x.to_string();
    galeed_ui::card::grid3(ui, "guild.406", 3, |ui, i| {
        let (title, figure) = match i {
            0 => (t(Key::ColCase), n(tally.cases.all)),
            1 => (t(Key::GuildColSettled), n(tally.cases.ruled + tally.cases.ended)),
            _ => (t(Key::GuildColInFlight), n(tally.cases.in_flight + tally.cases.disputed)),
        };
        let _ = galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title, figure: &figure, mark: None, figure_colour: None, sub: "", mono_figure: false, clickable: false });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    super::gstats::tiles(ui, s, "guild.income.money", &tally);
    let amounts = super::gcases::amounts_of(&facts);
    let cols = [Col::new(t(Key::ColCase)), Col::new(amounts.head()), Col::new(t(Key::WalletExpectedStandby)), Col::new(t(Key::WalletExpectedLitigation)), Col::new(t(Key::ColState))];
    let table: Vec<Vec<Cell>> = facts
        .iter()
        .map(|f| {
            let fee = |x: Option<u128>| x.map_or_else(|| Cell::Note("—".to_string()), |v| crate::money::cell(&s.tokens_on(f.chain), &f.token, &crate::money::Raw::units(v)));
            let (standby, litigation) = match f.fees {
                Some(fees) if !fees.unread => (fee(fees.standby), fee(fees.litigation)),
                Some(_) => (Cell::Note(t(Key::VerdictRefundUnread).to_string()), Cell::Note(t(Key::VerdictRefundUnread).to_string())),
                None => (Cell::Note("—".to_string()), Cell::Note("—".to_string())),
            };
            vec![super::gcases::case_cell(s, f), super::gcases::amount_cell(s, amounts, f), standby, litigation, super::gcases::state_cell(s, f)]
        })
        .collect();
    let empty = t(if s.figures.of(&acct).is_none() { Key::U4ChainUnread } else { Key::GuildIncomeNone });
    crate::window::desk::common::section(ui, t(Key::GstatsByCase), "", |ui| galeed_ui::own::table::stacked(ui, "guild.income.cases", &cols, &table, true, false, empty));
}

fn verifiers_tab(ui: &mut egui::Ui) {
    galeed_ui::card::card(ui, |ui| galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::GuildVerifiersSays)));
}

fn confirm_leave(ctx: &egui::Context, s: &mut Shell) {
    let Some(pointer) = s.guild_leaving.clone() else { return };
    let body = vec![t(Key::GuildLeaveBody).to_string()];
    let rows = vec![(t(Key::IdSeatGrantee).to_string(), guild_name(&pointer)), (t(Key::GuildLeaveUndo).to_string(), t(Key::GuildLeaveUndoNo).to_string())];
    let raw = vec![(t(Key::GuildPointerShort).to_string(), pointer.clone())];
    let busy = s.worker.busy();
    let note = std::cell::RefCell::new(std::mem::take(&mut s.guild_leave_note));
    let words = crate::window::desk::sheets::Confirm {
        id: "guild-leave",
        input: Some((t(Key::GuildLeaveNote), &note)),
        title: t(Key::GuildLeaveAsk),
        body: &body,
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        cancel: t(Key::CfBack),
        go: t(Key::GuildLeaveGo),
        enabled: !busy,
        ..Default::default()
    };
    let answer = crate::window::desk::sheets::confirm(ctx, &words);
    s.guild_leave_note = note.into_inner();
    match answer {
        Some(true) => {
            let wire = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id, &s.wire.registry.clone());
            let note_md = std::mem::take(&mut s.guild_leave_note).trim().to_string();
            super::studio::sign_job(ctx, s, crate::work::Signing::LeaveGuild { wire, pointer, note_md });
        }
        Some(false) => {
            s.guild_leaving = None;
            s.guild_leave_note.clear();
        }
        None => {}
    }
}

pub fn guild_fees(mine: Option<&Membership>, versions: &[crate::amanah::Version]) -> Vec<crate::watch::Item> {
    let Some(m) = mine else { return Vec::new() };
    versions.iter().find(|v| v.entry_id == m.entry_id).map(|v| crate::watch::subscriptions(std::slice::from_ref(v))).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_guild_fees_tests.rs"]
mod fees_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_guild_reads_tests.rs"]
mod desk_guild_reads_tests;
