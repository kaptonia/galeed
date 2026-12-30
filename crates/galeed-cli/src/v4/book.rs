use super::*;
use galeed_payout::reads;

pub fn book_code_hash() -> Option<[u8; 32]> {
    let text = galeed::literals::datum_text(galeed::literals::DATA_BOOK_CODE_HASH)?;
    hexform::decode(&text).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
}

fn ask<T>(net: &Net, eps: &Endpoints, chain: u64, q: &read::LogQuery, row: fn(&Value) -> Option<T>) -> Result<(Vec<T>, &'static str), Value> {
    match read::events(&net.wire, eps, chain, q) {
        Ok(got) if !super::fetch::round_stops(&got.value) => match got.value.ours.iter().map(row).collect::<Option<Vec<_>>>() {
            Some(rows) => Ok((rows, got.sourcing)),
            None => Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))])),
        },
        Ok(_) => Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))])),
        Err(e) => Err(cmd::read_refused(crate::codes::Reason::Read, &e, vec![])),
    }
}

pub fn book_logs(net: &Net, eps: &Endpoints, chain: u64, book: &str, keys: &[String], from: u64) -> Result<(ro::Logs, &'static str), Value> {
    book_logs_group(net, eps, chain, book, keys, from)
}

fn book_logs_group(net: &Net, eps: &Endpoints, chain: u64, book: &str, keys: &[String], from: u64) -> Result<(ro::Logs, &'static str), Value> {
    let mut logs = ro::Logs::default();
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let topics: Vec<String> = keys.iter().map(|k| n::address_topic(k)).collect();
    if topics.is_empty() {
        return Ok((logs, weakest));
    }
    let declared = read::LogQuery { contract: book, signature: rabi::BOOK_DECLARED, firsts: &topics, from_block: from, ..read::LogQuery::default() };
    let as_holder = read::LogQuery { contract: book, signature: rabi::BOOK_ACCEDED, firsts: &topics, from_block: from, ..read::LogQuery::default() };
    let as_to = read::LogQuery { contract: book, signature: rabi::BOOK_ACCEDED, second: &topics, subject: read::Position::Second, from_block: from, ..read::LogQuery::default() };
    read::events_ahead(&net.wire, eps, chain, &[&declared, &as_holder, &as_to]);
    let (d, s1) = ask(net, eps, chain, &declared, reads::declared)?;
    let (a1, s2) = ask(net, eps, chain, &as_holder, reads::acceded)?;
    let (a2, s3) = ask(net, eps, chain, &as_to, reads::acceded)?;
    for s in [s1, s2, s3] {
        weakest = read::weaker(weakest, s);
    }
    logs.declarations = d;
    for a in a1.into_iter().chain(a2) {
        if !logs.accessions.iter().any(|x| (x.block_number, x.log_index) == (a.block_number, a.log_index)) {
            logs.accessions.push(a);
        }
    }
    Ok((logs, weakest))
}

pub fn book_records(net: &Net, eps: &Endpoints, chain: u64, book: &str, addrs: &[String], from: u64) -> Result<(ro::Logs, &'static str), Value> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let logs = reads::book_closure(addrs, |next| {
        let (more, s) = book_logs(net, eps, chain, book, next, from)?;
        weakest = read::weaker(weakest, s);
        Ok::<_, Value>(more)
    })?;
    if let Some((bn, li)) = ro::Book::of(&logs).idle().first() {
        return Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_UNTRUSTED)), (n::K_BOOK_POSITION, cmd::s(&format!("{bn}:{li}")))]));
    }
    Ok((logs, weakest))
}

pub fn book_present(net: &Net, eps: &Endpoints, chain: u64, book: &str) -> Result<bool, Value> {
    let Some(want) = book_code_hash() else {
        return Err(cmd::refused(crate::codes::Reason::CodeHash, vec![(n::K_ERROR, cmd::s(n::BOOK_CODE_HASH_UNDECLARED))]));
    };
    let Some(bytes) = hexform::decode(&lower(book)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) else {
        return Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))]));
    };
    let reading = galeed_chain::consensus::at_head(&net.wire, eps, chain, codehash::CODE_METHOD, vec![Value::Str(hexform::encode(&bytes))]);
    let check = match reading.agreed_value().or_else(|| reading.single_source_value()).and_then(Value::as_str).and_then(codehash::hex_bytes) {
        None => codehash::CodeCheck::Unavailable { reading: reading.kind().to_string(), who: reading.who_said() },
        Some(code) if code.is_empty() && reading.agreed_value().is_some() => return Ok(false),
        Some(code) if code.is_empty() => codehash::CodeCheck::Unavailable { reading: reading.kind().to_string(), who: reading.who_said() },
        Some(code) => match galeed::cryptox::keccak256(&code) {
            got if is_book_code(&got, &want) => return Ok(true),
            got => codehash::CodeCheck::Differs { want, got },
        },
    };
    let check = cmd::code_read(check, None, Vec::new())?;
    Err(cmd::refused(crate::codes::Reason::CodeHash, vec![(n::K_CODE_HASH, check.face())]))
}

