use super::*;
use galeed_ui::own::formrow;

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
        Kind::UpdateCheck => Key::TaskUpdateCheck,
        Kind::UpdateFetch => Key::TaskUpdateFetch,
        Kind::Peek => Key::PeekReading,
        Kind::ChainCheck => Key::TaskChainCheck,
        Kind::ChainReads => Key::TaskChainReads,
        Kind::ChainGas => Key::TaskChainGas,
        Kind::Genesis => Key::WizGenesisTitle,
    }
}

pub(super) fn task_long(k: crate::task::Kind) -> bool {
    use crate::task::Kind;
    !matches!(k, Kind::Ledger | Kind::Vault | Kind::Look | Kind::Regain | Kind::Keep | Kind::UpdateCheck)
}

pub(super) fn gas_unit(chain: Option<u64>) -> Option<&'static str> {
    crate::own::gas_unit(chain)
}

pub(super) fn gas_said(chain: Option<u64>, amount: &str) -> String {
    crate::own::gas_said(chain, amount)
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
        self.update_turn(ctx, now);
        crate::window::desk_window::chores(ctx, &mut self.shell);
        self.book_turn(ctx);
        if self.shell.desk.custom_chain.is_some() {
            crate::action::custom_settle(&mut self.shell);
        }
        if !self.ux.chain_sheet {
            self.shell.desk.choosing_custom = false;
            if let Some(record) = self.shell.desk.carry_ready.take() {
                self.carry_open(ctx, record);
            }
        }
        self.carry_sheet(ctx, now);
        self.bridge_sheet(ctx, now);
        self.eth_sheet(ctx);
        self.consent_sheet(ctx, now);
        let status = self.shell.status.take();
        self.shell.status = self.shell.desk.net_turn(status);
        if let Some(wait) = self.shell.desk.toast.hand(&mut self.toasts, now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.02)));
        }
        match self.shell.desk.go_wanted.take() {
            Some(crate::state::Go::SetUp) => self.wizard_open(crate::window::desk_window::set_up_step()),
            Some(p) => self.go(crate::window::desk_window::place_of(p), now),
            None => {}
        }
        crate::window::desk_window::synced(self, now);
    }

    pub(super) fn own_update_go(&mut self, p: super::update::Press, now: f64, quiet: bool) {
        use super::update::Press as P;
        let a = match p {
            P::Check => Action::CheckUpdate,
            P::Fetch => Action::FetchUpdate,
            P::Open => Action::OpenUpdate,
            P::Cancel => Action::CancelUpdate,
            P::AutoCheck(on) => Action::SetUpdateCheck { on },
            P::AutoFetch(on) => Action::SetUpdateFetch { on },
            P::Small(on) => Action::SetUpdateSmall { on },
        };
        if quiet {
            let _ = apply(&mut self.shell, a);
        } else {
            let _ = self.act(a, now);
        }
    }

    pub(super) fn own_bar(&mut self, ui: &mut egui::Ui, now: f64) -> bool {
        use crate::shell::Banner;
        let which = self.shell.banner();
        if self.shell.desk.vault.is_none() || matches!(which, Banner::Handed(_) | Banner::HandedOff | Banner::Broken) {
            return false;
        }
        let pen = crate::window::desk::pen_bar(ui, &mut self.shell.desk);
        let judge = crate::window::desk::signs_entries(self.shell.settings.role);
        let data = self.route() == crate::nav::Route::Section(crate::nav::Section::Data);
        if judge && self.shell.desk.unfetched && !data && crate::window::desk::fetch_bar(ui, &self.shell.desk) {
            self.go(Place::Settings(crate::nav::Section::Data), now);
        }
        pen || which == Banner::None || (judge && matches!(which, Banner::Unfetched(_)))
    }

    pub(super) fn own_working(&self) -> Vec<(String, Option<crate::task::Kind>)> {
        crate::window::desk_window::working_now(&self.shell.desk).into_iter().map(|k| (t(k).to_string(), None)).collect()
    }

    pub(super) fn own_doing(&self) -> Option<String> {
        let e = crate::panel::engaging_now().filter(|_| crate::window::desk_window::working_now(&self.shell.desk).first() == Some(&Key::PanelFormGo))?;
        let acct = self.shell.desk.account().unwrap_or_default();
        Some(engage_said(&e, &crate::own::chain_word(&self.shell.desk.data, &acct, e.chain)))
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
    Consent,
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
        let left = crate::window::desk::owed_said(&self.shell.desk, |r| r.thing == crate::align::Thing::Moves.word()).join(" · ");
        let rotate = f.go(ui, t(Key::SettingsRotate), &left, current && !unseated, "").clicked();
        let consent = f.go(ui, t(Key::SetConsentRow), "", current && !unseated && can_sign, "").clicked();
        if rotate {
            Some(OwnIdPress::Rotate)
        } else {
            consent.then_some(OwnIdPress::Consent)
        }
    }

    pub(super) fn own_id_pressed(&mut self, p: OwnIdPress, now: f64) {
        let _ = now;
        match p {
            OwnIdPress::Rotate => crate::window::desk::settings::rotate_key(&mut self.shell.desk),
            OwnIdPress::Consent => self.shell.desk.consent = Some(crate::state::ConsentSheet::default()),
        }
    }

    pub(super) fn consent_sheet(&mut self, ctx: &egui::Context, now: f64) {
        let Some(st) = self.shell.desk.consent.as_ref() else { return };
        let out_text = st.out.clone();
        let shake = st.shake;
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Vault);
        let role = crate::own::consent_role(self.shell.settings.role);
        let mine = self.shell.desk.account().unwrap_or_default();
        let (mut go, mut close) = (false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("own-consent", tk::SHEET_NARROW).shake(shake),
            self,
            |ui, me| {
                let Some(p) = me.shell.desk.consent.as_mut() else { return };
                match &out_text {
                    Some(text) => {
                        sheet::title(ui, t(Key::ConsentDone), "");
                        let mut copied = None;
                        fields::stack(ui, |ui, st| {
                            st.field(ui, t(Key::ConsentText), None, None, |ui, w| copied = card::whole(ui, text, w));
                        });
                        tell_copied(ui.ctx(), copied);
                    }
                    None => {
                        sheet::title(ui, t(Key::SetConsentRow), "");
                        let id_bad = !p.identity.trim().is_empty() && crate::own::consent_root(&p.identity).is_none();
                        fields::stack(ui, |ui, st| {
                            st.field(ui, t(Key::ConsentIdentity), None, id_bad.then(|| (t(Key::ConsentIdentityWhy), true)), |ui, w| fields::line(ui, &mut p.identity, t(Key::ConsentIdentityHint), w, fields::Look { mono: true, bad: id_bad, ..Default::default() }));
                        });
                        card::form(ui, |ui, f| {
                            let _ = f.info(ui, t(Key::PsRole), card::Show::Mono(role));
                            let _ = f.info(ui, t(Key::Address), card::Show::Mono(&mine));
                        });
                        fields::stack(ui, |ui, st| {
                            let _ = pin_field(st, ui, t(Key::IdPinGate), None, "own-consent-pin", &mut p.pin, shake, !busy);
                        });
                        sheet::foot_note(ui, t(Key::ConsentSaid));
                    }
                }
            },
            |ui, me| {
                if out_text.is_some() {
                    close = page::Page::new().primary(ui, t(Key::WizFinish)).1.clicked();
                    return;
                }
                let Some(p) = me.shell.desk.consent.as_ref() else { return };
                let len = crate::keybox::PIN_LEN;
                let id_bad = crate::own::consent_root(&p.identity).is_none();
                let still = if id_bad && !p.identity.trim().is_empty() { t(Key::ConsentIdentityWhy).to_string() } else { still_needs(&[(p.identity.trim().is_empty(), Key::ConsentIdentity), (p.pin.chars() != len, Key::IdPinGate)]) };
                let ready = still.is_empty() && !busy;
                let k = key::Key::new(t(Key::ConsentGo), Role::Primary).enabled(ready).phase(if busy { Phase::Busy { frac: None } } else { Phase::Idle });
                go = key::show(ui, k.why(&still)).clicked() && ready;
                close = foot_cancel(ui, !busy);
            },
        );
        if close || (out.esc && !busy) {
            self.shell.desk.consent = None;
            return;
        }
        if go {
            let Some(p) = self.shell.desk.consent.as_mut() else { return };
            let a = Action::FaceConsent { identity: p.identity.trim().to_string(), role: role.to_string(), pin: std::mem::take(&mut p.pin) };
            if let Applied::Trouble(f) = self.act_carded(a, now) {
                if f.which() == Some(crate::fault::Known::PinWrong) {
                    if let Some(p) = self.shell.desk.consent.as_mut() {
                        p.shake = Some(now);
                    }
                }
            }
        }
    }

    pub(super) fn own_key_rows(&self, row: Option<&crate::identity::Row>, seat: crate::roles::Role) -> Vec<(&'static str, Val)> {
        let _ = (row, seat);
        self.shell.anchor.map(|a| vec![(t(Key::IdAddress), Val::mono(a.hex()))]).unwrap_or_default()
    }

    pub(super) fn own_id_address(&self, row: Option<&crate::identity::Row>, seat: crate::roles::Role) -> Option<crate::key::Address> {
        let signing = self.shell.anchor?;
        Some(row.and_then(|r| r.address(seat)).unwrap_or(signing))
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
        let held = self.shell.desk.hold_back(a);
        if held.is_none() && matches!(a, Action::RestoreBackup { .. }) {
            crate::pen::restore_flies(true);
        }
        held
    }

    pub(super) fn own_network_pick(&self) -> String {
        let here = if self.ux.wizard.is_some() { self.ux.wiz_network.clone() } else { self.ux.id_network.clone() };
        here.filter(|n| crate::deploy::is_choice(n)).unwrap_or_else(|| crate::own::untouched(&self.shell.machine))
    }

    pub(super) fn id_network_now(&self) -> String {
        self.own_network_pick()
    }

    pub(super) fn own_network_row(&mut self, f: &mut card::Form, ui: &mut egui::Ui, salt: &str) {
        if self.ux.wizard.is_some() {
            return;
        }
        let now = self.own_network_pick();
        let names: Vec<&str> = crate::own::pick_rows();
        let labels: Vec<String> = names.iter().map(|n| crate::own::pick_label(n)).collect();
        let at = names.iter().position(|d| *d == now).unwrap_or(0);
        let items: Vec<menu::Item> = labels.iter().enumerate().map(|(i, l)| menu::Item::Row(menu::Row { label: l, check: Some(i == at), ..Default::default() })).collect();
        let mut picked = None;
        f.row_with(ui, None, t(Key::SetChain), "", card::Value::None, |ui| picked = menu::menu_key(ui, salt, &labels[at], false, 160.0, &items));
        if let Some(i) = picked {
            let name = names.get(i).map(|n| n.to_string());
            if name.as_deref() == Some(crate::deploy::CUSTOM) {
                self.shell.desk.choosing_custom = true;
                self.chain_sheet_open(None);
                self.ux.chain_tab = self.own_chain_presets().len();
                let cells = crate::chainpages::blank(&self.own_chain_contracts().into_iter().map(|(_, a)| a).collect::<Vec<_>>());
                self.chain_cells_put(super::chainpages::CellsAt::Sheet, cells);
            }
            self.ux.id_network = name;
        }
    }

    pub(super) fn own_chain_unset(f: &mut card::Form, ui: &mut egui::Ui, s: &crate::settings::Settings) -> Option<Action> {
        let rows: Vec<&crate::deploy::Deployment> = crate::deploy::of_kind(crate::deploy::Kind::Wizard).collect();
        let labels: Vec<String> = rows.iter().map(|d| t(d.label).to_string()).collect();
        let items: Vec<menu::Item> = labels.iter().map(|l| menu::Item::Row(menu::Row { label: l, check: Some(false), ..Default::default() })).collect();
        let mut picked = None;
        f.row_with(ui, None, t(Key::BasisChain), "", card::Value::None, |ui| picked = menu::menu_key(ui, "net-chain-unset", t(Key::SetNone), false, 160.0, &items));
        picked.and_then(|i| rows.get(i).copied()).map(|d| crate::own::chain_pick(s, d))
    }

    pub(super) fn own_gas_payer(&self) -> Option<crate::key::Address> {
        self.shell.anchor
    }

    pub(super) fn own_gas_unit(&self, chain: Option<u64>) -> Option<&'static str> {
        gas_unit(chain)
    }

    pub(super) fn own_id_middle(&self) -> Option<(&'static str, Mark, String)> {
        let s = &self.shell.settings;
        let said = match s.chain_id() {
            Some(id) => (Mark::Ok, chain_called(id, s.chain(id).and_then(|c| c.name.as_deref())).0),
            None => (Mark::Warn, t(Key::SetNetworkNone).to_string()),
        };
        Some((t(Key::ChainTagFirst), said.0, said.1))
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
        self.shell.desk.bridge = None;
        let _ = self.act(Action::ReadChain, now);
        if crate::placing::set_of(&self.shell.settings).len() > 1 {
            let _ = self.act(Action::ReadChains, now);
            self.shell.desk.aligned = None;
        }
        if self.own_gas_payer().is_some() && self.shell.settings.chains.len() > 1 {
            let _ = self.act(Action::ReadChainGas, now);
        }
    }

    pub(super) fn own_net_rows(&mut self, ui: &mut egui::Ui, now: f64) {
        if self.shell.settings.bare() {
            let s = self.shell.settings.clone();
            let mut chose = None;
            card::section(ui, t(Key::NetGroup), "", |ui| {
                card::form(ui, |ui, f| chose = Win::own_chain_unset(f, ui, &s));
            });
            if let Some(a) = chose {
                self.act(a, now);
            }
        }
        self.carry_entry(ui);
        self.align_card(ui);
        self.bridge_auto(ui.ctx());
        if crate::placing::set_of(&self.shell.settings).len() > 1 && self.shell.chain_reads.is_empty() && !self.shell.tasks.in_flight(crate::task::Kind::ChainReads) && !self.shell.failed.contains_key(&crate::task::Kind::ChainReads) {
            self.auto(Action::ReadChains, now);
        }
        if self.gas_unread() && !self.shell.tasks.in_flight(crate::task::Kind::ChainGas) && !self.shell.failed.contains_key(&crate::task::Kind::ChainGas) {
            self.auto(Action::ReadChainGas, now);
        }
        crate::window::desk_window::seat_rows(ui, &mut self.shell, crate::nav::Section::Network, now);
    }

    fn gas_unread(&self) -> bool {
        let Some(payer) = self.own_gas_payer() else { return false };
        let write = self.shell.settings.chain_id();
        self.shell.settings.chains.len() > 1 && self.shell.settings.chains.iter().any(|c| Some(c.chain_id) != write && self.shell.chain_gas.of(c.chain_id, &payer).is_none())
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
        if step == crate::nav::Step::Seat && self.ux.wiz_own_page {
            return Key::WizCustomTitle;
        }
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

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum OwnChainPress {
    Bridge(u64, u64),
    BridgeNext(String),
    Copied,
}

fn rank_of(s: galeed_seal::ground::Standing) -> u8 {
    match s {
        galeed_seal::ground::Standing::Write => 0,
        galeed_seal::ground::Standing::Earlier => 1,
        galeed_seal::ground::Standing::Watch => 2,
    }
}

pub(super) fn chain_whole(chain: u64, name: Option<&str>) -> String {
    match chain_called(chain, name) {
        (head, sub) if sub.is_empty() => head,
        (head, sub) => format!("{head} \u{b7} {sub}"),
    }
}

fn chain_called(chain: u64, name: Option<&str>) -> (String, String) {
    let number = fill1(Key::ChainNumbered, &chain.to_string());
    match crate::own::chain_name(name, chain) {
        Some(n) => (n, number),
        None => (number, String::new()),
    }
}

impl Win {
    pub(super) fn own_chain_ids(&self) -> Vec<(u64, (String, String), u8)> {
        self.shell.settings.chains.iter().filter(|c| c.standing.anchors()).map(|c| (c.chain_id, chain_called(c.chain_id, c.name.as_deref()), rank_of(c.standing))).collect()
    }

    pub(super) fn own_chain_fixed(&self, chain: u64) -> bool {
        self.shell.settings.bare() || self.shell.home.is_none() || (self.shell.settings.test_mode() && crate::deploy::listed(chain))
    }

    pub(super) fn own_chain_tag(&self, chain: u64) -> Option<(String, PillTone)> {
        let c = self.shell.settings.chain(chain)?;
        match c.standing {
            galeed_seal::ground::Standing::Write if self.shell.settings.test_mode() => Some((t(Key::ChainTagTest).to_string(), PillTone::Warn)),
            galeed_seal::ground::Standing::Write => Some((t(Key::ChainTagFirst).to_string(), PillTone::Blue)),
            galeed_seal::ground::Standing::Earlier | galeed_seal::ground::Standing::Watch => None,
        }
    }

    fn ledger_unread_on(&self, chain: u64) -> Option<String> {
        let own = self.shell.failed.get(&crate::task::Kind::Audit).filter(|f| crate::scanx::unread_on(f.tail(), chain)).map(|f| f.human().to_string());
        own.or_else(|| self.shell.desk.audit.says.as_ref().filter(|w| crate::scanx::unread_on(w, chain)).map(|w| crate::window::desk::ledger::audit_words(w)))
    }

    pub(super) fn own_chain_online(&self, chain: u64) -> Option<(String, PillTone, bool)> {
        let said = self.chain_online_said(chain)?;
        if said.1 == PillTone::Ok && self.ledger_unread_on(chain).is_some() {
            return Some((t(Key::SetNotRead).to_string(), PillTone::Warn, said.2));
        }
        Some(said)
    }

    fn chain_online_said(&self, chain: u64) -> Option<(String, PillTone, bool)> {
        if self.own_chain_nodes(chain).is_empty() && self.shell.settings.chain(chain).is_some() {
            return Some((t(Key::NoEndpointYet).to_string(), PillTone::Bad, false));
        }
        if self.shell.settings.chain_id() != Some(chain) {
            use crate::chainx::Checked;
            use crate::own::Check;
            let (_, v) = self.shell.chain_reads.iter().find(|(c, _)| *c == chain)?;
            let (_, reg) = v.iter().find(|(k, _)| *k == crate::own::Contract::Registry)?;
            let up = crate::own::online(v);
            let (words, tone) = match reg {
                Check::NoAddress => (t(Key::CheckNoAddress).to_string(), PillTone::Bad),
                Check::NoNodes => (t(Key::NoEndpointYet).to_string(), PillTone::Bad),
                Check::Read(Checked::Pass(1)) => (t(Key::SetSingleSource).to_string(), PillTone::Warn),
                Check::Read(Checked::Pass(n)) => (fill1(Key::SetAgreed, &n.to_string()), PillTone::Ok),
                Check::Read(Checked::Down(_) | Checked::OtherChain(_)) => (t(Key::BadgeDown).to_string(), PillTone::Bad),
                Check::Read(Checked::NoContract) => (t(Key::CheckNoContract).to_string(), PillTone::Bad),
                Check::Read(Checked::NotPinned) => (t(Key::CheckNotPinned).to_string(), PillTone::Bad),
            };
            return Some((words, tone, up));
        }
        match self.chain_read() {
            Err(_) => Some((t(Key::BadgeDown).to_string(), PillTone::Bad, false)),
            Ok(Some(Done::Chain { sources, single_source, .. })) if *single_source => {
                let _ = sources;
                Some((t(Key::SetSingleSource).to_string(), PillTone::Warn, true))
            }
            Ok(Some(Done::Chain { sources, .. })) => Some((fill1(Key::SetAgreed, &sources.to_string()), PillTone::Ok, true)),
            _ => None,
        }
    }

    pub(super) fn own_chain_record(&self, chain: u64) -> Option<Vec<String>> {
        let c = self.shell.settings.chain(chain)?;
        let mut cells = vec![c.name.clone().unwrap_or_default(), c.chain_id.to_string(), c.from_block.to_string(), c.nodes.join("\n"), c.rest.join(" "), c.log_indexes.join(" ")];
        cells.extend(crate::own::Contract::ALL.iter().map(|k| k.at(c).map(|a| galeed::hexform::encode(&a)).unwrap_or_default()));
        Some(cells)
    }

    pub(super) fn own_chain_nodes(&self, chain: u64) -> Vec<String> {
        self.shell.settings.chain(chain).map(|c| c.nodes.clone()).unwrap_or_default()
    }

    pub(super) fn own_chain_log_indexes(&self, chain: u64) -> Vec<(String, bool)> {
        self.shell.settings.chain(chain).map(|c| c.log_indexes.iter().map(|u| (u.clone(), crate::chainx::log_index_in_use(c, u))).collect()).unwrap_or_default()
    }

    pub(super) fn own_chain_log_index_add(&self, chain: u64, url: &str) -> Action {
        Action::AddLogIndex { chain: chain.to_string(), url: url.to_string() }
    }

    pub(super) fn own_chain_log_index_remove(&self, chain: u64, url: &str) -> Action {
        Action::RemoveLogIndex { chain: chain.to_string(), url: url.to_string() }
    }

    pub(super) fn own_chain_rest(&self, chain: u64) -> Option<Vec<(String, String, String)>> {
        if !self.shell.settings.rest_on {
            return None;
        }
        let c = self.shell.settings.chain(chain)?;
        Some(c.rest.iter().map(|b| (b.clone(), self.shell.rest_key_said(b), t(super::network::service_label(b)).to_string())).collect())
    }

    pub(super) fn own_chain_registry(&self, chain: u64) -> Vec<(String, String)> {
        self.shell.settings.chain(chain).map(|c| vec![(t(Key::SetRegistry).to_string(), galeed::hexform::encode(&c.registry))]).unwrap_or_default()
    }

    pub(super) fn own_chain_head_fixed(&self, chain: u64) -> bool {
        head_fixed(self.own_chain_fixed(chain), self.own_chain_homeable(chain), self.own_chain_removable(chain).is_ok())
    }

    pub(super) fn own_chain_homeable(&self, chain: u64) -> bool {
        let _ = chain;
        false
    }

    pub(super) fn own_chain_home(&self, chain: u64) -> Action {
        let _ = chain;
        Action::Show(self.shell.page)
    }

    pub(super) fn own_chain_removable(&self, chain: u64) -> Result<(), String> {
        let _ = chain;
        Err(t(Key::FaultWhatChainKeptHere).to_string())
    }

    pub(super) fn own_chain_more(&self, ui: &mut egui::Ui, f: &mut card::Form, chain: u64) -> Option<OwnChainPress> {
        let press = self.bridge_rows(ui, f, chain);
        if let Some(why) = self.ledger_unread_on(chain) {
            f.note(ui, &fill1(Key::SetReadFailedNow, &why));
        }
        if self.shell.settings.chain_id() == Some(chain) {
            self.own_write_folds(ui, f);
            return press;
        }
        let read = self.shell.chain_reads.iter().find(|(c, _)| *c == chain).map(|(_, v)| v);
        if let Some(v) = read.filter(|v| !crate::own::online(v)) {
            if let Some((_, w)) = crate::own::said_of(v) {
                f.note(ui, &fill1(Key::SetReadFailedNow, &w));
            }
        }
        press
    }

    fn own_write_folds(&self, ui: &mut egui::Ui, f: &mut card::Form) {
        if let Err(e) = self.chain_read() {
            f.note(ui, &fill1(Key::SetReadFailedNow, e.human()));
        }
        let unanswered: Vec<String> = match self.chain_read() {
            Ok(Some(Done::Chain { unanswered, .. })) => crate::chainx::plain_of(unanswered),
            _ => Vec::new(),
        };
        let differed: Vec<String> = match self.chain_read() {
            Ok(Some(Done::Chain { differed, .. })) => crate::chainx::plain_of(differed),
            _ => Vec::new(),
        };
        let unproven: Vec<String> = self.shell.audit.as_ref().map(|a| crate::chainx::plain_of(&a.unproven)).unwrap_or_default();
        let refused: Vec<String> = match self.chain_read() {
            Err(f) => crate::chainx::plain_of(f.nodes()),
            _ => Vec::new(),
        };
        if !unanswered.is_empty() {
            let _ = f.fold(ui, "chain-unanswered", t(Key::SetWhatEachSaid), &unanswered.len().to_string(), |ui, f| f.note(ui, &fill1(Key::SetUnanswered, &unanswered.join(" \u{b7} "))));
        }
        if !differed.is_empty() {
            let _ = f.fold(ui, "chain-differed", t(Key::SetWhatEachSaid), &differed.len().to_string(), |ui, f| f.note(ui, &differed.join(" \u{b7} ")));
        }
        if !unproven.is_empty() {
            let _ = f.fold(ui, "chain-unproven", t(Key::SetWhatEachSaid), &unproven.len().to_string(), |ui, f| f.note(ui, &fill1(Key::SetUnproven, &unproven.join(" \u{b7} "))));
        }
        if !refused.is_empty() {
            let _ = f.fold(ui, "chain-refused", t(Key::SetWhatEachSaid), &refused.len().to_string(), |ui, f| {
                for line in &refused {
                    f.note(ui, line);
                }
            });
        }
    }

    pub(super) fn own_chain_pressed(&mut self, p: OwnChainPress, now: f64) {
        match p {
            OwnChainPress::Bridge(from, to) => self.bridge_open(from, to),
            OwnChainPress::BridgeNext(id) => self.bridge_next(id),
            OwnChainPress::Copied => self.toasts.say(t(Key::SaidCopied), Tone::Note, now),
        }
    }

    pub(super) fn own_chain_remove(&self, chain: u64) -> Action {
        Action::RemoveChain { chain: chain.to_string() }
    }

    pub(super) fn own_chain_nodes_set(&self, chain: u64, urls: &[String]) -> Action {
        let specs = if urls.is_empty() { format!("{chain}=") } else { urls.iter().map(|u| format!("{chain}={u}")).collect::<Vec<_>>().join(" ") };
        Action::SetEndpoints { specs }
    }

    pub(super) fn own_chain_node_refused(&self, chain: u64, typed: &str, nodes: &[String]) -> Option<String> {
        let text = typed.trim();
        if text.is_empty() {
            return Some(String::new());
        }
        if text.chars().any(char::is_whitespace) {
            return Some(t(Key::NetRpcSpace).to_string());
        }
        let text = text.strip_prefix(&format!("{chain}=")).unwrap_or(text);
        let e = match crate::endpoints::typed_node(&format!("{chain}={text}")) {
            Ok(e) => e,
            Err(w) => return Some(w),
        };
        nodes.iter().any(|u| crate::chainx::typed(&format!("{chain}={u}")).is_ok_and(|x| x == e)).then(|| t(Key::NetRpcListed).to_string())
    }

    pub(super) fn own_chain_rest_refused(&self, chain: u64, base: &str, key: &crate::secret::Secret) -> Option<(bool, String)> {
        if base.is_empty() {
            return Some((false, String::new()));
        }
        let f = crate::action::add_refused(&self.shell, chain, base, key.expose())?;
        let keyed = galeed_chain::rest::base_of(base).is_ok() && f.which() == Some(crate::fault::Known::SettingsShape);
        let said = if keyed && key.expose().trim().is_empty() {
            ""
        } else if keyed {
            t(Key::NetRestKeySpaces)
        } else if f.human() == t(Key::FaultWhatSettingsShape) && !f.tail().is_empty() {
            f.tail()
        } else {
            f.human()
        };
        Some((keyed, said.to_string()))
    }

    pub(super) fn own_chain_rest_add(&self, chain: u64, base: &str, key: crate::secret::Secret) -> Action {
        Action::AddRest { chain: chain.to_string(), base: base.to_string(), key }
    }

    pub(super) fn own_chain_rest_remove(&self, chain: u64, base: &str) -> Action {
        Action::RemoveRest { chain: chain.to_string(), base: base.to_string() }
    }

    pub(super) fn own_chain_saved(&self, r: &Applied) -> bool {
        matches!(r, Applied::Endpoints(_) | Applied::RestAdded { .. } | Applied::RestKeyed { .. } | Applied::LogIndexAdded { .. })
    }

    pub(super) fn own_chain_contracts(&self) -> Vec<(String, String)> {
        crate::own::Contract::ALL.iter().map(|k| (t(k.label()).to_string(), crate::own::prefilled(*k, None))).collect()
    }

    pub(super) fn own_chain_presets(&self) -> Vec<(String, Vec<String>)> {
        crate::deploy::of_kind(crate::deploy::Kind::Preset)
            .filter(|d| !self.own_chain_fixed(d.chain_id))
            .filter(|d| self.shell.settings.chain(d.chain_id).is_none_or(|c| !c.standing.anchors()))
            .map(|d| (t(d.label).to_string(), crate::own::preset_cells(d)))
            .collect()
    }

    pub(super) fn own_chain_judged(&self, cells: &[String]) -> Option<Vec<Option<String>>> {
        let j = self.shell.chain_check.as_ref().filter(|j| j.stands(cells))?;
        Some(j.each.iter().map(|(_, x)| crate::own::verdict_word(x)).collect())
    }

    pub(super) fn own_chain_said(&self, cells: &[String]) -> Option<String> {
        if let Some((_, said)) = self.shell.desk.start_unfound.as_ref().filter(|(c, _)| c == cells) {
            return Some(said.clone());
        }
        let j = self.shell.chain_check.as_ref().filter(|j| j.stands(cells))?;
        crate::own::said_of(&j.each).map(|(_, w)| w)
    }

    pub(super) fn own_chain_checking(&self) -> bool {
        self.shell.tasks.in_flight(crate::task::Kind::ChainCheck)
    }

    pub(super) fn own_chain_landed(&self, cells: &[String]) -> bool {
        let passed = self.own_chain_judged(cells).is_some_and(|v| v.iter().all(Option::is_none));
        let chain = cells.get(crate::chainpages::CHAIN).and_then(|c| c.trim().parse::<u64>().ok());
        if self.shell.desk.choosing_custom {
            return passed && matches!(self.shell.chain_saved, Some(Ok(())));
        }
        passed && chain.is_some_and(|c| self.shell.desk.carry_ready.as_ref().is_some_and(|r| r.chain_id == c) || self.shell.desk.carry.as_ref().is_some_and(|r| r.record.chain_id == c))
    }

    pub(super) fn own_chain_wanted(&self, cells: &[String]) -> Vec<usize> {
        let mut want = vec![crate::chainpages::CHAIN, crate::chainpages::NODES];
        if self.shell.desk.start_unfound.as_ref().is_some_and(|(c, _)| c == cells) {
            want.push(crate::chainpages::FROM);
        }
        want.extend((0..crate::own::Contract::ALL.len()).map(|k| crate::chainpages::CONTRACTS + k));
        want.into_iter().filter(|i| cells.get(*i).is_none_or(|c| c.trim().is_empty())).collect()
    }

    pub(super) fn own_chain_cell_of(&self, f: &crate::fault::Fault, cells: &[String]) -> Option<(usize, String)> {
        use crate::chainpages as cp;
        let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
        let said = |f: &crate::fault::Fault| if f.tail().is_empty() { f.human().to_string() } else { f.tail().to_string() };
        if let Err(e) = crate::fault::whole_within_ceiling(cell(cp::CHAIN), Key::Tail024) {
            return Some((cp::CHAIN, said(&e)));
        }
        if let Some(Err(e)) = (!cell(cp::FROM).trim().is_empty()).then(|| crate::fault::whole_within_ceiling(cell(cp::FROM), Key::Tail025)) {
            return Some((cp::FROM, said(&e)));
        }
        for k in 0..crate::own::Contract::ALL.len() {
            if crate::key::Address::parse(cell(cp::CONTRACTS + k)).is_none() {
                return Some((cp::CONTRACTS + k, said(f)));
            }
        }
        if cell(cp::NODES).split_whitespace().any(|u| galeed_net::parse(u).is_none()) {
            return Some((cp::NODES, said(f)));
        }
        let chain = cell(cp::CHAIN).trim().parse::<u64>().unwrap_or_default();
        if let Some(e) = cell(cp::INDEXES).split_whitespace().find_map(|u| crate::action::log_index_refused(chain, u)) {
            return Some((cp::INDEXES, said(&e)));
        }
        None
    }

    pub(super) fn own_chain_add(&self, cells: &[String], index_cleared: bool) -> Action {
        let c = |i: usize| cells.get(i).cloned().unwrap_or_default();
        use crate::chainpages as cp;
        if self.shell.desk.choosing_custom {
            return Action::ChooseChain { name: c(cp::NAME), chain: c(cp::CHAIN), from_block: c(cp::FROM), nodes: c(cp::NODES), rest: String::new(), log_indexes: c(cp::INDEXES), index_cleared, registry: c(cp::CONTRACTS), revocations: String::new(), book: c(cp::CONTRACTS + 1) };
        }
        Action::AddChain { name: c(cp::NAME), chain: c(cp::CHAIN), from_block: c(cp::FROM), nodes: c(cp::NODES), rest: String::new(), log_indexes: c(cp::INDEXES), index_cleared, registry: c(cp::CONTRACTS), revocations: String::new(), book: c(cp::CONTRACTS + 1) }
    }

    pub(super) fn own_chain_write(&self, cells: &[String], index_cleared: bool) -> Action {
        let c = |i: usize| cells.get(i).cloned().unwrap_or_default();
        use crate::chainpages as cp;
        Action::ChooseChain { name: c(cp::NAME), chain: c(cp::CHAIN), from_block: c(cp::FROM), nodes: c(cp::NODES), rest: String::new(), log_indexes: c(cp::INDEXES), index_cleared, registry: c(cp::CONTRACTS), revocations: String::new(), book: c(cp::CONTRACTS + 1) }
    }
}

pub(super) fn chain_label(s: &crate::settings::Settings, chain: u64) -> String {
    chain_called(chain, s.chain(chain).and_then(|c| c.name.as_deref())).0
}

fn label_of(c: &galeed_seal::ground::Chain) -> String {
    chain_called(c.chain_id, c.name.as_deref()).0
}

fn leg_label(l: crate::align::Leg) -> Key {
    use crate::align::Leg;
    match l {
        Leg::Moves => Key::CarryLegMoves,
        Leg::Amanah => Key::CarryLegAmanah,
        Leg::Set => Key::CarryLegSet,
        Leg::Doc => Key::CarryLegDoc,
        Leg::Status => Key::AlignStatus,
        Leg::Card => Key::ToolsCard,
        Leg::Roster => Key::AlignRoster,
        Leg::Covenant => Key::GuildTabTerms,
        Leg::Service => Key::AlignService,
        Leg::Referral => Key::RefDetailTitle,
    }
}


fn pre_rows(p: crate::align::Pre) -> (Key, Key) {
    use crate::align::Pre;
    match p {
        Pre::Contracts => (Key::CarryPreContracts, Key::CarryPreContractsOk),
        Pre::Nodes => (Key::SetNodes, Key::CarryPreNodesOk),
        Pre::Queue => (Key::PageQueue, Key::CarryPreQueueOk),
        Pre::FirstChain => (Key::ChainTagFirst, Key::CarryPreFirstOk),
        Pre::Gas => (Key::CarryPreGas, Key::CarryPreGasOk),
    }
}

pub(crate) fn carry_given(s: &crate::state::Shell) -> crate::align::Given {
    s.need.as_ref().filter(|n| n.of == crate::window::desk::studio::NeedFor::Carry).map(|n| n.given()).unwrap_or_default()
}

pub(crate) fn carry_asked(s: &crate::state::Shell) -> Option<crate::align::Given> {
    (!s.carry.as_ref().is_some_and(crate::align::Carry::started)).then(|| carry_given(s))
}

pub(crate) use crate::deskcore::why_said;

impl Win {
    pub(super) fn own_seat_now(&self) -> Option<crate::align::Seat> {
        let key = self.shell.desk.key()?;
        Some(crate::align::Seat::of(&self.shell.desk.data, key, self.shell.settings.role))
    }

    fn carry_given(&self) -> crate::align::Given {
        carry_given(&self.shell.desk)
    }

    fn carry_plan_read(&mut self, ctx: &egui::Context) {
        let Some(seat) = self.own_seat_now() else { return };
        let Some(record) = self.shell.desk.carry.as_ref().map(|c| c.record.clone()) else { return };
        let chain = record.chain_id;
        let given = self.carry_given();
        let seed = self.shell.desk.need.as_ref().is_none_or(|n| n.of == crate::window::desk::studio::NeedFor::Carry && !n.rows());
        crate::desk_action::read(&mut self.shell.desk, Some(ctx), true, crate::desk_task::Read::CarryPlan, move || {
            let held = seat.settings().and_then(|s| s.chain(chain).cloned());
            let plan = crate::align::plan(&seat, &record, None, &given);
            let legs = if held.is_some() { crate::align::legs_now(&seat, &record, &crate::align::given_kept(&seat, chain)) } else { Vec::new() };
            let rows = crate::ledger::read(&seat.data, &seat.account).rows().map(|r| r.to_vec()).unwrap_or_default();
            let body = crate::align::carried_body(&rows);
            let need = match (seed, body, crate::endpoints::record_line(&record)) {
                (true, Some(body), Some(w)) => {
                    let src = crate::window::desk::studio::Src::Body(body);
                    let kept = if held.is_some() { crate::align::given_kept(&seat, chain) } else { crate::align::Given::default() };
                    let out = crate::window::desk::studio::need_seeded(&seat.data, &crate::align::OnWire(&w), &src, chain, &kept);
                    Some((src, out))
                }
                _ => None,
            };
            Box::new(move |s: &mut crate::state::Shell| {
                let Some(c) = s.carry.as_mut().filter(|c| c.record.chain_id == chain) else { return };
                c.plan = Some(plan);
                if !legs.is_empty() {
                    c.legs = legs;
                }
                let name = label_of(&c.record);
                if let Some((src, out)) = need {
                    if s.need.as_ref().is_none_or(|n| n.of == crate::window::desk::studio::NeedFor::Carry && !n.rows()) {
                        s.need = Some(crate::window::desk::studio::Need::new(chain, name.clone(), crate::window::desk::studio::NeedFor::Carry, name, src));
                        crate::window::desk::studio::need_landed(s, chain, &crate::window::desk::studio::NeedFor::Carry, out);
                    }
                }
            })
        });
    }

    pub(super) fn carry_open(&mut self, ctx: &egui::Context, record: galeed_seal::ground::Chain) {
        self.shell.desk.carry = Some(crate::align::Carry::new(record, self.shell.settings.role));
        self.shell.desk.need = None;
        self.carry_plan_read(ctx);
    }

    fn carry_go(&mut self, ctx: &egui::Context) {
        let given = carry_asked(&self.shell.desk);
        let Some(c) = self.shell.desk.carry.as_mut() else { return };
        c.running = true;
        c.said = None;
        c.heard.put(&[]);
        let what = crate::work::DeskJob::Carry { role: c.role, record: c.record.clone(), at: crate::window::desk::now(), given, legs: Some(c.heard.clone()), find: false };
        let started = crate::desk_action::apply(&mut self.shell.desk, Some(ctx), crate::desk_action::Action::Desk { what }).started();
        if let Some(c) = self.shell.desk.carry.as_mut() {
            c.running = started;
            if started {
                for (_, state) in c.legs.iter_mut().filter(|(_, x)| matches!(x, crate::align::LegState::Failed(_) | crate::align::LegState::Unread(_))) {
                    *state = crate::align::LegState::Todo;
                }
            }
        }
    }

    fn carry_nodes(&mut self, ui: &mut egui::Ui, chain: u64, nodes: &[String]) -> Option<Vec<String>> {
        let err = self.ux.node_err.get(&chain).cloned();
        let (mut gone, mut add) = (None, false);
        card::section(ui, t(Key::SetNodes), "", |ui| {
            card::form(ui, |ui, f| {
                f.keep(ui);
                for (i, url) in nodes.iter().enumerate() {
                    f.key(("carry-node", chain, url));
                    let (row, hit) = f.line(ui, None, url, "", false, false, c(C::Ink), |ui| galeed_ui::button::icon_key(ui, Glyph::No, 26.0, nodes.len() > 1, t(Key::KitRemove)).clicked());
                    let _ = galeed_ui::layer::tip(row, url);
                    if hit {
                        gone = Some(i);
                    }
                }
                f.key(("carry-node-add", chain));
                f.panel(ui, |ui| {
                    fields::stack(ui, |ui, st| {
                        let look = fields::Look { mono: true, bad: err.is_some(), ..Default::default() };
                        let line = err.as_ref().map(|e| (e.spoken(), true));
                        let typed = self.typed.node_new.entry(chain).or_default();
                        let (resp, hit) = st.field(ui, t(Key::NetRpcAdd), None, line, |ui, w| fields::joined(ui, typed, "https://\u{2026}", w, look, Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::ReadNetAdd), None).clicked())));
                        if resp.changed() {
                            self.ux.node_err.remove(&chain);
                        }
                        add = hit.unwrap_or(false) || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    });
                });
            });
        });
        if let Some(i) = gone {
            self.ux.node_err.remove(&chain);
            return Some(nodes.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, u)| u.clone()).collect());
        }
        if !add {
            return None;
        }
        let typed = self.typed.node_new.get(&chain).cloned().unwrap_or_default();
        if self.own_chain_node_refused(chain, &typed, nodes).is_some() {
            let said = crate::lang::both_of(|| self.own_chain_node_refused(chain, &typed, nodes).unwrap_or_default());
            self.ux.node_err.insert(chain, said);
            return None;
        }
        self.typed.node_new.remove(&chain);
        self.ux.node_err.remove(&chain);
        let url = typed.trim();
        let mut all = nodes.to_vec();
        all.push(url.strip_prefix(&format!("{chain}=")).unwrap_or(url).to_string());
        Some(all)
    }

    fn carry_nodes_set(&mut self, ctx: &egui::Context, nodes: Vec<String>, now: f64) {
        let Some(chain) = self.shell.desk.carry.as_ref().map(|c| c.record.chain_id) else { return };
        if self.shell.settings.chain(chain).is_some() {
            let a = self.own_chain_nodes_set(chain, &nodes);
            let r = self.act(a, now);
            if !self.own_chain_saved(&r) {
                return;
            }
        }
        if let Some(c) = self.shell.desk.carry.as_mut() {
            c.record.nodes = nodes;
            c.plan = None;
            c.said = None;
        }
        self.carry_plan_read(ctx);
    }

    fn pre_said(pre: crate::align::Pre, got: &Result<(), String>, p: &crate::align::Plan, name: &str, chain: u64) -> (Mark, String) {
        use crate::align::Pre;
        let gas = p.gas.map(|w| gas_said(Some(chain), &super::common::eth_held(w))).unwrap_or_default();
        match (pre, got) {
            (Pre::Nodes, Ok(())) => (Mark::Ok, fill1(Key::CarryPreNodesOk, &p.nodes.to_string())),
            (Pre::Gas, Ok(())) => (Mark::Ok, crate::lang_own::fill_named(Key::CarryPreGasOk, &[name, &gas], &[0])),
            (_, Ok(())) => (Mark::Ok, t(pre_rows(pre).1).to_string()),
            (Pre::Nodes, Err(w)) if w.split(crate::lang::DETAIL_JOIN).next() == Some(crate::align::R_FEW_NODES) => (Mark::Bad, fill1(Key::CarryPreNodesFew, &p.nodes.to_string())),
            (Pre::Gas, Err(w)) if w == crate::align::R_NO_GAS => (Mark::Bad, crate::lang_own::fill_chain(Key::CarryPreGasNone, name)),
            (_, Err(w)) => (Mark::Bad, why_said(w)),
        }
    }

    fn fee_widths(ui: &egui::Ui, rows: &[[String; 3]]) -> (f32, f32) {
        let wide = |head: Key, at: usize| {
            let cells = rows.iter().map(|r| galeed_ui::width::width_in(ui, &r[at], Type::MonoSmall.font())).fold(0.0_f32, f32::max);
            cells.max(galeed_ui::width::width_in(ui, t(head), Type::Small.font())) + galeed_ui::tokens::TAG_PAD
        };
        (wide(Key::CarryColCount, 1), wide(Key::CarryColFee, 2))
    }

    fn fee_table(ui: &mut egui::Ui, id: &str, head: &str, rows: Vec<[String; 3]>, with_head: bool, widths: (f32, f32)) {
        let cols = [table::col(head, table::Col::Fr(1.0)), table::col_r(t(Key::CarryColCount), table::Col::Px(widths.0)), table::col_r(t(Key::CarryColFee), table::Col::Px(widths.1))];
        let trs: Vec<table::Row> = rows.into_iter().map(|[a, b, c]| table::Row { cells: vec![table::Cell::Text(a), table::Cell::Mono(b), table::Cell::Mono(c)], click: false, gone: false, on: false }).collect();
        let _ = table::table(ui, id, &cols, with_head, &trs, "");
    }

    pub(super) fn carry_sheet(&mut self, ctx: &egui::Context, now: f64) {
        use crate::window::desk::studio::NeedFor;
        if let Some(c) = self.shell.desk.carry.as_mut() {
            c.hear();
        }
        let Some(cy) = self.shell.desk.carry.clone() else { return };
        let need = self.shell.desk.need.clone().filter(|n| n.of == NeedFor::Carry && n.to == cy.record.chain_id);
        let name = label_of(&cy.record);
        let reading = self.shell.desk.reading_now(crate::desk_task::Read::CarryPlan);
        let need_reading = self.shell.desk.reading_now(crate::desk_task::Read::CarryNeed);
        let running = cy.running;
        let run_view = running || cy.started() || cy.done();
        let unfinished = cy.unfinished();
        let need_view = !run_view && !cy.asked && need.as_ref().is_some_and(|n| n.shown);
        let editable = !running && !cy.done() && !cy.asked && !need_view;
        let title = if cy.done() { fill1(Key::SaidRestAdded, &name) } else { crate::lang_own::fill_chain(Key::CarryTitle, &name) };
        let sub = if need_view { crate::lang_own::fill_chain(Key::NeedSub, &name) } else { String::new() };
        let settings = self.shell.settings.clone();
        let data = self.shell.desk.data.clone();
        let given = need.as_ref().map(|n| n.given()).unwrap_or_default();
        let (mut cancel, mut next, mut back, mut go, mut done, mut resume, mut need_next, mut need_back) = (false, false, false, false, false, false, false, false);
        let mut launch = false;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("chain-carry", tk::SHEET_WIDE),
            self,
            |ui, me| {
                sheet::title(ui, &title, &sub);
                if run_view {
                    let now_at = cy.legs.iter().position(|(_, s)| !s.settled());
                    let indexed = cy.record.log_indexes.iter().any(|u| crate::chainx::log_index_in_use(&cy.record, u));
                    card::form(ui, |ui, f| {
                        for (i, (leg, state)) in cy.legs.iter().enumerate() {
                            let (mark, sub) = match state {
                                crate::align::LegState::Done => (Mark::Ok, t(Key::Done).to_string()),
                                crate::align::LegState::Held(w) => (Mark::Warn, why_said(w)),
                                crate::align::LegState::Failed(w) => (Mark::Bad, fill1(Key::CarryLegStopped, &why_said(w))),
                                crate::align::LegState::Unread(w) if !indexed => (Mark::Warn, format!("{} {}", fill1(Key::CarryLegUnread, &why_said(w)), t(Key::CarryTryIndex))),
                                crate::align::LegState::Unread(w) => (Mark::Warn, fill1(Key::CarryLegUnread, &why_said(w))),
                                crate::align::LegState::Todo if running && Some(i) == now_at => (Mark::Work, t(Key::GuildColInFlight).to_string()),
                                crate::align::LegState::Todo => (Mark::Todo, String::new()),
                            };
                            let ctx = ui.ctx().clone();
                            galeed_ui::mark::item(&ctx, ("carry-leg", &data, cy.record.chain_id, leg_label(*leg) as u32), || formrow::said(ui, f, Some(mark), t(leg_label(*leg)), &sub));
                        }
                    });
                    if unfinished && !running {
                        paint::text(ui, t(Key::CarryResumeSays), Type::Note, c(C::Ink2));
                    }
                    if let Some(w) = cy.said.as_ref().filter(|_| cy.legs.iter().all(|(_, s)| *s == crate::align::LegState::Todo)) {
                        states::banner(ui, states::Banner::Bad, &why_said(w), |_| ());
                    }
                } else if need_view {
                    launch = crate::window::desk::studio::need_cards(ui, &mut me.shell.desk);
                } else if cy.asked {
                    if let Some(p) = &cy.plan {
                        paint::text(ui, &crate::lang_own::fill_chain(Key::CarryIntro, &name), Type::Note, c(C::Ink2));
                        let mut seen: Vec<u64> = Vec::new();
                        for fee in &p.fees {
                            if !seen.contains(&fee.chain) {
                                seen.push(fee.chain);
                            }
                        }
                        let fee_of = |chain: u64, wei: &Result<u128, String>| match wei {
                            Ok(w) => gas_said(Some(chain), &super::common::eth_held(*w)),
                            Err(_) => t(Key::CarryFeeUnread).to_string(),
                        };
                        let tables: Vec<(u64, Vec<[String; 3]>)> = seen.iter().map(|chain| (*chain, p.fees.iter().filter(|f| f.chain == *chain).map(|f| [t(leg_label(f.leg)).to_string(), f.count.to_string(), fee_of(f.chain, &f.wei)]).collect())).collect();
                        let (count, wei, unread) = p.total();
                        let units: Vec<Option<&str>> = seen.iter().map(|c| gas_unit(Some(*c))).collect();
                        let unit = units.split_first().and_then(|(first, rest)| if rest.iter().all(|u| u == first) { *first } else { None });
                        let sum = super::chainpages::with_unit(&super::common::eth_held(wei), unit);
                        let total = if unread > 0 { format!("{} \u{b7} {}", sum, t(Key::CarryFeeUnread)) } else { sum };
                        let total_row = [t(Key::WalletTotals).to_string(), count.to_string(), total];
                        let every: Vec<[String; 3]> = tables.iter().flat_map(|(_, r)| r.iter().cloned()).chain(std::iter::once(total_row.clone())).collect();
                        let widths = Self::fee_widths(ui, &every);
                        for (chain, rows) in tables {
                            let label = if chain == cy.record.chain_id { name.clone() } else { chain_label(&settings, chain) };
                            Self::fee_table(ui, &format!("carry-fees-{chain}"), &crate::lang_own::fill_chain(Key::CarryOn, &label), rows, true, widths);
                        }
                        Self::fee_table(ui, "carry-fees-total", "", vec![total_row], false, widths);
                        if let Some(why) = &p.refused {
                            states::banner(ui, states::Banner::Bad, &why_said(why), |_| ());
                        }
                        if !p.left.is_empty() {
                            card::form(ui, |ui, f| {
                                let shown: Vec<String> = p.left.iter().map(|a| need.as_ref().and_then(|n| n.name_of(a)).map_or_else(|| crate::ledgerx::short(a), str::to_string)).collect();
                                formrow::said(ui, f, Some(Mark::Warn), &fill1(Key::CarryLeft, &p.left.len().to_string()), &crate::lang_own::fill_named(Key::CarryLeftSays, &[&name, &shown.join(", ")], &[0]));
                            });
                        }
                        if !p.earlier.is_empty() {
                            card::form(ui, |ui, f| {
                                for (title, words) in earlier_rows(&p.earlier, &me.shell.desk.tokens_on(cy.record.chain_id), cy.record.chain_id, &name) {
                                    formrow::said(ui, f, Some(Mark::Warn), &title, &words);
                                }
                            });
                        }
                        if !p.quotes_left.is_empty() {
                            card::form(ui, |ui, f| {
                                let shown: Vec<String> = p.quotes_left.iter().map(|q| crate::tokens::label_in(&me.shell.desk.tokens_on(q.chain), &q.token).unwrap_or_else(|| crate::ledgerx::short(&q.token))).collect();
                                formrow::said(ui, f, Some(Mark::Warn), &fill1(Key::CarryQuotesLeft, &p.quotes_left.len().to_string()), &crate::lang_own::fill_named(Key::CarryQuotesLeftSays, &[&name, &shown.join(", ")], &[0]));
                            });
                        }
                    }
                } else {
                    card::form(ui, |ui, f| {
                        for pre in crate::align::Pre::ALL {
                            let head = t(pre_rows(pre).0);
                            let got = cy.plan.as_ref().and_then(|p| p.pre.iter().find(|(k, _)| *k == pre).map(|(_, r)| (p, r.clone())));
                            let (mark, sub) = match &got {
                                Some((p, r)) => Self::pre_said(pre, r, p, &name, cy.record.chain_id),
                                None => (Mark::Busy, String::new()),
                            };
                            let ctx = ui.ctx().clone();
                            galeed_ui::mark::item(&ctx, ("carry-pre", &data, cy.record.chain_id, pre_rows(pre).0 as u32), || formrow::said(ui, f, Some(mark), head, &sub));
                        }
                    });
                }
                if editable {
                    ui.add_space(tk::S2);
                    me.carry_nodes(ui, cy.record.chain_id, &cy.record.nodes)
                } else {
                    None
                }
            },
            |ui, me| {
                if run_view {
                    if cy.done() {
                        done = page::Page::new().primary(ui, t(Key::WizFinish)).1.clicked();
                    } else if unfinished && !running {
                        resume = page::Page::new().primary(ui, t(Key::TenureContinue)).1.clicked();
                        cancel = foot_leave(ui, t(Key::ToastClose), true);
                    } else {
                        cancel = foot_leave(ui, t(Key::ToastClose), true);
                    }
                } else if need_view {
                    let can = me.shell.desk.need.as_ref().is_some_and(|n| n.can_go(need_reading));
                    need_next = key::show(ui, key::Key::new(t(Key::WizardNext), Role::Primary).enabled(can)).clicked();
                    need_back = foot_leave(ui, t(Key::OldDataBack), true);
                } else if cy.asked {
                    let fresh = cy.plan.as_ref().is_some_and(|p| p.ready() && p.given == given);
                    go = key::show(ui, key::Key::new(t(Key::CarryGo), Role::Primary).enabled(fresh && !reading)).clicked();
                    back = foot_leave(ui, t(Key::OldDataBack), true);
                } else {
                    let ready = cy.plan.as_ref().is_some_and(|p| p.ready());
                    next = key::show(ui, key::Key::new(t(Key::WizardNext), Role::Primary).enabled(ready && !reading)).clicked();
                    cancel = foot_cancel(ui, true);
                }
            },
        );
        if let Some(nodes) = out.body {
            self.carry_nodes_set(ctx, nodes, now);
            return;
        }
        if need_view {
            crate::window::desk::studio::need_tick(ctx, &mut self.shell.desk, launch);
        }
        if cancel || out.esc {
            self.shell.desk.carry = None;
            self.shell.desk.need = None;
            self.shell.desk.aligned = None;
        } else if done {
            self.shell.desk.carry = None;
            self.shell.desk.need = None;
            self.shell.desk.aligned = None;
            let _ = self.act(Action::ReadChains, now);
        } else if back {
            if let Some(m) = self.shell.desk.carry.as_mut() {
                m.asked = false;
            }
        } else if need_back {
            if let Some(n) = self.shell.desk.need.as_mut() {
                n.shown = false;
            }
        } else if next {
            match self.shell.desk.need.as_mut().filter(|n| n.of == NeedFor::Carry && n.rows()) {
                Some(n) => n.shown = true,
                None => {
                    if let Some(m) = self.shell.desk.carry.as_mut() {
                        m.asked = true;
                    }
                }
            }
        } else if need_next {
            if let Some(m) = self.shell.desk.carry.as_mut() {
                m.asked = true;
                m.plan = None;
            }
            self.carry_plan_read(ctx);
        } else if go || resume {
            self.carry_go(ctx);
        }
    }

    pub(super) fn align_read(&mut self, ctx: &egui::Context) {
        let Some(seat) = self.own_seat_now() else { return };
        crate::desk_action::read(&mut self.shell.desk, Some(ctx), true, crate::desk_task::Read::ChainAlign, move || {
            let shown = crate::align::check(&seat);
            crate::owed::checked(&seat.data, &seat.account, &shown);
            Box::new(move |s: &mut crate::state::Shell| s.aligned = Some(shown))
        });
    }

    pub(super) fn align_card(&mut self, ui: &mut egui::Ui) {
        let set = crate::placing::set_of(&self.shell.settings);
        if set.len() < 2 || self.shell.desk.key().is_none() {
            return;
        }
        let reading = self.shell.desk.reading_now(crate::desk_task::Read::ChainAlign);
        let fixing = self.shell.desk.worker.busy();
        if self.shell.desk.aligned.is_none() && !reading {
            self.align_read(ui.ctx());
        }
        let shown = self.shell.desk.aligned.clone();
        let settings = self.shell.settings.clone();
        let seat = self.shell.settings.role;
        let all_says = match seat {
            crate::roles::Role::Judge => Key::AlignAllJudge,
            crate::roles::Role::Guild => Key::AlignAllGuild,
            crate::roles::Role::Verifier => Key::AlignAllVerifier,
        };
        let (mut again, mut fix, mut price, mut flip) = (false, false, false, false);
        let on_home = crate::placing::rulings_on_home(&settings);
        card::section(ui, t(Key::AlignTitle), "", |ui| {
            card::form(ui, |ui, f| match &shown {
                None => {
                    f.row_with(ui, Some(Mark::Busy), t(Key::AlignTitle), "", card::Value::None, |_| ());
                    for said in crate::window::desk::owed_said(&self.shell.desk, |_| true) {
                        f.row_with(ui, Some(Mark::Warn), &said, "", card::Value::None, |_| ());
                    }
                }
                Some(s) if s.aligned() => {
                    f.row_with(ui, Some(Mark::Ok), t(Key::AlignAll), t(all_says), card::Value::None, |_| ());
                }
                Some(s) => {
                    for chain in &set {
                        let rows: Vec<&crate::align::Row> = s.rows.iter().filter(|r| r.chain == *chain && r.have != crate::align::Have::In).collect();
                        if rows.is_empty() {
                            f.row_with(ui, Some(Mark::Ok), &chain_label(&settings, *chain), t(all_says), card::Value::None, |_| ());
                            continue;
                        }
                        for r in rows {
                            let head = format!("{} \u{b7} {}", chain_label(&settings, *chain), t(r.thing.label()));
                            let (mark, sub) = match &r.have {
                                crate::align::Have::Unread(w) => (Mark::Bad, fill1(Key::SetReadFailedNow, &why_said(w))),
                                crate::align::Have::Absent => (Mark::Warn, t(Key::AlignLackNone).to_string()),
                                crate::align::Have::Lack(ids) if galeed::hexform::is_hex20(&ids.first().cloned().unwrap_or_default()) && r.thing == crate::align::Thing::Moves => (Mark::Warn, fill1(Key::AlignLackKey, &crate::ledgerx::short(&ids[0]))),
                                crate::align::Have::Lack(ids) => match r.thing {
                                    crate::align::Thing::Moves | crate::align::Thing::Amanah => (Mark::Warn, fill1(Key::AlignLackEntries, &ids.len().to_string())),
                                    crate::align::Thing::Doc => (Mark::Warn, t(Key::AlignLackDoc).to_string()),
                                    crate::align::Thing::Rulings => (Mark::Todo, fill1(Key::AlignLackRulings, &ids.len().to_string())),
                                    crate::align::Thing::Members => (Mark::Warn, fill1(Key::AlignLackMembers, &ids.iter().map(|a| crate::ledgerx::short(a)).collect::<Vec<_>>().join(", "))),
                                    _ => (Mark::Warn, t(Key::AlignLackSame).to_string()),
                                },
                                crate::align::Have::In => (Mark::Ok, String::new()),
                            };
                            formrow::said(ui, f, Some(mark), &head, &sub);
                        }
                    }
                }
            });
            if let Some(sh) = &shown {
                if !sh.unquoted.is_empty() {
                    card::form(ui, |ui, f| {
                        for (chain, venue) in &sh.unquoted {
                            let head = format!("{} \u{b7} {}", chain_label(&settings, *chain), crate::ledgerx::short(venue));
                            if f.go(ui, &head, t(Key::AlignUnquoted), true, "").clicked() {
                                price = true;
                            }
                        }
                    });
                }
            }
            let lacking = shown.as_ref().map_or(0, |s| s.lacking().len());
            ui.add_space(tk::S2);
            ui.horizontal(|ui| {
                again = key::key(ui, t(Key::AlignRecheck), Role::Secondary, !reading && !fixing).clicked();
                let words = if lacking > 0 { fill1(Key::AlignFixN, &lacking.to_string()) } else { t(Key::AlignFix).to_string() };
                fix = key::show(ui, key::Key::new(&words, Role::Primary).enabled(lacking > 0 && !reading && !fixing).why(t(Key::AlignNothing))).clicked();
            });
            if seat == crate::roles::Role::Judge {
                ui.add_space(tk::S4);
                card::form(ui, |ui, f| {
                    f.key("rulings-home");
                    flip = f.switch(ui, t(Key::AlignRulingsHome), "", on_home, true);
                    f.note(ui, t(Key::AlignRulingsHomeSays));
                });
            }
        });
        if flip {
            if let Err(f) = self.shell.may_save_settings().and_then(|()| crate::own::turn_rulings(&mut self.shell, !on_home)) {
                self.shell.trouble(f);
            }
            again = true;
        }
        if again {
            self.shell.desk.aligned = None;
            self.align_read(ui.ctx());
        }
        if price {
            self.shell.desk.studio_tab = 2;
            self.shell.desk.go_wanted = Some(crate::state::Go::Page(crate::state::Page::Studio));
        }
        if fix {
            let what = crate::work::DeskJob::AlignFix { role: seat, only: None, entry: None, at: crate::window::desk::now() };
            let _ = crate::desk_action::apply(&mut self.shell.desk, Some(ui.ctx()), crate::desk_action::Action::Desk { what });
        }
    }

    pub(super) fn carry_entry(&mut self, ui: &mut egui::Ui) {
        if self.shell.desk.carry.is_some() || self.shell.desk.key().is_none() {
            return;
        }
        let Some(half) = crate::align::half_added(&self.shell.settings).cloned() else { return };
        let mut open = false;
        card::form(ui, |ui, f| open = f.go(ui, &crate::lang_own::fill_chain(Key::CarryTitle, &label_of(&half)), "", true, "").clicked());
        if open {
            self.carry_open(ui.ctx(), half);
        }
    }
}

