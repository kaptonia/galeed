use super::*;

pub(crate) fn bench_report(o: &Opts) -> Verb {
    let logs = logs::file(o)?;
    let chain = cmd::chain(&o)?;
    let guild = cmd::address(o.req(n::O_GUILD)?)?;
    let registry = cmd::address(o.req(n::O_REGISTRY)?)?;
    let now = cmd::int(o.req(n::O_NOW)?)?;
    let g = match ro::guild_of(&logs, chain, &guild) {
        Ok(g) => g,
        Err(e) => return Ok(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(e.name()))])),
    };
    let sha = g.current_covenant().map(|c| c.sha256.clone());
    let of_guild = guild_pointer_test(crate::net::guild_chains(chain), &logs, &g.guild);
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    let mut rows = Vec::new();
    let mut signals: Vec<Value> = Vec::new();
    let _round = galeed_chain::phase::open();
    galeed_scan::scan::expect(&g.judges.iter().map(|r| r.listed.clone()).collect::<Vec<_>>());
    for row in &g.judges {
        let id = &row.walk;
        let judge = id.final_addr.clone();
        let offered = match ro::judge_of(&logs, &judge) {
            ro::JudgeReading::Judge { document, .. } => Some(document.entry_id.clone()),
            _ => None,
        };
        let member = member_ledger(&net, &logs, chain, &registry, &row.listed, id, Whole::Typed)?;
        let (label, age, offered_in, track, version, venues) = match &member {
            Err(face) => (face.clone(), volume(None), Value::Null, Value::Null, Value::Null, Vec::new()),
            Ok(m) => {
                let ts = offered.as_ref().and_then(|e| arr_at(&m.report, n::K_ANCHORED).iter().find(|r| str_at(r, n::K_ENTRY_ID) == Some(e.as_str())).and_then(|r| arr_at(r, n::J_ANCHORS).iter().filter_map(|a| int_at(a, n::L_BLOCK_TIMESTAMP)).min()));
                let held = offered.as_ref().and_then(|e| m.entries.iter().filter_map(|b| envelope::accept(b).ok()).find(|x| hexform::encode(&x.entry_id) == *e));
                let version = held.as_ref().and_then(|x| x.body_of_type(galeed::body::AMANAH)).and_then(|b| b.get(n::B_VERSION).cloned()).unwrap_or(Value::Null);
                let track = sha.as_ref().map_or(Value::Null, |sha| pool_entry(&m.entries, &m.report, &of_guild, sha));
                let venues: Vec<String> = crate::basisgen::SeatMaterial::of(&m.root, &m.entries).venues.get(&chain).cloned().unwrap_or_default().into_iter().collect();
                (m.report.get(n::K_LABEL).cloned().unwrap_or(Value::Null), volume(ts.map(|t| now.saturating_sub(t))), offered.as_ref().map_or(Value::Null, |_| Value::Bool(held.is_some())), track, version, venues)
            }
        };
        let keys = member_keys(&logs, &row.listed, id);
        let stats = member.is_ok().then(|| member_seats(&net, &eps, chain, &keys, &venues)).flatten();
        let lapses = stats.map(|(_, l)| l);
        if label != Value::Null {
            signals.push(signal(Some(&judge), n::KIND_REMINDER, n::SIGNAL_AUDIT_LABEL, label.clone()));
        }
        if let Some(state) = str_at(&track, n::K_STATE) {
            signals.push(signal(Some(&judge), n::KIND_REMINDER, n::SIGNAL_GUILD_TRACK, cmd::s(state)));
        }
        if let Some(l) = lapses {
            signals.push(signal(Some(&judge), n::KIND_REMINDER, n::SIGNAL_LAPSES, Value::Int(l)));
        }
        if let Some(Value::Int(a)) = age.get(n::K_VALUE) {
            signals.push(signal(Some(&judge), n::KIND_REMINDER, n::SIGNAL_ANCHOR_AGE, Value::Int(*a)));
        }
        if let Some((seats, _)) = stats {
            signals.push(signal(Some(&judge), n::KIND_NUMBER, n::SIGNAL_SEATS, Value::Int(seats)));
        }
        rows.push(cmd::obj(vec![
            (n::K_ANCHOR_AGE, age),
            (n::K_AUDIT_LABEL, label),
            (n::K_GUILD_TRACK, track),
            (n::K_JUDGE, cmd::s(&judge)),
            (n::K_LAPSES, volume(lapses)),
            (n::K_OFFERED, offered_in),
            (n::K_SEATS, volume(stats.map(|(seats, _)| seats))),
            (n::K_TRAIL, strs(&id.trail)),
            (n::J_VERSION, version),
        ]));
    }
    match panel_signals(o, now)? {
        Ok(panels) => signals.extend(panels),
        Err(refusal) => return Ok(refusal),
    }
    Ok(cmd::obj(vec![(n::K_GUILD, cmd::s(&guild)), (n::K_ROWS, Value::Arr(rows)), (n::K_SIGNALS, Value::Arr(signals))]))
}

