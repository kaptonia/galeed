use super::*;
use galeed_anchor::company as co;
use galeed_anchor::proposal as pr;
use std::path::Path;

pub const TAG_GALEED: &str = "galeed";
pub const TAG_ROSTER: &str = "roster";
pub const TAG_STATUS: &str = "status";
pub const TAG_SUCCESSION: &str = "succession";
pub const TAG_ENGAGE: &str = "engage";
pub const TAG_COVENANT: &str = "covenant";
pub const TAG_CARD: &str = "card";

pub const ABI_REGISTRY: &str = "registry.abi.json";
pub const ABI_BOOK: &str = "panel-book.abi.json";
pub const ABI_SUCCESSION_BOOK: &str = "succession-book.abi.json";
pub const DOC_ROSTER: &str = "roster.json";
pub const DOC_COVENANT: &str = "covenant.json";
pub const DOC_CARD: &str = "card.json";

pub const ITEM_ENGAGE: &str = "engage-expires";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Registry,
    Book,
    SuccessionBook,
}

impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Target::Registry => "registry",
            Target::Book => "book",
            Target::SuccessionBook => "succession-book",
        }
    }

    pub fn of_name(s: &str) -> Option<Target> {
        [Target::Registry, Target::Book, Target::SuccessionBook].into_iter().find(|t| t.name() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub to: [u8; 20],
    pub data: Vec<u8>,
    pub target: Target,
    pub originals: Vec<pr::Original>,
    pub tag: &'static str,
    pub note: String,
    pub items: Vec<co::Item>,
}

pub fn abi_original(t: Target) -> pr::Original {
    let lines: Vec<String> = match t {
        Target::Registry => rabi::FUNCTIONS.iter().map(|f| format!("function {f}")).chain(rabi::EVENTS.iter().map(|e| format!("event {e}"))).collect(),
        Target::Book => vec![format!("function {}", galeed_venue::abi::ENGAGE)],
        Target::SuccessionBook => rabi::BOOK_FUNCTIONS.iter().map(|f| format!("function {f}")).chain(rabi::BOOK_EVENTS.iter().map(|e| format!("event {e}"))).collect(),
    };
    let bytes = json::canonical(&Value::Arr(lines.into_iter().map(Value::Str).collect())).unwrap_or_default();
    let name = match t {
        Target::Registry => ABI_REGISTRY,
        Target::Book => ABI_BOOK,
        Target::SuccessionBook => ABI_SUCCESSION_BOOK,
    };
    pr::Original { kind: pr::KIND_ABI.to_string(), name: name.to_string(), bytes }
}

pub fn document_original(kind: &str, name: &str, bytes: &[u8]) -> pr::Original {
    pr::Original { kind: kind.to_string(), name: name.to_string(), bytes: bytes.to_vec() }
}

pub struct Ask<'a> {
    pub chain: u64,
    pub company: &'a str,
    pub time_check: bool,
    pub confirmed: bool,
    pub dir: &'a Path,
    pub now: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Refuse,
    Ask,
    Go,
}

pub fn time_gate(on: bool, confirmed: bool) -> Gate {
    match (on, confirmed) {
        (true, _) => Gate::Refuse,
        (false, false) => Gate::Ask,
        (false, true) => Gate::Go,
    }
}

fn shorts_face(shorts: &[co::Short]) -> Value {
    Value::Arr(
        shorts
            .iter()
            .map(|x| cmd::obj(vec![(n::K_BY, Value::Int(x.by)), (n::R_EXPIRES, Value::Int(x.expiry)), (n::K_LATEST_SEND, Value::Int(x.latest_send)), (n::K_WHAT, cmd::s(x.what))]))
            .collect(),
    )
}

pub fn opened(net: &Net, eps: &Endpoints, chain: u64, company: &str) -> Result<(), Value> {
    let Ok(c) = <[u8; 20]>::try_from(hexform::decode_form(company)) else { return Err(cmd::refused(crate::codes::Reason::CompanyIdentity, vec![(n::K_COMPANY, cmd::s(company))])) };
    let id = cmd::code_read(co::identity(&net.wire, eps, chain, &c), None, vec![(n::K_COMPANY, cmd::s(company))])?;
    if id.ok() { Ok(()) } else { Err(cmd::refused(crate::codes::Reason::CompanyIdentity, vec![(n::K_CODE_HASH, id.face()), (n::K_COMPANY, cmd::s(company))])) }
}