pub fn earlier_rows(all: &[crate::moves::Earlier], coins: &crate::tokens::Coins, chain: u64, name: &str) -> Vec<(String, String)> {
    let kept: Vec<String> = all.iter().filter(|e| e.kept()).map(|e| earlier_words(e, coins, chain)).collect();
    let unread: Vec<String> = all.iter().filter(|e| !e.unread.is_empty()).map(|e| unread_words(e, coins, chain)).collect();
    let row = |head: Key, says: Key, words: &[String]| (!words.is_empty()).then(|| (fill1(head, &words.len().to_string()), crate::lang_own::fill_named(says, &[name, &words.join("; ")], &[0])));
    [row(Key::CarryEarlier, Key::CarryEarlierSays, &kept), row(Key::CarryEarlierUnread, Key::CarryEarlierUnreadSays, &unread)].into_iter().flatten().collect()
}

fn unread_words(e: &crate::moves::Earlier, coins: &crate::tokens::Coins, chain: u64) -> String {
    let what = |k: &crate::moves::What| match k {
        crate::moves::What::Record => t(Key::CarryEarlierRecord).to_string(),
        crate::moves::What::Balance(token) if token == crate::moves::NATIVE => fill1(Key::CarryEarlierBalance, gas_unit(Some(chain)).unwrap_or("gas")),
        crate::moves::What::Balance(token) => fill1(Key::CarryEarlierBalance, &crate::tokens::label_in(coins, token).unwrap_or_else(|| crate::ledgerx::short(token))),
    };
    let mut whys: Vec<String> = e.unread.iter().map(|(_, why)| why_said(why)).collect();
    whys.dedup();
    crate::lang::with_detail(&format!("{} ({})", crate::ledgerx::short(&e.key), e.unread.iter().map(|(k, _)| what(k)).collect::<Vec<_>>().join(", ")), whys.join("; "))
}

