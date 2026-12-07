use crate::publish::{Step, Wire};
use galeed::json::Value;
use std::path::Path;

pub const R_NO_IDENTITY: &str = galeed_cli::v1::R_NO_IDENTITY;

pub fn identity(data: &Path, who: &crate::account::Signer) -> Result<galeed::cryptox::AgeIdentity, String> {
    crate::publish::signing_key(data, who).map_err(|r| r.name())?;
    receiving(who.key(), true).map_err(|_| R_NO_IDENTITY.to_string())
}

pub fn identities(data: &Path, who: &crate::account::Signer) -> Result<Vec<galeed::cryptox::AgeIdentity>, String> {
    crate::publish::signing_key(data, who).map_err(|r| r.name())?;
    let mut out: Vec<galeed::cryptox::AgeIdentity> = receiving(who.key(), false).into_iter().collect();
    if let Some((root, dir)) = crate::publish::ledger_at(data, who.account()) {
        for k in galeed_cli::ledger::lineage_keys(&dir, &root) {
            if let Some(id) = held(&k) {
                if !out.iter().any(|o| o.recipient() == id.recipient()) {
                    out.push(id);
                }
            }
        }
    }
    if out.is_empty() {
        return Err(R_NO_IDENTITY.to_string());
    }
    Ok(out)
}

pub fn held_recipients(data: &Path, who: &crate::account::Signer) -> Option<Vec<String>> {
    match identities(data, who) {
        Ok(ids) => Some(ids.iter().map(galeed::cryptox::AgeIdentity::recipient).collect()),
        Err(why) if why == R_NO_IDENTITY => Some(Vec::new()),
        Err(_) => None,
    }
}

fn held(address: &str) -> Option<galeed::cryptox::AgeIdentity> {
    let port = galeed_cli::vault_own::port();
    if !port.is_open() {
        return None;
    }
    let address = address.to_ascii_lowercase();
    port.identities().ok()?.iter().any(|i| i.address == address).then_some(())?;
    receiving(&address, false).ok()
}

pub fn receive_slot(identity: &str) -> String {
    format!("{}-receive-{}", crate::places::key_account(), identity)
}

pub fn own_slots(row: &crate::identity::Row) -> Option<String> {
    (row.kind() == crate::identity::Kind::Existing).then(|| receive_slot(&row.id))
}


fn owner(address: &str) -> Result<crate::identity::Row, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let a = crate::key::Address::parse(address).ok_or_else(|| Fault::known(Known::NoIdentity, address.to_string()))?;
    let reg = crate::register::read()?.ok_or_else(|| Fault::known(Known::NoIdentity, address.to_string()))?;
    let seats = crate::roles::Role::ALL;
    let root = |r: &&crate::identity::Row| seats.into_iter().any(|s| r.address(s) == Some(a));
    let current = |r: &&crate::identity::Row| seats.into_iter().any(|s| r.current(s) == Some(a));
    let former = |r: &&crate::identity::Row| seats.into_iter().any(|s| r.office(s).is_some_and(|o| o.former.contains(&a.0) || o.next == Some(a.0)));
    reg.rows
        .iter()
        .find(root)
        .or_else(|| reg.rows.iter().find(current))
        .or_else(|| reg.rows.iter().find(former))
        .cloned()
        .ok_or_else(|| Fault::known(Known::NoIdentity, address.to_string()))
}

