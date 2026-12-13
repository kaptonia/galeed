use super::*;
use super::own::{gas_said, why_said, OwnChainPress};
use crate::bridge::{self, Amount, Gate, Row, Sheet};
use crate::desk_task::Read;
use galeed_ethbridge::judge::State;

fn chain_name(s: &crate::settings::Settings, chain: u64) -> String {
    let name = s.chain(chain).and_then(|c| c.name.clone()).or_else(|| crate::own::chain_named(chain));
    name.unwrap_or_else(|| fill1(Key::ChainNumbered, &chain.to_string()))
}

fn state_said(s: &crate::settings::Settings, r: &Row) -> String {
    let to = chain_name(s, r.flow.to);
    if let Some((name, detail)) = &r.unread {
        return why_said(&crate::lang::with_detail(name, detail));
    }
    match r.state {
        State::Signing => t(Key::BridgeSigning).to_string(),
        State::Sent => t(Key::BridgeSent).to_string(),
        State::Arriving => t(Key::BridgeArriving).to_string(),
        State::Late => t(Key::BridgeLate).to_string(),
        State::Unfinished => fill1(Key::BridgeUnfinished, &to),
        State::Failed => fill1(Key::BridgeFailed, &to),
    }
}

fn amount_said(chain: u64, wei: &str) -> String {
    match wei.parse::<u128>() {
        Ok(w) => gas_said(Some(chain), &bridge::eth_text(w)),
        Err(_) => wei.to_string(),
    }
}

pub(super) fn lines(s: &crate::settings::Settings, rows: &[&Row]) -> Vec<crate::ethbridge::Line> {
    rows.iter()
        .map(|r| {
            let head = fill2(Key::BridgeLineHead, &amount_said(r.flow.from, &r.flow.amount), &chain_name(s, r.flow.to));
            let warn = r.unread.is_some() || matches!(r.state, State::Late | State::Failed | State::Unfinished);
            let late = matches!(r.state, State::Late | State::Unfinished) && !r.tx().is_empty();
            crate::ethbridge::Line { id: r.flow.id.clone(), head, sub: state_said(s, r), warn, late }
        })
        .collect()
}

impl Win {
    fn bridge_shown(&self) -> Option<&bridge::Shown> {
        let me = self.shell.desk.account()?;
        self.shell.desk.bridge.as_ref().filter(|b| b.account.eq_ignore_ascii_case(&me))
    }

    pub(super) fn bridge_rows(&self, ui: &mut egui::Ui, f: &mut card::Form, chain: u64) -> Option<OwnChainPress> {
        let shown = self.bridge_shown()?;
        let mut press = None;
        if let Some(g) = shown.gate(chain) {
            let to = g.to().unwrap_or_default();
            let why = g.refusal().map(|w| why_said(&w)).unwrap_or_default();
            let open = matches!(g, Gate::Open { .. }) && !self.shell.desk.worker.busy();
            f.key(("chain-bridge", chain));
            if f.go(ui, t(Key::BridgeToOp), "", open, &why).clicked() {
                press = Some(OwnChainPress::Bridge(chain, to));
            }
        }
        let rows: Vec<&Row> = shown.on(chain).into_iter().filter(|r| r.flow.from == chain).collect();
        let lines = lines(&self.shell.settings, &rows);
        if let Some(i) = super::ethbridge::flow_lines(ui, f, chain, &lines, t(Key::BridgeCopyTx)) {
            if let Some(r) = rows.get(i) {
                ui.ctx().copy_text(r.tx());
                press = Some(OwnChainPress::Copied);
            }
        }
        press
    }

    pub(super) fn bridge_auto(&mut self, ctx: &egui::Context) {
        if self.shell.desk.account().is_none() {
            return;
        }
        match bridge::reread(self.bridge_shown(), self.shell.desk.reading_now(Read::Bridge), crate::window::desk::now()) {
            bridge::Reread::Now => self.bridge_read(ctx),
            bridge::Reread::In(secs) => ctx.request_repaint_after(std::time::Duration::from_secs(secs)),
            bridge::Reread::No => {}
        }
    }

    fn bridge_read(&mut self, ctx: &egui::Context) {
        let Some(account) = self.shell.desk.account() else { return };
        let data = self.shell.desk.data.clone();
        crate::desk_action::read(&mut self.shell.desk, Some(ctx), true, Read::Bridge, move || {
            let shown = bridge::seen(&data, &account, crate::window::desk::now());
            Box::new(move |s: &mut crate::state::Shell| s.bridge = Some(shown))
        });
    }

    fn bridge_try(&mut self, ctx: &egui::Context) {
        let Some(sh) = self.shell.desk.bridge_sheet.clone() else { return };
        let (Ok(Some(amount)), Some(account), Some(me)) = (sh.asked(), self.shell.desk.account(), self.shell.desk.key().map(str::to_string)) else { return };
        let data = self.shell.desk.data.clone();
        let w = self.shell.desk.line_on(sh.from);
        crate::desk_action::read(&mut self.shell.desk, Some(ctx), true, Read::BridgeTrial, move || {
            let got = bridge::trial(&data, &account, &me, &w, amount);
            Box::new(move |s: &mut crate::state::Shell| {
                if let Some(x) = s.bridge_sheet.as_mut() {
                    if let (Amount::All, Ok(tr)) = (amount, &got) {
                        if x.all {
                            x.typed = bridge::eth_text(tr.amount);
                        }
                    }
                    x.trial = Some((amount, got));
                }
            })
        });
    }