fn is_book_code(got: &[u8; 32], want: &[u8; 32]) -> bool {
    got == want
}


pub use galeed_payout::reads::join as merge;

pub fn identity_logs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, from: u64, addrs: &[String]) -> Result<(ro::Logs, &'static str), Value> {
    identity_logs_with(net, eps, chain, registry, from, addrs, None, true)
}

pub fn identity_docs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, from: u64, addrs: &[String]) -> Result<(ro::Logs, &'static str), Value> {
    identity_logs_with(net, eps, chain, registry, from, addrs, None, false)
}

pub fn kept_book_path(data: &std::path::Path, seat: &str, chain: u64) -> Option<std::path::PathBuf> {
    galeed_store::places::record_path(data, seat).map(|p| p.with_file_name(format!("book-{chain}{}", galeed::json::FILE_EXT)))
}

#[allow(clippy::too_many_arguments)]
fn identity_logs_with(net: &Net, eps: &Endpoints, chain: u64, registry: &str, from: u64, addrs: &[String], kept: Option<&std::path::Path>, statuses: bool) -> Result<(ro::Logs, &'static str), Value> {
    let ours = if kept.is_none() { net.kept_book(chain) } else { None };
    let kept = kept.or(ours.as_deref());
    let mut logs = ro::Logs::default();
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let mut asked: Vec<String> = Vec::new();
    for a in addrs.iter().map(|a| lower(a)) {
        if !asked.contains(&a) {
            asked.push(a);
        }
    }
    if asked.is_empty() {
        return Ok((logs, weakest));
    }
    if let Some((book, book_from)) = crate::chain::book_at(chain) {
        if book_present(net, eps, chain, &book)? {
            let (b, s) = match kept {
                Some(k) => book_records_kept(net, eps, chain, &book, &asked, book_from, k)?,
                None => book_records(net, eps, chain, &book, &asked, book_from)?,
            };
            weakest = read::weaker(weakest, s);
            merge(&mut logs, b);
        }
    }
    let replay = ro::Book::of(&logs);
    let mut keys: Vec<String> = Vec::new();
    for a in &asked {
        for k in replay.record_keys(a) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    let (reg, s) = if statuses { registry_logs(net, eps, chain, registry, &keys, from)? } else { registry_docs(net, eps, chain, registry, &keys, from)? };
    weakest = read::weaker(weakest, s);
    merge(&mut logs, reg);
    Ok((logs, weakest))
}

pub const KEPT_MARGIN: u64 = 64;

const KEPT_SETTLED: &str = "settled";

struct Kept {
    keys: Vec<String>,
    logs: ro::Logs,
    settled: u64,
}

fn kept_read(path: &std::path::Path, chain: u64, book: &str) -> Option<Kept> {
    let v = json::read_open(&galeed_store::local::read(path).ok()?)?;
    if v.get(n::RD_CHAIN_ID).and_then(Value::as_int) != Some(chain) || v.get(n::K_BOOK).and_then(Value::as_str) != Some(lower(book).as_str()) {
        return None;
    }
    let keys = match v.get(n::K_KEYS) {
        Some(Value::Arr(a)) => a.iter().map(|k| k.as_str().map(lower)).collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    Some(Kept { keys, logs: ro::harness::logs_of(v.get(n::K_LOGS)?)?, settled: v.get(KEPT_SETTLED).and_then(Value::as_int)? })
}

fn kept_write(path: &std::path::Path, chain: u64, book: &str, k: &Kept) -> Result<(), String> {
    let v = cmd::obj(vec![
        (n::K_BOOK, cmd::s(&lower(book))),
        (n::RD_CHAIN_ID, Value::Int(chain)),
        (n::K_KEYS, Value::Arr(k.keys.iter().map(|x| cmd::s(x)).collect())),
        (n::K_LOGS, crate::logs::value(&k.logs)),
        (KEPT_SETTLED, Value::Int(k.settled)),
    ]);
    let bytes = json::canonical(&v).map_err(|t| t.name().to_string())?;
    galeed_store::local::write(path, &bytes).map_err(|e| e.to_string())
}

pub fn book_records_kept(net: &Net, eps: &Endpoints, chain: u64, book: &str, addrs: &[String], from: u64, kept: &std::path::Path) -> Result<(ro::Logs, &'static str), Value> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let head = crate::exit::chain_head(net.read_value(eps, chain, n::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest))?;
    let had = kept_read(kept, chain, book).filter(|k| k.settled >= from && k.settled <= head);
    let (old_keys, kept_logs, settled) = match had {
        Some(k) => (k.keys, k.logs, k.settled),
        None => (Vec::new(), ro::Logs::default(), from.saturating_sub(1)),
    };
    let mut logs = ro::Logs::default();
    let mut asked: Vec<String> = Vec::new();
    let mut next: Vec<String> = addrs.iter().map(|a| lower(a)).collect();
    loop {
        next.retain(|a| !asked.contains(a));
        let mut once: Vec<String> = Vec::new();
        for a in next.drain(..) {
            if !once.contains(&a) {
                once.push(a);
            }
        }
        next = once;
        if next.is_empty() {
            break;
        }
        let (covered, fresh): (Vec<String>, Vec<String>) = next.iter().cloned().partition(|k| old_keys.contains(k));
        let mut more = ro::Logs::default();
        if !covered.is_empty() && settled < head {
            let (m, s) = book_logs(net, eps, chain, book, &covered, settled + 1)?;
            weakest = read::weaker(weakest, s);
            merge(&mut more, m);
        }
        if !fresh.is_empty() {
            let (m, s) = book_logs(net, eps, chain, book, &fresh, from)?;
            weakest = read::weaker(weakest, s);
            merge(&mut more, m);
        }
        let mut was = ro::Logs::default();
        was.declarations = kept_logs.declarations.iter().filter(|d| covered.contains(&d.emitter)).cloned().collect();
        was.accessions = kept_logs.accessions.iter().filter(|a| covered.contains(&a.holder) || covered.contains(&a.emitter)).cloned().collect();
        merge(&mut more, was);
        asked.append(&mut next);
        for d in &more.declarations {
            next.push(d.to.clone());
        }
        for a in &more.accessions {
            next.push(a.holder.clone());
            next.push(a.emitter.clone());
        }
        merge(&mut logs, more);
    }
    if let Some((bn, li)) = ro::Book::of(&logs).idle().first() {
        return Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_UNTRUSTED)), (n::K_BOOK_POSITION, cmd::s(&format!("{bn}:{li}")))]));
    }
    let _ = old_keys;
    let mut keys: Vec<String> = asked;
    keys.sort();
    keys.dedup();
    let settle = head.saturating_sub(KEPT_MARGIN).max(settled);
    let mut all = kept_logs;
    merge(&mut all, logs.clone());
    let mut keep = ro::Logs::default();
    keep.declarations = all.declarations.into_iter().filter(|d| d.block_number <= settle).collect();
    keep.accessions = all.accessions.into_iter().filter(|a| a.block_number <= settle).collect();
    let _ = kept_write(kept, chain, book, &Kept { keys, logs: keep, settled: settle });
    Ok((logs, weakest))
}

