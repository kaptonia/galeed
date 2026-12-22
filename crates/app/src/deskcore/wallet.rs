use crate::state::Shell;

pub fn set_auto_register(s: &mut Shell, on: bool) -> Result<(), String> {
    let Some(addr) = s.account() else { return Err(crate::ledger::REFUSED_KEY.to_string()) };
    let prefs = crate::desk_action::save_wallet_prefs(s, addr, crate::wallet::Set::AutoRegister(on))?;
    s.wallet_prefs = prefs;
    s.refusal = None;
    s.wallet_register_due();
    Ok(())
}

pub fn save_remind(s: &mut Shell, n: u64) {
    let Some(addr) = s.account() else { return };
    match crate::desk_action::save_wallet_prefs(s, addr, crate::wallet::Set::RemindSecs(n)) {
        Ok(prefs) => {
            s.wallet_prefs = prefs;
            s.refusal = None;
            s.remind_edit.land();
            crate::desk_trace::mark(galeed::marks::Feature::J14);
        }
        Err(e) => s.fail(crate::actions::Refusal::named(e)),
    }
}
