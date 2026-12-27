use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::names as n;
use crate::net::Net;
use galeed::cryptox::Privkey;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_anchor::tx;
use galeed_chain::endpoints::Endpoints;
use galeed_papers::doc::{self, Kind};
use galeed_papers::face;
use galeed_papers::service::{self, Reading};
use galeed_roster as ro;

pub fn logs_of(net: &Net, eps: &Endpoints, chain: u64, registry: &str, who: &[String]) -> Result<(ro::Logs, &'static str), Value> {
    crate::v4::registry_logs(net, eps, chain, registry, who, eps.start(chain))
}

pub fn reading(net: &Net, eps: &Endpoints, chain: u64, registry: &str, addr: &str) -> Result<(Reading, ro::Logs, &'static str), Value> {
    let addr = addr.to_ascii_lowercase();
    let (logs, sourcing) = logs_of(net, eps, chain, registry, std::slice::from_ref(&addr))?;
    Ok((service::service_of(&addr, &logs), logs, sourcing))
}

pub fn readings(net: &Net, eps: &Endpoints, chain: u64, registry: &str, addrs: &[String]) -> Result<(Vec<Reading>, &'static str), Value> {
    let addrs: Vec<String> = addrs.iter().map(|a| a.to_ascii_lowercase()).collect();
    let (logs, sourcing) = logs_of(net, eps, chain, registry, &addrs)?;
    Ok((addrs.iter().map(|a| service::service_of(a, &logs)).collect(), sourcing))
}

pub fn serves(net: &Net, eps: &Endpoints, chain: u64, registry: &str, asked: &str, seat: &str) -> Result<(Reading, bool, &'static str), Value> {
    let (r, _, sourcing) = reading(net, eps, chain, registry, asked)?;
    let Reading::Service(list) = &r else { return Ok((r, false, sourcing)) };
    let (logs, closed) = closure(net, eps, chain, registry, list)?;
    let yes = galeed_papers::served::served(list, &logs, &galeed_papers::served::judge_seat(&seat.to_ascii_lowercase(), None));
    let weakest = galeed_venue::read::weaker(sourcing, closed);
    Ok((r, yes, weakest))
}

pub fn reading_face(r: &Reading) -> Value {
    face::service(r)
}

pub fn record(verifier: &str, serves: &[String], at: u64) -> Result<Vec<u8>, Value> {
    let mut list: Vec<String> = serves.iter().map(|a| a.trim().to_ascii_lowercase()).collect();
    list.sort();
    list.dedup();
    let v = Value::Obj(vec![
        (n::D_AT.to_string(), Value::Int(at)),
        (n::D_KIND.to_string(), cmd::s(Kind::Service.literal())),
        (n::D_SERVES.to_string(), Value::Arr(list.iter().map(|a| cmd::s(a)).collect())),
        (n::D_VERIFIER.to_string(), cmd::s(&verifier.to_ascii_lowercase())),
    ]);
    let bytes = json::canonical(&v).map_err(|t| cmd::refused_by(crate::codes::Reason::Canonical, t.name(), vec![]))?;
    doc::check(Kind::Service, &bytes).map_err(|r| cmd::refusing(face::rejected(&r), crate::codes::Reason::Doc, None))?;
    Ok(bytes)
}