pub fn identity_logs_kept(net: &Net, eps: &Endpoints, chain: u64, registry: &str, from: u64, addrs: &[String], kept: &std::path::Path) -> Result<(ro::Logs, &'static str), Value> {
    identity_logs_with(net, eps, chain, registry, from, addrs, Some(kept), true)
}

pub fn still_current(net: &Net, eps: &Endpoints, chain: u64, me: &str) -> Result<(), Value> {
    let current = current_of(net, eps, chain, me)?;
    if current == lower(me) {
        Ok(())
    } else {
        Err(cmd::refused(crate::codes::Reason::AlreadySucceeded, vec![(n::K_CURRENT, cmd::s(&current)), (n::RD_FROM, cmd::s(&lower(me)))]))
    }
}

pub fn current_of(net: &Net, eps: &Endpoints, chain: u64, a: &str) -> Result<String, Value> {
    let Some((book, _)) = crate::chain::book_at(chain) else { return Ok(lower(a)) };
    if !book_present(net, eps, chain, &book)? {
        return Ok(lower(a));
    }
    current_view(net, eps, chain, &book, a)
}

pub fn pending_of(net: &Net, eps: &Endpoints, chain: u64, a: &str) -> Result<Option<String>, Value> {
    let Some((book, _)) = crate::chain::book_at(chain) else { return Ok(None) };
    if !book_present(net, eps, chain, &book)? {
        return Ok(None);
    }
    let pending = address_word(view(net, eps, chain, &book, rabi::BOOK_PENDING, a)?)?;
    Ok((pending != hexform::encode(&[0u8; 20])).then_some(pending))
}

