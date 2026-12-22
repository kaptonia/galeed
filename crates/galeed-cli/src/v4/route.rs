use super::*;

pub(super) fn route_direct(key_is_sender: bool, sender_code_empty: bool) -> bool {
    key_is_sender && sender_code_empty
}


pub enum Routed {
    Sent { face: Value, receipt: Option<Value> },
    Calldata { call: Value, face: Value },
}

pub fn code_at(net: &Net, eps: &Endpoints, chain: u64, address: &str) -> Result<bool, Value> {
    match deployment::recognise(&net.wire, eps, chain, address, "") {
        deployment::Recognised::NoCode { .. } => Ok(false),
        deployment::Recognised::Unavailable { reading, who } => {
            let mut more = vec![(n::K_CONTRACT, cmd::s(address)), (n::K_ERROR, cmd::s(&reading))];
            if !who.is_empty() {
                more.push((galeed_chain::consensus::K_WHO, galeed_chain::consensus::who_face(&who)));
            }
            Err(cmd::refused(crate::codes::Reason::Read, more))
        }
        _ => Ok(true),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeState {
    Code,
    NoCode,
    Unread,
    NotRead,
}

impl CodeState {
    pub const ALL: [CodeState; 4] = [CodeState::Code, CodeState::NoCode, CodeState::Unread, CodeState::NotRead];

    pub fn name(self) -> &'static str {
        match self {
            CodeState::Code => n::CS_CODE,
            CodeState::NoCode => n::CS_NO_CODE,
            CodeState::Unread => n::CS_UNREAD,
            CodeState::NotRead => n::CS_NOT_READ,
        }
    }
}

pub fn code_of(line: Option<(&Net, &Endpoints)>, chain: u64, address: &str) -> CodeState {
    code_state(line.map(|(net, eps)| code_at(net, eps, chain, address).ok()))
}

pub fn code_state(read: Option<Option<bool>>) -> CodeState {
    match read {
        None => CodeState::NotRead,
        Some(Some(true)) => CodeState::Code,
        Some(Some(false)) => CodeState::NoCode,
        Some(None) => CodeState::Unread,
    }
}


pub fn guild_addresses(g: &ro::Guild) -> Vec<String> {
    let mut out: Vec<String> = std::iter::once(lower(&g.guild)).chain(g.judges.iter().chain(&g.verifiers).map(|r| lower(&r.walk.final_addr))).collect();
    out.sort();
    out.dedup();
    out
}

pub fn codes_of(line: Option<(&Net, &Endpoints)>, chain: u64, addresses: &[String]) -> Vec<CodeState> {
    if let Some((net, eps)) = line {
        deployment::codes_ahead(&net.wire, eps, chain, addresses);
    }
    addresses.iter().map(|a| code_of(line, chain, a)).collect()
}

pub fn codes_face(line: Option<(&Net, &Endpoints)>, chain: u64, addresses: &[String]) -> Value {
    Value::Obj(addresses.iter().zip(codes_of(line, chain, addresses)).map(|(a, c)| (a.clone(), cmd::s(c.name()))).collect())
}

pub enum Signer<'a> {
    Opts(&'a Opts),
    Key(Option<&'a Privkey>),
    Company(&'a Collect<'a>),
}

pub struct Collect<'a> {
    pub key: Option<&'a Privkey>,
    calls: std::cell::RefCell<Vec<([u8; 20], Vec<u8>)>>,
    after: std::cell::RefCell<Vec<(OsString, Value)>>,
}

impl<'a> Collect<'a> {
    pub fn new(key: Option<&'a Privkey>) -> Collect<'a> {
        Collect { key, calls: std::cell::RefCell::new(Vec::new()), after: std::cell::RefCell::new(Vec::new()) }
    }

    pub(super) fn defer(&self, book: &OsString, row: Value) {
        self.after.borrow_mut().push((book.clone(), row));
    }

    pub fn record_after(&self) -> Result<(), Misuse> {
        for (book, row) in std::mem::take(&mut *self.after.borrow_mut()) {
            let rows = engagements_of(&book)?.map_err(|_| Misuse::of_value(crate::codes::Reason::Unreadable, &book, crate::out::Said::NotShape))?;
            record_engagement(&book, rows, row)?;
        }
        Ok(())
    }

    pub fn take(&self) -> Vec<([u8; 20], Vec<u8>)> {
        std::mem::take(&mut *self.calls.borrow_mut())
    }
}

pub fn route_with(signer: &Signer, net: &Net, eps: &Endpoints, chain: u64, sender: &str, call: tx::Call) -> Result<Routed, Misuse> {
    match signer {
        Signer::Opts(o) => route_one(o, net, eps, chain, sender, call),
        Signer::Key(k) => route_key(*k, net, eps, chain, sender, call),
        Signer::Company(c) => {
            if let Err(refusal) = handed_on(net, eps, chain, sender, &call) {
                return Ok(Routed::Sent { face: refusal, receipt: None });
            }
            Ok(propose_call(c, chain, sender, call)?)
        }
    }
}

fn handed_on(net: &Net, eps: &Endpoints, chain: u64, sender: &str, call: &tx::Call) -> Result<(), Value> {
    if matches!(call, tx::Call::Publish { .. } | tx::Call::SetStatus { .. } | tx::Call::Anchor { .. }) {
        super::still_current(net, eps, chain, sender)?;
    }
    Ok(())
}

fn propose_call(c: &Collect, chain: u64, sender: &str, call: tx::Call) -> Result<Routed, Misuse> {
    let sender_bytes: [u8; 20] = hexform::decode_form(sender).try_into().map_err(|_| Misuse::flag(n::O_GUILD, crate::out::Said::NotHex20))?;
    let (to, data) = call.to_and_data(&sender_bytes);
    c.calls.borrow_mut().push((to, data.clone()));
    Ok(proposed_face(chain, &to, &data))
}


fn proposed_face(chain: u64, to: &[u8; 20], data: &[u8]) -> Routed {
    let (to_hex, data_hex) = (hexform::encode(to), hexform::encode(data));
    let call = cmd::obj(vec![
        (n::CALL_CHAIN_ID, Value::Int(chain)),
        (n::CALL_DATA, cmd::s(&data_hex)),
        (n::CALL_GAS, Value::Null),
        (n::CALL_TO, cmd::s(&to_hex)),
        (n::CALL_VALUE, cmd::s(n::CALL_ZERO_VALUE)),
    ]);
    let face = cmd::obj(vec![(n::K_CALLDATA, cmd::obj(vec![(n::K_DATA, cmd::s(&data_hex)), (n::K_TO, cmd::s(&to_hex))])), (n::K_OK, Value::Bool(true)), (n::K_ROUTE, cmd::s(n::ROUTE_PROPOSAL))]);
    Routed::Calldata { call, face }
}

pub(super) fn route_one(o: &Opts, net: &Net, eps: &Endpoints, chain: u64, sender: &str, call: tx::Call) -> Result<Routed, Misuse> {
    let key: Option<Privkey> = match (o.get(n::O_KEY), o.get(n::O_VAULT)) {
        (None, None) => None,
        _ => match keysource::open(o, galeed::literals::SEAT_GUILD)? {
            Ok(h) => Some(h.key),
            Err(refusal) => return Ok(Routed::Sent { face: refusal, receipt: None }),
        },
    };
    route_key(key.as_ref(), net, eps, chain, sender, call)
}

pub fn route_key(key: Option<&Privkey>, net: &Net, eps: &Endpoints, chain: u64, sender: &str, call: tx::Call) -> Result<Routed, Misuse> {
    if let Err(refusal) = handed_on(net, eps, chain, sender, &call) {
        return Ok(Routed::Sent { face: refusal, receipt: None });
    }
    let key_is_sender = key.is_some_and(|k| hexform::encode(&k.address()) == sender);
    let code_empty = match code_at(net, eps, chain, sender) {
        Ok(has) => !has,
        Err(refusal) => return Ok(Routed::Sent { face: refusal, receipt: None }),
    };
    let sender_bytes: [u8; 20] = hexform::decode_form(sender).try_into().map_err(|_| Misuse::flag(n::O_GUILD, crate::out::Said::NotHex20))?;
    let (to, data) = call.to_and_data(&sender_bytes);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    if let (true, Some(k)) = (route_direct(key_is_sender, code_empty), key) {
        return Ok(match net.send_call(eps, chain, k, &call, &mut weakest) {
            Ok((signed, receipt)) => {
                let judged = crate::net::landed(Some(&receipt));
                let ok = judged.is_ok();
                let (status, why) = match judged {
                    Ok(s) => (s, None),
                    Err((w, s)) => (s, Some(w)),
                };
                let mut face = cmd::obj(vec![(n::K_OK, Value::Bool(ok)), (n::K_ROUTE, cmd::s(n::ROUTE_EOA)), (n::K_STATUS, status), (n::K_TX_HASH, cmd::s(&hexform::encode(&signed.tx_hash)))]);
                if let Some(w) = why {
                    face = cmd::refused_as(face, w);
                }
                Routed::Sent { face, receipt: Some(receipt) }
            }
            Err(refusal) => Routed::Sent { face: refusal, receipt: None },
        });
    }
    let gas = net
        .planned_gas(eps, chain, &sender_bytes, &to, &data, &mut weakest)
        .map_or(Value::Null, Value::Int);
    let to_hex = hexform::encode(&to);
    let data_hex = hexform::encode(&data);
    let call_row = cmd::obj(vec![
        (n::CALL_CHAIN_ID, Value::Int(chain)),
        (n::CALL_DATA, cmd::s(&data_hex)),
        (n::CALL_GAS, gas.clone()),
        (n::CALL_TO, cmd::s(&to_hex)),
        (n::CALL_VALUE, cmd::s(n::CALL_ZERO_VALUE)),
    ]);
    let face = cmd::obj(vec![
        (n::K_CALLDATA, cmd::obj(vec![(n::K_DATA, cmd::s(&data_hex)), (n::K_TO, cmd::s(&to_hex))])),
        (n::K_GAS, gas),
        (n::K_OK, Value::Bool(true)),
        (n::K_ROUTE, cmd::s(n::ROUTE_CALLDATA)),
    ]);
    Ok(Routed::Calldata { call: call_row, face })
}

pub enum Conn<'a> {
    Make(&'a mut dyn FnMut() -> Result<(Net, Endpoints), Misuse>),
    Held(&'a Net, &'a Endpoints),
}

pub enum Line<'a> {
    Owned(Net, Endpoints),
    Held(&'a Net, &'a Endpoints),
}

impl Line<'_> {
    pub fn net(&self) -> &Net {
        match self {
            Line::Owned(n, _) => n,
            Line::Held(n, _) => n,
        }
    }

    pub fn eps(&self) -> &Endpoints {
        match self {
            Line::Owned(_, e) => e,
            Line::Held(_, e) => e,
        }
    }
}

