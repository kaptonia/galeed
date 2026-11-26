use crate::publish::{Step, Wire};
use galeed::json::Value;
use std::path::Path;

pub const R_NO_IDENTITY: &str = galeed_cli::v1::R_NO_IDENTITY;

pub fn identity(data: &Path, who: &crate::account::Signer) -> Result<galeed::cryptox::AgeIdentity, String> {
    let key = crate::publish::signing_key(data, who).map_err(|r| r.name())?;
    of_key(&key).ok_or_else(|| R_NO_IDENTITY.to_string())
}

pub fn identities(data: &Path, who: &crate::account::Signer) -> Result<Vec<galeed::cryptox::AgeIdentity>, String> {
    let mut out = vec![identity(data, who)?];
    if let Some((root, dir)) = crate::publish::ledger_at(data, who.account()) {
        for k in galeed_cli::ledger::lineage_keys(&dir, &root) {
            if let Some(id) = held_key(&k).as_ref().and_then(of_key) {
                if !out.iter().any(|o| o.recipient() == id.recipient()) {
                    out.push(id);
                }
            }
        }
    }
    Ok(out)
}

fn held_key(address: &str) -> Option<galeed::cryptox::Privkey> {
    let port = galeed_cli::vault_own::port();
    if !port.is_open() {
        return None;
    }
    let address = address.to_ascii_lowercase();
    port.identities().ok()?.iter().any(|i| i.address == address).then_some(())?;
    galeed::cryptox::Privkey::from_bytes(&port.own_key(&address).ok()?.0)
}

pub fn of_key(key: &galeed::cryptox::Privkey) -> Option<galeed::cryptox::AgeIdentity> {
    galeed_cli::v1::age_identity_of(key.bytes())
}

pub fn bind(data: &Path, who: &crate::account::Signer, w: &Wire, effective: u64) -> (Step, Step) {
    let nowhere = |says: &str| (Step { ok: false, says: says.to_string(), entry_id: String::new() }, Step::default());
    let address = who.account();
    let Some((root, dir)) = crate::publish::ledger_at(data, address) else { return nowhere(crate::audit::NO_KEY) };
    let id = match identity(data, who) {
        Ok(i) => i,
        Err(why) => return nowhere(&why),
    };
    let body = match galeed_cli::v1::keybinding_body(&id.recipient(), effective) {
        Ok(b) => b,
        Err(token) => return nowhere(token),
    };
    let (minting, anchoring) = match (crate::publish::signing_key(data, who), crate::publish::signing_key(data, who)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(r), _) | (_, Err(r)) => return nowhere(&r.name()),
    };
    let recipient = id.recipient();
    let same = |r: &crate::ledger::Row| {
        crate::publish::body_of(r, galeed::body::KEYBINDING).is_some_and(|b| match b.get(galeed_cli::names::B_EFFECTIVE) {
            Some(galeed::json::Value::Int(at)) => galeed_cli::v1::keybinding_body(&recipient, *at).is_ok_and(|want| crate::publish::same_body(r, galeed::body::KEYBINDING, &want)),
            _ => false,
        })
    };
    let mint = || {
        let minted = crate::publish::step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key: minting, root, dir, entry_type: galeed::body::KEYBINDING, body }));
        if minted.ok {
            galeed::marks::mark(galeed::marks::Feature::J13);
        }
        minted
    };
    let (minted, anchored, _) = crate::publish::mint_and_anchor(data, address, &anchoring, w, &same, mint);
    (minted, anchored)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub seq: u64,
    pub effective: u64,
    pub recipient: String,
    pub entry_id: String,
    pub counted: bool,
}

pub fn bindings(rows: &[crate::ledger::Row], anchored: &std::collections::BTreeSet<String>) -> Vec<Bound> {
    rows.iter()
        .filter(|r| r.kind == galeed::body::KEYBINDING)
        .filter_map(|r| {
            let v = galeed::json::read_open(&r.bytes)?;
            let body = v.get(galeed::envelope::KEY_BODY)?;
            let int = |k: &str| match body.get(k) {
                Some(Value::Int(n)) => Some(*n),
                _ => None,
            };
            Some(Bound {
                seq: r.seq,
                effective: int(galeed_cli::names::B_EFFECTIVE).unwrap_or(0),
                recipient: body.get(galeed_cli::names::B_RECIPIENT).and_then(Value::as_str).unwrap_or_default().to_string(),
                entry_id: r.entry_id.clone(),
                counted: anchored.contains(&r.entry_id.to_ascii_lowercase()),
            })
        })
        .collect()
}