pub fn keys_before(net: &Net, eps: &Endpoints, chain: u64, me: &str, moved: bool) -> Result<Vec<String>, Value> {
    let me = lower(me);
    let Some((book, from)) = crate::chain::book_at(chain) else { return Ok(Vec::new()) };
    if !book_present(net, eps, chain, &book)? {
        return Ok(Vec::new());
    }
    if !moved && address_word(view(net, eps, chain, &book, rabi::BOOK_ROOT, &me)?)? == me {
        return Ok(Vec::new());
    }
    let one = std::slice::from_ref(&me);
    let (logs, _) = match net.kept_book(chain) {
        Some(kept) => book_records_kept(net, eps, chain, &book, one, from, &kept)?,
        None => book_records(net, eps, chain, &book, one, from)?,
    };
    Ok(record_keys_upto(&logs, &me).into_iter().skip(1).collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Outside,
    Awaited { holder: String },
    Current { keys: Vec<String> },
}

pub fn stands_in(net: &Net, eps: &Endpoints, chain: u64, me: &str) -> Result<Standing, Value> {
    let me = lower(me);
    let Some((book, from)) = crate::chain::book_at(chain) else { return Ok(Standing::Outside) };
    if !book_present(net, eps, chain, &book)? {
        return Ok(Standing::Outside);
    }
    let v = book_views(net, eps, chain, &book, &me)?;
    if v.current == me && v.root != me {
        let keys = record_keys_in(&book_records(net, eps, chain, &book, std::slice::from_ref(&me), from)?.0, &me);
        return match keys.as_slice() {
            [_, .., last] if *last == me => Ok(Standing::Current { keys }),
            _ => Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))])),
        };
    }
    Ok(declared_to(net, eps, chain, (&book, from), &me)?.map_or(Standing::Outside, |holder| Standing::Awaited { holder }))
}

fn declared_to(net: &Net, eps: &Endpoints, chain: u64, (book, from): (&str, u64), me: &str) -> Result<Option<String>, Value> {
    let topics = vec![n::address_topic(me)];
    let q = read::LogQuery { contract: book, signature: rabi::BOOK_DECLARED, second: &topics, subject: read::Position::Second, from_block: from, ..read::LogQuery::default() };
    let (mut named, _) = ask(net, eps, chain, &q, reads::declared)?;
    named.sort_by_key(|d| std::cmp::Reverse((d.block_number, d.log_index)));
    let mut asked: Vec<String> = Vec::new();
    for d in named.into_iter().filter(|d| d.to == me) {
        if asked.contains(&d.emitter) {
            continue;
        }
        let v = book_views(net, eps, chain, book, &d.emitter)?;
        if v.current == d.emitter && v.pending.as_deref() == Some(me) {
            return Ok(Some(d.emitter));
        }
        asked.push(d.emitter);
    }
    Ok(None)
}

pub fn chain_record_keys(net: &Net, eps: &Endpoints, chain: u64, a: &str) -> Result<Vec<String>, Value> {
    Ok(record_keys_in(&chain_record_logs(net, eps, chain, a)?, a))
}

pub fn chain_record_logs(net: &Net, eps: &Endpoints, chain: u64, a: &str) -> Result<ro::Logs, Value> {
    let a = lower(a);
    let Some((book, from)) = crate::chain::book_at(chain) else { return Ok(ro::Logs::default()) };
    if !book_present(net, eps, chain, &book)? {
        return Ok(ro::Logs::default());
    }
    Ok(book_records(net, eps, chain, &book, std::slice::from_ref(&a), from)?.0)
}

pub fn record_keys_in(logs: &ro::Logs, a: &str) -> Vec<String> {
    let a = lower(a);
    let keys = ro::record_keys(logs, &a);
    if keys.is_empty() { vec![a] } else { keys }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Views {
    pub current: String,
    pub root: String,
    pub pending: Option<String>,
    pub entered: bool,
}

fn view(net: &Net, eps: &Endpoints, chain: u64, book: &str, signature: &str, a: &str) -> Result<[u8; 32], Value> {
    view_at(net, eps, chain, book, signature, a, None)
}

fn view_at(net: &Net, eps: &Endpoints, chain: u64, book: &str, signature: &str, a: &str, at: Option<u64>) -> Result<[u8; 32], Value> {
    let unread = || cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))]);
    let addr: [u8; 20] = hexform::decode(&lower(a)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).ok_or_else(unread)?;
    let call = view_call(book, signature, &addr);
    let reading = match at {
        Some(block) => galeed_chain::consensus::load_bearing(&net.wire, eps, chain, read::CALL_METHOD, &Value::Arr(vec![call, galeed_chain::consensus::block_tag(block)])),
        None => galeed_chain::consensus::at_head(&net.wire, eps, chain, read::CALL_METHOD, vec![call]),
    };
    let v = reading.agreed_value().or_else(|| reading.single_source_value()).cloned();
    v.and_then(|v| v.as_str().and_then(deployment::code_bytes)).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).ok_or_else(|| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, reading.face())]))
}

