#[path = "desk_alerts.rs"]
pub mod alerts;
#[path = "desk_cases.rs"]
pub mod cases;
#[path = "desk_subscriptions.rs"]
pub mod subscriptions;
#[path = "desk_common.rs"]
pub mod common;
#[path = "desk_company.rs"]
pub mod company;
#[path = "desk_covers.rs"]
pub mod covers;
#[path = "desk_complaints.rs"]
pub mod complaints;
#[path = "desk_desk.rs"]
pub mod desk;
#[path = "desk_dims.rs"]
pub mod dims;
#[path = "desk_doorcheck.rs"]
pub mod doorcheck;
#[path = "desk_gcases.rs"]
pub mod gcases;
#[path = "desk_ghome.rs"]
pub mod ghome;
#[path = "desk_gstats.rs"]
pub mod gstats;
#[path = "desk_guild.rs"]
pub mod guild;
#[path = "desk_gstudio.rs"]
pub mod gstudio;
#[path = "desk_home.rs"]
pub mod home;
#[path = "desk_keys.rs"]
pub mod keys;
#[path = "desk_modals.rs"]
pub mod modals;
#[path = "desk_panel.rs"]
pub mod panel;
#[path = "desk_quality.rs"]
pub mod quality;
#[path = "desk_ledger.rs"]
pub mod ledger;
#[path = "desk_rail.rs"]
pub mod rail;
#[path = "desk_review.rs"]
pub mod review;
#[path = "desk_roster.rs"]
pub mod roster;
#[path = "desk_covpages.rs"]
pub mod covpages;
#[path = "desk_settings.rs"]
pub mod settings;
#[path = "desk_sheets.rs"]
pub mod sheets;
#[path = "desk_studio.rs"]
pub mod studio;
#[path = "desk_tenure.rs"]
pub mod tenure;
#[path = "desk_seats.rs"]
pub mod seats;
#[path = "desk_toasts.rs"]
pub mod toasts;
#[path = "desk_tools.rs"]
pub mod tools;
#[path = "desk_referral.rs"]
pub mod referral;
#[path = "desk_dues.rs"]
pub mod dues;
#[path = "desk_verdicts.rs"]
pub mod verdicts;
#[path = "desk_wallet.rs"]
pub mod wallet;

use galeed_ui::palette::{c, C};
use crate::actions::Refusal;
use crate::lang::{t, Key};
use crate::state::Shell;

pub fn absent(ui: &mut egui::Ui, page: &str) {
    galeed_ui::paint::text(ui, &said_in(Key::of_page_title(page), page), galeed_ui::tokens::Type::Page, c(C::Ink));
    ui.add_space(galeed_ui::tokens::S3);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::paint::text(ui, &t(Key::PageNotThisSeat), galeed_ui::tokens::Type::Body, c(C::Ink2));
    });
}

pub const PAGE_TITLE: &str = "page.title";
pub const ABSENT_BODY: &str = "page.not-this-seat";

const MACHINE: &str = settings::SECTION_DATA;

pub fn banners(ui: &mut egui::Ui, s: &mut Shell) {
    if crate::audit::writes_locked(s.audit.report.as_ref()) {
        let head = match crate::audit::broken_at(s.audit.report.as_ref()) {
            Some(n) => crate::lang::fill1(Key::BannerBrokenAt, &(n as usize).to_string()),
            None => t(Key::AuditBrokenBar).to_string(),
        };
        if crate::window::desk::common::banner(ui, true, &head, Some(t(Key::PinRecoverTitle))) {
            s.go(crate::state::Page::Ledger);
        }
    }
    if let Some(w) = s.pen_elsewhere.clone() {
        match w {
            crate::state::Writer::Machine(_) | crate::state::Writer::Unread(_) => {
                if crate::window::desk::common::banner(ui, false, t(w.sentence()), Some(t(Key::SetTakeWriter))) {
                    s.take_over();
                }
            }
            crate::state::Writer::Window(ref holder) => {
                let words = if holder.trim().is_empty() { t(w.sentence()).to_string() } else { crate::lang::with_detail(t(w.sentence()), holder.trim()) };
                let _ = crate::window::desk::common::banner(ui, false, &words, None);
            }
        }
    }
    if let Some(g) = s.pen_grey().filter(|g| [crate::state::GREY_PENDING, crate::state::GREY_HANDED, crate::state::GREY_PEN_UNREAD].contains(g)) {
        let words = match (g, &s.pen_unread) {
            (crate::state::GREY_PEN_UNREAD, Some(why)) => crate::lang::with_detail(t(Key::GreyPenUnread), said(why)),
            _ => t(crate::lang::Key::of_said(g).unwrap_or(Key::GreyPending)).to_string(),
        };
        let _ = crate::window::desk::common::banner(ui, false, &words, None);
    }
    ledger_banner(ui, s);
    exit_banner(ui, s);
    stuck_card(ui, s);
}

