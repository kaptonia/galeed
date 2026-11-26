use super::*;

pub(super) fn task_key(k: crate::task::Kind) -> Key {
    use crate::task::Kind;
    match k {
        Kind::SelfCheck => Key::TaskSelfCheck,
        Kind::Archive => Key::TaskArchive,
        Kind::Chain => Key::TaskChain,
        Kind::Reconcile => Key::TaskReconcile,
        Kind::Audit => Key::TaskAudit,
        Kind::Ledger => Key::TaskLedger,
        Kind::Anchor => Key::TaskAnchor,
        Kind::Keystore => Key::TaskKeystore,
        Kind::Vault => Key::TaskVault,
        Kind::Fetch => Key::DoFetchLedger,
        Kind::Gate => Key::TaskGate,
        Kind::Backup => Key::WizBackupTitle,
        Kind::Gas => Key::U3GasEstimate,
        Kind::Migrate => Key::TaskMigrate,
        Kind::Path => Key::TaskPath,
        Kind::CliPath => Key::TaskCliPath,
        Kind::Seat => Key::TaskSeat,
        Kind::Look => Key::TaskLook,
        Kind::Regain => Key::TaskRegain,
        Kind::Keep => Key::TaskKeep,
        Kind::Peek => Key::PeekReading,
    }
}

pub(super) fn task_long(k: crate::task::Kind) -> bool {
    use crate::task::Kind;
    !matches!(k, Kind::Ledger | Kind::Vault | Kind::Look | Kind::Regain | Kind::Keep)
}

pub(super) const APP_ID: &str = "galeed-desk";

pub(super) fn icon() -> egui::IconData {
    egui::IconData { rgba: crate::about::ICON.to_vec(), width: 256, height: 256 }
}

pub(super) const MENU_BAR: bool = true;

pub(super) const GATE_KEY: Option<Key> = Some(Key::DoorEntry);

pub(super) fn own_start(start: &Start, ux: &mut Ux, role: crate::roles::Role) {
    let _ = (ux, role);
    if let Start::Scene(scene) = start {
        match *scene {}
    }
}

pub(super) fn own_stage(win: &mut Win, start: &Start) {
    let _ = (win, start);
}

impl Win {
    pub(super) fn peek(&mut self, ask: crate::peekx::Ask, now: f64) -> Option<crate::peekx::Got> {
        if let Some(g) = self.shell.peek_landed(&ask) {
            return Some(g.clone());
        }
        if !self.reads_behind {
            let got = crate::peekx::read(&ask);
            self.shell.peeks.retain(|(a, _)| a.which() != ask.which());
            self.shell.peeks.push((ask, got.clone()));
            return Some(got);
        }
        if !self.shell.tasks.in_flight(crate::task::Kind::Peek) {
            self.auto(Action::Peek { ask }, now);
        }
        None
    }

