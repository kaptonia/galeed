use super::*;

pub struct EngageIn {
    pub target: Target,
    pub standard: Option<String>,
    pub router: [u8; 20],
    pub terms_hex: String,
    pub terms: [u8; 32],
    pub expires: u64,
    pub now: u64,
    pub guild: String,
    pub logs: ro::Logs,
    pub chain: u64,
    pub first: u64,
    pub record_rows: Vec<Value>,
    pub chains: Vec<u64>,
    pub registry: String,
    pub book_file: OsString,
    pub before_send: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
}

pub fn pool_seats(net: &Net, logs: &ro::Logs, chain: u64, chains: &[u64], registry: &str, g: &ro::Guild, sha: &str) -> Result<Result<Seats, Value>, Misuse> {
    let of_guild = guild_pointer_test(chains.to_vec(), logs, &g.guild);
    let mut members: Vec<[u8; 20]> = Vec::new();
    let mut excluded = Vec::new();
    let mut rows = Vec::new();
    let mut roots: Vec<Value> = Vec::new();
    let mut missed = false;
    let _round = galeed_chain::phase::open();
    for row in &g.judges {
        let id = &row.walk;
        let judge = &id.final_addr;
        let final_bytes: [u8; 20] = hexform::decode_form(judge).try_into().unwrap_or([0u8; 20]);
        if members.contains(&final_bytes) {
            excluded.push(cmd::obj(vec![(n::R_FINAL, cmd::s(judge)), (n::R_LISTED, cmd::s(&row.listed)), (n::K_WHY, cmd::s(n::EXCLUDE_SAME_FINAL))]));
            rows.push(SeatRow { listed: row.listed.clone(), final_addr: judge.clone(), why: Some(n::EXCLUDE_SAME_FINAL) });
            continue;
        }
        let (root, parts) = member_basis(logs, chain, registry, &row.listed, id);
        roots.push(cmd::obj(vec![(n::R_FINAL, cmd::s(judge)), (n::K_ROOT, cmd::s(&root))]));
        let mut unread = None;
        let why = match copy_on_chain(net, &member_keys(logs, &row.listed, id), &parts, chain, &of_guild, &g.guild, sha)? {
            Copied::Yes => None,
            Copied::No => Some((n::EXCLUDE_UNANCHORED, (n::K_GUILD_TRACK, track_face(n::GT_NOT_MINTED, None, Value::Null)))),
            Copied::Unread { seen, failed } => {
                missed |= failed;
                unread = Some(seen.face());
                Some((n::EXCLUDE_UNDECIDED, (n::R_LISTED, cmd::s(&row.listed))))
            }
        };
        match why {
            Some((w, (k, said))) => {
                let mut row_face = vec![(n::R_FINAL, cmd::s(judge)), (k, said), (n::K_WHY, cmd::s(w))];
                row_face.extend(unread.map(|u| (n::K_READER_CHAINS, u)));
                excluded.push(cmd::obj(row_face));
                rows.push(SeatRow { listed: row.listed.clone(), final_addr: judge.clone(), why: Some(w) });
            }
            None => {
                members.push(final_bytes);
                rows.push(SeatRow { listed: row.listed.clone(), final_addr: judge.clone(), why: None });
            }
        }
    }
    Ok(Ok(Seats { members, rows, excluded, roots, missed }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seats {
    pub members: Vec<[u8; 20]>,
    pub rows: Vec<SeatRow>,
    pub excluded: Vec<Value>,
    pub roots: Vec<Value>,
    pub missed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatRow {
    pub listed: String,
    pub final_addr: String,
    pub why: Option<&'static str>,
}

fn member_unread(excluded: Vec<Value>, roots: Vec<Value>, members: Value) -> Value {
    cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_MEMBER_UNREAD, vec![(n::K_EXCLUDED, Value::Arr(excluded)), (n::K_MEMBER_ROOTS, Value::Arr(roots)), (n::K_MEMBERS, members)])
}

pub fn engage_run(signer: &Signer, conn: &mut Conn, a: &EngageIn, on_calls: &mut dyn FnMut(&[Value]) -> Result<(), Misuse>) -> Verb {
    let (target, standard) = (&a.target, &a.standard);
    let (terms_hex, terms, expires, now, guild, logs, chain, registry, book_file) = (a.terms_hex.clone(), a.terms, a.expires, a.now, a.guild.clone(), &a.logs, a.chain, &a.registry, &a.book_file);
    let turn = galeed_store::local::changing();
    let prior = match engagements_of(book_file)? {
        Ok(rows) => rows,
        Err(refusal) => return Ok(refusal),
    };
    cmd::write(book_file, &cmd::canon(&cmd::obj(vec![(n::K_ENGAGEMENTS, Value::Arr(prior.clone()))]))?)?;
    drop(turn);
    let _ = now;
    let g = match ro::guild_of(logs, chain, &guild) {
        Ok(g) => g,
        Err(e) => return Ok(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(e.name()))])),
    };
    let Some(sha) = g.current_covenant().map(|c| c.sha256.clone()) else {
        return Ok(cmd::refused(crate::codes::Reason::NoCovenant, vec![(n::K_GUILD, cmd::s(&g.guild))]));
    };
    let word: [u8; 32] = hexform::decode_form(&sha).try_into().unwrap_or([0u8; 32]);
    let line = conn.open()?;
    let (net, eps) = (line.net(), line.eps());
    let Seats { members, excluded, roots, missed, .. } = match pool_seats(&net, logs, chain, &a.chains, registry, &g, &sha)? {
        Ok(seats) => seats,
        Err(refusal) => return Ok(refusal),
    };
    let words = vec![word; members.len()];
    let members_face = Value::Arr(members.iter().map(|m| Value::Str(hexform::encode(m))).collect());
    if let Some(why) = panel_refusal(&members, &words, expires, now) {
        if missed && members.is_empty() {
            return Ok(member_unread(excluded, roots, members_face));
        }
        return Ok(cmd::refused(crate::codes::Reason::Panel, vec![(n::K_EXCLUDED, Value::Arr(excluded)), (n::K_MEMBER_ROOTS, Value::Arr(roots)), (n::K_MEMBERS, members_face), (n::K_WHY, cmd::s(why))]));
    }
    let roster_hex = logs.candidate_of(&g.guild, ro::Kind::Roster).map_or_else(|| hexform::encode(&[0u8; 32]), |p| lower(&p.word));
    let roster: [u8; 32] = hexform::decode_form(&roster_hex).try_into().unwrap_or([0u8; 32]);
    let mut calls: Vec<Value> = Vec::new();
    let (target_addr, target_key, target_code) = match target {
        Target::Venue { contract, code_hash } => {
            let recognised = deployment::recognise(&net.wire, &eps, chain, contract, code_hash);
            if !venue_recognised(&recognised) {
                return Ok(cmd::refused(crate::v3::unrecognised(&recognised), vec![(n::K_RECOGNISED, recognised.face())]));
            }
            (contract.clone(), n::K_VENUE, Some(code_hash.clone()))
        }
        Target::Book { book } => {
            match code_at(&net, &eps, chain, book) {
                Ok(true) => {}
                Ok(false) => return Ok(cmd::refused(crate::codes::Reason::PanelBookCode, vec![(n::K_BOOK, cmd::s(book))])),
                Err(refusal) => return Ok(refusal),
            }
            (book.clone(), n::K_BOOK, standard.clone())
        }
    };
    match already_engaged(&net, &eps, chain, a, &g.guild, &target_addr, &members, &words, &prior) {
        Ok(false) => {}
        Ok(true) => {
            return Ok(cmd::obj(vec![
                (n::K_ENGAGEMENTS, Value::Null),
                (n::K_EXCLUDED, Value::Arr(excluded)),
                (n::K_MEMBER_ROOTS, Value::Arr(roots)),
                (n::K_MEMBERS, members_face),
                (n::K_SENT, cmd::obj(vec![(K_ALREADY, Value::Bool(true)), (n::K_OK, Value::Bool(true))])),
                (n::K_WARNINGS, Value::Arr(Vec::new())),
                (target_key, cmd::s(&target_addr)),
            ]))
        }
        Err(_) if missed => return Ok(member_unread(excluded, roots, members_face)),
        Err(refusal) => return Ok(refusal),
    }
    if missed {
        return Ok(member_unread(excluded, roots, members_face));
    }
    let early = match target {
        Target::Book { .. } => match crate::v4::chain_record_keys(&net, &eps, chain, &g.guild).and_then(|keys| book_expires_early(&net, &eps, chain, &target_addr, &keys.into_iter().next().unwrap_or_else(|| lower(&g.guild)), &terms, expires)) {
            Ok(early) => early,
            Err(refusal) => return Ok(refusal),
        },
        Target::Venue { .. } => {
            let in_record: Vec<Value> = prior.iter().filter(|r| super::panel::row_chain(r, a.first) == chain).chain(&a.record_rows).cloned().collect();
            expires_early(&in_record, &target_addr, &terms_hex, expires, now)
        }
    };
    if let Some(in_force) = early {
        return Ok(cmd::refused(crate::codes::Reason::Panel, vec![(n::R_EXPIRES, Value::Int(in_force)), (n::K_NEXT, cmd::s(&format!("--{} {in_force}", n::O_EXPIRES))), (n::K_WHY, cmd::s(n::PANEL_EXPIRES_EARLY))]));
    }
    if !quoted_target(g.current_covenant().and_then(|c| c.quotes.as_ref()), chain, &target_addr, target_code.as_deref()) && quote_wanted(&net, &eps, chain, &target_addr, target_key) {
        return Ok(cmd::refused(crate::codes::Reason::TargetNotQuoted, vec![(n::K_GUILD, cmd::s(&g.guild)), (target_key, cmd::s(&target_addr))]));
    }
    let target_bytes: [u8; 20] = hexform::decode_form(&target_addr).try_into().map_err(|_| Misuse::flags(&[n::O_VENUE, n::O_PANEL_BOOK], crate::out::Said::NotHex20))?;
    let view = galeed_venue::abi::RouteViewIn { terms, members: members.clone(), seated: seats_before(&members), block_time: now, chain_id: chain, venue: target_bytes, ..Default::default() };
    let warnings = match router_gate(&net, &eps, chain, &a.router, &target_addr, &view) {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    if a.before_send.as_ref().is_some_and(|f| !f()) {
        return Ok(cmd::refused(crate::codes::Reason::Read, vec![]));
    }
    let data = write::Account::Engage { terms, members: members.clone(), amanahs: words, roster, expires, router: a.router }.data();
    let (sent, receipt) = match send_engage(signer, &net, &eps, chain, &g.guild, tx::Call::Venue { venue: target_bytes, data })? {
        Routed::Sent { face, receipt } => (face, receipt),
        Routed::Calldata { call, face } => {
            calls.push(call);
            (face, None)
        }
    };
    on_calls(&calls)?;
    let recorded = if matches!(sent.get(n::K_OK), Some(Value::Bool(true))) {
        let row = cmd::obj(vec![
            (n::K_AMANAH_HASHES, Value::Arr(vec![cmd::s(&sha); members.len()])),
            (n::K_CHAIN, Value::Int(chain)),
            (n::K_CODE_HASH, target_code.as_ref().map_or(Value::Null, |c| cmd::s(&c.to_ascii_lowercase()))),
            (n::K_BLOCK, landed_block(receipt.as_ref())),
            (n::R_EXPIRES, Value::Int(expires)),
            (n::K_GUILD, cmd::s(&g.guild)),
            (n::K_KIND, cmd::s(n::ENGAGEMENT_ENGAGE)),
            (n::K_MEMBERS, members_face.clone()),
            (n::K_ROSTER_HASH, cmd::s(&roster_hex)),
            (n::K_ROUTE, sent.get(n::K_ROUTE).cloned().unwrap_or(Value::Null)),
            (n::K_ROUTER, cmd::s(&hexform::encode(&a.router))),
            (n::K_TERMS_HASH, cmd::s(&terms_hex)),
            (n::K_TX_HASH, sent.get(n::K_TX_HASH).cloned().unwrap_or(Value::Null)),
            (n::K_EXCLUDED, Value::Arr(excluded.clone())),
            (target_key, cmd::s(&target_addr)),
        ]);
        match signer {
            Signer::Company(c) => {
                c.defer(book_file, row);
                Value::Null
            }
            _ => match record_engagement(book_file, row)? {
                Ok(count) => Value::Int(count),
                Err(_) => return Err(Misuse::of_value(crate::codes::Reason::Unreadable, book_file, crate::out::Said::NotShape)),
            },
        }
    } else {
        Value::Null
    };
    Ok(cmd::obj(vec![
        (n::K_ENGAGEMENTS, recorded),
        (n::K_EXCLUDED, Value::Arr(excluded)),
        (n::K_MEMBER_ROOTS, Value::Arr(roots)),
        (n::K_MEMBERS, members_face),
        (n::K_SENT, sent),
        (n::K_WARNINGS, Value::Arr(warnings)),
        (target_key, cmd::s(&target_addr)),
    ]))
}

pub const BOOK_LOOK: u64 = 8;
pub const K_ALREADY: &str = "already";

#[allow(clippy::too_many_arguments)]
fn already_engaged(net: &Net, eps: &Endpoints, chain: u64, a: &EngageIn, guild: &str, target: &str, members: &[[u8; 20]], words: &[[u8; 32]], prior: &[Value]) -> Result<bool, Value> {
    match a.target {
        Target::Book { .. } => {
            let root = crate::v4::chain_record_keys(net, eps, chain, guild)?.into_iter().next().unwrap_or_else(|| lower(guild));
            Ok(newest_on_book(net, eps, chain, target, &root, &a.terms, a.now)?.is_some_and(|rec| record_is(&rec, members, words, a.expires) && *rec.router() == a.router))
        }
        Target::Venue { .. } => {
            let here = |r: &&Value| super::panel::row_chain(r, a.first) == chain && super::panel::landed_row(r) && str_at(r, n::K_VENUE).is_some_and(|v| v.eq_ignore_ascii_case(target));
            let hexes = |r: &Value, k: &str| arr_at(r, k).iter().filter_map(Value::as_str).map(lower).collect::<Vec<_>>();
            Ok(a.record_rows.iter().chain(prior).filter(here).last().is_some_and(|r| {
                str_at(r, n::K_TERMS_HASH).is_some_and(|v| v.eq_ignore_ascii_case(&a.terms_hex))
                    && int_at(r, n::R_EXPIRES) == Some(a.expires)
                    && hexes(r, n::K_MEMBERS) == members.iter().map(|m| hexform::encode(m)).collect::<Vec<_>>()
                    && str_at(r, n::K_ROUTER).map(lower) == Some(hexform::encode(&a.router))
            }))
        }
    }
}

pub fn already_said(face: &Value) -> bool {
    face.get(n::K_SENT).and_then(|x| x.get(K_ALREADY)) == Some(&Value::Bool(true))
}

fn send_engage(signer: &Signer, net: &Net, eps: &Endpoints, chain: u64, guild: &str, call: tx::Call) -> Result<Routed, Misuse> {
    route_with(signer, net, eps, chain, guild, call)
}


pub fn engage_part(face: &Value, gathered: &[([u8; 20], Vec<u8>)], a: &EngageIn) -> Result<company::Part, Value> {
    let refused = face.get(n::K_OK) == Some(&Value::Bool(false)) || face.get(n::K_SENT).and_then(|x| x.get(n::K_OK)) == Some(&Value::Bool(false));
    if refused {
        return Err(face.clone());
    }
    let call = company::gathered(gathered)?;
    let members = arr_at(face, n::K_MEMBERS).len();
    let roster = company::engaged_roster(&a.logs, a.chain, &a.guild).ok_or_else(|| cmd::refused(crate::codes::Reason::RosterUnresolved, vec![]))?;
    Ok(company::part_engage(call, &roster, members, a.expires))
}

fn quote_wanted(net: &Net, eps: &Endpoints, chain: u64, target: &str, target_key: &str) -> bool {
    if target_key != n::K_VENUE {
        return true;
    }
    wants_quote(read::type_strings(&net.wire, eps, chain, target).ok().map(|t| t.value.0).as_deref())
}

fn wants_quote(quote_type: Option<&str>) -> bool {
    quote_type.is_none_or(|t| !t.is_empty())
}

#[cfg(test)]
mod quote_wanted_tests {
    #[test]
    fn a_venue_reading_no_quote_wants_none_and_an_unread_type_is_not_empty() {
        assert!(!super::wants_quote(Some("")));
        assert!(super::wants_quote(Some("(uint16 premiumBps)")));
        assert!(super::wants_quote(None));
    }
}

pub fn record_key(book: bool, standard: &str, word: [u8; 32]) -> Option<[u8; 32]> {
    if !book {
        return Some(word);
    }
    hexform::decode(&standard.to_ascii_lowercase()).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
}