fn ledger_banner(ui: &mut egui::Ui, s: &mut Shell) {
    if s.key().is_none() {
        return;
    }
    let role = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == s.seat).unwrap_or(crate::roles::Role::Judge);
    let judge = signs_entries(role);
    let step = t(crate::nav::Step::Genesis.title_for(role));
    if judge && s.no_ledger_here() && s.unfetched {
        if crate::window::desk::common::banner(ui, false, t(Key::BannerNotFetched), Some(t(Key::DoFetchLedger))) {
            open_section(s, MACHINE);
        }
    } else if judge && s.no_ledger_here() {
        let _ = crate::window::desk::common::banner(ui, false, t(Key::BannerNoLedgerHere), None);
    } else if (if judge { s.not_set_up() } else { !s.seat_ready(s.seat) }) && crate::window::desk::common::banner(ui, false, &crate::lang::fill1(Key::BannerNotOpened, step), Some(step)) {
        s.go_wanted = Some(crate::state::Go::SetUp);
    }
}

fn signs_entries(role: crate::roles::Role) -> bool {
    role == crate::roles::Role::Judge
}


pub const READ_STUCK: crate::desk_task::Read = crate::desk_task::Read::Stuck;

fn stuck_card(ui: &mut egui::Ui, s: &mut Shell) {
    let Some((chain, tx)) = s.stuck.first().cloned() else { return };
    let line = crate::lang::with_detail(&crate::lang::fill1(Key::StuckBanner, &(s.stuck.len()).to_string()), &tx);
    let pressed = crate::window::desk::common::banner(ui, false, &line, Some(t(Key::StuckCheck)));
    let first_sight = s.stuck_asked.as_deref() != Some(tx.as_str());
    if pressed || first_sight {
        s.stuck_asked = Some(tx.clone());
        let w = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), chain, &s.wire.registry);
        let sender = s.account().unwrap_or_default();
        let (asked, ctx) = (tx.clone(), ui.ctx().clone());
        let run = move || {
            let face = crate::publish::stuck_check(&w, &sender, &asked);
            let apply: crate::work::Apply = Box::new(move |s: &mut Shell| {
                if face.get(galeed_cli::names::K_OK) == Some(&galeed::json::Value::Bool(true)) {
                    s.toast.say(t(Key::StuckLanded));
                    s.stuck_offer = None;
                    s.refresh();
                } else if pressed {
                    s.stuck_offer = Some((asked, face));
                }
            });
            apply
        };
        if pressed {
            crate::desk_action::read_again(s, Some(&ctx), READ_STUCK, run);
        } else {
            crate::desk_action::read(s, Some(&ctx), false, READ_STUCK, run);
        }
    }
    let Some((tx, face)) = s.stuck_offer.clone() else { return };
    let resend = face.get(galeed_cli::names::K_RESEND);
    let offer = resend.and_then(|r| r.get(galeed_cli::names::K_OFFER)).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string();
    let Some(cap) = crate::publish::offered_cap(&face) else {
        crate::window::desk::common::banner(ui, false, &stuck_why(&face), None);
        return;
    };
    let base = resend.and_then(|r| r.get(galeed_cli::names::K_BASE_NOW)).and_then(|b| if let galeed::json::Value::Int(n) = b { Some(*n) } else { None }).unwrap_or(0);
    let chain = s.stuck.iter().find(|(_, x)| *x == tx).map(|(c, _)| *c);
    let body = vec![
        Key::of_stuck_offer(&offer).map_or_else(|| offer.clone(), |k| t(k).to_string()),
        crate::lang::with_detail(t(Key::StuckCap), crate::window::own::gas_said(chain, &crate::window::common::eth_cap(u128::from(cap)))),
        crate::lang::with_detail(t(Key::StuckBase), crate::window::own::gas_said(chain, &crate::window::common::eth_cap(u128::from(base)))),
    ];
    let raw = vec![(t(Key::StuckTx).to_string(), tx.clone())];
    let words = crate::window::desk::sheets::Confirm {
        id: "stuck-resend",
        title: t(Key::U3BumpKey),
        body: &body,
        raw: &raw,
        details: t(Key::ToastDetail),
        cancel: t(Key::CfBack),
        go: t(Key::StuckGo),
        enabled: !s.worker.busy(),
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ui.ctx(), &words) {
        Some(true) => {
            let chain = s.stuck.iter().find(|(_, h)| h.eq_ignore_ascii_case(&tx)).map_or_else(|| s.first_chain(), |(c, _)| *c);
            let acct = s.account().unwrap_or_default();
            let w = crate::endpoints::chain_line(&s.data, &acct, chain).unwrap_or_else(|| crate::endpoints::line(&s.data, &acct, chain, &s.wire.registry));
            let ctx = ui.ctx().clone();
            crate::window::desk::studio::sign_job(&ctx, s, crate::work::Signing::Resend { wire: w, tx, cap });
            s.stuck_offer = None;
        }
        Some(false) => s.stuck_offer = None,
        None => {}
    }
}

fn exit_banner(ui: &mut egui::Ui, s: &mut Shell) {
    use galeed_cli::exit::{Unread, R_UNREADABLE};
    if s.account().is_none() {
        return;
    }
    let st = s.exit_state();
    let mut open: Option<&'static str> = None;
    if !st.behind.is_empty() {
    } else if let Some(why) = &st.recheck {
        let line = crate::lang::two_lines(t(Key::ExitRecheckFailed), t(crate::actions::refusal_key(why).unwrap_or(Key::RefusalOther)));
        crate::window::desk::common::banner(ui, false, &line, None);
    } else if matches!(&s.refusal, Some(Refusal::Fault(f)) if f.tail() == R_UNREADABLE) {
        let line = format!("{}\n{}", unread_words(&st), t(Key::ExitRetryLater));
        let go = matches!(st.unread, Some((Unread::Unset, _))).then(|| t(Key::ExitGoNetwork));
        if crate::window::desk::common::banner(ui, false, &line, go) {
            open = Some("network");
        }
    }
    if let Some(section) = open {
        open_section(s, section);
    }
}