pub fn current(rows: &[crate::ledger::Row], fragment: &Value) -> Result<galeed_evidence::Pick, String> {
    let items: Vec<Vec<u8>> = rows.iter().map(|r| r.bytes.clone()).collect();
    crate::auditx::input_of(&items, fragment).map(|input| galeed_evidence::pick(&input)).map_err(|f| f.human().to_string())
}


#[cfg(test)]
mod tests {
    #[test]
    fn the_bindings_are_listed_in_ledger_order_with_what_is_counted() {
        let row = |seq: u64, id: &str, recipient: &str| {
            let body = galeed_cli::v1::keybinding_body(recipient, 1_790_000_000 + seq).unwrap();
            let v = galeed::json::Value::Obj(vec![(galeed::envelope::KEY_BODY.to_string(), body)]);
            crate::ledger::Row { entry_id: id.into(), kind: galeed::body::KEYBINDING.into(), seq, prev: None, summary: String::new(), lamp: crate::ledger::Lamp::Off, bytes: galeed::json::canonical(&v).unwrap(), anchor_tx: None, anchor_chain: None, proven: false, at: None }
        };
        let r = |b: u8| super::of_key(&galeed::cryptox::Privkey::from_bytes(&[b; 32]).unwrap()).unwrap().recipient();
        let rows = vec![row(3, "0x03", &r(1)), row(5, "0x05", &r(2)), row(7, "0x07", &r(3))];
        let counted: std::collections::BTreeSet<String> = ["0x03", "0x05"].iter().map(|s| s.to_string()).collect();
        let all = super::bindings(&rows, &counted);
        assert_eq!(all.iter().map(|b| (b.seq, b.counted)).collect::<Vec<_>>(), vec![(3, true), (5, true), (7, false)]);
        assert_eq!(all[1].recipient, r(2));
        assert!(super::bindings(&rows, &Default::default()).iter().all(|b| !b.counted), "none counted");
    }

    #[test]
    fn the_receiving_identity_follows_the_key() {
        let k1 = galeed::cryptox::Privkey::from_bytes(&[7u8; 32]).unwrap();
        let k1_again = galeed::cryptox::Privkey::from_bytes(&[7u8; 32]).unwrap();
        let k2 = galeed::cryptox::Privkey::from_bytes(&[9u8; 32]).unwrap();
        let (a, b, c) = (super::of_key(&k1).unwrap(), super::of_key(&k1_again).unwrap(), super::of_key(&k2).unwrap());
        assert_eq!(a.recipient(), b.recipient(), "same key, same identity");
        assert_ne!(a.recipient(), c.recipient(), "a new key is a new receiving key");
        assert!(galeed_evidence::usable(&a.recipient()).is_ok());
        let body = galeed_cli::v1::keybinding_body(&a.recipient(), 1_790_000_000).unwrap();
        assert!(galeed::body::check(galeed::body::KEYBINDING, &body), "the body is the §6.7 table's");
        assert_eq!(galeed_cli::v1::keybinding_body("age1notakey", 1).err(), Some(galeed_evidence::Refused::RecipientForm.name()), "a recipient no producer can seal to is refused by name");
        let ct = galeed::cryptox::age_encrypt(&a.recipient(), b"evidence").unwrap();
        assert_eq!(galeed_evidence::decrypt(&b, &ct).as_deref(), Some(&b"evidence"[..]));
        assert_eq!(galeed_evidence::decrypt(&c, &ct), None, "another key does not open it");
    }
}

pub fn missing(s: &crate::state::Shell) -> bool {
    s.seat == crate::state::SEATS[0] && matches!(s.bind_pick, Some(Ok(galeed_evidence::Pick::None)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Point {
    Held,
    Missing,
    Unread,
}

pub fn point(s: &crate::state::Shell) -> Point {
    if missing(s) {
        return Point::Missing;
    }
    match s.bind_pick {
        Some(Ok(galeed_evidence::Pick::One(_) | galeed_evidence::Pick::Candidates { .. })) => Point::Held,
        _ => Point::Unread,
    }
}
