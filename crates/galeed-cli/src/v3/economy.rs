use super::*;

#[derive(Default)]
pub struct Deployments {
    pub held: Vec<(String, String)>,
    pub unread: Vec<(String, String, Value)>,
}

pub fn deployments(o: &Opts, net: &Net, eps: &Endpoints, chain: u64, judge: &str) -> Result<Result<Deployments, Value>, Misuse> {
    if o.on(n::O_ALL)? {
        let code = cmd::word(o.req(n::O_CODE_HASH)?)?;
        let from = cmd::int(o.req(n::O_FROM_BLOCK)?)?;
        let judges = match crate::v4::chain_record_keys(net, eps, chain, judge) {
            Ok(k) => k,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let mut out = Deployments::default();
        read::discover_ahead(&net.wire, eps, chain, &judges.iter().map(|j| (j.as_str(), None, from)).collect::<Vec<_>>());
        for judge in &judges {
            let record = net.record_for(judge);
            let d = match read::discover_in(&net.wire, eps, chain, judge, None, &code, from, record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)) {
                Ok(d) => d,
                Err(e) => return Ok(Err(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))),
            };
            if let Err(refusal) = discovery_clean(&d.value) {
                return Ok(Err(refusal));
            }
            let holder = judge.to_ascii_lowercase();
            for i in d.value.instances {
                let row = (i.address, holder.clone());
                if !out.held.contains(&row) {
                    out.held.push(row);
                }
            }
            for u in d.value.unread {
                if !out.held.iter().any(|(c, h)| *c == u.address && *h == holder) && !out.unread.iter().any(|(c, h, _)| *c == u.address && *h == holder) {
                    out.unread.push((u.address, holder.clone(), cmd::read_refused(crate::codes::Reason::VenueRead, &u.why, vec![])));
                }
            }
        }
        Ok(Ok(out))
    } else {
        let holder = match o.get(n::O_HOLDER) {
            Some(h) => cmd::address(h)?,
            None => String::new(),
        };
        Ok(Ok(Deployments { held: vec![(cmd::address(o.req(n::O_CONTRACT)?)?, holder)], unread: Vec::new() }))
    }
}

pub fn account_write(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, contract: &str, call: &write::Account) -> (Value, Option<Value>) {
    let (face, receipt, before) = account_sent(net, eps, chain, key, contract, call.data());
    (if before { cmd::with(face, n::K_EARLIER, Value::Bool(true)) } else { face }, receipt)
}

pub(super) fn account_call(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, contract: &str, data: Vec<u8>) -> Value {
    account_sent(net, eps, chain, key, contract, data).0
}

fn account_sent(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, contract: &str, data: Vec<u8>) -> (Value, Option<Value>, bool) {
    let Some(venue) = deployment::code_bytes(contract).and_then(|b| b.try_into().ok()) else { return (cmd::refused(crate::codes::Reason::VenueRead, vec![]), None, false) };
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match net.send_call(eps, chain, key, &tx::Call::Venue { venue, data }, &mut weakest) {
        Ok((signed, receipt)) => (receipt_face(&signed, &receipt), Some(receipt), signed.raw.is_empty()),
        Err(refusal) => (refusal, None, false),
    }
}

pub fn payout_refused(payout: &str, signers: &[String]) -> bool {
    signers.iter().any(|s| lower(s) == lower(payout))
}


pub fn vault_signers() -> Result<Vec<String>, Value> {
    crate::vault_own::port().identities().map(|v| v.into_iter().map(|i| lower(&i.address)).collect())
}

pub fn already_registered(current: &str) -> bool {
    current != hexform::encode(&[0u8; 20])
}


pub(super) fn commit_window_open(in_flight: &[bool]) -> bool {
    in_flight.is_empty() || in_flight.iter().any(|x| *x)
}


pub(crate) fn venue_commit(o: &Opts) -> Verb {
    let contract = cmd::address(o.req(n::O_CONTRACT)?)?;
    let case = cmd::word_bytes(o.req(n::O_CASE)?)?.1;
    let manifest = cmd::word_bytes(o.req(n::O_MANIFEST_HASH)?)?.1;
    let key = match venue_key(o)? {
        Ok(h) => h.key,
        Err(refusal) => return Ok(refusal),
    };
    let (body, _) = match amanah_body_of(o)? {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    let (net, eps, chain) = net_and_eps(o)?;
    let out = match coverage(&net, &eps, chain, &contract, &body) {
        Err(refusal) => refusal,
        Ok(_) => commit_if_open(&net, &eps, chain, &key, &contract, case, manifest),
    };
    Ok(out)
}

pub fn commit_if_open(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, contract: &str, case: [u8; 32], manifest: [u8; 32]) -> Value {
    let seats = match seated::rows(net, eps, chain, contract, None, Some(&case)) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    let mut flights = Vec::new();
    read::faces_together(&net.wire, eps, chain, &seats.iter().map(|(_, _, s)| (contract.to_string(), case, *s)).collect::<Vec<_>>());
    for (_, _, s) in &seats {
        match read::seat_of(&net.wire, eps, chain, contract, &case, *s) {
            Ok(seat) => flights.push(seat.value.in_flight()),
            Err(e) => return cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]),
        }
    }
    if commit_window_open(&flights) {
        account_call(net, eps, chain, key, contract, write::Write::Commit { case_id: case, manifest }.data())
    } else {
        cmd::refused(crate::codes::Reason::CaseEnded, vec![(n::K_ROWS, Value::Int(flights.len() as u64))])
    }
}