pub fn unread_words(st: &crate::exit::State) -> String {
    let first = match st.unread {
        Some((u, _)) => Key::of_exit_unread(u.name()).map_or_else(|| said(u.name()), |k| t(k).to_string()),
        None => t(Key::ExitUnreadUnreachable).to_string(),
    };
    if st.who.is_empty() { first } else { crate::lang::two_lines(first, detail_words(&crate::lang::who_detail(&st.who))) }
}

pub fn open_section(s: &mut Shell, name: &'static str) {
    match settings::named(name) {
        Some(at) => settings::go(s, at),
        None => {
            s.refusal = None;
            s.go_wanted = Some(crate::state::Go::Page(crate::state::Page::Settings));
        }
    }
}

pub const BROKEN_BAR: &str = "audit.broken-bar";
pub const RECHECK_FAILED: &str = "exit.recheck-failed";

pub fn ledger_refused(ui: &mut egui::Ui, why: &str) {
    let head = crate::lang::with_detail(t(Key::LedgerRefused), t(crate::actions::refusal_key(why).unwrap_or(Key::RefusalOther)));
    fault(ui, &head, "", why);
}

pub fn versions_or_say(ui: &mut egui::Ui, s: &Shell) -> Option<Vec<crate::amanah::Version>> {
    match s.my_versions() {
        Ok(v) => Some(v),
        Err(why) => {
            ledger_refused(ui, &why);
            galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::SetNotRead));
            None
        }
    }
}

pub fn dropdown(ui: &mut egui::Ui, id: &str, now: &str, items: &[(String, String)]) -> Option<usize> {
    let open_id = egui::Id::new(("faces.dropdown", id));
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let r = crate::window::desk::common::menu_key(ui, now, true);
    if r.clicked() {
        open = !open;
    }
    let rows: Vec<crate::window::desk::common::MenuRow> = items.iter().map(|(label, kbd)| crate::window::desk::common::MenuRow::Item { label: label.clone(), kbd: kbd.clone(), enabled: true }).collect();
    let hit = crate::window::desk::common::menu(ui, id, &r, &mut open, &rows, r.rect.width().max(200.0));
    if hit.is_some() {
        open = false;
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    hit
}

const WEEKDAYS: [Key; 7] = [Key::DateMon, Key::DateTue, Key::DateWed, Key::DateThu, Key::DateFri, Key::DateSat, Key::DateSun];

pub fn with_dates<R>(zone: crate::clock::Zone, f: impl FnOnce(galeed_ui::pick::Dates) -> R) -> R {
    let words = galeed_ui::datepick::Words {
        weekdays: WEEKDAYS.map(|k| t(k)),
        month: |y, m| crate::lang::filln(Key::DateMonth, &[&(y).to_string(), &format!("{:02}", m)]),
        year: |y| crate::lang::fill1(Key::DateYearAlone, &y.to_string()),
        month_alone: |m| crate::lang::fill1(Key::DateMonthAlone, &m.to_string()),
        today: t(Key::DateToday),
        clear: t(Key::PickClear),
    };
    let dates = galeed_ui::pick::Dates { words: &words, today: crate::clock::today(zone, now()), from_hint: t(Key::DateChainFrom), to_hint: t(Key::DateChainTo) };
    f(dates)
}

const DATE_W: f32 = 136.0;
const SEARCH_MIN_W: f32 = 180.0;

pub fn search_cols(w: f32) -> Option<(f32, f32)> {
    let dates = DATE_W * 2.0 + galeed_ui::tokens::S2;
    (w >= dates + galeed_ui::tokens::S2 + SEARCH_MIN_W).then(|| (w - dates - galeed_ui::tokens::S2, dates))
}

pub fn on_search_cols(ui: &mut egui::Ui, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    match search_cols(w) {
        Some((lw, rw)) => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S2;
                ui.allocate_ui_with_layout(egui::vec2(lw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(lw);
                    left(ui);
                });
                ui.allocate_ui_with_layout(egui::vec2(rw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(rw);
                    right(ui);
                });
            });
        }
        None => {
            ui.vertical(|ui| {
                left(ui);
                ui.add_space(galeed_ui::tokens::S4);
                right(ui);
            });
        }
    }
}