fn view_call(book: &str, signature: &str, addr: &[u8; 20]) -> Value {
    Value::Obj(vec![("data".to_string(), Value::Str(hexform::encode(&rabi::call_address(signature, addr)))), ("to".to_string(), Value::Str(lower(book)))])
}

pub fn currents_ahead(net: &Net, eps: &Endpoints, chain: u64, addresses: &[String]) {
    let Ok((head, _)) = galeed_chain::consensus::head_block(&net.wire, eps, chain) else { return };
    galeed_chain::proved::ask_ahead(&net.wire, eps.of(chain), &current_asks(chain, head, addresses));
}

pub fn current_asks(chain: u64, head: u64, addresses: &[String]) -> Vec<galeed_chain::proved::Ask> {
    let Some((book, _)) = crate::chain::book_at(chain) else { return Vec::new() };
    let tag = galeed_chain::consensus::block_tag(head);
    let mut asks: Vec<galeed_chain::proved::Ask> = Vec::new();
    if let Some(b) = hexform::decode(&lower(&book)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) {
        asks.push((codehash::CODE_METHOD.to_string(), Value::Arr(vec![Value::Str(hexform::encode(&b)), tag.clone()])));
    }
    for a in addresses {
        if let Some(addr) = hexform::decode(&lower(a)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) {
            asks.push((read::CALL_METHOD.to_string(), Value::Arr(vec![view_call(&book, rabi::BOOK_CURRENT, &addr), tag.clone()])));
        }
    }
    asks
}

fn address_word(w: [u8; 32]) -> Result<String, Value> {
    (w[..12].iter().all(|b| *b == 0)).then(|| hexform::encode(&w[12..])).ok_or_else(|| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))]))
}

pub fn current_view(net: &Net, eps: &Endpoints, chain: u64, book: &str, a: &str) -> Result<String, Value> {
    address_word(view(net, eps, chain, book, rabi::BOOK_CURRENT, a)?)
}

pub fn current_at(net: &Net, eps: &Endpoints, chain: u64, book: &str, a: &str, block: u64) -> Result<String, Value> {
    address_word(view_at(net, eps, chain, book, rabi::BOOK_CURRENT, a, Some(block))?)
}

pub fn book_views(net: &Net, eps: &Endpoints, chain: u64, book: &str, a: &str) -> Result<Views, Value> {
    if let (Some(addr), Ok((head, _))) = (hexform::decode(&lower(a)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()), galeed_chain::consensus::head_block(&net.wire, eps, chain)) {
        let asks: Vec<galeed_chain::proved::Ask> = [rabi::BOOK_CURRENT, rabi::BOOK_ROOT, rabi::BOOK_PENDING, rabi::BOOK_ENTERED]
            .iter()
            .map(|sig| (read::CALL_METHOD.to_string(), Value::Arr(vec![view_call(book, sig, &addr), galeed_chain::consensus::block_tag(head)])))
            .collect();
        galeed_chain::proved::ask_ahead(&net.wire, eps.of(chain), &asks);
    }
    let current = current_view(net, eps, chain, book, a)?;
    let root = address_word(view(net, eps, chain, book, rabi::BOOK_ROOT, a)?)?;
    let pending = address_word(view(net, eps, chain, book, rabi::BOOK_PENDING, a)?)?;
    let entered = view(net, eps, chain, book, rabi::BOOK_ENTERED, a)?;
    if entered[..31].iter().any(|b| *b != 0) || entered[31] > 1 {
        return Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::BOOK_LOG_UNREADABLE))]));
    }
    let zero = hexform::encode(&[0u8; 20]);
    Ok(Views { current, root, pending: (pending != zero).then_some(pending), entered: entered[31] == 1 })
}

pub fn book_for_send(net: &Net, eps: &Endpoints, chain: u64) -> Result<[u8; 20], Value> {
    let Some((book, _)) = crate::chain::book_at(chain) else {
        return Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_BOOK_ABSENT, vec![]));
    };
    if !book_present(net, eps, chain, &book)? {
        return Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_BOOK_ABSENT, vec![(n::K_BOOK, cmd::s(&book))]));
    }
    hexform::decode(&book).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).ok_or_else(|| cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_BOOK_ABSENT, vec![]))
}

