use super::*;

pub(super) fn anchor_pending(o: &Opts) -> Verb {
    let (key, signer) = match venue_key(o)? {
        Ok(h) => (h.key, h.address),
        Err(refusal) => return Ok(refusal),
    };
    let root = ledger::root(o)?;
    let dir = ledger::dir(o, &root)?;
    let (registry, want) = v1::anchor_form(o.get(n::O_REGISTRY).map(|r| cmd::address_bytes(r).map(|(_, b)| b)).transpose()?, o.get(n::O_CODE_HASH).map(|c| cmd::word_bytes(c).map(|(_, b)| b)).transpose()?)?;
    let path = queue_path(&dir)?;
    let queue = match read_queue(&path) {
        Ok(q) => q,
        Err(refusal) => return Ok(refusal),
    };
    if let Err(e) = cmd::claim(&path) {
        return Ok(cmd::refused(crate::codes::Reason::Queue, vec![(n::K_ERROR, cmd::s(&e.to_string()))]));
    }
    let (net, eps, chain) = net_and_eps(o)?;
    let answered = |anchored: Value, held: &[String], ok: bool, queue: Value| {
        cmd::obj(vec![(n::K_ANCHORED, anchored), (n::K_HELD, Value::Arr(held.iter().map(|h| cmd::s(h)).collect())), (n::K_OK, Value::Bool(ok)), (n::K_QUEUE, queue)])
    };
    if queue.is_empty() {
        return Ok(answered(Value::Null, &[], true, Value::Arr(vec![])));
    }
    if let Some(refusal) = crate::exit::gate_verb(o, crate::exit::Verb::V1Anchor, &root, &dir)? {
        return Ok(refusal);
    }
    let hashes: Vec<[u8; 32]> = queue.iter().filter_map(|h| hexform::decode_form(h).try_into().ok()).collect();
    if ledger::handed_off(&dir, &signer, &hashes) {
        return Ok(cmd::refused(crate::codes::Reason::KeyRetired, vec![(n::K_ADDRESS, cmd::s(&signer))]));
    }
    let held: Vec<String> = match v1::on_chain_of(&net, &eps, chain, &registry, &key.address(), &hashes) {
        Ok(h) => h.iter().map(|h| hexform::encode(h)).collect(),
        Err(refusal) => return Ok(refusal),
    };
    let queue = match dequeue(&dir, &held, None) {
        Ok(q) => q,
        Err(refusal) => return Ok(refusal),
    };
    if queue.is_empty() {
        return Ok(answered(Value::Null, &held, true, Value::Arr(vec![])));
    }
    let hashes: Vec<[u8; 32]> = queue.iter().filter_map(|h| hexform::decode_form(h).try_into().ok()).collect();
    let entries = match v1::entries_for(&dir, &hashes) {
        Ok(e) => e,
        Err(refusal) => return Ok(refusal),
    };
    let anchored = v1::anchor_send(&key, chain, &net, &eps, &registry, want, &entries, v1::kit_dir_of(o, &dir)?.as_ref())?;
    let queue_face = match dequeue(&dir, &[], Some(&anchored)) {
        Ok(left) => Value::Arr(left.iter().map(|x| cmd::s(x)).collect()),
        Err(face) => face,
    };
    let ok = ok_of(&anchored) && matches!(queue_face, Value::Arr(_));
    let why = (!ok).then(|| galeed::answer::name_of(&anchored).or_else(|| galeed::answer::name_of(&queue_face)).unwrap_or_else(|| n::R_QUEUE.to_string()));
    let face = answered(anchored, &held, ok, queue_face);
    Ok(match why {
        Some(w) => cmd::refused_as(face, &w),
        None => v1::captured_all(face),
    })
}

pub(super) fn word_of(ty: &str, v: &Value) -> Option<[u8; 32]> {
    let mut w = [0u8; 32];
    match ty {
        "bool" => {
            w[31] = u8::from(matches!(v, Value::Bool(true)));
            matches!(v, Value::Bool(_)).then_some(w)
        }
        "address" => {
            let b = deployment::code_bytes(v.as_str()?)?;
            (b.len() == 20).then(|| vabi::word(&b))
        }
        t if t.starts_with("uint") => {
            let bits: usize = t[4..].parse().ok().filter(|b: &usize| *b > 0 && *b <= 256 && b % 8 == 0)?;
            let n = match v {
                Value::Int(i) => *i,
                Value::Str(d) if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) => return vabi::encode_word(t, d),
                _ => return None,
            };
            (bits >= 64 || n < (1u64 << bits)).then(|| vabi::word_u64(n))
        }
        t if t.starts_with("bytes") => {
            let len: usize = t[5..].parse().ok().filter(|l: &usize| *l > 0 && *l <= 32)?;
            let b = deployment::code_bytes(v.as_str()?)?;
            (b.len() == len).then(|| {
                w[..len].copy_from_slice(&b);
                w
            })
        }
        _ => None,
    }
}

pub(super) fn encode_quote(type_string: &str, values: &[Value]) -> Option<Vec<u8>> {
    let inner = type_string.strip_prefix('(')?.strip_suffix(')')?;
    let types: Vec<&str> = if inner.is_empty() { vec![] } else { inner.split(',').map(|f| f.split_whitespace().next().unwrap_or_default()).collect() };
    if types.len() != values.len() {
        return None;
    }
    let mut out = Vec::new();
    for (t, v) in types.iter().zip(values) {
        out.extend_from_slice(&word_of(t, v)?);
    }
    Some(out)
}