pub fn receiving(address: &str, make: bool) -> Result<galeed::cryptox::AgeIdentity, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let row = owner(address)?;
    match row.kind() {
        crate::identity::Kind::Words => {
            let acct = crate::places::seed_slot(&row.id);
            let mut raw = crate::keybox::get(&acct)?.ok_or_else(|| Fault::known(Known::KeychainMissing, acct.clone()))?;
            let entropy = <[u8; crate::family::ENTROPY_BYTES]>::try_from(raw.as_slice()).ok();
            galeed_os::wipe(&mut raw);
            let mut entropy = entropy.ok_or_else(|| Fault::known(Known::KeyMalformed, acct.clone()))?;
            let id = galeed::cryptox::vault::receive_identity(&entropy);
            galeed_os::wipe(&mut entropy);
            id.ok_or_else(|| Fault::known(Known::KeyMalformed, acct))
        }
        crate::identity::Kind::Existing => {
            let acct = receive_slot(&row.id);
            match crate::keybox::get(&acct)? {
                Some(mut raw) => {
                    let id = std::str::from_utf8(&raw).ok().and_then(galeed::cryptox::AgeIdentity::parse);
                    galeed_os::wipe(&mut raw);
                    id.ok_or_else(|| Fault::known(Known::KeyMalformed, acct))
                }
                None if make => {
                    let id = galeed::cryptox::AgeIdentity::generate();
                    let mut text = id.secret().into_bytes();
                    let put = crate::keybox::put(&acct, &text);
                    galeed_os::wipe(&mut text);
                    put?;
                    Ok(id)
                }
                None => Err(Fault::known(Known::KeychainMissing, acct)),
            }
        }
    }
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
        let r = |b: u8| galeed::cryptox::vault::receive_identity(&[b; crate::family::ENTROPY_BYTES]).unwrap().recipient();
        let rows = vec![row(3, "0x03", &r(1)), row(5, "0x05", &r(2)), row(7, "0x07", &r(3))];
        let counted: std::collections::BTreeSet<String> = ["0x03", "0x05"].iter().map(|s| s.to_string()).collect();
        let all = super::bindings(&rows, &counted);
        assert_eq!(all.iter().map(|b| (b.seq, b.counted)).collect::<Vec<_>>(), vec![(3, true), (5, true), (7, false)]);
        assert_eq!(all[1].recipient, r(2));
        assert!(super::bindings(&rows, &Default::default()).iter().all(|b| !b.counted), "none counted");
    }

    #[test]
    fn the_receiving_identity_follows_the_identity_entropy() {
        let (e1, e2) = ([7u8; crate::family::ENTROPY_BYTES], [9u8; crate::family::ENTROPY_BYTES]);
        let derive = |e: &[u8; crate::family::ENTROPY_BYTES]| galeed::cryptox::vault::receive_identity(e).unwrap();
        let (a, b, c) = (derive(&e1), derive(&e1), derive(&e2));
        assert_eq!(a.recipient(), b.recipient(), "same words, same identity on any machine");
        assert_ne!(a.recipient(), c.recipient(), "other words, another receiving key");
        assert!(galeed_evidence::usable(&a.recipient()).is_ok());
        let body = galeed_cli::v1::keybinding_body(&a.recipient(), 1_790_000_000).unwrap();
        assert!(galeed::body::check(galeed::body::KEYBINDING, &body), "the body is the §6.7 table's");
        assert_eq!(galeed_cli::v1::keybinding_body("age1notakey", 1).err(), Some(galeed_evidence::Refused::RecipientForm.name()), "a recipient no producer can seal to is refused by name");
        let ct = galeed::cryptox::age_encrypt(&a.recipient(), b"evidence").unwrap();
        assert_eq!(galeed_evidence::decrypt(&b, &ct).as_deref(), Some(&b"evidence"[..]));
        assert_eq!(galeed_evidence::decrypt(&c, &ct), None, "another identity does not open it");
    }
}

pub fn settle(shell: &mut crate::shell::Shell) {
    let audit = shell.audit.as_ref().filter(|a| a.mark == shell.book_mark);
    let rows = shell.desk.ledger.as_ref().and_then(|l| l.rows().ok());
    let at = audit.map(|a| (a.mark, a.at.to_bits(), rows.map_or(0, |r| r.len() as u64)));
    if at == shell.desk.bind_at {
        return;
    }
    let pick = audit.and_then(|a| rows.map(|r| current(r, &a.fragment)));
    let counted = audit.map(|a| crate::onchain::anchored(&a.report));
    let held = if at.is_some() { shell.desk.signer().and_then(|w| held_recipients(&shell.desk.data, &w)) } else { None };
    let d = &mut shell.desk;
    (d.bind_at, d.bind_pick, d.bind_held, d.bind_counted) = (at, pick, held, counted);
}

