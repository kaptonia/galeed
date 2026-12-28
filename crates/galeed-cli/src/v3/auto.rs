use super::*;

pub(super) fn quoted(v: &Version, chain: u64, contract: &str, code_hash: Option<&str>, token: &str) -> bool {
    let code = code_hash.map(lower).unwrap_or_else(|| hexform::encode(&[0u8; 32]));
    narrowing_of(v, &code).is_some_and(|keys| matches!(quote_read(&v.quotes, chain, contract, &code, Some(token), keys), ro::QuoteReading::Quote { .. }))
}


pub(super) fn quote_own(v: &Version, x: &Terms<'_>, form: impl FnOnce() -> Result<String, Value>) -> Result<bool, Value> {
    let locked = locked_on(v, x);
    let form = if locked == Locked::NoQuote { Some(form()?) } else { None };
    Ok(locked.taken(form.as_deref()))
}

pub fn max_open(acceptance: &Value) -> Option<u64> {
    acceptance.get(n::S_MAX_OPEN).map(|_| int_at(acceptance, n::S_MAX_OPEN).unwrap_or(0))
}

pub fn cap_unreadable(acceptance: &Value) -> bool {
    acceptance.get(n::S_MAX_OPEN).is_some() && int_at(acceptance, n::S_MAX_OPEN).is_none()
}

pub fn cap_reached(open: u64, cap: Option<u64>) -> bool {
    cap.is_some_and(|c| open >= c)
}


pub fn open_beside(held: impl IntoIterator<Item = (String, String)>, this: (&str, &str)) -> u64 {
    let same = |a: &(String, String), b: (&str, &str)| a.0.eq_ignore_ascii_case(b.0) && a.1.eq_ignore_ascii_case(b.1);
    let mut cases: Vec<(String, String)> = Vec::new();
    for c in held {
        if !same(&c, this) && !cases.iter().any(|x| same(x, (&c.0, &c.1))) {
            cases.push(c);
        }
    }
    cases.len() as u64
}


pub fn lands_late(window_end: u64, head_secs: u64, interval: u64) -> bool {
    galeed_venue::seat::past_window(window_end, head_secs.saturating_add(interval))
}


pub fn accept_clock(net: &Net, eps: &Endpoints, chain: u64) -> Result<(u64, galeed_chain::chaintime::Interval), Value> {
    let (t, head) = galeed_chain::chaintime::head(&net.wire, eps, chain);
    let Some(head) = head else { return Err(cmd::refused(crate::codes::Reason::VenueRead, vec![(n::K_ERROR, t.face())])) };
    Ok((head.seconds, galeed_chain::chaintime::interval_after(&net.wire, eps, chain, &head, crate::chain::slot_secs(chain))))
}

pub(super) fn auto_gate(token_admitted: bool, own: bool, open: u64, max_open: Option<u64>) -> Option<&'static str> {
    if !token_admitted {
        Some(n::D_NOT_QUOTED)
    } else if !own {
        Some(n::D_QUOTE_NOT_OWN)
    } else if cap_reached(open, max_open) {
        Some(n::D_CAP_REACHED)
    } else {
        None
    }
}


pub(super) type Face = (String, [u8; 32], u64, Value);

pub(super) enum ItemSeats {
    Seats(Vec<Face>, Vec<read::UnreadSeat>),
    Stale(Value),
}

