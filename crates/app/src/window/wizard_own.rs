use super::*;
use crate::own::OwnStep;
use galeed_ui::sheetparts as parts;

#[derive(Clone, PartialEq, Eq, Debug)]
enum LedgerWay {
    Continue(String),
    Accede(String),
    Taken,
    Reading,
    Fresh { unread: bool },
}

impl LedgerWay {
    fn waits_for(&self) -> Option<Key> {
        matches!(self, LedgerWay::Reading).then_some(Key::WizBookReading)
    }
}

impl Win {
    fn book_row(&mut self, ui: &mut egui::Ui, f: &mut galeed_ui::card::Form, way: &LedgerWay) {
        let on = || crate::own::chain_in(Some(&self.shell.settings), self.shell.desk.line_first().chain_id);
        if let Some(k) = way.waits_for() {
            let _ = f.info(ui, t(k), card::Show::Mark(Mark::Busy, &on()));
        } else if *way == (LedgerWay::Fresh { unread: true }) {
            let title = crate::lang::with_detail(t(Key::WizBookUnread), on());
            if f.act(ui, &title, "", key::Key::new(t(Key::U3Retry), Role::Secondary)).clicked() {
                self.shell.desk.declared = None;
            }
        }
    }

    fn ledger_way(&mut self) -> LedgerWay {
        if let Some(home) = crate::window::desk_window::continued_ledger(&self.shell) {
            return LedgerWay::Continue(home);
        }
        match crate::window::desk_window::standing_now(&mut self.shell) {
            None if self.shell.anchor.is_some() => LedgerWay::Reading,
            None | Some(Ok(crate::moves::Standing::Outside)) => LedgerWay::Fresh { unread: false },
            Some(Ok(crate::moves::Standing::Awaited { holder })) => LedgerWay::Accede(holder),
            Some(Ok(crate::moves::Standing::Current { .. })) => LedgerWay::Taken,
            Some(Err(_)) => LedgerWay::Fresh { unread: true },
        }
    }

    fn take_up_from(&mut self, holder: String, now: f64) {
        self.wizard_exit(now);
        crate::window::desk::settings::rotate_key(&mut self.shell.desk);
        self.shell.desk.accede_holder = holder;
    }

