use super::*;

pub(super) fn set_zone(shell: &mut Shell, zone: crate::when::Zone) -> Result<crate::when::Zone, crate::fault::Fault> {
    shell.may_save_settings()?;
    shell.commit_settings(|s| s.zone = Some(zone))?;
    crate::when::set(zone);
    Ok(zone)
}

pub(super) fn set_lang(shell: &mut Shell, lang: crate::lang::Lang) -> Result<crate::lang::Lang, crate::fault::Fault> {
    if shell.home.is_some() {
        shell.may_save_settings()?;
    }
    shell.machine = crate::machine::update(|m| m.lang = Some(lang))?;
    if shell.home.is_some() {
        shell.commit_settings(|s| s.lang = Some(lang))?;
    }
    crate::lang::set(lang);
    Ok(lang)
}

pub(super) fn seat_word(r: crate::roles::Role) -> crate::lang::Key {
    match r {
        crate::roles::Role::Judge => crate::lang::Key::IdSeatAuthor,
        crate::roles::Role::Guild => crate::lang::Key::IdSeatGrantee,
        crate::roles::Role::Verifier => crate::lang::Key::IdSeatVerifier,
    }
}

pub(super) fn signing_key(shell: &Shell, u: crate::sign::Use) -> Result<crate::key::Secret, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let seat = shell.settings.role;
    if !crate::sign::seat_may(seat, u) {
        let go = crate::sign::seat_for(u).unwrap_or(seat.other());
        return Err(Fault::known(
            Known::SeatDomain,
            crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailSeatDomain, &[u.as_str(), crate::lang::t(seat_word(go))])),
        ));
    }
    if let (Some((row, seat)), Some(home)) = (crate::register::now_row_listed()?, shell.home.as_ref()) {
        let owns = row
            .home(seat)
            .map(|h| crate::home::same_place(&h, home.root()))
            .unwrap_or(false);
        if !owns {
            return Err(Fault::known(Known::NoIdentity, home.root().display().to_string()));
        }
    }
    crate::key::load(crate::register::account_now()?.as_deref())?.ok_or_else(|| Fault::known(Known::KeychainMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::SetNoKey).to_string())))
}
