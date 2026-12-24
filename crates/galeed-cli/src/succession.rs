use crate::cmd;
use crate::names as n;
use galeed::hexform;
use galeed::json::{self, Value};

pub const REQUEST_KIND: &str = "galeed-desk.accession-request/1";

pub const DECLARATION_KIND: &str = "galeed-desk.declaration/1";

pub const BOOK_PENDING_SLOT: u8 = 2;

pub fn pending_slot(holder: &[u8; 20]) -> String {
    let mut pre = [0u8; 64];
    pre[12..32].copy_from_slice(holder);
    pre[63] = BOOK_PENDING_SLOT;
    hexform::encode(&galeed::cryptox::keccak256(&pre))
}

pub fn request_unsigned(raw: &[u8]) -> Option<galeed_chain::send::Unsigned> {
    let body = raw.get(1..).filter(|_| raw.first() == Some(&2))?;
    let item = galeed_chain::rlp::decode_all(body)?;
    let f = item.list()?;
    let int = |i: usize| f.get(i).and_then(|x| x.bytes()).filter(|b| b.len() <= 16).map(|b| b.iter().fold(0u128, |a, d| (a << 8) | u128::from(*d)));
    let small = |i: usize| int(i).and_then(|x| u64::try_from(x).ok());
    let to = f.get(5).and_then(|x| x.bytes()).and_then(|b| <[u8; 20]>::try_from(b).ok())?;
    let data = f.get(7).and_then(|x| x.bytes())?.to_vec();
    Some(galeed_chain::send::Unsigned { chain_id: small(0)?, nonce: small(1)?, max_priority_fee: small(2)?, max_fee: small(3)?, gas: small(4)?, to, value: int(6)?, data })
}

pub fn request_cost(tx: &galeed_chain::send::Unsigned, data: u128) -> Option<u128> {
    galeed_chain::send::Fees { max_fee: tx.max_fee, priority: tx.max_priority_fee, gas_limit: tx.gas, from_chain: true, data }.cap_wei().checked_add(tx.value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub to: String,
    pub holder: String,
    pub chain: u64,
    pub raw: Vec<u8>,
}

pub fn request(raw: &[u8], holder: &str, to: &str, chain: u64) -> Result<Vec<u8>, galeed::token::Token> {
    json::canonical(&cmd::obj(vec![
        (n::RD_CHAIN_ID, Value::Int(chain)),
        (n::K_HOLDER, cmd::s(&holder.to_ascii_lowercase())),
        (n::RD_KIND, cmd::s(REQUEST_KIND)),
        (n::K_RAW, cmd::s(&hexform::encode(raw))),
        (n::RD_TO, cmd::s(&to.to_ascii_lowercase())),
    ]))
}

pub fn read_request(bytes: &[u8], chain: u64, book: &[u8; 20]) -> Result<Request, &'static str> {
    let v = json::read_open(bytes).ok_or(n::R_REQUEST_FORM)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
    if text(n::RD_KIND).as_deref() != Some(REQUEST_KIND) || v.get(n::RD_CHAIN_ID) != Some(&Value::Int(chain)) {
        return Err(n::R_REQUEST_FORM);
    }
    let (Some(holder), Some(to), Some(raw)) = (text(n::K_HOLDER).filter(|h| hexform::is_hex20(h)), text(n::RD_TO), text(n::K_RAW).and_then(|r| hexform::decode(&r))) else {
        return Err(n::R_REQUEST_FORM);
    };
    let holder_bytes: [u8; 20] = hexform::decode(&holder).and_then(|b| b.try_into().ok()).ok_or(n::R_REQUEST_FORM)?;
    let tx = galeed_chain::tx::from_raw(&raw).ok_or(n::R_REQUEST_FORM)?;
    let signer = tx.sender.map(|s| hexform::encode(&s)).ok_or(n::R_REQUEST_FORM)?;
    let want = galeed_anchor::abi::call_address(galeed_anchor::abi::BOOK_ACCEDE, &holder_bytes);
    if tx.chain_id != Some(chain) || tx.to.as_ref() != Some(book) || tx.input != want || signer != to {
        return Err(n::R_REQUEST_FORM);
    }
    Ok(Request { to: signer, holder, chain, raw })
}