    pub(super) fn own_wiz_card(&mut self, ui: &mut egui::Ui, st: &mut fields::Stack, o: OwnStep, now: f64) {
        match o {
            OwnStep::Seat if self.ux.wiz_own_page => {
                let tabs = self.wiz_tabs();
                let tab = self.ux.wiz_tab.min(tabs.len() - 1);
                let checking = self.own_chain_checking();
                let trouble = self.ux.wiz_trouble.clone();
                let o = self.chain_cells(ui, super::chainpages::CellsAt::Wizard, &tabs.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>(), tab, checking, trouble.as_ref());
                if let Some(i) = o.tab {
                    self.ux.wiz_tab = i;
                    self.ux.wiz_trouble = None;
                    self.ux.wiz_empty.clear();
                    self.chain_cells_put(super::chainpages::CellsAt::Wizard, tabs.get(i).map(|(_, c)| c.clone()).unwrap_or_default());
                } else if o.changed {
                    self.ux.wiz_trouble = None;
                    self.ux.wiz_empty.clear();
                    self.ux.chain_seek = false;
                }
            }
            OwnStep::Seat => {
                galeed_ui::fields::rows(ui, |ui, f| {
                    for (role, says) in [(crate::roles::Role::Judge, Key::WizSeatJudgeSays), (crate::roles::Role::Guild, Key::WizSeatGuildSays), (crate::roles::Role::Verifier, Key::WizSeatVerifierSays)] {
                        let on = self.shell.settings.role == role;
                        let (resp, _) = f.line(ui, None, role.label(), t(says), false, false, c(C::Ink), |ui| parts::radio(ui, &format!("wiz-seat-{}", role.as_str()), on));
                        let hit = ui.interact(resp.rect, egui::Id::new(("wiz-seat", role.as_str())), egui::Sense::click());
                        if hit.clicked() {
                            self.shell.settings.role = role;
                            if let Some(from) = self.ux.wiz_from.as_mut().filter(|_| self.shell.identities.as_ref().is_none_or(|r| r.rows.is_empty())) {
                                from.0 = role;
                            }
                        }
                        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
                fields::name(ui, t(Key::SetChain), None);
                let picked = self.own_network_pick();
                let test = crate::deploy::is_test_row(&picked);
                let rows = [t(Key::DeployMainnet).to_string(), t(Key::U3Custom).to_string()];
                let at = usize::from(picked == crate::deploy::CUSTOM);
                match self.chain_pick(ui, &rows, at, test) {
                    Some(super::chainpages::PickHit::Row(i)) => {
                        self.ux.wiz_network = Some(if i == 1 { crate::deploy::CUSTOM.to_string() } else { crate::deploy::DEFAULT.to_string() });
                    }
                    Some(super::chainpages::PickHit::Test(on)) => {
                        let name = if on { crate::deploy::test_row().map_or(crate::deploy::DEFAULT, |d| d.name) } else { crate::deploy::DEFAULT };
                        self.ux.wiz_network = Some(name.to_string());
                    }
                    None => {}
                }
                if test {
                    paint::text(ui, t(Key::WizTestSays), Type::Note, c(C::Ink2));
                }
            }
            OwnStep::Genesis if self.shell.settings.role == crate::roles::Role::Judge => {
                let way = self.ledger_way();
                if way.waits_for().is_some() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
                if matches!(way, LedgerWay::Fresh { .. } | LedgerWay::Reading) {
                    match self.marked_title() {
                        Some(title) => paint::text(ui, &title, Type::Body, c(C::Ink2)),
                        None => st.field(ui, t(Key::CfWhat), Some(t(Key::U3Optional)), None, |ui, w| fields::line(ui, &mut self.ux.wiz_statement, t(Key::StatementHint), w, fields::Look::default())),
                    };
                }
                let mut pressed: Option<LedgerWay> = None;
                let mut adopt = false;
                galeed_ui::fields::rows(ui, |ui, f| match &way {
                    LedgerWay::Continue(_) | LedgerWay::Accede(_) => {
                        if f.go(ui, t(Key::WizContinueLedger), "", true, "").clicked() {
                            pressed = Some(way.clone());
                        }
                    }
                    LedgerWay::Taken => {}
                    LedgerWay::Reading | LedgerWay::Fresh { .. } => {
                        self.book_row(ui, f, &way);
                        let waits = way.waits_for();
                        adopt = f.go(ui, t(Key::AdoptGroup), "", self.shell.home.is_some() && waits.is_none(), waits.map_or("", t)).clicked();
                    }
                });
                match pressed {
                    Some(LedgerWay::Continue(home)) => {
                        let _ = self.act(Action::OpenHome { root: home }, now);
                    }
                    Some(LedgerWay::Accede(holder)) => self.take_up_from(holder, now),
                    _ => {}
                }
                self.stage_line(ui, crate::task::Kind::Genesis);
                if adopt {
                    self.ux.dir_sheet = Some(settings::DirSheet::Adopt);
                }
            }
            OwnStep::Genesis => {
                let way = self.ledger_way();
                if let LedgerWay::Accede(holder) = way {
                    let mut take = false;
                    galeed_ui::fields::rows(ui, |ui, f| take = f.go(ui, t(Key::SettingsRotateFaceTake), "", true, "").clicked());
                    if take {
                        self.take_up_from(holder, now);
                    }
                    return;
                }
                paint::text(ui, t(Key::WizOpenSeatSays), Type::Note, c(C::Ink2));
                if way.waits_for().is_some() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
                if way.waits_for().is_some() || way == (LedgerWay::Fresh { unread: true }) {
                    galeed_ui::fields::rows(ui, |ui, f| self.book_row(ui, f, &way));
                }
            }
            OwnStep::Gas => self.gas_step_card(ui),
        }
    }

    pub(super) fn own_wiz_keys(&mut self, ui: &mut egui::Ui, o: OwnStep) -> (Option<Action>, bool) {
        match o {
            OwnStep::Seat if self.ux.wiz_own_page => {
                let checking = self.own_chain_checking();
                let failed = self.chain_marks(super::chainpages::CellsAt::Wizard).is_some_and(|m| m.iter().any(Option::is_some));
                if self.long_key(ui, t(Key::WizardNext), Role::Primary, crate::chainpages::may_next(failed, checking), crate::task::Kind::ChainCheck) {
                    self.ux.chain_seek = true;
                    let empty = self.own_chain_wanted(&self.typed.wiz_cells);
                    if !empty.is_empty() {
                        self.ux.wiz_empty = empty;
                        return (None, false);
                    }
                    let a = self.own_chain_write(&self.typed.wiz_cells, self.ux.wiz_index_cleared);
                    match self.act(a, self.ux.now) {
                        Applied::Started(_) => self.ux.wiz_asked = true,
                        Applied::Trouble(f) => self.ux.wiz_trouble = Some(f),
                        _ => {}
                    }
                }
                (None, false)
            }
            OwnStep::Seat => {
                if page::Page::new().primary(ui, t(Key::WizardNext)).1.clicked() {
                    if self.own_network_pick() == crate::deploy::CUSTOM {
                        self.shell.desk.seat_choice = Some(self.shell.settings.role);
                        self.wiz_custom_open();
                        return (None, false);
                    }
                    self.shell.desk.seat_picked = true;
                    self.shell.desk.seat_choice = Some(self.shell.settings.role);
                    let name = self.own_network_pick();
                    self.ux.wiz_network = Some(name.clone());
                    let asked = (self.shell.machine.network.as_deref() != Some(name.as_str())).then_some(Action::ChooseNetwork { name });
                    return (asked, true);
                }
                (None, false)
            }
            OwnStep::Genesis => {
                if self.marked_title().is_some() {
                    if page::Guide::key(ui, t(Key::DoFetchLedger), true).clicked() {
                        self.ux.wizard = None;
                        self.go(Place::Settings(crate::nav::Section::Data), self.ux.now);
                    }
                    return (None, false);
                }
                let role = self.shell.settings.role;
                let way = self.ledger_way();
                let fresh = matches!(way, LedgerWay::Fresh { .. }) || (matches!(way, LedgerWay::Taken) && role != crate::roles::Role::Judge);
                let asking = self.shell.tasks.in_flight(crate::task::Kind::Genesis);
                if page::Guide::key(ui, t(crate::nav::Step::Genesis.title_for(role)), self.shell.home.is_some() && fresh && !asking).clicked() {
                    self.ux.confirm_genesis = true;
                }
                (None, false)
            }
            OwnStep::Gas => (self.gas_step_key(ui), false),
        }
    }

    pub(super) fn own_wiz_next(&self, o: OwnStep) -> (Option<Action>, bool) {
        let _ = o;
        (None, true)
    }

    pub(super) fn own_wiz_readable(&self, o: OwnStep) -> bool {
        o == OwnStep::Gas
    }

    pub(super) fn own_wiz_made(&self, o: OwnStep) -> Option<(Key, String)> {
        match o {
            OwnStep::Genesis => self.shell.home.as_ref().map(|h| (Key::CfWhere, h.root().display().to_string())),
            OwnStep::Seat | OwnStep::Gas => None,
        }
    }

    pub(super) fn own_wiz_turn(&mut self, ctx: &egui::Context, step: crate::nav::Step, done: bool, now: f64) -> bool {
        if step == crate::nav::Step::Seat && self.ux.wiz_own_page && self.ux.wiz_asked && !self.own_chain_checking() {
            let passed = self.own_chain_judged(&self.typed.wiz_cells).is_some_and(|v| v.iter().all(Option::is_none));
            self.ux.wiz_asked = false;
            if passed && matches!(self.shell.chain_saved, Some(Ok(()))) {
                self.ux.wiz_own_page = false;
                self.ux.wiz_network = Some(crate::deploy::CUSTOM.to_string());
                self.shell.desk.seat_picked = true;
                return true;
            }
        }
        self.gas_step_turn(ctx, step == crate::nav::Step::Gas, done, now)
    }

    fn wiz_tabs(&self) -> Vec<(String, Vec<String>)> {
        let mut tabs: Vec<(String, Vec<String>)> = crate::deploy::of_kind(crate::deploy::Kind::Preset).map(|d| (t(d.label).to_string(), crate::own::preset_cells(d))).collect();
        let blank = crate::chainpages::blank(&self.own_chain_contracts().into_iter().map(|(_, a)| a).collect::<Vec<_>>());
        tabs.push((t(Key::WizFillIn).to_string(), blank));
        tabs
    }

    fn wiz_custom_open(&mut self) {
        let tabs = self.wiz_tabs();
        self.ux.wiz_own_page = true;
        self.ux.wiz_asked = false;
        self.ux.wiz_trouble = None;
        self.ux.wiz_empty.clear();
        self.ux.wiz_tab = tabs.len() - 1;
        self.chain_cells_put(super::chainpages::CellsAt::Wizard, tabs.last().map(|(_, c)| c.clone()).unwrap_or_default());
    }

    pub(super) fn genesis_sheet(&mut self, ctx: &egui::Context, now: f64) {
        if !self.ux.confirm_genesis {
            return;
        }
        let root = self.shell.home.as_ref().map(|h| h.root().display().to_string()).unwrap_or_default();
        let seat = self.shell.settings.role;
        let judge = seat == crate::roles::Role::Judge;
        let title = t(crate::nav::Step::Genesis.title_for(seat));
        let said = if !judge {
            seat.label().to_string()
        } else if self.ux.wiz_statement.trim().is_empty() {
            t(Key::CfBlank).to_string()
        } else {
            self.ux.wiz_statement.clone()
        };
        let (mut go, mut close) = (false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("create-ledger", tk::SHEET_W),
            self,
            |ui, _me| {
                sheet::title(ui, if judge { t(Key::WizGenesisTitle) } else { title }, "");
                let what = if judge { Key::CfWhat } else { Key::WizardStepSeat };
                kv::kv(ui, &[(t(what), Val::text(said.clone())), (t(Key::CfCost), Val::text(t(Key::CfCostLocal)))]);
                states::note_box(ui, t(if judge { Key::CfGenesisNote } else { Key::CfOpenSeatNote }));
                details(ui, "create-ledger-details", &[(t(Key::CfWhere), Val::mono(root.clone()))]);
            },
            |ui, _me| {
                go = page::Pen::new().press(ui, if judge { t(Key::WizGenesisTitle) } else { title }, true).clicked();
                close = foot_cancel(ui, true);
            },
        );
        if close || out.esc {
            self.ux.confirm_genesis = false;
        } else if go {
            self.ux.confirm_genesis = false;
            if judge {
                self.act(Action::Genesis { statement: self.ux.wiz_statement.clone() }, now);
            } else if let Err(r) = self.shell.desk.open_unsigned_now() {
                self.shell.desk.fail(r);
            }
        }
    }
}

pub fn finished_words(desk: &crate::state::Shell, open_seat: bool) -> Key {
    let role = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == desk.seat).unwrap_or(crate::roles::Role::Judge);
    let unopened = desk.seat_unopened(crate::window::desk::signs_entries(role));
    match (unopened, open_seat) {
        (true, true) => Key::WizOpenSeatSkippedOnHome,
        (true, false) => Key::WizFinishedSeatOnHome,
        (false, true) => Key::WizOpenSeatFinished,
        (false, false) => Key::WizFinished,
    }
}
