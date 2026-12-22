use super::*;

pub fn registry_logs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &[String], from: u64) -> Result<(ro::Logs, &'static str), Value> {
    registry_logs_of(net, eps, chain, registry, who, from, true)
}

pub fn registry_docs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &[String], from: u64) -> Result<(ro::Logs, &'static str), Value> {
    registry_logs_of(net, eps, chain, registry, who, from, false)
}

fn registry_logs_of(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &[String], from: u64, statuses: bool) -> Result<(ro::Logs, &'static str), Value> {
    registry_logs_group(net, eps, chain, registry, who, from, statuses)
}

fn registry_logs_group(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &[String], from: u64, statuses: bool) -> Result<(ro::Logs, &'static str), Value> {
    let mut logs = ro::Logs::default();
    if who.is_empty() {
        return Ok((logs, galeed_chain::consensus::SOURCING_AGREED));
    }
    let topics: Vec<String> = who.iter().map(|w| n::address_topic(w)).collect();
    let others: &[&str] = if statuses { &[rabi::STATUS_CHANGED] } else { &[] };
    let q = read::LogQuery { contract: registry, signature: rabi::PUBLISHED, others, firsts: &topics, from_block: from, ..read::LogQuery::default() };
    let unreadable = || cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, cmd::s(n::REGISTRY_LOG_UNREADABLE))]);
    let got = read::events(&net.wire, eps, chain, &q).map_err(|e| cmd::read_refused(crate::codes::Reason::Read, &e, vec![]))?;
    if round_stops(&got.value) {
        return Err(unreadable());
    }
    let topic1 = |l: &Value| l.get("topics").and_then(|t| match t {
        Value::Arr(a) => a.get(1).and_then(Value::as_str).map(str::to_ascii_lowercase),
        _ => None,
    });
    let is = |l: &Value, sig: &str| l.get("topics").is_some_and(|t| matches!(t, Value::Arr(a) if a.first().and_then(Value::as_str).is_some_and(|t0| t0.eq_ignore_ascii_case(&galeed::hexform::encode(&rabi_topic0(sig))))));
    TXS.with(|t| {
        if let Some(t) = t.borrow_mut().as_mut() {
            t.extend(super::referral::registry_txs(&got.value.ours));
        }
    });
    for (w, topic) in who.iter().zip(&topics) {
        let mine: Vec<&Value> = got.value.ours.iter().filter(|l| topic1(l).is_some_and(|t| t.eq_ignore_ascii_case(topic))).collect();
        let published: Option<Vec<_>> = mine.iter().filter(|l| is(l, rabi::PUBLISHED)).map(|l| publication_of(l, w)).collect();
        logs.publications.extend(published.ok_or_else(unreadable)?);
        if statuses {
            let changed: Option<Vec<_>> = mine.iter().filter(|l| is(l, rabi::STATUS_CHANGED)).map(|l| status_of(l, w)).collect();
            logs.statuses.extend(changed.ok_or_else(unreadable)?);
        }
    }
    Ok((logs, got.sourcing))
}

thread_local! {
    static TXS: std::cell::RefCell<Option<std::collections::BTreeMap<(u64, u64), String>>> = const { std::cell::RefCell::new(None) };
}

pub fn with_txs<T>(f: impl FnOnce() -> T) -> (T, std::collections::BTreeMap<(u64, u64), String>) {
    let outer = TXS.with(|t| t.borrow_mut().replace(std::collections::BTreeMap::new()));
    let got = f();
    let mine = TXS.with(|t| std::mem::replace(&mut *t.borrow_mut(), outer)).unwrap_or_default();
    (got, mine)
}

fn rabi_topic0(sig: &str) -> [u8; 32] {
    galeed_venue::abi::topic0(sig)
}