pub fn search_row(ui: &mut egui::Ui, zone: crate::clock::Zone, id: &str, query: &mut String, hint: &str) -> (String, String) {
    let key = egui::Id::new(("faces.days", id));
    let mut days: (String, String) = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
    with_dates(zone, |d| {
        let w = ui.available_width();
        let date = |ui: &mut egui::Ui, which: &str, v: &mut String, hint: &str| {
            galeed_ui::datepick::field(ui, &format!("{id}-{which}"), v, hint, DATE_W, d.today, d.words);
        };
        if let Some((search_w, _)) = search_cols(w) {
            ui.allocate_ui_with_layout(egui::vec2(w, galeed_ui::tokens::INPUT_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S2;
                galeed_ui::input::search(ui, query, hint, search_w);
                date(ui, "from", &mut days.0, d.from_hint);
                date(ui, "to", &mut days.1, d.to_hint);
            });
        } else {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = galeed_ui::tokens::S2;
                galeed_ui::input::search(ui, query, hint, w);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S2;
                    date(ui, "from", &mut days.0, d.from_hint);
                    date(ui, "to", &mut days.1, d.to_hint);
                });
            });
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(key, days.clone()));
    days
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnChain {
    At(crate::blocktime::Moment),
    Unread,
    Off,
    NoAudit,
}

impl OnChain {
    pub fn name(self) -> &'static str {
        match self {
            OnChain::At(m) if m.single => "single-source",
            OnChain::At(_) => "at",
            OnChain::Unread => "unread",
            OnChain::Off => "off",
            OnChain::NoAudit => "no-audit",
        }
    }

    pub fn secs(self) -> Option<u64> {
        match self {
            OnChain::At(m) => Some(m.secs),
            _ => None,
        }
    }

    pub fn proved(at: Option<u64>, absent: OnChain) -> OnChain {
        at.map_or(absent, |secs| OnChain::At(crate::blocktime::Moment { secs, single: false }))
    }
}

pub fn chain_at(zone: crate::clock::Zone, w: OnChain) -> String {
    match w {
        OnChain::At(m) if m.single => format!("{} · {}", crate::clock::time_text(m.secs, zone), t(Key::ChainAtSingle)),
        OnChain::At(m) => crate::clock::time_text(m.secs, zone),
        OnChain::Unread => t(Key::ChainAtUnread).to_string(),
        OnChain::Off => t(Key::V2StateLanded).to_string(),
        OnChain::NoAudit => t(Key::ChainAtNoAudit).to_string(),
    }
}

pub fn block_at(s: &Shell, chain: u64, block: Option<u64>) -> OnChain {
    match block {
        Some(b) => s.moments.of(chain, b).map_or(OnChain::Unread, OnChain::At),
        None => OnChain::Unread,
    }
}

const SLOT_HEAD: u8 = 200;
const SLOT_SEGMENT: u8 = 250;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Key { label: String, code: u8, kind: galeed_ui::button::Role },
    Segment { labels: Vec<String>, counts: Vec<Option<usize>>, at: usize, code: u8 },
    Menu { label: String, items: Vec<String>, code: u8 },
}

pub fn toolbar_key(s: &mut Shell, label: &str, code: u8) -> bool {
    toolbar_key_as(s, label, code, galeed_ui::button::Role::Secondary)
}

pub fn toolbar_primary(page: galeed_ui::page::Page, s: &mut Shell, label: &str, code: u8) -> bool {
    let _ = page;
    toolbar_key_as(s, label, code, galeed_ui::button::Role::Primary)
}

pub fn toolbar_key_as(s: &mut Shell, label: &str, code: u8, kind: galeed_ui::button::Role) -> bool {
    s.slot.push(Act::Key { label: label.to_string(), code, kind });
    if matches!(s.slot_hit, Some((c, _)) if c == code) {
        s.slot_hit = None;
        return true;
    }
    false
}

pub fn toolbar_segment(s: &mut Shell, labels: &[&str], counts: &[Option<usize>], at: usize) -> Option<usize> {
    s.slot.push(Act::Segment { labels: labels.iter().map(|l| (*l).to_string()).collect(), counts: counts.to_vec(), at, code: SLOT_SEGMENT });
    match s.slot_hit {
        Some((c, i)) if c == SLOT_SEGMENT => {
            s.slot_hit = None;
            Some(i)
        }
        _ => None,
    }
}

pub fn toolbar_menu(s: &mut Shell, label: &str, items: &[&str], code: u8) -> Option<usize> {
    s.slot.push(Act::Menu { label: label.to_string(), items: items.iter().map(|l| (*l).to_string()).collect(), code });
    match s.slot_hit {
        Some((c, i)) if c == code => {
            s.slot_hit = None;
            Some(i)
        }
        _ => None,
    }
}

pub fn head(ui: &mut egui::Ui, s: &mut Shell, actions: &[&str]) -> Option<usize> {
    let kinds: Vec<(&str, galeed_ui::button::Role)> = actions.iter().map(|a| (*a, galeed_ui::button::Role::Secondary)).collect();
    head_as(ui, s, &kinds)
}

pub fn head_primary(page: galeed_ui::page::Page, ui: &mut egui::Ui, s: &mut Shell, primary: &str, rest: &[(&str, galeed_ui::button::Role)]) -> Option<usize> {
    let _ = page;
    let mut kinds = rest.to_vec();
    kinds.push((primary, galeed_ui::button::Role::Primary));
    head_as(ui, s, &kinds).map(|k| if k == rest.len() { 0 } else { k + 1 })
}

pub fn head_as(ui: &mut egui::Ui, s: &mut Shell, actions: &[(&str, galeed_ui::button::Role)]) -> Option<usize> {
    let _ = ui;
    let mut hit = None;
    for (i, (a, kind)) in actions.iter().enumerate() {
        if toolbar_key_as(s, a, SLOT_HEAD + i as u8, *kind) {
            hit = Some(i);
        }
    }
    hit
}

