use galeed_ui::palette::{c, C};
use crate::lang::{t, Key};
use crate::stage::Shelf;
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
    let whole = crate::deskcore::cases::whole(s);
    let none = |none: Key| t(crate::deskcore::cases::none_said(s, none));
    let (to_rule_none, cases_none) = (none(Key::VerdictToRuleNone), none(Key::HomeJudgeCasesNone));
    crate::window::desk::cases::say_chain(ui, s);
    if crate::window::desk::cases::no_ledger_banner(ui, s) {
        return;
    }
    let rows: Vec<crate::ledger::Row> = s.ledger.as_ref().and_then(|r| r.rows().ok().map(<[_]>::to_vec)).unwrap_or_default();
    let on_chain = s.ledger.as_ref().map_or(crate::ledger::OnChain::Unchecked, |read| crate::ledger::on_chain(read, s.chain_checked()));
    let to_rule = s.seats.iter().enumerate().filter(|(i, seat)| crate::window::desk::verdicts::awaits_ruling(s, *i, seat)).count();
    if s.account().is_some() && !s.exit_state().behind.is_empty() {
        if galeed_ui::own::statecard::statecard(ui, "home.retrieve", galeed_ui::own::statecard::CardState::Pending, t(Key::HomeRetrieve), "", t(Key::HomeRetrieveBody)) {
            crate::window::desk::open_section(s, crate::window::desk::settings::SECTION_DATA);
            return;
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let mut go: Option<Page> = None;
    let mut shelf: Option<Shelf> = None;
    galeed_ui::card::grid2(ui, "home.58", 2, |ui, i| match i {
        0 => {
        let (state, big, sub) = match (whole, to_rule) {
            (false, 0) => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), to_rule_none.to_string()),
            (true, 0) => (galeed_ui::own::statecard::CardState::Done, fill1(Key::HomeJudgeToRuleBig, &(0).to_string()), to_rule_none.to_string()),
            (_, n) => (galeed_ui::own::statecard::CardState::Pending, fill1(Key::HomeJudgeToRuleBig, &(n).to_string()), crate::deskcore::cases::short_said(s).to_string()),
        };
        if galeed_ui::own::statecard::statecard(ui, "home.judge.to-rule", state, t(Key::VerdictToRule), &big, &sub) {
            go = Some(Page::Verdicts);
        }
        }
        _ => {
        let confirming;
        let (state, big, sub) = match on_chain {
            crate::ledger::OnChain::All => (galeed_ui::own::statecard::CardState::Done, fill1(Key::U3EntriesCount, "0"), t(Key::HomeJudgeAnchored)),
            crate::ledger::OnChain::Unchecked => (galeed_ui::own::statecard::CardState::Pending, "—".to_string(), t(Key::HomeChainUnchecked)),
            crate::ledger::OnChain::Waiting(n) => (galeed_ui::own::statecard::CardState::Pending, fill1(Key::U3EntriesCount, &n.to_string()), ""),
            crate::ledger::OnChain::Confirming(n) => {
                confirming = crate::window::desk::ledger::confirming_words(n);
                (galeed_ui::own::statecard::CardState::Pending, fill1(Key::U3EntriesCount, "0"), confirming.as_str())
            }
        };
        if galeed_ui::own::statecard::statecard(ui, "home.judge.unanchored", state, t(Key::ItemUnanchored), &big, sub) {
            go = Some(Page::Ledger);
        }
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let names = crate::window::desk::cases::CaseNames::of(s, &labels);
    let on = |shelf: Shelf| (0..s.seats.len()).filter(|i| s.stage_at(*i).shelf() == shelf).collect::<Vec<usize>>();
    let (in_hand, offers) = (on(Shelf::InHand), on(Shelf::Offers));
    let cases = crate::case_seats::count(in_hand.iter().map(|i| crate::case_seats::case_of(s, *i)));
    let first = if in_hand.is_empty() && !offers.is_empty() { Shelf::Offers } else { Shelf::InHand };
    let (tile, count) = if first == Shelf::Offers { (Key::WatchGroupOffers, offers.len()) } else { (Key::HomeJudgeInFlight, cases) };
    let offers_said = format!("{} {}", t(Key::WatchGroupOffers), offers.len());
    let cases_title = match (cases, offers.len()) {
        (0, n) if n > 0 => offers_said,
        (0, 0) if !whole => fill1(Key::HomeJudgeCases, "\u{2014}"),
        (n, 0) => fill1(Key::HomeJudgeCases, &n.to_string()),
        (n, _) => format!("{} · {offers_said}", fill1(Key::HomeJudgeCases, &n.to_string())),
    };
    let open: Vec<usize> = in_hand.into_iter().chain(offers).collect();
    let dash = || "—".to_string();
    let withdrawable = s.wallet_rows.iter().filter(|r| r.can_withdraw()).count();
    let quotes = s.quotes_in_force().map_or_else(dash, |n| n.to_string());
    galeed_ui::card::grid3(ui, "home.82", 3, |ui, i| match i {
        0 => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(tile), figure: &if whole || count > 0 { count.to_string() } else { dash() }, mark: None, figure_colour: None, sub: if count > 0 { crate::deskcore::cases::short_said(s) } else { "" }, mono_figure: false, clickable: true }).clicked() {
            shelf = Some(first);
            go = Some(Page::Cases);
        }
        }
        1 => {
        let big = if s.wallet_rows.is_empty() { dash() } else { withdrawable.to_string() };
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::HomeJudgeWithdrawable), figure: &big, mark: None, figure_colour: None, sub: if s.wallet_rows.is_empty() || (s.wallet_off.is_empty() && s.wallet_says.is_none() && !crate::deskcore::cases::not_all_read(s)) { "" } else { t(Key::ReadShort) }, mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Wallet);
        }
        }
        _ => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::HomeJudgeFees), figure: &quotes, mark: None, figure_colour: None, sub: "", mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Studio);
        }
        }
    });
    if let Some(i) = shelf.and_then(|f| Shelf::ALL.iter().position(|x| *x == f)) {
        s.cases_filter = i;
    }
    if let Some(g) = go {
        s.go(g);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let amounts = crate::window::desk::cases::Amounts::over(open.iter().map(|i| (s.seats[*i].code.as_str(), s.seats[*i].rungs)));
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::DispatchDeadlineAt)), Col::new(amounts.head()), Col::new(t(Key::ColStage))];
    let table_rows: Vec<Vec<Cell>> = open.iter().map(|i| {
        let x = &s.seats[*i];
        let deadline = if x.window_end == 0 { "—".to_string() } else { s.time_text(x.window_end) };
        let amount = amounts.cell(crate::window::desk::cases::amount_line(s, s.seat_items.get(*i).map_or(0, |it| it.chain_id), x), &x.code, x.rungs);
        let (tone, state) = crate::window::desk::cases::state_said(x, s.stage_at(*i));
        vec![names.cell(*i), Cell::Mono(deadline), amount, Cell::Pill(tone, state), Cell::Empty]
    }).collect();
    let empty = cases_none;
    let hit = crate::window::desk::common::section(ui, &cases_title, "", |ui| galeed_ui::own::table::stacked(ui, "home.cases", &cols, &table_rows, true, true, empty));
    if let Some(k) = hit {
        crate::window::desk::cases::open_case(s, open[k]);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let recent: Vec<Vec<Cell>> = rows.iter().take(5).map(|r| {
        let mark = match r.lamp {
            Lamp::Ok => galeed_ui::mark::Mark::Ok,
            Lamp::Warn => galeed_ui::mark::Mark::Warn,
            _ => galeed_ui::mark::Mark::Todo,
        };
        vec![Cell::Seq(r.seq), Cell::Tag(crate::window::desk::ledger::kind_line(&r.kind)), Cell::Text(crate::window::desk::ledger::summary_line(r)), Cell::Lamp(mark, crate::window::desk::ledger::lamp_of(r).to_string())]
    }).collect();
    let rcols = [Col::new(""), Col::new(""), Col::new(""), Col::new("")];
    let foot = match on_chain {
        crate::ledger::OnChain::All => t(Key::HomeJudgeAnchored).to_string(),
        crate::ledger::OnChain::Unchecked => t(Key::HomeChainUnchecked).to_string(),
        crate::ledger::OnChain::Waiting(n) => fill1(Key::HomeJudgeRecentUnanchored, &n.to_string()),
        crate::ledger::OnChain::Confirming(n) => crate::window::desk::ledger::confirming_words(n),
    };
    let entry = crate::window::desk::common::section(ui, t(Key::HomeJudgeRecent), &foot, |ui| galeed_ui::own::table::stacked(ui, "home.recent", &rcols, &recent, false, true, t(Key::LedgerEmpty)));
    if let Some(k) = entry {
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
                    crate::window::desk::kv(ui, &[(t(Key::IdAddress), galeed_ui::kv::Val::mono(addr))]);
                });
            }
            None => {
                galeed_ui::paint::text(ui, &t(Key::SetNoKey), galeed_ui::tokens::Type::Body, c(C::Ink2));
            }
        }
    }));
    if let Some(why) = s.machine.is_empty().then(crate::pen::machine_unsaved).flatten() {
        super::fault(ui, super::Unread::headed(Key::HomeMachineUnsaved, &crate::actions::Refusal::named(why)));
    }
}
