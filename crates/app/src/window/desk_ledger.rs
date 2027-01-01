use crate::lang::{t, fill1, Key};
use crate::state::Shell;
use galeed_ui::mark::Mark;
use galeed_ui::own::table::{Cell, Col};
use crate::ledger::Lamp;

pub const KIND_KEY: &str = "ledger.kind";

pub const BINDING_AT: crate::nav::Place = crate::nav::Place::View(crate::nav::View::Log, crate::nav::tab::LOG_HEALTH);

pub fn part(ui: &mut egui::Ui, s: &mut Shell, health_part: bool) {
    if s.ledger.is_none() {
        s.read_ledger();
    }
    let read = s.ledger.clone().unwrap_or_default();
    if health_part {
        health(ui, s, &read);
    } else {
        precedent_card(ui, s, &read);
    }
}

fn health(ui: &mut egui::Ui, s: &mut Shell, read: &crate::ledger::Read) {
    let Ok(rows) = read.rows() else {
        galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::SetNotRead));
        return;
    };
    let behind = crate::precedent::stale(s.precedent.as_ref(), rows);
    let (lag, _) = crate::actions::backup_lag(&s.data);
    let broken = read.broken.is_some() || crate::audit::writes_locked(s.audit.report.as_ref());
    let running = s.audit.running();
    let mut to_backup = false;
    galeed_ui::card::grid3(ui, "ledger.228", 3, |ui, i| match i {
        0 => {
        let (m, big) = match (broken, running, s.audit.says.is_some()) {
            (true, _, _) => (Mark::Bad, Key::LedgerHealthBroken),
            (false, true, _) => (Mark::Todo, Key::AuditRunning),
            (false, false, true) => (Mark::Warn, crate::audit::State::of(None).sentence()),
            (false, false, false) => (Mark::Ok, Key::LedgerHealthOk),
        };
        let on_chain = match crate::ledger::on_chain(read, s.chain_checked()) {
            crate::ledger::OnChain::All => t(Key::LedgerHealthAllAnchored).to_string(),
            crate::ledger::OnChain::Unchecked => t(Key::HomeChainUnchecked).to_string(),
            crate::ledger::OnChain::Waiting(n) => fill1(Key::HomeJudgeRecentUnanchored, &n.to_string()),
            crate::ledger::OnChain::Confirming(n) => confirming_words(n),
        };
        let small = format!("{} · {}", fill1(Key::LedgerCount, &(rows.len()).to_string()), on_chain);
        galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::AuditState), figure: t(big), mark: Some(m), figure_colour: None, sub: &small, mono_figure: false, clickable: false }).clicked();
        }
        1 => {
        let last = if s.audit.last == 0 { t(Key::U3AuditChipNever).to_string() } else { crate::when::clock_or_day(s.audit.last, super::now()) };
        let small = if s.audit.says.is_some() { t(Key::LedgerHealthFailed) } else { "" };
        galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::AuLastRun), figure: &last, mark: None, figure_colour: None, sub: small, mono_figure: false, clickable: false }).clicked();
        }
        _ => {
        let (m, big) = match lag {
            Some(0) => (Mark::Ok, t(Key::GuildCurrent).to_string()),
            Some(n) => (Mark::Warn, fill1(Key::LedgerHealthBackupN, &(n).to_string())),
            None => (Mark::Warn, t(Key::LedgerHealthBackupNone).to_string()),
        };
        to_backup = galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::BackupConfirmFile), figure: &big, mark: Some(m), figure_colour: None, sub: t(Key::BackupGo), mono_figure: false, clickable: true }).clicked();
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let state = s.audit.state();
    let audit_line = match s.audit.says.as_ref().filter(|_| !running) {
        Some(why) => {
            let words = audit_words(why);
            super::fault(ui, audit_unread(why));
            crate::lang::with_detail(t(Key::AuditSays), words)
        }
        None if running => format!("{} · {}", t(Key::AuditTitle), t(Key::AuditRunning)),
        None if s.audit.read_short() => format!("{} · {}", t(Key::AuditTitle), fill1(Key::NodesSilentOf, &s.audit.silent.join(t(Key::ListJoin)))),
        None => format!("{} · {}", t(Key::AuditTitle), t(state.sentence())),
    };
    let audit_mark = if running { Mark::Todo } else { crate::window::desk::common::mark_of(super::alerts::lamp_shown(&s.audit)) };
    let items = vec![
        match &read.broken {
            Some(b) => (Mark::Bad, fill1(Key::LedgerBrokenAt, &(b.at_seq as usize).to_string())),
            None if broken => (Mark::Bad, t(Key::GreyBrokenChain).to_string()),
            None => (Mark::Ok, t(Key::LedgerCheckChain).to_string()),
        },
        match crate::ledger::on_chain(read, s.chain_checked()) {
            crate::ledger::OnChain::All => (Mark::Ok, t(Key::LedgerHealthAllAnchored).to_string()),
            crate::ledger::OnChain::Unchecked => (Mark::Todo, t(Key::HomeChainUnchecked).to_string()),
            crate::ledger::OnChain::Waiting(n) => (Mark::Warn, fill1(Key::HomeJudgeRecentUnanchored, &n.to_string())),
            crate::ledger::OnChain::Confirming(n) => (Mark::Todo, confirming_words(n)),
        },
        (audit_mark, audit_line),
        if behind == 0 { (Mark::Ok, t(Key::LedgerCheckIndex).to_string()) } else { (Mark::Warn, fill1(Key::PrecedentBehind, &(behind).to_string())) },
        (Mark::Ok, fill1(Key::LedgerHealthChecked, &(checked_count(s)).to_string())),
    ];
    let mut check = false;
    let mut recheck = false;
    crate::window::desk::common::section(ui, t(Key::LedgerHealthChecks), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::states::checks(ui, &items.iter().map(|(m, s)| (*m, s.clone(), None)).collect::<Vec<_>>(), true);
            if !running && s.audit.says.is_none() && state == crate::audit::State::Complete && !s.audit.read_short() {
                galeed_ui::states::hint(ui, &s.audit.lone.line());
            }
            if let Some(b) = &read.broken {
                galeed_ui::fold::fold(ui, "ledger.broken.raw", t(Key::ToastDetail), |ui| {
                    kv(ui, t(Key::LedgerBrokenWant), &b.want);
                    kv(ui, t(Key::LedgerBrokenGot), &b.got);
                });
            }
            ui.add_space(galeed_ui::tokens::S2);
            let state = if s.audit.running() { crate::window::desk::keys::Long::Busy(None) } else { crate::window::desk::keys::Long::Idle };
            ui.horizontal(|ui| {
                check = crate::window::desk::keys::long_key(galeed_ui::page::Page::new(), ui, t(Key::LedgerHealthGo), state);
                recheck = crate::window::desk::keys::key(ui, t(Key::LedgerHealthRecheck), galeed_ui::button::Role::Secondary, !s.audit.running()).clicked();
            });
        });
    });
    if recheck {
        if s.account().is_some() && matches!(crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::ForgetChecked), crate::desk_action::Applied::Done) {
            check = true;
        }
    }
    if check {
        s.read_ledger();
        crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Rescan);
        crate::desk_trace::mark(galeed::marks::Feature::J13);
    }
    if to_backup {
        crate::window::desk::open_section(s, super::settings::SECTION_DATA);
    }
    if s.seat == crate::state::SEATS[0] {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        bindings_card(ui, s, rows);
        kits_card(ui, s, rows);
    }
}