pub(super) fn round_stops(logs: &read::Logs) -> bool {
    logs.not_ours > 0 || logs.strays > 0
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuildRead {
    pub guild: String,
    pub judges: Vec<String>,
    pub version: u64,
    pub sha256: String,
    pub text_md: String,
    pub venues: Vec<Value>,
    pub quotes: Option<Value>,
    pub card: Option<Value>,
}

pub fn read_guild(net: &Net, eps: &Endpoints, chain: u64, registry: &str, pointer: &str, from_block: u64) -> Result<GuildRead, Value> {
    read_guild_logs(net, eps, chain, registry, pointer, from_block).map(|(g, _)| g)
}

pub fn read_guild_logs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, pointer: &str, from_block: u64) -> Result<(GuildRead, ro::Logs), Value> {
    let Some((pointer_chain, addr)) = ro::pointer(pointer) else {
        return Err(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::T_POINTER, cmd::s(pointer))]));
    };
    if pointer_chain != chain {
        return Err(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(ro::PointerResult::E_POINTER_CHAIN)), (n::T_POINTER, cmd::s(pointer))]));
    }
    let (mut logs, _) = identity_logs(net, eps, chain, registry, from_block, &[addr.to_string()])?;
    let listed: Vec<String> = match ro::candidates(&logs, chain, std::slice::from_ref(&pointer.to_string()), &[], &[]).per_pointer.first().map(|(_, r)| r) {
        Some(ro::PointerResult::Guild(Ok(g))) => g.judges.iter().map(|r| lower(&r.listed)).collect(),
        _ => Vec::new(),
    };
    let (more, _) = identity_logs(net, eps, chain, registry, from_block, &listed)?;
    merge(&mut logs, more);
    let c = ro::candidates(&logs, chain, std::slice::from_ref(&pointer.to_string()), &[], &[]);
    let guild = match c.per_pointer.first().map(|(_, r)| r) {
        Some(ro::PointerResult::Guild(Ok(g))) => g,
        Some(ro::PointerResult::Guild(Err(refusal))) => return Err(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(refusal.name())), (n::T_POINTER, cmd::s(pointer))])),
        _ => return Err(cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(ro::PointerResult::E_POINTER)), (n::T_POINTER, cmd::s(pointer))])),
    };
    let judges: Vec<String> = guild.judges.iter().map(|r| r.walk.final_addr.clone()).collect();
    let covenant = match ro::covenant_of(&logs, chain, &guild.guild) {
        ro::CovenantReading::Covenant(f) => f,
        ro::CovenantReading::None => return without_covenant(pointer, &guild.guild, judges).map(|g| (g, logs.clone())),
        ro::CovenantReading::Stop(token) => return Err(cmd::refused(crate::codes::Reason::NoCovenant, vec![(n::K_TOKEN, cmd::s(token)), (n::T_POINTER, cmd::s(pointer))])),
    };
    let read = GuildRead {
        guild: guild.guild.clone(),
        judges,
        version: covenant.version,
        sha256: covenant.sha256.clone(),
        text_md: covenant.covenant.text_md.clone(),
        venues: crate::v3::venues_value(covenant.venues.as_deref().unwrap_or_default()),
        quotes: covenant.quotes.clone(),
        card: Some(ro::answer::card(&guild.card)),
    };
    Ok((read, logs))
}

fn without_covenant(pointer: &str, guild: &str, judges: Vec<String>) -> Result<GuildRead, Value> {
    let _ = (guild, judges);
    Err(cmd::refused(crate::codes::Reason::NoCovenant, vec![(n::T_POINTER, cmd::s(pointer))]))
}


pub(crate) fn fetch(o: &Opts) -> Verb {
    let registry = cmd::address(o.req(n::O_REGISTRY)?)?;
    let from = cmd::int(o.req(n::O_FROM_BLOCK)?)?;
    let who: Vec<String> = o.many(n::O_WHO).iter().map(|w| cmd::address(w)).collect::<Result<_, _>>()?;
    if who.is_empty() {
        return Err(Misuse::flag(n::O_WHO, crate::out::Said::Missing));
    }
    let chain = cmd::chain(&o)?;
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    let (logs, weakest) = match identity_logs(&net, &eps, chain, &registry, from, &who) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let v = logs::value(&logs);
    if let Some(out) = o.get(n::O_OUT) {
        cmd::write(out, &cmd::canon(&v)?)?;
    }
    Ok(cmd::obj(vec![(n::K_LOGS, v), (n::K_SOURCING, cmd::s(weakest)), (n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain))]))
}

pub fn log_position(l: &Value) -> Option<(u64, u64)> {
    Some((hex_quantity(str_at(l, n::L_BLOCK_NUMBER)?)?, hex_quantity(str_at(l, n::L_LOG_INDEX)?)?))
}

pub(super) fn publication_of(l: &Value, emitter: &str) -> Option<ro::Publication> {
    let (block_number, log_index) = log_position(l)?;
    let data = deployment::code_bytes(str_at(l, n::K_DATA)?)?;
    let document = one_bytes(&data)?;
    let Some(Value::Arr(topics)) = l.get("topics") else { return None };
    let word = topics.get(2)?.as_str().map(str::to_ascii_lowercase).filter(|w| hexform::is_hex32(w))?;
    Some(ro::Publication { emitter: emitter.to_string(), block_number, log_index, document, word })
}


fn one_bytes(data: &[u8]) -> Option<Vec<u8>> {
    let word = |i: usize| data.get(i * 32..(i + 1) * 32);
    let small = |w: &[u8]| -> Option<usize> { w[..24].iter().all(|b| *b == 0).then(|| usize::try_from(u64::from_be_bytes(w[24..].try_into().ok()?)).ok()).flatten() };
    if small(word(0)?)? != 32 {
        return None;
    }
    let len = small(word(1)?)?;
    let end = 64usize.checked_add(len)?;
    let body = data.get(64..end)?;
    (data.len() == 64 + len.div_ceil(32) * 32 && data[end..].iter().all(|b| *b == 0)).then(|| body.to_vec())
}

