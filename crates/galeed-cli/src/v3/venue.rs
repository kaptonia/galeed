use super::*;

pub fn terms_digest(bytes: &[u8]) -> String {
    hexform::encode(&cryptox::sha256(bytes))
}

pub fn terms_match(got: &str, want: &str) -> bool {
    !want.is_empty() && got.eq_ignore_ascii_case(want)
}

pub(crate) fn terms_verify(o: &Opts) -> Verb {
    let want = cmd::word(o.req(n::O_HASH)?)?;
    let got = terms_digest(&cmd::read(o.req(n::O_FILE)?)?);
    Ok(cmd::obj(vec![(n::K_MATCH, Value::Bool(terms_match(&got, &want))), (n::K_SHA256, cmd::s(&got))]))
}

pub(crate) fn venue_check(o: &Opts) -> Verb {
    let contract = cmd::address(o.req(n::O_CONTRACT)?)?;
    let want = cmd::word(o.req(n::O_CODE_HASH)?)?;
    let target = match o.get(n::O_REFERENCE) {
        Some(r) => cmd::address(r)?,
        None => contract.clone(),
    };
    let who = o.get(n::O_WHO).map(|w| cmd::address(w)).transpose()?;
    let token = o.get(n::O_TOKEN).map(|w| cmd::address(w)).transpose()?;
    let (net, eps, chain) = net_and_eps(o)?;
    let recognised = deployment::recognise(&net.wire, &eps, chain, &target, &want);
    let types = read::type_strings(&net.wire, &eps, chain, &target);
    let account = match (who, token.clone()) {
        (Some(w), Some(t)) => Some(read::account_of(&net.wire, &eps, chain, &contract, &w, &t)),
        _ => None,
    };
    let (q, e) = match &types {
        Ok(t) => (cmd::s(&t.value.0), cmd::s(&t.value.1)),
        Err(err) => (err.face(), Value::Null),
    };
    let account_face = match account {
        None => Value::Null,
        Some(Ok(a)) => cmd::obj(vec![(n::K_CLAIMABLE, cmd::s(&a.value.1)), (n::K_PAYOUT, cmd::s(&a.value.0))]),
        Some(Err(err)) => err.face(),
    };
    let roles = read::party_roles(&net.wire, &eps, chain, &target).map_or_else(|e| e.face(), |r| Value::Arr(r.value.iter().map(|w| cmd::s(w)).collect()));
    let book = read::succession_book(&net.wire, &eps, chain, &target).map_or_else(|e| e.face(), |b| cmd::s(&b.value));
    let gas = read::route_gas(&net.wire, &eps, chain, &target).map_or_else(|e| e.face(), |g| Value::Int(g.value));
    let out = cmd::obj(vec![
        (n::K_ACCOUNT, account_face),
        (n::K_EXTRA_TYPE, e),
        (n::K_PARTY_ROLES, roles),
        (n::K_QUOTE_TYPE, q),
        (n::K_RECOGNISED, recognised.face()),
        (n::K_ROUTE_GAS, gas),
        (n::K_SUCCESSION_BOOK, book),
    ]);
    let out = crate::units::when_asked(o, out, token.as_deref(), &net, &eps, chain)?;
    if let Some(p) = o.get(n::O_OUT) {
        cmd::write(p, &cmd::canon(&out)?)?;
    }
    Ok(out)
}