pub fn views_of(net: &Net, eps: &Endpoints, chain: u64, company: &str, who: &[u8; 20]) -> Result<co::Views, Value> {
    co::views(&net.wire, eps, chain, company, who).map_err(|u| unread_face(&u))
}

pub fn write(net: &Net, eps: &Endpoints, ask: &Ask, key: Option<&Privkey>, parts: &[Part]) -> Value {
    if parts.is_empty() {
        return cmd::refused(crate::codes::Reason::CompanyEmpty, vec![]);
    }
    if let Err(refusal) = opened(net, eps, ask.chain, ask.company) {
        return refusal;
    }
    let who = key.map_or([0u8; 20], |k| k.address());
    let views = match views_of(net, eps, ask.chain, ask.company, &who) {
        Ok(v) => v,
        Err(refusal) => return refusal,
    };
    let items: Vec<co::Item> = parts.iter().flat_map(|p| p.items.iter().cloned()).collect();
    let shorts = co::time_check(&items, views.calendar_bound, ask.now, None);
    let warned = if shorts.is_empty() {
        None
    } else {
        match time_gate(ask.time_check, ask.confirmed) {
            Gate::Refuse => return cmd::refused(crate::codes::Reason::CompanyTime, vec![(n::K_SHORT, shorts_face(&shorts))]),
            Gate::Ask => return cmd::refused(crate::codes::Reason::CompanyTimeAsk, vec![(n::K_SHORT, shorts_face(&shorts))]),
            Gate::Go => Some(shorts_face(&shorts)),
        }
    };
    let mut originals: Vec<pr::Original> = Vec::new();
    for p in parts {
        originals.push(abi_original(p.target));
        originals.extend(p.originals.iter().cloned());
    }
    let mut tags = vec![TAG_GALEED.to_string()];
    for p in parts {
        if !tags.iter().any(|t| t == p.tag) {
            tags.push(p.tag.to_string());
        }
    }
    let note = parts.iter().map(|p| p.note.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n");
    let calls: Vec<pr::PCall> = parts.iter().map(|p| pr::PCall { to: p.to, data: p.data.clone() }).collect();
    let (proposal, kept) = pr::assemble(ask.chain, calls, &originals, tags, note);
    let bytes = match proposal.bytes() {
        Ok(b) => b,
        Err(pr::Unwritable(what)) => return cmd::refused(crate::codes::Reason::CompanyUnwritable, vec![(n::K_WHAT, cmd::s(&what))]),
    };
    let readings = pr::readings(&bytes);
    if readings.structural || readings.contribution {
        return cmd::refused(crate::codes::Reason::CompanyStructural, vec![(n::K_CONTRIBUTION, Value::Bool(readings.contribution)), (n::K_STRUCTURAL, Value::Bool(readings.structural))]);
    }
    let hash = pr::proposal_hash(&bytes);
    let digest = proposal.digest();
    let land = |at: std::path::PathBuf, b: &[u8]| match galeed_glue::landing::land_bytes(&at, b) {
        Err(galeed_glue::landing::Trouble::Occupied(_)) if galeed_store::local::read_plain(&at).is_ok_and(|x| x == b) => Ok(()),
        other => other.map_err(|t| t.refusal().to_string()),
    };
    for o in &kept {
        if let Err(e) = land(ask.dir.join(pr::file_name(&o.sha256())), &o.bytes) {
            return cmd::refused(crate::codes::Reason::CompanyUnwritable, vec![(n::K_WHAT, cmd::s(&e))]);
        }
    }
    let file = pr::file_name(&hash);
    if let Err(e) = land(ask.dir.join(&file), &bytes) {
        return cmd::refused(crate::codes::Reason::CompanyUnwritable, vec![(n::K_WHAT, cmd::s(&e))]);
    }
    galeed::marks::mark(galeed::marks::Feature::V4);
    let send_by = items.iter().map(|i| co::latest_send(i.expiry, views.calendar_bound)).min();
    let mut face = vec![
        (n::K_CALLS_N, Value::Int(proposal.calls.len() as u64)),
        (n::K_DIGEST, cmd::s(&hexform::encode(&digest))),
        (n::K_FILE, cmd::s(&file)),
        (n::K_LATEST_SEND, send_by.map_or(Value::Null, Value::Int)),
        (n::K_OK, Value::Bool(true)),
        (n::K_ORIGINALS, Value::Arr(kept.iter().map(|o| cmd::s(&pr::file_name(&o.sha256()))).collect())),
        (n::K_PROPOSAL_HASH, cmd::s(&hexform::encode(&hash))),
        (n::K_SOURCING, cmd::s(views.sourcing)),
    ];
    if let Some(w) = warned {
        face.push((n::K_SHORT, w));
    }
    match key.filter(|_| views.may_propose()) {
        None => face.push((n::K_ROUTE, cmd::s(n::ROUTE_EXPORT))),
        Some(k) => {
            face.push((n::K_ROUTE, cmd::s(n::ROUTE_PROPOSE)));
            let pairs: Vec<([u8; 20], Vec<u8>)> = proposal.calls.iter().map(|c| (c.to, c.data.clone())).collect();
            let company: [u8; 20] = hexform::decode_form(ask.company).try_into().unwrap_or([0u8; 20]);
            let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
            let sent = net.send_call(eps, ask.chain, k, &tx::Call::Venue { venue: company, data: co::propose_data(&pairs, &hash) }, &mut weakest);
            match sent {
                Ok((signed, receipt)) => {
                    let sent_face = crate::v3::receipt_face(&signed, &receipt);
                    let landed = sent_face.get(n::K_OK) == Some(&Value::Bool(true));
                    face.push((n::K_SENT, sent_face));
                    if landed {
                        let from = receipt.get(n::L_BLOCK_NUMBER).and_then(Value::as_str).and_then(hex_quantity).unwrap_or(0);
                        if let Ok(ev) = co::events(&net.wire, eps, ask.chain, ask.company, from, &co::Mine { hashes: &[hash], ids: &[] }) {
                            if let Some(p) = ev.proposed.iter().find(|p| p.file_hash == hash) {
                                face.push((n::K_ID, Value::Int(p.id)));
                                face.push((n::K_DEADLINE, Value::Int(p.deadline)));
                                face.push((n::K_EXPIRY, Value::Int(p.expiry)));
                                let after = co::time_check(&items, views.calendar_bound, ask.now, Some(p.expiry));
                                if !after.is_empty() {
                                    face.push((n::K_AFTER_SEND, shorts_face(&after)));
                                }
                            }
                        }
                    }
                }
                Err(refusal) => face.push((n::K_SENT, refusal)),
            }
        }
    }
    cmd::obj(face)
}

pub struct Filed {
    pub proposal: pr::Proposal,
    pub hash: [u8; 32],
    pub digest: [u8; 32],
}

pub fn filed(bytes: &[u8]) -> Option<Filed> {
    let proposal = pr::Proposal::from_bytes(bytes)?;
    Some(Filed { hash: pr::proposal_hash(bytes), digest: proposal.digest(), proposal })
}

#[allow(clippy::too_many_arguments)]
pub fn progress_face(net: &Net, eps: &Endpoints, chain: u64, company: &str, from: u64, f: &Filed, id: Option<u64>, now: u64) -> Value {
    let ids: Vec<u64> = id.into_iter().collect();
    match co::events(&net.wire, eps, chain, company, from, &co::Mine { hashes: &[f.hash], ids: &ids }) {
        Ok(ev) => progress_of(net, eps, chain, company, &ev, f, now),
        Err(u) => unread_face(&u),
    }
}

pub fn progress_of(net: &Net, eps: &Endpoints, chain: u64, company: &str, ev: &co::Events, f: &Filed, now: u64) -> Value {
    let p = co::progress(ev, &f.hash, &f.digest, now);
    let mut face = vec![(n::K_OK, Value::Bool(true)), (n::K_SOURCING, cmd::s(ev.sourcing)), (n::K_STATE, cmd::s(p.name())), (n::K_UNREAD, crate::net::unread_face(&net.wire, eps, chain))];
    if let Some(id) = p.id() {
        face.push((n::K_ID, Value::Int(id)));
    }
    match &p {
        co::Progress::Pending { deadline, expiry, executable, .. } => {
            face.push((n::K_DEADLINE, Value::Int(*deadline)));
            face.push((n::K_EXECUTABLE, Value::Bool(*executable)));
            face.push((n::K_EXPIRY, Value::Int(*expiry)));
        }
        co::Progress::Differs { digest, .. } => face.push((n::K_DIGEST, cmd::s(&hexform::encode(digest)))),
        co::Progress::Objected { dismissed, .. } => face.push((n::K_DISMISSED, Value::Bool(*dismissed))),
        co::Progress::Expired { expiry, .. } => face.push((n::K_EXPIRY, Value::Int(*expiry))),
        co::Progress::Executed { tx, .. } => {
            face.push((n::K_TX_HASH, cmd::s(tx)));
            face.push((n::K_RECONCILED, reconcile(net, eps, chain, company, &f.proposal, tx)));
        }
        co::Progress::Unsent => {}
    }
    cmd::obj(face)
}

fn receipt_params(tx: &str) -> Value {
    Value::Arr(vec![cmd::s(tx)])
}

pub fn receipt_read(ev: &co::Events, f: &Filed, now: u64) -> Option<String> {
    let co::Progress::Executed { tx, .. } = co::progress(ev, &f.hash, &f.digest, now) else { return None };
    let wanted = [galeed_venue::abi::selector(galeed_venue::abi::ENGAGE), rabi::selector(rabi::BOOK_DECLARE), rabi::selector(rabi::BOOK_ACCEDE)];
    f.proposal.calls.iter().any(|c| c.data.get(..4).is_some_and(|s| wanted.iter().any(|w| w.as_slice() == s))).then_some(tx)
}

pub fn receipts_ahead(net: &Net, eps: &Endpoints, chain: u64, txs: &[String]) {
    let asks: Vec<galeed_chain::proved::Ask> = txs.iter().map(|t| (galeed_chain::settle::RECEIPT_METHOD.to_string(), receipt_params(t))).collect();
    galeed_chain::proved::ask_ahead(&net.wire, eps.of(chain), &asks);
}

pub fn execute(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, company: &str, id: u64) -> Value {
    let Ok(c) = <[u8; 20]>::try_from(hexform::decode_form(company)) else { return cmd::refused(crate::codes::Reason::CompanyIdentity, vec![]) };
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match net.send_call(eps, chain, key, &tx::Call::Venue { venue: c, data: co::execute_data(id) }, &mut weakest) {
        Ok((signed, receipt)) => {
            galeed::marks::mark(galeed::marks::Feature::V4);
            cmd::with(crate::v3::receipt_face(&signed, &receipt), n::K_ID, Value::Int(id))
        }
        Err(refusal) => refusal,
    }
}

pub fn reconcile(net: &Net, eps: &Endpoints, chain: u64, company: &str, p: &pr::Proposal, tx_hash: &str) -> Value {
    let company = company.to_ascii_lowercase();
    let mut rows = Vec::new();
    for c in &p.calls {
        let sel = c.data.get(..4).map(<[u8]>::to_vec).unwrap_or_default();
        let word = |i: usize| c.data.get(4 + 32 * i..4 + 32 * (i + 1)).map(<[u8]>::to_vec).unwrap_or_default();
        let to = hexform::encode(&c.to);
        let (what, ok) = if sel == rabi::selector(rabi::PUBLISH) {
            let len = usize::try_from(u64::from_be_bytes(word(1).get(24..32).and_then(|b| b.try_into().ok()).unwrap_or([0xff; 8]))).unwrap_or(usize::MAX);
            let document = c.data.get(4 + 64..(4 + 64usize).saturating_add(len)).unwrap_or_default();
            let tag = match ro::decode(&ro::Publication::of(&company, 0, 0, document)) {
                Ok(ro::Doc::Covenant(_)) => TAG_COVENANT,
                Ok(ro::Doc::GuildCard(_)) => TAG_CARD,
                _ => TAG_ROSTER,
            };
            let w = hexform::encode(&cryptox::keccak256(document));
            let shown = registry_logs(net, eps, chain, &to, std::slice::from_ref(&company), eps.start(chain)).ok().is_some_and(|(l, _)| l.publications_of(&company).iter().any(|p| lower(&p.word) == w));
            (tag, !document.is_empty() && shown)
        } else if sel == rabi::selector(rabi::SET_STATUS) {
            let want = word(0).last().copied() == Some(1);
            let shown = registry_logs(net, eps, chain, &to, std::slice::from_ref(&company), eps.start(chain)).ok().and_then(|(l, _)| l.statuses.iter().filter(|s| s.emitter == company).max_by_key(|s| (s.block_number, s.log_index)).map(|s| s.active));
            (TAG_STATUS, shown == Some(want))
        } else if sel == galeed_venue::abi::selector(galeed_venue::abi::ENGAGE) {
            let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
            let receipt = net.read_value(eps, chain, galeed_chain::settle::RECEIPT_METHOD, receipt_params(tx_hash), &mut weakest).ok();
            (TAG_ENGAGE, receipt.is_some() && crate::net::landed(receipt.as_ref()).is_ok())
        } else if sel == rabi::selector(rabi::BOOK_DECLARE) || sel == rabi::selector(rabi::BOOK_ACCEDE) {
            let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
            let receipt = net.read_value(eps, chain, galeed_chain::settle::RECEIPT_METHOD, receipt_params(tx_hash), &mut weakest).ok();
            let arg = hexform::encode(&word(0)[12..]);
            let declare = sel == rabi::selector(rabi::BOOK_DECLARE);
            let (sig, first, second) = if declare { (rabi::BOOK_DECLARED, company.clone(), arg) } else { (rabi::BOOK_ACCEDED, arg, company.clone()) };
            let shown = receipt.as_ref().is_some_and(|r| book_logged(r, &to, sig, &first, &second));
            (TAG_SUCCESSION, shown)
        } else {
            (n::K_UNKNOWN, false)
        };
        rows.push(cmd::obj(vec![(n::K_OK, Value::Bool(ok)), (n::K_TO, cmd::s(&to)), (n::K_WHAT, cmd::s(what))]));
    }
    Value::Arr(rows)
}

pub fn part_publish(call: ([u8; 20], Vec<u8>), new: &Built, diff: &Value, warnings: &[(&'static str, Value)]) -> Part {
    let count = |k: &str| arr_at(diff, k).len();
    let changed: Vec<&str> = arr_at(diff, n::K_CHANGED).iter().filter_map(Value::as_str).collect();
    let warned: Vec<&str> = warnings.iter().map(|(name, _)| *name).collect();
    let note = format!(
        "Publish the guild roster: {} added, {} removed{}.{}",
        count(n::K_ADDED),
        count(n::K_REMOVED),
        if changed.is_empty() { String::new() } else { format!(", fields changed: {}", changed.join(", ")) },
        if warned.is_empty() { String::new() } else { format!(" Warning, not a refusal: {}.", warned.join(", ")) }
    );
    Part { to: call.0, data: call.1, target: Target::Registry, originals: vec![document_original(ro::KIND_ROSTER, DOC_ROSTER, &new.bytes)], tag: TAG_ROSTER, note, items: Vec::new() }
}

pub fn part_status(call: ([u8; 20], Vec<u8>), active: bool) -> Part {
    let note = if active { "Resume the guild: setStatus(true)." } else { "Retire the guild: setStatus(false)." }.to_string();
    Part { to: call.0, data: call.1, target: Target::Registry, originals: Vec::new(), tag: TAG_STATUS, note, items: Vec::new() }
}

pub fn part_covenant(call: ([u8; 20], Vec<u8>), bytes: &[u8], version: u64, sha256: &str) -> Part {
    let note = format!("Publish the guild covenant: version {version}, text sha256 {sha256}.");
    Part { to: call.0, data: call.1, target: Target::Registry, originals: vec![document_original(ro::KIND_GUILDAMANAH, DOC_COVENANT, bytes)], tag: TAG_COVENANT, note, items: Vec::new() }
}

pub fn part_card(call: ([u8; 20], Vec<u8>), bytes: &[u8]) -> Part {
    let note = "Publish the guild card: who the guild is and how to reach it; no roster, covenant or case moves.".to_string();
    Part { to: call.0, data: call.1, target: Target::Registry, originals: vec![document_original(ro::KIND_GUILDCARD, DOC_CARD, bytes)], tag: TAG_CARD, note, items: Vec::new() }
}

pub fn part_declare(call: ([u8; 20], Vec<u8>), from: &str, to: &str) -> Part {
    let note = format!("Change of term: the guild {from} declares {to} its new address on the succession book; the move lands when {to} accedes.");
    Part { to: call.0, data: call.1, target: Target::SuccessionBook, originals: Vec::new(), tag: TAG_SUCCESSION, note, items: Vec::new() }
}

pub fn part_accede(call: ([u8; 20], Vec<u8>), holder: &str, to: &str) -> Part {
    let note = format!("Change of term: {to} accedes on the succession book, taking up the record of {holder}.");
    Part { to: call.0, data: call.1, target: Target::SuccessionBook, originals: Vec::new(), tag: TAG_SUCCESSION, note, items: Vec::new() }
}

fn book_logged(receipt: &Value, book: &str, sig: &str, first: &str, second: &str) -> bool {
    let topic0 = hexform::encode(&rabi::topic0(sig));
    let Some(Value::Arr(logs)) = receipt.get("logs") else { return false };
    logs.iter().any(|l| {
        let Some(Value::Arr(t)) = l.get("topics") else { return false };
        let at = |i: usize| t.get(i).and_then(Value::as_str).map(str::to_ascii_lowercase);
        l.get("address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(book))
            && at(0).as_deref() == Some(topic0.as_str())
            && at(1) == Some(n::address_topic(first))
            && at(2) == Some(n::address_topic(second))
    })
}

pub fn part_engage(call: ([u8; 20], Vec<u8>), roster: &[u8], members: usize, expires: u64) -> Part {
    let note = format!("Engage the panel: {members} members, expires at {expires}. Effective from execution; cases opened before it keep the earlier panel.");
    let items = vec![co::Item { what: ITEM_ENGAGE, expiry: expires }];
    Part { to: call.0, data: call.1, target: Target::Book, originals: vec![document_original(ro::KIND_ROSTER, DOC_ROSTER, roster)], tag: TAG_ENGAGE, note, items }
}

pub fn engaged_roster(logs: &ro::Logs, chain: u64, guild: &str) -> Option<Vec<u8>> {
    let g = ro::guild_of(logs, chain, &lower(guild)).ok()?;
    let p = logs.candidate_of(&g.guild, ro::Kind::Roster)?;
    match crate::logs::published(p)? {
        (ro::Doc::Roster(_), bytes, _) => Some(bytes),
        _ => None,
    }
}

pub fn cli_key(o: &Opts) -> Result<Result<Option<Privkey>, Value>, Misuse> {
    if !crate::keysource::signer_given(o) {
        return Ok(Ok(None));
    }
    Ok(keysource::open(o, galeed::literals::SEAT_GUILD)?.map(|h| Some(h.key)))
}

pub fn gathered(c: &[([u8; 20], Vec<u8>)]) -> Result<([u8; 20], Vec<u8>), Value> {
    c.first().cloned().ok_or_else(|| cmd::refused(crate::codes::Reason::CompanyEmpty, vec![]))
}

pub(crate) fn proposal_status(o: &Opts) -> Verb {
    let company = cmd::address(o.req(n::O_COMPANY)?)?;
    let chain = cmd::chain(&o)?;
    if o.get(n::O_NOW).is_some() && o.get(n::O_REPLAY).is_none() {
        return Err(Misuse::flags(&[n::O_NOW, n::O_REPLAY], crate::out::Said::OnlyWith));
    }
    let from = o.get(n::O_FROM_BLOCK_COMPANY).map(|x| cmd::int(x)).transpose()?;
    let Some(f) = filed(&cmd::read(o.req(n::O_FILE)?)?) else { return Ok(cmd::refused(crate::codes::Reason::CompanyFile, vec![])) };
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    let now = match o.get(n::O_NOW) {
        Some(v) => cmd::int(v)?,
        None => match judged_at(&net, &eps, chain) {
            Ok(t) => t,
            Err(r) => return Ok(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, r.face())])),
        },
    };
    let id = o.get(n::O_ID).map(|x| cmd::int(x)).transpose()?;
    Ok(progress_face(&net, &eps, chain, &company, from.unwrap_or_else(|| eps.start(chain)), &f, id, now))
}

pub fn judged_at(net: &Net, eps: &Endpoints, chain: u64) -> Result<u64, galeed_chain::consensus::Reading> {
    let t = galeed_chain::chaintime::chain_time(&net.wire, eps, chain);
    t.seconds.filter(|s| *s > 0).ok_or(t.reading)
}

pub fn unread_face(u: &co::Unread) -> Value {
    let mut more = vec![(n::K_READING, cmd::s(&u.reading)), (n::K_WHAT, cmd::s(u.what))];
    if !u.who.is_empty() {
        more.push((galeed_chain::consensus::K_WHO, galeed_chain::consensus::who_face(&u.who)));
    }
    cmd::refused(crate::codes::Reason::CompanyUnread, more)
}