pub fn detail_title(ui: &mut egui::Ui, title: &str) {
    galeed_ui::paint::text(ui, &title, galeed_ui::tokens::Type::Page, c(C::Ink));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

pub fn elide(a: &str, over: usize, head: usize, tail: usize) -> String {
    let n = a.chars().count();
    if n <= over {
        return a.to_string();
    }
    let first: String = a.chars().take(head).collect();
    let last: String = a.chars().skip(n - tail.min(n)).collect();
    format!("{first}…{last}")
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn sheet<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    crate::window::desk::sheets::sheet_area(ctx, id, width, add)
}

pub fn sheet_title(ui: &mut egui::Ui, s: &str) {
    galeed_ui::sheet::title(ui, s, "");
}

pub fn full<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    covers::full_window(ctx, id, width, |ui| {
        ui.vertical_centered(|ui| {
            galeed_ui::paint::text(ui, &t(Key::AppName), galeed_ui::tokens::Type::Small, c(C::Ink3));
            ui.add_space(2.0 - ui.spacing().item_spacing.y);
            add(ui)
        })
        .inner
    })
}

pub fn title(ui: &mut egui::Ui, s: &str) {
    ui.label(egui::RichText::new(s).font(galeed_ui::tokens::Type::Page.font()).color(c(C::Ink)).line_height(Some(30.0)));
    ui.add_space(6.0);
}

pub const FAULTS: &str = "galeed.faults";

pub fn amount_trail(ui: &mut egui::Ui, id: &str, cell: &mut String, decimals: Option<u8>, token: &str) {
    amount_input(ui, id, cell, decimals, galeed_ui::own::trail::W);
    if !token.is_empty() {
        ui.label(egui::RichText::new(token).font(galeed_ui::tokens::Type::Small.font()).color(c(C::Ink2)));
    }
}

fn amount_input(ui: &mut egui::Ui, id: &str, cell: &mut String, decimals: Option<u8>, w: f32) {
    let key = egui::Id::new(("amount-field", id));
    let typed: Option<String> = ui.data(|d| d.get_temp::<(String, String)>(key)).filter(|(_, wrote)| wrote == cell).map(|(t, _)| t);
    let mut text = typed.clone().unwrap_or_else(|| crate::money::prefill(decimals, &crate::money::Raw::of(cell)));
    let said = decimals.zip((!text.trim().is_empty()).then_some(())).and_then(|(d, ())| crate::money::typed(d, &text).err()).map(|why| t(crate::actions::refusal_key(why).unwrap_or(Key::RefusalOther)));
    let changed = galeed_ui::fields::small_told(ui, &mut text, "", w, said.map(|s| (s, true))).changed();
    if typed.is_some() || changed {
        let _ = crate::money::typed_into(cell, decimals, &text);
        ui.data_mut(|d| d.insert_temp(key, (text.clone(), cell.clone())));
    } else {
        ui.data_mut(|d| d.remove::<(String, String)>(key));
    }
}

pub fn fault(ui: &egui::Ui, head: &str, next: &str, raw: &str) {
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, String, String)>>(egui::Id::new(FAULTS)).push((head.to_string(), next.to_string(), raw.to_string())));
}

pub fn refusal_sentence(r: &Refusal) -> String {
    match refusal_parts(r) {
        (head, Some(details)) => crate::lang::with_detail(&head, details),
        (head, None) => head,
    }
}

pub fn refusal_parts(r: &Refusal) -> (String, Option<String>) {
    if let Refusal::Fault(f) = r {
        if f.is_family() {
            let tail = f.tail().trim();
            return (f.human(), (!tail.is_empty() && tail != f.human()).then(|| tail.to_string()));
        }
    }
    if let Refusal::Fault(f) = r {
        let w = f.tail();
        let own = crate::actions::refusal_key(w);
        if let (None, Some(said)) = (own, Key::of_said(w)) {
            return (t(said).to_string(), None);
        }
        if own.is_none() && w.trim_start().starts_with('{') {
            if let Some(face) = galeed::json::read_open(w.as_bytes()) {
                let says = crate::publish::says_of(&face);
                if says != *w && !says.trim_start().starts_with('{') {
                    return refusal_parts(&Refusal::named(says));
                }
            }
        }
        if own.is_none() {
            if let Some((head, tail)) = w.split_once(crate::lang::DETAIL_JOIN) {
                let mut rest: Vec<&str> = tail.split(crate::lang::DETAIL_JOIN).collect();
                let inner = WRAPPERS.contains(&head).then(|| rest.iter().position(|n| crate::actions::refusal_key(n).is_some())).flatten().map(|i| rest.remove(i));
                let named = inner.unwrap_or(head);
                let first = match crate::actions::refusal_key(named) {
                    Some(k) if crate::lang::slots_of(t(k)).is_ok_and(|s| s == [0]) => match rest.iter().position(|d| d.parse::<u64>().is_ok()) {
                        Some(i) => crate::lang::fill1(k, rest.remove(i)),
                        None => refusal_sentence(&Refusal::named(named.to_string())),
                    },
                    _ => refusal_sentence(&Refusal::named(named.to_string())),
                };
                let chain = rest.iter().find_map(|d| d.split_once('=').filter(|(k, _)| k.trim() == galeed_cli::names::K_CHAIN).and_then(|(_, v)| v.trim().parse::<u64>().ok()));
                let words: Vec<String> = if HOLDER_DETAIL.contains(&named) { rest.iter().map(|d| d.to_string()).collect() } else { rest.iter().filter_map(|d| detail_said_on(d, chain)).collect() };
                return (first, (!words.is_empty()).then(|| words.join(t(Key::RefusalDetailJoin))));
            }
        }
    }
    if let Refusal::Fault(f) = r {
        if let Some(k) = f.which().map(crate::desk_fault::Known::sentence).filter(|k| *k != Key::RefusalOther) {
            let tail = f.tail().trim();
            return (t(k).to_string(), (!tail.is_empty() && tail != f.name()).then(|| tail.to_string()));
        }
    }
    let key = r.key();
    match r.count() {
        Some(n) => (crate::lang::fill1(key, &n.to_string()), None),
        None => (t(key).to_string(), None),
    }
}