pub fn certificate(holder: &str, to: &str, chain: u64, tx: &str) -> Result<Vec<u8>, galeed::token::Token> {
    json::canonical(&cmd::obj(vec![
        (n::RD_CHAIN_ID, Value::Int(chain)),
        (n::K_HOLDER, cmd::s(&holder.to_ascii_lowercase())),
        (n::RD_KIND, cmd::s(DECLARATION_KIND)),
        (n::RD_TO, cmd::s(&to.to_ascii_lowercase())),
        (n::K_TX_HASH, cmd::s(&tx.to_ascii_lowercase())),
    ]))
}

pub fn read_certificate(bytes: &[u8], chain: u64) -> Result<(String, String), &'static str> {
    let v = json::read_open(bytes).ok_or(n::R_REQUEST_FORM)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
    if text(n::RD_KIND).as_deref() != Some(DECLARATION_KIND) || v.get(n::RD_CHAIN_ID) != Some(&Value::Int(chain)) {
        return Err(n::R_REQUEST_FORM);
    }
    match (text(n::K_HOLDER).filter(|h| hexform::is_hex20(h)), text(n::RD_TO).filter(|t| hexform::is_hex20(t))) {
        (Some(h), Some(t)) => Ok((h, t)),
        _ => Err(n::R_REQUEST_FORM),
    }
}

pub fn to_itself(from: &str, to: &str) -> bool {
    from.trim().eq_ignore_ascii_case(to.trim())
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToRefusal {
    Served,
    OpenedHere,
    OpenedOnChain,
}

impl ToRefusal {
    pub fn name(&self) -> &'static str {
        match self {
            ToRefusal::Served => n::R_TO_SERVED,
            ToRefusal::OpenedHere => n::R_TO_OPENED_HERE,
            ToRefusal::OpenedOnChain => n::R_TO_OPENED_ON_CHAIN,
        }
    }
}

pub fn to_refusal(to: &str, lineage: &[String], opened_here: bool) -> Option<ToRefusal> {
    let to = to.trim().to_ascii_lowercase();
    if lineage.iter().any(|k| k.eq_ignore_ascii_case(&to)) {
        return Some(ToRefusal::Served);
    }
    opened_here.then_some(ToRefusal::OpenedHere)
}


pub fn opened_here(data: Option<&std::path::Path>, to: &str) -> bool {
    let Some(data) = data else { return false };
    let Some(dir) = galeed_store::places::ledger_dir(data, &to.trim().to_ascii_lowercase()) else { return false };
    if !galeed_store::local::exists(&dir) {
        return false;
    }
    crate::ledger::pile(&dir).map_or(true, |p| !p.entries.is_empty())
}

