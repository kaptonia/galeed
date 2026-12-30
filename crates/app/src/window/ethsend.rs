use super::*;
use crate::desk_task::Read;
use crate::ethsend;
use crate::own::gas_said;
use crate::window::own::why_said;

fn address_bad(raw: &str, me: &str) -> Option<String> {
    let typed = !raw.trim().is_empty();
    ethsend::address(raw, me).err().filter(|_| typed).map(|why| why_said(why.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default()))
}

impl Win {
    fn eth_try(&mut self, ctx: &egui::Context, me: &str) {
        let Some((sh, (to, amount))) = self.shell.desk.eth_sheet.clone().and_then(|sh| sh.asked(me).map(|a| (sh, a))) else { return };
        let (w, me) = (self.shell.desk.line_on(sh.chain), me.to_string());
        crate::desk_action::read(&mut self.shell.desk, Some(ctx), true, Read::EthSendTrial, move || {
            let got = ethsend::trial(&me, &w, &to, amount);
            Box::new(move |s: &mut crate::state::Shell| {
                if let Some(x) = s.eth_sheet.as_mut() {
                    if let (true, crate::bridge::Amount::All, Ok(tr)) = (x.all, amount, &got) {
                        x.typed = crate::bridge::eth_text(tr.amount);
                    }
                    x.trial = Some((to, amount, got));
                }
            })
        });
    }

    pub(super) fn eth_sheet(&mut self, ctx: &egui::Context) {
        let Some(sh) = self.shell.desk.eth_sheet.clone() else { return };
        let Some(me) = self.shell.desk.key().map(str::to_string) else {
            self.shell.desk.eth_sheet = None;
            return;
        };
        let trying = self.shell.desk.reading_now(Read::EthSendTrial);
        let busy = self.shell.desk.worker.busy();
        if !trying && !busy && sh.asked(&me).is_some() && sh.tried(&me).is_none() {
            self.eth_try(ctx, &me);
        }
        let on = crate::own::chain_in(Some(&self.shell.settings), sh.chain);
        let tried = sh.tried(&me).cloned();
        let amount = |wei: u128| gas_said(Some(sh.chain), &super::common::eth_held(wei));
        let held = self.shell.desk.wallet_gas.iter().find(|(c, _, _)| *c == sh.chain).and_then(|(_, _, g)| g.as_ref().ok().copied());
        let have = held.map(|wei| fill1(Key::EthSendHeld, &amount(wei)));
        let amount_bad = match (sh.amount(), &tried) {
            (Err(why), _) => Some(why_said(why)),
            (_, Some(Err(why))) => Some(why_said(why)),
            _ => None,
        };
        let to_bad = address_bad(&sh.to, &me);
        let again_bad = ethsend::address(&sh.to, &me).ok().filter(|_| !sh.again.trim().is_empty()).and_then(|to| ethsend::twice(&to, Some(&sh.again), sh.known).err()).map(|why| why_said(&why));
        let fee = match &tried {
            Some(Ok(tr)) => fill1(Key::EthSendFeeCap, &gas_said(Some(sh.chain), &crate::deskcore::eth_cap(tr.fee_cap))),
            _ => "\u{2014}".to_string(),
        };
        let (mut to, mut again, mut typed) = (sh.to.clone(), sh.again.clone(), sh.typed.clone());
        let (mut all, mut go, mut back, mut edited, mut to_edited) = (false, false, false, false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("eth-send", tk::SHEET_WIDE),
            self,
            |ui, _| {
                sheet::title(ui, &fill1(Key::EthSendTitle, &on), "");
                card::form(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::TenureSucceedFrom), card::Show::Text(&fill1(Key::EthSendFrom, &crate::window::desk::rail::short(&me))));
                    let _ = f.info(ui, t(Key::StampGas), card::Show::Text(&fee));
                });
                ui.add_space(tk::S2);
                fields::stack(ui, |ui, st| {
                    let look = |bad: &Option<String>| fields::Look { mono: true, bad: bad.is_some(), ..Default::default() };
                    to_edited = st.field(ui, t(Key::SweepTo), None, to_bad.as_deref().map(|b| (b, true)), |ui, w| fields::line(ui, &mut to, "0x\u{2026}", w, look(&to_bad))).changed();
                    if !sh.known {
                        st.field(ui, t(Key::EthSendTwice), None, again_bad.as_deref().map(|b| (b, true)), |ui, w| fields::line(ui, &mut again, "0x\u{2026}", w, look(&again_bad)));
                    }
                    let line = amount_bad.as_deref().map(|b| (b, true)).or(have.as_deref().map(|h| (h, false)));
                    let (resp, hit) = st.field(ui, t(Key::BridgeAmount), None, line, |ui, w| fields::joined(ui, &mut typed, "0", w, look(&amount_bad), Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::U3FilterAll), None).clicked())));
                    edited = resp.changed();
                    all = hit.unwrap_or(false);
                });
                if sh.all && matches!(tried, Some(Ok(_))) {
                    ui.add_space(tk::S2);
                    states::okline(ui, Mark::Warn, &crate::lang_own::fill_named(Key::EthSendEmpties, &[&on], &[0]));
                }
                if let Some(said) = &sh.said {
                    states::banner(ui, states::Banner::Bad, &why_said(said), |_| ());
                }
            },
            |ui, _| {
                let ready = sh.ready(&me) && !busy && !trying;
                go = key::show(ui, key::Key::new(t(Key::SweepSend), Role::Commit).enabled(ready)).clicked();
                back = foot_cancel(ui, true);
            },
        );
        if back || out.esc {
            self.shell.desk.eth_sheet = None;
            return;
        }
        let known = to_edited.then(|| ethsend::address(&to, &me).ok()).flatten().map(|to| ethsend::known_here(&self.shell.desk, &to));
        let Some(x) = self.shell.desk.eth_sheet.as_mut() else { return };
        if to_edited {
            x.known = known.unwrap_or(false);
            x.said = None;
        }
        (x.to, x.again) = (to, again);
        if edited {
            (x.typed, x.all, x.said) = (typed, false, None);
        }
        if all {
            (x.all, x.said) = (true, None);
        }
        if go && x.ready(&me) {
            let Some((to, amount)) = x.asked(&me) else { return };
            x.said = None;
            let what = crate::work::Signing::EthSend { wire: self.shell.desk.line_on(sh.chain), to, amount };
            let _ = crate::desk_action::apply(&mut self.shell.desk, Some(ctx), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
    }
}
