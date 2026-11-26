use super::*;

#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
}

fn card_of(o: &Opts) -> Result<Card, Misuse> {
    let cell = |k: &str| o.get(k).map(|x| cmd::text(x).map(str::to_string)).transpose();
    Ok(Card { name: cell(n::O_NAME)?, ..Card::default() })
}

pub fn card_over(given: Card, now: Option<&Value>) -> Card {
    let cell = |k: &str| now.and_then(|d| d.get(k)).and_then(Value::as_str).map(str::to_string);
    Card { name: given.name.or_else(|| cell(ro::key::NAME)), home: given.home.or_else(|| cell(ro::key::HOME)), note_md: given.note_md.or_else(|| cell(ro::key::NOTE_MD)) }
}

pub fn judge_doc(judge: &str, issued: u64, entry_id: &str, root: &str, basis: Value, card: &Card) -> Result<Vec<u8>, galeed::token::Token> {
    let amanah = Value::Obj(vec![(ro::key::ENTRY_ID.to_string(), cmd::s(&lower(entry_id)))]);
    doc_bytes(judge, issued, amanah, root, basis, card)
}


fn doc_bytes(judge: &str, issued: u64, amanah: Value, root: &str, basis: Value, card: &Card) -> Result<Vec<u8>, galeed::token::Token> {
    let mut m = vec![
        (ro::key::AMANAH.to_string(), amanah),
        (ro::key::ISSUED.to_string(), Value::Int(issued)),
        (ro::key::JUDGE.to_string(), cmd::s(&lower(judge))),
        (ro::key::KIND.to_string(), cmd::s(ro::KIND_JUDGE)),
        (ro::key::LEDGER.to_string(), Value::Obj(vec![(ro::key::BASIS.to_string(), basis), (ro::key::ROOT.to_string(), cmd::s(&lower(root)))])),
    ];
    for (k, v) in [(ro::key::NAME, &card.name), (ro::key::HOME, &card.home), (ro::key::NOTE_MD, &card.note_md)] {
        if let Some(x) = v.as_ref().filter(|x| !x.trim().is_empty()) {
            m.push((k.to_string(), Value::Str(x.clone())));
        }
    }
    json::canonical(&Value::Obj(m))
}

pub fn doc_checks(doc: &[u8], sender: &str, entry_id: &str, lineage: &[String], carried: Option<bool>) -> Vec<(&'static str, Option<bool>)> {
    let read = match ro::decode(&ro::Publication::of(&lower(sender), 0, 0, doc)) {
        Ok(ro::Doc::Judge(d)) => Some(d),
        _ => None,
    };
    let senders: Vec<String> = read.as_ref().map(|d| arr_at(&d.basis, n::I_CHAINS).iter().flat_map(|w| arr_at(w, n::I_SENDERS).iter().filter_map(Value::as_str).map(lower).collect::<Vec<_>>()).collect()).unwrap_or_default();
    let mut keys: Vec<String> = lineage.iter().map(|k| lower(k)).collect();
    keys.extend(read.as_ref().map(|d| d.root.clone()));
    vec![
        (n::J_KIND, Some(read.is_some())),
        (n::J_JUDGE, Some(read.as_ref().is_some_and(|d| d.judge == lower(sender)))),
        (n::K_ENTRY, Some(read.as_ref().is_some_and(|d| d.entry_id == lower(entry_id)))),
        (n::K_LINEAGE, Some(read.is_some() && keys.iter().all(|k| senders.contains(k)))),
        (n::K_CARRIED, carried),
    ]
}


pub fn doc_lineage(dir: &std::path::Path, root: &str, signer: &str) -> Vec<String> {
    let named = ledger::pile(&dir.to_path_buf()).map(|p| ledger::family_of(&p.entries)).unwrap_or_default();
    let mut keys = if named.is_empty() { ledger::lineage_keys(dir, root) } else { named };
    if !keys.iter().any(|k| k.eq_ignore_ascii_case(signer)) {
        keys.push(lower(signer));
    }
    keys
}