pub(crate) fn venue_outcome(o: &Opts) -> Verb {
    let contract = cmd::address(o.req(n::O_CONTRACT)?)?;
    let case = cmd::word_bytes(o.req(n::O_CASE)?)?.1;
    let seat = cmd::int(o.req(n::O_SEAT)?)?;
    let rung = o.get(n::O_RUNG).map(|r| cmd::int(r)).transpose()?;
    let extra = match o.get(n::O_EXTRA) {
        Some(x) => hexform::decode_digits(cmd::text(x)?.trim_start_matches("0x").as_bytes()).ok_or_else(|| Misuse::flag(n::O_EXTRA, crate::out::Said::NotShape))?,
        None => Vec::new(),
    };
    if rung.is_none() && o.get(n::O_EXTRA).is_some() {
        return Err(Misuse::flags(&[n::O_EXTRA, n::O_RUNG], crate::out::Said::OnlyWith));
    }
    let (net, eps, chain) = net_and_eps(o)?;
    let roles = match read::party_roles(&net.wire, &eps, chain, &contract) {
        Ok(r) => r.value,
        Err(e) => return Ok(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![])),
    };
    let got = match rung {
        Some(r) => read::outcome_of(&net.wire, &eps, chain, &contract, &case, seat, r, &extra, roles.len()),
        None => read::advance_of(&net.wire, &eps, chain, &contract, &case, seat, roles.len()),
    };
    Ok(match got {
        Ok(out) => cmd::obj(vec![(n::K_OUTCOME, out.value.face()), (n::K_PARTY_ROLES, Value::Arr(roles.iter().map(|w| cmd::s(w)).collect())), (n::K_SOURCING, cmd::s(out.sourcing)), (n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain))]),
        Err(e) => cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]),
    })
}

pub(crate) fn venue_discover(o: &Opts) -> Verb {
    let from = cmd::int(o.req(n::O_FROM_BLOCK)?)?;
    let judge = cmd::address(o.req(n::O_JUDGE)?)?;
    let (net, eps, chain) = net_and_eps(o)?;
    let mut sources: Vec<(&'static str, &'static str, Value)> = Vec::new();
    let accepted = match amanah_files(o)? {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    for (body, _, track) in accepted {
        let personal = track == n::TRACK_PERSONAL;
        let declared = declarations_by_track(&body, &track);
        let source = if personal { n::SOURCE_PERSONAL } else { n::SOURCE_GUILD_QUOTE };
        for e in arr_at(&declared, KEY_VENUES) {
            if int_at(e, KEY_CHAIN_ID) == Some(chain) {
                sources.push((source, n::ITEM_ADDRESS, e.clone()));
            }
        }
        for e in arr_at(&declared, KEY_STANDARDS) {
            if int_at(e, KEY_CHAIN_ID) == Some(chain) {
                sources.push((source, n::ITEM_STANDARD, e.clone()));
            }
        }
    }
    if let Some(h) = o.get(n::O_CODE_HASH) {
        let code_hash = cmd::word(h)?;
        sources.push((n::SOURCE_OPTION, n::ITEM_STANDARD, cmd::obj(vec![(KEY_CHAIN_ID, Value::Int(chain)), (n::S_CODE_HASH, cmd::s(&code_hash))])));
    }
    if sources.is_empty() {
        return Err(Misuse::flags(&[n::O_AMANAH, n::O_CODE_HASH], crate::out::Said::AtLeastOne));
    }
    let mut rows = Vec::new();
    let mut owed = Vec::new();
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    for (source, item, e) in sources {
        let row = if item == n::ITEM_ADDRESS {
            cmd::obj(vec![(n::K_CONTRACT, e.get(KEY_CONTRACT).cloned().unwrap_or(Value::Null)), (n::K_ITEM, cmd::s(item)), (n::K_SOURCE, cmd::s(source))])
        } else {
            let code_hash = str_at(&e, n::S_CODE_HASH).unwrap_or_default().to_string();
            let record = net.record_for(&judge);
            let got = read::discover_in(&net.wire, &eps, chain, &judge, None, &code_hash, from, record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record));
            if let Some(r) = &record {
                r.save_said();
            }
            match got {
                Ok(d) => {
                    weakest = read::weaker(weakest, d.sourcing);
                    owed.extend(d.value.unread.iter().map(|u| (format!("{}/{}", u.case_id, u.seat), cmd::read_refused(crate::codes::Reason::VenueRead, &u.why, vec![]))));
                    cmd::obj(vec![(n::S_CODE_HASH, cmd::s(&code_hash)), (n::K_DISCOVERED, discovered_face(&d.value)), (n::K_ITEM, cmd::s(item)), (n::K_SOURCE, cmd::s(source))])
                }
                Err(e) => return Ok(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![])),
            }
        };
        rows.push(row);
    }
    let found = cmd::obj(vec![(n::K_ROWS, Value::Arr(rows)), (n::K_SOURCING, cmd::s(weakest)), (n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain))]);
    Ok(crate::codes_own::undone(owed, found))
}