pub fn earlier_words(e: &crate::moves::Earlier, coins: &crate::tokens::Coins, chain: u64) -> String {
    let short = crate::ledgerx::short(&e.key);
    let held = e.holds.iter().map(|(token, amount)| match amount.parse::<u128>() {
        Ok(wei) if token == crate::moves::NATIVE => crate::own::gas_said(Some(chain), &crate::window::common::eth_cap(wei)),
        Ok(units) => crate::money::show(coins, token, &crate::money::Raw::units(units)),
        Err(_) => amount.clone(),
    });
    let words: Vec<String> = e.entered.then(|| t(Key::CarryEarlierRecord).to_string()).into_iter().chain(held).collect();
    format!("{short} ({})", words.join(", "))
}

#[cfg(test)]
mod fee_table_tests {
    #[test]
    fn the_count_and_fee_columns_are_as_wide_as_their_widest_cell_and_one_width_serves_every_table() {
        let ctx = egui::Context::default();
        let widest_fee = format!("{} \u{b7} {}", super::gas_said(None, "0.000309"), crate::lang::t(crate::lang::Key::CarryFeeUnread));
        let rows = vec![[crate::lang::t(crate::lang::Key::CarryLegAmanah).to_string(), "1".to_string(), super::gas_said(None, "0.000112")], [crate::lang::t(crate::lang::Key::WalletTotals).to_string(), "12".to_string(), widest_fee.clone()]];
        let _ = ctx.run_ui(Default::default(), |ui| {
            {
                let (count, fee) = super::Win::fee_widths(ui, &rows);
                let wide = |s: &str, t: galeed_ui::tokens::Type| galeed_ui::width::width_in(ui, s, t.font());
                assert!(count >= wide("12", galeed_ui::tokens::Type::MonoSmall) && count >= wide(crate::lang::t(crate::lang::Key::CarryColCount), galeed_ui::tokens::Type::Small));
                assert!(fee >= wide(&widest_fee, galeed_ui::tokens::Type::MonoSmall), "the widest fee is not cut");
                assert!(fee < 320.0 && count < 120.0, "the name column keeps the rest of the sheet");
                assert_eq!(super::Win::fee_widths(ui, &rows), (count, fee), "the same rows give the same widths to each table");
            }
        });
    }
}