    pub(super) fn own_turn(&mut self, ctx: &egui::Context, now: f64) {
        crate::window::desk_window::chores(ctx, &mut self.shell);
        if let Some(evidence) = self.shell.desk.take_status_said() {
            self.shell.status = Some((Key::StatusNet, evidence));
        }
        if let Some(wait) = self.shell.desk.toast.hand(&mut self.toasts, now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.02)));
        }
        match self.shell.desk.go_wanted.take() {
            Some(crate::state::Go::SetUp) => self.wizard_open(crate::window::desk_window::set_up_step()),
            Some(p) => self.go(crate::window::desk_window::place_of(p), now),
            None => {}
        }
        crate::window::desk_window::sync_nav(&mut self.shell.desk, &mut self.ux.nav);
    }

    pub(super) fn own_rang(&mut self) -> Vec<String> {
        Vec::new()
    }

    pub(super) fn own_card_more(&self, seat: crate::roles::Role) -> Option<String> {
        let reg = self.shell.identities.as_ref()?;
        let (row, _) = crate::identity::now_row(reg)?;
        let i = self.retired_ident(&row, seat)?;
        Some(if i.office.is_empty() { t(Key::IdRetiredToUnknown).to_string() } else { fill1(Key::IdRetiredTo, &crate::ledgerx::short(&i.office)) })
    }

    pub(super) fn own_tag(&self, row: &crate::identity::Row) -> Option<&'static str> {
        let seat = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == self.shell.desk.seat)?;
        self.retired_ident(row, seat).map(|_| t(Key::IdRetiredTag))
    }

    fn retired_ident(&self, row: &crate::identity::Row, seat: crate::roles::Role) -> Option<&galeed_cli::vault_own::Ident> {
        let address = row.address(seat)?.hex();
        self.shell.desk.vault.as_ref()?.identities.iter().find(|i| i.retired && i.address.eq_ignore_ascii_case(&address))
    }

    pub(super) fn own_recount(&mut self) -> bool {
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OwnIdPress {
    Rotate,
}

pub(super) fn own_delete_effect(seat: crate::roles::Role) -> Key {
    match seat {
        crate::roles::Role::Judge => Key::IdDeleteAuthorEffect,
        crate::roles::Role::Guild => Key::IdDeleteGuildEffect,
        crate::roles::Role::Verifier => Key::IdDeleteVerifierEffect,
    }
}

pub(super) const IMPORT_TABS: &[super::identity::ImportTab] = &[super::identity::ImportTab::Words, super::identity::ImportTab::Key, super::identity::ImportTab::File];

pub(super) const IMPORT_SEAT_ROW: bool = true;

pub(super) fn own_net_key(ui: &mut egui::Ui, bare: bool, phase: Phase) -> bool {
    key::show(ui, key::Key::new(t(Key::DoReadChain), Role::Secondary).enabled(!bare).phase(phase)).clicked()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OwnBk {}

impl Win {
    pub(super) fn own_id_rows(&self, ui: &mut egui::Ui, f: &mut card::Form, current: bool, unseated: bool, can_sign: bool) -> Option<OwnIdPress> {
        let _ = can_sign;
        f.go(ui, t(Key::SettingsRotate), "", current && !unseated, "").clicked().then_some(OwnIdPress::Rotate)
    }

    pub(super) fn own_id_pressed(&mut self, p: OwnIdPress, now: f64) {
        let _ = now;
        match p {
            OwnIdPress::Rotate => crate::window::desk::settings::rotate_key(&mut self.shell.desk),
        }
    }

    pub(super) fn own_key_rows(&self, row: Option<&crate::identity::Row>, seat: crate::roles::Role) -> Vec<(&'static str, Val)> {
        let _ = (row, seat);
        Vec::new()
    }

    pub(super) fn own_details(&self, seated: bool, seat: crate::roles::Role) -> Vec<(&'static str, Val)> {
        vec![
            (t(Key::SignFaces), Val::mono(crate::sign::Face::ALL.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(" "))),
            (
                t(Key::SignSeatDomains),
                if seated {
                    Val::mono(crate::sign::Use::all().into_iter().filter(|u| crate::sign::seat_may(seat, *u)).map(|u| u.as_str()).collect::<Vec<_>>().join(" "))
                } else {
                    Val::text(t(Key::IdSeatEmpty))
                },
            ),
        ]
    }

    pub(super) fn own_hold(&self, a: &Action) -> Option<crate::fault::Fault> {
        self.shell.desk.hold_back(a)
    }

    pub(super) fn own_network_pick(&self) -> String {
        let here = if self.ux.wizard.is_some() { self.ux.wiz_network.clone() } else { self.ux.id_network.clone() };
        here.filter(|n| crate::deploy::named(n).is_some()).unwrap_or_else(|| crate::own::untouched(&self.shell.machine))
    }

    pub(super) fn id_network_now(&self) -> String {
        self.own_network_pick()
    }

    pub(super) fn own_network_row(&mut self, f: &mut card::Form, ui: &mut egui::Ui, salt: &str) {
        if self.ux.wizard.is_some() {
            return;
        }
        let now = self.own_network_pick();
        let labels: Vec<String> = crate::deploy::KNOWN.iter().map(|d| t(d.label).to_string()).collect();
        let at = crate::deploy::KNOWN.iter().position(|d| d.name == now).unwrap_or(0);
        let items: Vec<menu::Item> = labels.iter().enumerate().map(|(i, l)| menu::Item::Row(menu::Row { label: l, check: Some(i == at), ..Default::default() })).collect();
        let mut picked = None;
        f.row_with(ui, None, t(Key::SetChain), "", card::Value::None, |ui| picked = menu::menu_key(ui, salt, &labels[at], false, 160.0, &items));
        if let Some(i) = picked {
            self.ux.id_network = crate::deploy::KNOWN.get(i).map(|d| d.name.to_string());
        }
    }

    pub(super) fn own_chain_unset(f: &mut card::Form, ui: &mut egui::Ui, s: &crate::settings::Settings) -> Option<Action> {
        let labels: Vec<String> = crate::deploy::KNOWN.iter().map(|d| t(d.label).to_string()).collect();
        let items: Vec<menu::Item> = labels.iter().map(|l| menu::Item::Row(menu::Row { label: l, check: Some(false), ..Default::default() })).collect();
        let mut picked = None;
        f.row_with(ui, None, t(Key::BasisChain), "", card::Value::None, |ui| picked = menu::menu_key(ui, "net-chain-unset", t(Key::SetNone), false, 160.0, &items));
        picked.and_then(|i| crate::deploy::KNOWN.get(i)).map(|d| crate::own::chain_pick(s, d))
    }

    pub(super) fn own_gas_fact(&self) -> Option<(Mark, galeed_ui::layer::Amount)> {
        None
    }

    pub(super) fn own_primary_how(&self, primary: Option<&crate::identity::Row>) -> Option<(String, String)> {
        let _ = primary;
        None
    }

    pub(super) fn own_keys_after(&mut self, ui: &mut egui::Ui, now: f64) {
        crate::window::desk_window::seat_rows(ui, &mut self.shell, crate::nav::Section::Keys, now);
    }

    pub(super) fn own_bk_sheet(&mut self, ctx: &egui::Context, own: OwnBk, trouble: Option<crate::fault::Fault>, now: f64) -> (Option<Action>, bool, bool) {
        let _ = (ctx, trouble, now);
        match own {}
    }

    pub(super) fn own_bk_done(&self, r: &Applied) -> bool {
        let _ = r;
        false
    }

    pub(super) fn own_backup_rows(&mut self, ui: &mut egui::Ui, f: &mut card::Form) -> Option<OwnBk> {
        crate::window::desk_window::backup_rows(ui, f, &mut self.shell);
        None
    }

    pub(super) fn own_backup_after(&mut self, ui: &mut egui::Ui, now: f64) {
        let _ = now;
        crate::window::desk_window::backup_after(ui, &mut self.shell);
    }

    pub(super) fn own_net_task(&self) -> crate::task::Kind {
        crate::task::Kind::Chain
    }

    pub(super) fn own_net_go(&mut self, now: f64) {
        let _ = self.act(Action::ReadChain, now);
    }

    pub(super) fn own_after_rest(&mut self, ui: &mut egui::Ui, now: f64) {
        self.set_chain_group(ui, now);
        crate::window::desk_window::seat_rows(ui, &mut self.shell, crate::nav::Section::Network, now);
    }

    pub(super) fn own_net_overview(&mut self, ui: &mut egui::Ui, now: f64) -> bool {
        let _ = (ui, now);
        false
    }

    pub(super) fn own_net_details(&self) -> Option<Vec<(&'static str, Val)>> {
        None
    }

    pub(super) fn own_home_chain(&self) -> Option<u64> {
        self.shell.settings.chain_id
    }

    pub(super) fn own_rail_extra(&self, ui: &mut egui::Ui) -> bool {
        self.shell.vault.absent() && key::key(ui, t(Key::DoorEntry), Role::Plain, true).clicked()
    }

    pub(super) fn own_rail_go(&mut self, now: f64) {
        let _ = now;
        let _ = crate::window::desk::doorcheck::open(&mut self.shell.desk);
    }

    pub(crate) fn own_walk(&self) -> (&'static [crate::nav::Step], Key, Key) {
        if self.ux.wizard.is_some() && self.ux.wiz_open_seat {
            (&crate::nav::Step::OPEN_SEAT, Key::WizOpenSeatTitle, Key::WizOpenSeatCount)
        } else {
            (&crate::nav::Step::ALL, Key::PageFirstRun, Key::WizCount)
        }
    }

    pub(super) fn own_step_title(&self, step: crate::nav::Step) -> Key {
        step.title_for(self.shell.settings.role)
    }

    pub(super) fn own_step_names(&self) -> Vec<Key> {
        crate::nav::Step::ALL.iter().flat_map(|s| crate::roles::Role::ALL.into_iter().map(move |r| s.title_for(r))).collect()
    }

    pub(super) fn own_finished_words(&self) -> Option<String> {
        Some(t(super::wizard_own::finished_words(&self.shell.desk, self.ux.wiz_open_seat)).to_string())
    }

    pub(super) fn own_wiz_enter(&mut self, step: crate::nav::Step) {
        let _ = step;
    }
}

impl Win {
    pub(super) fn own_pushed(&self, place: Place, hist: &mut History) {
        let _ = (place, hist);
    }
}