pub fn declare_ready(net: &Net, eps: &Endpoints, chain: u64, from: &str, to: &str) -> Result<Option<String>, Value> {
    let book = book_for_send(net, eps, chain)?;
    let book = hexform::encode(&book);
    let (from, to) = (lower(from), lower(to));
    let refuse = |rule: &'static str| Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, rule, vec![(n::RD_FROM, cmd::s(&from)), (n::RD_TO, cmd::s(&to))]));
    if to == hexform::encode(&[0u8; 20]) {
        return refuse(n::R_TO_ZERO);
    }
    if succession::to_itself(&from, &to) {
        return refuse(n::R_SUCCEED_CYCLE);
    }
    declare_views(net, eps, chain, &book, &from, &to)
}

fn declare_views(net: &Net, eps: &Endpoints, chain: u64, book: &str, from: &str, to: &str) -> Result<Option<String>, Value> {
    let me = book_views(net, eps, chain, book, from)?;
    if me.current != from {
        return Err(cmd::refused(crate::codes::Reason::AlreadySucceeded, vec![(n::K_CURRENT, cmd::s(&me.current)), (n::RD_FROM, cmd::s(from))]));
    }
    if book_views(net, eps, chain, book, to)?.entered {
        return Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_TO_ENTERED, vec![(n::RD_FROM, cmd::s(from)), (n::RD_TO, cmd::s(to))]));
    }
    Ok(me.pending)
}


pub(crate) fn request_payable(net: &Net, eps: &Endpoints, chain: u64, taker: &Taker, to: &str) -> Result<(), Value> {
    let Taker::Request(r) = taker else { return Ok(()) };
    let form = || cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_REQUEST_FORM, vec![(n::RD_TO, cmd::s(to))]);
    let tx = succession::request_unsigned(&r.raw).ok_or_else(form)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let data = net.data_fee(eps, chain, &tx, &mut weakest).map_err(|refusal| cmd::with(refusal, n::RD_TO, cmd::s(to)))?;
    let need = succession::request_cost(&tx, data).ok_or_else(form)?;
    net.funds(eps, chain, to, need).map_err(|refusal| cmd::with(refusal, n::RD_TO, cmd::s(to)))
}


pub(crate) fn request_in_line(net: &Net, eps: &Endpoints, chain: u64, taker: &Taker, to: &str) -> Result<(), Value> {
    let Taker::Request(r) = taker else { return Ok(()) };
    let (sender, tx) = hexform::decode(to).and_then(|b| b.try_into().ok()).zip(succession::request_unsigned(&r.raw)).ok_or_else(|| cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_REQUEST_FORM, vec![(n::RD_TO, cmd::s(to))]))?;
    net.no_gap(eps, chain, &sender, tx.nonce).map_err(|refusal| cmd::with(refusal, n::RD_TO, cmd::s(to)))
}

pub fn accede_ready(net: &Net, eps: &Endpoints, chain: u64, holder: &str, me: &str) -> Result<(), Value> {
    let book = book_for_send(net, eps, chain)?;
    let book = hexform::encode(&book);
    let (holder, me) = (lower(holder), lower(me));
    let refuse = |rule: &'static str| Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, rule, vec![(n::K_HOLDER, cmd::s(&holder)), (n::RD_TO, cmd::s(&me))]));
    let h = book_views(net, eps, chain, &book, &holder)?;
    if h.current != holder {
        return Err(cmd::refused(crate::codes::Reason::AlreadySucceeded, vec![(n::K_CURRENT, cmd::s(&h.current)), (n::K_HOLDER, cmd::s(&holder))]));
    }
    if h.pending.as_deref() != Some(me.as_str()) {
        return refuse(n::R_NOT_PENDING);
    }
    if book_views(net, eps, chain, &book, &me)?.entered {
        return refuse(n::R_TO_ENTERED);
    }
    Ok(())
}

pub fn landed(net: &Net, eps: &Endpoints, chain: u64, holder: &str, to: &str) -> Result<bool, Value> {
    let book = hexform::encode(&book_for_send(net, eps, chain)?);
    Ok(current_view(net, eps, chain, &book, holder)? == lower(to))
}