pub(super) fn status_of(l: &Value, emitter: &str) -> Option<ro::Status> {
    let (block_number, log_index) = log_position(l)?;
    let data = deployment::code_bytes(str_at(l, n::K_DATA)?)?;
    Some(ro::Status { emitter: emitter.to_string(), block_number, log_index, active: *data.get(31)? == 1 })
}

pub(super) fn row_face(r: &ro::Row) -> Value {
    cmd::obj(vec![(n::R_FINAL, cmd::s(&r.walk.final_addr)), (n::R_LISTED, cmd::s(&r.listed)), (n::K_TRAIL, strs(&r.walk.trail))])
}

pub(super) fn guild_face(r: &Result<ro::Guild, ro::Refusal>) -> Value {
    match r {
        Ok(g) => cmd::obj(vec![
            (n::K_BENCH, strs(&g.bench)),
            (n::K_CARD, ro::answer::card(&g.card)),
            (n::K_GUILD, cmd::s(&g.guild)),
            (n::K_COVENANT, ro::answer::guild_covenant(&g.covenant)),
            (ro::key::ISSUED, Value::Int(g.issued)),
            (n::K_JUDGES, Value::Arr(g.judges.iter().map(row_face).collect())),
            (n::K_OK, Value::Bool(true)),
            (n::K_TRAIL, strs(&g.trail)),
        ]),
        Err(e) => cmd::refused(crate::codes::Reason::RosterUnresolved, vec![(n::K_ERROR, cmd::s(e.name()))]),
    }
}

pub(crate) fn verify(o: &Opts) -> Verb {
    let logs = logs::file(o)?;
    let chain = cmd::chain(&o)?;
    let guild = cmd::address(o.req(n::O_GUILD)?)?;
    let reading = ro::guild_of(&logs, chain, &guild);
    let line = if o.many(n::O_RPC).is_empty() {
        None
    } else {
        let net = Net::from(o)?;
        let eps = net.endpoints(&[chain])?;
        Some((net, eps))
    };
    let face = guild_face(&reading);
    Ok(match &reading {
        Ok(g) => cmd::with(face, n::K_CODES, codes_face(line.as_ref().map(|(net, eps)| (net, eps)), chain, &guild_addresses(g))),
        Err(_) => face,
    })
}

pub fn verify_face(logs: &ro::Logs, chain: u64, guild: &str) -> Value {
    guild_face(&ro::guild_of(logs, chain, guild))
}

pub fn versions(logs: &ro::Logs, guild: &str) -> Vec<(Value, Option<ro::Roster>)> {
    record_publications(logs, guild).into_iter().filter(|p| ro::of_kind(p, ro::Kind::Roster)).map(version_row).collect()
}

pub fn version_row(p: &ro::Publication) -> (Value, Option<ro::Roster>) {
    let at = vec![(n::K_WORD, cmd::s(&lower(&p.word))), (n::L_BLOCK_NUMBER, Value::Int(p.block_number)), (n::L_LOG_INDEX, Value::Int(p.log_index))];
    match ro::decode(p) {
        Ok(ro::Doc::Roster(r)) => {
            let mut face = at;
            face.extend([(ro::key::ISSUED, Value::Int(r.issued)), (n::K_JUDGES, Value::Int(r.judges.len() as u64)), (n::K_TOKEN, Value::Null)]);
            (cmd::obj(face), Some(r))
        }
        Ok(other @ (ro::Doc::GuildCard(_) | ro::Doc::Judge(_) | ro::Doc::Covenant(_))) => {
            let kind = match other {
                ro::Doc::GuildCard(_) => ro::KIND_GUILDCARD,
                ro::Doc::Judge(_) => ro::KIND_JUDGE,
                _ => ro::KIND_GUILDAMANAH,
            };
            let mut face = at;
            face.push((n::K_TOKEN, cmd::s(kind)));
            (cmd::obj(face), None)
        }
        Ok(ro::Doc::Unknown(kind)) => {
            let mut face = at;
            face.push((n::K_TOKEN, cmd::s(&kind)));
            (cmd::obj(face), None)
        }
        Err(e) => {
            let mut face = at;
            face.push((n::K_TOKEN, cmd::s(e.name())));
            (cmd::obj(face), None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lineage_round_with_a_foreign_log_stops_whole() {
        let ours = read::Logs { ours: vec![Value::Null], not_ours: 0, strays: 0 };
        assert!(!round_stops(&ours));
        assert!(round_stops(&read::Logs { not_ours: 1, ..ours.clone() }), "topic 1 outside the group asked");
        assert!(round_stops(&read::Logs { strays: 1, ..ours }), "topic 2 outside the set asked");
    }
}
