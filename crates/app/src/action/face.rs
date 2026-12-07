use super::*;
use crate::fault::{Fault, Known};

pub(super) fn face_consent(shell: &mut Shell, identity: &str, role: &str) -> Result<String, Fault> {
    let root = root_of(identity)?;
    let key = crate::key::load(crate::register::account_now()?.as_deref())?.ok_or_else(|| Fault::known(Known::KeychainMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::SetNoKey).to_string())))?;
    let text = consent_of(&key, &root.0, role.trim())?.text();
    if let Some(sheet) = shell.desk.consent.as_mut() {
        sheet.out = Some(text.clone());
    }
    Ok(text)
}


pub fn root_of(identity: &str) -> Result<crate::key::Address, Fault> {
    crate::own::consent_root(identity).ok_or_else(|| Fault::known(Known::NoIdentity, crate::own::consent_hex(identity).to_string()))
}

pub fn consent_of(key: &crate::key::Secret, root: &[u8; 20], role: &str) -> Result<galeed_glue::face::Consent, Fault> {
    crate::sign::sign_consent(key, root, role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_signs_this_seats_own_role_only_and_it_is_in_the_family_set() {
        let roles: Vec<&str> = [crate::roles::Role::Judge, crate::roles::Role::Guild, crate::roles::Role::Verifier].into_iter().map(crate::own::consent_role).collect();
        assert_eq!(roles, vec!["galeed-judge", "galeed-guild", "galeed-verifier"]);
        assert!(roles.iter().all(|r| galeed_cli::names::CONSENT_ROLES.contains(r) && *r != "payout"), "窗口不出 payout");
    }

    #[test]
    fn an_identity_that_is_no_address_is_refused_by_name() {
        for given in ["a-name", "", "0x11", "0xzz11111111111111111111111111111111111111"] {
            assert_eq!(root_of(given).err().and_then(|f| f.which()), Some(Known::NoIdentity), "{given:?}");
        }
        let marked = format!("{}0x{}", galeed_glue::face::MARKER_PREFIX, "11".repeat(20));
        assert_eq!(root_of(&marked).ok().map(|a| a.0), Some([0x11; 20]), "the family's marker is read through");
        assert_eq!(root_of(&format!(" 0x{} ", "11".repeat(20))).ok().map(|a| a.0), Some([0x11; 20]));
    }

    #[test]
    fn a_consent_signed_here_holds_as_the_family_reads_it() {
        let key = crate::key::Secret::take([0x07u8; 32]).expect("a key in range");
        let root = [0x11u8; 20];
        for role in galeed_cli::names::CONSENT_ROLES {
            let text = consent_of(&key, &root, role).expect("signed").text();
            assert!(text.starts_with(galeed_glue::face::CONSENT_PREFIX), "{text}");
            let c = galeed_glue::face::Consent::parse(&text).expect("the family reads it");
            assert!(c.holds(), "{role}: the signature holds under the family's law");
            assert_eq!((c.root, c.address, c.role.as_str()), (root, key.address().expect("an address").0, role));
            let other = galeed_glue::face::Consent { root: [0x22; 20], ..c.clone() };
            assert!(!other.holds(), "under another root it does not hold");
        }
    }
}