pub fn doc_face(doc: &[u8], checks: &[(&'static str, Option<bool>)]) -> Value {
    let ok = checks.iter().all(|(_, c)| *c != Some(false));
    let face = cmd::obj(vec![
        (n::K_CHECKS, cmd::obj(checks.iter().map(|(k, c)| (*k, c.map_or(Value::Null, Value::Bool))).collect())),
        (n::K_OK, Value::Bool(ok)),
        (n::K_WORD, cmd::s(&keccak_hex(doc))),
    ]);
    match checks.iter().find(|(_, c)| *c == Some(false)) {
        Some((k, _)) => cmd::refused_as(face, &galeed::answer::first_failed(n::R_DOC_FAMILY, k)),
        None => face,
    }
}

pub fn guild_track_body(pointer: &str, version: u64, text_md: String, venues: Vec<Value>, quotes: Option<Value>, chain: u64, head: u64) -> Value {
    let venue_from = Value::Obj(vec![(chain.to_string(), Value::Int(head))]);
    let track = cmd::obj(vec![(n::T_KIND, cmd::s(n::TRACK_GUILD)), (n::T_POINTER, cmd::s(pointer))]);
    let text = text_md.clone().into_bytes();
    let tracked = v1::Tracked { venues, bench: Some(cmd::s(pointer)), track: Some(track), quotes };
    cmd::with(v1::amanah_body(version, text_md, &text, tracked), n::B_VENUE_FROM, venue_from)
}

pub fn venues_value(venues: &[ro::Venue]) -> Vec<Value> {
    venues
        .iter()
        .map(|v| Value::Obj(vec![(ro::key::CHAIN_ID.to_string(), Value::Int(v.chain_id)), (ro::key::CODE_HASH.to_string(), cmd::s(&v.code_hash)), (ro::key::CONTRACT.to_string(), cmd::s(&v.contract))]))
        .collect()
}

pub fn registry_confirmed(net: &Net, eps: &Endpoints, chain: u64, registry: &[u8; 20], want: &[u8; 32]) -> Option<Value> {
    let c = galeed_anchor::codehash::verify(&net.wire, eps, chain, registry, want);
    (!c.ok()).then(|| cmd::refused(crate::codes::Reason::CodeHash, vec![(n::K_CODE_HASH, c.face())]))
}


pub(crate) use crate::net::receipt_face;

pub(crate) fn registry_doc(o: &Opts) -> Verb {
    let entry = match amanah_entry_file(o.req(n::O_ENTRY)?)? {
        Ok(e) => e,
        Err(refusal) => return Ok(refusal),
    };
    let key = match venue_key(o)? {
        Ok(h) => h.key,
        Err(refusal) => return Ok(refusal),
    };
    let judge = hexform::encode(&key.address());
    let root = o.get(n::O_ROOT).map(|r| cmd::address(r)).transpose()?.unwrap_or_else(|| judge.clone());
    let at = cmd::path(o.req(n::O_ENTRY)?)?;
    let lineage = doc_lineage(at.parent().unwrap_or(std::path::Path::new(n::CURRENT_DIR)), &root, &judge);
    match o.get(n::O_CHECK) {
        Some(d) => {
            let doc = cmd::read(d)?;
            Ok(doc_face(&doc, &doc_checks(&doc, &judge, &entry.1, &lineage, None)))
        }
        None => {
            let basis = cmd::read_json(o.req(n::O_BASIS)?)?;
            let issued = cmd::int(o.req(n::O_ISSUED)?)?;
            let doc = match judge_doc(&judge, issued, &entry.1, &root, basis, &card_of(o)?) {
                Ok(d) => d,
                Err(t) => return Ok(cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![])),
            };
            let face = doc_face(&doc, &doc_checks(&doc, &judge, &entry.1, &lineage, None));
            if ok_of(&face) {
                if let Some(out) = o.get(n::O_OUT) {
                    cmd::write(out, &doc)?;
                }
            }
            Ok(face)
        }
    }
}

pub fn latest_personal(entries: &[Vec<u8>]) -> Option<String> {
    entries
        .iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let body = e.body_of_type(body::AMANAH)?;
            let seq = int_at(&e.value, envelope::KEYS[3]).unwrap_or(0);
            (track_of(body) == n::TRACK_PERSONAL).then(|| (seq, hexform::encode(&e.entry_id)))
        })
        .max_by_key(|(seq, _)| *seq)
        .map(|(_, id)| id)
}