pub(super) fn action_word(a: &Action) -> Option<Key> {
    Some(match a {
        Action::SelfCheck => Key::DoSelfCheck,
        Action::CheckUpdate => Key::UpdateCheckGo,
        Action::FetchUpdate => Key::UpdateFetchGo,
        Action::OpenUpdate => Key::UpdateInstall,
        Action::Measure => Key::DoMeasure,
        Action::ConfirmIdentity { .. } => Key::WizKeyTitle,
        Action::ImportIdentity { .. } => Key::IdDoImportGo,
        Action::SwitchIdentity { .. } => Key::IdSwitchTitle,
        Action::DeleteIdentity { .. } => Key::IdDoDeleteGo,
        Action::SetPin { .. } => Key::WizPinTitle,
        Action::Unlock { .. } => Key::ActUnlock,
        Action::Reseal { .. } => Key::ActReseal,
        Action::ChangePin { .. } => Key::ChangePinTitle,
        Action::RecoverWords { .. } => Key::ActRecoverWords,
        Action::RecoverKeystore { .. } => Key::PinByFile,
        Action::RevealWords { .. } => Key::IdWordsTitle,
        Action::BackupKey { .. } => Key::IdDoBackupGo,
        Action::SetPrimary { .. } => Key::PrimaryTitle,
        Action::ExportBackup { .. } => Key::BackupExportTitle,
        Action::PeekBackup { .. } => Key::ActPeekBackup,
        Action::RestoreBackup { .. } => Key::ActRestoreBackup,
        Action::MigrateHome { .. } => Key::DoMigrate,
        Action::Reconcile => Key::DoReconcile,
        Action::ReadChain => Key::DoReadChain,
        Action::ReadLedger => Key::TaskLedger,
        Action::Audit => Key::TaskAudit,
        Action::EstimateGas { .. } => Key::ActEstimateGas,
        Action::SendBatch { .. } => Key::U3SendGo,
        Action::BumpFee { .. } => Key::ActBumpFee,
        Action::CheckTail { .. } => Key::TaskCheckTail,
        Action::SetCliPath { on: true } => Key::SetCliPath,
        Action::SetCliPath { on: false } => Key::ActCliPathOff,
        Action::SetCliAlone { .. } => Key::ActCliAlone,
        Action::AddChain { .. } => Key::ChainAddNetwork,
        Action::ChooseChain { .. } => Key::ActChooseChain,
        Action::CheckChain { .. } => Key::TaskChainCheck,
        Action::ReadChains => Key::TaskChainReads,
        Action::ReadChainGas => Key::TaskChainGas,
        Action::FaceConsent { .. } => Key::ActFaceConsent,
        Action::CliPassAdd { .. } => Key::CliPassAddGo,
        Action::Show(_)
        | Action::Quit
        | Action::SwitchRole { .. }
        | Action::ReadIdentities
        | Action::NewIdentity
        | Action::DropFresh
        | Action::NameIdentity { .. }
        | Action::ResetEmptyKeybox
        | Action::SetMachineAside
        | Action::Lock
        | Action::HideWords
        | Action::SetAutoLock { .. }
        | Action::Peek { .. }
        | Action::Resume
        | Action::CatchUp
        | Action::ChooseNetwork { .. }
        | Action::OpenHome { .. }
        | Action::ChangeHome { .. }
        | Action::SetCap { .. }
        | Action::SetEndpoints { .. }
        | Action::SetLogAsks { .. }
        | Action::Genesis { .. }
        | Action::Adopt { .. }
        | Action::OpenEntry { .. }
        | Action::Annotate { .. }
        | Action::SetAuditEvery { .. }
        | Action::SetAutoAnchor { .. }
        | Action::QueueEntry { .. }
        | Action::SetLang { .. }
        | Action::SetZone { .. }
        | Action::SetAppearance { .. }
        | Action::TakeWriter
        | Action::ReadCliPath
        | Action::SetCliAnchor { .. }
        | Action::SetCliDesktop { .. }
        | Action::SetUpdateCheck { .. }
        | Action::SetUpdateFetch { .. }
        | Action::SetUpdateSmall { .. }
        | Action::CancelUpdate
        | Action::CliAloneOff
        | Action::SendAsked { .. }
        | Action::SetProxy { .. }
        | Action::Desk(_)
        | Action::SetRestMode { .. }
        | Action::AddRest { .. }
        | Action::RemoveRest { .. }
        | Action::AddLogIndex { .. }
        | Action::RemoveLogIndex { .. }
        | Action::RemoveChain { .. }
        | Action::ListChains
        | Action::CliPassDrop { .. } => return None,
    })
}