pub(super) fn seats_under(net: &Net, eps: &Endpoints, chain: u64, judges: &[String], item: &str, e: &Value) -> Result<ItemSeats, Value> {
    if item == n::ITEM_ADDRESS {
        let contract = lower(str_at(e, KEY_CONTRACT).unwrap_or_default());
        let declared = str_at(e, n::S_CODE_HASH).map(lower);
        let want = declared.clone().unwrap_or_default();
        let r = deployment::recognise(&net.wire, eps, chain, &contract, &want);
        let by_address = declared.is_none() && r.face().get(n::K_GOT).and_then(Value::as_str).is_some_and(hexform::is_hex32);
        match r {
            deployment::Recognised::Unavailable { .. } => Err(cmd::refused(unrecognised(&r), vec![(n::K_CONTRACT, cmd::s(&contract)), (n::K_RECOGNISED, r.face())])),
            _ if r.ok() || by_address => {
                let mut rows = Vec::new();
                for judge in judges {
                    rows.extend(seated::rows(net, eps, chain, &contract, Some(judge), None)?);
                }
                read::faces_together(&net.wire, eps, chain, &rows);
                let (mut faces, mut unread) = (Vec::new(), Vec::new());
                for (at, case, seat) in rows {
                    match read::held(&net.wire, eps, chain, &at, &case, seat) {
                        read::Held::Seat(s) => faces.push((at, case, seat, s.value.face())),
                        read::Held::Refused => {}
                        read::Held::Unread(why) => unread.push(read::UnreadSeat { address: at, case_id: hexform::encode(&case), seat, why }),
                    }
                }
                Ok(ItemSeats::Seats(faces, unread))
            }
            _ => Ok(ItemSeats::Stale(cmd::obj(vec![(n::K_CONTRACT, cmd::s(&contract)), (n::K_RECOGNISED, r.face())]))),
        }
    } else {
        let code = lower(str_at(e, n::S_CODE_HASH).unwrap_or_default());
        let from = int_at(e, n::S_FROM_BLOCK).unwrap_or(0);
        let (mut faces, mut unread) = (Vec::new(), Vec::new());
        read::discover_ahead(&net.wire, eps, chain, &judges.iter().map(|j| (j.as_str(), None, from)).collect::<Vec<_>>());
        for judge in judges {
            let record = net.record_for(judge);
            let d = read::discover_in(&net.wire, eps, chain, judge, None, &code, from, record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))?;
            discovery_clean(&d.value)?;
            for i in d.value.instances {
                let case = deployment::code_bytes(&i.case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| cmd::refused(crate::codes::Reason::VenueRead, vec![(n::K_ERROR, cmd::s(n::SEATED_UNREADABLE))]))?;
                faces.push((i.address, case, i.seat, i.face.value.face()));
            }
            unread.extend(d.value.unread);
        }
        Ok(ItemSeats::Seats(faces, unread))
    }
}