impl<'a> Conn<'a> {
    pub fn open(&mut self) -> Result<Line<'a>, Misuse> {
        match self {
            Conn::Make(f) => f().map(|(n, e)| Line::Owned(n, e)),
            Conn::Held(n, e) => Ok(Line::Held(n, e)),
        }
    }
}

#[cfg(test)]
mod code_state_tests {
    use super::*;

    #[test]
    fn a_code_read_has_four_states_and_unread_is_never_no_code() {
        assert_eq!(code_state(None), CodeState::NotRead);
        assert_eq!(code_state(Some(None)), CodeState::Unread);
        assert_eq!(code_state(Some(Some(true))), CodeState::Code);
        assert_eq!(code_state(Some(Some(false))), CodeState::NoCode);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawSent {
    pub tx: String,
    pub block: Option<u64>,
    pub from: String,
}

pub fn draw_send(net: &Net, eps: &Endpoints, chain: u64, keys: &[Privkey], case: &[u8; 20], data: &[u8], route_gas: Option<u64>) -> Result<DrawSent, Value> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let mut unread: Option<Value> = None;
    let mut coded: Option<Value> = None;
    let mut poor = false;
    for key in keys {
        let sender = key.address();
        if let Ok((head, _)) = galeed_chain::consensus::head_block(&net.wire, eps, chain) {
            net.ask_layer(eps, chain, &net.send_asks(chain, head, &sender, case, data, true));
        }
        match net.key_code(eps, chain, &sender) {
            Ok(()) => {}
            Err(r @ galeed_chain::delegation::Refusal::Unread { .. }) => {
                unread.get_or_insert_with(|| crate::net::key_refusal(&r));
                continue;
            }
            Err(r) => {
                coded.get_or_insert_with(|| crate::net::key_refusal(&r));
                continue;
            }
        }
        let have = match galeed_chain::settle::balance_first(&net.wire, eps, chain, &hexform::encode(&sender)) {
            Ok(have) => have,
            Err(errors) => {
                unread.get_or_insert_with(|| crate::net::balance_unread(errors));
                continue;
            }
        };
        if !draw_funded(have, 1) {
            poor = true;
            continue;
        }
        let estimate = net.estimate(eps, chain, galeed_chain::send::estimate_call(&sender, case, data), &mut weakest)?;
        let gas = draw_gas(estimate, route_gas)?;
        let nonce = net.read_value(eps, chain, n::M_NONCE, galeed_chain::send::nonce_params(&sender), &mut weakest)?;
        let nonce = nonce.as_str().and_then(hex_quantity).ok_or_else(|| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, nonce.clone())]))?;
        let fees = galeed_chain::send::Fees { gas_limit: gas, ..galeed_chain::settle::fee_reading(&net.wire, eps, chain).fees.with_estimate(estimate) };
        let fees = fees.with_data(net.data_fee(eps, chain, &fees.draft(chain, *case, 0, data), &mut weakest)?);
        let plan = crate::net::plan_of(chain, nonce, &fees);
        if !draw_funded(have, fees.cap_wei()) {
            poor = true;
            continue;
        }
        let call = tx::Call::Venue { venue: *case, data: data.to_vec() };
        let signed = tx::sign_and_encode(key, &plan, &call).ok_or_else(|| cmd::refused(crate::codes::Reason::SendRefused, vec![]))?;
        let (_, receipt) = net.settle(eps, chain, key, &plan, fees, &call, &signed.raw_hex())?;
        crate::net::landed(Some(&receipt)).map_err(|(why, face)| cmd::refused_by(crate::codes::Reason::SendRefused, why, vec![(n::K_RECEIPT, face)]))?;
        let block = receipt.get(n::L_BLOCK_NUMBER).and_then(Value::as_str).and_then(hex_quantity);
        return Ok(DrawSent { tx: hexform::encode(&signed.tx_hash), block, from: hexform::encode(&sender) });
    }
    Err(unread.or(coded.filter(|_| !poor)).unwrap_or_else(|| cmd::refused_by(crate::codes::Reason::Funds, DRAW_NO_FUNDS, vec![])))
}
