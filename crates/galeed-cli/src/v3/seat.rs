use super::*;

pub fn seat_write(net: &Net, eps: &Endpoints, chain: u64, contract: &str, key: &Privkey, call: &write::Write, seat_key: &SeatKey) -> Result<(Value, Option<Value>, bool), Value> {
    seat_write_as(net, eps, chain, contract, key, call, seat_key).map(|(face, after, landed, _)| (face, after, landed))
}

struct Ready {
    to: [u8; 20],
    before: read::Sourced<galeed_venue::seat::Seat>,
    current: String,
    held: Option<Privkey>,
}

fn ready(net: &Net, eps: &Endpoints, chain: u64, contract: &str, key: &Privkey, call: &write::Write, seat_key: &SeatKey) -> Result<Ready, Value> {
    let to: [u8; 20] = deployment::code_bytes(contract).and_then(|b| b.try_into().ok()).ok_or_else(|| cmd::refused(crate::codes::Reason::VenueRead, vec![]))?;
    let (case_id, seat_no) = call.seat_key();
    if let Ok((head, _)) = galeed_chain::consensus::head_block(&net.wire, eps, chain) {
        let given = key.address();
        let mut asks = vec![read::succession_book_ask(contract, head), read::seat_ask(contract, &case_id, seat_no, head), deployment::code_ask(&hexform::encode(&given), head)];
        if write::caller_of(call).0 == write::Who::SeatedJudge {
            if let Ok(s) = read::seat_of(&net.wire, eps, chain, contract, &case_id, seat_no) {
                asks.extend(crate::v4::current_asks(chain, head, &[s.value.judge]));
            }
        }
        asks.extend(net.send_asks(chain, head, &given, &to, &call.data(), true));
        net.ask_layer(eps, chain, &asks);
    }
    book_gate(net, eps, chain, contract)?;
    let before = read::seat_of(&net.wire, eps, chain, contract, &case_id, seat_no).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))?;
    let given = hexform::encode(&key.address());
    let judged = write::caller_of(call).0 == write::Who::SeatedJudge;
    let current = if judged { crate::v4::current_of(net, eps, chain, &before.value.judge)? } else { given.clone() };
    let held = match judged && current != given {
        false => None,
        true => Some(seat_key(&current).ok_or_else(|| {
            cmd::refused_by(crate::codes::Reason::NotTheCurrentKey, n::R_ALREADY_SUCCEEDED, vec![(n::K_CURRENT, cmd::s(&current)), (n::K_JUDGE, cmd::s(&lower(&before.value.judge))), (n::K_SENDER, cmd::s(&given))])
        })?),
    };
    net.key_gate(eps, chain, &held.as_ref().unwrap_or(key).address())?;
    Ok(Ready { to, before, current, held })
}

pub fn seat_waited(net: &Net, eps: &Endpoints, chain: u64, contract: &str, sender: &str, call: &write::Write) -> Result<(), Value> {
    let Some(to) = deployment::code_bytes(contract).and_then(|b| <[u8; 20]>::try_from(b).ok()) else { return Ok(()) };
    let data = call.data();
    net.see_venue_call(eps, chain, sender, &to, &data[..data.len().min(SEAT_HEAD)])
}

const SEAT_HEAD: usize = 4 + 32 + 32;

pub fn seat_trial(net: &Net, eps: &Endpoints, chain: u64, contract: &str, key: &Privkey, call: &write::Write, seat_key: &SeatKey) -> Result<(), Value> {
    let r = ready(net, eps, chain, contract, key, call, seat_key)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    net.planned_gas(eps, chain, &r.held.as_ref().unwrap_or(key).address(), &r.to, &call.data(), &mut weakest).map(|_| ())
}

