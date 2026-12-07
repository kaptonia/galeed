use galeed_ui::palette::{c, C};
use crate::lang::{t, Key};
use crate::state::Shell;
use crate::ledger::Lamp;
use galeed_ui::own::table::{Cell, Col};

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    if s.seat == crate::state::SEATS[0] && s.key().is_some() {
        return judge(ui, s);
    }
    home(ui, s);
}

fn judge(ui: &mut egui::Ui, s: &mut Shell) {
    use crate::lang::fill1;
    use crate::state::Page;
    
    if super::head(ui, s, &[t(Key::GuildRefresh)]) == Some(0) {
        crate::window::desk::cases::read_chain_then(s, Some(ui.ctx()), true, None);
    }
    if s.ledger.is_none() {
        s.read_ledger();
    }
    if s.draft.is_none() {
        s.read_studio();
    }
    let read = s.cases_read;
    crate::window::desk::cases::say_chain(ui, s);
    if crate::window::desk::cases::no_ledger_banner(ui, s) {
        return;
    }
    let rows: Vec<crate::ledger::Row> = s.ledger.as_ref().and_then(|r| r.rows().ok().map(<[_]>::to_vec)).unwrap_or_default();
    let on_chain = crate::ledger::on_chain(&rows, s.chain_checked());
    let to_rule = s.seats.iter().enumerate().filter(|(i, seat)| crate::window::desk::verdicts::to_rule(s, *i, seat)).count();
    if s.account().is_some() && !s.exit_state().behind.is_empty() {
        if galeed_ui::own::statecard::statecard(ui, "home.retrieve", galeed_ui::own::statecard::CardState::Pending, t(Key::HomeRetrieve), "", t(Key::HomeRetrieveBody)) {
            crate::window::desk::open_section(s, crate::window::desk::settings::SECTION_DATA);
            return;
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if let Some(say) = crate::keybind::point(s).wanting() {
        if galeed_ui::own::statecard::statecard(ui, "home.binding", galeed_ui::own::statecard::CardState::Pending, t(Key::BindTitle), "", t(say)) {
            s.page = Page::Ledger;
            return;
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let mut go: Option<Page> = None;
    galeed_ui::card::grid2(ui, "home.58", 2, |ui, i| match i {
        0 => {
        let (state, big, sub) = match (read, to_rule) {
            (false, _) => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), t(Key::U4ChainUnread).to_string()),
            (true, 0) => (galeed_ui::own::statecard::CardState::Done, fill1(Key::HomeJudgeToRuleBig, &(0).to_string()), t(Key::VerdictToRuleNone).to_string()),
            (true, n) => (galeed_ui::own::statecard::CardState::Pending, fill1(Key::HomeJudgeToRuleBig, &(n).to_string()), String::new()),
        };
        if galeed_ui::own::statecard::statecard(ui, "home.judge.to-rule", state, t(Key::VerdictToRule), &big, &sub) {
            go = Some(Page::Verdicts);
        }
        }
        _ => {
        let (state, big, sub) = match on_chain {
            crate::ledger::OnChain::All => (galeed_ui::own::statecard::CardState::Done, fill1(Key::U3EntriesCount, "0"), t(Key::HomeJudgeAnchored)),
            crate::ledger::OnChain::Unchecked => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), t(Key::HomeChainUnchecked)),
            crate::ledger::OnChain::Waiting(n) => (galeed_ui::own::statecard::CardState::Pending, fill1(Key::U3EntriesCount, &n.to_string()), ""),
        };
        if galeed_ui::own::statecard::statecard(ui, "home.judge.unanchored", state, t(Key::ItemUnanchored), &big, sub) {
            go = Some(Page::Ledger);
        }
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let in_flight: Vec<(usize, String, String)> = s.seats.iter().enumerate().filter(|(_, x)| x.state_name == galeed_venue::seat::STATES[0] || x.disputed()).map(|(i, x)| (i, crate::window::desk::cases::parties_line(&labels, x), x.state_name.clone())).collect();
    let dash = || "—".to_string();
    let withdrawable = s.wallet_rows.iter().filter(|r| r.can_withdraw()).count();
    let quotes = s.quotes_in_force().map_or_else(dash, |n| n.to_string());
    galeed_ui::card::grid3(ui, "home.82", 3, |ui, i| match i {
        0 => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::HomeJudgeInFlight), figure: &if read { in_flight.len().to_string() } else { dash() }, mark: None, figure_colour: None, sub: "", mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Cases);
        }
        }
        1 => {
        let big = if s.wallet_rows.is_empty() { dash() } else { withdrawable.to_string() };
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::HomeJudgeWithdrawable), figure: &big, mark: None, figure_colour: None, sub: "", mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Wallet);
        }
        }
        _ => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::HomeJudgeFees), figure: &quotes, mark: None, figure_colour: None, sub: "", mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Studio);
        }
        }
    });
    if let Some(g) = go {
        s.go(g);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::DispatchDeadlineAt)), Col::new(t(Key::ColAmount)), Col::new(t(Key::ColStage))];
    let table_rows: Vec<Vec<Cell>> = in_flight.iter().map(|(i, who, _)| {
        let x = &s.seats[*i];
        let deadline = if x.window_end == 0 { "—".to_string() } else { s.time_text(x.window_end) };
        let amount = { let a = crate::window::desk::cases::amount_line(s, x); Cell::Money(a.shown, a.whole) };
        let mark = if x.disputed() { galeed_ui::mark::Mark::Warn } else { galeed_ui::mark::Mark::Ok };
        vec![Cell::Text(who.clone()), Cell::Mono(deadline), amount, crate::window::desk::common::pill(mark, crate::window::desk::cases::state_word(x, s.now_on(s.seat_items.get(*i).map_or(0, |it| it.chain_id)))), Cell::Empty]
    }).collect();
    let empty = if read { t(Key::HomeJudgeCasesNone) } else { t(Key::U4ChainUnread) };
    let hit = crate::window::desk::common::section(ui, &fill1(Key::HomeJudgeCases, &(in_flight.len()).to_string()), "", |ui| galeed_ui::own::table::stacked(ui, "home.cases", &cols, &table_rows, true, true, empty));
    if let Some(k) = hit {
        crate::window::desk::cases::open_case(s, in_flight[k].0);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let recent: Vec<Vec<Cell>> = rows.iter().take(5).map(|r| {
        let mark = match r.lamp {
            Lamp::Ok => galeed_ui::mark::Mark::Ok,
            Lamp::Warn => galeed_ui::mark::Mark::Warn,
            _ => galeed_ui::mark::Mark::Todo,
        };
        vec![Cell::Seq(r.seq), Cell::Tag(crate::window::desk::ledger::kind_line(&r.kind)), Cell::Text(crate::window::desk::ledger::summary_line(r)), Cell::Lamp(mark, crate::window::desk::ledger::lamp_word(r.lamp).to_string())]
    }).collect();
    let rcols = [Col::new(""), Col::new(""), Col::new(""), Col::new("")];
    let foot = match on_chain {
        crate::ledger::OnChain::All => t(Key::HomeJudgeAnchored).to_string(),
        crate::ledger::OnChain::Unchecked => t(Key::HomeChainUnchecked).to_string(),
        crate::ledger::OnChain::Waiting(n) => fill1(Key::HomeJudgeRecentUnanchored, &n.to_string()),
    };
    let open = crate::window::desk::common::section(ui, t(Key::HomeJudgeRecent), &foot, |ui| galeed_ui::own::table::stacked(ui, "home.recent", &rcols, &recent, false, true, t(Key::LedgerEmpty)));
    if let Some(k) = open {
        let id = rows[k].entry_id.clone();
        s.go(Page::Ledger);
        s.push(crate::desk_nav::Frame::LedgerRow(id));
    }
}