pub fn said(name: &str) -> String {
    Key::of_said(name).map_or_else(|| refusal_sentence(&Refusal::named(name.to_string())), |k| t(k).to_string())
}

pub fn carried_name(r: &Refusal) -> Option<String> {
    let name = r.name();
    let mut parts = name.split(crate::lang::DETAIL_JOIN);
    let head = parts.next()?;
    WRAPPERS.contains(&head).then(|| parts.find(|n| crate::actions::refusal_key(n).is_some()).map(str::to_string)).flatten()
}

pub const WRAPPERS: [&str; 4] = [galeed_cli::names::R_SUCCESSION_REFUSED, galeed_cli::names::R_PANEL, galeed_cli::names::R_CONFLICT, galeed_cli::names::R_NOT_DECLARED];

pub fn member(k: Option<Key>) -> &'static str {
    t(k.unwrap_or(Key::CheckTokenOther))
}

pub fn said_in(k: Option<Key>, name: &str) -> String {
    k.map_or_else(|| said(name), |k| t(k).to_string())
}

pub fn refusal_details(r: &Refusal) -> String {
    match refusal_parts(r).1 {
        Some(words) if !words.is_empty() => crate::lang::two_lines(words, r.name()),
        _ => r.name(),
    }
}

pub(crate) fn detail_words(d: &str) -> String {
    detail_said(d).unwrap_or_default()
}

const HOLDER_DETAIL: [&str; 1] = [crate::state::GREY_OTHER_WINDOW];

pub(crate) fn detail_said(d: &str) -> Option<String> {
    detail_said_on(d, None)
}

fn detail_said_on(d: &str, chain: Option<u64>) -> Option<String> {
    if let Some(who) = crate::lang::who_of_detail(d) {
        let n_said: Vec<String> = who.iter().map(|(n, said)| crate::lang::filln(Key::RefusalWhoEndpoint, &[&n.to_string(), said])).collect();
        return Some(n_said.join(t(Key::RefusalDetailJoin)));
    }
    if let Some((k, v)) = d.split_once('=') {
        let wei = v.trim().parse::<u128>().ok()?;
        return match k.trim() {
            k if k == galeed_cli::names::K_NEED => Some(crate::lang::fill1(Key::RefusalDetailNeed, &crate::own::gas_said(chain, &crate::window::common::eth_cap(wei)))),
            k if k == galeed_cli::names::K_HAVE => Some(crate::lang::fill1(Key::RefusalDetailHave, &crate::own::gas_said(chain, &crate::window::common::eth_held(wei)))),
            _ => None,
        };
    }
    let chain = || crate::desk_chainx::Known::of_key(d).map(|k| k.sentence());
    if let Some(k) = Key::of_said(d).or_else(|| crate::actions::refusal_key(d)).or_else(chain).or_else(|| Key::of_name(d)) {
        return Some(t(k).to_string());
    }
    let hex = d.strip_prefix("0x").is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()));
    (hex || (!d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))).then(|| d.to_string())
}

pub fn stuck_why(face: &galeed::json::Value) -> String {
    let offer = face.get(galeed_cli::names::K_RESEND).and_then(|r| r.get(galeed_cli::names::K_OFFER)).and_then(galeed::json::Value::as_str).unwrap_or_default();
    match Key::of_stuck_offer(offer) {
        Some(k) if !offer.is_empty() => t(k).to_string(),
        _ if offer.is_empty() => refusal_sentence(&crate::actions::Refusal::named(crate::publish::says_of(face))),
        _ => refusal_sentence(&crate::actions::Refusal::named(crate::lang::with_detail(&crate::publish::says_of(face), offer))),
    }
}

pub use crate::desk_action::R_UNREADABLE;
pub const R_EXPORT_UNWRITABLE: &str = "export-unwritable";


pub fn or_say<T>(ui: &mut egui::Ui, r: Result<T, String>) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            fault(ui, &refusal_sentence(&Refusal::named(e.clone())), "", &e);
            None
        }
    }
}

pub fn unread_or(read: bool, none: Key) -> &'static str {
    t(if read { none } else { Key::SetNotRead })
}