pub enum Taker<'a> {
    Key(&'a Privkey),
    Request(&'a succession::Request),
    Elsewhere(&'a str),
}

impl Taker<'_> {
    pub fn to(&self) -> String {
        match self {
            Taker::Key(k) => hexform::encode(&k.address()),
            Taker::Request(r) => r.to.clone(),
            Taker::Elsewhere(a) => lower(a),
        }
    }
}

pub fn move_record(net: &Net, eps: &Endpoints, chain: u64, holder: &str, from: Option<&Privkey>, taker: &Taker) -> Value {
    let (holder, to) = (lower(holder), taker.to());
    let face = |replaces: Option<String>, declare: Value, accede: Value, read: Result<bool, Value>| {
        let landed = read == Ok(true);
        let ok = landed || (!matches!(declare.get(n::K_OK), Some(Value::Bool(false))) && !matches!(accede.get(n::K_OK), Some(Value::Bool(false))));
        let body = cmd::obj(vec![
            (n::K_ACCEDE, accede.clone()),
            (n::K_DECLARE, declare.clone()),
            (n::K_HOLDER, cmd::s(&holder)),
            (n::K_LANDED, read.map_or_else(|unread| unread, Value::Bool)),
            (n::K_OK, Value::Bool(ok)),
            (n::K_REPLACES, replaces.map_or(Value::Null, |r| cmd::s(&r))),
            (n::RD_TO, cmd::s(&to)),
        ]);
        if ok {
            body
        } else {
            let why = galeed::answer::name_of(&accede).or_else(|| galeed::answer::name_of(&declare)).unwrap_or_else(|| n::R_SUCCESSION_REFUSED.to_string());
            cmd::refused_as(body, &why)
        }
    };
    if let Taker::Request(r) = taker {
        if lower(&r.holder) != holder {
            return cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_REQUEST_FORM, vec![(n::K_HOLDER, cmd::s(&holder)), (n::RD_TO, cmd::s(&lower(&r.to)))]);
        }
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let book = match book_for_send(net, eps, chain) {
        Ok(b) => b,
        Err(refusal) => return refusal,
    };
    let already = match landed(net, eps, chain, &holder, &to) {
        Ok(l) => l,
        Err(refusal) => return refusal,
    };
    if already {
        return face(None, Value::Null, Value::Null, Ok(true));
    }
    let pending = match declare_ready(net, eps, chain, &holder, &to) {
        Ok(p) => p,
        Err(refusal) => return refusal,
    };
    let to_bytes: [u8; 20] = match hexform::decode(&to).and_then(|b| b.try_into().ok()) {
        Some(b) => b,
        None => return cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_TO_ZERO, vec![(n::RD_TO, cmd::s(&to))]),
    };
    if let Err(refusal) = request_payable(net, eps, chain, taker, &to).and_then(|()| request_in_line(net, eps, chain, taker, &to)) {
        return refusal;
    }
    let (replaces, declare) = if pending.as_deref() == Some(to.as_str()) {
        (None, Value::Null)
    } else {
        let Some(key) = from else {
            return cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_NOT_PENDING, vec![(n::K_HOLDER, cmd::s(&holder)), (n::RD_TO, cmd::s(&to))]);
        };
        if hexform::encode(&key.address()) != holder {
            return cmd::refused(crate::codes::Reason::AlreadySucceeded, vec![(n::K_CURRENT, cmd::s(&holder)), (n::RD_FROM, cmd::s(&hexform::encode(&key.address())))]);
        }
        let sent = match net.send_call(eps, chain, key, &tx::Call::Declare { book, to: to_bytes }, &mut weakest) {
            Ok((signed, receipt)) => crate::net::receipt_face(&signed, &receipt),
            Err(refusal) => refusal,
        };
        if sent.get(n::K_OK) != Some(&Value::Bool(true)) {
            return face(pending, sent, Value::Null, Ok(false));
        }
        (pending, sent)
    };
    let holder_bytes: [u8; 20] = hexform::decode(&holder).and_then(|b| b.try_into().ok()).unwrap_or_default();
    let accede = match taker {
        Taker::Elsewhere(_) => return face(replaces, declare, Value::Null, Ok(false)),
        Taker::Key(k) => match accede_ready(net, eps, chain, &holder, &to) {
            Err(refusal) => refusal,
            Ok(()) => match net.send_call(eps, chain, k, &tx::Call::Accede { book, holder: holder_bytes }, &mut weakest) {
                Ok((signed, receipt)) => crate::net::receipt_face(&signed, &receipt),
                Err(refusal) => refusal,
            },
        },
        Taker::Request(r) => {
            let (nonce, fees) = succession::request_unsigned(&r.raw).map(|x| x.nonce).zip(galeed_chain::send::Fees::of_raw(&r.raw)).unwrap_or((0, galeed_chain::send::fallback()));
            let call = tx::Call::Accede { book, holder: holder_bytes };
            match net.hand_kept(eps, chain, &to_bytes, &call, fees, nonce, &hexform::encode(&r.raw)) {
                Ok(receipt) => crate::net::receipt_face(&tx::Signed { raw: r.raw.clone(), tx_hash: galeed::cryptox::keccak256(&r.raw), sender: to_bytes, kind: tx::KIND_ACCEDE }, &receipt),
                Err(refusal) => refusal,
            }
        }
    };
    face(replaces, declare, accede, landed(net, eps, chain, &holder, &to))
}

type Accession<'a> = (&'a [u8; 20], &'a [u8; 20], &'a [u8; 20]);