pub(super) fn discovery_clean(d: &read::Discovered) -> Result<(), Value> {
    if d.not_ours == 0 {
        return Ok(());
    }
    Err(cmd::refused(crate::codes::Reason::VenueRead, vec![(n::K_ERROR, cmd::s(n::DISCOVERY_DROPPED)), (n::K_MALFORMED, Value::Int(d.malformed as u64)), (n::K_NOT_OURS, Value::Int(d.not_ours as u64))]))
}

pub(super) fn discovered_face(d: &read::Discovered) -> Value {
    cmd::obj(vec![
        (n::K_MALFORMED, Value::Int(d.malformed as u64)),
        (n::K_NOT_OURS, Value::Int(d.not_ours as u64)),
        (
            n::K_ROWS,
            Value::Arr(
                d.instances
                    .iter()
                    .map(|i| cmd::obj(vec![(n::K_CASE, cmd::s(&i.case_id)), (n::K_CONTRACT, cmd::s(&i.address)), (n::K_RECOGNISED, i.recognised.face()), (n::K_SEAT, Value::Int(i.seat))]))
                    .collect(),
            ),
        ),
        (
            n::K_UNREAD,
            Value::Arr(
                d.unread
                    .iter()
                    .map(|u| cmd::obj(vec![(n::K_CASE, cmd::s(&u.case_id)), (n::K_CONTRACT, cmd::s(&u.address)), (n::K_ERROR, u.why.face()), (n::K_SEAT, Value::Int(u.seat))]))
                    .collect(),
            ),
        ),
    ])
}

pub fn declared_by<'a>(versions: impl IntoIterator<Item = (&'a Value, &'a str)>) -> Value {
    let mut venues: Vec<Value> = Vec::new();
    let mut standards: Vec<Value> = Vec::new();
    let mut chains: Vec<Value> = Vec::new();
    for (body, track) in versions {
        let d = declarations_by_track(body, track);
        let bare = if track == n::TRACK_PERSONAL { None } else { Some((&mut chains, n::I_CHAINS)) };
        for (into, key) in [(&mut venues, KEY_VENUES), (&mut standards, KEY_STANDARDS)].into_iter().chain(bare) {
            for e in arr_at(&d, key) {
                if !into.contains(e) {
                    into.push(e.clone());
                }
            }
        }
    }
    Value::Obj(vec![(n::I_CHAINS.to_string(), Value::Arr(chains)), (KEY_STANDARDS.to_string(), Value::Arr(standards)), (KEY_VENUES.to_string(), Value::Arr(venues))])
}

pub(super) fn declarations_by_track(body: &Value, track: &str) -> Value {
    if track == n::TRACK_PERSONAL {
        body.clone()
    } else {
        quote_declarations(body)
    }
}