pub(super) fn venue_accept_auto(o: &Opts) -> Verb {
    let key = match venue_key(o)? {
        Ok(h) => h.key,
        Err(refusal) => return Ok(refusal),
    };
    let judge = hexform::encode(&key.address());
    let accepted = match amanah_files(o)? {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    if accepted.is_empty() {
        return Err(Misuse::flag(n::O_AMANAH, crate::out::Said::Missing));
    }
    let bodies: Vec<(Value, String)> = accepted.iter().map(|(b, _, track)| (b.clone(), track.clone())).collect();
    let versions: Vec<Version> = accepted.iter().filter_map(|(b, id, _)| version_of_entry(b, id)).collect();
    let docs: Vec<Vec<u8>> = o.many(n::O_DOC).iter().map(|d| cmd::read(d)).collect::<Result<_, _>>()?;
    let (mut lineage, mut handed): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    if let Some(d) = o.get(n::O_DATA) {
        let root = cmd::path(d)?;
        let account = ledger::account_root(&root, &judge);
        if let Some(dir) = places::ledger_dir(&root, &account) {
            lineage.extend(ledger::lineage_keys(&dir, &account));
            handed.extend(ledger::pile(&dir).map(|p| ledger::handed_keys(&p.entries)).unwrap_or_default());
        }
    }
    let (net, eps, chain) = net_and_eps(o)?;
    let book = match crate::v4::chain_record_logs(&net, &eps, chain, &judge) {
        Ok(l) => l,
        Err(refusal) => return Ok(refusal),
    };
    let offers = crate::v3::resolve::provided(&book, &judge, &lineage, &handed, &docs);
    let items: Vec<(&'static str, Value, String)> = bodies
        .iter()
        .flat_map(|(body, track)| {
            let declared = declarations_by_track(body, track);
            arr_at(&declared, KEY_VENUES)
                .iter()
                .map(|e| (n::ITEM_ADDRESS, e.clone(), track.clone()))
                .chain(arr_at(&declared, KEY_STANDARDS).iter().map(|e| (n::ITEM_STANDARD, e.clone(), track.clone())))
                .collect::<Vec<_>>()
        })
        .filter(|(_, e, _)| int_at(e, KEY_CHAIN_ID) == Some(chain))
        .collect();
    let judges = crate::v4::record_keys_in(&book, &judge);
    let mut now: Option<(u64, galeed_chain::chaintime::Interval)> = None;
    let mut read_all = Vec::new();
    for (item, e, track) in items {
        match seats_under(&net, &eps, chain, &judges, item, &e) {
            Ok(ItemSeats::Seats(faces, unread)) => read_all.push((item, e, track, Ok((faces, unread)))),
            Ok(ItemSeats::Stale(face)) => read_all.push((item, e, track, Err(face))),
            Err(refusal) => return Ok(refusal),
        }
    }
    let mut rows = Vec::new();
    let mut decided: Vec<(String, [u8; 32], u64)> = Vec::new();
    let mut taken_now: Vec<(String, [u8; 32], u64)> = Vec::new();
    for (item, e, track, seats) in read_all {
        let acceptance = e.get(n::S_ACCEPTANCE).cloned().unwrap_or(Value::Null);
        let mode = str_at(&acceptance, n::S_MODE).unwrap_or(n::MODE_MANUAL).to_string();
        let cap = max_open(&acceptance);
        let (seats, unread) = match seats {
            Ok(s) => s,
            Err(face) => {
                rows.push(cmd::with(cmd::with(cmd::with(cmd::with(cmd::with(face, n::K_DECISION, cmd::s(n::R_NOT_DECLARED)), n::K_ITEM, cmd::s(item)), n::S_MAX_OPEN, cap.map_or(Value::Null, Value::Int)), n::S_MODE, cmd::s(&mode)), n::B_TRACK, cmd::s(&track)));
                continue;
            }
        };
        let in_hand = |f: &Value| matches!(f.get(n::SEAT_IN_FLIGHT), Some(Value::Bool(true))) && int_at(f, n::SEAT_ACCEPTED).unwrap_or(0) > 0;
        let mut held: Vec<(String, String)> = seats.iter().filter(|(c, case, s, f)| in_hand(f) || taken_now.contains(&(c.clone(), *case, *s))).map(|(c, case, ..)| (c.clone(), hexform::encode(case))).collect();
        held.extend(unread.iter().map(|u| (u.address.clone(), u.case_id.clone())));
        for u in unread {
            let Some(case) = deployment::code_bytes(&u.case_id).and_then(|b| <[u8; 32]>::try_from(b).ok()) else { continue };
            let id = (u.address.clone(), case, u.seat);
            if decided.contains(&id) {
                continue;
            }
            decided.push(id);
            rows.push(cmd::obj(vec![
                (n::K_CASE, cmd::s(&u.case_id)),
                (n::K_CONTRACT, cmd::s(&u.address)),
                (n::K_DECISION, cmd::s(n::D_SEAT_UNREAD)),
                (n::K_ERROR, u.why.face()),
                (n::K_ITEM, cmd::s(item)),
                (n::S_MAX_OPEN, cap.map_or(Value::Null, Value::Int)),
                (n::S_MODE, cmd::s(&mode)),
                (n::K_SEAT, Value::Int(u.seat)),
                (n::K_SENT, Value::Null),
                (n::B_TRACK, cmd::s(&track)),
            ]));
        }
        for (contract, case, seat, face) in &seats {
            let id = (contract.clone(), *case, *seat);
            if decided.contains(&id) {
                continue;
            }
            decided.push(id.clone());
            let offer = int_at(face, n::SEAT_STATE) == Some(0) && int_at(face, n::SEAT_ACCEPTED) == Some(0);
            let token = str_at(face, n::K_TOKEN).map(lower).unwrap_or_default();
            let frozen = resolve(str_at(face, n::K_AMANAH_HASH).unwrap_or_default(), &versions, &offers);
            let row_track = frozen.track().map(str::to_string).unwrap_or_else(|| track.clone());
            let window_end = int_at(face, galeed_venue::seat::field::WINDOW_END).unwrap_or(0);
            let code = str_at(&e, n::S_CODE_HASH);
            let admitted = frozen.version().filter(|v| quoted(v, chain, contract, code, &token));
            let (decision, sent) = if !offer {
                (n::D_NOT_OFFER, Value::Null)
            } else if guild_track(&frozen) {
                (n::D_GUILD_TRACK, Value::Null)
            } else if matches!(frozen, Frozen::GuildCopy(_)) {
                (n::R_GUILD_COPY, Value::Null)
            } else if !matches!(frozen, Frozen::Named(_)) {
                (n::D_VERSION_NOT_OFFERED, Value::Null)
            } else if window_end != 0 && galeed_venue::seat::past_window(window_end, match chain_now(&net, &eps, chain, &mut now) {
                Ok((t, _)) => t,
                Err(refusal) => return Ok(stopped(rows, refusal)),
            }) {
                (n::D_PAST_WINDOW, Value::Null)
            } else if window_end != 0 && now.is_some_and(|(t, i)| lands_late(window_end, t, i.secs)) {
                (n::D_LANDS_LATE, Value::Null)
            } else if mode != n::MODE_DESK {
                (n::D_NOT_DESK, Value::Null)
            } else if cap_unreadable(&acceptance) {
                (n::D_CAP_UNREADABLE, Value::Null)
            } else if let Some(held) = auto_gate(admitted.is_some(), match admitted.map(|v| quote_own(v, &Terms { chain, contract, code_hash: code.unwrap_or_default(), token: &token, quote_hash: str_at(face, galeed_venue::seat::field::QUOTE_HASH).unwrap_or_default() }, || {
                read::type_strings(&net.wire, &eps, chain, contract).map(|t| t.value.0).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![(n::K_CONTRACT, cmd::s(contract))]))
            })) {
                Some(Ok(own)) => own,
                Some(Err(refusal)) => return Ok(stopped(rows, refusal)),
                None => false,
            }, open_beside(held.iter().cloned(), (contract, &hexform::encode(case))), cap) {
                (held, Value::Null)
            } else {
                match seat_write(&net, &eps, chain, contract, &key, &write::Write::Accept { case_id: *case, seat: *seat }, &crate::v3::no_seat_key) {
                    Ok((f, _, landed)) => match outcome_of(&f, landed) {
                        Outcome::Landed => {
                            held.push((contract.clone(), hexform::encode(case)));
                            taken_now.push(id);
                            (n::D_ACCEPTED, f)
                        }
                        Outcome::Unconfirmed => {
                            held.push((contract.clone(), hexform::encode(case)));
                            taken_now.push(id);
                            (n::D_ACCEPT_UNCONFIRMED, f)
                        }
                        Outcome::Refused => (n::D_ACCEPT_REFUSED, f),
                    },
                    Err(refusal) => (n::D_ACCEPT_REFUSED, refusal),
                }
            };
            let row = cmd::obj(vec![
                (n::K_CASE, Value::Str(hexform::encode(case))),
                (n::K_CONTRACT, cmd::s(contract)),
                (n::K_DECISION, cmd::s(decision)),
                (n::K_ITEM, cmd::s(item)),
                (n::S_MAX_OPEN, cap.map_or(Value::Null, Value::Int)),
                (n::S_MODE, cmd::s(&mode)),
                (n::K_SEAT, Value::Int(*seat)),
                (n::K_SENT, sent),
                (n::B_TRACK, cmd::s(&row_track)),
            ]);
            let row = if decision == n::D_LANDS_LATE { cmd::with(row, n::K_INTERVAL, now.map_or(Value::Null, |(_, i)| i.face())) } else { row };
            rows.push(row);
        }
    }
    Ok(accepts_answer(rows))
}