pub fn member_seats(net: &Net, eps: &Endpoints, chain: u64, keys: &[String], contracts: &[String]) -> Option<(u64, u64)> {
    seats_under(net, eps, chain, keys, contracts)
}


fn seats_under(net: &Net, eps: &Endpoints, chain: u64, keys: &[String], contracts: &[String]) -> Option<(u64, u64)> {
    let mut seen: Vec<(String, [u8; 32], u64)> = Vec::new();
    let mut lapsed = 0u64;
    let mut contracts: Vec<String> = contracts.iter().map(|c| lower(c)).collect();
    contracts.sort();
    contracts.dedup();
    let mut found: Vec<(String, [u8; 32], u64)> = Vec::new();
    let pairs: Vec<(String, String)> = contracts.iter().flat_map(|c| keys.iter().map(move |k| (c.clone(), lower(k)))).collect();
    seated::rows_ahead(net, eps, chain, &pairs);
    for contract in &contracts {
        for key in keys {
            found.extend(seated::rows(net, eps, chain, contract, Some(&lower(key)), None).ok()?);
        }
    }
    read::faces_together(&net.wire, eps, chain, &found);
    for (c, case, seat_no) in found {
        if seen.contains(&(c.clone(), case, seat_no)) {
            continue;
        }
        let s = read::seat_of(&net.wire, eps, chain, &c, &case, seat_no).ok()?;
        if s.value.state == n::STATE_LAPSED {
            lapsed += 1;
        }
        seen.push((c, case, seat_no));
    }
    Some((seen.len() as u64, lapsed))
}

pub(super) fn signal(judge: Option<&str>, kind: &str, name: &str, value: Value) -> Value {
    let mut members = vec![(n::K_KIND, cmd::s(kind)), (n::K_NAME, cmd::s(name)), (n::K_VALUE, value)];
    if let Some(j) = judge {
        members.push((n::K_JUDGE, cmd::s(j)));
    }
    cmd::obj(members)
}

pub(super) fn panel_signals(o: &Opts, now: u64) -> Result<Result<Vec<Value>, Value>, Misuse> {
    let Some(path) = o.get(n::O_ENGAGEMENTS) else { return Ok(Ok(Vec::new())) };
    let rows = match engagements_of(path)? {
        Ok(rows) => rows,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let mut out = Vec::new();
    for row in rows {
        if str_at(&row, n::K_KIND) != Some(n::ENGAGEMENT_ENGAGE) {
            continue;
        }
        let Some(expires) = int_at(&row, n::R_EXPIRES) else { continue };
        if expires <= now {
            let mut face = signal(None, n::KIND_REMINDER, n::SIGNAL_PANEL_EXPIRED, Value::Int(expires));
            for key in [n::K_BOOK, n::K_VENUE, n::K_TERMS_HASH] {
                if let Some(v) = row.get(key) {
                    face = cmd::with(face, key, v.clone());
                }
            }
            out.push(face);
        }
    }
    Ok(Ok(out))
}