fn kits_card(ui: &mut egui::Ui, s: &mut Shell, rows: &[crate::ledger::Row]) {
    let owed = owed_kits(s, rows);
    if owed.is_empty() {
        return;
    }
    let mut take = false;
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::form(ui, |ui, fm| {
        fm.row_with(ui, Some(Mark::Warn), &fill1(Key::KitsOwed, &owed.len().to_string()), t(Key::KitsOwedSays), galeed_ui::card::Value::None, |ui| {
            take = crate::window::desk::keys::key(ui, t(Key::KitsTake), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked();
        });
    });
    if take {
        keep_kits(Some(ui.ctx()), s, owed);
    }
}

fn owed_kits(s: &mut Shell, rows: &[crate::ledger::Row]) -> Vec<crate::onchain::KitOwed> {
    let Some(addr) = s.account() else { return Vec::new() };
    let landed = s.audit.landed;
    match &s.kits_owed {
        Some((at, owed)) if *at == landed => owed.clone(),
        _ => {
            let owed = crate::onchain::owed_of(&s.data, &addr, rows);
            s.kits_owed = Some((landed, owed.clone()));
            owed
        }
    }
}

pub fn kit_to_take(s: &mut Shell, id: &str) -> Option<crate::onchain::KitOwed> {
    if s.seat != crate::state::SEATS[0] || s.reading_now(crate::desk_task::Read::KitsKeep) {
        return None;
    }
    let landed = s.audit.landed;
    if s.kits_tried.as_ref().is_some_and(|(at, ids)| *at == landed && ids.iter().any(|x| x.eq_ignore_ascii_case(id))) {
        return None;
    }
    let read = s.ledger.take()?;
    let owed = read.rows().map(|rows| owed_kits(s, rows)).unwrap_or_default();
    s.ledger = Some(read);
    if s.kits_tried.as_ref().is_none_or(|(at, _)| *at != landed) {
        s.kits_tried = Some((landed, Vec::new()));
    }
    if let Some((_, ids)) = s.kits_tried.as_mut() {
        ids.push(id.to_string());
    }
    owed.into_iter().find(|o| o.entry_id.eq_ignore_ascii_case(id))
}

fn out_of_reach(why: &str) -> bool {
    let name = why.split(crate::lang::DETAIL_JOIN).next().unwrap_or(why);
    let unread = galeed_anchor::kitcap::CaptureError::Unread { what: "", reading: String::new(), who: Vec::new() };
    name == unread.kind() || crate::desk_fault::Fault::of(name.to_string()).is_network()
}

pub fn take_kit_on_open(ctx: &egui::Context, s: &mut Shell, id: &str) {
    let (Some(owed), Some(addr)) = (kit_to_take(s, id), s.account()) else { return };
    let (data, line) = (s.data.clone(), s.line_first());
    let started = crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::KitsKeep, move || {
        let got = crate::publish::keep_owed_kits(&data, &addr, &line, &[owed]);
        Box::new(move |s: &mut Shell| {
            match got {
                Ok((_, None)) => {}
                Ok((_, Some(why))) | Err(why) if out_of_reach(&why) => {}
                Ok((_, Some(why))) | Err(why) => s.fail(crate::actions::Refusal::named(why)),
            }
            s.read_ledger();
        })
    });
    if let (false, Some((_, ids))) = (started, s.kits_tried.as_mut()) {
        ids.retain(|x| x != id);
    }
}