pub(super) fn stopped(rows: Vec<Value>, refusal: Value) -> Value {
    let mut out = refusal;
    if let Value::Obj(m) = &mut out {
        m.retain(|(k, _)| k != n::K_DECISIONS);
        m.push((n::K_DECISIONS.to_string(), Value::Arr(rows)));
    }
    out
}

pub(super) fn accepts_answer(rows: Vec<Value>) -> Value {
    let items: Vec<(String, Value)> = rows
        .iter()
        .filter_map(|r| {
            let reason = match str_at(r, n::K_DECISION) {
                Some(d) if d == n::D_ACCEPT_UNCONFIRMED => crate::codes::Reason::Receipt,
                Some(d) if d == n::D_SEAT_UNREAD => crate::codes::Reason::VenueRead,
                Some(d) if d == n::D_ACCEPT_REFUSED => r.get(n::K_SENT).and_then(|s| s.get(n::K_REASON)).and_then(Value::as_str).and_then(crate::codes::reason_of).unwrap_or(crate::codes::Reason::RefusedTx),
                _ => return None,
            };
            let what = format!("{}/{}", str_at(r, n::K_CASE).unwrap_or_default(), int_at(r, n::K_SEAT).unwrap_or(0));
            Some((what, cmd::refused(reason, vec![])))
        })
        .collect();
    crate::codes_own::undone(items, cmd::obj(vec![(n::K_DECISIONS, Value::Arr(rows))]))
}