pub(crate) fn quote_declarations(body: &Value) -> Value {
    let mut venues: Vec<Value> = Vec::new();
    let mut standards: Vec<Value> = Vec::new();
    let mut chains: Vec<Value> = Vec::new();
    let push = |into: &mut Vec<Value>, e: Value| {
        if !into.contains(&e) {
            into.push(e);
        }
    };
    for e in arr_at(body, KEY_VENUES) {
        if let (Some(c), Some(a), Some(h)) = (int_at(e, KEY_CHAIN_ID), str_at(e, KEY_CONTRACT).filter(|a| hexform::is_hex20(a)), str_at(e, n::S_CODE_HASH).filter(|h| hexform::is_hex32(h))) {
            push(&mut venues, Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(c)), (n::S_CODE_HASH.to_string(), cmd::s(h)), (KEY_CONTRACT.to_string(), cmd::s(a))]));
        }
    }
    for (key, _) in body.get(n::B_QUOTES).and_then(Value::as_obj).unwrap_or_default() {
        match ro::venue_key(&key) {
            Err(_) => {}
            Ok(ro::VenueKey::Chain(c)) => push(&mut chains, Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(c))])),
            Ok(ro::VenueKey::Item(k)) => match k.item {
                ro::QuoteItem::Address(a) => push(&mut venues, Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(k.chain)), (KEY_CONTRACT.to_string(), cmd::s(&a))])),
                ro::QuoteItem::Standard(h) => push(&mut standards, Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(k.chain)), (n::S_CODE_HASH.to_string(), cmd::s(&h))])),
            },
        }
    }
    Value::Obj(vec![(n::I_CHAINS.to_string(), Value::Arr(chains)), (KEY_STANDARDS.to_string(), Value::Arr(standards)), (KEY_VENUES.to_string(), Value::Arr(venues))])
}

pub struct Covered {
    pub item: &'static str,
    pub code_hash: String,
    pub in_basis: bool,
    pub track: String,
}

pub(super) fn amanah_body_of(o: &Opts) -> Result<Result<(Value, String), Value>, Misuse> {
    Ok(amanah_entry_file(o.req(n::O_AMANAH)?)?.map(|(b, id, _)| (b, id)))
}

pub fn coverage(net: &Net, eps: &Endpoints, chain: u64, contract: &str, body: &Value) -> Result<Covered, Value> {
    let mut tried = Vec::new();
    let mut reason = crate::codes::Reason::NotDeclared;
    let address_items = arr_at(body, KEY_VENUES).iter().filter(|e| int_at(e, KEY_CHAIN_ID) == Some(chain) && str_at(e, KEY_CONTRACT).map(lower).as_deref() == Some(contract)).cloned();
    let standard_items = arr_at(body, KEY_STANDARDS).iter().filter(|e| int_at(e, KEY_CHAIN_ID) == Some(chain)).cloned();
    let chain_items = arr_at(body, n::I_CHAINS).iter().filter(|e| int_at(e, KEY_CHAIN_ID) == Some(chain)).map(|_| Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(chain)), (KEY_CONTRACT.to_string(), cmd::s(contract))])).take(1);
    for (item, e) in address_items.map(|e| (n::ITEM_ADDRESS, e)).chain(standard_items.map(|e| (n::ITEM_STANDARD, e))).chain(chain_items.map(|e| (n::ITEM_ADDRESS, e))) {
        let e = &e;
        let declared = str_at(e, n::S_CODE_HASH).map(lower);
        let want = declared.clone().unwrap_or_default();
        let r = deployment::recognise(&net.wire, eps, chain, contract, &want);
        match (&declared, r.ok()) {
            (_, true) => return Ok(Covered { item, code_hash: want, in_basis: false, track: String::new() }),
            (None, false) => {
                if let Some(got) = r.face().get(n::K_GOT).and_then(Value::as_str).filter(|h| hexform::is_hex32(h)) {
                    return Ok(Covered { item, code_hash: got.to_string(), in_basis: false, track: String::new() });
                }
            }
            (Some(_), false) => {}
        }
        if unrecognised(&r) == crate::codes::Reason::VenueRead {
            reason = crate::codes::Reason::VenueRead;
        }
        tried.push(cmd::obj(vec![(n::K_ITEM, cmd::s(item)), (n::K_RECOGNISED, r.face())]));
    }
    Err(cmd::refused(reason, vec![(n::K_COVERAGE, Value::Arr(tried)), (n::K_CONTRACT, cmd::s(contract))]))
}

pub fn book_gate(net: &Net, eps: &Endpoints, chain: u64, contract: &str) -> Result<(), Value> {
    let named = read::succession_book(&net.wire, eps, chain, contract).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))?;
    let declared = crate::chain::book_at(chain).map(|(b, _)| b);
    if declared.as_deref() == Some(named.value.as_str()) {
        return Ok(());
    }
    Err(cmd::refused_by(crate::codes::Reason::NotDeclared, n::R_VENUE_BOOK, vec![(n::K_BOOK, cmd::s(&named.value)), (n::K_CONTRACT, cmd::s(contract)), (n::K_WANT, declared.map_or(Value::Null, |b| cmd::s(&b)))]))
}