fn seat_write_as(net: &Net, eps: &Endpoints, chain: u64, contract: &str, key: &Privkey, call: &write::Write, seat_key: &SeatKey) -> Result<(Value, Option<Value>, bool, [u8; 20]), Value> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let Ready { to, before, current, held } = ready(net, eps, chain, contract, key, call, seat_key)?;
    let key = held.as_ref().unwrap_or(key);
    let fees = net.plan_fees(eps, chain, &key.address(), &to, &call.data(), &mut weakest)?;
    let plan = crate::net::plan_of(chain, net.next_nonce(eps, chain, &key.address(), &mut weakest)?, &fees);
    let receipt: RefCell<Option<Value>> = RefCell::new(None);
    let unsent: RefCell<Option<Value>> = RefCell::new(None);
    let as_call = galeed_anchor::tx::Call::Venue { venue: to, data: call.data() };
    let send_raw = |raw: &str| -> Option<String> {
        match net.settle(eps, chain, key, &plan, fees, &as_call, raw) {
            Ok((hash, r)) => {
                *receipt.borrow_mut() = Some(r);
                Some(hash)
            }
            Err(face) => {
                let tx = face.get(n::K_TX_HASH).and_then(Value::as_str).map(str::to_string);
                if tx.is_none() {
                    *unsent.borrow_mut() = Some(face);
                }
                tx
            }
        }
    };
    let sent = write::send_on(&net.wire, eps, chain, contract, key, &plan, call, before, &current, &send_raw).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))?;
    if let Some(face) = unsent.into_inner() {
        return Err(face);
    }
    let receipt = receipt.into_inner();
    let judged = crate::net::landed(receipt.as_ref());
    let landed = judged.is_ok();
    let status = judged.clone().unwrap_or_else(|(_, s)| s);
    let face = cmd::with(cmd::with(sent.face(), n::K_STATUS, status), n::K_TX_HASH, sent.tx_hash.clone().map_or(Value::Null, Value::Str));
    Ok((face, sent.after.map(|a| a.face()), landed, key.address()))
}

pub type SeatKey<'a> = dyn Fn(&str) -> Option<Privkey> + 'a;

pub fn no_seat_key(_: &str) -> Option<Privkey> {
    None
}

pub fn standing_gate(dir: &std::path::Path, root: &str, current: &str) -> Result<(), Value> {
    let current = lower(current);
    let held = ledger::lineage_keys(dir, &lower(root)).iter().any(|k| *k == current);
    if held && !ledger::handed_off(dir, &current, &[[0u8; 32]]) {
        return Ok(());
    }
    Err(cmd::refused_by(crate::codes::Reason::KeyRetired, n::R_KEY_OFF_LINEAGE, vec![(n::K_CURRENT, cmd::s(&current)), (n::K_ROOT, cmd::s(&lower(root)))]))
}

#[allow(clippy::too_many_arguments)]
pub fn after_venue_entry(
    net: &Net,
    eps: &Endpoints,
    chain: u64,
    contract: &str,
    key: &Privkey,
    seat_key: &SeatKey,
    (queue, ledger_dir): (&std::path::Path, &std::path::Path),
    cov: &Covered,
    call: write::Write,
    entry_id: &str,
    entry: &[u8],
    minted: Value,
) -> Value {
    let (sent, outcome, signer) = match seat_write_as(net, eps, chain, contract, key, &call, seat_key) {
        Ok((face, _, landed, signer)) => {
            let outcome = outcome_of(&face, landed);
            (face, outcome, signer)
        }
        Err(refusal) => (refusal, Outcome::Refused, key.address()),
    };
    let landed = outcome == Outcome::Landed;
    let anchored = if landed { venue_anchored(net, eps, chain, contract, &signer) } else { Anchored::default() };
    let anchored_hash = anchored.hash.clone();
    let handed = ledger::handed_off(ledger_dir, &hexform::encode(&signer), &[[0u8; 32]]);
    let immediate = landed && !handed && immediate_anchor(cov, &anchored, entry_id, entry);
    let pending = enqueue_unless(immediate, queue, entry_id);
    let reason = match outcome {
        Outcome::Landed => None,
        Outcome::Unconfirmed => Some(crate::codes::Reason::Receipt),
        Outcome::Refused => Some(crate::codes::Reason::RefusedTx),
    };
    entered(cmd::obj(vec![
        (n::K_ANCHORED, Value::Bool(immediate)),
        (n::K_ANCHORED_HASH, anchored_hash),
        (n::K_COVERED, Value::Bool(cov.in_basis)),
        (n::K_ITEM, cmd::s(cov.item)),
        (n::K_MINTED, minted),
        (n::K_OK, Value::Bool(landed)),
        (n::K_PENDING, pending),
        (n::K_REASON, reason.map_or(Value::Null, |r| cmd::s(r.as_str()))),
        (n::K_SENT, sent),
        (n::B_TRACK, cmd::s(&cov.track)),
    ]))
}