#[allow(clippy::too_many_arguments)]
pub fn publish(net: &Net, eps: &Endpoints, chain: u64, registry: &[u8; 20], want: &[u8; 32], key: &Privkey, serves: &[String], at: u64) -> Value {
    let me = hexform::encode(&key.address());
    let out = gated(net, eps, chain, registry, want, key, &mut |_, _| {
        let bytes = record(&me, serves, at)?;
        let (_, sent) = doc::serves_of(&bytes).unwrap_or_default();
        Ok((bytes, Reading::Service(sent)))
    });
    if out.get(n::K_OK) == Some(&Value::Bool(true)) {
        galeed::marks::mark(galeed::marks::Feature::V2);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn gated(net: &Net, eps: &Endpoints, chain: u64, registry: &[u8; 20], want: &[u8; 32], key: &Privkey, build: &mut dyn FnMut(&Reading, &ro::Logs) -> Result<(Vec<u8>, Reading), Value>) -> Value {
    let me = hexform::encode(&key.address());
    let registry_hex = hexform::encode(registry);
    if let Ok((before, logs, _)) = reading(net, eps, chain, &registry_hex, &me) {
        if let Ok((bytes, _)) = build(&before, &logs) {
            net.send_layer(eps, chain, &key.address(), &tx::Call::Publish { registry: *registry, document: bytes }, &[*registry]);
        }
    }
    if let Some(refusal) = crate::v3::registry_confirmed(net, eps, chain, registry, want) {
        return refusal;
    }
    let (before, logs, _) = match reading(net, eps, chain, &registry_hex, &me) {
        Ok(x) => x,
        Err(refusal) => return refusal,
    };
    if !before_reads(&before) {
        return cmd::refused(crate::codes::Reason::ServiceBefore, vec![(n::K_READING, reading_face(&before))]);
    }
    let (bytes, expect) = match build(&before, &logs) {
        Ok(x) => x,
        Err(refusal) => return refusal,
    };
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let call = tx::Call::Publish { registry: *registry, document: bytes.clone() };
    let sent = match net.send_call(eps, chain, key, &call, &mut weakest) {
        Ok((signed, receipt)) => crate::v3::receipt_face(&signed, &receipt),
        Err(refusal) => return refusal,
    };
    if sent.get(n::K_OK) != Some(&Value::Bool(true)) {
        return sent;
    }
    let tx_hash = sent.get(n::K_TX_HASH).cloned().unwrap_or(Value::Null);
    let (after, sourcing) = match reading(net, eps, chain, &registry_hex, &me) {
        Ok((r, _, sourcing)) => (r, sourcing),
        Err(refusal) => return cmd::with(cmd::refused(crate::codes::Reason::ServiceReadback, vec![(n::K_TX_HASH, tx_hash)]), n::K_ERROR, refusal),
    };
    if after != expect {
        return cmd::refused(crate::codes::Reason::ServiceReadback, vec![(n::K_READING, reading_face(&after)), (n::K_TX_HASH, tx_hash)]);
    }
    let mut out = vec![(n::K_OK, Value::Bool(true)), (n::K_READING, reading_face(&after)), (n::K_SOURCING, cmd::s(sourcing)), (n::K_TX_HASH, tx_hash), (n::K_UNREAD, crate::net::unread_face(&net.wire, eps, chain))];
    if let Reading::Service(list) = &after {
        out.push((n::D_SERVES, Value::Arr(list.iter().map(|a| cmd::s(a)).collect())));
    }
    cmd::obj(out)
}

fn before_reads(r: &Reading) -> bool {
    matches!(r, Reading::Service(_) | Reading::None)
}


pub(crate) const SERVICE_CHECK: Spec = Spec { single: &[n::O_FILE], multi: &[], dirs: &[], switches: &[] };
pub(crate) const SERVICE_OF: Spec = Spec { single: &[n::O_START_BLOCK, n::O_ADDRESS, n::O_REGISTRY, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const SERVING: Spec = Spec { single: &[n::O_START_BLOCK, n::O_VERIFIER, n::O_SUBSCRIBER, n::O_REGISTRY, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };

pub(crate) fn service_check(o: &Opts) -> Verb {
    let b = cmd::read(o.req(n::O_FILE)?)?;
    Ok(match doc::check(Kind::Service, &b) {
        Ok(id) => face::accepted(&id),
        Err(r) => cmd::refusing(face::rejected(&r), crate::codes::Reason::Doc, None),
    })
}

fn net_on(o: &Opts) -> Result<(Net, Endpoints, u64, String), Misuse> {
    let chain = cmd::chain(&o)?;
    let registry = cmd::address(o.req(n::O_REGISTRY)?)?;
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    Ok((net, eps, chain, registry))
}

pub(crate) fn service_of(o: &Opts) -> Verb {
    let addr = cmd::address(o.req(n::O_ADDRESS)?)?;
    let (net, eps, chain, registry) = net_on(o)?;
    Ok(match reading(&net, &eps, chain, &registry, &addr) {
        Ok((r, _, sourcing)) => cmd::with(cmd::with(cmd::with(reading_face(&r), n::K_OK, Value::Bool(true)), n::K_SOURCING, cmd::s(sourcing)), n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain)),
        Err(refusal) => refusal,
    })
}

pub(crate) fn serving(o: &Opts) -> Verb {
    let verifier = cmd::address(o.req(n::O_VERIFIER)?)?;
    let seat = cmd::address(o.req(n::O_SUBSCRIBER)?)?;
    let (net, eps, chain, registry) = net_on(o)?;
    let asked = match crate::v4::current_of(&net, &eps, chain, &verifier) {
        Ok(k) => k,
        Err(refusal) => return Ok(refusal),
    };
    Ok(match serves(&net, &eps, chain, &registry, &asked, &seat) {
        Ok((r, yes, sourcing)) => cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_READING, reading_face(&r)), (n::K_SERVING, Value::Bool(yes)), (n::K_SOURCING, cmd::s(sourcing)), (n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain))]),
        Err(refusal) => refusal,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub element: String,
    pub addrs: Vec<String>,
    pub guild_judges: Option<Vec<String>>,
    pub names_me: Counter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counter {
    Mutual,
    OneSided,
    Unread(String),
    Mismatch,
}

impl Counter {
    pub const MUTUAL: &'static str = "mutual";
    pub const ONE_SIDED: &'static str = "one-sided";
    pub const UNREAD: &'static str = "unread";
    pub const MISMATCH: &'static str = "mismatch";
    pub fn name(&self) -> &'static str {
        match self {
            Counter::Mutual => Counter::MUTUAL,
            Counter::OneSided => Counter::ONE_SIDED,
            Counter::Unread(_) => Counter::UNREAD,
            Counter::Mismatch => Counter::MISMATCH,
        }
    }
    pub fn of(name: &str, token: Option<&str>) -> Option<Counter> {
        Some(match name {
            Counter::MUTUAL => Counter::Mutual,
            Counter::ONE_SIDED => Counter::OneSided,
            Counter::MISMATCH => Counter::Mismatch,
            Counter::UNREAD => Counter::Unread(token?.to_string()),
            _ => return None,
        })
    }
}

fn guild_counter(g: Result<ro::Guild, ro::Refusal>, verifier: &str) -> Counter {
    match g {
        Ok(g) if g.bench.iter().any(|a| a == verifier) => Counter::Mutual,
        Ok(_) => Counter::OneSided,
        Err(ro::Refusal::GuildMismatch | ro::Refusal::ChainMismatch) => Counter::Mismatch,
        Err(e) => Counter::Unread(e.name().to_string()),
    }
}

pub fn closure(net: &Net, eps: &Endpoints, chain: u64, registry: &str, addrs: &[String]) -> Result<(ro::Logs, &'static str), Value> {
    crate::v4::identity_logs(net, eps, chain, registry, eps.start(chain), addrs)
}

pub fn elements(net: &Net, eps: &Endpoints, chain: u64, registry: &str, verifier: &str, serves: &[String], by: crate::v4::Whole) -> Result<(Vec<Element>, &'static str), Value> {
    let verifier = verifier.to_ascii_lowercase();
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let mut walk = |addrs: &[String]| -> Result<ro::Logs, Value> {
        let (logs, sourcing) = closure(net, eps, chain, registry, addrs)?;
        weakest = galeed_venue::read::weaker(weakest, sourcing);
        Ok(logs)
    };
    let logs = walk(&serves.iter().cloned().chain(std::iter::once(verifier.clone())).collect::<Vec<_>>())?;
    let guilds: Vec<(String, Option<Result<ro::Guild, ro::Refusal>>)> = serves
        .iter()
        .map(|e| {
            let id = ro::resolve_identity(&logs, e);
            let g = match logs.candidate_of(&id.final_addr, ro::Kind::Roster).map(ro::decode) {
                Some(Ok(ro::Doc::Roster(_))) => Some(ro::guild_of(&logs, chain, e)),
                _ => None,
            };
            (e.clone(), g)
        })
        .collect();
    let judges: Vec<String> = guilds.iter().filter_map(|(_, g)| g.as_ref()?.as_ref().ok()).flat_map(|g| g.judges.iter().map(|r| r.listed.clone())).collect();
    let judge_logs = if judges.is_empty() { ro::Logs::default() } else { walk(&judges)? };
    let mut out = Vec::new();
    let _round = galeed_chain::phase::open();
    galeed_scan::scan::expect(&guilds.iter().filter(|(_, g)| g.is_none()).map(|(e, _)| e.clone()).collect::<Vec<_>>());
    for (element, g) in guilds {
        let addrs = galeed_papers::served::served_addresses(std::slice::from_ref(&element), &logs);
        let at = ro::resolve_identity(&logs, &element).final_addr;
        let guild_judges = g.as_ref().and_then(|g| g.as_ref().ok()).map(|g| judge_keys(&judge_logs, &g.judges.iter().map(|r| r.listed.clone()).collect::<Vec<_>>()));
        let names_me = match g {
            Some(g) => guild_counter(g, &verifier),
            None => {
                let bench = offered_bench(net, &logs, chain, registry, &element, &at, by);
                judge_counter(&mut walk, chain, bench, &verifier)?
            }
        };
        out.push(Element { element, addrs, guild_judges, names_me });
    }
    Ok((out, weakest))
}

pub fn judge_keys(judge_logs: &ro::Logs, listed: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = listed.iter().flat_map(|a| ro::record_keys(judge_logs, &a.to_ascii_lowercase())).collect();
    keys.sort();
    keys.dedup();
    keys
}

fn offered_bench(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, at: &str, by: crate::v4::Whole) -> Result<Option<Value>, Counter> {
    let entry_id = match ro::judge_of(logs, at) {
        ro::JudgeReading::None => return Err(Counter::Unread(ro::Refusal::NoDocument.name().to_string())),
        ro::JudgeReading::Unread(t) => return Err(Counter::Unread(t.to_string())),
        ro::JudgeReading::Mismatch => return Err(Counter::Mismatch),
        ro::JudgeReading::Judge { document, .. } => document.entry_id.to_ascii_lowercase(),
    };
    let id = ro::resolve_identity(logs, listed);
    let unread = || Counter::Unread(n::JUDGE_BENCH_UNREAD.to_string());
    let ledger = match crate::v4::member_ledger(net, logs, chain, registry, listed, &id, by) {
        Ok(Ok(l)) => l,
        _ => return Err(unread()),
    };
    let offered = ledger.entries.iter().filter_map(|b| galeed::envelope::accept(b).ok()).find(|e| hexform::encode(&e.entry_id) == entry_id).ok_or_else(unread)?;
    let body = offered.body_of_type(galeed::body::AMANAH).ok_or_else(unread)?;
    Ok(body.get(n::B_BENCH).cloned())
}

fn judge_counter(walk: &mut dyn FnMut(&[String]) -> Result<ro::Logs, Value>, chain: u64, bench: Result<Option<Value>, Counter>, verifier: &str) -> Result<Counter, Value> {
    let bench = match bench {
        Ok(b) => b,
        Err(c) => return Ok(c),
    };
    Ok(match bench.as_ref() {
        Some(Value::Arr(a)) => {
            let listed: Vec<String> = a.iter().filter_map(|x| x.as_str().map(str::to_ascii_lowercase)).collect();
            let walked = walk(&listed)?;
            let names = listed.iter().any(|x| ro::record_keys(&walked, x).iter().any(|k| k == verifier));
            if names {
                Counter::Mutual
            } else {
                Counter::OneSided
            }
        }
        Some(Value::Str(ptr)) => match ro::pointer(ptr) {
            Some((c, g)) if c == chain => {
                let g = g.to_ascii_lowercase();
                let glogs = walk(std::slice::from_ref(&g))?;
                let glogs = walk(&guild_bench_walk(&glogs, chain, &g, verifier))?;
                guild_counter(ro::guild_of(&glogs, chain, &g), verifier)
            }
            _ => Counter::OneSided,
        },
        Some(_) | None => Counter::OneSided,
    })
}

fn guild_bench_walk(logs: &ro::Logs, chain: u64, g: &str, verifier: &str) -> Vec<String> {
    let mut who = vec![g.to_string(), verifier.to_string()];
    if let Ok(guild) = ro::guild_of(logs, chain, g) {
        who.extend(guild.verifiers.iter().map(|r| r.listed.clone()));
        who.push(guild.guild);
    }
    who.sort();
    who.dedup();
    who
}

pub fn role_of(logs: &ro::Logs, addr: &str) -> Option<&'static str> {
    if matches!(logs.candidate_of(addr, ro::Kind::Roster).map(ro::decode), Some(Ok(ro::Doc::Roster(_)))) {
        return Some(galeed::literals::SEAT_GUILD);
    }
    matches!(ro::judge_of(logs, addr), ro::JudgeReading::Judge { .. }).then_some(galeed::literals::SEAT_JUDGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guild_counts_its_judge_by_every_key_of_the_record() {
        let (a, b) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        let logs = ro::Logs {
            declarations: vec![ro::Declaration { emitter: a.into(), block_number: 1, log_index: 0, to: b.into() }],
            accessions: vec![ro::Accession { emitter: b.into(), block_number: 1, log_index: 1, holder: a.into(), root: a.into() }],
            ..ro::Logs::default()
        };
        assert_eq!(judge_keys(&logs, &[b.to_string()]), vec![a.to_string(), b.to_string()], "listed under the new key");
        assert_eq!(judge_keys(&logs, &[a.to_string()]), vec![a.to_string(), b.to_string()], "listed under the old key");
        assert_eq!(judge_keys(&ro::Logs::default(), &[a.to_string()]), vec![a.to_string()], "no record read: the address alone");
    }
}
