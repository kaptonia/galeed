use super::*;
use super::own::{gas_said, why_said, OwnChainPress};
use crate::bridge::{self, Amount, Gate, Row, Sheet};
use crate::desk_task::Read;
use crate::deskcore::bridge::{lines, KEY_COPY, KEY_NEXT};

use crate::deskcore::bridge::chain_name;

fn gate_said(s: &crate::settings::Settings, g: &Gate) -> String {
    let named = |code: &str, to: u64| why_said(&crate::lang::with_detail(code, &chain_name(s, to)));
    match g {
        Gate::NotHome { to } => named(bridge::R_NOT_HOME, *to),
        Gate::NoBridge { to } => named(bridge::R_NO_BRIDGE, *to),
        Gate::InFlight { to } => named(bridge::R_IN_FLIGHT, *to),
        other => other.refusal().map(|w| why_said(&w)).unwrap_or_default(),
    }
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
            let why = gate_said(&self.shell.settings, &g);
            let open = matches!(g, Gate::Open { .. }) && !self.shell.desk.worker.busy();
            f.key(("chain-bridge", chain));
            let entry = if bridge::goes_back_from(chain) { t(Key::WdToMain).to_string() } else if to == 0 { t(Key::BridgeDepositKey).to_string() } else { crate::lang_own::fill_chain(Key::BridgeToChain, &chain_name(&self.shell.settings, to)) };
            if f.go(ui, &entry, "", open, &why).clicked() {
                press = Some(OwnChainPress::Bridge(chain, to));
            }
        }
        let rows: Vec<&Row> = shown.on(chain).into_iter().filter(|r| r.flow.from == chain).collect();
        let (lines, acts): (Vec<crate::ethbridge::Line>, Vec<Vec<&'static str>>) = lines(&self.shell.settings, &rows, self.shell.desk.worker.busy()).into_iter().unzip();
        if let Some((i, k)) = super::ethbridge::flow_lines(ui, f, chain, &lines) {
            match (rows.get(i), acts.get(i).and_then(|a| a.get(k)).copied()) {
                (Some(r), Some(KEY_COPY)) => {
                    ui.ctx().copy_text(r.tx());
                    press = Some(OwnChainPress::Copied);
                }
                (Some(r), Some(KEY_NEXT)) => press = Some(OwnChainPress::BridgeNext(r.flow.id.clone())),
                _ => {}
            }
        }
        press
    }

    pub(super) fn bridge_auto(&mut self, ctx: &egui::Context) {
        if self.shell.desk.account().is_none() {
            return;
        }
        match bridge::reread(self.bridge_shown(), self.shell.desk.reading_now(Read::Bridge), crate::window::desk::now(), &self.shell.desk.chains_now()) {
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
            let got = bridge::trial(&data, &account, &me, &w, amount, None);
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
        let going_back = bridge::goes_back_from(from);
        let wait = tried.as_ref().and_then(|t| t.as_ref().ok()).and_then(|t| t.back.as_ref()).map(|b| b.claim_after);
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
                let title = if going_back { t(Key::WdSheetTitle).to_string() } else { crate::lang_own::fill_chain(Key::BridgeSheetTitleTo, &chain_name(&settings, to)) };
                sheet::title(ui, &title, "");
                card::form(ui, |ui, f| {
                    for row in crate::ethbridge::sheet(from, to) {
                        let (head, said) = match row {
                            crate::ethbridge::SheetRow::From(c) => (t(Key::TenureSucceedFrom).to_string(), chain_name(&settings, c)),
                            crate::ethbridge::SheetRow::To(c) => (t(Key::BridgeTo).to_string(), chain_name(&settings, c)),
                            crate::ethbridge::SheetRow::Route(c) => (t(Key::BridgeRoute).to_string(), crate::lang_own::fill_chain(Key::BridgeRouteOf, &chain_name(&settings, c))),
                            crate::ethbridge::SheetRow::Arrive { arb } => (t(Key::BridgeArrive).to_string(), t(if arb { Key::BridgeArriveArb } else { Key::BridgeArriveOp }).to_string()),
                            crate::ethbridge::SheetRow::Txs(c) => (t(Key::BridgeTxs).to_string(), fill1(Key::BridgeTxsOne, &chain_name(&settings, c))),
                            crate::ethbridge::SheetRow::Wait => (t(Key::BridgeArrive).to_string(), wait.map_or_else(|| t(Key::WdProvenWhy).to_string(), |w| fill1(Key::WdArriveDays, &w.div_ceil(86_400).to_string()))),
                            crate::ethbridge::SheetRow::TwoMore { from, to } => (t(Key::BridgeTxs).to_string(), crate::lang_own::fill_named(Key::WdTxs, &[&chain_name(&settings, from), &chain_name(&settings, to)], &[0, 1])),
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
                go = key::show(ui, key::Key::new(t(if going_back { Key::WalletWithdraw } else { Key::BridgeDepositKey }), Role::Primary).enabled(ready)).clicked();
                back = foot_cancel(ui, true);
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
            let what = crate::work::Signing::Bridge { wire: self.shell.desk.line_on(from), amount, to: None, now: crate::window::desk::now() };
            let _ = crate::desk_action::apply(&mut self.shell.desk, Some(ctx), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
    }

    pub(super) fn bridge_next(&mut self, id: String) {
        let claims = self.bridge_shown().is_some_and(|b| b.rows.iter().flatten().any(|r| r.flow.id == id && matches!(r.state, bridge::Stage::Back(galeed_ethbridge::steps::State::Finalizable))));
        let what = crate::work::Signing::BridgeNext { id, claims, now: crate::window::desk::now() };
        let _ = crate::desk_action::apply(&mut self.shell.desk, None, crate::desk_action::Action::Sign { what, key: None, batched: false });
    }

    pub(super) fn bridge_open(&mut self, from: u64, to: u64) {
        self.shell.desk.bridge_sheet = Some(Sheet::new(from, to));
    }
}

#[cfg(test)]
mod gate_words {
    #[test]
    fn a_greyed_bridge_says_the_chain_by_its_name_in_each_of_its_three_states() {
        let s = crate::settings::Settings::default();
        for g in [crate::bridge::Gate::NotHome { to: 10 }, crate::bridge::Gate::NoBridge { to: 10 }, crate::bridge::Gate::InFlight { to: 10 }] {
            let said = super::gate_said(&s, &g);
            assert!(!said.ends_with(":10") && !said.ends_with(": 10") && said.contains(&super::chain_name(&s, 10)), "the chain is named, not numbered; victim: a judge reading a bare 10 beside a greyed key: {said}");
        }
    }
}