pub fn keep_kits(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, owed: Vec<crate::onchain::KitOwed>) {
    let Some(addr) = s.account() else { return };
    let (data, line) = (s.data.clone(), s.line_first());
    crate::desk_action::read(s, ctx, true, crate::desk_task::Read::KitsKeep, move || {
        let got = crate::publish::keep_owed_kits(&data, &addr, &line, &owed);
        Box::new(move |s: &mut Shell| {
            match got {
                Ok((n, None)) => s.toast.say(fill1(Key::KitsKept, &n.to_string())),
                Ok((n, Some(why))) if n > 0 => {
                    s.toast.say(fill1(Key::KitsKept, &n.to_string()));
                    s.fail(crate::actions::Refusal::named(why));
                }
                Ok((_, Some(why))) | Err(why) => s.fail(crate::actions::Refusal::named(why)),
            }
            s.read_ledger();
        })
    });
}

fn bindings_card(ui: &mut egui::Ui, s: &mut Shell, rows: &[crate::ledger::Row]) {
    let read = s.bind_counted.is_some();
    let anchored = s.bind_counted.clone().unwrap_or_default();
    let all = crate::keybind::bindings(rows, &anchored);
    let (current, lamp) = match &s.bind_pick {
        Some(Ok(galeed_evidence::Pick::One(b))) => (Some(b.seq()), if crate::keybind::current_point(b, s.bind_held.as_deref()).wanting().is_some() { Mark::Bad } else { Mark::Ok }),
        _ => (None, Mark::Ok),
    };
    let mut bind = false;
    crate::window::desk::common::section(ui, t(Key::BindTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            use galeed_ui::card::Show;
            let now = t(Key::BindCurrent);
            match &s.bind_pick {
                Some(Ok(galeed_evidence::Pick::One(b))) => match crate::keybind::current_point(b, s.bind_held.as_deref()).wanting() {
                    Some(k) => drop(fm.info(ui, now, Show::Mark(Mark::Bad, t(k)))),
                    None => {
                        if let Some(all) = fm.info(ui, now, Show::Copy(b.recipient())) {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("galeed-copied"), all));
                        }
                    }
                },
                Some(Ok(galeed_evidence::Pick::Candidates { reason, list, .. })) => {
                    let why = match reason {
                        galeed_evidence::Reason::Fork => t(Key::PickReasonFork),
                        galeed_evidence::Reason::Gap => t(Key::PickReasonGap),
                        galeed_evidence::Reason::Broken => t(Key::PickReasonBroken),
                    };
                    let words = crate::lang::with_detail(&fill1(Key::PickCandidates, &list.len().to_string()), why);
                    let _ = fm.info(ui, now, Show::Mark(Mark::Warn, &words));
                }
                Some(Ok(galeed_evidence::Pick::None)) => fm.info_words(ui, now, t(Key::BindNone)),
                Some(Err(why)) => drop(fm.info(ui, now, Show::Mark(Mark::Warn, &crate::lang::with_detail(t(Key::BindUnassembled), why)))),
                Some(Ok(galeed_evidence::Pick::Unread)) | None => drop(fm.info(ui, now, Show::Mark(Mark::Todo, t(Key::HomeChainUnchecked)))),
            }
            let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
            for b in &all {
                let who = match crate::window::desk::cases::party_cell(&labels, &b.recipient) {
                    Cell::Text(l) => l,
                    _ => crate::window::desk::rail::short(&b.recipient),
                };
                let standing = Some(b.seq) == current;
                let state = match (read, standing, b.counted) {
                    (false, ..) => t(Key::HomeChainUnchecked),
                    (_, true, _) => now,
                    (_, _, true) => t(Key::LampAnchored),
                    _ => t(Key::U3AuUnanchored),
                };
                let seq = format!("{} {}", t(Key::U3RawSeq), b.seq);
                fm.row_with(ui, (read && standing).then_some(lamp), &who, &seq, galeed_ui::card::Value::Text(state), |_| {});
            }
            fm.note(ui, t(Key::BindSays));
            fm.keys(ui, |ui| {
                if crate::window::desk::keys::write_key(ui, t(Key::BindGo), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked() {
                    bind = true;
                }
            });
        });
    });
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::AuditInputExport), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked()) {
        export_audit_input(ui.ctx(), s);
    }
    if bind {
        super::studio::ask_to_sign(s, crate::state::SignAsked::Binding);
    }
    super::studio::sign_confirm(ui.ctx(), s, crate::state::SignAsked::Binding);
}