    pub(super) fn bridge_sheet(&mut self, ctx: &egui::Context, now: f64) {
        let _ = now;
        let Some(sh) = self.shell.desk.bridge_sheet.clone() else { return };
        let trying = self.shell.desk.reading_now(Read::BridgeTrial);
        let busy = self.shell.desk.worker.busy();
        if !trying && !busy && sh.tried().is_none() && matches!(sh.asked(), Ok(Some(_))) {
            self.bridge_try(ctx);
        }
        let settings = self.shell.settings.clone();
        let (from, to) = (sh.from, sh.to);
        let tried = sh.tried().cloned();
        let have = match &tried {
            Some(Ok(tr)) => Some(format!("{} {}", t(Key::BridgeHave), gas_said(Some(from), &super::common::eth_held(tr.held)))),
            _ => None,
        };
        let bad = match (sh.asked(), &tried) {
            (Err(why), _) => Some(why_said(why)),
            (_, Some(Err(why))) => Some(why_said(why)),
            _ => None,
        };
        let mut typed = sh.typed.clone();
        let (mut all, mut go, mut back) = (false, false, false);
        let mut edited = false;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("chain-bridge", tk::SHEET_WIDE),
            self,
            |ui, _| {
                sheet::title(ui, t(Key::BridgeSheetTitle), "");
                card::form(ui, |ui, f| {
                    for row in crate::ethbridge::sheet(from, to) {
                        let (head, said) = match row {
                            crate::ethbridge::SheetRow::From(c) => (t(Key::TenureSucceedFrom).to_string(), chain_name(&settings, c)),
                            crate::ethbridge::SheetRow::To(c) => (t(Key::BridgeTo).to_string(), chain_name(&settings, c)),
                            crate::ethbridge::SheetRow::Route(c) => (t(Key::BridgeRoute).to_string(), fill1(Key::BridgeRouteOf, &chain_name(&settings, c))),
                            crate::ethbridge::SheetRow::Arrive { .. } => (t(Key::BridgeArrive).to_string(), t(Key::BridgeArriveOp).to_string()),
                            crate::ethbridge::SheetRow::Txs(c) => (t(Key::BridgeTxs).to_string(), fill1(Key::BridgeTxsOne, &chain_name(&settings, c))),
                        };
                        f.key(("chain-bridge-row", head.clone()));
                        let _ = f.info(ui, &head, card::Show::Text(&said));
                    }
                    if let Some(Ok(tr)) = &tried {
                        f.key("chain-bridge-fee");
                        let _ = f.info(ui, t(Key::StampGas), card::Show::Text(&gas_said(Some(from), &super::common::eth_held(tr.fee_cap))));
                    }
                });
                ui.add_space(tk::S2);
                fields::stack(ui, |ui, st| {
                    let line = bad.as_deref().map(|b| (b, true)).or(have.as_deref().map(|h| (h, false)));
                    let look = fields::Look { mono: true, bad: bad.is_some(), ..Default::default() };
                    let (resp, hit) = st.field(ui, t(Key::BridgeAmount), None, line, |ui, w| fields::joined(ui, &mut typed, "0", w, look, Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::U3FilterAll), None).clicked())));
                    edited = resp.changed();
                    all = hit.unwrap_or(false);
                });
                if let Some(said) = &sh.said {
                    states::banner(ui, states::Banner::Bad, &why_said(said), |_| ());
                }
            },
            |ui, _| {
                let ready = matches!(tried, Some(Ok(_))) && !busy && !trying;
                go = key::show(ui, key::Key::new(t(Key::BridgeDepositKey), Role::Primary).enabled(ready)).clicked();
                back = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
            },
        );
        if back || out.esc {
            self.shell.desk.bridge_sheet = None;
            return;
        }
        if let Some(x) = self.shell.desk.bridge_sheet.as_mut() {
            if edited {
                x.typed = typed;
                x.all = false;
                x.said = None;
            }
            if all {
                x.all = true;
                x.said = None;
            }
        }
        if go {
            let Some(amount) = self.shell.desk.bridge_sheet.as_ref().and_then(|x| x.asked().ok().flatten()) else { return };
            if let Some(x) = self.shell.desk.bridge_sheet.as_mut() {
                x.said = None;
            }
            let what = crate::work::Signing::Bridge { wire: self.shell.desk.line_on(from), amount, now: crate::window::desk::now() };
            let _ = crate::desk_action::apply(&mut self.shell.desk, Some(ctx), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
    }

    pub(super) fn bridge_open(&mut self, from: u64, to: u64) {
        self.shell.desk.bridge_sheet = Some(Sheet::new(from, to));
    }
}