pub fn missing(s: &crate::state::Shell) -> bool {
    s.seat == crate::state::SEATS[0] && matches!(s.bind_pick, Some(Ok(galeed_evidence::Pick::None)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Point {
    Held,
    Missing,
    Unusable,
    Elsewhere,
    Unread,
}

impl Point {
    pub const fn word(self) -> &'static str {
        match self {
            Point::Held => "held",
            Point::Missing => "none",
            Point::Unusable => "unusable",
            Point::Elsewhere => "elsewhere",
            Point::Unread => "unread",
        }
    }

    pub const fn wanting(self) -> Option<crate::lang::Key> {
        match self {
            Point::Missing => Some(crate::lang::Key::BindNone),
            Point::Unusable => Some(crate::lang::Key::BindUnusable),
            Point::Elsewhere => Some(crate::lang::Key::BindElsewhere),
            Point::Held | Point::Unread => None,
        }
    }
}

pub fn current_point(b: &galeed_evidence::Binding, held: Option<&[String]>) -> Point {
    if galeed_evidence::usable(b.recipient()).is_err() {
        return Point::Unusable;
    }
    match held {
        Some(h) if !h.iter().any(|r| r == b.recipient()) => Point::Elsewhere,
        _ => Point::Held,
    }
}

pub fn point(s: &crate::state::Shell) -> Point {
    if missing(s) {
        return Point::Missing;
    }
    match &s.bind_pick {
        Some(Ok(galeed_evidence::Pick::One(b))) if s.seat == crate::state::SEATS[0] => current_point(b, s.bind_held.as_deref()),
        Some(Ok(galeed_evidence::Pick::One(_) | galeed_evidence::Pick::Candidates { .. })) => Point::Held,
        _ => Point::Unread,
    }
}

pub fn current_face(pick: &galeed_evidence::Pick, held: Option<&[String]>) -> Vec<(&'static str, Value)> {
    let mut m = vec![(galeed_cli::names::K_CURRENT, galeed_evidence::answer::pick(pick))];
    if let galeed_evidence::Pick::One(b) = pick {
        m.push((galeed_cli::names::K_POINT, Value::Str(current_point(b, held).word().to_string())));
        m.push((galeed_cli::names::K_RECIPIENT_SHORT, Value::Str(galeed_ui::card::short(b.recipient()))));
    }
    m
}

#[cfg(test)]
mod current_tests {
    use galeed::hexform;
    use galeed::json::{self, Value};

    struct Book {
        key: galeed::cryptox::Privkey,
        me: String,
        entries: Vec<Vec<u8>>,
    }

    impl Book {
        fn new() -> Book {
            let key = galeed::cryptox::Privkey::from_bytes(&[13; 32]).unwrap();
            let me = hexform::encode(&key.address());
            let mut b = Book { key, me, entries: Vec::new() };
            let g = b.sign(galeed::body::GENESIS, 0, None, json::read_open(br#"{"statement_md":"seat"}"#).unwrap());
            b.entries.push(g);
            b
        }

        fn sign(&self, ty: &str, seq: u64, prev: Option<&[u8]>, body: Value) -> Vec<u8> {
            let pid = prev.map(|p| hexform::encode(&galeed::cryptox::sha256(p)));
            galeed::envelope::assemble(&self.me, ty, seq, pid.as_deref(), body, |b: &[u8]| galeed::sign::sign_as(&self.key, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig))).unwrap().unwrap()
        }

        fn bind(&mut self, recipient: &str, prev: usize) -> Vec<u8> {
            let body = Value::Obj(vec![(galeed_cli::names::B_EFFECTIVE.to_string(), Value::Int(1_790_000_000)), (galeed_cli::names::B_RECIPIENT.to_string(), Value::Str(recipient.to_string()))]);
            let e = self.sign(galeed::body::KEYBINDING, prev as u64 + 1, Some(&self.entries[prev].clone()), body);
            self.entries.push(e.clone());
            e
        }

        fn rows(&self) -> Vec<crate::ledger::Row> {
            self.entries
                .iter()
                .enumerate()
                .map(|(i, b)| crate::ledger::Row { entry_id: hexform::encode(&galeed::cryptox::sha256(b)), kind: String::new(), seq: i as u64, prev: None, summary: String::new(), lamp: crate::ledger::Lamp::Off, bytes: b.clone(), anchor_tx: None, anchor_chain: None, proven: false, at: None })
                .collect()
        }

        fn fragment(&self, carried: &[&[u8]]) -> Value {
            let anchors: Vec<String> = carried
                .iter()
                .enumerate()
                .map(|(i, e)| format!(r#"{{"chainId":1,"blockNumber":{},"blockTimestamp":{},"tx":"0x{:064x}","sender":"{}","hash":"{}","verdict":"counted","entry":"{}"}}"#, i + 1, 100 + i, i + 1, self.me, hexform::encode(&galeed::cryptox::sha256(e)), hexform::encode(e)))
                .collect();
            json::read_open(format!(r#"{{"anchors":[{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":1000,"registries":["0x1111111111111111111111111111111111111111"],"senders":["{}"]}}]}}}}"#, anchors.join(","), self.me).as_bytes()).unwrap()
        }
    }

    fn said(rows: &[crate::ledger::Row], fragment: &Value, held: Option<&[String]>) -> (String, Option<String>) {
        let pick = super::current(rows, fragment).expect("the input reads");
        let face = super::current_face(&pick, held);
        let get = |k: &str| face.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone());
        (get(galeed_cli::names::K_CURRENT).and_then(|c| c.get("pick").and_then(Value::as_str).map(str::to_string)).unwrap_or_default(), get(galeed_cli::names::K_POINT).and_then(|p| p.as_str().map(str::to_string)))
    }

    #[test]
    fn the_command_lines_current_binding_is_the_desks_one_judgment_in_each_form() {
        let mine = galeed::cryptox::vault::receive_identity(&[5u8; crate::family::ENTROPY_BYTES]).unwrap().recipient();
        let held = vec![mine.clone()];
        let mut b = Book::new();
        let bound = b.bind(&mine, 0);
        let g = b.entries[0].clone();
        assert_eq!(said(&b.rows(), &b.fragment(&[&g, &bound]), Some(&held)), ("one".into(), Some("held".into())), "one, usable, held here");
        let face = super::current_face(&super::current(&b.rows(), &b.fragment(&[&g, &bound])).expect("the input reads"), Some(&held));
        let short = face.iter().find(|(k, _)| *k == galeed_cli::names::K_RECIPIENT_SHORT).and_then(|(_, v)| v.as_str().map(str::to_string));
        assert_eq!(short.as_deref(), Some(galeed_ui::card::short(&mine).as_str()), "cut short for reading");
        assert!(short.is_some_and(|x| x.chars().count() < 20) && json::canonical(&Value::Obj(face.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(&mine)), "the whole key still under current");
        assert_eq!(said(&b.rows(), &b.fragment(&[&g, &bound]), Some(&[])), ("one".into(), Some("elsewhere".into())), "one, its receiving key not on this machine");
        assert_eq!(said(&b.rows(), &b.fragment(&[&g]), Some(&held)), ("none".into(), None), "a binding written but not anchored: none");
        let mut old = Book::new();
        let classic = old.bind("age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p", 0);
        let og = old.entries[0].clone();
        assert_eq!(said(&old.rows(), &old.fragment(&[&og, &classic]), Some(&held)), ("one".into(), Some("unusable".into())), "one, out of the form a producer can seal to");
        let mut gap = Book::new();
        let first = gap.bind(&mine, 0);
        let later = gap.bind(&mine, 1);
        let gg = gap.entries[0].clone();
        let _ = first;
        assert_eq!(said(&gap.rows(), &gap.fragment(&[&gg, &later]), Some(&held)).0, "candidates", "a gap under the latest binding: candidates with their reason");
    }
}
