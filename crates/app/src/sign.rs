#[path = "key.rs"]
pub mod key;

use crate::fault::{Fault, Known};
use crate::key::Secret;
use galeed::cryptox;
use galeed::entry as k1;
use galeed::hexform;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Law {
    Core(galeed::tokens::Domain),
}

impl Law {
    pub fn as_str(self) -> &'static str {
        match self {
            Law::Core(d) => d.as_str(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    Entry,
}

impl Face {
    pub const ALL: [Face; 1] = [Face::Entry];

    pub fn as_str(self) -> &'static str {
        match self {
            Face::Entry => "entry",
        }
    }

    pub fn law(self) -> Law {
        match self {
            Face::Entry => Law::Core(galeed::tokens::Domain::Entry),
        }
    }

    pub fn domain(self) -> &'static str {
        self.law().as_str()
    }

    pub fn parse(short: &str) -> Option<Face> {
        Face::ALL.into_iter().find(|f| f.as_str() == short)
    }
}

fn seal(s: &Secret, preimage: &[u8], domain: Law) -> Result<String, Fault> {
    let digest = digest_under(preimage, domain);
    let (r, sv, v) = s
        .with_sign_key(|k| cryptox::sign_digest(k, &digest))
        .ok_or_else(|| Fault::known(Known::SignFailed, format!("domain {}", domain.as_str())))?;
    let mut out = Vec::with_capacity(65);
    out.extend_from_slice(&r);
    out.extend_from_slice(&sv);
    out.push(v);
    Ok(hexform::encode(&out))
}

fn digest_under(preimage: &[u8], domain: Law) -> [u8; 32] {
    k1::presig_and_digest(preimage, domain.as_str()).1
}

pub fn digest_as(preimage: &[u8], face: Face) -> [u8; 32] {
    digest_under(preimage, face.law())
}

pub fn sign_entry(s: &Secret, preimage: &[u8]) -> Result<String, Fault> {
    seal(s, preimage, Law::Core(galeed::tokens::Domain::Entry))
}

impl galeed_send::batch::Signer for Secret {
    fn from(&self) -> Option<[u8; 20]> {
        self.address().map(|a| a.0)
    }

    fn sign(&self, chain: u64, registry: Option<[u8; 20]>, entries: &[Vec<u8>], input: Option<Vec<u8>>, fees: galeed_chain::send::Fees, nonce: u64) -> Result<(Vec<u8>, [u8; 32]), galeed_chain::rpc::Trouble> {
        self.with_tx_key(|k| galeed_chain::send::sign_at(k, chain, registry, entries, input, fees, nonce))
    }

}

pub fn sign_as(s: &Secret, preimage: &[u8], face: Face) -> Result<String, Fault> {
    match face {
        Face::Entry => sign_entry(s, preimage),
    }
}

pub fn sign_consent(s: &Secret, root: &[u8; 20], role: &str) -> Result<galeed_glue::face::Consent, Fault> {
    let address = s.address().ok_or_else(|| Fault::known(Known::KeyMalformed, String::new()))?.0;
    let (r, a) = (hexform::encode(root), hexform::encode(&address));
    let sig = s
        .with_sign_key(|k| galeed_glue::face::consent::sign(k, &r, &a, role))
        .ok_or_else(|| Fault::known(Known::SignFailed, format!("domain {}", galeed_glue::face::DOMAIN)))?;
    Ok(galeed_glue::face::Consent { root: *root, address, role: role.to_string(), sig })
}

pub fn casepost_key(s: &Secret) -> Option<[u8; 32]> {
    s.with_sign_key(|k| {
        let mut out = [0u8; 32];
        galeed_seal::crypto::hkdf_sha256(k, galeed_casepost::KEY_INFO.as_bytes(), &mut out).then_some(out)
    })
}

pub fn casepost_binding(s: &Secret, statement: &str) -> Option<[u8; 65]> {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", statement.len()).into_bytes();
    b.extend_from_slice(statement.as_bytes());
    let digest = cryptox::keccak256(&b);
    let (r, sv, v) = s.with_sign_key(|k| cryptox::sign_digest(k, &digest))?;
    let mut out = [0u8; 65];
    out[..32].copy_from_slice(&r);
    out[32..64].copy_from_slice(&sv);
    out[64] = v;
    Some(out)
}

pub fn domains() -> Vec<&'static str> {
    Face::ALL.iter().map(|f| f.domain()).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Sign(Face),
    Anchor,
}

impl Use {
    pub fn all() -> Vec<Use> {
        Face::ALL.iter().map(|f| Use::Sign(*f)).chain([Use::Anchor]).collect()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Use::Sign(f) => f.as_str(),
            Use::Anchor => "anchor",
        }
    }
}

pub fn seat_may(seat: crate::roles::Role, u: Use) -> bool {
    use crate::roles::Role;
    match (seat, u) {
        (seat, Use::Sign(f)) => galeed::sign::registered_domains_by_seat().iter().any(|(s, d)| s == seat.as_str() && d == f.domain()),
        (Role::Judge, Use::Anchor) => true,
        (Role::Guild, Use::Anchor) | (Role::Verifier, Use::Anchor) => false,
    }
}

pub fn seat_for(u: Use) -> Option<crate::roles::Role> {
    let allowed: Vec<crate::roles::Role> = crate::roles::Role::ALL.into_iter().filter(|r| seat_may(*r, u)).collect();
    match allowed.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}