fn accede_estimate(net: &Net, eps: &Endpoints, chain: u64, (book, holder, me): Accession<'_>, weakest: &mut &'static str) -> Result<u64, Value> {
    let (target, data) = tx::Call::Accede { book: *book, holder: *holder }.to_and_data(me);
    let (book_hex, slot) = (hexform::encode(book), succession::pending_slot(holder));
    let over = cmd::obj(vec![(book_hex.as_str(), cmd::obj(vec![(n::K_STATE_DIFF, cmd::obj(vec![(slot.as_str(), cmd::s(&format!("0x{:0>64}", hexform::encode(me).trim_start_matches("0x"))))]))]))]);
    net.estimate_over(eps, chain, galeed_chain::settle::estimate_call(me, &target, &data), Some(&over), weakest)
}

pub fn accede_cost(net: &Net, eps: &Endpoints, chain: u64, of: Accession<'_>) -> Result<u128, Value> {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let estimate = accede_estimate(net, eps, chain, of, &mut weakest)?;
    crate::net::gas_limit(estimate)?;
    let (target, data) = tx::Call::Accede { book: *of.0, holder: *of.1 }.to_and_data(of.2);
    let fees = galeed_chain::send::with_estimate(galeed_chain::settle::fee_reading(&net.wire, eps, chain).fees, estimate);
    let posted = net.data_fee(eps, chain, &fees.draft(chain, target, 0, &data), &mut weakest)?;
    Ok(fees.with_data(posted).cap_wei())
}

pub fn request_signed(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, holder: &str) -> Result<Vec<u8>, Value> {
    let book = book_for_send(net, eps, chain)?;
    let holder_bytes: [u8; 20] = hexform::decode(&lower(holder)).and_then(|b| b.try_into().ok()).ok_or_else(|| cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_REQUEST_FORM, vec![(n::K_HOLDER, cmd::s(holder))]))?;
    let me = hexform::encode(&key.address());
    if succession::to_itself(&me, holder) {
        return Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_SUCCEED_CYCLE, vec![(n::K_HOLDER, cmd::s(holder))]));
    }
    if book_views(net, eps, chain, &hexform::encode(&book), &me)?.entered {
        return Err(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_TO_ENTERED, vec![(n::RD_TO, cmd::s(&me))]));
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let call = tx::Call::Accede { book, holder: holder_bytes };
    let gas = {
        let estimate = accede_estimate(net, eps, chain, (&book, &holder_bytes, &key.address()), &mut weakest)
            .map_err(|f| cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_REQUEST_UNESTIMATED, vec![(n::K_DETAIL, f)]))?;
        crate::net::gas_limit(estimate)?
    };
    let plan = net.plan_later(eps, chain, &key.address(), gas, &mut weakest)?;
    let signed = tx::sign_and_encode(key, &plan, &call).ok_or_else(|| cmd::refused(crate::codes::Reason::Entry, vec![]))?;
    succession::request(&signed.raw, holder, &me, chain).map_err(|t| cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(topics: &[String], block: u64, index: u64) -> Value {
        cmd::obj(vec![
            ("blockNumber", cmd::s(&format!("0x{block:x}"))),
            ("data", cmd::s("0x")),
            ("logIndex", cmd::s(&format!("0x{index:x}"))),
            ("topics", Value::Arr(topics.iter().map(|t| cmd::s(t)).collect())),
        ])
    }

    #[test]
    fn the_two_events_read_into_the_records_of_the_law() {
        let t0d = hexform::encode(&rabi::topic0(rabi::BOOK_DECLARED));
        let t0a = hexform::encode(&rabi::topic0(rabi::BOOK_ACCEDED));
        let (a, b) = ("0x".to_string() + &"11".repeat(20), "0x".to_string() + &"22".repeat(20));
        let topic = |x: &str| n::address_topic(x);
        let d = reads::declared(&log(&[t0d.clone(), topic(&a), topic(&b)], 5, 2)).unwrap();
        assert_eq!((d.emitter.as_str(), d.to.as_str(), d.block_number, d.log_index), (a.as_str(), b.as_str(), 5, 2));
        let x = reads::acceded(&log(&[t0a, topic(&a), topic(&b), topic(&a)], 6, 0)).unwrap();
        assert_eq!((x.emitter.as_str(), x.holder.as_str(), x.root.as_str()), (b.as_str(), a.as_str(), a.as_str()));
        assert!(reads::declared(&log(&[t0d, topic(&a), format!("0x{}", "ff".repeat(32))], 5, 2)).is_none(), "高位非零的字不是地址");
        assert_eq!(book_code_hash().map(|h| hexform::encode(&h)).as_deref(), Some("0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca"));
    }
}