pub fn engage_said(e: &crate::panel::Engaging, chain: &str) -> String {
    let at = if e.of > 1 { format!("{}/{}", e.at, e.of) } else { String::new() };
    let said = if e.step == crate::panel::Step::Send { Key::EngageSending } else { Key::EngageReading };
    fill2(said, &at, chain).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn head_fixed(fixed: bool, homeable: bool, removable: bool) -> bool {
    fixed || !(homeable || removable)
}

#[cfg(test)]
mod head_tests {
    #[test]
    fn a_chain_head_offers_its_menu_only_when_something_in_it_can_be_pressed() {
        assert!(super::head_fixed(false, false, false), "victim: one opening a menu whose only row is greyed out");
        assert!(!super::head_fixed(false, true, false));
        assert!(!super::head_fixed(false, false, true));
        assert!(super::head_fixed(true, true, true), "test mode gives no menu");
    }

    #[test]
    fn the_last_node_taken_off_a_card_still_says_which_chain_it_was() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x60u8; 16], "judge");
        let shell = super::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        let win = super::fresh_win(shell, super::Typed::default(), super::Ux::default());
        let said = |urls: &[&str]| match win.own_chain_nodes_set(10, &urls.iter().map(|u| u.to_string()).collect::<Vec<_>>()) {
            super::Action::SetEndpoints { specs } => specs,
            other => panic!("the nodes set: {other:?}"),
        };
        assert_eq!(said(&[]), "10=", "victim: one who removes the last node of an added network and loses every node of the first");
        assert_eq!(said(&["https://a.example", "https://b.example"]), "10=https://a.example 10=https://b.example");
    }
}