pub(super) fn guild_track(frozen: &Frozen<'_>) -> bool {
    matches!(frozen, Frozen::Pool(_))
}


fn chain_now(net: &Net, eps: &Endpoints, chain: u64, now: &mut Option<(u64, galeed_chain::chaintime::Interval)>) -> Result<(u64, galeed_chain::chaintime::Interval), Value> {
    if let Some(t) = now {
        return Ok(*t);
    }
    let t = accept_clock(net, eps, chain)?;
    *now = Some(t);
    Ok(t)
}

#[cfg(test)]
mod decided_tests {
    use super::*;
    use crate::codes::Exit;

    fn row(decision: &str, sent: Value) -> Value {
        cmd::obj(vec![(n::K_DECISION, cmd::s(decision)), (n::K_SENT, sent)])
    }

    #[test]
    fn an_auto_accept_with_one_acceptance_unconfirmed_is_refused_as_not_yet_and_keeps_every_decision() {
        let v = accepts_answer(vec![row(n::D_ACCEPTED, Value::Null), row(n::D_ACCEPT_UNCONFIRMED, cmd::obj(vec![(n::K_TX_HASH, cmd::s("0xab"))])), row(n::D_NOT_OFFER, Value::Null)]);
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_TX_NOT_YET"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Unanswered, "{v:?}");
        assert!(matches!(v.get(n::K_DECISIONS), Some(Value::Arr(r)) if r.len() == 3), "{v:?}");
    }

    #[test]
    fn an_auto_accept_with_one_acceptance_refused_is_refused_by_that_send_and_one_with_nothing_to_send_is_not() {
        let v = accepts_answer(vec![row(n::D_ACCEPT_REFUSED, cmd::refused(crate::codes::Reason::RefusedTx, vec![]))]);
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_TX_STATUS"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Denied, "{v:?}");
        let calm = accepts_answer(vec![row(n::D_NOT_OFFER, Value::Null), row(n::D_PAST_WINDOW, Value::Null)]);
        assert_eq!(calm.get(n::K_OK), None, "{calm:?}");
        assert_eq!(cmd::exit_of(&calm), Exit::Affirmed, "{calm:?}");
    }
}