pub(crate) fn quote_encode(o: &Opts) -> Verb {
    let contract = cmd::address(o.req(n::O_CONTRACT)?)?;
    let values = match cmd::read_json(o.req(n::O_VALUES)?)? {
        Value::Arr(a) => a,
        _ => return Err(Misuse::flag(n::O_VALUES, crate::out::Said::NotShape)),
    };
    let (net, eps, chain) = net_and_eps(o)?;
    let mut known: Vec<(String, Option<u8>)> = Vec::new();
    let mut decimals = |t: &str| match known.iter().find(|(k, _)| k.eq_ignore_ascii_case(t)) {
        Some((_, d)) => *d,
        None => {
            let d = crate::units::decimals_in_order(crate::units::table_decimals(chain, t), || crate::units::decimals_on(&net, &eps, chain, t));
            known.push((t.to_string(), d));
            d
        }
    };
    let values = match values.iter().map(|v| crate::units::entered(v, &mut decimals)).collect::<Result<Vec<Value>, _>>() {
        Ok(v) => v,
        Err(why) => return Ok(cmd::refused_by(crate::codes::Reason::Amount, why, vec![(n::K_CONTRACT, cmd::s(&contract))])),
    };
    let types = read::type_strings(&net.wire, &eps, chain, &contract);
    Ok(match types {
        Err(e) => cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]),
        Ok(t) => match encode_quote(&t.value.0, &values) {
            Some(bytes) => cmd::obj(vec![(n::K_BYTES, Value::Str(hexform::encode(&bytes))), (n::K_KECCAK, cmd::s(&keccak_hex(&bytes))), (n::K_OK, Value::Bool(true)), (n::K_QUOTE_TYPE, cmd::s(&t.value.0))]),
            None => cmd::refused(crate::codes::Reason::QuoteType, vec![(n::K_QUOTE_TYPE, cmd::s(&t.value.0))]),
        },
    })
}

pub(super) fn export_face(bytes: &[u8]) -> Value {
    match envelope::accept(bytes) {
        Ok(e) => cmd::obj(vec![
            (n::K_BYTES, Value::Str(hexform::encode(bytes))),
            (n::K_ENTRY_ID, Value::Str(hexform::encode(&e.entry_id))),
            (n::K_ENTRY_TYPE, e.value.get(envelope::KEYS[1]).cloned().unwrap_or(Value::Null)),
            (n::K_OK, Value::Bool(true)),
        ]),
        Err(t) => cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]),
    }
}


pub(crate) fn judgment_export(o: &Opts) -> Verb {
    let root = ledger::root(o)?;
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::V3JudgmentExport, &root, &ledger::dir(o, &root)?)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    Ok(crate::exit::says_sourcing(export_face(&entry_bytes(o, &root)?), gate))
}

pub(crate) fn named_by_id(given: &str) -> Option<String> {
    let id = given.trim().to_ascii_lowercase();
    let hex32 = id.strip_prefix("0x").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    (hex32 && !cmd::path(std::ffi::OsStr::new(given)).is_ok_and(|p| p.is_file())).then_some(id)
}

fn entry_bytes(o: &Opts, root: &str) -> Result<Vec<u8>, cmd::Misuse> {
    let given = o.req(n::O_ENTRY)?;
    let Some(id) = named_by_id(&given.to_string_lossy()) else {
        return cmd::read(given).map_err(|_| cmd::Misuse::new(crate::codes::Reason::Unreadable, crate::out::Subject::flag(n::O_ENTRY), crate::out::Said::EntryOrFile));
    };
    let dir = ledger::dir(o, root)?;
    let pile = galeed_store::local::pile(&dir).map_err(|_| cmd::Misuse::flag(n::O_ENTRY, crate::out::Said::Unreadable))?;
    pile.items.into_iter().find(|b| hexform::encode(&cryptox::sha256(b)) == id).ok_or_else(|| cmd::Misuse::flag(n::O_ENTRY, crate::out::Said::EntryNotHeld))
}

pub(super) fn disclaim_body(note: String, resignations: Vec<String>) -> Value {
    cmd::with(v1::annotation_body(note, None), n::B_RESIGNATIONS, Value::Arr(resignations.into_iter().map(Value::Str).collect()))
}


pub(crate) fn disclaim(o: &Opts) -> Verb {
    let note = cmd::read_text(o.req(n::O_NOTE_MD)?)?;
    let resignations: Vec<String> = o.many(n::O_RESIGNATION).iter().map(|r| cmd::text(r).map(str::to_string)).collect::<Result<_, _>>()?;
    if resignations.is_empty() {
        return Err(Misuse::flag(n::O_RESIGNATION, crate::out::Said::Missing));
    }
    let (held, root, dir) = match writer(o)? {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    Ok(v1::mint(Mint { key: held.key, root, dir, entry_type: body::ANNOTATION, body: disclaim_body(note, resignations) }))
}

pub fn succession_reason_in_set(reason: &str) -> bool {
    n::SUCCESSION_REASONS.contains(&reason)
}