pub fn entered(face: Value) -> Value {
    let pending = face.get(n::K_PENDING).filter(|p| p.get(n::K_OK) == Some(&Value::Bool(false))).cloned();
    match (face.get(n::K_OK) == Some(&Value::Bool(true)), pending) {
        (true, Some(p)) => {
            let reason = p.get(n::K_REASON).and_then(Value::as_str).and_then(crate::codes::reason_of).unwrap_or(crate::codes::Reason::Queue);
            cmd::with(cmd::refusing(face, reason, None), n::K_LANDED, Value::Bool(true))
        }
        _ => face,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Landed,
    Unconfirmed,
    Refused,
}

pub(super) fn outcome_of(face: &Value, landed: bool) -> Outcome {
    if landed {
        Outcome::Landed
    } else if face.get(n::K_TX_HASH).is_some_and(|h| h.as_str().is_some()) && matches!(face.get(n::K_STATUS), Some(Value::Null) | None) {
        Outcome::Unconfirmed
    } else {
        Outcome::Refused
    }
}

pub(super) struct Anchored {
    pub(super) hash: Value,
    pub(super) entry: Option<Vec<u8>>,
}

pub(super) fn venue_anchored(net: &Net, eps: &Endpoints, chain: u64, contract: &str, sender: &[u8; 20]) -> Anchored {
    let topic = n::address_topic(&hexform::encode(sender));
    match read::events(&net.wire, eps, chain, &read::LogQuery::of(contract, vabi::ANCHORED, Some(&topic), 0)) {
        Ok(logs) => match logs.value.ours.last() {
            Some(l) => match read::anchored_row(l) {
                Some((hash, entry)) => Anchored { hash: cmd::s(&hash), entry },
                None => Anchored::default(),
            },
            None => Anchored::default(),
        },
        Err(e) => Anchored { hash: e.face(), entry: None },
    }
}

pub(super) fn immediate_anchor(cov: &Covered, anchored: &Anchored, entry_id: &str, entry: &[u8]) -> bool {
    cov.in_basis && anchored.hash.as_str() == Some(entry_id) && anchored.entry.as_deref() == Some(entry)
}


pub(super) fn enqueue_unless(anchored: bool, queue: &std::path::Path, entry_id: &str) -> Value {
    if anchored {
        return Value::Bool(false);
    }
    let mut q = match read_queue(queue) {
        Ok(q) => q,
        Err(refusal) => return refusal,
    };
    if !q.iter().any(|x| x == entry_id) {
        q.push(entry_id.to_string());
    }
    match write_queue(queue, &q) {
        Ok(()) => Value::Bool(true),
        Err(e) => cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&e.to_string()))]),
    }
}


pub fn queue_path(ledger_dir: &std::path::Path) -> Result<std::path::PathBuf, Misuse> {
    let identity = match ledger_dir.parent() {
        Some(p) if p.as_os_str().is_empty() => std::path::Path::new(n::CURRENT_DIR),
        Some(p) => p,
        None => return Err(Misuse::flags(&[n::O_DATA, n::O_LEDGER], crate::out::Said::NoParent)),
    };
    Ok(n::pending_path(&identity.join(places::PAPERS)))
}

pub fn read_queue(p: &std::path::Path) -> Result<Vec<String>, Value> {
    let bytes = match galeed_store::local::read(p) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&e.to_string()))])),
    };
    let list = match json::read_open(&bytes) {
        Some(Value::Arr(a)) => a,
        _ => return Err(cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(n::Q_SHAPE))])),
    };
    list.iter()
        .map(|x| x.as_str().filter(|s| hexform::is_hex32(s)).map(str::to_string))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(n::Q_SHAPE))]))
}

pub(super) fn write_queue(p: &std::path::Path, q: &[String]) -> std::io::Result<()> {
    let bytes = json::canonical(&Value::Arr(q.iter().map(|x| cmd::s(x)).collect())).map_err(|t| std::io::Error::other(t.name()))?;
    cmd::write_path(p, &bytes)
}