#[cfg(test)]
mod stopped_tests {
    use super::*;

    #[test]
    fn an_auto_accept_stopped_by_an_unread_chain_head_keeps_the_acceptances_already_landed() {
        let landed = cmd::obj(vec![(n::K_DECISION, cmd::s(n::D_ACCEPTED)), (n::K_SENT, cmd::obj(vec![(n::K_TX_HASH, cmd::s("0xab"))]))]);
        let v = stopped(vec![landed.clone()], cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s("head"))]));
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_UNREACHABLE"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), crate::codes::Exit::Unanswered, "{v:?}");
        assert_eq!(v.get(n::K_DECISIONS), Some(&Value::Arr(vec![landed])), "victim: told nothing was accepted, accepts again: {v:?}");
    }
}

#[cfg(test)]
mod own_tests {
    use super::*;

    #[test]
    fn a_contract_with_several_claims_in_hand_takes_one_place_under_the_cap() {
        let held = |list: &[(&str, &str)]| list.iter().map(|(a, c)| (a.to_string(), c.to_string())).collect::<Vec<_>>();
        let three = held(&[("0xA1", "0xc1"), ("0xa1", "0xC1"), ("0xa1", "0xc1")]);
        assert_eq!(open_beside(three.clone(), ("0xb2", "0xc2")), 1, "victim: a judge with room for two whose desk stops taking cases for one contract's three seats");
        assert_eq!(open_beside(three, ("0xa1", "0xc1")), 0, "another claim of a contract already in hand needs no place of its own");
        assert_eq!(open_beside(held(&[("0xa1", "0xc1"), ("0xa1", "0xc2"), ("0xb2", "0xc1")]), ("0xb2", "0xc9")), 3, "three cases, two of them at one venue");
        assert_eq!(open_beside(Vec::new(), ("0xa1", "0xc1")), 0);
    }

    #[test]
    fn an_automatic_accept_goes_out_only_on_the_quote_the_named_version_published() {
        let zero = hexform::encode(&[0u8; 32]);
        let (venue, token) = (format!("0x{}", "ee".repeat(20)), format!("0x{}", "aa".repeat(20)));
        let quote = [7u8; 64];
        let v = Version { entry_id: "0xe1".into(), text_sha256: String::new(), version: Value::Int(1), track: n::TRACK_PERSONAL.into(), quotes: cmd::obj(vec![]), standards: Vec::new() };
        let v = Version { quotes: Value::Obj(vec![(format!("1:{venue}:{token}"), cmd::s(&hexform::encode(&quote)))]), ..v };
        let own = |locked: &str, form: Result<String, Value>| quote_own(&v, &Terms { chain: 1, contract: &venue, code_hash: "", token: &token, quote_hash: locked }, || form);
        let unasked = || -> Result<String, Value> { Err(cmd::s("asked only where the seat froze no quote")) };
        assert_eq!(own(&keccak_hex(&quote), unasked()), Ok(true));
        assert_eq!(own(&keccak_hex(&[8u8; 64]), unasked()), Ok(false), "victim: a judge whose command line took terms he never offered");
        assert_eq!(own("", unasked()), Ok(false), "a seat that says nothing of its quote");
        assert_eq!(own(&zero, Ok("(bool autoAccept)".into())), Ok(false), "a venue that reads a quote and was given none");
        assert_eq!(own(&zero, Ok(String::new())), Ok(true), "a venue that reads none");
        assert_eq!(own(&zero, Err(Value::Null)), Err(Value::Null), "the form not read is said, not guessed");
        assert_eq!((auto_gate(false, false, 0, None), auto_gate(true, false, 0, None), auto_gate(true, true, 0, None)), (Some(n::D_NOT_QUOTED), Some(n::D_QUOTE_NOT_OWN), None));
    }
}