fn home(ui: &mut egui::Ui, s: &mut Shell) {
    galeed_ui::paint::text(ui, Key::of_seat(s.seat).map_or(s.seat, t), galeed_ui::tokens::Type::Page, c(C::Ink));
    ui.add_space(galeed_ui::tokens::S3);
    let current = s.key().map(str::to_string);
    crate::window::desk::common::section(ui, t(Key::SettingsAddressCurrent), "", |ui| galeed_ui::card::card(ui, |ui| {
        match &current {
            Some(addr) => {
                ui.horizontal(|ui| {
                    galeed_ui::mark::mark(ui, crate::window::desk::common::mark_of(Lamp::Ok));
                    ui.add_space(6.0);
                    galeed_ui::paint::text(ui, &(crate::window::desk::rail::identity_name(s, Some(addr))), galeed_ui::tokens::Type::Body, c(C::Ink));
                });
                galeed_ui::fold::fold(ui, "home.key.details", t(Key::ToastDetail), |ui| {
                    galeed_ui::kv::kv(ui, &[(t(Key::IdAddress), galeed_ui::kv::Val::mono(addr))]);
                });
            }
            None => {
                galeed_ui::paint::text(ui, &t(Key::SetNoKey), galeed_ui::tokens::Type::Body, c(C::Ink2));
            }
        }
    }));
    if let Some(why) = s.machine.is_empty().then(crate::pen::machine_unsaved).flatten() {
        super::fault(ui, t(Key::HomeMachineUnsaved), "", &why);
    }
}