pub fn unrecognised(r: &deployment::Recognised) -> crate::codes::Reason {
    match r {
        deployment::Recognised::Unavailable { .. } => crate::codes::Reason::VenueRead,
        _ => crate::codes::Reason::NotDeclared,
    }
}

pub fn in_public_basis(doc_basis: Option<&Value>, dir: &std::path::Path, root: &str, chain: u64, contract: &str, code_hash: &str) -> bool {
    if doc_basis.is_some_and(|b| crate::basisgen::lists(b, chain, contract, code_hash)) {
        return true;
    }
    let Ok(pile) = ledger::pile(&dir.to_path_buf()) else { return false };
    crate::basisgen::lists(&crate::basisgen::SeatMaterial::of(root, &pile.entries).window(chain, None, 0), chain, contract, code_hash)
}


#[cfg(test)]
mod coverage_tests {
    use super::*;
    use std::ffi::OsString;

    const CONTRACT: &str = "0x00000000000000000000000000000000000000c0";

    fn covered(tag: &str, exchanges: &str, code: &str) -> Result<Covered, Value> {
        let dir = std::env::temp_dir().join(format!("galeed-coverage-{tag}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("coverage.replay.json");
        std::fs::write(&file, format!(r#"{{"rpc":{{"rpc-1":[{exchanges}],"rpc-2":[{exchanges}]}}}}"#)).unwrap();
        let spec = cmd::Spec { single: &[n::O_REPLAY, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
        let args: Vec<OsString> = vec!["--replay".into(), file.into_os_string(), "--rpc".into(), "rpc-1".into(), "--rpc".into(), "rpc-2".into()];
        let net = Net::from(&cmd::Opts::parse(&args, &spec).unwrap()).unwrap();
        let eps = net.endpoints(&[31337]).unwrap();
        let item = Value::Obj(vec![(KEY_CHAIN_ID.to_string(), Value::Int(31337)), (KEY_CONTRACT.to_string(), cmd::s(CONTRACT)), (n::S_CODE_HASH.to_string(), cmd::s(code))]);
        let body = Value::Obj(vec![(KEY_VENUES.to_string(), Value::Arr(vec![item]))]);
        let got = coverage(&net, &eps, 31337, CONTRACT, &body);
        let _ = std::fs::remove_dir_all(&dir);
        got
    }

    fn reason(face: &Value) -> Option<&str> {
        face.get(n::K_REASON).and_then(Value::as_str)
    }

    #[test]
    fn an_unread_code_is_the_line_not_answering_never_not_declared() {
        let pinned = hexform::encode(&galeed::cryptox::keccak256(&[0x60, 0x80]));
        let unread = covered("unread", r#"{"method":"eth_blockNumber","params":[],"result":"0x9"}"#, &pinned).err().expect("读不到码不算覆盖");
        assert_eq!(reason(&unread), Some(crate::codes::Reason::VenueRead.as_str()), "读不成:{unread:?}");
        let other = format!(r#"{{"method":"eth_blockNumber","params":[],"result":"0x9"}},{{"method":"eth_getCode","params":["{CONTRACT}","0x9"],"result":"0x6081"}}"#);
        let red = covered("red", &other, &pinned).err().expect("码不符不算覆盖");
        assert_eq!(reason(&red), Some(crate::codes::Reason::NotDeclared.as_str()), "读到了而不符:{red:?}");
        let same = format!(r#"{{"method":"eth_blockNumber","params":[],"result":"0x9"}},{{"method":"eth_getCode","params":["{CONTRACT}","0x9"],"result":"0x6080"}}"#);
        assert!(covered("yes", &same, &pinned).is_ok(), "码相符即覆盖");
    }
}