pub fn roster_draft_line(ui: &mut egui::Ui, s: &Shell) -> bool {
    if s.roster.draft.is_none() && s.roster.unreadable {
        fault(ui, t(Key::RefusalRosterDraft), "", "roster.draft.unreadable");
    }
    s.roster.draft.is_some()
}

pub fn hint(ui: &mut egui::Ui, s: &Shell, fallback: Key) {
    match &s.gate_said {
        Some(g) if s.locked() => galeed_ui::states::note_box(ui, &refusal_sentence(&g.0)),
        _ => {
            galeed_ui::paint::text(ui, &t(fallback), galeed_ui::tokens::Type::Small, c(C::Ink2));
        }
    }
}

pub fn link(ui: &mut egui::Ui, s: &str) -> egui::Response {
    let resp = ui.add(egui::Label::new(egui::RichText::new(s).font(galeed_ui::tokens::Type::Small.font()).color(c(C::Accent))).sense(egui::Sense::click()));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn field(ui: &mut egui::Ui, value: &mut String, placeholder: &str) -> egui::Response {
    galeed_ui::input::line(ui, value, placeholder)
}

pub fn path_row(ui: &mut egui::Ui, label: &str, path: &str, key_label: &str, none: &str) -> (bool, egui::Id) {
    let mut hit = false;
    let mut who = ui.id();
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, galeed_ui::tokens::KEY_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S3;
        if !label.is_empty() {
            let (r, _) = ui.allocate_exact_size(egui::vec2(galeed_ui::tokens::LABEL_W - 4.0, galeed_ui::tokens::KEY_H), egui::Sense::hover());
            galeed_ui::paint::at(ui.painter(), ui, egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, label, galeed_ui::tokens::Type::Note, c(C::Ink2), r.width());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = crate::window::desk::keys::key(ui, key_label, galeed_ui::button::Role::Secondary, true);
            hit = r.clicked();
            who = r.id;
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| chosen_name(ui, path, none));
        });
    });
    (hit, who)
}

pub fn pick_path(ui: &mut egui::Ui, slot: &mut String, kind: crate::platform::Pick) -> bool {
    pick_path_or(ui, slot, kind, t(Key::PickNone))
}

pub fn pick_path_or(ui: &mut egui::Ui, slot: &mut String, kind: crate::platform::Pick, none: &str) -> bool {
    let key = match kind {
        crate::platform::Pick::File => t(Key::PickFile),
        crate::platform::Pick::Folder => t(Key::PickFolder),
        crate::platform::Pick::FileOrFolder => t(Key::KitPickOpen),
    };
    let (hit, who) = path_row(ui, "", slot, key, none);
    if clear_key(ui, slot) {
        return true;
    }
    match crate::window::desk::common::pick_at(ui.ctx(), who, hit.then_some(kind)) {
        Some(got) => {
            *slot = got;
            true
        }
        None => false,
    }
}

pub fn pick_field(ui: &mut egui::Ui, label: &str, slot: &mut String, kind: crate::platform::Pick) -> bool {
    crate::window::desk::common::field(ui, label, None, |ui| pick_path(ui, slot, kind))
}

pub fn pick_field_or(ui: &mut egui::Ui, label: &str, slot: &mut String, kind: crate::platform::Pick, none: &str) -> bool {
    crate::window::desk::common::field(ui, label, Some(t(Key::CommonOptional)), |ui| pick_path_or(ui, slot, kind, none))
}

pub fn pick_any(ui: &mut egui::Ui, slot: &mut String) -> bool {
    let mut kind = None;
    let mut cleared = false;
    let mut who = ui.id();
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, galeed_ui::tokens::KEY_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = galeed_ui::tokens::S2;
        let r = crate::window::desk::keys::key(ui, t(Key::PickFolder), galeed_ui::button::Role::Secondary, true);
        who = r.id;
        if r.clicked() {
            kind = Some(crate::platform::Pick::Folder);
        }
        if crate::window::desk::keys::key(ui, t(Key::PickFile), galeed_ui::button::Role::Secondary, true).clicked() {
            kind = Some(crate::platform::Pick::File);
        }
        if clear_key(ui, slot) {
            kind = None;
            cleared = true;
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| chosen_name(ui, slot, t(Key::PickNone)));
    });
    if cleared {
        return true;
    }
    match crate::window::desk::common::pick_at(ui.ctx(), who, kind) {
        Some(got) => {
            *slot = got;
            true
        }
        None => false,
    }
}

fn clear_key(ui: &mut egui::Ui, slot: &mut String) -> bool {
    if slot.trim().is_empty() {
        return false;
    }
    let hit = crate::window::desk::keys::key(ui, t(Key::PickClear), galeed_ui::button::Role::Secondary, true).clicked();
    if hit {
        slot.clear();
    }
    hit
}

pub fn pick_inline(ui: &mut egui::Ui, slot: &mut String, kind: crate::platform::Pick, none: &str) -> bool {
    let r = crate::window::desk::keys::key(ui, crate::window::common::pick_label(kind), galeed_ui::button::Role::Secondary, true);
    if clear_key(ui, slot) {
        return true;
    }
    chosen_name(ui, slot, none);
    match crate::window::desk::common::pick_at(ui.ctx(), r.id, r.clicked().then_some(kind)) {
        Some(got) => {
            *slot = got;
            true
        }
        None => false,
    }
}