pub fn dequeue(ledger_dir: &std::path::Path, held: &[String], anchored: Option<&Value>) -> Result<Vec<String>, Value> {
    let path = queue_path(ledger_dir).map_err(|m| cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&m.text()))]))?;
    let queue = read_queue(&path)?;
    let captured: Vec<String> = anchored.map(|a| arr_at(a, n::K_ANCHORS).iter().filter(|r| matches!(r.get(n::K_CAPTURED), Some(Value::Bool(true)))).filter_map(|r| str_at(r, n::K_HASH).map(str::to_string)).collect()).unwrap_or_default();
    let gone = |h: &String| held.iter().chain(&captured).any(|g| g.eq_ignore_ascii_case(h));
    if !queue.iter().any(gone) {
        return Ok(queue);
    }
    let left: Vec<String> = queue.into_iter().filter(|h| !gone(h)).collect();
    write_queue(&path, &left).map_err(|e| cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&e.to_string()))]))?;
    Ok(left)
}


pub fn queue_ready(dir: &std::path::Path) -> Result<Result<std::path::PathBuf, Value>, Misuse> {
    let p = queue_path(dir)?;
    if let Err(refusal) = read_queue(&p) {
        return Ok(Err(refusal));
    }
    if let Err(e) = cmd::claim(&p) {
        return Ok(Err(cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&e.to_string()))])));
    }
    Ok(Ok(p))
}

impl Default for Anchored {
    fn default() -> Self {
        Anchored { hash: Value::Null, entry: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queue_lets_out_what_the_chain_holds_or_an_anchor_captured() {
        let root = std::env::temp_dir().join(format!("gl-queue-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("identity").join(places::LEDGER);
        std::fs::create_dir_all(&dir).unwrap();
        let path = queue_path(&dir).unwrap();
        assert_eq!(dequeue(&dir, &["0x01".to_string()], None), Ok(Vec::new()), "no queue: nothing waits, nothing written");
        assert!(!path.exists());
        let (a, b, c) = (format!("0x{}", "aa".repeat(32)), format!("0x{}", "bb".repeat(32)), format!("0x{}", "cc".repeat(32)));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        write_queue(&path, &[a.clone(), b.clone(), c.clone()]).unwrap();
        assert_eq!(dequeue(&dir, &[b.to_ascii_uppercase().replace("0X", "0x")], None), Ok(vec![a.clone(), c.clone()]), "held on chain: out, in any letter case");
        let anchored = cmd::obj(vec![(n::K_ANCHORS, Value::Arr(vec![cmd::obj(vec![(n::K_CAPTURED, Value::Bool(true)), (n::K_HASH, cmd::s(&a))]), cmd::obj(vec![(n::K_CAPTURED, Value::Bool(false)), (n::K_HASH, cmd::s(&c))])]))]);
        assert_eq!(dequeue(&dir, &[], Some(&anchored)), Ok(vec![c.clone()]), "captured: out; sent and not captured: waits");
        assert_eq!(read_queue(&path), Ok(vec![c]));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod entered_tests {
    use super::*;
    use crate::codes::Exit;

    #[test]
    fn a_seat_step_that_landed_but_was_not_queued_for_anchoring_is_refused_by_the_queue_and_keeps_the_send() {
        let sent = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_TX_HASH, cmd::s("0xab"))]);
        let v = entered(cmd::obj(vec![(n::K_ANCHORED, Value::Bool(false)), (n::K_OK, Value::Bool(true)), (n::K_PENDING, cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s("disk full"))])), (n::K_REASON, Value::Null), (n::K_SENT, sent.clone())]));
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_PENDING_QUEUE"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Denied, "{v:?}");
        assert_eq!((v.get(n::K_LANDED), v.get(n::K_SENT)), (Some(&Value::Bool(true)), Some(&sent)), "{v:?}");
        let queued = entered(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_PENDING, Value::Bool(true))]));
        assert_eq!(queued.get(n::K_OK), Some(&Value::Bool(true)), "{queued:?}");
    }
}