pub fn export_audit_input(ctx: &egui::Context, s: &mut Shell) {
    let (data, me, wire) = (s.data.clone(), s.account().unwrap_or_default(), s.line_first());
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::AuditInput, move || {
        let got = crate::audit::export_input(&data, &me, &wire, None);
        Box::new(move |s: &mut Shell| match got {
            Ok(at) => s.toast.say_landed(t(Key::AuditInputExported), &[at]),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

pub fn verdict_file_name(entry_id: &str) -> String {
    let hex = entry_id.trim().trim_start_matches("0x").to_ascii_lowercase();
    format!("judgment-{}.entry", &hex[..hex.len().min(12)])
}

pub fn export_verdict(ctx: &egui::Context, s: &mut Shell, entry_id: String) {
    let (data, me, wire) = (s.data.clone(), s.account().unwrap_or_default(), s.line_first());
    let name = verdict_file_name(&entry_id);
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::VerdictExport, move || {
        let got = crate::verdict::export_ruling(&data, &me, &wire, &entry_id, &name);
        Box::new(move |s: &mut Shell| match got {
            Ok(at) => s.toast.say_landed(t(Key::VerdictExported), &[at]),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

const R_SHAPE: &str = "shape";

pub fn refetch_kit(ctx: &egui::Context, s: &mut Shell, entry_id: String, tx: String) {
    let (data, me, wire) = (s.data.clone(), s.account().unwrap_or_default(), s.line_first());
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::KitFetch, move || {
        let got = <[u8; 32]>::try_from(galeed::hexform::decode_form(&tx)).map_err(|_| R_SHAPE.to_string()).and_then(|tx| crate::publish::fetch_kit(&data, &me, &wire, &entry_id, &tx).map(|_| ()));
        Box::new(move |s: &mut Shell| match got {
            Ok(()) => s.toast.say(t(Key::KitFetched)),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

fn checked_count(s: &mut Shell) -> usize {
    match (s.audit.checked, s.account()) {
        (Some((at, n)), _) if at == s.audit.last => n,
        (_, Some(addr)) => {
            let n = crate::checked::count(&s.data, &addr);
            s.audit.checked = Some((s.audit.last, n));
            n
        }
        _ => 0,
    }
}

pub(super) fn precedent_at(s: &Shell, rows: Option<&[crate::ledger::Row]>, id: &str) -> super::OnChain {
    rows.and_then(|r| r.iter().find(|x| x.entry_id.eq_ignore_ascii_case(id))).map_or(super::OnChain::Off, |r| row_at(s, r))
}

pub fn row_at(s: &Shell, r: &crate::ledger::Row) -> super::OnChain {
    if let Some(at) = r.at {
        return super::OnChain::proved(Some(at), super::OnChain::Off);
    }
    if r.lamp != Lamp::Ok {
        return super::OnChain::Off;
    }
    match (r.anchor_chain, r.anchor_tx.as_deref()) {
        (Some(chain), Some(tx)) => s.moments.of_tx(chain, tx).map_or(super::OnChain::Unread, super::OnChain::At),
        _ => super::OnChain::Unread,
    }
}

fn precedent_card(ui: &mut egui::Ui, s: &mut Shell, read: &crate::ledger::Read) {
    let index = s.precedent.clone();
    let rows = read.rows().ok();
    let behind = rows.map(|r| crate::precedent::stale(index.as_ref(), r));
    let mut rebuild = false;
    let mut words = s.precedent_words.clone();
    let mut kind_at = s.precedent_kind;
    let mut venue = s.precedent_venue.clone();
    let zone = s.zone();
    let mut days = (String::new(), String::new());
    if let Some(why) = &read.refused {
        super::ledger_refused(ui, why);
    }
    galeed_ui::card::card(ui, |ui| {
        crate::window::desk::common::field(ui, t(Key::PrecedentWords), None, |ui| {
            days = super::search_row(ui, zone, "precedent.words", &mut words, "");
        });
        ui.add_space(galeed_ui::tokens::S4);
        super::on_search_cols(
            ui,
            |ui| {
                crate::window::desk::common::field(ui, t(Key::PrecedentVenue), Some(t(Key::CommonOptional)), |ui| {
                    galeed_ui::input::line(ui, &mut venue, "");
                });
            },
            |ui| {
                let labels: Vec<String> = std::iter::once(t(Key::U3FilterAll).to_string()).chain(crate::precedent::kinds().iter().map(|k| kind_line(k))).collect();
                let names: Vec<&str> = labels.iter().map(String::as_str).collect();
                crate::window::desk::common::field(ui, t(Key::U3RawType), None, |ui| {
                    crate::window::desk::common::segmented(ui, "precedent.kind", &names, &[], &[], &mut kind_at);
                });
            },
        );
        galeed_ui::paint::rule(ui, 0.0);
        {
            let (m, line) = match (behind, index.is_none()) {
                (None, _) => (Mark::Todo, "—".to_string()),
                (Some(_), true) => (Mark::Warn, t(Key::PrecedentNone).to_string()),
                (Some(0), false) => (Mark::Ok, t(Key::PrecedentFresh).to_string()),
                (Some(n), false) => (Mark::Warn, fill1(Key::PrecedentBehind, &(n).to_string())),
            };
            rebuild = galeed_ui::width::then(ui, |ui| crate::window::desk::keys::key(ui, t(Key::PrecedentRebuild), galeed_ui::button::Role::Secondary, rows.is_some()).clicked(), |ui, _| (|ui: &mut egui::Ui| galeed_ui::states::okline(ui, m, &line))(ui)).1;
        }
    });
    s.precedent_words = words.clone();
    s.precedent_kind = kind_at;
    s.precedent_venue = venue.clone();
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut open_id: Option<String> = None;
    match index.as_ref() {
        Some(i) if !words.trim().is_empty() || !venue.trim().is_empty() || kind_at > 0 || !days.0.is_empty() || !days.1.is_empty() => {
            let kind = (kind_at > 0).then(|| crate::precedent::kinds()[kind_at - 1]);
            let where_at = Some(venue.trim()).filter(|v| !v.is_empty());
            let at = |id: &str| precedent_at(s, rows, id);
            let hits: Vec<&crate::precedent::Entry> = crate::precedent::query(i, &words, kind, where_at).into_iter().filter(|e| crate::sift::held(zone, || crate::sift::Hay::of(&[]), at(&e.entry_id).secs(), "", &days.0, &days.1)).collect();
            let cols = [Col::new(""), Col::new(""), Col::new(t(Key::ColCase)), Col::new(t(Key::PrecedentColText)), Col::new(t(Key::ColOnChain))];
            let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
            let names = crate::window::desk::cases::CaseNames::of(s, &labels);
            let case = |id: &str| s.seats.iter().position(|x| x.case_id == id).map_or_else(|| if id.is_empty() { "—".to_string() } else { crate::window::desk::rail::short(id) }, |i| names.at(i));
            let table: Vec<Vec<Cell>> = hits.iter().take(20).map(|e| vec![Cell::Seq(e.seq), Cell::Tag(kind_line(&e.kind)), Cell::Text(case(&e.subject)), Cell::Note(e.text.lines().next().unwrap_or_default().to_string()), Cell::Mono(super::chain_at(zone, at(&e.entry_id))), Cell::Empty]).collect();
            crate::window::desk::common::section(ui, &fill1(Key::PrecedentHits, &(hits.len()).to_string()), "", |ui| {
                if let Some(k) = galeed_ui::own::table::table(ui, "precedent.hits", &cols, &table, true, true, t(Key::PrecedentNothing)) {
                    open_id = hits.get(k).map(|e| e.entry_id.clone());
                }
            });
        }
        Some(_) => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::PrecedentAsk)),
        None => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::PrecedentBuildFirst)),
    }
    if let (true, Some(rows)) = (rebuild, rows) {
        let built = crate::precedent::build(rows);
        if let Some(addr) = s.account() {
            match crate::desk_action::keep_precedent_index(s, addr, built.clone()) {
                Ok(()) => {
                    s.precedent = Some(built);
                    s.toast.say(t(Key::PrecedentRebuilt));
                    crate::desk_trace::mark(galeed::marks::Feature::J15);
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
    if let Some(id) = open_id {
        s.push(crate::desk_nav::Frame::LedgerRow(id));
    }
}

pub(crate) fn summary_line(r: &crate::ledger::Row) -> String {
    crate::entry_words::title_of(r)
}

pub(crate) fn entry_text(ui: &mut egui::Ui, s: &Shell, id: &str, gone: bool) {
    let rows = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or_default();
    let text = rows.iter().find(|r| !gone && r.entry_id.eq_ignore_ascii_case(id)).and_then(|r| crate::entry_words::of_bytes(&r.bytes)).and_then(|w| w.text);
    let Some(text) = text else { return };
    crate::window::desk::common::section(ui, t(Key::StudioTabText), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            ui.set_width(ui.available_width());
            galeed_ui::own::mdedit::md_view(ui, &text);
        });
    });
}

pub(crate) fn named_line(r: &crate::ledger::Row) -> String {
    let said = if r.kind == galeed_payout::KIND { summary_line(r) } else { kind_line(&r.kind) };
    format!("#{} · {said}", r.seq)
}

pub(crate) fn kind_line(kind: &str) -> String {
    kind_word(kind).map_or_else(|| kind.to_string(), str::to_string)
}

pub(crate) fn kind_said(r: &crate::ledgerx::Row) -> &'static str {
    match r.kind {
        galeed::tokens::EntryType::Other => kind_word(&r.facts.raw_type).unwrap_or(t(Key::KindOther)),
        k => t(crate::window::shared::user_kind_key(k)),
    }
}

pub(crate) fn kind_word(kind: &str) -> Option<&'static str> {
    crate::ledger::kinds().contains(&kind).then(|| crate::window::desk::member(crate::lang::Key::of_ledger_kind(kind)))
}

pub(crate) fn confirming_words(n: usize) -> String {
    format!("{} {n}", t(Key::LampIncluded))
}

pub(crate) fn lamp_of(r: &crate::ledger::Row) -> &'static str {
    if r.confirming() { t(Key::LampIncluded) } else { lamp_word(r.lamp) }
}

pub(crate) fn lamp_word(lamp: Lamp) -> &'static str {
    match lamp {
        Lamp::Ok => t(Key::LampAnchored),
        Lamp::Warn => t(Key::V2StateLanded),
        _ => t(Key::LedgerLampQueued),
    }
}

fn kv(ui: &mut egui::Ui, key: &str, value: &str) {
    crate::window::desk::kv(ui, &[(key, galeed_ui::kv::Val::mono(value))]);
}

pub(crate) fn audit_unread(why: &str) -> super::Unread {
    let named = crate::actions::Refusal::named(why.to_string());
    Key::of_said(why).map_or_else(|| super::Unread::of(&named), |own| super::Unread::headed(own, &named))
}

pub(crate) fn audit_words(why: &str) -> String {
    if let Some(own) = Key::of_said(why) {
        t(own).to_string()
    } else {
        super::refusal_sentence(&crate::actions::Refusal::named(why.to_string()))
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_ledger_bindings_tests.rs"]
mod bindings_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_ledger_payout_tests.rs"]
mod payout_tests;

#[cfg(test)]
mod kit_tests {
    use super::*;

    #[test]
    fn a_verdict_opened_with_no_pack_kept_takes_it_once_and_not_again_until_the_next_check_lands() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x71; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[0];
        s.seat_key = Some(me);
        s.ledger = Some(crate::ledger::read(&s.data, &s.account().unwrap()));
        let owed = |id: &str| crate::onchain::KitOwed { chain: 1, entry_id: id.into(), bytes: Vec::new(), txs: vec!["0x01".into()], venue: "0x02".into() };
        s.kits_owed = Some((s.audit.landed, vec![owed("0xaa"), owed("0xbb")]));
        let took = |s: &mut Shell, id: &str| kit_to_take(s, id).map(|o| o.entry_id);
        assert_eq!(took(&mut s, "0xAA").as_deref(), Some("0xaa"), "victim: a judge offline later, whose verdict is not shown on chain");
        for _ in 0..5 {
            assert_eq!(took(&mut s, "0xaa"), None, "opened again: the chain is not asked again");
        }
        assert_eq!(took(&mut s, "0xbb").as_deref(), Some("0xbb"), "each verdict has its own turn");
        assert_eq!(took(&mut s, "0xcc"), None, "a verdict whose pack is kept, or any other entry");
        s.audit.landed += 1;
        s.kits_owed = Some((s.audit.landed, vec![owed("0xaa")]));
        assert_eq!(took(&mut s, "0xaa").as_deref(), Some("0xaa"), "the ledger checked against the chain since: one more try");
        assert!(out_of_reach("unread:receipt:unavailable") && out_of_reach(crate::publish::CHAIN_UNREAD) && !out_of_reach("receipt-root-mismatch"), "offline is not said; a pack that does not prove is");
    }
}
