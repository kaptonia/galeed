use super::*;
use crate::own::OwnStep;
use galeed_ui::sheetparts as parts;

#[derive(Clone, PartialEq, Eq, Debug)]
enum LedgerWay {
    Continue(String),
    Accede(String),
    Reading,
    Fresh { unread: bool },
}

impl Win {
    fn ledger_way(&mut self) -> LedgerWay {
        if let Some(home) = crate::window::desk_window::continued_ledger(&self.shell) {
            return LedgerWay::Continue(home);
        }
        match crate::window::desk_window::pending_seat(&mut self.shell) {
            None if self.shell.anchor.is_some() => LedgerWay::Reading,
            None => LedgerWay::Fresh { unread: false },
            Some(Ok(Some(holder))) => LedgerWay::Accede(holder),
            Some(Ok(None)) => LedgerWay::Fresh { unread: false },
            Some(Err(_)) => LedgerWay::Fresh { unread: true },
        }
    }

    pub(super) fn own_wiz_card(&mut self, ui: &mut egui::Ui, st: &mut fields::Stack, o: OwnStep, now: f64) {
        match o {
            OwnStep::Seat => {
                galeed_ui::fields::rows(ui, |ui, f| {
                    for (role, says) in [(crate::roles::Role::Judge, Key::WizSeatJudgeSays), (crate::roles::Role::Guild, Key::WizSeatGuildSays), (crate::roles::Role::Verifier, Key::WizSeatVerifierSays)] {
                        let on = self.shell.settings.role == role;
                        let (resp, _) = f.line(ui, None, role.label(), t(says), false, false, c(C::Ink), |ui| parts::radio(ui, &format!("wiz-seat-{}", role.as_str()), on));
                        let hit = ui.interact(resp.rect, egui::Id::new(("wiz-seat", role.as_str())), egui::Sense::click());
                        if hit.clicked() {
                            self.shell.settings.role = role;
                        }
                        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
                fields::name(ui, t(Key::SetChain), None);
                let picked = self.own_network_pick();
                galeed_ui::fields::rows(ui, |ui, f| {
                    for d in crate::deploy::KNOWN.iter() {
                        let on = picked == d.name;
                        let (resp, _) = f.line(ui, None, t(d.label), "", false, false, c(C::Ink), |ui| parts::radio(ui, &format!("wiz-network-{}", d.name), on));
                        let hit = ui.interact(resp.rect, egui::Id::new(("wiz-network", d.name)), egui::Sense::click());
                        if hit.clicked() {
                            self.ux.wiz_network = Some(d.name.to_string());
                        }
                        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
            }
            OwnStep::Genesis if self.shell.settings.role == crate::roles::Role::Judge => {
                let way = self.ledger_way();
                if way == LedgerWay::Reading {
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
                    LedgerWay::Reading | LedgerWay::Fresh { .. } => {
                        if way == (LedgerWay::Fresh { unread: true }) {
                            let _ = f.info(ui, t(Key::WizBookUnread), card::Show::Mark(Mark::Warn, ""));
                        }
                        adopt = f.go(ui, t(Key::AdoptGroup), "", self.shell.home.is_some() && way != LedgerWay::Reading, "").clicked();
                    }
                });
                match pressed {
                    Some(LedgerWay::Continue(home)) => {
                        let _ = self.act(Action::OpenHome { root: home }, now);
                    }
                    Some(LedgerWay::Accede(holder)) => {
                        self.wizard_exit(now);
                        crate::window::desk::settings::rotate_key(&mut self.shell.desk);
                        self.shell.desk.accede_holder = holder;
                    }
                    _ => {}
                }
                if adopt {
                    self.ux.dir_sheet = Some(settings::DirSheet::Adopt);
                }
            }
            OwnStep::Genesis => {
                paint::text(ui, t(Key::WizOpenSeatSays), Type::Note, c(C::Ink2));
            }
            OwnStep::Gas => self.gas_step_card(ui),
        }
    }

    pub(super) fn own_wiz_keys(&mut self, ui: &mut egui::Ui, o: OwnStep) -> (Option<Action>, bool) {
        match o {
            OwnStep::Seat => {
                if page::Page::new().primary(ui, t(Key::WizardNext)).1.clicked() {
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
                let fresh = role != crate::roles::Role::Judge || matches!(way, LedgerWay::Fresh { .. });
                if page::Guide::key(ui, t(crate::nav::Step::Genesis.title_for(role)), self.shell.home.is_some() && fresh).clicked() {
                    self.ux.confirm_genesis = true;
                }
                (None, false)
            }
            OwnStep::Gas => (self.gas_step_key(ui), false),
        }
    }

    pub(super) fn own_wiz_next(&self, o: OwnStep) -> Option<Action> {
        let _ = o;
        None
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
        self.gas_step_turn(ctx, step == crate::nav::Step::Gas, done, now)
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
                close = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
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
    let unopened = role != crate::roles::Role::Judge && desk.key().is_some() && !desk.seat_ready(desk.seat);
    match (unopened, open_seat) {
        (true, true) => Key::WizOpenSeatSkippedOnHome,
        (true, false) => Key::WizFinishedSeatOnHome,
        (false, true) => Key::WizOpenSeatFinished,
        (false, false) => Key::WizFinished,
    }
}