pub fn opened_on_chain(net: &crate::net::Net, entries: &[Vec<u8>], root: &str, chain: u64, registry: &str, to: &str) -> Result<Result<bool, Value>, crate::cmd::Misuse> {
    let to = to.trim().to_ascii_lowercase();
    let mut material = crate::basisgen::SeatMaterial::of(root, entries);
    material.senders = std::iter::once(to.clone()).collect();
    let basis = match crate::basisgen::with_heads(net, &[material.window(chain, Some(registry), 0)])? {
        Ok(b) => b,
        Err(face) => return Ok(Err(face)),
    };
    Ok(match crate::ledger::scan_input(net, &basis, &to)? {
        crate::ledger::Scanned::Failed(face) => Err(face),
        crate::ledger::Scanned::Input { value, .. } => Ok(crate::ledger::carried_ledger(&value).is_some_and(|(_, e)| !e.is_empty())),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    Refused(Value),
    Book(Value),
}

impl Stop {
    pub fn face(&self) -> &Value {
        match self {
            Stop::Refused(f) | Stop::Book(f) => f,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn to_check(dir: &std::path::Path, root: &str, holder: &str, to: &str, data: Option<&std::path::Path>, chain: Option<(&crate::net::Net, u64, &str)>, carried: Option<&str>) -> Result<Option<Stop>, crate::cmd::Misuse> {
    let refused = |r: ToRefusal| crate::cmd::refused_by(crate::codes::Reason::SuccessionRefused, r.name(), vec![(n::B_TO, crate::cmd::s(&to.trim().to_ascii_lowercase()))]);
    let pile = match crate::ledger::pile(&dir.to_path_buf()) {
        Ok(p) => p,
        Err(face) => return Ok(Some(Stop::Refused(crate::ledger::store_refused(face)))),
    };
    if carried.is_none() {
        let mut lineage = crate::ledger::lineage_keys(dir, root);
        lineage.push(holder.to_ascii_lowercase());
        if let Some(r) = to_refusal(to, &lineage, opened_here(data, to)) {
            return Ok(Some(Stop::Refused(refused(r))));
        }
    }
    if let Some(count) = owed(dir, root, holder, &pile.entries, carried) {
        return Ok(Some(Stop::Refused(crate::cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_OWED_ANCHORS, vec![(n::K_DETAIL, crate::cmd::s(&count.to_string()))]))));
    }
    let Some((net, chain, registry)) = chain else { return Ok(None) };
    if carried.is_none() {
        match opened_on_chain(net, &pile.entries, root, chain, registry, to)? {
            Ok(false) => {}
            Ok(true) => return Ok(Some(Stop::Refused(refused(ToRefusal::OpenedOnChain)))),
            Err(face) => return Ok(Some(Stop::Refused(crate::cmd::refused(crate::codes::Reason::Scan, vec![(n::K_SCAN, face)])))),
        }
    }
    let eps = net.endpoints(&[chain])?;
    Ok(crate::v4::declare_ready(net, &eps, chain, holder, to).err().map(Stop::Book))
}

pub fn owed(dir: &std::path::Path, root: &str, holder: &str, entries: &[Vec<u8>], carried: Option<&str>) -> Option<usize> {
    owed_among(entries, holder, &crate::vault_own::port().proven(dir, root)?, carried)
}

pub fn owed_among(entries: &[Vec<u8>], holder: &str, proven: &std::collections::BTreeSet<String>, carried: Option<&str>) -> Option<usize> {
    let count = entries
        .iter()
        .filter_map(|b| galeed::entry::check(b).ok().map(|e| (hexform::encode(&galeed::cryptox::sha256(b)), e.author)))
        .filter(|(id, author)| author.eq_ignore_ascii_case(holder) && !proven.contains(&id.to_ascii_lowercase()) && !carried.is_some_and(|c| c.eq_ignore_ascii_case(id)))
        .count();
    (count > 0).then_some(count)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sweep {
    Send { held: u128, value: u128, fees: galeed_chain::send::Fees },
    Short { held: u128, cost: u128 },
    Unsettled { held: u128 },
}

impl Sweep {
    pub fn held(&self) -> u128 {
        match self {
            Sweep::Send { held, .. } | Sweep::Short { held, .. } | Sweep::Unsettled { held } => *held,
        }
    }
}

pub const SWEEP_FEE_UNREAD: &str = "sweep-fee-unread";

pub const SWEEP_ASKS: usize = 4;

fn transfer_call(from: &[u8; 20], to: &[u8; 20], value: u128, data: &[u8]) -> Value {
    let mut call = vec![
        ("from".into(), Value::Str(hexform::encode(from))),
        ("to".into(), Value::Str(hexform::encode(to))),
        ("value".into(), Value::Str(format!("0x{value:x}"))),
    ];
    if !data.is_empty() {
        call.insert(0, ("data".into(), Value::Str(hexform::encode(data))));
    }
    Value::Obj(call)
}

fn quantity(v: &Value) -> Result<u128, Value> {
    v.as_str().and_then(galeed_chain::settle::wei).ok_or_else(|| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, v.clone())]))
}

pub fn sweep_reading(net: &crate::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, from: &[u8; 20], to: &[u8; 20], weakest: &mut &'static str) -> Result<Sweep, Value> {
    sweep_reading_of(net, eps, chain, from, to, &[], |n| n, weakest)
}

#[allow(clippy::too_many_arguments)]
pub fn sweep_reading_of(net: &crate::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, from: &[u8; 20], to: &[u8; 20], data: &[u8], limit_of: fn(u64) -> u64, weakest: &mut &'static str) -> Result<Sweep, Value> {
    let held = quantity(&net.read_value(eps, chain, n::M_BALANCE, Value::Arr(vec![Value::Str(hexform::encode(from)), Value::Str("latest".into())]), weakest)?)?;
    let reading = galeed_chain::settle::fee_reading(&net.wire, eps, chain);
    if reading.head.is_none() || reading.base.is_none() {
        return Err(cmd::refused_by(crate::codes::Reason::Read, SWEEP_FEE_UNREAD, vec![]));
    }
    let fees = reading.fees;
    if held == 0 {
        return Ok(Sweep::Short { held, cost: 0 });
    }
    let limit_at = |value: u128, weakest: &mut &'static str| net.estimate(eps, chain, transfer_call(from, to, value, data), weakest).map(limit_of);
    let mut asked = (held / 2).max(1);
    let mut limit = limit_at(asked, weakest)?;
    let fees = fees.with_data(net.data_fee(eps, chain, &galeed_chain::send::Fees { gas_limit: limit, ..fees }.draft(chain, *to, asked, data), weakest)?);
    for i in 1..=SWEEP_ASKS {
        let cost = fees.at_gas(limit);
        if cost >= held {
            return Ok(Sweep::Short { held, cost });
        }
        let value = held - cost;
        if value == asked {
            return Ok(Sweep::Send { held, value, fees: galeed_chain::send::Fees { gas_limit: limit, ..fees } });
        }
        if i == SWEEP_ASKS {
            break;
        }
        let at = limit_at(value, weakest)?;
        if at <= limit {
            return Ok(Sweep::Send { held, value, fees: galeed_chain::send::Fees { gas_limit: at, ..fees } });
        }
        (asked, limit) = (value, at);
    }
    Ok(Sweep::Unsettled { held })
}

#[allow(clippy::too_many_arguments)]
pub fn sweep_send(net: &crate::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, key: &galeed::cryptox::Privkey, to: &[u8; 20], value: u128, fees: galeed_chain::send::Fees, weakest: &mut &'static str) -> Result<String, Value> {
    sweep_send_noted(net, eps, chain, key, to, value, fees, weakest, &mut |_| ())
}

#[allow(clippy::too_many_arguments)]
pub fn sweep_send_noted(net: &crate::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, key: &galeed::cryptox::Privkey, to: &[u8; 20], value: u128, fees: galeed_chain::send::Fees, weakest: &mut &'static str, handed: &mut dyn FnMut(&str)) -> Result<String, Value> {
    let from = key.address();
    let nonce = net.read_value(eps, chain, n::M_NONCE, galeed_chain::send::nonce_params(&from), weakest)?;
    let nonce = u64::try_from(quantity(&nonce)?).map_err(|_| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, nonce.clone())]))?;
    let (raw, hash) = galeed_chain::send::sign_plain(key.bytes(), chain, *to, value, &[], fees, nonce).map_err(|t| cmd::refused(crate::codes::Reason::Send, vec![(n::K_ERROR, Value::Str(format!("{t:?}")))]))?;
    net.broadcast(eps, chain, &hexform::encode(&raw), nonce, to)?;
    let tx = hexform::encode(&hash);
    handed(&tx);
    let receipt = net.receipt(eps, chain, &tx)?;
    match crate::net::landed(Some(&receipt)) {
        Ok(_) => Ok(tx),
        Err((why, status)) => Err(cmd::refused_by(crate::codes::Reason::RefusedTx, why, vec![(n::K_STATUS, status), (n::K_TX_HASH, cmd::s(&tx))])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_succession_to_the_address_handing_over_is_to_itself() {
        let a = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        assert!(to_itself(a, a));
        assert!(to_itself(a, "0x7E5F4552091A69125D5DFCB7B8C2659029395BDF"));
        assert!(to_itself(a, " 0x7e5f4552091a69125d5dfcb7b8c2659029395bdf\n"));
        assert!(!to_itself(a, "0x7e5f4552091a69125d5dfcb7b8c2659029395bde"));
        assert!(!to_itself(a, "0x0000000000000000000000000000000000000000"));
    }

    fn key(n: u8) -> galeed::cryptox::Privkey {
        let mut b = [0u8; 32];
        b[31] = n;
        galeed::cryptox::Privkey::from_bytes(&b).unwrap()
    }

    fn signed_request(new: &galeed::cryptox::Privkey, holder: [u8; 20], book: [u8; 20], chain: u64) -> Vec<u8> {
        let plan = galeed_anchor::tx::Plan { chain_id: chain, nonce: 0, gas_limit: 120_000, max_fee: 2_000_000_000, max_priority: 1 };
        let signed = galeed_anchor::tx::sign_and_encode(new, &plan, &galeed_anchor::tx::Call::Accede { book, holder }).unwrap();
        request(&signed.raw, &hexform::encode(&holder), &hexform::encode(&new.address()), chain).unwrap()
    }

    #[test]
    fn an_accession_request_reads_only_as_the_key_that_signed_it() {
        let (old, new, other) = (key(1), key(2), key(3));
        let (book, chain) = ([0x3d; 20], 11155111);
        let good = signed_request(&new, old.address(), book, chain);
        let r = read_request(&good, chain, &book).expect("the new key's own request");
        assert_eq!((r.to.as_str(), r.holder.as_str()), (hexform::encode(&new.address()).as_str(), hexform::encode(&old.address()).as_str()));
        assert_eq!(read_request(&good, 1, &book), Err(n::R_REQUEST_FORM), "another chain");
        assert_eq!(read_request(&good, chain, &[0x11; 20]), Err(n::R_REQUEST_FORM), "another book");
        let forged = String::from_utf8(good.clone()).unwrap().replace(&hexform::encode(&new.address()), &hexform::encode(&other.address()));
        assert_eq!(read_request(forged.as_bytes(), chain, &book), Err(n::R_REQUEST_FORM), "a `to` the signature does not recover");
        let renamed = String::from_utf8(good).unwrap().replace(&hexform::encode(&old.address()), &hexform::encode(&other.address()));
        assert_eq!(read_request(renamed.as_bytes(), chain, &book), Err(n::R_REQUEST_FORM), "a holder the transaction does not take up");
        assert_eq!(read_request(b"{}", chain, &book), Err(n::R_REQUEST_FORM));
    }

    #[test]
    fn a_declaration_certificate_reads_back_for_its_chain() {
        let (h, t) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        let c = certificate(h, t, 1, "0x01").unwrap();
        assert_eq!(read_certificate(&c, 1), Ok((h.to_string(), t.to_string())));
        assert_eq!(read_certificate(&c, 11155111), Err(n::R_REQUEST_FORM), "another chain");
    }

    #[test]
    fn a_to_that_served_or_opened_a_ledger_is_refused_by_name() {
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let lineage = vec![a.to_string(), b.to_string()];
        assert_eq!(to_refusal(&b.to_ascii_uppercase().replace("0X", "0x"), &lineage, false), Some(ToRefusal::Served));
        assert_eq!(to_refusal(c, &lineage, true), Some(ToRefusal::OpenedHere));
        assert_eq!(to_refusal(c, &lineage, false), None);
    }
}