fn chosen_name(ui: &mut egui::Ui, path: &str, none: &str) {
    let at = path.trim();
    let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
    let room = if rtl {
        let (shown, ty) = if at.is_empty() { (none.to_string(), galeed_ui::tokens::Type::Body) } else { (galeed_ui::width::file_name(at), galeed_ui::tokens::Type::Mono) };
        let need = ui.painter().layout_no_wrap(shown, ty.font(), c(C::Ink2)).size().x;
        need.min(ui.available_width() * 0.6).max(0.0)
    } else {
        ui.available_width().max(0.0)
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(room, galeed_ui::tokens::KEY_H), egui::Sense::hover());
    let align = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let x = if align == egui::Align2::RIGHT_CENTER { rect.right() } else { rect.left() };
    if at.is_empty() {
        galeed_ui::paint::at(ui.painter(), ui, egui::pos2(x, rect.center().y), align, none, galeed_ui::tokens::Type::Body, c(C::Ink3), room);
    } else {
        let name = galeed_ui::width::file_name(at);
        galeed_ui::paint::at(ui.painter(), ui, egui::pos2(x, rect.center().y), align, &name, galeed_ui::tokens::Type::Mono, c(C::Ink2), room);
        galeed_ui::layer::tip(resp, at);
    }
}

pub fn secret_field(ui: &mut egui::Ui, value: &mut crate::state::Secret, placeholder: &str) -> egui::Response {
    galeed_ui::input::secret_line(ui, value, placeholder)
}

pub fn two(ui: &mut egui::Ui, left: &str, right: &str, right_on: bool) -> Option<bool> {
    crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, left, true), (galeed_ui::button::Role::Primary, right, right_on)]).map(|i| i == 1)
}


pub fn kit_mark(ui: &mut egui::Ui, r: &crate::zikaron::Read, lead: Option<&str>) {
    let (line, notes) = crate::zikaron::mark_words(r);
    let line = lead.map_or_else(|| line.clone(), |l| crate::lang::with_detail(l, &line));
    let mut lines: Vec<(&str, C)> = vec![(line.as_str(), C::Ink2)];
    lines.extend(notes.iter().map(|n| (n.as_str(), C::Ink3)));
    note_cell(ui, &lines);
}

pub const NOTE_LEAST: f32 = galeed_ui::tokens::ROW_H - 20.0;

pub fn note_row(ui: &mut egui::Ui, s: &str) {
    note_cell(ui, &[(s, C::Ink2)]);
}

pub fn note_cell(ui: &mut egui::Ui, lines: &[(&str, C)]) {
    let room = ui.available_width().max(0.0);
    let galleys: Vec<std::sync::Arc<egui::Galley>> = lines
        .iter()
        .map(|(s, ink)| egui::WidgetText::from(egui::RichText::new(*s).font(galeed_ui::tokens::Type::Body.font()).color(c(*ink)).line_height(Some(galeed_ui::tokens::Type::Body.line()))).into_galley(ui, Some(egui::TextWrapMode::Wrap), room, egui::FontSelection::Default))
        .collect();
    let words: f32 = galleys.iter().map(|g| g.size().y).sum();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(room, words.max(NOTE_LEAST)), egui::Sense::hover());
    let mut y = rect.center().y - words / 2.0;
    for g in galleys {
        let h = g.size().y;
        ui.painter().galley(egui::pos2(rect.left(), y), g, c(C::Ink2));
        y += h;
    }
}

pub fn gone(ui: &mut egui::Ui) {
    galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::NavGone));
}

pub fn check_state_word(state: &str) -> String {
    t(Key::of_check_state(state).unwrap_or(Key::CheckTokenOther)).to_string()
}

pub fn check_token_words(token: &str) -> String {
    token
        .split(" · ")
        .filter(|x| !x.trim().is_empty())
        .map(|x| {
            let base = x.split(':').next().unwrap_or_default().trim();
            t(Key::of_check_token(base).unwrap_or(Key::CheckTokenOther)).to_string()
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk.rs"]
mod onchain_tests;

#[cfg(test)]
mod refusal_word_tests {
    #[test]
    fn a_named_refusal_is_never_not_done() {
        use crate::lang::{t, Key};
        for c in galeed_store::codes::Code::ALL.iter().filter(|c| Key::of_store_code(c.as_str()).is_some()) {
            let (head, _) = super::refusal_parts(&crate::actions::Refusal::named(c.as_str().to_string()));
            assert_ne!(head, t(Key::RefusalOther), "{}", c.as_str());
        }
        let held = crate::actions::Refusal::named(crate::lang::with_detail(crate::state::GREY_OTHER_WINDOW, "pid 24625"));
        let (head, detail) = super::refusal_parts(&held);
        assert_eq!(head, t(Key::BannerPenOtherWindow));
        assert!(detail.is_some_and(|d| d.contains("pid 24625")), "who holds it, said");
        assert_eq!(held.spelled(), format!("refusal.{}", crate::state::GREY_OTHER_WINDOW), "the answer keeps the refusal's name");
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_flow_tests.rs"]
mod desk_flow_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_search_cols_tests.rs"]
mod search_cols_tests;