pub(crate) fn judge_doc_publish(o: &Opts) -> Verb {
    let held = match venue_key(o)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let judge = hexform::encode(&held.key.address());
    let root = match (o.get(n::O_ROOT), o.get(n::O_DATA)) {
        (Some(r), _) => cmd::address(r)?,
        (None, Some(d)) => ledger::account_root(&cmd::path(d)?, &judge),
        (None, None) => judge.clone(),
    };
    let dir = ledger::dir(o, &root)?;
    let want = cmd::word_bytes(o.req(n::O_CODE_HASH)?)?.1;
    let pile = match ledger::pile(&dir) {
        Ok(p) => p,
        Err(face) => return Ok(ledger::store_refused(face)),
    };
    let entry = match o.get(n::O_ENTRY) {
        Some(e) => cmd::word(e)?,
        None => match latest_personal(&pile.entries) {
            Some(id) => id,
            None => return Ok(cmd::refused(crate::codes::Reason::NotAmanah, vec![(n::K_ENTRY_TYPE, Value::Null)])),
        },
    };
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::V3JudgeDocPublish, &root, &dir)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    let (net, eps, chain) = net_and_eps(o)?;
    let reg: [u8; 20] = cmd::address_bytes(o.req(n::O_REGISTRY)?)?.1;
    let card = match crate::exit::registry_docs(&net, &eps, chain, &hexform::encode(&reg), std::slice::from_ref(&judge)) {
        Ok(now) => card_over(card_of(o)?, now.first()),
        Err(face) => return Ok(face),
    };
    let (sent, doc) = doc_publish(&net, &eps, chain, &held.key, &dir, &root, &reg, &want, &entry, &card)?;
    let sent = crate::exit::says_sourcing(sent, gate);
    let Some(doc) = doc else { return Ok(sent) };
    if let Some(out) = o.get(n::O_DOC_OUT) {
        cmd::write(out, &doc)?;
    }
    Ok(sent)
}

#[allow(clippy::too_many_arguments)]
pub fn doc_publish(net: &Net, eps: &Endpoints, chain: u64, key: &galeed::cryptox::Privkey, dir: &std::path::Path, root: &str, registry: &[u8; 20], want: &[u8; 32], entry: &str, card: &Card) -> Result<(Value, Option<Vec<u8>>), Misuse> {
    let judge = hexform::encode(&key.address());
    let basis = match crate::basisgen::seat_basis(net, dir, root, chain, Some(&hexform::encode(registry)), &[], None)? {
        Ok(b) => b,
        Err(refusal) => return Ok((refusal, None)),
    };
    let carried = match ledger::scan_input(net, &basis, root)? {
        ledger::Scanned::Failed(face) => return Ok((cmd::refused(crate::codes::Reason::Scan, vec![(n::K_SCAN, face)]), None)),
        ledger::Scanned::Input { value, .. } => ledger::carried_ledger(&value).is_some_and(|(_, entries)| {
            entries.iter().filter_map(|b| envelope::accept(b).ok()).any(|e| hexform::encode(&e.entry_id) == entry && e.body_of_type(body::AMANAH).is_some())
        }),
    };
    let time = galeed_chain::chaintime::chain_time(&net.wire, eps, chain);
    let Some(issued) = time.seconds else { return Ok((cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, time.face())]), None)) };
    let doc = match judge_doc(&judge, issued, entry, root, basis, card) {
        Ok(d) => d,
        Err(t) => return Ok((cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]), None)),
    };
    let checked = doc_face(&doc, &doc_checks(&doc, &judge, entry, &doc_lineage(dir, root, &judge), Some(carried)));
    if !ok_of(&checked) {
        return Ok((checked, None));
    }
    if let Some(refusal) = registry_confirmed(net, eps, chain, registry, want) {
        return Ok((refusal, None));
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let sent = match net.send_call(eps, chain, key, &tx::Call::Publish { registry: *registry, document: doc.clone() }, &mut weakest) {
        Ok((signed, receipt)) => receipt_face(&signed, &receipt),
        Err(refusal) => refusal,
    };
    Ok((cmd::with(cmd::with(sent, n::K_ENTRY_ID, cmd::s(entry)), n::K_WORD, cmd::s(&keccak_hex(&doc))), Some(doc)))
}