pub fn probe_add_network(ctx: &egui::Context, shell: Shell, cells: Vec<String>, retyped: &[(&str, &str)], width: f32, height: f32) -> (Shell, Vec<Vec<String>>) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(crate::nav::Section::Network), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    win.chain_sheet_open(None);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> Vec<Drawn> {
        let mut out = egui::FullOutput::default();
        for events in [events, Vec::new(), Vec::new(), Vec::new()] {
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
            out = ctx.run_ui(input, |ui| win.draw(ui));
        }
        let in_sight: Vec<bool> = out.shapes.iter().filter_map(|c| match &c.shape { egui::Shape::Text(s) => Some(c.clip_rect.intersect(screen).contains(s.visual_bounding_rect().center())), _ => None }).collect();
        texts_of(&out).into_iter().zip(in_sight).filter(|(d, seen)| *seen || d.text.is_empty()).map(|(d, _)| d).collect()
    };
    let words = |drawn: &[Drawn]| drawn.iter().map(|d| d.text.clone()).collect::<Vec<_>>();
    let mut said = vec![words(&run(&mut win, Vec::new()))];
    win.ux.chain_tab = win.own_chain_presets().len();
    win.chain_cells_put(super::chainpages::CellsAt::Sheet, cells);
    let mut drawn = run(&mut win, Vec::new());
    said.push(words(&drawn));
    for (from, to) in retyped {
        if let Some(at) = drawn.iter().find(|d| d.text == *from).map(|d| d.rect.left_center() + egui::vec2(2.0, 0.0)) {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
            let _ = run(&mut win, vec![egui::Event::PointerMoved(at), press(true)]);
            let _ = run(&mut win, vec![press(false)]);
            let _ = run(&mut win, vec![key(egui::Key::A, egui::Modifiers::COMMAND)]);
            drawn = run(&mut win, vec![if to.is_empty() { key(egui::Key::Backspace, egui::Modifiers::NONE) } else { egui::Event::Text(to.to_string()) }]);
        }
        said.push(words(&drawn));
    }
    (win.shell, said)
}

#[cfg(test)]
mod earlier_key_tests {
    use crate::moves::{Earlier, What, NATIVE};

    #[test]
    fn what_an_old_key_holds_and_what_did_not_read_are_two_lines_and_neither_hides_the_other() {
        let e = Earlier { holds: vec![(NATIVE.to_string(), "7".to_string())], unread: vec![(What::Record, "net.timeout".into())], ..Earlier::default() };
        let rows = super::earlier_rows(std::slice::from_ref(&e), &crate::tokens::Coins::default(), 10, "OP Mainnet");
        assert_eq!(rows.len(), 2, "victim: a judge told only that something was not read, while the old key's money was: {rows:?}");
        assert!(rows[1].1.contains(crate::lang::t(crate::lang::Key::CarryEarlierRecord)), "{rows:?}");
        let whole = Earlier { unread: Vec::new(), ..e };
        assert_eq!(super::earlier_rows(&[whole], &crate::tokens::Coins::default(), 10, "OP Mainnet").len(), 1);
    }
}
